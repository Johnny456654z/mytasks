//! Small Win32 helpers: single instance, window frame styling, start-with-Windows.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, SetProcessWorkingSetSize};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, MB_ICONERROR, MB_OK, MessageBoxW, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "MyTasks";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// True if another copy of the app already holds the instance mutex.
/// The mutex handle is intentionally leaked: it must live as long as the process.
pub fn another_instance_running() -> bool {
    let name = wide("Local\\MyTasks.SingleInstance");
    // SAFETY: valid null-terminated name; null security attributes are allowed.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}

/// Brings the already-running window (found by title) to the front.
pub fn focus_existing(title: &str) {
    let t = wide(title);
    // SAFETY: plain Win32 calls on a window handle we only pass through.
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), t.as_ptr());
        if hwnd.is_null() {
            return;
        }
        ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(hwnd);
    }
}

pub fn autostart_enabled() -> bool {
    let (key, val) = (wide(RUN_KEY), wide(RUN_VALUE));
    let mut size = 0u32;
    // SAFETY: size query only (null buffer).
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr(), RRF_RT_REG_SZ,
            std::ptr::null_mut(), std::ptr::null_mut(), &mut size) == ERROR_SUCCESS
    }
}

pub fn set_autostart(on: bool) -> bool {
    let (key, val) = (wide(RUN_KEY), wide(RUN_VALUE));
    // SAFETY: buffers are valid, null-terminated UTF-16 and sized in bytes.
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return false };
            let cmd = wide(&format!("\"{}\" --hidden", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr(), REG_SZ,
                cmd.as_ptr() as *const c_void, (cmd.len() * 2) as u32) == ERROR_SUCCESS
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr()) == ERROR_SUCCESS
        }
    }
}

pub fn error_box(title: &str, text: &str) {
    let (t, m) = (wide(title), wide(text));
    // SAFETY: null owner window and valid null-terminated strings.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

/// Hands the app's physical memory back to Windows. Used while the window is hidden in the
/// tray: nothing is lost, the pages are simply loaded again when the window comes back.
pub fn trim_memory() {
    // SAFETY: plain call on our own process handle; (-1, -1) is the documented "trim" request.
    unsafe {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
