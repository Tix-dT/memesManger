use crate::{
    clipboard::copy_meme_to_clipboard,
    commands::get_settings,
    contract::{ChatSendKey, Meme, PhraseResult, Settings},
    storage::{message, AppState},
};
use std::{num::NonZeroUsize, time::Duration};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tokio::time::sleep;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_V,
};

#[tauri::command]
pub fn search_memes(
    state: State<AppState>,
    query: String,
    limit: Option<NonZeroUsize>,
) -> Vec<Meme> {
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let library = state.lock().unwrap();
    library
        .meme_order
        .iter()
        .map(|&i| &library.memes[i])
        .filter(|meme| meme.search.matches(&terms))
        .take(limit.map_or(9, NonZeroUsize::get))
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
    library
        .phrase_order
        .iter()
        .map(|&i| &library.phrases[i])
        .filter(|phrase| phrase.search.matches(&terms))
        .take(limit.map_or(9, NonZeroUsize::get))
        .map(|phrase| PhraseResult {
            variant_count: phrase.variants.len(),
            preview: phrase.variants[0].clone(),
            phrase: phrase.clone(),
        })
        .collect()
}

#[tauri::command]
pub fn hide_quick_window(app: AppHandle) -> Result<(), String> {
    app.get_webview_window("quick")
        .unwrap()
        .hide()
        .map_err(message)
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
    hide_quick_window(app)?;
    if !settings.auto_paste && !instant_send {
        return Ok(());
    }
    sleep(Duration::from_millis(settings.paste_delay_ms.into())).await;
    press(VK_V, true)?;
    if instant_send {
        sleep(Duration::from_millis(settings.send_delay_ms.into())).await;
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
