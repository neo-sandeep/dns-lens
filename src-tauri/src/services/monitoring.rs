//! Collector thread: source → normalize (in adapter) → SQLite (with bookmark) → UI notification.
//! One thread, one writer connection. The OS log is the buffer, so there is no in-memory queue
//! to overflow; when writes fail we stop reading and resume from the last committed bookmark.

use crate::dns::DnsEvent;
use crate::sources::{DnsSource, Problem, Rejected, SourceState, SourceStatus, MAX_PROBLEMS};
use crate::storage::{self, Gap};
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

const BATCH_MAX: usize = 500;
const WAIT: Duration = Duration::from_millis(500);
const RECHECK: Duration = Duration::from_secs(30);
const PRUNE_EVERY: Duration = Duration::from_secs(3600);
const GAP_REASON: &str = "The Windows log wrapped before DNS Lens read these events";

type StatusHook = Box<dyn Fn(&SourceStatus) + Send>;
type RowsHook = Box<dyn Fn(&[DnsEvent]) + Send>;

/// Shared status plus notification hooks (Tauri events in the app, recorders in tests).
pub struct Reporter {
    pub status: Arc<Mutex<SourceStatus>>,
    pub on_status: StatusHook,
    pub on_rows: RowsHook,
}

impl Reporter {
    fn update(&self, f: impl FnOnce(&mut SourceStatus)) {
        let changed = {
            let mut s = self.status.lock().unwrap();
            let before = format!("{s:?}");
            let old_state = s.state.clone();
            f(&mut s);
            if s.state != old_state && s.state.is_problem() {
                let p = Problem {
                    at: now_ms(),
                    state: s.state.clone(),
                };
                s.recent_problems.insert(0, p);
                s.recent_problems.truncate(MAX_PROBLEMS);
            }
            // Avoid flooding the UI with identical notifications.
            (before != format!("{s:?}")).then(|| s.clone())
        };
        if let Some(s) = changed {
            (self.on_status)(&s);
        }
    }
}

struct Backoff(Duration);
impl Backoff {
    fn new() -> Self {
        Self(Duration::from_secs(1))
    }
    fn next(&mut self) -> Duration {
        let d = self.0;
        self.0 = (self.0 * 2).min(Duration::from_secs(300));
        d
    }
    fn reset(&mut self) {
        self.0 = Duration::from_secs(1);
    }
}

/// Sleeps for `d`, returning early on stop or when a re-check was requested (e.g. after setup).
fn sleep_unless_stopped(d: Duration, stop: &AtomicBool, wake: &AtomicBool) {
    let end = Instant::now() + d;
    while !stop.load(Ordering::SeqCst) && Instant::now() < end {
        if wake.swap(false, Ordering::SeqCst) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn spawn(
    app: AppHandle,
    db_path: PathBuf,
    status: Arc<Mutex<SourceStatus>>,
    stop: Arc<AtomicBool>,
    wake: Arc<AtomicBool>,
    collecting: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("dns-collector".into())
        .spawn(move || {
            let (a1, a2) = (app.clone(), app);
            let rep = Reporter {
                status,
                on_status: Box::new(move |s| drop(a1.emit("source-status", s))),
                on_rows: Box::new(move |rows| drop(a2.emit("dns-events", rows))),
            };
            let conn = match db_path.parent().map(std::fs::create_dir_all).transpose() {
                Err(e) => Err(format!("cannot create the data folder: {e}")),
                Ok(_) => storage::open_writer(&db_path).map_err(|e| e.to_string()),
            };
            let conn = match conn {
                Ok(c) => c,
                Err(e) => {
                    // Never recreate or overwrite an unreadable database (spec 09 §9).
                    rep.update(|s| {
                        s.state = SourceState::Error(format!(
                            "The DNS Lens database at {} could not be opened ({e}). Nothing was deleted or overwritten.",
                            db_path.display()
                        ))
                    });
                    return;
                }
            };
            #[cfg(windows)]
            run(&mut crate::sources::windows::WinDnsLog::default(), conn, &rep, &stop, &wake, &collecting);
            #[cfg(not(windows))]
            {
                drop((conn, stop, wake, collecting));
                rep.update(|s| s.state = SourceState::Unavailable("No supported DNS source on this platform yet.".into()));
            }
        })
        .expect("failed to start the collector thread")
}

pub fn run(
    src: &mut dyn DnsSource,
    mut conn: Connection,
    rep: &Reporter,
    stop: &AtomicBool,
    wake: &AtomicBool,
    collecting: &AtomicBool,
) {
    let source_id = match storage::ensure_source(
        &conn,
        "windows_dns_client",
        crate::sources::WINDOWS_SOURCE_NAME,
        crate::sources::WINDOWS_COVERAGE,
        now_ms(),
    ) {
        Ok(id) => id,
        Err(e) => {
            return rep.update(|s| {
                s.state = SourceState::Error(format!(
                    "DNS Lens could not prepare its database ({e}), so new lookups are not being collected. \
                     Existing history is safe. Restart DNS Lens; if this repeats, check free disk space."
                ))
            })
        }
    };
    // Retention (spec 09 §7): at start, then hourly whether collecting, stopped or retrying.
    // A failure is retried next time and never stops collection.
    let prune = |conn: &Connection| {
        if let Ok(n) = storage::maintenance::apply_retention(conn, now_ms()) {
            if n > 0 {
                if let Ok(total) = storage::count_events(conn) {
                    rep.update(|s| s.events_stored = total);
                }
            }
        }
    };
    prune(&conn);
    let mut last_prune = Instant::now();
    if let Ok(n) = storage::count_events(&conn) {
        rep.update(|s| s.events_stored = n);
    }
    let mut backoff = Backoff::new();
    let fail = |msg: String, backoff: &mut Backoff, degraded: bool| {
        let d = backoff.next();
        rep.update(|s| {
            s.state = if degraded {
                SourceState::Degraded(msg)
            } else {
                SourceState::Error(msg)
            };
            s.retry_in_secs = Some(d.as_secs());
        });
        sleep_unless_stopped(d, stop, wake);
    };

    'outer: while !stop.load(Ordering::SeqCst) {
        // Here too, so retention keeps running while collection is stopped or backing off.
        if last_prune.elapsed() >= PRUNE_EVERY {
            last_prune = Instant::now();
            prune(&conn);
        }
        if !collecting.load(Ordering::SeqCst) {
            // Stopped by the user: not an error, and Windows keeps logging meanwhile.
            rep.update(|s| {
                s.state = SourceState::Stopped;
                s.retry_in_secs = None;
            });
            sleep_unless_stopped(Duration::from_secs(1), stop, wake);
            continue;
        }
        let insp = src.inspect();
        rep.update(|s| s.log_max_bytes = insp.log_max_bytes);
        if insp.state != SourceState::Ready {
            let d = backoff.next();
            rep.update(|s| {
                s.state = insp.state.clone();
                s.retry_in_secs = Some(d.as_secs());
            });
            sleep_unless_stopped(d, stop, wake);
            continue;
        }
        let (bookmark, last_at) = match storage::source_cursor(&conn, source_id) {
            Ok(c) => c,
            Err(e) => {
                fail(
                    format!(
                        "DNS Lens could not read its saved position in the Windows log ({e}). \
                         Collection is paused and retries automatically; existing history is safe."
                    ),
                    &mut backoff,
                    false,
                );
                continue;
            }
        };
        rep.update(|s| s.last_event_at = s.last_event_at.or(last_at));
        // A saved position that could not be resumed means records were lost in between.
        let mut pending_gap = match src.start(bookmark.as_deref()) {
            Ok(info) => last_at.filter(|_| !info.resumed),
            Err(e) => {
                fail(
                    format!(
                        "DNS Lens could not attach to the Windows DNS Client log ({e}). New lookups are \
                         not being collected; retrying automatically. Existing history is safe. If this \
                         persists, check Sources → Windows DNS logging."
                    ),
                    &mut backoff,
                    false,
                );
                continue;
            }
        };
        rep.update(|s| {
            s.state = SourceState::Running;
            s.retry_in_secs = None;
        });

        let mut last_check = Instant::now();
        while !stop.load(Ordering::SeqCst) {
            if !collecting.load(Ordering::SeqCst) {
                src.stop();
                continue 'outer;
            }
            let batch = match src.next_batch(WAIT, BATCH_MAX) {
                Ok(b) => b,
                Err(e) => {
                    src.stop();
                    fail(
                        format!("{e}. Collection is paused and retries automatically; existing history is safe."),
                        &mut backoff,
                        false,
                    );
                    continue 'outer;
                }
            };
            if !batch.events.is_empty() || !batch.rejected.is_empty() {
                let first = batch.events.iter().map(|e| e.observed_at).min();
                let gap = match (pending_gap, first) {
                    (Some(start), Some(end)) if end > start => Some(Gap {
                        start,
                        end,
                        reason: GAP_REASON,
                    }),
                    _ => None,
                };
                match storage::insert_batch(
                    &mut conn,
                    source_id,
                    &batch.events,
                    batch.bookmark.as_deref(),
                    gap,
                ) {
                    Ok(rows) => {
                        if first.is_some() {
                            pending_gap = None;
                        }
                        backoff.reset();
                        let last = batch.events.iter().map(|e| e.observed_at).max();
                        rep.update(|s| {
                            s.state = SourceState::Running;
                            s.retry_in_secs = None;
                            s.events_stored += rows.len() as i64;
                            s.rejected += batch.rejected.len() as u64;
                            let at = now_ms();
                            // Oldest to newest, each pushed to the front, so the newest ends up first.
                            let skip = batch.rejected.len().saturating_sub(MAX_PROBLEMS);
                            for reason in batch.rejected.iter().skip(skip) {
                                s.recent_rejections.insert(
                                    0,
                                    Rejected {
                                        at,
                                        reason: reason.clone(),
                                    },
                                );
                            }
                            s.recent_rejections.truncate(MAX_PROBLEMS);
                            s.last_event_at = s.last_event_at.max(last);
                        });
                        if !rows.is_empty() {
                            (rep.on_rows)(&rows);
                        }
                    }
                    Err(e) => {
                        // Rows and bookmark were rolled back together; re-read from the saved bookmark.
                        src.stop();
                        fail(format!("New DNS events could not be saved ({e}). Existing history is safe; retrying."), &mut backoff, true);
                        continue 'outer;
                    }
                }
            }
            if last_prune.elapsed() >= PRUNE_EVERY {
                last_prune = Instant::now();
                prune(&conn);
            }
            if last_check.elapsed() >= RECHECK || wake.swap(false, Ordering::SeqCst) {
                last_check = Instant::now();
                let insp = src.inspect();
                rep.update(|s| s.log_max_bytes = insp.log_max_bytes);
                if insp.state != SourceState::Ready {
                    src.stop(); // e.g. logging was turned off while running
                    continue 'outer;
                }
            }
        }
        src.stop();
    }
    rep.update(|s| {
        s.state = SourceState::Stopped;
        s.retry_in_secs = None;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dns::NewEvent;
    use crate::sources::{Batch, Inspection, StartInfo};
    use std::collections::VecDeque;

    /// Test-only fixture source; never compiled into the app. Stops the run when its batches are used up.
    struct FakeSource {
        state: SourceState,
        resumed: bool,
        batches: VecDeque<Batch>,
        stop: Arc<AtomicBool>,
    }

    impl DnsSource for FakeSource {
        fn inspect(&self) -> Inspection {
            Inspection {
                state: self.state.clone(),
                log_max_bytes: Some(1 << 20),
            }
        }
        fn start(&mut self, _: Option<&str>) -> Result<StartInfo, String> {
            Ok(StartInfo {
                resumed: self.resumed,
            })
        }
        fn next_batch(&mut self, _: Duration, _: usize) -> Result<Batch, String> {
            Ok(self.batches.pop_front().unwrap_or_else(|| {
                self.stop.store(true, Ordering::SeqCst);
                Batch::default()
            }))
        }
        fn stop(&mut self) {}
    }

    fn ev(t: i64, rec: i64) -> NewEvent {
        NewEvent {
            observed_at: t,
            domain: "fixture.example".into(),
            domain_original: None,
            query_type: Some(1),
            status_code: Some(0),
            answers: None,
            app: None,
            source_record_id: Some(rec),
        }
    }

    type Harness = (Reporter, Arc<Mutex<Vec<SourceState>>>, Arc<Mutex<usize>>);

    fn harness() -> Harness {
        let states = Arc::new(Mutex::new(Vec::new()));
        let rows = Arc::new(Mutex::new(0));
        let (s2, r2) = (states.clone(), rows.clone());
        let rep = Reporter {
            status: Arc::new(Mutex::new(SourceStatus::initial())),
            on_status: Box::new(move |s| s2.lock().unwrap().push(s.state.clone())),
            on_rows: Box::new(move |r| *r2.lock().unwrap() += r.len()),
        };
        (rep, states, rows)
    }

    fn mem_db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        storage::migrate(&mut c).unwrap();
        c
    }

    fn fake(
        state: SourceState,
        resumed: bool,
        batches: Vec<Batch>,
        stop: &Arc<AtomicBool>,
    ) -> FakeSource {
        FakeSource {
            state,
            resumed,
            batches: batches.into(),
            stop: stop.clone(),
        }
    }

    #[test]
    fn setup_required_is_reported_and_never_shown_as_running() {
        let (rep, states, _) = harness();
        let stop = Arc::new(AtomicBool::new(false));
        let mut src = fake(
            SourceState::SetupRequired("log off".into()),
            true,
            vec![],
            &stop,
        );
        let s2 = stop.clone();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            s2.store(true, Ordering::SeqCst);
        });
        run(
            &mut src,
            mem_db(),
            &rep,
            &stop,
            &AtomicBool::new(false),
            &AtomicBool::new(true),
        );
        stopper.join().unwrap();
        let states = states.lock().unwrap();
        assert!(states.contains(&SourceState::SetupRequired("log off".into())));
        assert!(!states.contains(&SourceState::Running));
        assert_eq!(states.last(), Some(&SourceState::Stopped));
    }

    #[test]
    fn stopped_collection_reads_nothing_and_is_not_an_error() {
        let (rep, states, rows) = harness();
        let stop = Arc::new(AtomicBool::new(false));
        let batch = Batch {
            events: vec![ev(1000, 1)],
            ..Default::default()
        };
        let mut src = fake(SourceState::Ready, true, vec![batch], &stop);
        let s2 = stop.clone();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            s2.store(true, Ordering::SeqCst);
        });
        run(
            &mut src,
            mem_db(),
            &rep,
            &stop,
            &AtomicBool::new(false),
            &AtomicBool::new(false),
        );
        stopper.join().unwrap();
        assert_eq!(*rows.lock().unwrap(), 0);
        assert_eq!(src.batches.len(), 1, "the source must not be read");
        let states = states.lock().unwrap();
        assert!(!states.contains(&SourceState::Running));
        assert!(states.iter().all(|s| !s.is_problem()));
        assert!(rep.status.lock().unwrap().recent_problems.is_empty());
    }

    #[test]
    fn events_are_persisted_notified_and_counted() {
        let (rep, states, rows) = harness();
        let stop = Arc::new(AtomicBool::new(false));
        let batch = Batch {
            events: vec![ev(1000, 1), ev(1001, 2)],
            rejected: vec![
                "invalid QueryName: empty domain".into(),
                "missing TimeCreated".into(),
            ],
            bookmark: Some("<b/>".into()),
        };
        let mut src = fake(SourceState::Ready, true, vec![batch], &stop);
        run(
            &mut src,
            mem_db(),
            &rep,
            &stop,
            &AtomicBool::new(false),
            &AtomicBool::new(true),
        );
        assert_eq!(*rows.lock().unwrap(), 2);
        let s = rep.status.lock().unwrap();
        assert_eq!(
            (s.events_stored, s.rejected, s.last_event_at),
            (2, 2, Some(1001))
        );
        let reasons: Vec<_> = s
            .recent_rejections
            .iter()
            .map(|r| r.reason.as_str())
            .collect();
        assert_eq!(
            reasons,
            ["missing TimeCreated", "invalid QueryName: empty domain"]
        ); // newest first
        assert!(states.lock().unwrap().contains(&SourceState::Running));
    }

    #[test]
    fn lost_bookmark_records_a_coverage_gap() {
        let (rep, _, _) = harness();
        let stop = Arc::new(AtomicBool::new(false));
        let path =
            std::env::temp_dir().join(format!("dnslens-gap-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let mut w = storage::open_writer(&path).unwrap();
            let sid = storage::ensure_source(&w, "windows_dns_client", "x", "y", 0).unwrap();
            storage::insert_batch(&mut w, sid, &[ev(500, 1)], Some("<old/>"), None).unwrap();
        }
        let batch = Batch {
            events: vec![ev(9000, 50)],
            rejected: vec![],
            bookmark: Some("<new/>".into()),
        };
        let mut src = fake(SourceState::Ready, false, vec![batch], &stop);
        run(
            &mut src,
            storage::open_writer(&path).unwrap(),
            &rep,
            &stop,
            &AtomicBool::new(false),
            &AtomicBool::new(true),
        );
        let r = storage::open_reader(&path).unwrap();
        let gap: (i64, i64) = r
            .query_row("SELECT gap_start, gap_end FROM coverage_gaps", [], |x| {
                Ok((x.get(0)?, x.get(1)?))
            })
            .unwrap();
        assert_eq!(gap, (500, 9000));
        drop(r);
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
        }
    }

    /// End-to-end smoke test (spec 16): real Windows log → collector → SQLite file → the History
    /// and record-detail queries the UI calls. Uses a temporary database, never the user's.
    /// Needs the DNS Client log enabled; run with `cargo test -- --ignored e2e`.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn e2e_real_lookup_reaches_history() {
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                for ext in ["", "-wal", "-shm"] {
                    let _ = std::fs::remove_file(format!("{}{ext}", self.0));
                }
            }
        }
        let path = std::env::temp_dir().join(format!("dnslens-e2e-{}.sqlite3", std::process::id()));
        let _cleanup = Cleanup(path.display().to_string()); // also runs when an assert fails
        drop(Cleanup(path.display().to_string()));
        let probe = format!("dnslens-e2e-{}.example", std::process::id());
        let (rep, states, _) = harness();
        let seen = Arc::new(AtomicBool::new(false));
        let (seen2, probe2) = (seen.clone(), probe.clone());
        let rep = Reporter {
            on_rows: Box::new(move |r| {
                if r.iter().any(|e| e.domain == probe2) {
                    seen2.store(true, Ordering::SeqCst);
                }
            }),
            ..rep
        };
        let stop = Arc::new(AtomicBool::new(false));
        let collector = {
            let (stop, conn) = (stop.clone(), storage::open_writer(&path).unwrap());
            std::thread::spawn(move || {
                let mut src = crate::sources::windows::WinDnsLog::default();
                run(
                    &mut src,
                    conn,
                    &rep,
                    &stop,
                    &AtomicBool::new(false),
                    &AtomicBool::new(true),
                );
                rep
            })
        };
        let wait = |what: &str, ok: &dyn Fn() -> bool| {
            let end = Instant::now() + Duration::from_secs(20);
            while !ok() {
                assert!(
                    Instant::now() < end,
                    "timed out waiting for {what}: {:?}",
                    states.lock().unwrap()
                );
                std::thread::sleep(Duration::from_millis(100));
            }
        };
        wait("the collector to run", &|| {
            states.lock().unwrap().contains(&SourceState::Running)
        });
        let _ = std::net::ToSocketAddrs::to_socket_addrs(&(probe.as_str(), 80));
        wait("the live notification", &|| seen.load(Ordering::SeqCst));

        let r = storage::open_reader(&path).unwrap();
        let filter = storage::Filter {
            search: Some(probe.clone()),
            ..Default::default()
        };
        let rows = storage::list_events(&r, &filter, None, 100).unwrap();
        assert!(!rows.is_empty());
        // The resolver asks for A and AAAA, so one row per query type, never a duplicate.
        let mut types: Vec<_> = rows.iter().map(|e| e.query_type).collect();
        types.sort();
        types.dedup();
        assert_eq!(types.len(), rows.len(), "duplicate rows: {rows:?}");
        let d = storage::get_event(&r, rows[0].id).unwrap().unwrap();
        assert_eq!(d.source_kind, "windows_dns_client");
        assert!(d.source_record_id.is_some());
        assert!(d.import_file.is_none());

        stop.store(true, Ordering::SeqCst);
        let rep = collector.join().unwrap();
        let s = rep.status.lock().unwrap();
        assert!(s.events_stored >= 1);
        assert!(s.recent_problems.is_empty(), "{:?}", s.recent_problems);
        drop((s, r));
    }
}
