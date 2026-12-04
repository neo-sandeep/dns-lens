//! Runs one System32 program through the Windows UAC prompt and waits for it. Callers pass only
//! fixed program names and arguments built from constants; nothing typed by a user reaches here.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const WAIT_MS: u32 = 120_000;

#[derive(Debug, PartialEq)]
pub enum ElevateError {
    /// The user chose "No" at the UAC prompt.
    Declined,
    Failed(String),
}

/// `C:\Windows\System32\<name>`: a full path, so the search path can never pick a different program.
pub fn system32(name: &str) -> Result<String, ElevateError> {
    let mut dir = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut dir)) } as usize;
    if n == 0 || n >= dir.len() {
        return Err(ElevateError::Failed(
            "could not locate the Windows system folder".into(),
        ));
    }
    Ok(format!("{}\\{name}", String::from_utf16_lossy(&dir[..n])))
}

/// Blocks until the elevated program exits (or the user declines). Call off the UI thread.
pub fn run(program: &str, args: &str) -> Result<(), ElevateError> {
    let exe = HSTRING::from(system32(program)?);
    let args = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        return Err(if e.code() == ERROR_CANCELLED.to_hresult() {
            ElevateError::Declined
        } else {
            ElevateError::Failed(e.message())
        });
    }
    if info.hProcess.is_invalid() {
        return Err(ElevateError::Failed(
            "Windows did not start the command".into(),
        ));
    }
    let result = unsafe {
        if WaitForSingleObject(info.hProcess, WAIT_MS) != WAIT_OBJECT_0 {
            Err(ElevateError::Failed(
                "the command did not finish within 2 minutes".into(),
            ))
        } else {
            let mut code = 0u32;
            match GetExitCodeProcess(info.hProcess, &mut code) {
                Ok(()) if code == 0 => Ok(()),
                Ok(()) => Err(ElevateError::Failed(format!(
                    "{program} exited with code {code}"
                ))),
                Err(e) => Err(ElevateError::Failed(e.message())),
            }
        }
    };
    unsafe {
        let _ = CloseHandle(info.hProcess);
    }
    result
}
