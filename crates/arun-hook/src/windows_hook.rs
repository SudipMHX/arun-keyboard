//! Dedicated Win32 low-level keyboard/mouse hook and `SetWinEventHook` message loop.

use std::sync::atomic::{
    AtomicBool, AtomicIsize, AtomicPtr, AtomicU64, AtomicU8, AtomicUsize, Ordering,
};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE, VK_DIVIDE, VK_DOWN,
    VK_END, VK_ESCAPE, VK_HOME, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_NUMLOCK, VK_NUMPAD0, VK_PACKET, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT,
    VK_RWIN, VK_SCROLL, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetAncestor, GetMessageW, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WindowFromPoint, EVENT_OBJECT_FOCUS,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, GA_ROOT, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, MSG, MSLLHOOKSTRUCT, OBJID_CARET, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::error::HookError;
use crate::types::{
    HookInputEvent, HotkeyAction, HotkeyBinding, HotkeySet, KeyEvent, MouseButtonKind,
    ARUN_INJECTED_TAG,
};

const MAX_ARUN_HWNDS: usize = 8;

/// Evaluation outcome produced by [`HookFilterState::evaluate_key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookFilterOutcome {
    PassThrough,
    SwallowOnly,
    SwallowHotkey {
        action: HotkeyAction,
        key_down: bool,
    },
    SwallowAndDispatchKey,
}

/// Lock-free filter state read inside `WH_KEYBOARD_LL` and `WH_MOUSE_LL` callbacks.
///
/// All reads/writes use atomic operations so hook callbacks never acquire mutexes,
/// never allocate, never perform COM/SendInput calls, and never log keystrokes.
#[derive(Debug)]
pub struct HookFilterState {
    intercept_enabled: AtomicBool,
    is_composing: AtomicBool,
    preview_visible: AtomicBool,
    prediction_count: AtomicU8,
    tab_browsing: AtomicBool,
    numpad_bangla: AtomicBool,
    pending_keys: AtomicUsize,
    key_mask: [AtomicU8; 256],
    swallowed_vks: [AtomicBool; 256],
    swallowed_hotkey_actions: [AtomicU8; 256],
    hotkey_toggle_language: AtomicU64,
    hotkey_toggle_output_encoding: AtomicU64,
    hotkey_voice_typing: AtomicU64,
    hotkey_on_screen_keyboard: AtomicU64,
    arun_hwnds: [AtomicIsize; MAX_ARUN_HWNDS],
}

impl Default for HookFilterState {
    fn default() -> Self {
        Self::new(true, true, true)
    }
}

impl HookFilterState {
    /// Creates a new lock-free [`HookFilterState`].
    pub fn new(intercept_enabled: bool, tab_browsing: bool, numpad_bangla: bool) -> Self {
        Self {
            intercept_enabled: AtomicBool::new(intercept_enabled),
            is_composing: AtomicBool::new(false),
            preview_visible: AtomicBool::new(false),
            prediction_count: AtomicU8::new(0),
            tab_browsing: AtomicBool::new(tab_browsing),
            numpad_bangla: AtomicBool::new(numpad_bangla),
            pending_keys: AtomicUsize::new(0),
            key_mask: std::array::from_fn(|_| AtomicU8::new(0)),
            swallowed_vks: std::array::from_fn(|_| AtomicBool::new(false)),
            swallowed_hotkey_actions: std::array::from_fn(|_| AtomicU8::new(0)),
            hotkey_toggle_language: AtomicU64::new(0),
            hotkey_toggle_output_encoding: AtomicU64::new(0),
            hotkey_voice_typing: AtomicU64::new(0),
            hotkey_on_screen_keyboard: AtomicU64::new(0),
            arun_hwnds: std::array::from_fn(|_| AtomicIsize::new(0)),
        }
    }

    pub fn set_intercept_enabled(&self, enabled: bool) {
        self.intercept_enabled.store(enabled, Ordering::Release);
    }

    pub fn intercept_enabled(&self) -> bool {
        self.intercept_enabled.load(Ordering::Acquire)
    }

    pub fn set_composing(&self, composing: bool, preview_visible: bool) {
        self.is_composing.store(composing, Ordering::Release);
        self.preview_visible
            .store(preview_visible, Ordering::Release);
    }

    pub fn is_composing(&self) -> bool {
        self.is_composing.load(Ordering::Acquire)
    }

    pub fn preview_visible(&self) -> bool {
        self.preview_visible.load(Ordering::Acquire)
    }

    pub fn set_prediction_count(&self, count: u8) {
        self.prediction_count.store(count.min(5), Ordering::Release);
    }

    pub fn prediction_count(&self) -> u8 {
        self.prediction_count.load(Ordering::Acquire)
    }

    pub fn set_tab_browsing(&self, enabled: bool) {
        self.tab_browsing.store(enabled, Ordering::Release);
    }

    pub fn set_numpad_bangla(&self, enabled: bool) {
        self.numpad_bangla.store(enabled, Ordering::Release);
    }

    pub fn set_hotkeys(&self, hotkeys: &HotkeySet) {
        self.hotkey_toggle_language.store(
            hotkeys
                .toggle_language
                .map_or(0, HotkeyBinding::to_packed_u64),
            Ordering::Release,
        );
        self.hotkey_toggle_output_encoding.store(
            hotkeys
                .toggle_output_encoding
                .map_or(0, HotkeyBinding::to_packed_u64),
            Ordering::Release,
        );
        self.hotkey_voice_typing.store(
            hotkeys.voice_typing.map_or(0, HotkeyBinding::to_packed_u64),
            Ordering::Release,
        );
        self.hotkey_on_screen_keyboard.store(
            hotkeys
                .on_screen_keyboard
                .map_or(0, HotkeyBinding::to_packed_u64),
            Ordering::Release,
        );
    }

    pub fn register_arun_hwnd(&self, hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        for slot in &self.arun_hwnds {
            let existing = slot.load(Ordering::Acquire);
            if existing == hwnd {
                return;
            }
            if existing == 0
                && slot
                    .compare_exchange(0, hwnd, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            {
                return;
            }
        }
    }

    pub fn is_arun_hwnd(&self, hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        self.arun_hwnds
            .iter()
            .any(|slot| slot.load(Ordering::Acquire) == hwnd)
    }

    pub fn increment_pending_keys(&self) {
        self.pending_keys.fetch_add(1, Ordering::AcqRel);
    }

    pub fn decrement_pending_keys(&self) {
        let mut cur = self.pending_keys.load(Ordering::Acquire);
        while cur > 0 {
            match self.pending_keys.compare_exchange_weak(
                cur,
                cur - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(actual) => cur = actual,
            }
        }
    }

    /// Lock-free key evaluation called from `LowLevelKeyboardProc` (and directly in unit tests).
    pub fn evaluate_key(&self, event: &KeyEvent) -> HookFilterOutcome {
        if event.injected
            || event.extra_info == ARUN_INJECTED_TAG
            || event.vk_code == u32::from(VK_PACKET.0)
            || event.vk_code == u32::from(VK_NUMLOCK.0)
        {
            return HookFilterOutcome::PassThrough;
        }

        let vk_idx = (event.vk_code as usize).min(255);
        self.key_mask[vk_idx].store(u8::from(event.key_down), Ordering::Release);

        if event.key_down {
            if let Some(action) = self.match_hotkey(event) {
                self.swallowed_hotkey_actions[vk_idx]
                    .store(encode_action(action), Ordering::Release);
                return HookFilterOutcome::SwallowHotkey {
                    action,
                    key_down: true,
                };
            }
        } else {
            let prev_action = self.swallowed_hotkey_actions[vk_idx].swap(0, Ordering::AcqRel);
            if let Some(action) = decode_action(prev_action) {
                return HookFilterOutcome::SwallowHotkey {
                    action,
                    key_down: false,
                };
            }

            if self.swallowed_vks[vk_idx].swap(false, Ordering::AcqRel) {
                return HookFilterOutcome::SwallowOnly;
            }
            return HookFilterOutcome::PassThrough;
        }

        if !self.intercept_enabled.load(Ordering::Acquire) {
            return HookFilterOutcome::PassThrough;
        }

        if event.win || ((event.ctrl || event.alt) && !event.alt_gr) {
            return HookFilterOutcome::PassThrough;
        }

        if is_modifier_vk(event.vk_code) {
            return HookFilterOutcome::PassThrough;
        }

        let should_swallow = self.should_swallow_event(event);
        if should_swallow {
            self.swallowed_vks[vk_idx].store(true, Ordering::Release);
            self.increment_pending_keys();
            HookFilterOutcome::SwallowAndDispatchKey
        } else {
            HookFilterOutcome::PassThrough
        }
    }

    fn match_hotkey(&self, event: &KeyEvent) -> Option<HotkeyAction> {
        let checks = [
            (
                HotkeyAction::ToggleLanguage,
                self.hotkey_toggle_language.load(Ordering::Acquire),
            ),
            (
                HotkeyAction::ToggleOutputEncoding,
                self.hotkey_toggle_output_encoding.load(Ordering::Acquire),
            ),
            (
                HotkeyAction::VoiceTyping,
                self.hotkey_voice_typing.load(Ordering::Acquire),
            ),
            (
                HotkeyAction::OnScreenKeyboard,
                self.hotkey_on_screen_keyboard.load(Ordering::Acquire),
            ),
        ];

        for (action, packed) in checks {
            if let Some(binding) = HotkeyBinding::from_packed_u64(packed) {
                if binding.matches(event) {
                    return Some(action);
                }
            }
        }
        None
    }

    fn should_swallow_event(&self, event: &KeyEvent) -> bool {
        let vk_code = event.vk_code;
        let composing = self.is_composing.load(Ordering::Acquire)
            || self.pending_keys.load(Ordering::Acquire) > 0;
        let preview = self.preview_visible.load(Ordering::Acquire);
        let tab_browse = self.tab_browsing.load(Ordering::Acquire);
        let pred_count = self.prediction_count.load(Ordering::Acquire);

        if !composing && pred_count > 0 {
            if !event.shift
                && !event.ctrl
                && !event.alt
                && !event.alt_gr
                && (0x31..=0x35).contains(&vk_code)
                && ((vk_code - 0x30) as u8) <= pred_count
            {
                return true;
            }

            if vk_code == u32::from(VK_UP.0)
                || vk_code == u32::from(VK_DOWN.0)
                || vk_code == u32::from(VK_LEFT.0)
                || vk_code == u32::from(VK_RIGHT.0)
                || vk_code == u32::from(VK_TAB.0)
                || vk_code == u32::from(VK_RETURN.0)
                || vk_code == u32::from(VK_ESCAPE.0)
                || vk_code == u32::from(VK_BACK.0)
                || vk_code == u32::from(VK_SPACE.0)
            {
                return true;
            }
        }

        if is_printable_bangla_vk(vk_code, self.numpad_bangla.load(Ordering::Acquire)) {
            return true;
        }

        match vk_code {
            vk if vk == u32::from(VK_BACK.0)
                || vk == u32::from(VK_SPACE.0)
                || vk == u32::from(VK_RETURN.0)
                || vk == u32::from(VK_LEFT.0)
                || vk == u32::from(VK_RIGHT.0)
                || vk == u32::from(VK_HOME.0)
                || vk == u32::from(VK_END.0)
                || vk == u32::from(VK_DELETE.0) =>
            {
                composing
            }
            vk if vk == u32::from(VK_UP.0) || vk == u32::from(VK_DOWN.0) => preview,
            vk if vk == u32::from(VK_TAB.0) => preview && tab_browse,
            vk if vk == u32::from(VK_ESCAPE.0) => preview,
            _ => false,
        }
    }
}

fn encode_action(action: HotkeyAction) -> u8 {
    match action {
        HotkeyAction::ToggleLanguage => 1,
        HotkeyAction::ToggleOutputEncoding => 2,
        HotkeyAction::VoiceTyping => 3,
        HotkeyAction::OnScreenKeyboard => 4,
    }
}

fn decode_action(raw: u8) -> Option<HotkeyAction> {
    match raw {
        1 => Some(HotkeyAction::ToggleLanguage),
        2 => Some(HotkeyAction::ToggleOutputEncoding),
        3 => Some(HotkeyAction::VoiceTyping),
        4 => Some(HotkeyAction::OnScreenKeyboard),
        _ => None,
    }
}

fn is_modifier_vk(vk: u32) -> bool {
    matches!(
        vk,
        x if x == u32::from(VK_SHIFT.0)
            || x == u32::from(VK_LSHIFT.0)
            || x == u32::from(VK_RSHIFT.0)
            || x == u32::from(VK_CONTROL.0)
            || x == u32::from(VK_LCONTROL.0)
            || x == u32::from(VK_RCONTROL.0)
            || x == u32::from(VK_MENU.0)
            || x == u32::from(VK_LMENU.0)
            || x == u32::from(VK_RMENU.0)
            || x == u32::from(VK_LWIN.0)
            || x == u32::from(VK_RWIN.0)
            || x == u32::from(VK_CAPITAL.0)
            || x == u32::from(VK_NUMLOCK.0)
            || x == u32::from(VK_SCROLL.0)
    )
}

fn is_printable_bangla_vk(vk: u32, numpad_bangla: bool) -> bool {
    matches!(
        vk,
        0x30..=0x39
            | 0x41..=0x5A
            | 0xBA..=0xC0
            | 0xDB..=0xDF
            | 0xE2
    ) || (numpad_bangla && (u32::from(VK_NUMPAD0.0)..=u32::from(VK_DIVIDE.0)).contains(&vk))
}

struct HookShared {
    filter: Arc<HookFilterState>,
    tx: Sender<HookInputEvent>,
}

static ACTIVE_HOOK: AtomicPtr<HookShared> = AtomicPtr::new(std::ptr::null_mut());

/// RAII handle owning the dedicated `"arun-win32-hook"` message-loop thread and Win32 hooks.
pub struct WindowsHookHandle {
    thread_id: u32,
    join_handle: Mutex<Option<JoinHandle<()>>>,
    stopped: AtomicBool,
}

impl std::fmt::Debug for WindowsHookHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsHookHandle")
            .field("thread_id", &self.thread_id)
            .field("stopped", &self.stopped.load(Ordering::Relaxed))
            .finish()
    }
}

impl WindowsHookHandle {
    /// Spawns `"arun-win32-hook"`, installs `WH_KEYBOARD_LL`, `WH_MOUSE_LL`, and
    /// `SetWinEventHook`, and runs the Win32 message loop until [`Self::shutdown`] or [`Drop`].
    pub fn install(
        filter: Arc<HookFilterState>,
        tx: Sender<HookInputEvent>,
    ) -> Result<Self, HookError> {
        let shared = Arc::new(HookShared { filter, tx });
        let raw_ptr = Arc::into_raw(shared) as *mut HookShared;
        if ACTIVE_HOOK
            .compare_exchange(
                std::ptr::null_mut(),
                raw_ptr,
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_err()
        {
            unsafe {
                drop(Arc::from_raw(raw_ptr));
            }
            return Err(HookError::AlreadyRunning);
        }

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, HookError>>(1);
        let join_handle = thread::Builder::new()
            .name("arun-win32-hook".into())
            .spawn(move || {
                run_win32_hook_loop(ready_tx);
            })
            .map_err(|e| {
                let ptr = ACTIVE_HOOK.swap(std::ptr::null_mut(), Ordering::SeqCst);
                if !ptr.is_null() {
                    unsafe {
                        drop(Arc::from_raw(ptr));
                    }
                }
                HookError::InstallFailed(format!("failed to spawn hook thread: {e}"))
            })?;

        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                join_handle: Mutex::new(Some(join_handle)),
                stopped: AtomicBool::new(false),
            }),
            Ok(Err(err)) => {
                let _ = join_handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = join_handle.join();
                Err(HookError::InstallFailed(
                    "hook thread terminated before reporting status".into(),
                ))
            }
        }
    }

    /// Signals `WM_QUIT` to the hook thread, unhooks all Win32 hooks, and joins the thread.
    pub fn shutdown(&self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }

        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }

        if let Some(handle) = self
            .join_handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            let _ = handle.join();
        }
    }
}

impl Drop for WindowsHookHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_win32_hook_loop(ready_tx: mpsc::SyncSender<Result<u32, HookError>>) {
    unsafe {
        // Ensure the thread message queue exists before PostThreadMessageW can be called.
        let mut init_msg = MSG::default();
        let _ = PeekMessageW(&mut init_msg, HWND::default(), 0, 0, PM_NOREMOVE);
    }

    let kb_hook = match unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(low_level_keyboard_proc),
            HINSTANCE::default(),
            0,
        )
    } {
        Ok(hook) => hook,
        Err(err) => {
            cleanup_active_ptr();
            let _ = ready_tx.send(Err(HookError::InstallFailed(format!(
                "SetWindowsHookExW(WH_KEYBOARD_LL) failed: {err}"
            ))));
            return;
        }
    };

    let mouse_hook = match unsafe {
        SetWindowsHookExW(
            WH_MOUSE_LL,
            Some(low_level_mouse_proc),
            HINSTANCE::default(),
            0,
        )
    } {
        Ok(hook) => hook,
        Err(err) => {
            unsafe {
                let _ = UnhookWindowsHookEx(kb_hook);
            }
            cleanup_active_ptr();
            let _ = ready_tx.send(Err(HookError::InstallFailed(format!(
                "SetWindowsHookExW(WH_MOUSE_LL) failed: {err}"
            ))));
            return;
        }
    };

    let event_flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let fg_event_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            HMODULE::default(),
            Some(win_event_proc),
            0,
            0,
            event_flags,
        )
    };
    let focus_event_hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_FOCUS,
            HMODULE::default(),
            Some(win_event_proc),
            0,
            0,
            event_flags,
        )
    };
    let loc_event_hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            HMODULE::default(),
            Some(win_event_proc),
            0,
            0,
            event_flags,
        )
    };

    let thread_id = unsafe { GetCurrentThreadId() };
    let _ = ready_tx.send(Ok(thread_id));

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() } {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    unhook_win_event(loc_event_hook);
    unhook_win_event(focus_event_hook);
    unhook_win_event(fg_event_hook);
    unsafe {
        let _ = UnhookWindowsHookEx(mouse_hook);
        let _ = UnhookWindowsHookEx(kb_hook);
    }

    cleanup_active_ptr();
}

fn unhook_win_event(hook: HWINEVENTHOOK) {
    if !hook.is_invalid() {
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
}

fn cleanup_active_ptr() {
    let ptr = ACTIVE_HOOK.swap(std::ptr::null_mut(), Ordering::SeqCst);
    if !ptr.is_null() {
        unsafe {
            drop(Arc::from_raw(ptr));
        }
    }
}

fn is_vk_down_with_override(vk: u16, current_vk: u32, current_key_down: bool) -> bool {
    if u32::from(vk) == current_vk {
        current_key_down
    } else {
        unsafe { (GetAsyncKeyState(i32::from(vk)) as u16 & 0x8000) != 0 }
    }
}

fn build_key_event(kbd: &KBDLLHOOKSTRUCT, key_down: bool) -> KeyEvent {
    let vk = kbd.vkCode;
    let lshift = is_vk_down_with_override(VK_LSHIFT.0, vk, key_down);
    let rshift = is_vk_down_with_override(VK_RSHIFT.0, vk, key_down);
    let lctrl = is_vk_down_with_override(VK_LCONTROL.0, vk, key_down);
    let rctrl = is_vk_down_with_override(VK_RCONTROL.0, vk, key_down);
    let lalt = is_vk_down_with_override(VK_LMENU.0, vk, key_down);
    let ralt = is_vk_down_with_override(VK_RMENU.0, vk, key_down);
    let lwin = is_vk_down_with_override(VK_LWIN.0, vk, key_down);
    let rwin = is_vk_down_with_override(VK_RWIN.0, vk, key_down);

    let caps_lock = unsafe { (GetKeyState(i32::from(VK_CAPITAL.0)) & 1) != 0 };

    KeyEvent {
        vk_code: vk,
        scan_code: kbd.scanCode,
        shift: lshift || rshift,
        ctrl: lctrl || rctrl,
        alt: lalt || ralt,
        alt_gr: ralt || (lctrl && lalt),
        win: lwin || rwin,
        caps_lock,
        key_down,
        injected: (kbd.flags.0 & LLKHF_INJECTED.0) != 0,
        extra_info: kbd.dwExtraInfo,
    }
}

unsafe extern "system" fn low_level_keyboard_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }

    let ptr = ACTIVE_HOOK.load(Ordering::Acquire);
    if ptr.is_null() {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }
    let shared = &*ptr;

    let msg = wparam.0 as u32;
    let key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    if !key_down && !key_up {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }

    let kbd = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
    if (kbd.flags.0 & LLKHF_INJECTED.0) != 0
        || kbd.dwExtraInfo == ARUN_INJECTED_TAG
        || kbd.vkCode == u32::from(VK_PACKET.0)
        || kbd.vkCode == u32::from(VK_NUMLOCK.0)
    {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }

    let event = build_key_event(kbd, key_down);
    match shared.filter.evaluate_key(&event) {
        HookFilterOutcome::PassThrough => CallNextHookEx(HHOOK::default(), code, wparam, lparam),
        HookFilterOutcome::SwallowOnly => LRESULT(1),
        HookFilterOutcome::SwallowHotkey { action, key_down } => {
            let _ = shared.tx.send(HookInputEvent::Hotkey { action, key_down });
            LRESULT(1)
        }
        HookFilterOutcome::SwallowAndDispatchKey => {
            if shared.tx.send(HookInputEvent::Key(event)).is_err() {
                shared.filter.decrement_pending_keys();
                return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
            }
            LRESULT(1)
        }
    }
}

unsafe extern "system" fn low_level_mouse_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        let button = match wparam.0 as u32 {
            WM_LBUTTONDOWN => Some(MouseButtonKind::Left),
            WM_RBUTTONDOWN => Some(MouseButtonKind::Right),
            WM_MBUTTONDOWN => Some(MouseButtonKind::Middle),
            _ => None,
        };

        if let Some(button) = button {
            let ptr = ACTIVE_HOOK.load(Ordering::Acquire);
            if !ptr.is_null() {
                let shared = &*ptr;
                if shared.filter.is_composing() || shared.filter.prediction_count() > 0 {
                    let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                    let target = WindowFromPoint(info.pt);
                    let root = if !target.0.is_null() {
                        GetAncestor(target, GA_ROOT)
                    } else {
                        HWND::default()
                    };
                    let inside_arun = shared.filter.is_arun_hwnd(target.0 as isize)
                        || shared.filter.is_arun_hwnd(root.0 as isize);

                    if !inside_arun {
                        let _ = shared.tx.send(HookInputEvent::MouseCommit {
                            x: info.pt.x,
                            y: info.pt.y,
                            button,
                        });
                    }
                }
            }
        }
    }

    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let ptr = ACTIVE_HOOK.load(Ordering::Acquire);
    if ptr.is_null() {
        return;
    }
    let shared = &*ptr;

    match event {
        EVENT_SYSTEM_FOREGROUND => {
            let _ = shared.tx.send(HookInputEvent::FocusChanged {
                hwnd: hwnd.0 as isize,
            });
        }
        EVENT_OBJECT_FOCUS if !hwnd.0.is_null() && id_object != OBJID_CARET.0 => {
            let _ = shared.tx.send(HookInputEvent::FocusChanged {
                hwnd: hwnd.0 as isize,
            });
        }
        EVENT_OBJECT_LOCATIONCHANGE
            if id_object == OBJID_CARET.0 && shared.filter.intercept_enabled() =>
        {
            let _ = shared.tx.send(HookInputEvent::CaretMoved {
                hwnd: hwnd.0 as isize,
            });
        }
        _ => {}
    }
}
