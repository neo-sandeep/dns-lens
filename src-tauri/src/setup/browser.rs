//! Opt-in browser coverage (Q10, Q14). Chrome and Edge resolve names with their own DNS client and
//! may use their own Secure DNS; both bypass the Windows DNS Client log. With the user's consent,
//! two machine-wide policies (HKLM, chosen by the user 2026-11-29) route them through Windows.
//! Policy keys are admin-only, so writing goes through one UAC prompt; reading needs no rights.
//! Undo removes only values that hold exactly what DNS Lens writes; anything else is left alone.

use super::elevate::{self, ElevateError};
use serde::Serialize;
use windows::core::HSTRING;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_LOCAL_MACHINE, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RRF_RT_ANY,
};

const BROWSERS: [(&str, &str); 2] = [
    ("Chrome", r"SOFTWARE\Policies\Google\Chrome"),
    ("Edge", r"SOFTWARE\Policies\Microsoft\Edge"),
];
const BUILT_IN_DNS: &str = "BuiltInDnsClientEnabled"; // DWORD 0 = use the Windows resolver
const DOH_MODE: &str = "DnsOverHttpsMode"; // "off" = no browser Secure DNS
const ERROR_MORE_DATA: u32 = 234;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    /// Neither value is set: the browser bypasses the Windows log.
    Off,
    /// Both values are set to what DNS Lens writes.
    On,
    /// Only one of the two values is set (e.g. an earlier step was interrupted).
    Partial,
    /// A value is set to something else (an organization or another tool). DNS Lens leaves it alone.
    ManagedElsewhere,
}

#[derive(Debug, Serialize)]
pub struct BrowserCoverage {
    pub browser: &'static str,
    pub coverage: Coverage,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Val {
    Absent,
    Ours,
    Other,
}

/// What a raw value means. Kept free of the registry so it can be unit-tested.
fn classify(name: &str, ty: REG_VALUE_TYPE, data: &[u8]) -> Val {
    let ours = if name == BUILT_IN_DNS {
        ty == REG_DWORD && data == 0u32.to_le_bytes()
    } else {
        let wide: Vec<u16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        ty == REG_SZ
            && String::from_utf16_lossy(&wide)
                .trim_end_matches('\0')
                .eq_ignore_ascii_case("off")
    };
    if ours {
        Val::Ours
    } else {
        Val::Other
    }
}

fn win_err(e: WIN32_ERROR) -> String {
    windows::core::Error::from(e.to_hresult()).message()
}

fn read(key: &str, name: &str) -> Result<Val, String> {
    let mut ty = REG_VALUE_TYPE::default();
    let mut buf = [0u8; 64];
    let mut len = buf.len() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_ANY,
            Some(&mut ty),
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    match rc {
        ERROR_SUCCESS => Ok(classify(name, ty, &buf[..len as usize])),
        ERROR_FILE_NOT_FOUND => Ok(Val::Absent),
        e if e.0 == ERROR_MORE_DATA => Ok(Val::Other), // too large to be ours
        e => Err(format!("could not read {name}: {}", win_err(e))),
    }
}

fn values(key: &str) -> Result<[Val; 2], String> {
    Ok([read(key, BUILT_IN_DNS)?, read(key, DOH_MODE)?])
}

fn coverage_of(vals: [Val; 2]) -> Coverage {
    if vals.contains(&Val::Other) {
        Coverage::ManagedElsewhere
    } else if vals == [Val::Ours; 2] {
        Coverage::On
    } else if vals == [Val::Absent; 2] {
        Coverage::Off
    } else {
        Coverage::Partial
    }
}

pub fn status() -> Result<Vec<BrowserCoverage>, String> {
    BROWSERS
        .iter()
        .map(|&(browser, key)| {
            Ok(BrowserCoverage {
                browser,
                coverage: coverage_of(values(key)?),
            })
        })
        .collect()
}

/// The reg.exe argument lists for one change. Browsers managed elsewhere are skipped; Undo
/// deletes only values that currently hold exactly what DNS Lens writes.
fn plan(on: bool, current: &[(&str, [Val; 2])]) -> Vec<String> {
    let mut cmds = Vec::new();
    for &(key, vals) in current {
        if coverage_of(vals) == Coverage::ManagedElsewhere {
            continue;
        }
        for (name, val) in [BUILT_IN_DNS, DOH_MODE].into_iter().zip(vals) {
            if on {
                let (ty, data) = if name == BUILT_IN_DNS {
                    ("REG_DWORD", "0")
                } else {
                    ("REG_SZ", "off")
                };
                cmds.push(format!(r"add HKLM\{key} /v {name} /t {ty} /d {data} /f"));
            } else if val == Val::Ours {
                cmds.push(format!(r"delete HKLM\{key} /v {name} /f"));
            }
        }
        // shortcut: Undo leaves the now-empty policy key; with no values it sets no policy.
    }
    cmds
}

/// One cmd.exe line running every reg.exe command in order, stopping at the first failure.
/// Every part comes from constants; the guard still refuses anything cmd.exe could interpret,
/// so no quoting is needed and nothing can be injected.
fn command_line(reg: &str, cmds: &[String]) -> Result<String, String> {
    const META: [char; 10] = ['"', '%', '^', '&', '|', '<', '>', '(', ')', '!'];
    if reg.contains(' ') || reg.contains(META) || cmds.iter().any(|c| c.contains(META)) {
        return Err("refusing to run an unexpected command".into());
    }
    let line = cmds
        .iter()
        .map(|c| format!("{reg} {c}"))
        .collect::<Vec<_>>()
        .join(" && ");
    Ok(format!("/d /c {line}"))
}

pub fn set(on: bool) -> Result<Vec<BrowserCoverage>, String> {
    let current = BROWSERS
        .iter()
        .map(|&(_, key)| Ok((key, values(key)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let cmds = plan(on, &current);
    if !cmds.is_empty() {
        let reg = elevate::system32("reg.exe").map_err(describe)?;
        elevate::run("cmd.exe", &command_line(&reg, &cmds)?).map_err(describe)?;
    }
    status()
}

fn describe(e: ElevateError) -> String {
    match e {
        ElevateError::Declined => {
            "Administrator approval was declined. Nothing was changed.".into()
        }
        ElevateError::Failed(m) => format!("The browser settings could not be changed: {m}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Val::*;

    fn sz(s: &str) -> Vec<u8> {
        s.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect()
    }

    const CHROME: &str = r"SOFTWARE\Policies\Google\Chrome";
    const REG: &str = r"C:\Windows\system32\reg.exe";

    #[test]
    fn only_the_exact_values_count_as_ours() {
        assert_eq!(classify(BUILT_IN_DNS, REG_DWORD, &0u32.to_le_bytes()), Ours);
        assert_eq!(
            classify(BUILT_IN_DNS, REG_DWORD, &1u32.to_le_bytes()),
            Other
        );
        assert_eq!(classify(BUILT_IN_DNS, REG_SZ, &sz("0")), Other);
        assert_eq!(classify(DOH_MODE, REG_SZ, &sz("off")), Ours);
        assert_eq!(classify(DOH_MODE, REG_SZ, &sz("Off")), Ours);
        assert_eq!(classify(DOH_MODE, REG_SZ, &sz("secure")), Other);
        assert_eq!(classify(DOH_MODE, REG_DWORD, &0u32.to_le_bytes()), Other);
    }

    #[test]
    fn plan_writes_both_values_and_never_touches_managed_browsers() {
        let on = plan(true, &[(CHROME, [Absent, Absent]), ("X", [Other, Absent])]);
        assert_eq!(
            on,
            [
                r"add HKLM\SOFTWARE\Policies\Google\Chrome /v BuiltInDnsClientEnabled /t REG_DWORD /d 0 /f",
                r"add HKLM\SOFTWARE\Policies\Google\Chrome /v DnsOverHttpsMode /t REG_SZ /d off /f",
            ]
        );
    }

    #[test]
    fn undo_deletes_only_our_values() {
        let off = plan(false, &[(CHROME, [Ours, Absent]), ("X", [Ours, Other])]);
        assert_eq!(
            off,
            [r"delete HKLM\SOFTWARE\Policies\Google\Chrome /v BuiltInDnsClientEnabled /f"]
        );
    }

    #[test]
    fn command_line_chains_and_refuses_metacharacters() {
        let line = command_line(REG, &["add A".into(), "add B".into()]).unwrap();
        assert_eq!(
            line,
            r"/d /c C:\Windows\system32\reg.exe add A && C:\Windows\system32\reg.exe add B"
        );
        for bad in [
            "add A & calc",
            "add \"A\"",
            "add %PATH%",
            "add A | x",
            "add !x!",
        ] {
            assert!(command_line(REG, &[bad.into()]).is_err(), "{bad}");
        }
        assert!(command_line(r"C:\Program Files\reg.exe", &["add A".into()]).is_err());
        // Every real plan passes the guard.
        let all = plan(true, &BROWSERS.map(|(_, k)| (k, [Absent, Absent])));
        assert!(command_line(REG, &all).is_ok());
    }
}
