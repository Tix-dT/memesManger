use crate::{
    clipboard::import_meme_from_clipboard,
    contract::Settings,
    storage::{message, AppState, Library},
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

fn toggle_quick(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_webview_window("quick").unwrap();
    if window.is_visible()? {
        return window.hide();
    }
    let cursor = window.cursor_position()?;
    if let Some(monitor) = window.monitor_from_point(cursor.x, cursor.y)? {
        let area = monitor.work_area();
        let size = window.outer_size()?;
        window.set_position(PhysicalPosition::new(
            area.position.x + (area.size.width.saturating_sub(size.width) / 2) as i32,
            area.position.y + (area.size.height.saturating_sub(size.height) / 2) as i32,
        ))?;
    }
    window.show()?;
    window.set_focus()?;
    app.emit_to("quick", "quick:open", serde_json::json!({ "mode": "meme" }))
}

pub fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let state = app.state::<AppState>();
    if state.lock().unwrap().shortcuts.first() == Some(shortcut) {
        if let Err(error) = toggle_quick(app) {
            eprintln!("切换快捷面板失败：{error}");
        }
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = import_meme_from_clipboard(app.clone(), app.state(), None).await {
            eprintln!("快捷键导入剪贴板失败：{error}");
        }
    });
}

impl Library {
    pub fn apply_shortcuts(
        &mut self,
        app: &AppHandle,
        settings: Settings,
        persist: bool,
    ) -> Result<(), String> {
        let parse = |name: &str| {
            name.parse::<Shortcut>()
                .map_err(|e| format!("快捷键 {name} 无效：{e}"))
        };
        let quick = parse(&settings.quick_hotkey)?;
        let clipboard = parse(&settings.clipboard_hotkey)?;
        if quick == clipboard {
            return Err("面板和剪贴板不能使用相同的快捷键".into());
        }

        let manager = app.global_shortcut();
        let mut added = Vec::new();
        // 先占用新组合，注册或保存失败时保留旧组合。两个快捷键也可以互换。
        for (key, name) in [
            (quick, &settings.quick_hotkey),
            (clipboard, &settings.clipboard_hotkey),
        ] {
            if self.shortcuts.contains(&key) {
                continue;
            }
            if let Err(error) = manager.register(key) {
                manager.unregister_multiple(added).map_err(message)?;
                return Err(format!("无法注册快捷键 {name}：{error}"));
            }
            added.push(key);
        }
        if persist {
            if let Err(error) = self.save_settings(settings) {
                manager.unregister_multiple(added).map_err(message)?;
                return Err(message(error));
            }
        }
        let previous = std::mem::replace(&mut self.shortcuts, vec![quick, clipboard]);
        for key in previous {
            if !self.shortcuts.contains(&key) {
                manager
                    .unregister(key)
                    .map_err(|e| format!("无法注销快捷键 {key}：{e}"))?;
            }
        }
        Ok(())
    }
}

#[tauri::command]
pub fn reload_global_shortcuts(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let mut library = state.lock().unwrap();
    let file = std::fs::File::open(library.root.join("settings.json")).map_err(message)?;
    let saved: Settings = serde_json::from_reader(file).map_err(message)?;
    library.apply_shortcuts(&app, saved.clone(), false)?;
    library.settings.quick_hotkey = saved.quick_hotkey;
    library.settings.clipboard_hotkey = saved.clipboard_hotkey;
    app.emit("settings:changed", &library.settings)
        .map_err(message)
}
