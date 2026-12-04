//! Settings, retention and deletion (spec 09 §7; FR-046, FR-080–085). Deletion is always an
//! explicit user action or the user's retention setting; pruning runs in bounded batches.
//! Rows are deleted from SQLite; the file keeps its size until "Compact database" (VACUUM).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub const RETENTION_KEY: &str = "retention_days";
/// spec 09 §7 default. 0 means "keep everything".
pub const DEFAULT_RETENTION_DAYS: u32 = 30;
pub const MAX_RETENTION_DAYS: u32 = 3650;
const PRUNE_BATCH: i64 = 5_000;
const DAY_MS: i64 = 86_400_000;

pub fn get_setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// The retention setting; an unreadable stored value falls back to the default rather than "forever".
pub fn retention_days(conn: &Connection) -> rusqlite::Result<u32> {
    Ok(get_setting(conn, RETENTION_KEY)?
        .and_then(|v| v.parse().ok())
        .filter(|d| *d <= MAX_RETENTION_DAYS)
        .unwrap_or(DEFAULT_RETENTION_DAYS))
}

/// Deletes events older than `cutoff_ms` in batches; returns how many were deleted.
pub fn delete_before(conn: &Connection, cutoff_ms: i64) -> rusqlite::Result<usize> {
    let mut total = 0;
    loop {
        let n = conn.execute(
            "DELETE FROM dns_events WHERE id IN
               (SELECT id FROM dns_events WHERE observed_at < ?1 LIMIT ?2)",
            params![cutoff_ms, PRUNE_BATCH],
        )?;
        total += n;
        if (n as i64) < PRUNE_BATCH {
            break;
        }
    }
    conn.execute("DELETE FROM coverage_gaps WHERE gap_end < ?1", [cutoff_ms])?;
    conn.execute(
        "DELETE FROM import_batches WHERE id NOT IN
           (SELECT DISTINCT import_batch_id FROM dns_events WHERE import_batch_id IS NOT NULL)",
        [],
    )?;
    Ok(total)
}

/// Applies the retention setting now. Returns rows deleted (0 when retention is "keep everything").
pub fn apply_retention(conn: &Connection, now_ms: i64) -> rusqlite::Result<usize> {
    match retention_days(conn)? {
        0 => Ok(0),
        d => delete_before(conn, now_ms - d as i64 * DAY_MS),
    }
}

/// Deletes every stored event, gap and import record. Sources and their resume bookmarks are kept,
/// so events already read are not re-imported from the Windows log.
pub fn delete_all(conn: &mut Connection) -> rusqlite::Result<usize> {
    let tx = conn.transaction()?;
    let n = tx.execute("DELETE FROM dns_events", [])?;
    tx.execute("DELETE FROM coverage_gaps", [])?;
    tx.execute("DELETE FROM import_batches", [])?;
    tx.commit()?;
    Ok(n)
}

pub fn delete_import(conn: &mut Connection, batch: i64) -> rusqlite::Result<usize> {
    let tx = conn.transaction()?;
    let n = tx.execute("DELETE FROM dns_events WHERE import_batch_id = ?1", [batch])?;
    tx.execute("DELETE FROM import_batches WHERE id = ?1", [batch])?;
    tx.commit()?;
    Ok(n)
}

/// Rewrites the file to release space freed by deletions. Explicit maintenance only.
pub fn compact(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportBatch {
    pub id: i64,
    pub filename: String,
    pub format: String,
    pub imported_at: i64,
    pub accepted: i64,
    pub rejected: i64,
    /// Rows of this batch still stored (retention may have removed some).
    pub remaining: i64,
}

pub fn list_imports(conn: &Connection) -> rusqlite::Result<Vec<ImportBatch>> {
    conn.prepare_cached(
        "SELECT b.id, b.filename_display, b.format, b.imported_at, b.accepted, b.rejected,
                (SELECT COUNT(*) FROM dns_events e WHERE e.import_batch_id = b.id)
           FROM import_batches b ORDER BY b.imported_at DESC LIMIT 50",
    )?
    .query_map([], |r| {
        Ok(ImportBatch {
            id: r.get(0)?,
            filename: r.get(1)?,
            format: r.get(2)?,
            imported_at: r.get(3)?,
            accepted: r.get(4)?,
            rejected: r.get(5)?,
            remaining: r.get(6)?,
        })
    })?
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dns::NewEvent;
    use crate::storage::{count_events, ensure_source, insert_batch, migrate, source_cursor, Gap};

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

    fn db(times: &[i64]) -> (Connection, i64) {
        let mut c = Connection::open_in_memory().unwrap();
        migrate(&mut c).unwrap();
        let s = ensure_source(&c, "test", "Test fixture source", "fixture", 0).unwrap();
        let rows: Vec<_> = times
            .iter()
            .enumerate()
            .map(|(i, &t)| ev(t, i as i64))
            .collect();
        let gap = Gap {
            start: 1,
            end: 2,
            reason: "log wrapped",
        };
        insert_batch(&mut c, s, &rows, Some("<bm/>"), Some(gap)).unwrap();
        (c, s)
    }

    #[test]
    fn retention_defaults_to_30_days_and_rejects_bad_values() {
        let (c, _) = db(&[]);
        assert_eq!(retention_days(&c).unwrap(), 30);
        set_setting(&c, RETENTION_KEY, "0").unwrap();
        assert_eq!(retention_days(&c).unwrap(), 0);
        set_setting(&c, RETENTION_KEY, "garbage").unwrap();
        assert_eq!(retention_days(&c).unwrap(), 30);
        set_setting(&c, RETENTION_KEY, "7").unwrap();
        assert_eq!(retention_days(&c).unwrap(), 7);
    }

    #[test]
    fn retention_deletes_only_older_rows_across_batches() {
        let now = 100 * DAY_MS;
        let mut times: Vec<i64> = (0..12_000).collect(); // all very old
        times.push(now - DAY_MS); // recent
        let (c, _) = db(&times);
        set_setting(&c, RETENTION_KEY, "30").unwrap();
        assert_eq!(apply_retention(&c, now).unwrap(), 12_000);
        assert_eq!(count_events(&c).unwrap(), 1);
        set_setting(&c, RETENTION_KEY, "0").unwrap();
        assert_eq!(
            apply_retention(&c, now * 10).unwrap(),
            0,
            "keep everything never deletes"
        );
    }

    #[test]
    fn delete_all_keeps_the_resume_bookmark() {
        let (mut c, s) = db(&[10, 20]);
        assert_eq!(delete_all(&mut c).unwrap(), 2);
        assert_eq!(count_events(&c).unwrap(), 0);
        assert_eq!(source_cursor(&c, s).unwrap().0.as_deref(), Some("<bm/>"));
        let gaps: i64 = c
            .query_row("SELECT COUNT(*) FROM coverage_gaps", [], |r| r.get(0))
            .unwrap();
        assert_eq!(gaps, 0);
        compact(&c).unwrap();
    }
}
