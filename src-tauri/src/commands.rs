//! Narrow, typed Tauri commands (spec 07 §3). Inputs are validated again here (trust boundary).

use crate::dns::DnsEvent;
use crate::sources::SourceStatus;
use crate::storage::maintenance::{self as maint, ImportBatch};
use crate::storage::portability::{self as port, Format, Parsed, Rejection};
use crate::storage::{self, Cursor, EventDetail, Filter, FilterOptions, StoredGap};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::State;
use tauri::{AppHandle, Emitter, Manager};

pub struct AppState {
    pub status: Arc<Mutex<SourceStatus>>,
    /// Opened lazily: the collector thread creates and migrates the database first.
    pub reader: Mutex<Option<Connection>>,
    pub db_path: PathBuf,
    /// Asks the collector to inspect the source now instead of waiting for its next retry.
    pub wake: Arc<AtomicBool>,
    /// False while the user has stopped collection (Live page); the OS keeps logging meanwhile.
    pub collecting: Arc<AtomicBool>,
    /// Opened lazily for imports, deletions and settings; the collector keeps its own writer.
    pub writer: Mutex<Option<Connection>>,
    /// A parsed file waiting for the user to confirm the import (FR-073).
    pub pending_import: Mutex<Option<PendingImport>>,
    /// Closing the window hides it to the tray and collection continues (Q12, opt-in).
    pub tray_mode: Arc<AtomicBool>,
}

/// Settings key for tray mode; "1" = on. Anything else (or missing) = off, the default.
pub const TRAY_KEY: &str = "tray_mode";

pub struct PendingImport {
    file: String,
    format: Format,
    parsed: Parsed,
}

#[derive(Debug, Serialize)]
pub struct CommandError {
    code: &'static str,
    message: String,
}

impl CommandError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventPage {
    events: Vec<DnsEvent>,
    next: Option<Cursor>,
}

#[tauri::command]
pub async fn get_status(state: State<'_, AppState>) -> Result<SourceStatus, CommandError> {
    let s = state
        .status
        .lock()
        .map_err(|_| CommandError::new("internal", "status unavailable"))?;
    Ok(s.clone())
}

/// Runs `f` on the shared read-only connection, opening it on first use.
fn with_reader<T>(
    state: &AppState,
    f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Result<T, CommandError> {
    let mut guard = state
        .reader
        .lock()
        .map_err(|_| CommandError::new("internal", "database lock poisoned"))?;
    if guard.is_none() {
        let conn = storage::open_reader(&state.db_path).map_err(|e| {
            CommandError::new(
                "database_unavailable",
                format!("History is not available yet: {e}"),
            )
        })?;
        *guard = Some(conn);
    }
    f(guard.as_ref().expect("reader set above"))
        .map_err(|e| CommandError::new("database_error", e.to_string()))
}

// Domains are at most 253 characters; Windows paths at most 260.
const MAX_SEARCH: usize = 253;
const MAX_APP: usize = 260;

/// Trims text filters, drops empty ones and bounds their length (trust boundary).
fn clean(mut filter: Filter) -> Result<Filter, CommandError> {
    let tidy =
        |v: Option<String>, max: usize, what: &str| -> Result<Option<String>, CommandError> {
            match v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                Some(s) if s.chars().count() > max => Err(CommandError::new(
                    "invalid_argument",
                    format!("{what} must be at most {max} characters"),
                )),
                v => Ok(v),
            }
        };
    // Stored domains are ASCII-lowercased (spec 09 §4), so the search is too.
    filter.search = tidy(filter.search, MAX_SEARCH, "search")?.map(|s| s.to_ascii_lowercase());
    filter.app = tidy(filter.app, MAX_APP, "app")?;
    filter.site = tidy(filter.site, MAX_SEARCH, "site")?.map(|s| s.to_ascii_lowercase());
    Ok(filter)
}

#[tauri::command]
pub async fn list_events(
    state: State<'_, AppState>,
    filter: Option<Filter>,
    after: Option<Cursor>,
    limit: Option<u32>,
) -> Result<EventPage, CommandError> {
    let limit = limit.unwrap_or(100);
    if !(1..=500).contains(&limit) {
        return Err(CommandError::new(
            "invalid_argument",
            "limit must be between 1 and 500",
        ));
    }
    let filter = clean(filter.unwrap_or_default())?;
    let events = with_reader(&state, |c| storage::list_events(c, &filter, after, limit))?;
    let next = (events.len() == limit as usize)
        .then(|| {
            events.last().map(|e| Cursor {
                observed_at: e.observed_at,
                id: e.id,
            })
        })
        .flatten();
    Ok(EventPage { events, next })
}

#[tauri::command]
pub async fn get_event(state: State<'_, AppState>, id: i64) -> Result<EventDetail, CommandError> {
    with_reader(&state, |c| storage::get_event(c, id))?
        .ok_or_else(|| CommandError::new("not_found", "This record is no longer stored"))
}

#[tauri::command]
pub async fn filter_options(state: State<'_, AppState>) -> Result<FilterOptions, CommandError> {
    with_reader(&state, storage::filter_options)
}

#[tauri::command]
pub async fn list_gaps(state: State<'_, AppState>) -> Result<Vec<StoredGap>, CommandError> {
    with_reader(&state, |c| storage::list_gaps(c, 20))
}

/// Shows the Windows UAC prompt for the fixed wevtutil command; only runs when the user clicks.
#[tauri::command]
pub async fn enable_dns_log(
    state: State<'_, AppState>,
    increase_size: bool,
) -> Result<(), CommandError> {
    #[cfg(windows)]
    {
        use crate::setup::{
            dns_log::{enable, LARGE_LOG_BYTES},
            elevate::ElevateError,
        };
        // "Increase" must never shrink a log someone already made larger (it would drop events).
        let current = state.status.lock().unwrap().log_max_bytes;
        let increase_size = increase_size && current.is_none_or(|b| b < LARGE_LOG_BYTES);
        let result = tauri::async_runtime::spawn_blocking(move || enable(increase_size))
            .await
            .map_err(|e| CommandError::new("internal", e.to_string()))?;
        state.wake.store(true, Ordering::SeqCst);
        match result {
            Ok(()) => Ok(()),
            Err(ElevateError::Declined) => Err(CommandError::new(
                "declined",
                "Administrator approval was declined. Nothing was changed.",
            )),
            Err(ElevateError::Failed(m)) => Err(CommandError::new(
                "setup_failed",
                format!("Windows DNS logging could not be changed: {m}"),
            )),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (state, increase_size, Ordering::SeqCst);
        Err(CommandError::new(
            "unsupported",
            "Only available on Windows",
        ))
    }
}

#[cfg(windows)]
#[tauri::command]
pub async fn browser_coverage() -> Result<Vec<crate::setup::browser::BrowserCoverage>, CommandError>
{
    crate::setup::browser::status().map_err(|m| CommandError::new("registry_error", m))
}

/// Writes or removes the two machine-wide browser policies via UAC; only runs when the user clicks.
#[cfg(windows)]
#[tauri::command]
pub async fn set_browser_coverage(
    on: bool,
) -> Result<Vec<crate::setup::browser::BrowserCoverage>, CommandError> {
    // Blocks on the UAC prompt, so it runs off the async runtime.
    tauri::async_runtime::spawn_blocking(move || crate::setup::browser::set(on))
        .await
        .map_err(|e| CommandError::new("internal", e.to_string()))?
        .map_err(|m| CommandError::new("setup_failed", m))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundSettings {
    tray_mode: bool,
    start_at_login: bool,
}

#[cfg(windows)]
#[tauri::command]
pub async fn background_settings(
    state: State<'_, AppState>,
) -> Result<BackgroundSettings, CommandError> {
    Ok(BackgroundSettings {
        tray_mode: state.tray_mode.load(Ordering::SeqCst),
        start_at_login: crate::setup::autostart::enabled()
            .map_err(|m| CommandError::new("registry_error", m))?,
    })
}

/// Saves tray mode and start at login. Start at login launches hidden, so it requires tray mode;
/// the order of the steps keeps that true even if one of them fails.
#[cfg(windows)]
#[tauri::command]
pub async fn set_background(
    state: State<'_, AppState>,
    tray_mode: bool,
    start_at_login: bool,
) -> Result<BackgroundSettings, CommandError> {
    use crate::setup::autostart;
    if start_at_login && !tray_mode {
        return Err(CommandError::new(
            "invalid_argument",
            "Start at login needs \"Keep running in the tray\" turned on",
        ));
    }
    let reg = |m| CommandError::new("registry_error", m);
    if !start_at_login {
        autostart::set(false).map_err(reg)?;
    }
    with_writer(&state, |c| {
        maint::set_setting(c, TRAY_KEY, if tray_mode { "1" } else { "0" })
    })?;
    state.tray_mode.store(tray_mode, Ordering::SeqCst);
    if start_at_login {
        autostart::set(true).map_err(reg)?;
    }
    background_settings(state).await
}

const DAY_MS: i64 = 86_400_000;

/// Overview for one stated scope. The range is a fixed choice, not a raw timestamp, so the
/// backend decides both the start and the bucket size (FR-034, FR-064).
#[tauri::command]
pub async fn overview(
    state: State<'_, AppState>,
    range: String,
    browsers_only: bool,
    tz_offset_minutes: i64,
) -> Result<storage::stats::Overview, CommandError> {
    if !(-14 * 60..=14 * 60).contains(&tz_offset_minutes) {
        return Err(CommandError::new(
            "invalid_argument",
            "time zone offset out of range",
        ));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let (span, bucket_ms) = match range.as_str() {
        "24h" => (Some(DAY_MS), 3_600_000),
        "7d" => (Some(7 * DAY_MS), DAY_MS),
        "30d" => (Some(30 * DAY_MS), DAY_MS),
        "all" => (None, DAY_MS),
        _ => return Err(CommandError::new("invalid_argument", "unknown range")),
    };
    let scope = storage::stats::Scope {
        since: span.map(|s| now - s),
        browsers_only,
        bucket_ms,
        tz_offset_ms: tz_offset_minutes * 60_000,
    };
    with_reader(&state, |c| storage::stats::overview(c, &scope))
}

/// Live page: stops or restarts reading the Windows log. Windows keeps logging while stopped;
/// on start DNS Lens catches up from its bookmark (a gap is recorded if the log wrapped).
#[tauri::command]
pub async fn set_collecting(state: State<'_, AppState>, on: bool) -> Result<(), CommandError> {
    state.collecting.store(on, Ordering::SeqCst);
    state.wake.store(true, Ordering::SeqCst);
    Ok(())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn db_error(e: rusqlite::Error) -> CommandError {
    CommandError::new("database_error", e.to_string())
}

fn lock<T>(m: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>, CommandError> {
    m.lock()
        .map_err(|_| CommandError::new("internal", "state lock poisoned"))
}

/// Runs `f` on the command-side writer connection, opening it on first use.
fn with_writer<T>(
    state: &AppState,
    f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
) -> Result<T, CommandError> {
    let mut guard = lock(&state.writer)?;
    if guard.is_none() {
        *guard = Some(storage::open_writer(&state.db_path).map_err(|e| {
            CommandError::new(
                "database_unavailable",
                format!("The database could not be opened: {e}"),
            )
        })?);
    }
    f(guard.as_mut().expect("writer set above")).map_err(db_error)
}

/// After any change to stored rows: update the stored count and tell every page to reload.
fn history_changed(app: &AppHandle, state: &AppState) -> Result<(), CommandError> {
    let n = with_writer(state, |c| storage::count_events(c))?;
    let snapshot = {
        let mut s = lock(&state.status)?;
        s.events_stored = n;
        s.clone()
    };
    let _ = app.emit("source-status", snapshot);
    let _ = app.emit("history-changed", ());
    Ok(())
}

/// The system file dialogs are attached to this window, so they behave as modal dialogs.
fn main_window(app: &AppHandle) -> Result<tauri::WebviewWindow, CommandError> {
    app.get_webview_window("main")
        .ok_or_else(|| CommandError::new("internal", "main window not found"))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| CommandError::new("internal", e.to_string()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleRow {
    timestamp: i64,
    domain: String,
    query_type: Option<u16>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    file: String,
    format: Format,
    total: usize,
    accepted: usize,
    rejected: usize,
    rejections: Vec<Rejection>,
    unknown_fields: Vec<String>,
    first: Option<i64>,
    last: Option<i64>,
    sample: Vec<SampleRow>,
}

/// Opens the system file dialog, then reads and validates the chosen file. Nothing is stored
/// until `import_commit`. Returns None when the user cancels the dialog.
#[tauri::command]
pub async fn import_choose(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportPreview>, CommandError> {
    let window = main_window(&app)?;
    let picked = blocking(move || {
        rfd::FileDialog::new()
            .set_title("Import DNS records")
            .add_filter("DNS Lens Format v1 (CSV or JSON)", &["csv", "json"])
            .set_parent(&window)
            .pick_file()
    })
    .await?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let file = port::display_name(&path);
    let format = Format::from_path(&path)
        .ok_or_else(|| CommandError::new("invalid_file", "Choose a .csv or .json file."))?;
    let parsed = blocking(move || -> Result<Parsed, String> {
        let size = std::fs::metadata(&path)
            .map_err(|e| format!("The file could not be read: {e}"))?
            .len();
        if size > port::MAX_FILE_BYTES {
            return Err("The file is larger than 100 MB.".into());
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("The file could not be read: {e}"))?;
        port::parse(&bytes, format, now_ms())
    })
    .await?
    .map_err(|m| CommandError::new("invalid_file", m))?;
    let preview = ImportPreview {
        file: file.clone(),
        format,
        total: parsed.total,
        accepted: parsed.rows.len(),
        rejected: parsed.rejected_count,
        rejections: parsed.rejected.clone(),
        unknown_fields: parsed.unknown_fields.clone(),
        first: parsed.rows.iter().map(|e| e.observed_at).min(),
        last: parsed.rows.iter().map(|e| e.observed_at).max(),
        sample: parsed
            .rows
            .iter()
            .take(5)
            .map(|e| SampleRow {
                timestamp: e.observed_at,
                domain: e.domain.clone(),
                query_type: e.query_type,
            })
            .collect(),
    };
    *lock(&state.pending_import)? = Some(PendingImport {
        file,
        format,
        parsed,
    });
    Ok(Some(preview))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    batch_id: i64,
    imported: usize,
}

#[tauri::command]
pub async fn import_commit(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ImportResult, CommandError> {
    let pending = lock(&state.pending_import)?.take().ok_or_else(|| {
        CommandError::new("no_import", "There is no file waiting to be imported.")
    })?;
    if pending.parsed.rows.is_empty() {
        return Err(CommandError::new(
            "invalid_file",
            "The file has no valid rows to import.",
        ));
    }
    let (batch_id, imported) = with_writer(&state, |c| {
        port::insert_import(c, &pending.file, pending.format, &pending.parsed, now_ms())
    })?;
    history_changed(&app, &state)?;
    Ok(ImportResult { batch_id, imported })
}

#[tauri::command]
pub async fn import_cancel(state: State<'_, AppState>) -> Result<(), CommandError> {
    *lock(&state.pending_import)? = None;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    file: String,
    rows: usize,
}

/// Opens the system save dialog and writes matching rows (all rows when `filter` is None).
#[tauri::command]
pub async fn export_events(
    app: AppHandle,
    state: State<'_, AppState>,
    format: Format,
    filter: Option<Filter>,
) -> Result<Option<ExportResult>, CommandError> {
    let filter = clean(filter.unwrap_or_default())?;
    let ext = if format == Format::Csv { "csv" } else { "json" };
    let suggested = format!("dns-lens-export.{ext}");
    let window = main_window(&app)?;
    let picked = blocking(move || {
        rfd::FileDialog::new()
            .set_title("Export DNS records")
            .set_file_name(&suggested)
            .add_filter(if ext == "csv" { "CSV" } else { "JSON" }, &[ext])
            .set_parent(&window)
            .save_file()
    })
    .await?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let db_path = state.db_path.clone();
    let file = port::display_name(&path);
    let rows = blocking(move || -> Result<usize, String> {
        // A dedicated read connection, so a long export never blocks the History page.
        let conn = storage::open_reader(&db_path).map_err(|e| e.to_string())?;
        let names: std::collections::HashMap<i64, String> = storage::filter_options(&conn)
            .map_err(|e| e.to_string())?
            .sources
            .into_iter()
            .map(|s| (s.id, s.name))
            .collect();
        let name = |id: i64| names.get(&id).cloned().unwrap_or_default();
        port::export_to_path(&conn, &filter, format, &name, &path)
    })
    .await?
    .map_err(|m| {
        CommandError::new(
            "export_failed",
            format!("Export failed; stored history is unchanged. {m}"),
        )
    })?;
    Ok(Some(ExportResult { file, rows }))
}

/// FR-091/092: a diagnostics bundle with no DNS records — collector status, recent problems,
/// rejection reasons (which never contain domains) and coverage-gap times only.
fn diagnostics_report(status: &SourceStatus, gaps: &[StoredGap], now: i64) -> serde_json::Value {
    serde_json::json!({
        "product": "DNS Lens",
        "appVersion": status.app_version,
        "os": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        "generatedAt": now,
        "contents": "Collector status, recent problems, rejection reasons and coverage-gap times. \
                     No DNS records, domain names or app names are included.",
        "status": status,
        "coverageGaps": gaps,
    })
}

/// Saves the diagnostics bundle where the user chooses. Returns the file name, or None if cancelled.
#[tauri::command]
pub async fn export_diagnostics(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    let status = state
        .status
        .lock()
        .map_err(|_| CommandError::new("internal", "status unavailable"))?
        .clone();
    // Gaps are optional: a missing database must not block a diagnostics export.
    let gaps = with_reader(&state, |c| storage::list_gaps(c, 20)).unwrap_or_default();
    let text = serde_json::to_string_pretty(&diagnostics_report(&status, &gaps, now_ms()))
        .map_err(|e| CommandError::new("internal", e.to_string()))?;
    let window = main_window(&app)?;
    let picked = blocking(move || {
        rfd::FileDialog::new()
            .set_title("Save DNS Lens diagnostics")
            .set_file_name("dns-lens-diagnostics.json")
            .add_filter("JSON", &["json"])
            .set_parent(&window)
            .save_file()
    })
    .await?;
    let Some(path) = picked else {
        return Ok(None);
    };
    std::fs::write(&path, text).map_err(|e| {
        CommandError::new(
            "export_failed",
            format!("Diagnostics could not be saved: {e}"),
        )
    })?;
    Ok(Some(port::display_name(&path)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSettings {
    retention_days: u32,
    /// None when the size could not be read (shown as "unknown", never as 0).
    database_bytes: Option<u64>,
    database_path: String,
    imports: Vec<ImportBatch>,
}

#[tauri::command]
pub async fn data_settings(state: State<'_, AppState>) -> Result<DataSettings, CommandError> {
    let (retention_days, imports) = with_writer(&state, |c| {
        Ok((maint::retention_days(c)?, maint::list_imports(c)?))
    })?;
    let main = std::fs::metadata(&state.db_path).map(|m| m.len()).ok();
    // No WAL file is normal (checkpointed); any other error makes the total unknown.
    let wal = match std::fs::metadata(state.db_path.with_extension("sqlite3-wal")) {
        Ok(m) => Some(m.len()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(0),
        Err(_) => None,
    };
    Ok(DataSettings {
        retention_days,
        database_bytes: main.zip(wal).map(|(a, b)| a + b),
        database_path: state.db_path.display().to_string(),
        imports,
    })
}

/// Saves the retention setting and applies it immediately. Returns rows deleted.
#[tauri::command]
pub async fn set_retention(
    app: AppHandle,
    state: State<'_, AppState>,
    days: u32,
) -> Result<usize, CommandError> {
    if days > maint::MAX_RETENTION_DAYS {
        return Err(CommandError::new(
            "invalid_argument",
            "retention must be 0 (keep everything) to 3650 days",
        ));
    }
    let deleted = with_writer(&state, |c| {
        maint::set_setting(c, maint::RETENTION_KEY, &days.to_string())?;
        maint::apply_retention(c, now_ms())
    })?;
    history_changed(&app, &state)?;
    Ok(deleted)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeleteScope {
    All,
    OlderThan { days: u32 },
    Import { id: i64 },
}

/// Deletes stored records. The UI asks for explicit confirmation before calling this (FR-046).
#[tauri::command]
pub async fn delete_history(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: DeleteScope,
) -> Result<usize, CommandError> {
    let deleted = with_writer(&state, |c| match scope {
        DeleteScope::All => maint::delete_all(c),
        DeleteScope::OlderThan { days } => {
            maint::delete_before(c, now_ms() - days as i64 * 86_400_000)
        }
        DeleteScope::Import { id } => maint::delete_import(c, id),
    })?;
    history_changed(&app, &state)?;
    Ok(deleted)
}

#[tauri::command]
pub async fn compact_database(state: State<'_, AppState>) -> Result<(), CommandError> {
    with_writer(&state, |c| maint::compact(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::Rejected;

    #[test]
    fn diagnostics_carry_version_and_reasons_but_no_records() {
        let mut s = SourceStatus::initial();
        s.recent_rejections.push(Rejected {
            at: 5,
            reason: "invalid QueryName: empty domain".into(),
        });
        let gaps = [StoredGap {
            start: 1,
            end: 2,
            reason: "wrapped".into(),
        }];
        let r = diagnostics_report(&s, &gaps, 9);
        assert_eq!(r["appVersion"], env!("CARGO_PKG_VERSION"));
        assert_eq!(
            r["status"]["recentRejections"][0]["reason"],
            "invalid QueryName: empty domain"
        );
        assert_eq!(r["coverageGaps"][0]["end"], 2);
        // SourceStatus is the only per-collector data; it must stay free of record fields.
        let text = r.to_string();
        for field in ["\"domain\"", "\"answers\"", "\"app\":"] {
            assert!(
                !text.contains(field),
                "diagnostics must not contain {field}"
            );
        }
    }
}
