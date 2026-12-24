use crate::{
    clipboard::copy_meme_to_clipboard,
    commands::get_settings,
    contract::{ChatSendKey, Meme, MemeSort, Phrase, PhraseResult, Settings},
    storage::{message, sort_matches, AppState},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    num::NonZeroUsize,
    sync::atomic::{AtomicU8, AtomicUsize, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow};
use tokio::{sync::oneshot, time::sleep};
use windows::{
    core::{Owned, BOOL},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::PtInRect,
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, SendInput, ToUnicode, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
                KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_BACK,
                VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN,
                VK_MENU, VK_OEM_1, VK_OEM_102, VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6,
                VK_OEM_7, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS, VK_RCONTROL,
                VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB,
                VK_UP, VK_V,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                CallNextHookEx, EnumChildWindows, GetForegroundWindow, GetWindowLongPtrW,
                GetWindowRect, PostMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
                SetWindowsHookExW, ShowWindow, GWL_EXSTYLE, HC_ACTION, HHOOK, HWND_TOPMOST,
                KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, LLKHF_INJECTED, MA_NOACTIVATE, MSLLHOOKSTRUCT,
                SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP,
                WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEACTIVATE,
                WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP, WS_EX_NOACTIVATE,
            },
        },
    },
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

const HIDDEN: u8 = 0;
const NO_ACTIVATE: u8 = 1;
const FOCUSED: u8 = 2;
const WM_QUICK_INPUT: u32 = WM_APP + 0x51;

static MODE: AtomicU8 = AtomicU8::new(HIDDEN);
static PASTE_TARGET: AtomicUsize = AtomicUsize::new(0);

enum PanelInput {
    Dismiss,
    Named {
        name: &'static str,
        shift: bool,
    },
    Digit {
        digit: char,
        alt: bool,
    },
    Text {
        key: char,
        vk: VIRTUAL_KEY,
        shift: bool,
    },
}

impl PanelInput {
    fn dispatch(self, app: &AppHandle) -> tauri::Result<()> {
        let (key, code, alt, shift) = match self {
            Self::Dismiss => return dismiss(app).map(|_| ()),
            Self::Named { name, shift } => (name.to_owned(), name.to_owned(), false, shift),
            Self::Digit { digit, alt } => (digit.to_string(), format!("Digit{digit}"), alt, false),
            Self::Text { key, vk, shift } => {
                let code = match vk {
                    VK_SPACE => "Space",
                    VK_OEM_1 => "Semicolon",
                    VK_OEM_PLUS => "Equal",
                    VK_OEM_COMMA => "Comma",
                    VK_OEM_MINUS => "Minus",
                    VK_OEM_PERIOD => "Period",
                    VK_OEM_2 => "Slash",
                    VK_OEM_3 => "Backquote",
                    VK_OEM_4 => "BracketLeft",
                    VK_OEM_5 => "Backslash",
                    VK_OEM_6 => "BracketRight",
                    VK_OEM_7 => "Quote",
                    VK_OEM_102 => "IntlBackslash",
                    _ => &format!("Key{}", char::from(vk.0 as u8)),
                };
                (key.to_string(), code.to_owned(), false, shift)
            }
        };
        app.emit_to(
            "quick",
            "quick:key",
            serde_json::json!({ "key": key, "code": code, "alt": alt, "shift": shift }),
        )
    }
}

struct Hooks {
    app: AppHandle,
    root: HWND,
    windows: Vec<HWND>,
    _keyboard: Owned<HHOOK>,
    _mouse: Owned<HHOOK>,
    swallowed: [bool; 256],
    pending: VecDeque<PanelInput>,
}

thread_local! {
    static HOOKS: RefCell<Option<Hooks>> = const { RefCell::new(None) };
}

impl Drop for Hooks {
    fn drop(&mut self) {
        for &hwnd in &self.windows {
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(quick_proc), 1);
            }
        }
        // Owned<HHOOK> 随后在安装线程调用 UnhookWindowsHookEx。
    }
}

unsafe extern "system" fn quick_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE && MODE.load(Ordering::Relaxed) == NO_ACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if msg == WM_QUICK_INPUT {
        let event = HOOKS.with_borrow_mut(|hooks| {
            let hooks = hooks.as_mut()?;
            Some((hooks.app.clone(), hooks.pending.pop_front()?))
        });
        if let Some((app, input)) = event {
            if let Err(error) = input.dispatch(&app) {
                eprintln!("处理快捷面板输入失败：{error}");
            }
        }
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

impl Hooks {
    // 低级钩子也运行在主线程，直接 run_on_main_thread 会在回调内同步执行。
    fn post(&mut self, input: PanelInput) -> bool {
        if unsafe { PostMessageW(Some(self.root), WM_QUICK_INPUT, WPARAM(0), LPARAM(0)) }.is_err() {
            return false;
        }
        self.pending.push_back(input);
        true
    }

    fn key_down(&mut self, kb: &KBDLLHOOKSTRUCT) -> bool {
        let vk = VIRTUAL_KEY(kb.vkCode as u16);
        let pressed = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0.into()) < 0 };
        if pressed(VK_CONTROL) || pressed(VK_LWIN) || pressed(VK_RWIN) {
            return false;
        }
        let alt = kb.flags.contains(LLKHF_ALTDOWN) || pressed(VK_MENU);
        let shift = pressed(VK_SHIFT);
        if alt && vk == VK_TAB {
            self.post(PanelInput::Dismiss);
            return false;
        }
        if alt && (shift || !(0x31..=0x39).contains(&kb.vkCode)) {
            return false;
        }
        let name = match vk {
            VK_ESCAPE => return self.post(PanelInput::Dismiss),
            VK_RETURN => "Enter",
            VK_BACK => "Backspace",
            VK_UP => "ArrowUp",
            VK_DOWN => "ArrowDown",
            VK_LEFT => "ArrowLeft",
            VK_RIGHT => "ArrowRight",
            VIRTUAL_KEY(0x30..=0x39) if !shift => {
                return self.post(PanelInput::Digit {
                    digit: char::from(vk.0 as u8),
                    alt,
                });
            }
            VK_SPACE | VK_OEM_102 | VIRTUAL_KEY(0x41..=0x5a | 0xba..=0xc0 | 0xdb..=0xde) => {
                let mut state = [0u8; 256];
                if shift {
                    state[VK_SHIFT.0 as usize] = 0x80;
                }
                let mut chars = [0u16; 4];
                // 位 2 让 ToUnicode 不改变系统的死键状态。
                let count =
                    unsafe { ToUnicode(kb.vkCode, kb.scanCode, Some(&state), &mut chars, 4) };
                if count <= 0 {
                    return false;
                }
                return match char::decode_utf16(chars).next() {
                    Some(Ok(key)) if !key.is_control() => {
                        self.post(PanelInput::Text { key, vk, shift })
                    }
                    _ => false,
                };
            }
            _ => return false,
        };
        self.post(PanelInput::Named { name, shift })
    }

    fn intercept(&mut self, msg: u32, kb: &KBDLLHOOKSTRUCT) -> bool {
        let index = kb.vkCode as usize;
        match msg {
            WM_KEYUP | WM_SYSKEYUP => std::mem::take(&mut self.swallowed[index]),
            WM_KEYDOWN | WM_SYSKEYDOWN if self.key_down(kb) => {
                self.swallowed[index] = true;
                true
            }
            _ => false,
        }
    }
}

unsafe extern "system" fn keyboard_hook(n: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if n == HC_ACTION as i32 {
        let kb = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        if !kb.flags.contains(LLKHF_INJECTED)
            && HOOKS.with_borrow_mut(|hooks| {
                hooks.as_mut().is_some_and(|h| h.intercept(wp.0 as u32, kb))
            })
        {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, n, wp, lp) }
}

unsafe extern "system" fn mouse_hook(n: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if n == HC_ACTION as i32
        && matches!(
            wp.0 as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN
        )
    {
        HOOKS.with_borrow_mut(|hooks| {
            if let Some(hooks) = hooks {
                let mut rect = RECT::default();
                unsafe {
                    if GetWindowRect(hooks.root, &mut rect).is_ok()
                        && !PtInRect(&rect, (*(lp.0 as *const MSLLHOOKSTRUCT)).pt).as_bool()
                    {
                        hooks.post(PanelInput::Dismiss);
                    }
                }
            }
        });
    }
    unsafe { CallNextHookEx(None, n, wp, lp) }
}

fn set_no_activate(hwnd: HWND, enabled: bool) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flag = WS_EX_NOACTIVATE.0 as isize;
        let style = match enabled {
            true => style | flag,
            false => style & !flag,
        };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
    }
}

fn show_without_focus(
    app: &AppHandle,
    root: HWND,
    position: PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
) -> windows::core::Result<()> {
    unsafe extern "system" fn attach(hwnd: HWND, param: LPARAM) -> BOOL {
        unsafe {
            if SetWindowSubclass(hwnd, Some(quick_proc), 1, 0).as_bool() {
                (*(param.0 as *mut Vec<HWND>)).push(hwnd);
            }
        }
        true.into()
    }

    unsafe {
        let mut hooks = Hooks {
            app: app.clone(),
            root,
            windows: vec![root],
            _keyboard: Owned::new(SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(keyboard_hook),
                None,
                0,
            )?),
            _mouse: Owned::new(SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0)?),
            swallowed: [false; 256],
            pending: VecDeque::with_capacity(16),
        };
        set_no_activate(root, true);
        SetWindowSubclass(root, Some(quick_proc), 1, 0).ok()?;
        let _ = EnumChildWindows(
            Some(root),
            Some(attach),
            LPARAM(&mut hooks.windows as *mut _ as isize),
        );
        MODE.store(NO_ACTIVATE, Ordering::Relaxed);
        SetWindowPos(
            root,
            Some(HWND_TOPMOST),
            position.x,
            position.y,
            size.width as i32,
            size.height as i32,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        )?;
        HOOKS.set(Some(hooks));
    }
    Ok(())
}

fn focus(window: &WebviewWindow) -> tauri::Result<()> {
    MODE.store(FOCUSED, Ordering::Relaxed);
    HOOKS.take();
    set_no_activate(window.hwnd()?, false);
    // SetWindowPos 不更新 Tao 的可见标记，切到输入法模式时也要同步后才能聚焦。
    window.show()?;
    window.set_focus()
}

// Windows 快捷键和托盘菜单均由 UI 线程分发。
pub fn show_quick(app: &AppHandle, from_hotkey: bool) -> tauri::Result<()> {
    if MODE.load(Ordering::Relaxed) != HIDDEN {
        dismiss(app)?;
        if from_hotkey {
            return Ok(());
        }
    }
    let window = app.get_webview_window("quick").unwrap();
    let cursor = window.cursor_position()?;
    let size = window.outer_size()?;
    let position = match window.monitor_from_point(cursor.x, cursor.y)? {
        Some(monitor) => {
            let area = monitor.work_area();
            PhysicalPosition::new(
                area.position.x + (area.size.width.saturating_sub(size.width) / 2) as i32,
                area.position.y + (area.size.height.saturating_sub(size.height) / 2) as i32,
            )
        }
        None => window.outer_position()?,
    };
    let no_activate = app
        .state::<AppState>()
        .lock()
        .unwrap()
        .settings
        .quick_no_activate;
    let target = match from_hotkey {
        true => unsafe { GetForegroundWindow().0 as usize },
        false => 0,
    };
    PASTE_TARGET.store(target, Ordering::Relaxed);
    match no_activate {
        true => {
            if let Err(error) = show_without_focus(app, window.hwnd()?, position, size) {
                detach();
                return Err(std::io::Error::from(error).into());
            }
        }
        false => {
            window.set_position(position)?;
            focus(&window)?;
        }
    }
    app.emit_to(
        "quick",
        "quick:open",
        serde_json::json!({ "mode": "meme", "noActivate": no_activate }),
    )
}

pub fn detach() {
    MODE.store(HIDDEN, Ordering::Relaxed);
    PASTE_TARGET.store(0, Ordering::Relaxed);
    HOOKS.take();
}

pub fn dismiss(app: &AppHandle) -> tauri::Result<Option<usize>> {
    let mode = MODE.swap(HIDDEN, Ordering::Relaxed);
    if mode == HIDDEN {
        return Ok(None);
    }
    HOOKS.take();
    let target = PASTE_TARGET.swap(0, Ordering::Relaxed);
    let window = app.get_webview_window("quick").unwrap();
    let hwnd = window.hwnd()?;
    if target != 0 && (mode == FOCUSED || unsafe { GetForegroundWindow() } == hwnd) {
        unsafe {
            let _ = SetForegroundWindow(HWND(target as _));
        }
    }
    match mode {
        NO_ACTIVATE => unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        },
        _ => window.hide()?,
    }
    app.emit_to("quick", "quick:close", ())?;
    // 托盘唤起时没有预存目标，以收起后 Windows 选定的前台窗口为准。
    Ok(Some(match target {
        0 => unsafe { GetForegroundWindow().0 as usize },
        _ => target,
    }))
}

pub fn handle_blur(app: &AppHandle) -> Result<(), String> {
    if MODE.load(Ordering::Relaxed) == FOCUSED {
        dismiss(app).map_err(message)?;
    }
    Ok(())
}

async fn on_main_thread<T: Send + 'static>(
    app: AppHandle,
    action: fn(&AppHandle) -> tauri::Result<T>,
) -> Result<T, String> {
    let (sender, receiver) = oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = sender.send(action(&handle));
    })
    .map_err(message)?;
    receiver.await.map_err(message)?.map_err(message)
}

#[tauri::command]
pub async fn focus_quick_window(app: AppHandle) -> Result<(), String> {
    on_main_thread(app, |app| {
        if MODE.load(Ordering::Relaxed) == NO_ACTIVATE {
            focus(&app.get_webview_window("quick").unwrap())?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn hide_quick_window(app: AppHandle) -> Result<(), String> {
    on_main_thread(app, dismiss).await.map(|_| ())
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
    let target = match on_main_thread(app, dismiss).await? {
        Some(target) if settings.auto_paste || instant_send => target,
        _ => return Ok(()),
    };
    let focus_changed = || {
        MODE.load(Ordering::Relaxed) != HIDDEN
            || unsafe { GetForegroundWindow().0 as usize } != target
    };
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
