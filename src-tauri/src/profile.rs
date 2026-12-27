use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::Manager;

fn select(
    paths: &[PathBuf],
    mut ensure: impl FnMut(&Path) -> std::io::Result<()>,
) -> Result<PathBuf, String> {
    // Never switch away from an existing database silently, or re-enable an older profile.
    let existing = paths.iter().find(|p| p.join("tern.db").is_file());
    let mut errors = vec![];
    for path in paths.iter().filter(|p| existing.is_none_or(|e| e == *p)) {
        match ensure(path) {
            Ok(()) => return Ok(path.clone()),
            Err(e) => errors.push(format!("{}：{e}", path.display())),
        }
    }
    Err(format!(
        "无法使用 Tern 的个人数据目录。\n{}",
        errors.join("\n")
    ))
}

pub fn prepare(app: &tauri::AppHandle) -> Result<(PathBuf, bool), String> {
    let mut dirs = Vec::new();
    if let Ok(dir) = app.path().app_local_data_dir() {
        dirs.push(dir)
    }
    if let Ok(dir) = app.path().local_data_dir() {
        dirs.push(dir.join("Tern").join("Personal"))
    }
    if let Ok(dir) = app.path().home_dir() {
        dirs.push(dir.join(".tern").join("personal"))
    }
    // Portable builds may be run without write access to AppData. Never use
    // the process working directory, which is controlled by the launcher.
    let portable = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("TernData")));
    if let Some(dir) = portable.as_ref() {
        // Explicit opt-in next to the executable. Never read an arbitrary path from a file
        // or quietly create an empty profile when a linked data directory goes missing.
        if dir.with_file_name("use-existing-tern-data").is_file() {
            if !dir.join("EBWebView").is_dir() {
                return Err("找不到已有的 TernData，请检查数据目录链接。".into());
            }
            return Ok((dir.clone(), true));
        }
        dirs.push(dir.clone())
    }
    let profile = select(&dirs, |path| {
        // WebView2 creates this subdirectory on Windows. Check it before building the webview.
        fs::create_dir_all(path.join("EBWebView"))
    })?;
    let is_portable = portable.as_ref() == Some(&profile);
    Ok((profile, is_portable))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handles_access_denied_before_webview_creation() {
        let paths = [
            PathBuf::from("example-main"),
            PathBuf::from("example-backup"),
        ];
        let denied = || std::io::Error::from_raw_os_error(5);
        assert_eq!(
            select(&paths, |p| if p == paths[0] {
                Err(denied())
            } else {
                Ok(())
            })
            .unwrap(),
            paths[1]
        );
        assert_eq!(select(&paths, |_| Ok(())).unwrap(), paths[0]);
        let error = select(&paths, |_| Err(denied())).unwrap_err();
        assert!(error.contains("example-main") && error.contains("example-backup"));
    }
}
