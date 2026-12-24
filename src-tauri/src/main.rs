#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod clipboard;
mod commands;
pub mod contract;
mod import;
mod phrases;
mod quick;
mod scan;
mod shortcuts;
mod storage;

use notify_debouncer_mini::{new_debouncer, notify::RecursiveMode, DebounceEventResult};
use std::time::Duration;
use storage::{AppState, Library};
use tauri_plugin_dialog::DialogExt;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, WebviewWindowBuilder,
};

fn show_main(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.show()?;
        window.unminimize()?;
        return window.set_focus();
    }

    // WebView2 不能在同步托盘回调中创建窗口。
    let app = app.clone();
    std::thread::spawn(move || {
        let main = app
            .config()
            .app
            .windows
            .iter()
            .find(|w| w.label == "main")
            .unwrap();
        WebviewWindowBuilder::from_config(&app, main)
            .and_then(|builder| builder.build())
            .expect("无法重建主界面");
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(shortcuts::handle)
                .build(),
        )
        .on_window_event(|window, event| {
            if let ("quick", tauri::WindowEvent::CloseRequested { api, .. }) =
                (window.label(), event)
            {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    eprintln!("隐藏快捷面板失败：{error}");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_categories,
            commands::create_category,
            commands::rename_category,
            commands::delete_category,
            commands::list_memes,
            commands::rescan_library,
            import::import_meme_files,
            import::import_meme_url,
            clipboard::import_meme_from_clipboard,
            commands::update_meme,
            commands::delete_meme,
            clipboard::copy_meme_to_clipboard,
            commands::get_settings,
            commands::update_settings,
            commands::save_float_position,
            commands::open_data_dir,
            phrases::list_phrases,
            phrases::upsert_phrase,
            phrases::delete_phrase,
            quick::search_memes,
            quick::search_phrases,
            quick::execute_quick_meme,
            quick::execute_quick_phrase,
            quick::hide_quick_window,
            shortcuts::reload_global_shortcuts,
            ai::classify_meme_with_ai,
            ai::test_ai_connection,
        ])
        .setup(|app| {
            let (mut library, records) = Library::open(app.path().app_local_data_dir()?)?;
            let images = library.root.join("memes");
            app.asset_protocol_scope().allow_directory(&images, true)?;
            let float = app.get_webview_window("float").unwrap();
            if let (Some(x), Some(y)) = (library.settings.float_x, library.settings.float_y) {
                let monitor = float
                    .monitor_from_point(x.into(), y.into())?
                    .or(float.primary_monitor()?);
                if let Some(monitor) = monitor {
                    let area = monitor.work_area();
                    let size = float.outer_size()?;
                    let right = area.position.x + area.size.width.saturating_sub(size.width) as i32;
                    let bottom =
                        area.position.y + area.size.height.saturating_sub(size.height) as i32;
                    float.set_position(tauri::PhysicalPosition::new(
                        x.clamp(area.position.x, right),
                        y.clamp(area.position.y, bottom),
                    ))?;
                }
            }
            if let Err(error) =
                library.apply_shortcuts(app.handle(), library.settings.clone(), false)
            {
                app.dialog()
                    .message(error)
                    .title("全局快捷键未启用")
                    .show(|_| {});
            }
            app.manage(AppState::new(library));
            let handle = app.handle().clone();
            let mut watcher = new_debouncer(
                Duration::from_millis(500),
                move |events: DebounceEventResult| {
                    let batch = match events {
                        Ok(batch) => batch,
                        Err(error) => {
                            eprintln!("监听表情目录失败：{error}");
                            return;
                        }
                    };
                    let state = handle.state::<AppState>();
                    let mut library = state.lock().unwrap();
                    if let Err(error) = library.rescan(&handle, Some(batch)) {
                        eprintln!("同步表情目录失败：{error}");
                    }
                },
            )?;
            {
                let state = app.state::<AppState>();
                let mut library = state.lock().unwrap();
                watcher.watcher().watch(&images, RecursiveMode::Recursive)?;
                library.scan(records, None)?;
            }
            app.manage(watcher);

            let open = MenuItem::with_id(app, "open", "打开主界面", true, None::<&str>)?;
            let exit = MenuItem::with_id(app, "exit", "退出", true, None::<&str>)?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("表情管家")
                .menu(&Menu::with_items(app, &[&open, &exit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main(app).expect("无法打开主界面"),
                    "exit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle()).expect("无法打开主界面");
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("无法启动表情管家");
}
