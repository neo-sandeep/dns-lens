//! Source contract (spec 08 §6–7). UI and storage depend on these types, never on a platform API.

#[cfg(windows)]
pub mod windows;

use crate::dns::NewEvent;
use serde::Serialize;
use std::time::Duration;

/// Typed collector state (spec 08 §6). The UI derives "waiting for events" from
/// `Running` + no `last_event_at`; it never infers `Running` on its own.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum SourceState {
    // spec 08 §6 also defines `not_configured`; add it with the first source that needs app configuration.
    Checking,
    Ready,
    Running,
    Stopped,
    PermissionRequired(String),
    Unavailable(String),
    Degraded(String),
    Error(String),
    SetupRequired(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStatus {
    pub source_name: &'static str,
    pub state: SourceState,
    pub last_event_at: Option<i64>,
    pub events_stored: i64,
    pub rejected: u64,
    pub log_max_bytes: Option<u64>,
    pub retry_in_secs: Option<u64>,
    pub coverage: &'static str,
    /// Newest first, at most MAX_PROBLEMS: recent non-running states for Diagnostics (FR-090).
    pub recent_problems: Vec<Problem>,
    /// Newest first, at most MAX_PROBLEMS: why recent source events were rejected (FR-022).
    /// Reasons never contain the domain, so they are safe for a diagnostics export.
    pub recent_rejections: Vec<Rejected>,
    pub app_version: &'static str,
}

pub const MAX_PROBLEMS: usize = 10;

#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub at: i64, // unix ms
    pub state: SourceState,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rejected {
    pub at: i64, // unix ms, when DNS Lens rejected it
    pub reason: String,
}

impl SourceState {
    /// States that mean "not collecting because something is wrong" (not checking/ready/stopped).
    pub fn is_problem(&self) -> bool {
        matches!(
            self,
            Self::PermissionRequired(_)
                | Self::Unavailable(_)
                | Self::Degraded(_)
                | Self::Error(_)
                | Self::SetupRequired(_)
        )
    }
}

pub const WINDOWS_SOURCE_NAME: &str = "Windows DNS Client log";
pub const WINDOWS_COVERAGE: &str = "Sees DNS lookups made through the Windows DNS Client, including answers served from \
the Windows cache and Windows-level DNS-over-HTTPS. Does not see Chrome or Edge page lookups while their built-in DNS \
client is on, browser Secure DNS, or apps and VPNs that use their own resolver. Lookups logged while DNS Lens is closed \
survive only until the Windows log wraps (about 70 lookups at the default 1 MB size).";

impl SourceStatus {
    pub fn initial() -> Self {
        Self {
            source_name: WINDOWS_SOURCE_NAME,
            state: SourceState::Checking,
            last_event_at: None,
            events_stored: 0,
            rejected: 0,
            log_max_bytes: None,
            retry_in_secs: None,
            coverage: WINDOWS_COVERAGE,
            recent_problems: Vec::new(),
            recent_rejections: Vec::new(),
            app_version: env!("CARGO_PKG_VERSION"),
        }
    }
}

pub struct Inspection {
    pub state: SourceState, // Ready when start() may be called
    pub log_max_bytes: Option<u64>,
}

pub struct StartInfo {
    /// False when a saved position existed but could not be resumed (records were lost).
    pub resumed: bool,
}

#[derive(Default)]
pub struct Batch {
    pub events: Vec<NewEvent>,
    pub rejected: Vec<String>,
    pub bookmark: Option<String>,
}

pub trait DnsSource {
    fn inspect(&self) -> Inspection;
    fn start(&mut self, resume: Option<&str>) -> Result<StartInfo, String>;
    /// Waits up to `wait` for events and returns at most `max`. An empty batch is normal.
    fn next_batch(&mut self, wait: Duration, max: usize) -> Result<Batch, String>;
    /// Idempotent; detaches the viewer. The OS keeps logging.
    fn stop(&mut self);
}
