#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agy;
mod codex;
mod profile;
mod news;
mod sources;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

#[derive(Serialize, Deserialize, Debug)]
pub struct Snapshot {
    pub groups: Vec<Group>,
    pub resets: Option<u32>,
    pub expires: Option<i64>,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Group {
    pub name: String,
    pub short: Option<Window>,
    pub week: Option<Window>,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Window {
    pub remaining: f64,
    pub reset: Option<i64>,
}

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

#[tauri::command]
fn open_reference(url: String) -> Result<(), String> {
    let u = tauri::Url::parse(&url).map_err(|_| "链接无效")?;
    if u.scheme() != "https"
        || !matches!(
            u.host_str(),
            Some(
                "learn.chatgpt.com"
                    | "help.openai.com"
                    | "antigravity.google"
                    | "github.com"
                    | "latent.space"
                    | "developers.openai.com"
            )
        )
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
    {
        return Err("不支持的链接".into());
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
            let (profile, portable) = profile::prepare(app.handle())?;
            app.manage(sources::Sources::new(profile.clone(), portable));
            let config = &app.config().app.windows[0];
            let main = tauri::WebviewWindowBuilder::from_config(app, config)?
                .data_directory(profile.clone())
                .build()
                .map_err(|e| format!("无法创建窗口：{e}\n数据目录：{}", profile.display()))?;
            // The primary window must not depend on successful frontend IPC to appear.
            main.show()?;
            let show = MenuItem::with_id(app, "open", "打开 Tern", true, None::<&str>)?;
            let refresh = MenuItem::with_id(app, "refresh", "刷新订阅额度", true, None::<&str>)?;
            let exit = MenuItem::with_id(app, "exit", "退出 Tern", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &refresh, &exit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Tern · 个人 AI 情报站")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => bring_back(app),
                    "exit" => app.exit(0),
                    "refresh" => {
                        let _ = app.emit("refresh-quota", ());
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
            sources::sources,
            sources::pick,
            sources::connect,
            sources::disconnect,
            sources::refresh,
            news::fetch_news
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            report_startup_failure(&e.to_string());
            std::process::exit(1)
        });
}
