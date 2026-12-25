//! コピー診断版（フィーチャー clipboard-diagnostics、Linux のみ）の記録。
//!
//! AI サービスのサイトがコピーに失敗した時の、失敗の種類・経過時間・画面の状態を残す。
//! 本文、URL、認証情報は保存しない。外部へも送らない。
//!
//! 記録のために eval を使わないこと。コピー処理中の eval は WebKit がクリックの許可を
//! 取り消す原因になり（WebKit bug 324512）、診断自体がコピーを失敗させる。
//! ページからは WebKit のメッセージハンドラで受け取る。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gtk::prelude::*;
use javascriptcore::ValueExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{Manager, Runtime, Webview};
use webkit2gtk::{UserContentManagerExt, WebViewExt};

pub const SCRIPT: &str = include_str!("../scripts/record-clipboard.js");
const HANDLER: &str = "aibClipboard";
const FILE: &str = "clipboard-diagnostics.jsonl";
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_MESSAGE: usize = 2048;

static LAST_EVAL: Mutex<Option<(&'static str, Instant)>> = Mutex::new(None);
static LAST_OWNER_CHANGE: Mutex<Option<Instant>> = Mutex::new(None);
static FILE_LOCK: Mutex<()> = Mutex::new(());

/// ページから届く内容。ここに無い項目は捨てる（サイトのスクリプトも送れるため、値は信用しない）。
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PageRecord {
    event: Event,
    api: Option<Api>,
    ok: Option<bool>,
    error: Option<String>,
    top_frame: Option<bool>,
    since_input_ms: Option<u64>,
    since_copy_click_ms: Option<u64>,
    duration_ms: Option<u64>,
    /// 前のコピーが終わらないうちに始まったか（二度押しなど）
    overlapped: Option<bool>,
    before: Option<PageState>,
    after: Option<PageState>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Event {
    Result,
    NoClipboardCall,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Api {
    Write,
    WriteText,
    ExecCommand,
}

#[derive(Debug, Deserialize, Serialize)]
struct PageState {
    active: Option<bool>,
    focus: Option<bool>,
    visible: Option<bool>,
}

/// アプリが AI の画面でスクリプトを実行した時刻と種類を覚える。
pub fn note_eval(kind: &'static str) {
    *LAST_EVAL.lock().unwrap() = Some((kind, Instant::now()));
}

fn parse(message: &str) -> Option<PageRecord> {
    if message.len() > MAX_MESSAGE {
        return None;
    }
    let mut record: PageRecord = serde_json::from_str(message).ok()?;
    // エラー名（NotAllowedError など）だけを残す。文章が入り込まないよう英数字に限る
    if let Some(error) = &record.error {
        let is_name = error.len() <= 40 && error.chars().all(|c| c.is_ascii_alphanumeric());
        if !is_name {
            record.error = Some("other".into());
        }
    }
    Some(record)
}

fn append(dir: &Path, entry: &Value) -> std::io::Result<()> {
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    if fs::metadata(&path).is_ok_and(|m| m.len() >= MAX_BYTES) {
        fs::rename(&path, dir.join(format!("{FILE}.1")))?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{entry}")
}

fn load_average() -> Option<f64> {
    fs::read_to_string("/proc/loadavg")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn ms_ago(at: Instant) -> u64 {
    at.elapsed().as_millis() as u64
}

fn save(dir: &Path, service: &str, view: &webkit2gtk::WebView, record: PageRecord) {
    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let last_eval = LAST_EVAL.lock().unwrap().map(|(kind, at)| json!({ "kind": kind, "msAgo": ms_ago(at) }));
    let owner_change = LAST_OWNER_CHANGE.lock().unwrap().map(ms_ago);
    let window_active = view
        .toplevel()
        .and_then(|w| w.downcast::<gtk::Window>().ok())
        .map(|w| w.is_active());
    // SAFETY: 引数も状態も持たない、版を返すだけの関数
    let webkit = unsafe {
        format!(
            "{}.{}.{}",
            webkit2gtk::ffi::webkit_get_major_version(),
            webkit2gtk::ffi::webkit_get_minor_version(),
            webkit2gtk::ffi::webkit_get_micro_version()
        )
    };
    let entry = json!({
        "timeUnixMs": unix_ms,
        "service": service,
        "page": record,
        "app": {
            "tabVisible": view.is_visible(),
            "tabHasFocus": view.has_focus(),
            "windowActive": window_active,
            "lastEval": last_eval,
            "clipboardChangedMsAgo": owner_change,
            "loadAverage1m": load_average(),
            "webkit": webkit,
        },
    });
    if let Err(error) = append(dir, &entry) {
        log::warn!("コピー診断を保存できませんでした: {error}");
    }
}

fn diagnostics_dir<R: Runtime>(webview: &Webview<R>) -> Option<PathBuf> {
    let shared = webview.app_handle().try_state::<crate::Shared>()?;
    Some(shared.data_dir.join("diagnostics"))
}

/// クリップボードの持ち主が変わった時刻を覚える（中身は読まない）。起動時に一度だけ呼ぶ。
pub fn watch_clipboard_owner() {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).connect_local(
        "owner-change",
        false,
        |_| {
            *LAST_OWNER_CHANGE.lock().unwrap() = Some(Instant::now());
            None
        },
    );
}

/// AI サービスの WebView に受け口を付ける。
pub fn attach<R: Runtime>(webview: &Webview<R>, service: &str) -> tauri::Result<()> {
    let Some(dir) = diagnostics_dir(webview) else {
        return Ok(());
    };
    let service = service.to_owned();
    webview.with_webview(move |platform| {
        let view = platform.inner();
        let Some(manager) = view.user_content_manager() else {
            log::warn!("コピー診断の受け口を作れませんでした: {service}");
            return;
        };
        let weak = view.downgrade();
        manager.connect_script_message_received(Some(HANDLER), move |_, message| {
            let (Some(view), Some(value)) = (weak.upgrade(), message.js_value()) else {
                return;
            };
            if let Some(record) = parse(&value.to_str()) {
                save(&dir, &service, &view, record);
            }
        });
        manager.register_script_message_handler(HANDLER);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_known_fields() {
        let record = parse(
            r#"{"event":"result","api":"writeText","ok":false,"error":"NotAllowedError",
                "sinceInputMs":12,"text":"private","url":"https://example.com/secret"}"#,
        )
        .unwrap();
        let saved = serde_json::to_string(&record).unwrap();
        assert!(saved.contains("NotAllowedError"));
        assert!(!saved.contains("private"));
        assert!(!saved.contains("example.com"));
    }

    #[test]
    fn rejects_free_text_and_unknown_shapes() {
        let record = parse(r#"{"event":"result","error":"my private sentence"}"#).unwrap();
        assert_eq!(record.error.as_deref(), Some("other"));
        assert!(parse(r#"{"event":"somethingElse"}"#).is_none());
        assert!(parse(r#"{"event":"result","api":"free text"}"#).is_none());
        assert!(parse(&"x".repeat(MAX_MESSAGE + 1)).is_none());
    }

    #[test]
    fn rotates_the_file() {
        let dir = std::env::temp_dir().join(format!("aib-clipboard-diag-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), vec![b'x'; MAX_BYTES as usize]).unwrap();
        append(&dir, &json!({ "a": 1 })).unwrap();
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), "{\"a\":1}\n");
        assert!(dir.join(format!("{FILE}.1")).exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
