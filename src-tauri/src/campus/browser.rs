//! Launch a validated campus article or Bilibili video. No shell, PATH lookup or WebView-provided flags.
use std::{
    path::PathBuf,
    process::{Command, Stdio},
};
use windows::Win32::{
    System::Com::CoTaskMemFree,
    UI::Shell::{
        FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
    },
};

fn installed_chrome() -> Option<PathBuf> {
    [FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86]
        .iter()
        .find_map(|id| {
            // Windows owns the folder lookup. Copy the string before freeing the allocation.
            let folder = unsafe {
                let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
                let copy = raw.to_string();
                CoTaskMemFree(Some(raw.0.cast()));
                copy.ok()?
            };
            let exe = PathBuf::from(folder).join(r"Google\Chrome\Application\chrome.exe");
            (exe.is_absolute() && exe.is_file()).then_some(exe)
        })
}

fn chrome_command(url: &str, locate: impl FnOnce() -> Option<PathBuf>) -> Result<Command, String> {
    if !super::valid_url(url) {
        return Err("原文链接无效，请重新检查日报。".into());
    }
    build_command(url, locate)
}

fn build_command(url: &str, locate: impl FnOnce() -> Option<PathBuf>) -> Result<Command, String> {
    let exe = locate().ok_or("未在系统安装目录找到 Chrome，请复制链接到浏览器打开。")?;
    let mut cmd = Command::new(exe);
    cmd.arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

#[tauri::command]
pub async fn open_campus_original(url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || launch(chrome_command(&url, installed_chrome)?))
        .await
        .map_err(|_| "启动 Chrome 的操作中断，请重试。".to_owned())?
}

pub(crate) fn open_video(url: &tauri::Url) -> Result<(), String> {
    if url.host_str() != Some("www.bilibili.com") {
        return Err("视频链接无效".into());
    }
    launch(build_command(url.as_str(), installed_chrome)?)
}

fn launch(mut cmd: Command) -> Result<(), String> {
    let mut child = cmd.spawn().map_err(|e| {
        let code = e
            .raw_os_error()
            .map(|v| format!("（系统错误 {v}）"))
            .unwrap_or_default();
        format!("无法启动 Chrome{code}，请复制链接到浏览器打开。")
    })?;
    // Existing Chrome may accept the tab and exit normally. Detect a startup crash
    // off the UI thread, but never wait for the user to close a working browser.
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(format!(
                    "Chrome 启动后异常退出（{:#010X}），请复制链接手动打开。",
                    status.code().unwrap_or(-1) as u32
                ))
            }
            Ok(None) => (),
            Err(_) => return Err("无法确认 Chrome 的启动状态，请检查浏览器或复制链接。".into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "https://nbw.sztu.edu.cn/info/1001/12345.htm";

    #[test]
    fn passes_one_argument_to_a_fixed_executable() {
        let exe = PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe");
        let cmd = chrome_command(EXAMPLE, || Some(exe.clone())).unwrap();
        assert_eq!(cmd.get_program(), exe.as_os_str());
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), [EXAMPLE]);
        assert!(chrome_command(EXAMPLE, || None)
            .unwrap_err()
            .contains("复制链接"));
    }

    #[test]
    fn rejects_non_articles_before_browser_lookup() {
        for url in [
            "--new-window",
            "https://nbw.sztu.edu.cn/info/a --new-window",
            "https://nbw.sztu.edu.cn/info/a?next=x",
            "https://nbw.sztu.edu.cn/info/../login",
            "https://nbw.sztu.edu.cn.example.org/info/1/2.htm",
            "https://openai.com/",
            "file:///C:/test",
        ] {
            assert!(chrome_command(url, || panic!("unexpected lookup")).is_err());
        }
    }

    #[test]
    #[ignore = "launches installed Chrome headlessly with a temporary offline profile"]
    fn chrome_receives_synthetic_article_offline() {
        let launch = chrome_command(EXAMPLE, installed_chrome).unwrap();
        let profile = std::env::temp_dir().join(format!("tern-chrome-test-{}", std::process::id()));
        std::fs::create_dir(&profile).unwrap();
        // Chrome can return a non-zero status and no DOM on an intentional DNS failure.
        // Check the exact URL in this disposable, isolated browser's own request log.
        let log = profile.join("events.json");
        let output = Command::new(launch.get_program())
            .args([
                "--headless",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-background-networking",
                "--disable-extensions",
                "--no-proxy-server",
                "--host-resolver-rules=MAP * ~NOTFOUND",
                "--dump-dom",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(format!("--log-net-log={}", log.display()))
            .args(launch.get_args())
            .output()
            .unwrap();
        let events = std::fs::read_to_string(log).unwrap_or_else(|e| {
            panic!(
                "Chrome log unavailable ({e}), status {}, system folder {:?}, stderr {}",
                output.status,
                launch.get_program(),
                String::from_utf8_lossy(&output.stderr)
            )
        });
        let _ = std::fs::remove_dir_all(profile);
        assert!(
            events.contains(EXAMPLE),
            "Chrome did not receive the expected URL"
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("ERR_NAME_NOT_RESOLVED")
                || String::from_utf8_lossy(&output.stdout).contains("ERR_NAME_NOT_RESOLVED"),
            "expected offline DNS failure, process status {}",
            output.status
        );
    }
}
