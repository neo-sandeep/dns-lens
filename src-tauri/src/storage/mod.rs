//! SQLite persistence (ADR-0002). The monitoring thread owns the long-lived writer connection;
//! queries use a separate read-only connection (WAL allows concurrent readers). Import, delete,
//! retention changes and compact open a short-lived second writer (SQLite serializes the writes).

use crate::dns::{site_of, DnsEvent, NewEvent};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[cfg(test)]
mod bench;
pub mod maintenance;
pub mod portability;
pub mod stats;

const MIGRATIONS: &[&str] = &[include_str!("migrations/0001_initial.sql")];

/// Opens (creating if absent) and migrates the database. The parent directory must exist.
pub fn open_writer(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    configure(&conn)?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn open_reader(path: &Path) -> rusqlite::Result<Connection> {
    // Never creates the file: a missing database must not be silently recreated by a reader.
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.busy_timeout(std::time::Duration::from_secs(2))?;
    Ok(conn)
}

fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")
}

/// Applies pending migrations in one transaction each, tracked by `PRAGMA user_version`.
pub fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if current < 0 || current as usize > MIGRATIONS.len() {
        // A newer app wrote this database; refusing protects the data from a downgrade.
        return Err(rusqlite::Error::InvalidQuery);
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn ensure_source(
    conn: &Connection,
    kind: &str,
    name: &str,
    coverage: &str,
    now_ms: i64,
) -> rusqlite::Result<i64> {
    if let Some(id) = conn
        .query_row("SELECT id FROM sources WHERE kind = ?1", [kind], |r| {
            r.get(0)
        })
        .optional()?
    {
        conn.execute(
            "UPDATE sources SET name = ?2, coverage = ?3 WHERE id = ?1",
            params![id, name, coverage],
        )?;
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO sources (kind, name, created_at, coverage) VALUES (?1, ?2, ?3, ?4)",
        params![kind, name, now_ms, coverage],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Resume position: (bookmark, last stored event time).
pub fn source_cursor(
    conn: &Connection,
    source_id: i64,
) -> rusqlite::Result<(Option<String>, Option<i64>)> {
    conn.query_row(
        "SELECT bookmark, last_event_at FROM sources WHERE id = ?1",
        [source_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

pub struct Gap {
    pub start: i64,
    pub end: i64,
    pub reason: &'static str,
}

/// Persists a batch, the new bookmark and an optional coverage gap in ONE transaction, so the
/// resume position can never run ahead of (or behind) the stored rows. Returns the rows actually
/// inserted; rows already stored (same source + record id) are skipped, not duplicated.
pub fn insert_batch(
    conn: &mut Connection,
    source_id: i64,
    events: &[NewEvent],
    bookmark: Option<&str>,
    gap: Option<Gap>,
) -> rusqlite::Result<Vec<DnsEvent>> {
    let tx = conn.transaction()?;
    let mut inserted = Vec::with_capacity(events.len());
    {
        let mut stmt = tx.prepare_cached(
            "INSERT OR IGNORE INTO dns_events
               (observed_at, domain, domain_original, query_type, status_code, answers, app, source_id, source_record_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for e in events {
            let n = stmt.execute(params![
                e.observed_at,
                e.domain,
                e.domain_original,
                e.query_type,
                e.status_code,
                e.answers,
                e.app,
                source_id,
                e.source_record_id
            ])?;
            if n == 1 {
                inserted.push(DnsEvent {
                    id: tx.last_insert_rowid(),
                    observed_at: e.observed_at,
                    domain: e.domain.clone(),
                    query_type: e.query_type,
                    status_code: e.status_code,
                    answers: e.answers.clone(),
                    app: e.app.clone(),
                    source_id,
                    site: site_of(&e.domain),
                });
            }
        }
    }
    if let Some(g) = gap {
        tx.execute(
            "INSERT INTO coverage_gaps (source_id, gap_start, gap_end, reason) VALUES (?1, ?2, ?3, ?4)",
            params![source_id, g.start, g.end, g.reason],
        )?;
    }
    let last = events.iter().map(|e| e.observed_at).max();
    tx.execute(
        "UPDATE sources SET bookmark = COALESCE(?2, bookmark),
                            last_event_at = CASE WHEN ?3 IS NULL THEN last_event_at
                                                 ELSE MAX(COALESCE(last_event_at, ?3), ?3) END
          WHERE id = ?1",
        params![source_id, bookmark, last],
    )?;
    tx.commit()?;
    Ok(inserted)
}

pub fn count_events(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT COUNT(*) FROM dns_events", [], |r| r.get(0))
}

/// Keyset cursor: the last row of the previous page (in the page's sort order).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cursor {
    pub observed_at: i64,
    pub id: i64,
}

/// Status codes that clearly mean "the name did not resolve". Mirrors FAILURES in src/lib/format.ts.
pub const FAILED_CODES: &str = "1460, 9002, 9003, 11001";

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    Failed,
}

/// History filter (FR-040–042). Every field is optional; `None` means "any".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    /// Substring of the normalized domain.
    pub search: Option<String>,
    pub query_type: Option<u16>,
    pub outcome: Option<Outcome>,
    pub app: Option<String>,
    /// Only events at or after this time (unix ms).
    pub since: Option<i64>,
    /// Registrable domain: matches the site itself and every name under it.
    pub site: Option<String>,
    pub source_id: Option<i64>,
    #[serde(default)]
    pub oldest_first: bool,
}

/// Escapes LIKE wildcards so a search for `_` or `%` matches the literal character.
fn escape_like(term: &str) -> String {
    let mut p = String::with_capacity(term.len() + 2);
    for c in term.chars() {
        if matches!(c, '\\' | '%' | '_') {
            p.push('\\');
        }
        p.push(c);
    }
    p
}

fn row_to_event(r: &rusqlite::Row) -> rusqlite::Result<DnsEvent> {
    let domain: String = r.get(2)?;
    Ok(DnsEvent {
        id: r.get(0)?,
        observed_at: r.get(1)?,
        query_type: r.get(3)?,
        status_code: r.get(4)?,
        answers: r.get(5)?,
        app: r.get(6)?,
        source_id: r.get(7)?,
        site: site_of(&domain),
        domain,
    })
}

// shortcut: substring search and the outcome/app filters scan the time index, so a rare term
// reads every row: ~0.3 s at 1 M rows (Phase 5 bench), ~30 ms at the 30-day default size.
// Add an FTS5/trigram index if long retention makes that common.
pub fn list_events(
    conn: &Connection,
    filter: &Filter,
    after: Option<Cursor>,
    limit: u32,
) -> rusqlite::Result<Vec<DnsEvent>> {
    let (cmp, dir, start) = if filter.oldest_first {
        (">", "ASC", i64::MIN)
    } else {
        ("<", "DESC", i64::MAX)
    };
    let (t, id) = after.map_or((start, start), |c| (c.observed_at, c.id));
    let sql = format!(
        "SELECT id, observed_at, domain, query_type, status_code, answers, app, source_id
           FROM dns_events
          WHERE (observed_at, id) {cmp} (?1, ?2)
            AND (?3 IS NULL OR domain LIKE ?3 ESCAPE '\\')
            AND (?4 IS NULL OR query_type = ?4)
            AND (?5 IS NULL OR (?5 = 'ok' AND status_code = 0)
                            OR (?5 = 'failed' AND status_code IN ({FAILED_CODES})))
            AND (?6 IS NULL OR app = ?6)
            AND (?7 IS NULL OR observed_at >= ?7)
            AND (?11 IS NULL OR source_id = ?11)
            AND (?9 IS NULL OR domain = ?9 OR domain LIKE ?10 ESCAPE '\\')
          ORDER BY observed_at {dir}, id {dir}
          LIMIT ?8"
    );
    let outcome = filter.outcome.map(|o| match o {
        Outcome::Ok => "ok",
        Outcome::Failed => "failed",
    });
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(
        params![
            t,
            id,
            filter
                .search
                .as_deref()
                .map(|s| format!("%{}%", escape_like(s))),
            filter.query_type,
            outcome,
            filter.app,
            filter.since,
            limit,
            filter.site,
            filter
                .site
                .as_deref()
                .map(|s| format!("%.{}", escape_like(s))),
            filter.source_id
        ],
        row_to_event,
    )?;
    rows.collect()
}

/// One record with every stored field, for the detail panel (FR-044/045).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EventDetail {
    #[serde(flatten)]
    pub event: DnsEvent,
    /// The name exactly as the source reported it, when normalization changed it.
    pub domain_original: Option<String>,
    pub source_record_id: Option<i64>,
    pub source_name: String,
    pub source_kind: String,
    /// File name of the import batch, for imported rows.
    pub import_file: Option<String>,
}

pub fn get_event(conn: &Connection, id: i64) -> rusqlite::Result<Option<EventDetail>> {
    conn.query_row(
        "SELECT e.id, e.observed_at, e.domain, e.query_type, e.status_code, e.answers, e.app, e.source_id,
                e.domain_original, e.source_record_id, s.name, s.kind, b.filename_display
           FROM dns_events e JOIN sources s ON s.id = e.source_id
           LEFT JOIN import_batches b ON b.id = e.import_batch_id
          WHERE e.id = ?1",
        [id],
        |r| {
            Ok(EventDetail {
                event: row_to_event(r)?,
                domain_original: r.get(8)?,
                source_record_id: r.get(9)?,
                source_name: r.get(10)?,
                source_kind: r.get(11)?,
                import_file: r.get(12)?,
            })
        },
    )
    .optional()
}

/// Values present in stored data, so filters never offer an option that matches nothing.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FilterOptions {
    pub query_types: Vec<u16>,
    pub apps: Vec<String>,
    pub sources: Vec<SourceOption>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct SourceOption {
    pub id: i64,
    pub name: String,
}

pub const MAX_APP_OPTIONS: u32 = 200;

// shortcut: DISTINCT scans the table (no index on query_type/app): ~0.43 s at 1 M rows (Phase 5
// bench); index them if long retention makes History slow to open.
pub fn filter_options(conn: &Connection) -> rusqlite::Result<FilterOptions> {
    let query_types = conn
        .prepare_cached(
            "SELECT DISTINCT query_type FROM dns_events WHERE query_type IS NOT NULL ORDER BY 1",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let apps = conn
        .prepare_cached(
            "SELECT DISTINCT app FROM dns_events WHERE app IS NOT NULL ORDER BY app COLLATE NOCASE LIMIT ?1",
        )?
        .query_map([MAX_APP_OPTIONS], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let sources = conn
        .prepare_cached("SELECT id, name FROM sources ORDER BY id")?
        .query_map([], |r| {
            Ok(SourceOption {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(FilterOptions {
        query_types,
        apps,
        sources,
    })
}

/// A stored coverage gap: a period whose records the source lost before DNS Lens read them.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoredGap {
    pub start: i64,
    pub end: i64,
    pub reason: String,
}

pub fn list_gaps(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<StoredGap>> {
    conn.prepare_cached(
        "SELECT gap_start, gap_end, reason FROM coverage_gaps ORDER BY gap_end DESC LIMIT ?1",
    )?
    .query_map([limit], |r| {
        Ok(StoredGap {
            start: r.get(0)?,
            end: r.get(1)?,
            reason: r.get(2)?,
        })
    })?
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> (Connection, i64) {
        let mut c = Connection::open_in_memory().unwrap();
        configure(&c).unwrap();
        migrate(&mut c).unwrap();
        let s = ensure_source(&c, "test", "Test fixture source", "fixture", 0).unwrap();
        (c, s)
    }

    fn ev(t: i64, name: &str, rec: i64) -> NewEvent {
        NewEvent {
            observed_at: t,
            domain: name.into(),
            domain_original: None,
            query_type: Some(1),
            status_code: Some(0),
            answers: None,
            app: None,
            source_record_id: Some(rec),
        }
    }

    #[test]
    fn migration_is_idempotent_and_versioned() {
        let (mut c, _) = db();
        migrate(&mut c).unwrap();
        let v: i64 = c
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
    }

    #[test]
    fn refuses_database_from_newer_version() {
        let (mut c, _) = db();
        c.pragma_update(None, "user_version", 99).unwrap();
        assert!(migrate(&mut c).is_err());
    }

    #[test]
    fn ensure_source_is_stable() {
        let (c, s) = db();
        assert_eq!(
            ensure_source(&c, "test", "Renamed", "fixture", 5).unwrap(),
            s
        );
    }

    #[test]
    fn batch_is_idempotent_by_record_id_but_keeps_repeats() {
        let (mut c, s) = db();
        // Same domain twice with different record ids = two legitimate queries.
        let batch = vec![ev(1000, "a.example", 1), ev(1001, "a.example", 2)];
        assert_eq!(
            insert_batch(&mut c, s, &batch, Some("<bm1/>"), None)
                .unwrap()
                .len(),
            2
        );
        // Replaying the same records (e.g. after a crash before the bookmark advanced) inserts nothing.
        assert_eq!(
            insert_batch(&mut c, s, &batch, Some("<bm1/>"), None)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(count_events(&c).unwrap(), 2);
        assert_eq!(
            source_cursor(&c, s).unwrap(),
            (Some("<bm1/>".into()), Some(1001))
        );
    }

    #[test]
    fn bookmark_and_gap_are_written_with_rows() {
        let (mut c, s) = db();
        let gap = Gap {
            start: 10,
            end: 20,
            reason: "log wrapped",
        };
        insert_batch(
            &mut c,
            s,
            &[ev(20, "b.example", 7)],
            Some("<bm/>"),
            Some(gap),
        )
        .unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM coverage_gaps", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        // An empty batch keeps the previous bookmark and last event time.
        insert_batch(&mut c, s, &[], None, None).unwrap();
        assert_eq!(
            source_cursor(&c, s).unwrap(),
            (Some("<bm/>".into()), Some(20))
        );
    }

    #[test]
    fn keyset_paging_is_newest_first_and_complete() {
        let (mut c, s) = db();
        // Two events share a timestamp to exercise the id tie-breaker.
        let batch: Vec<_> = [(100, 1), (200, 2), (200, 3), (300, 4), (400, 5)]
            .iter()
            .map(|&(t, r)| ev(t, "c.example", r))
            .collect();
        insert_batch(&mut c, s, &batch, None, None).unwrap();
        let p1 = list_events(&c, &Filter::default(), None, 2).unwrap();
        assert_eq!(
            p1.iter().map(|e| e.observed_at).collect::<Vec<_>>(),
            [400, 300]
        );
        let last = p1.last().unwrap();
        let p2 = list_events(
            &c,
            &Filter::default(),
            Some(Cursor {
                observed_at: last.observed_at,
                id: last.id,
            }),
            2,
        )
        .unwrap();
        assert_eq!(
            p2.iter().map(|e| e.observed_at).collect::<Vec<_>>(),
            [200, 200]
        );
        let last = p2.last().unwrap();
        let p3 = list_events(
            &c,
            &Filter::default(),
            Some(Cursor {
                observed_at: last.observed_at,
                id: last.id,
            }),
            2,
        )
        .unwrap();
        assert_eq!(p3.iter().map(|e| e.observed_at).collect::<Vec<_>>(), [100]);
    }

    fn full(t: i64, name: &str, rec: i64, qt: u16, status: u32, app: Option<&str>) -> NewEvent {
        NewEvent {
            query_type: Some(qt),
            status_code: Some(status),
            app: app.map(Into::into),
            ..ev(t, name, rec)
        }
    }

    fn domains(rows: &[DnsEvent]) -> Vec<&str> {
        rows.iter().map(|e| e.domain.as_str()).collect()
    }

    fn seeded() -> Connection {
        let (mut c, s) = db();
        let batch = vec![
            full(100, "a_b.example", 1, 1, 0, Some("chrome.exe")),
            full(200, "axb.example", 2, 28, 9003, Some("svchost.exe")),
            full(300, "mail.example.org", 3, 1, 87, None),
            full(400, "www.example.com", 4, 65, 1460, Some("chrome.exe")),
        ];
        insert_batch(&mut c, s, &batch, None, None).unwrap();
        c
    }

    #[test]
    fn search_treats_wildcards_literally() {
        let c = seeded();
        let f = Filter {
            search: Some("a_b".into()),
            ..Default::default()
        };
        assert_eq!(
            domains(&list_events(&c, &f, None, 10).unwrap()),
            ["a_b.example"]
        );
        let f = Filter {
            search: Some("%".into()),
            ..Default::default()
        };
        assert!(list_events(&c, &f, None, 10).unwrap().is_empty());
    }

    #[test]
    fn filters_combine() {
        let c = seeded();
        let f = Filter {
            outcome: Some(Outcome::Failed),
            ..Default::default()
        };
        // 87 is neither OK nor a failure, so it appears under neither outcome.
        assert_eq!(
            domains(&list_events(&c, &f, None, 10).unwrap()),
            ["www.example.com", "axb.example"]
        );
        let f = Filter {
            outcome: Some(Outcome::Ok),
            ..Default::default()
        };
        assert_eq!(
            domains(&list_events(&c, &f, None, 10).unwrap()),
            ["a_b.example"]
        );
        let f = Filter {
            query_type: Some(1),
            since: Some(200),
            ..Default::default()
        };
        assert_eq!(
            domains(&list_events(&c, &f, None, 10).unwrap()),
            ["mail.example.org"]
        );
        let f = Filter {
            app: Some("chrome.exe".into()),
            search: Some("www".into()),
            ..Default::default()
        };
        assert_eq!(
            domains(&list_events(&c, &f, None, 10).unwrap()),
            ["www.example.com"]
        );
    }

    #[test]
    fn site_filter_matches_the_site_and_its_subdomains_only() {
        let (mut c, s) = db();
        let batch = vec![
            ev(1, "reddit.com", 1),
            ev(2, "www.reddit.com", 2),
            ev(3, "notreddit.com", 3),
            ev(4, "reddit.com.evil.example", 4),
        ];
        insert_batch(&mut c, s, &batch, None, None).unwrap();
        let f = Filter {
            site: Some("reddit.com".into()),
            ..Default::default()
        };
        let rows = list_events(&c, &f, None, 10).unwrap();
        assert_eq!(domains(&rows), ["www.reddit.com", "reddit.com"]);
        assert!(rows.iter().all(|e| e.site.as_deref() == Some("reddit.com")));
    }

    #[test]
    fn gaps_are_listed_newest_first() {
        let (mut c, s) = db();
        for (a, b) in [(10, 20), (30, 40)] {
            let gap = Gap {
                start: a,
                end: b,
                reason: "log wrapped",
            };
            insert_batch(&mut c, s, &[], None, Some(gap)).unwrap();
        }
        let g = list_gaps(&c, 10).unwrap();
        assert_eq!(g.iter().map(|g| g.end).collect::<Vec<_>>(), [40, 20]);
    }

    #[test]
    fn oldest_first_pages_forward() {
        let c = seeded();
        let f = Filter {
            oldest_first: true,
            ..Default::default()
        };
        let p1 = list_events(&c, &f, None, 3).unwrap();
        assert_eq!(
            p1.iter().map(|e| e.observed_at).collect::<Vec<_>>(),
            [100, 200, 300]
        );
        let last = p1.last().unwrap();
        let cur = Cursor {
            observed_at: last.observed_at,
            id: last.id,
        };
        let p2 = list_events(&c, &f, Some(cur), 3).unwrap();
        assert_eq!(p2.iter().map(|e| e.observed_at).collect::<Vec<_>>(), [400]);
    }

    #[test]
    fn detail_and_options_reflect_stored_data() {
        let c = seeded();
        let first = list_events(&c, &Filter::default(), None, 1)
            .unwrap()
            .remove(0);
        let d = get_event(&c, first.id).unwrap().unwrap();
        assert_eq!(d.event, first);
        assert_eq!(d.source_record_id, Some(4));
        assert_eq!(d.source_name, "Test fixture source");
        assert_eq!(get_event(&c, 9999).unwrap(), None);
        let o = filter_options(&c).unwrap();
        assert_eq!(o.query_types, [1, 28, 65]);
        assert_eq!(o.apps, ["chrome.exe", "svchost.exe"]);
    }
}
