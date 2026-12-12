use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, MsgWaitForMultipleObjects,
    PeekMessageW, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync, GWL_EXSTYLE, HWND_TOPMOST, MSG,
    PM_NOREMOVE, PM_REMOVE, QS_HOTKEY, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    WM_HOTKEY, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

const HOTKEY_ID: i32 = 0x5649;

pub(crate) fn in_front(pid: u32, ours: isize) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if front.is_null() {
            return false;
        }
        if ours != 0 && front as isize == ours {
            return true;
        }
        let mut owner = 0u32;
        GetWindowThreadProcessId(front, &mut owner);
        owner == pid
    }
}

pub(crate) fn tree_in_front(pid: u32) -> bool {
    let owner = unsafe {
        let front = GetForegroundWindow();
        if front.is_null() {
            return false;
        }
        let mut owner = 0u32;
        GetWindowThreadProcessId(front, &mut owner);
        owner
    };
    if owner == 0 || owner == std::process::id() {
        return false;
    }
    owner == pid || super::process_tree(pid, &super::windows::process_parents()).contains(&owner)
}

pub(crate) fn is_front(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { GetForegroundWindow() } as isize == hwnd
}

pub(crate) fn keep_unfocused(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            (ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
        );
    }
}

pub(crate) fn show_bar(hwnd: isize, place: (i32, i32, i32, i32)) {
    if hwnd == 0 {
        return;
    }
    let (x, y, width, height) = place;
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
        );
    }
}

pub(crate) fn hide_bar(hwnd: isize) {
    if hwnd != 0 {
        unsafe { ShowWindowAsync(hwnd as HWND, SW_HIDE) };
    }
}

pub(crate) struct Hotkey {
    id: i32,
    _thread: std::marker::PhantomData<*const ()>,
}

impl Hotkey {
    pub(crate) fn ctrl_shift(key: char) -> Option<Self> {
        Self::register(
            HOTKEY_ID,
            MOD_CONTROL | MOD_SHIFT,
            key.to_ascii_uppercase() as u32,
        )
    }

    pub(crate) fn combo(id: i32, ctrl: bool, alt: bool, shift: bool, key: u16) -> Option<Self> {
        let mut mods = 0;
        for (on, m) in [(ctrl, MOD_CONTROL), (alt, MOD_ALT), (shift, MOD_SHIFT)] {
            if on {
                mods |= m;
            }
        }
        Self::register(id, mods, u32::from(key))
    }

    fn register(id: i32, mods: HOT_KEY_MODIFIERS, key: u32) -> Option<Self> {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        let ok = unsafe {
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            RegisterHotKey(std::ptr::null_mut(), id, mods | MOD_NOREPEAT, key)
        };
        (ok != 0).then_some(Self {
            id,
            _thread: std::marker::PhantomData,
        })
    }

    pub(crate) fn pressed(&self, wait: Duration) -> bool {
        let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        let mut pressed = false;
        unsafe {
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, millis, QS_HOTKEY);
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(
                &mut msg,
                std::ptr::null_mut(),
                WM_HOTKEY,
                WM_HOTKEY,
                PM_REMOVE,
            ) != 0
            {
                pressed |= msg.wParam == self.id as usize;
            }
        }
        pressed
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        unsafe { UnregisterHotKey(std::ptr::null_mut(), self.id) };
    }
}
