//! Single-instance guard (M-10): a second launch brings the running window forward and exits,
//! so two collectors never compete for the same database.

use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

/// True when DNS Lens is already running in this user session; that window is then focused.
pub fn another_is_running() -> bool {
    // The handle is deliberately never closed: the mutex must live as long as this process.
    // Session-local ("Local\") so another signed-in user can run their own copy.
    let created = unsafe { CreateMutexW(None, false, w!(r"Local\DNSLens.SingleInstance")) };
    if created.is_err() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return false; // if the mutex cannot be created, running is safer than refusing to start
    }
    // shortcut: finds the window by title; a different window titled exactly "DNS Lens" could be focused instead.
    if let Ok(hwnd) = unsafe { FindWindowW(None, w!("DNS Lens")) } {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
    true
}
