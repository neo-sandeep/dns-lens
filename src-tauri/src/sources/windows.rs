//! Windows source (ADR-0003): Microsoft-Windows-DNS-Client/Operational, event 3008 (query completed),
//! read with EvtSubscribe in pull mode. The OS log is the buffer, so a slow consumer loses nothing
//! until the log wraps. Read-only: this module never changes system configuration.

use super::{Batch, DnsSource, Inspection, SourceState, StartInfo};
use crate::dns::{bound_answers, normalize::normalize_domain, NewEvent};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_EVT_CHANNEL_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER,
    ERROR_NO_MORE_ITEMS, FILETIME, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::EventLog::*;
use windows::Win32::System::Threading::{
    CreateEventW, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, SetEvent,
    WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

const CHANNEL: PCWSTR = w!("Microsoft-Windows-DNS-Client/Operational");
const QUERY: PCWSTR = w!("*[System[(EventID=3008)]]");
// The UI shows the same command (src/features/history/SourceNotice.tsx); DNS Lens never runs it itself.
#[cfg(test)]
const ENABLE_COMMAND: &str = "wevtutil sl Microsoft-Windows-DNS-Client/Operational /e:true";

// Order matters: indexes into the rendered value array.
const V_TIME: usize = 0;
const V_RECORD: usize = 1;
const V_PID: usize = 2;
const V_NAME: usize = 3;
const V_TYPE: usize = 4;
const V_STATUS: usize = 5;
const V_RESULTS: usize = 6;

/// FILETIME (100 ns since 1601) → unix ms.
pub fn filetime_to_unix_ms(ft: u64) -> i64 {
    (ft as i64 - 116_444_736_000_000_000) / 10_000
}

#[derive(Default)]
pub struct WinDnsLog {
    signal: Option<HANDLE>,
    sub: Option<EVT_HANDLE>,
    ctx: Option<EVT_HANDLE>,
    bookmark: Option<EVT_HANDLE>,
    buf: Vec<u64>, // u64 storage keeps EVT_VARIANT alignment
}

fn win32(e: &windows::core::Error, code: windows::Win32::Foundation::WIN32_ERROR) -> bool {
    e.code() == code.to_hresult()
}

/// Reads (enabled, max size) of the channel without changing it.
fn channel_config() -> windows::core::Result<(bool, u64)> {
    unsafe {
        let cfg = EvtOpenChannelConfig(None, CHANNEL, 0)?;
        let read = |id: EVT_CHANNEL_CONFIG_PROPERTY_ID| -> windows::core::Result<EVT_VARIANT> {
            let mut v = EVT_VARIANT::default();
            let mut used = 0u32;
            EvtGetChannelConfigProperty(
                cfg,
                id,
                0,
                std::mem::size_of::<EVT_VARIANT>() as u32,
                Some(&mut v),
                &mut used,
            )?;
            Ok(v)
        };
        let enabled = read(EvtChannelConfigEnabled).map(|v| v.Anonymous.BooleanVal.as_bool());
        let max = read(EvtChannelLoggingConfigMaxSize).map(|v| v.Anonymous.UInt64Val);
        let _ = EvtClose(cfg);
        Ok((enabled?, max?))
    }
}

unsafe fn string_val(v: &EVT_VARIANT) -> Option<String> {
    (v.Type == EvtVarTypeString.0 as u32 && !v.Anonymous.StringVal.is_null())
        .then(|| v.Anonymous.StringVal.to_string().ok())
        .flatten()
}

unsafe fn uint_val(v: &EVT_VARIANT) -> Option<u64> {
    match v.Type {
        t if t == EvtVarTypeUInt64.0 as u32 || t == EvtVarTypeHexInt64.0 as u32 => {
            Some(v.Anonymous.UInt64Val)
        }
        t if t == EvtVarTypeUInt32.0 as u32 || t == EvtVarTypeHexInt32.0 as u32 => {
            Some(v.Anonymous.UInt32Val as u64)
        }
        t if t == EvtVarTypeUInt16.0 as u32 => Some(v.Anonymous.UInt16Val as u64),
        t if t == EvtVarTypeFileTime.0 as u32 => Some(v.Anonymous.FileTimeVal),
        _ => None,
    }
}

/// Image name of `pid`, only if that process already existed when the event was logged.
/// PIDs are reused, so a process created after the event is a different program (R-010).
fn process_name(pid: u32, event_ft: u64) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let name = (|| {
            let (mut created, mut exit, mut kernel, mut user) = Default::default();
            GetProcessTimes(h, &mut created, &mut exit, &mut kernel, &mut user).ok()?;
            let created: FILETIME = created;
            let created = ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64;
            if created > event_ft {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
                .ok()?;
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            path.rsplit('\\').next().map(str::to_string)
        })();
        let _ = CloseHandle(h);
        name
    }
}

impl WinDnsLog {
    fn render(&mut self, ev: EVT_HANDLE) -> Result<NewEvent, String> {
        let ctx = self.ctx.ok_or("render context missing")?;
        let (mut used, mut count) = (0u32, 0u32);
        unsafe {
            let size = (self.buf.len() * 8) as u32;
            let r = EvtRender(
                Some(ctx),
                ev,
                EvtRenderEventValues.0,
                size,
                Some(self.buf.as_mut_ptr() as _),
                &mut used,
                &mut count,
            );
            if let Err(e) = r {
                if !win32(&e, ERROR_INSUFFICIENT_BUFFER) {
                    return Err(format!("render failed: {e}"));
                }
                self.buf.resize((used as usize).div_ceil(8), 0);
                EvtRender(
                    Some(ctx),
                    ev,
                    EvtRenderEventValues.0,
                    used,
                    Some(self.buf.as_mut_ptr() as _),
                    &mut used,
                    &mut count,
                )
                .map_err(|e| format!("render failed: {e}"))?;
            }
            let vals =
                std::slice::from_raw_parts(self.buf.as_ptr() as *const EVT_VARIANT, count as usize);
            if vals.len() <= V_RESULTS {
                return Err("event has fewer fields than expected".into());
            }
            let ft = uint_val(&vals[V_TIME]).ok_or("missing TimeCreated")?;
            let name = string_val(&vals[V_NAME]).ok_or("missing QueryName")?;
            let (domain, domain_original) =
                normalize_domain(&name).map_err(|e| format!("invalid QueryName: {e}"))?;
            Ok(NewEvent {
                observed_at: filetime_to_unix_ms(ft),
                domain,
                domain_original,
                query_type: uint_val(&vals[V_TYPE]).and_then(|t| u16::try_from(t).ok()),
                status_code: uint_val(&vals[V_STATUS]).and_then(|s| u32::try_from(s).ok()),
                answers: string_val(&vals[V_RESULTS]).and_then(|s| bound_answers(&s)),
                app: uint_val(&vals[V_PID]).and_then(|p| process_name(p as u32, ft)),
                source_record_id: uint_val(&vals[V_RECORD]).and_then(|r| i64::try_from(r).ok()),
            })
        }
    }

    fn bookmark_xml(&self) -> Option<String> {
        let bm = self.bookmark?;
        let (mut used, mut count) = (0u32, 0u32);
        unsafe {
            let _ = EvtRender(
                None,
                bm,
                EvtRenderBookmark.0,
                0,
                None,
                &mut used,
                &mut count,
            );
            let mut buf = vec![0u16; (used as usize).div_ceil(2)];
            EvtRender(
                None,
                bm,
                EvtRenderBookmark.0,
                used,
                Some(buf.as_mut_ptr() as _),
                &mut used,
                &mut count,
            )
            .ok()?;
            Some(
                String::from_utf16_lossy(&buf)
                    .trim_end_matches('\0')
                    .to_string(),
            )
        }
    }
}

impl DnsSource for WinDnsLog {
    fn inspect(&self) -> Inspection {
        match channel_config() {
            Ok((true, max)) => Inspection { state: SourceState::Ready, log_max_bytes: Some(max) },
            Ok((false, max)) => Inspection {
                state: SourceState::SetupRequired(
                    "Windows DNS Client logging is turned off. Turning it on is a one-time change that needs \
                     administrator approval."
                        .into(),
                ),
                log_max_bytes: Some(max),
            },
            Err(e) if win32(&e, ERROR_EVT_CHANNEL_NOT_FOUND) => Inspection {
                state: SourceState::Unavailable("This Windows installation has no DNS Client operational log.".into()),
                log_max_bytes: None,
            },
            Err(e) if win32(&e, ERROR_ACCESS_DENIED) => Inspection {
                state: SourceState::PermissionRequired("This Windows account is not allowed to read the DNS Client log.".into()),
                log_max_bytes: None,
            },
            Err(e) => Inspection { state: SourceState::Error(format!("Could not inspect the DNS Client log: {e}")), log_max_bytes: None },
        }
    }

    fn start(&mut self, resume: Option<&str>) -> Result<StartInfo, String> {
        self.stop();
        unsafe {
            let paths = [
                w!("Event/System/TimeCreated/@SystemTime"),
                w!("Event/System/EventRecordID"),
                w!("Event/System/Execution/@ProcessID"),
                w!("Event/EventData/Data[@Name='QueryName']"),
                w!("Event/EventData/Data[@Name='QueryType']"),
                w!("Event/EventData/Data[@Name='QueryStatus']"),
                w!("Event/EventData/Data[@Name='QueryResults']"),
            ];
            self.ctx = Some(
                EvtCreateRenderContext(Some(&paths), EvtRenderContextValues.0)
                    .map_err(|e| e.to_string())?,
            );
            self.buf = vec![0u64; 512];
            // Initially signalled so the first wait drains any backlog already in the log.
            let signal = CreateEventW(None, false, true, None).map_err(|e| e.to_string())?;
            self.signal = Some(signal);

            let subscribe = |bm: Option<EVT_HANDLE>, flags: u32| {
                EvtSubscribe(None, Some(signal), CHANNEL, QUERY, bm, None, None, flags)
            };
            let mut resumed = true;
            let sub = match resume {
                Some(xml) => {
                    let bm = EvtCreateBookmark(&HSTRING::from(xml)).map_err(|e| e.to_string())?;
                    self.bookmark = Some(bm);
                    match subscribe(
                        Some(bm),
                        EvtSubscribeStartAfterBookmark.0 | EvtSubscribeStrict.0,
                    ) {
                        Ok(s) => s,
                        Err(_) => {
                            // The bookmarked record is gone (log wrapped or cleared): read what survives.
                            resumed = false;
                            subscribe(None, EvtSubscribeStartAtOldestRecord.0)
                                .map_err(|e| e.to_string())?
                        }
                    }
                }
                None => {
                    self.bookmark =
                        Some(EvtCreateBookmark(PCWSTR::null()).map_err(|e| e.to_string())?);
                    subscribe(None, EvtSubscribeStartAtOldestRecord.0).map_err(|e| e.to_string())?
                }
            };
            self.sub = Some(sub);
            Ok(StartInfo { resumed })
        }
    }

    fn next_batch(&mut self, wait: Duration, max: usize) -> Result<Batch, String> {
        let (Some(signal), Some(sub), Some(bm)) = (self.signal, self.sub, self.bookmark) else {
            return Err("source is not started".into());
        };
        let mut batch = Batch::default();
        unsafe {
            if WaitForSingleObject(signal, wait.as_millis() as u32) != WAIT_OBJECT_0 {
                return Ok(batch);
            }
            let mut handles = [0isize; 64];
            let mut drained = false;
            while batch.events.len() + batch.rejected.len() < max {
                let mut n = 0u32;
                let want = handles
                    .len()
                    .min(max - batch.events.len() - batch.rejected.len());
                match EvtNext(sub, &mut handles[..want], 0, 0, &mut n) {
                    Ok(()) => {}
                    Err(e) if win32(&e, ERROR_NO_MORE_ITEMS) => {
                        drained = true;
                        break;
                    }
                    Err(e) => return Err(format!("reading the DNS Client log failed: {e}")),
                }
                for &raw in &handles[..n as usize] {
                    let h = EVT_HANDLE(raw);
                    match self.render(h) {
                        Ok(ev) => batch.events.push(ev),
                        Err(reason) => batch.rejected.push(reason),
                    }
                    let _ = EvtUpdateBookmark(bm, h);
                    let _ = EvtClose(h);
                }
            }
            if !drained {
                let _ = SetEvent(signal); // more events remain; don't wait for the next OS signal
            }
        }
        if !batch.events.is_empty() || !batch.rejected.is_empty() {
            batch.bookmark = self.bookmark_xml();
        }
        Ok(batch)
    }

    fn stop(&mut self) {
        unsafe {
            for h in [self.sub.take(), self.ctx.take(), self.bookmark.take()]
                .into_iter()
                .flatten()
            {
                let _ = EvtClose(h);
            }
            if let Some(s) = self.signal.take() {
                let _ = CloseHandle(s);
            }
        }
    }
}

impl Drop for WinDnsLog {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_conversion() {
        assert_eq!(filetime_to_unix_ms(116_444_736_000_000_000), 0);
        // 2026-11-28T17:39:07.380Z
        assert_eq!(
            filetime_to_unix_ms(134_403_611_473_800_000),
            1_795_887_547_380
        );
    }

    /// Real DNS smoke test (spec 12 §6). Needs the DNS Client log enabled; run with
    /// `cargo test -- --ignored real_lookup`. Uses a reserved `.example` name, so no public domain is required.
    #[test]
    #[ignore]
    fn real_lookup_is_captured() {
        let mut src = WinDnsLog::default();
        assert_eq!(
            src.inspect().state,
            SourceState::Ready,
            "enable the log first: {ENABLE_COMMAND}"
        );
        src.start(None).unwrap();
        while !src
            .next_batch(Duration::from_millis(200), 500)
            .unwrap()
            .events
            .is_empty()
        {} // skip backlog
        let probe = format!("dnslens-smoke-{}.example", std::process::id());
        let _ = std::net::ToSocketAddrs::to_socket_addrs(&(probe.as_str(), 80));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut found = None;
        while found.is_none() && std::time::Instant::now() < deadline {
            found = src
                .next_batch(Duration::from_millis(500), 500)
                .unwrap()
                .events
                .into_iter()
                .find(|e| e.domain == probe);
        }
        let ev = found.expect("probe lookup not captured within 5 s");
        assert!(ev.source_record_id.is_some());
        let app = ev.app.clone().unwrap_or_default().to_ascii_lowercase();
        assert!(
            app.starts_with("dns_lens") || app.starts_with("dns-lens"),
            "requesting app should be this test binary, got {:?}",
            ev.app
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        assert!(
            (now - ev.observed_at).abs() < 10_000,
            "timestamp should be recent"
        );
    }
}
