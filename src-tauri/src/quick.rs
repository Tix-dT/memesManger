use crate::{
    clipboard::copy_meme_to_clipboard,
    commands::get_settings,
    contract::{ChatSendKey, Meme, MemeSort, Phrase, PhraseResult, Settings},
    storage::{message, sort_matches, AppState},
};
use std::{
    num::NonZeroUsize,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow};
use tokio::time::sleep;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

#[tauri::command]
pub fn search_memes(
    state: State<AppState>,
    query: String,
    limit: Option<NonZeroUsize>,
) -> Vec<Meme> {
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let library = state.lock().unwrap();
    let matches = library
        .memes
        .iter()
        .filter(|meme| meme.search.matches(&terms));
    sort_matches(matches, Meme::rank, MemeSort::Smart, limit)
        .cloned()
        .collect()
}

#[tauri::command]
pub fn search_phrases(
    state: State<AppState>,
    query: String,
    limit: Option<NonZeroUsize>,
) -> Vec<PhraseResult> {
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let library = state.lock().unwrap();
    let matches = library
        .phrases
        .iter()
        .filter(|phrase| phrase.search.matches(&terms));
    sort_matches(matches, Phrase::rank, MemeSort::Smart, limit)
        .map(|phrase| PhraseResult {
            variant_count: phrase.variants.len(),
            preview: phrase.variants[0].clone(),
            phrase: phrase.clone(),
        })
        .collect()
}

// 只有全局快捷键能在面板抢占焦点前记录聊天窗口，托盘菜单本身会获得焦点。
static PASTE_TARGET: AtomicUsize = AtomicUsize::new(0);

pub fn show_quick(app: &AppHandle, from_hotkey: bool) -> tauri::Result<()> {
    let window = app.get_webview_window("quick").unwrap();
    if from_hotkey && window.is_visible()? {
        return dismiss(app).map(|_| ());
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
    let target = match from_hotkey {
        true => unsafe { GetForegroundWindow().0 as usize },
        false => 0,
    };
    PASTE_TARGET.store(target, Ordering::Relaxed);
    window.show()?;
    window.set_focus()?;
    app.emit_to("quick", "quick:open", serde_json::json!({ "mode": "meme" }))
}

fn dismiss(app: &AppHandle) -> tauri::Result<usize> {
    let window = app.get_webview_window("quick").unwrap();
    let target = PASTE_TARGET.swap(0, Ordering::Relaxed);
    if target != 0 && unsafe { GetForegroundWindow() } == window.hwnd()? {
        unsafe {
            let _ = SetForegroundWindow(HWND(target as _));
        }
    }
    window.hide()?;
    Ok(target)
}

#[tauri::command]
pub fn hide_quick_window(app: AppHandle) -> Result<(), String> {
    dismiss(&app).map(|_| ()).map_err(message)
}

fn keyboard_input(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn press(key: VIRTUAL_KEY, ctrl: bool) -> Result<(), String> {
    let mut inputs = Vec::new();
    for modifier in [
        VK_LMENU,
        VK_RMENU,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_LWIN,
        VK_RWIN,
    ] {
        if unsafe { GetAsyncKeyState(modifier.0.into()) } < 0 {
            let flags = match modifier {
                VK_RMENU | VK_RCONTROL | VK_LWIN | VK_RWIN => {
                    KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY
                }
                _ => KEYEVENTF_KEYUP,
            };
            inputs.push(keyboard_input(modifier, flags));
        }
    }
    if ctrl {
        inputs.push(keyboard_input(VK_LCONTROL, KEYBD_EVENT_FLAGS::default()));
    }
    inputs.push(keyboard_input(key, KEYBD_EVENT_FLAGS::default()));
    inputs.push(keyboard_input(key, KEYEVENTF_KEYUP));
    if ctrl {
        inputs.push(keyboard_input(VK_LCONTROL, KEYEVENTF_KEYUP));
    }
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(format!(
            "Windows 模拟按键失败：已写入 {sent}/{} 个事件",
            inputs.len()
        ));
    }
    Ok(())
}

async fn finish(app: AppHandle, settings: Settings, instant_send: bool) -> Result<(), String> {
    let target = dismiss(&app).map_err(message)?;
    if !settings.auto_paste && !instant_send {
        return Ok(());
    }
    let focus_changed = || target != 0 && unsafe { GetForegroundWindow().0 as usize } != target;
    sleep(Duration::from_millis(settings.paste_delay_ms.into())).await;
    if focus_changed() {
        return Ok(());
    }
    press(VK_V, true)?;
    if instant_send {
        sleep(Duration::from_millis(settings.send_delay_ms.into())).await;
        if focus_changed() {
            return Ok(());
        }
        press(
            VK_RETURN,
            matches!(settings.chat_send_key, ChatSendKey::CtrlEnter),
        )?;
    }
    Ok(())
}

#[tauri::command]
pub async fn execute_quick_meme(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
    instant_send: bool,
) -> Result<(), String> {
    copy_meme_to_clipboard(app.clone(), window, state.clone(), id)?;
    finish(app, get_settings(state), instant_send).await
}

#[tauri::command]
pub async fn execute_quick_phrase(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
    instant_send: bool,
) -> Result<(), String> {
    let owner = window.hwnd().map_err(message)?;
    state.lock().unwrap().copy_phrase(&app, owner.0, &id)?;
    finish(app, get_settings(state), instant_send).await
}
