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
use storage::{message, AppState, Library};
use tauri::{
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

fn show_main(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_webview_window("main").unwrap();
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

fn set_float_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    let mut settings = commands::get_settings(app.state());
    settings.float_visible = visible;
    commands::update_settings(app.clone(), app.state(), settings).map(|_| ())
}

fn report_error(app: &AppHandle, error: String) {
    app.dialog().message(error).title("表情管家").show(|_| {});
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(shortcuts::handle)
                .build(),
        )
        .on_window_event(|window, event| {
            let app = window.app_handle();
            let result = match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    match window.label() {
                        "float" => set_float_visible(app, false),
                        "quick" => quick::hide_quick_window(app.clone()),
                        _ => window.hide().map_err(message),
                    }
                }
                WindowEvent::Focused(false) if window.label() == "quick" => {
                    window.hide().map_err(message)
                }
                _ => return,
            };
            if let Err(error) = result {
                report_error(app, error);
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
            if library.settings.float_visible {
                float.show()?;
                app.get_webview_window("main").unwrap().set_focus()?;
            }
            if let Err(error) = commands::set_autostart(app.handle(), library.settings.autostart) {
                report_error(app.handle(), error);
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

            let menu = MenuBuilder::new(app)
                .text("open", "打开主界面")
                .text("float", "显示/隐藏悬浮窗")
                .text("quick", "打开快捷面板")
                .text("clipboard", "从剪贴板导入")
                .text("images", "打开表情目录")
                .separator()
                .text("exit", "退出应用")
                .build()?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("表情管家")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| {
                    let result = match event.id().as_ref() {
                        "open" => show_main(app).map_err(message),
                        "float" => app
                            .get_webview_window("float")
                            .unwrap()
                            .is_visible()
                            .map_err(message)
                            .and_then(|visible| set_float_visible(app, !visible)),
                        "quick" => quick::show_quick(app, false).map_err(message),
                        "clipboard" => return shortcuts::import_clipboard(app),
                        "images" => app
                            .opener()
                            .open_path(images.display().to_string(), None::<&str>)
                            .map_err(message),
                        "exit" => return app.exit(0),
                        _ => return,
                    };
                    if let Err(error) = result {
                        report_error(app, error);
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    ) {
                        if let Err(error) = show_main(tray.app_handle()) {
                            report_error(tray.app_handle(), message(error));
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("无法启动表情管家");
}
