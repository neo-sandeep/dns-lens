//! Opt-in start at login (Q12). One per-user value under HKCU\...\Run, so no administrator
//! prompt is needed and other accounts are untouched. Written and removed only on the user's click.

use windows::core::HSTRING;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "DNS Lens";
/// Launch argument: start hidden in the tray instead of opening the window.
pub const BACKGROUND_ARG: &str = "--background";

fn win_err(e: WIN32_ERROR) -> String {
    windows::core::Error::from(e.to_hresult()).message()
}

/// The command line Windows runs at login. Quoted because the path may contain spaces.
fn command_for(exe: &std::path::Path) -> String {
    format!("\"{}\" {BACKGROUND_ARG}", exe.display())
}

fn this_command() -> Result<String, String> {
    std::env::current_exe()
        .map(|p| command_for(&p))
        .map_err(|e| format!("could not find the DNS Lens program: {e}"))
}

/// The Run value, if present. Values over 4 KB are not ours and read as "something else".
fn read() -> Result<Option<String>, String> {
    let mut buf = [0u16; 2048];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN_KEY),
            &HSTRING::from(VALUE),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    match rc {
        ERROR_SUCCESS => {
            let chars = (len as usize / 2).min(buf.len());
            Ok(Some(
                String::from_utf16_lossy(&buf[..chars])
                    .trim_end_matches('\0')
                    .to_string(),
            ))
        }
        ERROR_FILE_NOT_FOUND => Ok(None),
        e if e.0 == 234 => Ok(Some(String::new())), // ERROR_MORE_DATA: too long to be ours
        e => Err(format!(
            "could not read the start-at-login setting: {}",
            win_err(e)
        )),
    }
}

/// True only when the Run value starts this copy of DNS Lens (a moved or old copy reads as off).
pub fn enabled() -> Result<bool, String> {
    let ours = this_command()?;
    Ok(read()?.is_some_and(|v| v.eq_ignore_ascii_case(&ours)))
}

/// True when the Run value was written by another copy of DNS Lens (moved or reinstalled), so this
/// copy may take it over. An absent value means the user turned start at login off: leave it.
pub fn points_at_other_copy() -> bool {
    let (Ok(ours), Ok(Some(v))) = (this_command(), read()) else {
        return false;
    };
    is_other_copy(&v, &ours)
}

fn is_other_copy(value: &str, ours: &str) -> bool {
    value.starts_with('"')
        && value.ends_with(&format!("\" {BACKGROUND_ARG}"))
        && !value.eq_ignore_ascii_case(ours)
}

pub fn set(on: bool) -> Result<(), String> {
    let rc = if on {
        let data: Vec<u16> = this_command()?.encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(RUN_KEY),
                &HSTRING::from(VALUE),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        }
    } else {
        match unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(RUN_KEY),
                &HSTRING::from(VALUE),
            )
        } {
            ERROR_FILE_NOT_FOUND => ERROR_SUCCESS, // already off
            rc => rc,
        }
    };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("could not change start at login: {}", win_err(rc)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_another_dns_lens_entry_is_taken_over() {
        let ours = r#""C:\Users\u\AppData\Local\DNS Lens\dns-lens.exe" --background"#;
        let old = r#""C:\dev\target\debug\dns-lens.exe" --background"#;
        assert!(is_other_copy(old, ours));
        assert!(!is_other_copy(ours, ours));
        assert!(!is_other_copy(&ours.to_uppercase(), ours)); // same path, different case
        assert!(!is_other_copy("", ours)); // over-long value read as empty
        assert!(!is_other_copy(r"C:\other\app.exe /run", ours)); // not written by DNS Lens
    }

    #[test]
    fn command_is_quoted_and_starts_hidden() {
        let cmd = command_for(std::path::Path::new(
            r"C:\Program Files\DNS Lens\dns-lens.exe",
        ));
        assert_eq!(
            cmd,
            r#""C:\Program Files\DNS Lens\dns-lens.exe" --background"#
        );
    }
}
