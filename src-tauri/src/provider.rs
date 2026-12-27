//! The webview can manage a credential but cannot read it or make arbitrary requests.
mod credential;
mod transport;
mod web;

use serde_json::Value;
pub(crate) use web::public_url;

#[tauri::command]
pub(crate) fn ds_configured() -> Result<bool, String> {
    credential::configured()
}

#[tauri::command]
pub(crate) fn ds_save_key(key: String) -> Result<(), String> {
    credential::save(key)
}

#[tauri::command]
pub(crate) fn ds_delete_key() -> Result<(), String> {
    credential::delete()
}

#[tauri::command]
pub(crate) async fn open_web(url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || web::open(&url))
        .await
        .map_err(|_| "打开外部链接中断".to_string())?
}

pub(crate) fn request(endpoint: &str, body: &Value) -> Result<Value, String> {
    transport::post(endpoint, body)
}

/// Only errors known to precede dispatch or explicit client rejections qualify.
/// Transport failures and unreadable successful responses remain reserved.
pub(crate) fn not_billed(error: &str) -> bool {
    credential::is_local_error(error) || transport::rejected(error)
}
