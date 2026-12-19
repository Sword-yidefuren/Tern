#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agy;
mod codex;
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
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            bring_back(app)
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(FLAGS)
                .build(),
        )
        .manage(HideOnClose(AtomicBool::new(true)))
        .setup(|app| {
            app.manage(sources::Sources::new(app.path().app_local_data_dir()?));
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
            sources::refresh
        ])
        .run(tauri::generate_context!())
        .expect("Tern failed to start");
}
