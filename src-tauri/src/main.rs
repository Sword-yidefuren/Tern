#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod bili;
mod campus;
mod intelligence;
mod provider;
mod news;
mod profile;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

struct HideOnClose(AtomicBool);
#[tauri::command]
fn close_behavior(hide: bool, state: tauri::State<HideOnClose>) {
    state.0.store(hide, Ordering::Relaxed);
}
#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0)
}

fn bring_back(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn reference_url(url: &str) -> Result<tauri::Url, String> {
    if url.len() > 4096
        || !url.starts_with("https://")
        || url.contains(['\\', '"'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("链接无效".into());
    }
    let u = tauri::Url::parse(url).map_err(|_| "链接无效")?;
    let allowed = match u.host_str() {
        Some("nbw.sztu.edu.cn") => campus::valid_url(url),
        Some("www.bilibili.com") => {
            let path = u.path().strip_prefix("/zh-Hans").unwrap_or(u.path());
            u.fragment().is_none() && u.query().is_none_or(|query| {
                query.strip_prefix("t=").is_some_and(|sec| {
                    sec.bytes().all(|b| b.is_ascii_digit()) && sec.parse::<u32>().is_ok()
                })
            }) && path.strip_prefix("/video/BV").is_some_and(|id| {
                let id = id.strip_suffix('/').unwrap_or(id);
                id.len() == 10 && id.bytes().all(|b| b.is_ascii_alphanumeric())
            })
        }
        Some(
            "learn.chatgpt.com"
            | "help.openai.com"
            | "openai.com"
            | "www.openai.com"
            | "antigravity.google"
            | "github.com"
            | "latent.space"
            | "developers.openai.com",
        ) => true,
        _ => false,
    };
    if u.scheme() != "https"
        || !allowed
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
    {
        return Err("不支持的链接".into());
    }
    Ok(u)
}

#[tauri::command]
async fn open_reference(url: String) -> Result<(), String> {
    let u = reference_url(&url)?;
    tauri::async_runtime::spawn_blocking(move || open_browser(u))
        .await
        .map_err(|_| "打开浏览器中断".to_owned())?
}

fn open_browser(u: tauri::Url) -> Result<(), String> {
    if u.host_str() == Some("www.bilibili.com") {
        return campus::browser::open_video(&u);
    }
    let wide: Vec<u16> = u.as_str().encode_utf16().chain([0]).collect();
    // ShellExecute receives only a normalized, allowlisted HTTPS URL, not a command line.
    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::w!("open"),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if result as isize <= 32 {
        return Err("无法打开浏览器".into());
    }
    Ok(())
}
const FLAGS: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

#[cfg(test)]
#[test]
fn video_links_allow_only_time_offsets() {
    for suffix in ["", "?t=0", "?t=268"] {
        assert!(reference_url(&format!("https://www.bilibili.com/video/BV1MSSMz1ETi/{suffix}")).is_ok());
    }
    for suffix in ["?t=-1","?t=5&next=x","?t=", "#other","?next=x"] {
        assert!(reference_url(&format!("https://www.bilibili.com/video/BV1MSSMz1ETi/{suffix}")).is_err());
    }
}

#[cfg(test)]
#[test]
fn packaged_context_has_main_window_and_icon() {
    let ctx: tauri::Context<tauri::Wry> = tauri::generate_context!();
    let window = &ctx.config().app.windows[0];
    assert_eq!(window.label, "main");
    assert!(
        !window.create,
        "profile selection must precede WebView2 creation"
    );
    assert!(ctx.default_window_icon().is_some());
    #[cfg(not(debug_assertions))]
    assert!(ctx.assets().get(&"index.html".into()).is_some());
}

fn report_startup_failure(reason: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let message = format!(
        "Tern 启动失败\n\n{}",
        reason.chars().take(1500).collect::<String>()
    );
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    // Even an error before WebView2 is ready must be visible in the GUI build.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            windows_sys::w!("Tern"),
            MB_ICONERROR | MB_OK,
        );
    }
}

fn main() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        let reason = info.payload_as_str().unwrap_or("应用初始化时发生异常。");
        report_startup_failure(reason);
    }));
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            bring_back(app)
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(FLAGS)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .manage(HideOnClose(AtomicBool::new(true)))
        .setup(|app| {
            let (profile, _) = profile::prepare(app.handle())?;
            app.manage(intelligence::DataRoot(profile.clone()));
            let config = &app.config().app.windows[0];
            bili::start(app.handle(), &profile);
            let main = tauri::WebviewWindowBuilder::from_config(app, config)?
                .data_directory(profile.clone())
                .build()
                .map_err(|e| format!("无法创建窗口：{e}\n数据目录：{}", profile.display()))?;
            // The primary window must not depend on successful frontend IPC to appear.
            main.show()?;
            let show = MenuItem::with_id(app, "open", "打开 Tern", true, None::<&str>)?;
            let refresh = MenuItem::with_id(app, "refresh-news", "检查新情报", true, None::<&str>)?;
            let exit = MenuItem::with_id(app, "exit", "退出 Tern", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &refresh, &exit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Tern · 个人信息中心")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => bring_back(app),
                    "exit" => app.exit(0),
                    "refresh-news" => {
                        let _ = app.emit("refresh-news", ());
                    }
                    _ => (),
                })
                .on_tray_icon_event(|tray, e| {
                    if matches!(
                        e,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        bring_back(tray.app_handle())
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                let _ = w.app_handle().save_window_state(FLAGS);
                if w.state::<HideOnClose>().0.load(Ordering::Relaxed) && w.hide().is_ok() {
                    api.prevent_close()
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            close_behavior,
            quit,
            open_reference,
            provider::ds_configured,
            provider::ds_save_key,
            provider::ds_delete_key,
            provider::open_web,
            intelligence::ds_brief,
            intelligence::ds_usage,
            campus::pick_campus_folder,
            campus::disconnect_campus,
            campus::campus_index,
            campus::campus_report,
            campus::browser::open_campus_original,
            bili::bili_sync,
            bili::bili_chapters,
            bili::test_notification,
            news::fetch_news
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            report_startup_failure(&e.to_string());
            std::process::exit(1)
        });
}
