//! AI サービスの子 WebView（Electron 版の WebContentsView に相当）。
//!
//! 全サービス分の WebView をメインウィンドウに重ねて置き、表示中のタブ以外は hide() する。
//! ミューテックスを持ったまま WebView のメソッドを呼ぶと、メインスレッドで動く
//! on_page_load と取り合ってデッドロックする恐れがあるため、必要な値を取り出して
//! ロックを外してから呼ぶ。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, Runtime, Webview, WebviewUrl,
    Window,
};
use url::Url;

use crate::Shared;

/// 子 WebView の上端（タブバーと URL バーの高さ）。Electron 版と同じ値。
const VIEW_TOP: f64 = 108.0;

/// Windows（WebView2）に渡す Chromium の引数。
/// 先頭は Tauri の既定値で、additional_browser_args を指定すると置き換わるため含めておく。
/// 残りは非表示タブのタイマー抑制を止めるためのもの（Electron 版の backgroundThrottling: false 相当）。
/// 同じ WebView2 環境を共有するため、UI と全サービスで同じ値を使う必要がある。
#[cfg(windows)]
const WEBVIEW2_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
--disable-background-timer-throttling --disable-renderer-backgrounding \
--disable-backgrounding-occluded-windows";

pub fn with_browser_args<R: Runtime>(builder: WebviewBuilder<R>) -> WebviewBuilder<R> {
    #[cfg(windows)]
    {
        builder.additional_browser_args(WEBVIEW2_ARGS)
    }
    #[cfg(not(windows))]
    {
        builder
    }
}

/// レンダラーから渡されるブラウザ定義（src/shared/constants/browsers.ts）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDef {
    pub id: String,
    pub label: String,
    pub index: usize,
    pub url: String,
    pub url_patterns: Vec<String>,
}

impl BrowserDef {
    fn matches(&self, url: &str) -> bool {
        self.url_patterns.iter().any(|p| url.contains(p.as_str()))
    }
}

#[derive(Default)]
pub struct Views {
    pub defs: Vec<BrowserDef>,
    pub urls: Vec<String>,
    pub current_index: usize,
    pub is_terminal_active: bool,
    /// レンダラーが測ったブラウザ表示領域（幅・高さ）
    pub content_size: Option<(f64, f64, f64, f64)>,
    initial_load_done: Vec<bool>,
    created: bool,
}

impl Views {
    fn visible_index(&self) -> Option<usize> {
        (!self.is_terminal_active && self.current_index < self.defs.len())
            .then_some(self.current_index)
    }
}

pub fn view_label(id: &str) -> String {
    format!("svc-{id}")
}

/// 表示中タブの矩形（論理座標）。
/// レンダラーから表示領域の大きさが届く前は、保存済みの幅とウィンドウの高さから求める。
fn visible_rect<R: Runtime>(
    window: &Window<R>,
    content_size: Option<(f64, f64, f64, f64)>,
    browser_width: f64,
) -> Rect {
    let (x, y, width, height) = match content_size {
        Some(bounds) => bounds,
        None => {
            let inner = window
                .inner_size()
                .ok()
                .zip(window.scale_factor().ok())
                .map(|(size, scale)| size.to_logical::<f64>(scale));
            let win_height = inner.map(|s| s.height).unwrap_or(800.0);
            (0.0, VIEW_TOP, browser_width - 2.0, win_height - VIEW_TOP - 8.0)
        }
    };
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width.max(1.0), height.max(1.0)).into(),
    }
}

fn main_window<R: Runtime>(app: &AppHandle<R>) -> Option<Window<R>> {
    app.get_window(crate::MAIN_WINDOW)
}

fn service_webview<R: Runtime>(app: &AppHandle<R>, id: &str) -> Option<Webview<R>> {
    app.get_webview(&view_label(id))
}


fn set_service_bounds<R: Runtime>(
    webview: &Webview<R>,
    rect: Rect,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        crate::linux_layout::set_bounds(webview, rect)
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        webview.set_bounds(rect).map_err(|e| e.to_string())
    }
}

/// サービスの定義を登録する。WebView はここでは作らない。
/// 読み込みは load_at_startup() と「更新」（reload_current()）から wake() で行う。
/// 2 回目以降（開発中の UI のリロードなど）は定義だけを更新し、表示を起動直後と同じ状態に戻す。
/// 戻り値は、起動後の最初の登録かどうか。
pub fn register<R: Runtime>(app: &AppHandle<R>, defs: Vec<BrowserDef>) -> Result<bool, String> {
    let shared = app.state::<Shared>();
    let is_first = {
        let mut views = shared.views.lock().unwrap();
        // WebView のラベルは ID から決まるため、ID の並びが同じときだけ定義を差し替える
        let same_ids = views.defs.len() == defs.len()
            && views.defs.iter().zip(&defs).all(|(a, b)| a.id == b.id);
        let is_first = !views.created;
        if is_first {
            views.created = true;
            views.urls = defs.iter().map(|d| d.url.clone()).collect();
            views.initial_load_done = vec![false; defs.len()];
            views.defs = defs;
        } else if same_ids {
            views.defs = defs;
            views.current_index = 0;
        }
        views.is_terminal_active = true;
        is_first
    };
    // 読み込む前でも、開くページを URL 欄に出す
    let _ = app.emit_to(crate::UI_WEBVIEW, "update-urls", current_urls(app));
    apply_visibility(app)?;
    Ok(is_first)
}

/// 読み込んである（WebView がある）サービスの ID
pub fn loaded_services<R: Runtime>(app: &AppHandle<R>) -> Vec<String> {
    let defs = app.state::<Shared>().views.lock().unwrap().defs.clone();
    defs.into_iter()
        .map(|def| def.id)
        .filter(|id| service_webview(app, id).is_some())
        .collect()
}

fn emit_loaded_services<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit_to(crate::UI_WEBVIEW, "loaded-services", loaded_services(app));
}

/// 開き直す URL。サービス外（ログイン途中のページなど）で終わっていたら最初のページにする。
fn resume_url(def: &BrowserDef, last: Option<&String>) -> String {
    last.filter(|url| def.matches(url)).unwrap_or(&def.url).clone()
}

/// 起動時に読み込む数の上限。これを超えた分は休ませておき、「更新」で起こす。
const STARTUP_LIMIT: usize = 5;

/// 起動時に読み込むサービスの位置。チェックが入ったものを、タブの並び順に上限まで選ぶ。
/// 並び順は、タブを動かしたときに保存される（保存が無ければ定義の順）。
fn startup_targets(
    defs: &[BrowserDef],
    enabled: &BTreeMap<String, bool>,
    tab_orders: &BTreeMap<String, f64>,
) -> Vec<usize> {
    let mut targets: Vec<usize> = (0..defs.len())
        .filter(|&i| enabled.get(&defs[i].id) == Some(&true))
        .collect();
    let order = |i: usize| tab_orders.get(&defs[i].id).copied().unwrap_or(f64::MAX);
    targets.sort_by(|&a, &b| order(a).total_cmp(&order(b)));
    targets.truncate(STARTUP_LIMIT);
    targets
}

/// 起動時に、チェックが入ったサービスを 1 つずつ読み込む。
/// 同時に読み込むと CPU とメモリの山が重なるため、前の読み込みが終わるのを待つ。
pub async fn load_at_startup<R: Runtime>(app: AppHandle<R>) {
    const STEP: std::time::Duration = std::time::Duration::from_millis(200);
    let shared = app.state::<Shared>();
    let targets = {
        let state = shared.state.lock().unwrap().clone();
        let views = shared.views.lock().unwrap();
        startup_targets(&views.defs, &state.enabled_browsers, &state.tab_orders)
    };
    // 仮の大きさで読み込まないよう、表示領域の大きさが届くまで待つ（最長 5 秒）
    for _ in 0..25 {
        if shared.views.lock().unwrap().content_size.is_some() {
            break;
        }
        tokio::time::sleep(STEP).await;
    }
    for index in targets {
        // 待っている間にチェックが外れたか、「更新」で先に読み込まれたものは飛ばす
        let id = shared.views.lock().unwrap().defs[index].id.clone();
        let is_enabled =
            shared.state.lock().unwrap().enabled_browsers.get(&id) == Some(&true);
        if !is_enabled || service_webview(&app, &id).is_some() {
            continue;
        }
        if let Err(error) = wake(&app, index) {
            log::warn!("起動時の読み込みに失敗: {id}: {error}");
            continue;
        }
        // 終わらないページがあっても、20 秒で次へ進む
        for _ in 0..100 {
            tokio::time::sleep(STEP).await;
            let done = shared.views.lock().unwrap().initial_load_done.get(index).copied();
            if done != Some(false) || service_webview(&app, &id).is_none() {
                break;
            }
        }
    }
}

/// サービスの WebView を作って読み込む。前回のページがあれば、そこを開き直す。
fn wake<R: Runtime>(app: &AppHandle<R>, index: usize) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let window = main_window(app).ok_or("main window not found")?;
    let browser_width = shared.state.lock().unwrap().browser_width;
    let (def, url, content_size) = {
        let mut views = shared.views.lock().unwrap();
        let Some(def) = views.defs.get(index).cloned() else {
            return Ok(());
        };
        let url = resume_url(&def, views.urls.get(index));
        if let Some(done) = views.initial_load_done.get_mut(index) {
            *done = false;
        }
        (def, url, views.content_size)
    };
    if service_webview(app, &def.id).is_some() {
        return Ok(());
    }

    // 初期ロードは表示サイズで行う。極小サイズで読み込むと
    // Cloudflare などの判定が失敗することがあったため（Electron 版と同じ方針）。
    let rect = visible_rect(&window, content_size, browser_width);
    log::info!("AI WebView を生成: {}", def.id);
    let url: Url = url.parse().map_err(|e| format!("{url}: {e}"))?;
    // index はレンダラーの BROWSERS 配列での位置（タブ選択やローディング通知と揃える）
    let builder = WebviewBuilder::new(view_label(&def.id), WebviewUrl::External(url))
        .on_page_load(move |webview, payload| {
            on_service_page_load(&webview, index, payload.event(), payload.url());
        })
        // OAuth のポップアップなどが動くよう、window.open は WebView の既定動作に任せる
        // （Electron 版も WebContentsView の window.open は既定動作だった）
        .on_new_window(|_url, _features| NewWindowResponse::Allow);
    // メイン文書だけでなく、子フレームにも表示用CSSを適用する。
    #[cfg(target_os = "linux")]
    let builder = builder
        .initialization_script_for_all_frames(include_str!("../scripts/hide-chat-scrollbars.js"));
    #[cfg(all(target_os = "linux", feature = "clipboard-diagnostics"))]
    let builder = builder.initialization_script_for_all_frames(crate::clipboard_diag::SCRIPT);
    let webview = window
        .add_child(with_browser_args(builder), rect.position, rect.size)
        .map_err(|e| format!("{}: {e}", def.id))?;
    set_service_bounds(&webview, rect)?;
    #[cfg(all(target_os = "linux", feature = "clipboard-diagnostics"))]
    crate::clipboard_diag::attach(&webview, &def.id).map_err(|e| e.to_string())?;

    // 生成中に別タブが選ばれていた場合に備えて表示を揃える
    apply_visibility(app)?;
    emit_loaded_services(app);
    Ok(())
}

/// チェックが外れたサービスを休ませる。WebView を閉じてメモリを空ける。
/// ログイン情報は WebView のデータに残るので、次に読み込んだときもログインしたままになる。
pub fn sleep_disabled<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let enabled = shared.state.lock().unwrap().enabled_browsers.clone();
    let defs = shared.views.lock().unwrap().defs.clone();
    for (index, def) in defs.iter().enumerate() {
        if enabled.get(&def.id) != Some(&false) {
            continue;
        }
        let Some(webview) = service_webview(app, &def.id) else {
            continue;
        };
        webview.close().map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        crate::linux_layout::forget(app, view_label(&def.id));
        log::info!("AI WebView を休眠: {}", def.id);
        // 読み込みの途中で閉じても、読み込み中の印が残らないようにする
        let _ = app.emit_to(
            crate::UI_WEBVIEW,
            "loading-status",
            json!({ "index": index, "isLoading": false }),
        );
    }
    emit_loaded_services(app);
    Ok(())
}

fn on_service_page_load<R: Runtime>(
    webview: &Webview<R>,
    index: usize,
    event: PageLoadEvent,
    url: &Url,
) {
    let app = webview.app_handle();
    let shared = app.state::<Shared>();
    let is_loading = matches!(event, PageLoadEvent::Started);
    let _ = app.emit_to(
        crate::UI_WEBVIEW,
        "loading-status",
        json!({ "index": index, "isLoading": is_loading }),
    );

    if !is_loading {
        // Linux のサービス画面だけに適用。UI、Monaco、ターミナルは変更しない。
        #[cfg(all(target_os = "linux", feature = "clipboard-diagnostics"))]
        crate::clipboard_diag::note_eval("pageLoad");
        #[cfg(target_os = "linux")]
        if let Err(error) = webview.eval(include_str!("../scripts/hide-chat-scrollbars.js")) {
            log::warn!("スクロールバー表示の変更に失敗: {}: {error}", webview.label());
        }
        log::info!(
            "読み込み完了: {} ({})",
            webview.label(),
            url.host_str().unwrap_or_default()
        );
    }

    let (urls, hide_now) = {
        let mut views = shared.views.lock().unwrap();
        if let Some(slot) = views.urls.get_mut(index) {
            *slot = url.to_string();
        }
        let mut hide_now = false;
        if !is_loading && !views.initial_load_done.get(index).copied().unwrap_or(true) {
            views.initial_load_done[index] = true;
            hide_now = views.visible_index() != Some(index);
        }
        (views.urls.clone(), hide_now)
    };
    let _ = app.emit_to(crate::UI_WEBVIEW, "update-urls", urls);
    if hide_now {
        let _ = webview.hide();
    }
    // Electron 版の Nani! の履歴を引き継ぐ（済んでいれば何もしない）
    if !is_loading && webview.label() == view_label("NANI") {
        crate::migrate::try_inject(app);
    }
}

/// 表示中のタブだけを表示し、他を隠す。
pub fn apply_visibility<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let window = main_window(app).ok_or("main window not found")?;
    let browser_width = shared.state.lock().unwrap().browser_width;
    let (ids, visible, content_size) = {
        let views = shared.views.lock().unwrap();
        let ids: Vec<String> = views.defs.iter().map(|d| d.id.clone()).collect();
        (ids, views.visible_index(), views.content_size)
    };

    let rect = visible_rect(&window, content_size, browser_width);
    for (i, id) in ids.iter().enumerate() {
        let Some(webview) = service_webview(app, id) else {
            continue;
        };
        if Some(i) == visible {
            // GTK は隠れているウィジェットの大きさの変更を無視するため、Linux では先に表示する
            #[cfg(target_os = "linux")]
            webview.show().map_err(|e| e.to_string())?;
            set_service_bounds(&webview, rect)?;
            #[cfg(not(target_os = "linux"))]
            webview.show().map_err(|e| e.to_string())?;
        } else {
            webview.hide().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// レンダラーから表示領域の大きさが届いたとき。表示中のタブだけサイズを合わせる。
pub fn resize_visible<R: Runtime>(app: &AppHandle<R>, x: f64, y: f64, width: f64, height: f64) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let window = main_window(app).ok_or("main window not found")?;
    shared.state.lock().unwrap().browser_width = width;
    let visible = {
        let mut views = shared.views.lock().unwrap();
        views.content_size = Some((x, y, width, height));
        views
            .visible_index()
            .and_then(|i| views.defs.get(i).map(|d| d.id.clone()))
    };
    if let Some(webview) = visible.and_then(|id| service_webview(app, &id)) {
        let rect = visible_rect(&window, Some((x, y, width, height)), width);
        set_service_bounds(&webview, rect)?;
    }
    Ok(())
}

/// タブ選択。index が負ならターミナルが選ばれた。
pub fn select<R: Runtime>(app: &AppHandle<R>, index: i64) -> Result<(), String> {
    let shared = app.state::<Shared>();
    {
        let mut views = shared.views.lock().unwrap();
        if index < 0 {
            views.is_terminal_active = true;
        } else {
            views.is_terminal_active = false;
            let index = index as usize;
            if index >= views.defs.len() {
                return Ok(());
            }
            views.current_index = index;
            shared.state.lock().unwrap().browser_tab_index = index as f64;
        }
    }
    apply_visibility(app)
}

/// スクリプト本体を try/catch で包み、例外メッセージを戻り値で返す。
/// Windows の eval_with_callback は例外を返さないため。
fn wrap_script(script: &str) -> String {
    format!(
        "(function(){{try{{\n{script}\n;return null;}}catch(e){{return String((e&&e.message)||e);}}}})()"
    )
}

/// テキスト送信。scripts はブラウザ ID ごとの組み立て済みスクリプト。
/// 送信先の判定は Electron 版と同じ（有効なタブのうち、一斉送信なら送信対象、
/// 単体送信なら表示中のタブで URL がサービスのものと一致する場合）。
pub fn send_text<R: Runtime>(
    app: &AppHandle<R>,
    scripts: std::collections::HashMap<String, String>,
    send_to_all: bool,
) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let (defs, current_index) = {
        let views = shared.views.lock().unwrap();
        (views.defs.clone(), views.current_index)
    };
    let (enabled, targets) = {
        let state = shared.state.lock().unwrap();
        (state.enabled_browsers.clone(), state.send_targets.clone())
    };

    for (i, def) in defs.iter().enumerate() {
        if enabled.get(&def.id) == Some(&false) {
            continue;
        }
        let Some(webview) = service_webview(app, &def.id) else {
            continue;
        };
        let current_url = webview.url().map(|u| u.to_string()).unwrap_or_default();
        let should_send = (send_to_all && targets.get(&def.id) != Some(&false))
            || (!send_to_all && current_index == i && def.matches(&current_url));
        if !should_send {
            continue;
        }
        let Some(script) = scripts.get(&def.id) else {
            continue;
        };

        let app_for_error = app.clone();
        let label = def.label.clone();
        #[cfg(all(target_os = "linux", feature = "clipboard-diagnostics"))]
        crate::clipboard_diag::note_eval("sendText");
        let result = webview.eval_with_callback(wrap_script(script), move |result: String| {
            if let Ok(Some(error)) = serde_json::from_str::<Option<String>>(&result) {
                let _ = app_for_error.emit_to(
                    crate::UI_WEBVIEW,
                    "script-error",
                    json!({ "browser": label, "error": error }),
                );
            }
        });
        if let Err(error) = result {
            let _ = app.emit_to(
                crate::UI_WEBVIEW,
                "script-error",
                json!({ "browser": def.label, "error": error.to_string() }),
            );
        }
    }
    Ok(())
}

/// 表示中の AI の画面で選択されている文章を返す。選択が無ければ空文字。
/// 押したときだけ読み、記録には残さない。クリップボードも使わない。
pub async fn read_selection<R: Runtime>(app: &AppHandle<R>) -> Result<String, String> {
    let shared = app.state::<Shared>();
    let id = {
        let views = shared.views.lock().unwrap();
        views
            .visible_index()
            .and_then(|i| views.defs.get(i).map(|d| d.id.clone()))
    };
    let webview = id
        .and_then(|id| service_webview(app, &id))
        .ok_or("AI のタブを開いてください")?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = std::sync::Mutex::new(Some(tx));
    webview
        .eval_with_callback(include_str!("../scripts/read-selection.js"), move |result| {
            if let Some(tx) = tx.lock().unwrap().take() {
                let _ = tx.send(result);
            }
        })
        .map_err(|e| e.to_string())?;
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), rx)
        .await
        .map_err(|_| "AI の画面から応答がありません".to_string())?
        .map_err(|_| "選んだ文章を読み取れませんでした".to_string())?;
    serde_json::from_str(&result).map_err(|_| "選んだ文章を読み取れませんでした".to_string())
}

fn other_diagnostic(service_id: &str) -> String {
    format!("({})({})", include_str!("../scripts/diagnose-other-services.js"),
        serde_json::to_string(service_id).unwrap())
}

/// 表示中の対応サービスを読み取り専用で診断する。
pub async fn diagnose_service<R: Runtime>(app: &AppHandle<R>, service_id: &str) -> Result<serde_json::Value, String> {
    let (hosts, script): (&[&str], String) = match service_id {
        "CHATGPT" => (&["chatgpt.com"], include_str!("../scripts/diagnose-chatgpt.js").into()),
        "CLAUDE" => (&["claude.ai"], include_str!("../scripts/diagnose-claude.js").into()),
        "MUSE" => (&["muse.ai", "www.muse.ai"], include_str!("../scripts/diagnose-muse.js").into()),
        "GEMINI" => (&["gemini.google.com"], other_diagnostic(service_id)),
        "GROK" => (&["grok.com", "www.grok.com", "x.com", "www.x.com"], other_diagnostic(service_id)),
        "KIMI" => (&["kimi.ai", "www.kimi.ai", "kimi.com", "www.kimi.com"], other_diagnostic(service_id)),
        "DEEPSEEK" => (&["chat.deepseek.com"], other_diagnostic(service_id)),
        "PERPLEXITY" => (&["perplexity.ai", "www.perplexity.ai"], other_diagnostic(service_id)),
        "GENSPARK" => (&["genspark.ai", "www.genspark.ai"], other_diagnostic(service_id)),
        "NANI" => (&["nani.now"], other_diagnostic(service_id)),
        _ => return Err("このサービスは診断対象外です".into()),
    };
    let shared = app.state::<Shared>();
    let id = {
        let views = shared.views.lock().unwrap();
        if views.is_terminal_active {
            return Err("診断するサービスのタブを選択してください".into());
        }
        views.defs.get(views.current_index).map(|d| d.id.clone())
    };
    if id.as_deref() != Some(service_id) {
        return Err("診断するサービスのタブを選択してください".into());
    }
    let webview = service_webview(app, service_id).ok_or("サービスの WebView がありません")?;
    let url = webview.url().map_err(|e| e.to_string())?;
    if url.scheme() != "https" || !url.host_str().is_some_and(|host| hosts.contains(&host)) {
        return Err("対象サービスのページを開いてください".into());
    }
    let result: Result<serde_json::Value, String> = async {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = std::sync::Mutex::new(Some(tx));
        #[cfg(all(target_os = "linux", feature = "clipboard-diagnostics"))]
        crate::clipboard_diag::note_eval("sendDiagnostic");
        webview.eval_with_callback(script, move |result| {
            if let Some(tx) = tx.lock().unwrap().take() {
                let _ = tx.send(result);
            }
        }).map_err(|e| e.to_string())?;
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), rx)
            .await.map_err(|_| "診断がタイムアウトしました".to_string())?
            .map_err(|_| "診断結果を取得できませんでした".to_string())?;
        serde_json::from_str(&result).map_err(|_| "診断結果を読み取れませんでした".to_string())
    }.await;

    let status = match &result {
        // 入力欄が空のあいだ送信ボタンを出さないサイトがあるので、故障とは分けて記録する
        Ok(value) if value.get("editorEmpty").and_then(|v| v.as_bool()) == Some(true)
            && value.get("sendButtonFound").and_then(|v| v.as_bool()) != Some(true) => Some("editor_empty"),
        Ok(value) if value.get("editorFound").and_then(|v| v.as_bool()) != Some(true)
            || value.get("sendButtonFound").and_then(|v| v.as_bool()) != Some(true) => Some("missing_control"),
        Err(_) => Some("diagnostic_error"),
        _ => None,
    };
    if result.is_err() {
        if let Err(error) = crate::diagnostics::record(&shared.data_dir, service_id, "diagnostic_error", None) {
            log::warn!("送信診断ログを保存できませんでした: {error}");
        }
    }
    let mut value = result?;
    if let Some(status) = status {
        let saved = crate::diagnostics::record(&shared.data_dir, service_id, status, Some(&value));
        if let Err(error) = &saved {
            log::warn!("送信診断ログを保存できませんでした: {error}");
        }
        if let Some(object) = value.as_object_mut() {
            object.insert("debugLogSaved".into(), json!(saved.is_ok()));
        }
    }
    Ok(value)
}

/// 表示中のタブを再読み込みする。まだ読み込んでいなければ、ここで初めて読み込む。
/// サービス外の URL にいる場合は何もしない（Electron 版と同じ）。
pub fn reload_current<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let (index, def) = {
        let views = shared.views.lock().unwrap();
        (views.current_index, views.defs.get(views.current_index).cloned())
    };
    let Some(def) = def else { return Ok(()) };
    let Some(webview) = service_webview(app, &def.id) else {
        if shared.state.lock().unwrap().enabled_browsers.get(&def.id) == Some(&false) {
            return Ok(());
        }
        return wake(app, index);
    };
    let url = webview.url().map(|u| u.to_string()).unwrap_or_default();
    if def.matches(&url) {
        webview.reload().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 読み込んである全タブを初期 URL に戻す。休んでいるものは起こさない。
pub fn reload_all<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let defs = shared.views.lock().unwrap().defs.clone();
    for def in defs {
        if let (Some(webview), Ok(url)) = (service_webview(app, &def.id), def.url.parse::<Url>()) {
            webview.navigate(url).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// 表示中のタブにキーを送る。ターミナル表示中は何もしない（Electron 版と同じ）。
pub fn send_key<R: Runtime>(
    app: &AppHandle<R>,
    key_code: &str,
    modifiers: &[String],
) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let id = {
        let views = shared.views.lock().unwrap();
        views
            .visible_index()
            .and_then(|i| views.defs.get(i).map(|d| d.id.clone()))
    };
    match id.and_then(|id| service_webview(app, &id)) {
        Some(webview) => crate::keys::dispatch(&webview, key_code, modifiers),
        None => Ok(()),
    }
}

pub fn current_urls<R: Runtime>(app: &AppHandle<R>) -> Vec<String> {
    app.state::<Shared>().views.lock().unwrap().urls.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_script_returns_null_or_message() {
        let wrapped = wrap_script("var a = 1;");
        assert!(wrapped.starts_with("(function(){try{"));
        assert!(wrapped.contains("var a = 1;"));
        assert!(wrapped.ends_with("})()"));
    }

    #[test]
    fn resumes_last_page_only_inside_the_service() {
        let def = BrowserDef {
            id: "CLAUDE".into(),
            label: "Claude".into(),
            index: 2,
            url: "https://claude.ai/".into(),
            url_patterns: vec!["claude.ai".into()],
        };
        let chat = "https://claude.ai/chat/abc".to_string();
        let login = "https://accounts.google.com/signin".to_string();
        assert_eq!(resume_url(&def, Some(&chat)), chat);
        assert_eq!(resume_url(&def, Some(&login)), def.url);
        assert_eq!(resume_url(&def, None), def.url);
    }

    #[test]
    fn startup_loads_checked_services_in_tab_order_up_to_the_limit() {
        let ids = ["A", "B", "C", "D", "E", "F", "G"];
        let defs: Vec<BrowserDef> = ids
            .iter()
            .enumerate()
            .map(|(index, id)| BrowserDef {
                id: id.to_string(),
                label: id.to_string(),
                index,
                url: String::new(),
                url_patterns: vec![],
            })
            .collect();
        let mut enabled: BTreeMap<String, bool> =
            ids.iter().map(|id| (id.to_string(), true)).collect();
        assert_eq!(startup_targets(&defs, &enabled, &BTreeMap::new()), [0, 1, 2, 3, 4]);

        enabled.insert("B".into(), false);
        enabled.remove("C");
        let orders: BTreeMap<String, f64> =
            [("G", 0.0), ("A", 1.0), ("D", 2.0)].map(|(id, n)| (id.to_string(), n)).into();
        assert_eq!(startup_targets(&defs, &enabled, &orders), [6, 0, 3, 4, 5]);
        assert!(startup_targets(&defs, &BTreeMap::new(), &orders).is_empty());
    }

    #[test]
    fn matches_any_pattern() {
        let def = BrowserDef {
            id: "GROK".into(),
            label: "Grok".into(),
            index: 3,
            url: "https://grok.com/".into(),
            url_patterns: vec!["x.com".into(), "grok".into()],
        };
        assert!(def.matches("https://grok.com/chat"));
        assert!(def.matches("https://x.com/i/grok"));
        assert!(!def.matches("https://example.com/"));
    }
}
