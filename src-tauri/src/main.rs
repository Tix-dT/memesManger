#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod clipboard;
mod commands;
pub mod contract;
mod drag_drop;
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
    AppHandle, Emitter, Manager, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
    WindowsAndMessaging::{
        GetSystemMetrics, SetWindowPos, SM_SWAPBUTTON, SWP_NOACTIVATE, SWP_NOZORDER,
    },
};

fn show_main(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_webview_window("main").unwrap();
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

#[tauri::command]
fn open_main_window(app: AppHandle) -> Result<(), String> {
    show_main(&app).map_err(message)
}

fn set_float_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    let mut settings = commands::get_settings(app.state());
    settings.float_visible = visible;
    commands::update_settings(app.clone(), app.state(), settings).map(|_| ())
}

#[tauri::command]
async fn drag_float_window(window: tauri::WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(message)?;
    // Windows 启动原生拖动后立即返回，松键后才能读取最终位置。
    let button = match unsafe { GetSystemMetrics(SM_SWAPBUTTON) } {
        0 => VK_LBUTTON,
        _ => VK_RBUTTON,
    };
    while unsafe { GetAsyncKeyState(button.0.into()) } < 0 {
        tokio::time::sleep(Duration::from_millis(16)).await;
    }
    Ok(())
}

#[tauri::command]
fn set_float_bounds(
    window: tauri::WebviewWindow,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(message)?;
    // 右侧把手展开时同时移动和缩放，让拖入的文件始终留在窗口内。
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    }
    .map_err(message)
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
                WindowEvent::Destroyed if window.label() == "quick" => return quick::detach(),
                WindowEvent::Destroyed => return drag_drop::detach(window.label()),
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    match window.label() {
                        "float" => set_float_visible(app, false),
                        "quick" => quick::dismiss(app).map(|_| ()).map_err(message),
                        _ => window.hide().map_err(message),
                    }
                }
                WindowEvent::Focused(false) if window.label() == "quick" => quick::handle_blur(app),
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
            drag_drop::attach_drop_target,
            drag_drop::start_meme_drag,
            open_main_window,
            drag_float_window,
            set_float_bounds,
            commands::open_data_dir,
            phrases::list_phrases,
            phrases::upsert_phrase,
            phrases::delete_phrase,
            quick::search_memes,
            quick::search_phrases,
            quick::execute_quick_meme,
            quick::execute_quick_phrase,
            quick::hide_quick_window,
            quick::focus_quick_window,
            shortcuts::reload_global_shortcuts,
            ai::classify_meme_with_ai,
            ai::list_ai_models,
            ai::test_ai_connection,
            ai::test_ai_image,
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
                    let size =
                        tauri::LogicalSize::new(64, 64).to_physical::<u32>(monitor.scale_factor());
                    let right = area.position.x + area.size.width.saturating_sub(size.width) as i32;
                    let bottom =
                        area.position.y + area.size.height.saturating_sub(size.height) as i32;
                    float.set_position(tauri::PhysicalPosition::new(
                        x.clamp(area.position.x, right),
                        y.clamp(area.position.y, bottom),
                    ))?;
                }
            }
            let main = app.get_webview_window("main").unwrap();
            if library.settings.float_visible {
                float.show()?;
                drag_drop::attach_drop_target(float)?;
                main.set_focus()?;
            }
            drag_drop::attach_drop_target(main)?;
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
                .text("reset_float", "重置悬浮窗位置")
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
                        "reset_float" => set_float_visible(app, true)
                            .and_then(|_| app.emit_to("float", "float:reset", ()).map_err(message)),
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
