//! The webview passes only a date. It cannot supply a directory or an arbitrary filename.
pub(crate) mod browser;
mod local;
mod picker;

use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf, sync::Mutex};
use tauri::Manager;

#[derive(Serialize)]
pub struct CampusIndex {
    folder: Option<String>,
    dates: Vec<String>,
    error: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Report {
    date: String,
    articles: Vec<Article>,
    #[serde(default)]
    collection: Option<Collection>,
    #[serde(skip_deserializing)]
    issue: Option<Issue>,
}

#[derive(Serialize, Deserialize)]
struct Collection {
    checked_at: String,
    matched: usize,
    new_count: usize,
}

#[derive(Serialize, Deserialize)]
struct Issue {
    date: String,
    checked_at: String,
    reason: Reason,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reason {
    Network,
    Access,
    Page,
    Parse,
    Detail,
    History,
    Storage,
}

fn valid_clock(clock: &str) -> bool {
    let b = clock.as_bytes();
    b.len() == 8
        && b[2] == b':'
        && b[5] == b':'
        && [0, 3, 6]
            .into_iter()
            .all(|i| b[i..i + 2].iter().all(u8::is_ascii_digit))
        && &b[..2] < &b"24"[..]
        && b[3] < b'6'
        && b[6] < b'6'
}

#[derive(Serialize, Deserialize)]
struct Article {
    title: String,
    #[serde(default)]
    department: String,
    #[serde(default)]
    summary: String,
    url: String,
    is_new: Option<bool>,
}

fn valid_date(date: &str) -> bool {
    if date.len() != 10
        || !date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
    {
        return false;
    }
    let year = date[..4].parse().unwrap_or(0);
    let Ok(month) = time::Month::try_from(date[5..7].parse::<u8>().unwrap_or(0)) else {
        return false;
    };
    year > 0 && time::Date::from_calendar_date(year, month, date[8..].parse().unwrap_or(0)).is_ok()
}

// Match the original text before URL normalization: no encoded separators, credentials,
// traversal, redirect queries, network-path references or nonstandard authorities.
pub(super) fn valid_url(url: &str) -> bool {
    let Some(path) = url.strip_prefix("https://nbw.sztu.edu.cn/info/") else {
        return false;
    };
    url.len() <= 512
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with('.')
                && !part.contains("..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
}

fn parse(bytes: &[u8], date: &str) -> Result<Report, String> {
    let mut report: Report =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|_| "日报格式不完整或不正确，请稍后重试")?;
    if !valid_date(date) || date != report.date {
        return Err("日报日期与文件名不符".into());
    }
    if report.articles.len() > 2_000 {
        return Err("日报条目过多，无法读取".into());
    }
    let mut seen = HashSet::new();
    for a in &report.articles {
        if !valid_url(&a.url) {
            return Err("日报包含不受支持的校内链接，已停止读取".into());
        }
        if a.title.trim().is_empty()
            || a.title.len() > 2048
            || a.department.len() > 1024
            || a.summary.len() > 32768
        {
            return Err("日报中有标题为空或内容过长的通知".into());
        }
    }
    report.articles.retain(|a| seen.insert(a.url.clone()));
    if let Some(check) = &report.collection {
        if !valid_clock(&check.checked_at)
            || check.matched == 0
            || check.matched != report.articles.len()
            || report.articles.iter().any(|a| a.is_new.is_none())
            || check.new_count
                != report
                    .articles
                    .iter()
                    .filter(|a| a.is_new == Some(true))
                    .count()
        {
            return Err("采集记录与日报不一致，请重新检查".into());
        }
    }
    Ok(report)
}

// Serialize access across folder changes. Never hold this lock during a modal dialog.
static ACCESS: Mutex<()> = Mutex::new(());
async fn access<T: Send + 'static>(
    app: tauri::AppHandle,
    op: impl FnOnce(PathBuf) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = ACCESS.lock().map_err(|_| "校园日报服务异常，请重启 Tern")?;
        let dir = app
            .path()
            .app_local_data_dir()
            .map_err(|_| "找不到个人配置目录")?;
        op(dir.join("campus-folder.txt"))
    })
    .await
    .map_err(|_| "校园日报操作中断".to_owned())?
}

#[tauri::command]
pub async fn pick_campus_folder(window: tauri::WebviewWindow) -> Result<bool, String> {
    let owner = window.hwnd().map_err(|_| "无法获取应用窗口")?.0 as isize;
    let selected = tauri::async_runtime::spawn_blocking(move || picker::choose(owner))
        .await
        .map_err(|_| "选择文件夹中断")??;
    let Some(folder) = selected else {
        return Ok(false);
    };
    access(window.app_handle().clone(), move |config| {
        local::connect(&config, &folder)
    })
    .await
}

#[tauri::command]
pub async fn disconnect_campus(app: tauri::AppHandle) -> Result<(), String> {
    access(app, |config| local::disconnect(&config)).await
}

#[tauri::command]
pub async fn campus_index(app: tauri::AppHandle) -> Result<CampusIndex, String> {
    access(app, |config| local::index(&config)).await
}

#[tauri::command]
pub async fn campus_report(app: tauri::AppHandle, date: String) -> Result<Report, String> {
    access(app, move |config| {
        let folder = local::load(&config)?.ok_or("请先选择校园日报文件夹")?;
        local::read_report(&folder, &date)
    })
    .await
}

#[cfg(test)]
mod tests;
