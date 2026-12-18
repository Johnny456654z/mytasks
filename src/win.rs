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

/// The name of the Windows Firewall rule that lets phones on the home network reach MyTasks.
const FIREWALL_RULE: &str = "MyTasks phone access";

/// What Windows Firewall says about our rule, or `None` when there is no such rule.
fn firewall_rule() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("netsh")
        .raw_arg(format!("advfirewall firewall show rule name=\"{FIREWALL_RULE}\" verbose"))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_lowercase())
}

/// Whether the rule exists at all (to offer removing it).
pub fn firewall_rule_exists() -> bool {
    firewall_rule().is_some()
}

/// Whether the rule lets devices reach this exe on `port`, from home and (should the user's
/// router forward the port) from outside it. The narrower rule of version 1.8 does not count.
pub fn firewall_allows(port: u16) -> bool {
    let Some(rule) = firewall_rule() else { return false };
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    // netsh prints in the console's code page, so only a plain-ASCII path can be compared.
    rule.contains(&port.to_string()) && !rule.contains("localsubnet") && (!exe.is_ascii() || rule.contains(&exe))
}

/// Adds the rule for `port` (replacing an older one), or removes it for `None`. Windows asks
/// the user to approve first; this waits for that. Says whether the firewall now is as asked.
pub fn firewall_set(port: Option<u16>) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

    let mut command = format!("/c netsh advfirewall firewall delete rule name=\"{FIREWALL_RULE}\"");
    if let Some(port) = port {
        let Ok(exe) = std::env::current_exe() else { return false };
        // Only this program and this port, while the PC is on a private (home) network. Devices
        // outside the home reach it only if the router forwards the port, and then need the code.
        command += &format!(
            " & netsh advfirewall firewall add rule name=\"{FIREWALL_RULE}\" dir=in action=allow program=\"{}\" protocol=TCP localport={port} profile=private remoteip=any",
            exe.display()
        );
    }
    let (verb, file, params) = (wide("runas"), wide("cmd.exe"), wide(&command));
    // SAFETY: the struct is zeroed and then given valid, NUL-terminated strings that outlive the call.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = 0; // hidden
    // SAFETY: `info` is fully set up; the process handle is waited on and closed exactly once.
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return false; // declined, or could not ask
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        CloseHandle(info.hProcess);
    }
    match port {
        Some(port) => firewall_allows(port),
        None => !firewall_rule_exists(),
    }
}
