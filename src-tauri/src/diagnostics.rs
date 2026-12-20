//! 送信診断の最小限の記録。本文、URL、認証情報は保存しない。
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_LOCK: Mutex<()> = Mutex::new(());
const MAX_BYTES: u64 = 1024 * 1024;

pub fn record(data_dir: &Path, service: &str, status: &str, result: Option<&Value>) -> std::io::Result<()> {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = data_dir.join("diagnostics");
    fs::create_dir_all(&dir)?;
    let path = dir.join("send-diagnostics.jsonl");
    if fs::metadata(&path).map(|m| m.len() >= MAX_BYTES).unwrap_or(false) {
        let previous = dir.join("send-diagnostics.jsonl.1");
        if previous.exists() {
            fs::remove_file(&previous)?;
        }
        fs::rename(&path, previous)?;
    }
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let entry = json!({
        "timestampUnix": timestamp,
        "service": service,
        "status": status,
        "editorFound": result.and_then(|r| r.get("editorFound")).and_then(Value::as_bool),
        "sendButtonFound": result.and_then(|r| r.get("sendButtonFound")).and_then(Value::as_bool),
        "sendButtonEnabled": result.and_then(|r| r.get("sendButtonEnabled")).and_then(Value::as_bool),
    });
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{}", entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_only_diagnostic_fields() {
        let dir = std::env::temp_dir().join(format!("ai-browser-diagnostic-test-{}", std::process::id()));
        let result = json!({"editorFound": false, "sendButtonFound": true, "sendButtonEnabled": false, "text": "private"});
        record(&dir, "CHATGPT", "missing_control", Some(&result)).unwrap();
        let contents = fs::read_to_string(dir.join("diagnostics/send-diagnostics.jsonl")).unwrap();
        assert!(!contents.contains("private"));
        let entry: Value = serde_json::from_str(contents.trim()).unwrap();
        assert_eq!(entry["service"], "CHATGPT");
        assert_eq!(entry["editorFound"], false);
        fs::remove_dir_all(dir).unwrap();
    }
}
