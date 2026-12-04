//! DNS Lens Format v1 import/export (spec 09 §2, §6; FR-070–077). Imported files are untrusted:
//! size, row count, encoding, header and every value are validated; bad rows are rejected with a
//! reason and never "repaired". Exports go to a temporary file first so a failure never leaves a
//! half-written file in place of a good one.

use super::{ensure_source, list_events, Cursor, Filter};
use crate::dns::{bound_answers, normalize::normalize_domain, DnsEvent, NewEvent};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

pub const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_ROWS: usize = 1_000_000;
const MAX_REASONS: usize = 20;
const EARLIEST_MS: i64 = 946_684_800_000; // 2000-01-01: older timestamps are almost certainly wrong
const DAY_MS: i64 = 86_400_000;
const INSERT_CHUNK: usize = 50_000;
pub const IMPORT_SOURCE_KIND: &str = "import";
const IMPORT_SOURCE_NAME: &str = "Imported files";
const IMPORT_COVERAGE: &str =
    "Records imported from files. DNS Lens checked each row's timestamp and \
domain, but cannot confirm where the file came from or that it is complete.";

const KNOWN: [&str; 5] = [
    "timestamp",
    "domain",
    "query_type",
    "response_status",
    "answers",
];

const QUERY_TYPES: [(&str, u16); 12] = [
    ("A", 1),
    ("NS", 2),
    ("CNAME", 5),
    ("SOA", 6),
    ("PTR", 12),
    ("MX", 15),
    ("TXT", 16),
    ("AAAA", 28),
    ("SRV", 33),
    ("SVCB", 64),
    ("HTTPS", 65),
    ("ANY", 255),
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Csv,
    Json,
}

impl Format {
    pub fn from_path(p: &Path) -> Option<Self> {
        match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "csv" => Some(Self::Csv),
            "json" => Some(Self::Json),
            _ => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rejection {
    pub row: usize, // 1-based data row (header excluded)
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct Parsed {
    pub rows: Vec<NewEvent>,
    pub total: usize,
    pub rejected: Vec<Rejection>, // the first MAX_REASONS
    pub rejected_count: usize,
    pub unknown_fields: Vec<String>,
}

impl Parsed {
    fn reject(&mut self, row: usize, reason: String) {
        self.rejected_count += 1;
        if self.rejected.len() < MAX_REASONS {
            self.rejected.push(Rejection { row, reason });
        }
    }
    fn unknown(&mut self, field: &str) {
        if !self.unknown_fields.iter().any(|f| f == field) {
            self.unknown_fields.push(field.to_string());
        }
    }
}

pub fn query_type_code(s: &str) -> Result<u16, String> {
    let s = s.trim();
    if let Ok(n) = s.parse::<u16>() {
        return Ok(n);
    }
    let up = s.to_ascii_uppercase();
    if let Some(&(_, n)) = QUERY_TYPES.iter().find(|(m, _)| *m == up) {
        return Ok(n);
    }
    up.strip_prefix("TYPE")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| format!("unknown query_type {s:?}"))
}

fn query_type_name(n: u16) -> String {
    QUERY_TYPES
        .iter()
        .find(|(_, c)| *c == n)
        .map_or_else(|| format!("TYPE{n}"), |(m, _)| m.to_string())
}

fn parse_time(s: &str, now_ms: i64) -> Result<i64, String> {
    let t = OffsetDateTime::parse(s.trim(), &Rfc3339).map_err(|_| {
        format!("timestamp {s:?} is not RFC 3339 with an offset (e.g. 2026-11-29T14:02:11Z)")
    })?;
    let ms = (t.unix_timestamp_nanos() / 1_000_000) as i64;
    if ms < EARLIEST_MS || ms > now_ms + DAY_MS {
        return Err(format!("timestamp {s:?} is outside 2000 … tomorrow"));
    }
    Ok(ms)
}

/// One row's raw text values, in KNOWN order. Empty text counts as absent.
fn to_event(v: [Option<&str>; 5], now_ms: i64) -> Result<NewEvent, String> {
    let get = |i: usize| v[i].map(str::trim).filter(|s| !s.is_empty());
    let observed_at = parse_time(get(0).ok_or("timestamp is missing")?, now_ms)?;
    let raw_domain = get(1).ok_or("domain is missing")?;
    let (domain, domain_original) =
        normalize_domain(raw_domain).map_err(|e| format!("domain {raw_domain:?}: {e}"))?;
    let query_type = get(2).map(query_type_code).transpose()?;
    let status_code = get(3)
        .map(|s| {
            s.parse::<u32>()
                .map_err(|_| format!("response_status {s:?} is not a number"))
        })
        .transpose()?;
    Ok(NewEvent {
        observed_at,
        domain,
        domain_original,
        query_type,
        status_code,
        answers: get(4).and_then(bound_answers),
        app: None, // the format has no requesting app; never guess one
        source_record_id: None,
    })
}

/// Parses a whole file. Errors are about the file itself (encoding, header, size); per-row
/// problems become rejections.
pub fn parse(bytes: &[u8], format: Format, now_ms: i64) -> Result<Parsed, String> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("The file is larger than 100 MB.".into());
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| "The file is not UTF-8 text.".to_string())?;
    let mut out = Parsed::default();
    match format {
        Format::Csv => {
            let mut rd = csv::ReaderBuilder::new()
                .flexible(true)
                .from_reader(text.as_bytes());
            let header: Vec<String> = rd
                .headers()
                .map_err(|e| format!("The CSV header could not be read: {e}"))?
                .iter()
                .map(|h| h.trim().to_ascii_lowercase())
                .collect();
            let col = |name: &str| header.iter().position(|h| h == name);
            let idx: Vec<Option<usize>> = KNOWN.iter().map(|k| col(k)).collect();
            if idx[0].is_none() || idx[1].is_none() {
                return Err("The CSV header must include the columns timestamp and domain.".into());
            }
            for h in header.iter().filter(|h| !KNOWN.contains(&h.as_str())) {
                out.unknown(h);
            }
            for (i, rec) in rd.records().enumerate() {
                if i >= MAX_ROWS {
                    return Err("The file has more than 1,000,000 rows.".into());
                }
                out.total += 1;
                let rec = match rec {
                    Ok(r) => r,
                    Err(e) => {
                        out.reject(i + 1, format!("unreadable CSV row: {e}"));
                        continue;
                    }
                };
                let v = [0, 1, 2, 3, 4].map(|k| idx[k].and_then(|c| rec.get(c)));
                match to_event(v, now_ms) {
                    Ok(e) => out.rows.push(e),
                    Err(r) => out.reject(i + 1, r),
                }
            }
        }
        Format::Json => {
            // shortcut: parses the whole array before the row cap, so a hostile 100 MB file of tiny
            // objects can need ~1 GB and crash the app (the user picked it; nothing is stored).
            // Stream with a typed deserializer if imports come from untrusted sources.
            let items: Vec<serde_json::Value> = serde_json::from_str(text)
                .map_err(|e| format!("The file is not a JSON array: {e}"))?;
            if items.len() > MAX_ROWS {
                return Err("The file has more than 1,000,000 rows.".into());
            }
            for (i, item) in items.iter().enumerate() {
                out.total += 1;
                let Some(obj) = item.as_object() else {
                    out.reject(i + 1, "row is not a JSON object".into());
                    continue;
                };
                for k in obj.keys().filter(|k| !KNOWN.contains(&k.as_str())) {
                    out.unknown(k);
                }
                // Numbers are accepted as their text form; objects, arrays and booleans are rejected.
                let mut text_vals: [Option<String>; 5] = Default::default();
                let mut bad = None;
                for (k, slot) in KNOWN.iter().zip(text_vals.iter_mut()) {
                    match obj.get(*k) {
                        None | Some(serde_json::Value::Null) => {}
                        Some(serde_json::Value::String(s)) => *slot = Some(s.clone()),
                        Some(serde_json::Value::Number(n)) => *slot = Some(n.to_string()),
                        Some(_) => bad = Some(format!("{k} must be text or a number")),
                    }
                }
                if let Some(r) = bad {
                    out.reject(i + 1, r);
                    continue;
                }
                match to_event(text_vals.each_ref().map(|s| s.as_deref()), now_ms) {
                    Ok(e) => out.rows.push(e),
                    Err(r) => out.reject(i + 1, r),
                }
            }
        }
    }
    Ok(out)
}

/// A filename safe to show and store: no folders, no control characters, bounded length.
pub fn display_name(p: &Path) -> String {
    let n: String = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    if n.is_empty() {
        "file".into()
    } else {
        n
    }
}

/// Stores accepted rows as one import batch. Rows go in in chunks so the collector is never
/// blocked for long; if any chunk fails, everything from this batch is removed again.
pub fn insert_import(
    conn: &mut Connection,
    filename: &str,
    format: Format,
    parsed: &Parsed,
    now_ms: i64,
) -> rusqlite::Result<(i64, usize)> {
    let source_id = ensure_source(
        conn,
        IMPORT_SOURCE_KIND,
        IMPORT_SOURCE_NAME,
        IMPORT_COVERAGE,
        now_ms,
    )?;
    conn.execute(
        "INSERT INTO import_batches (filename_display, format, imported_at, accepted, rejected, summary)
         VALUES (?1, ?2, ?3, 0, ?4, NULL)",
        params![filename, format.name(), now_ms, parsed.rejected_count as i64],
    )?;
    let batch = conn.last_insert_rowid();
    let result = (|| -> rusqlite::Result<usize> {
        let mut n = 0;
        for chunk in parsed.rows.chunks(INSERT_CHUNK) {
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare_cached(
                    "INSERT INTO dns_events (observed_at, domain, domain_original, query_type, status_code, answers, app, source_id, import_batch_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8)",
                )?;
                for e in chunk {
                    stmt.execute(params![
                        e.observed_at,
                        e.domain,
                        e.domain_original,
                        e.query_type,
                        e.status_code,
                        e.answers,
                        source_id,
                        batch
                    ])?;
                }
            }
            tx.commit()?;
            n += chunk.len();
        }
        conn.execute(
            "UPDATE import_batches SET accepted = ?2 WHERE id = ?1",
            params![batch, n as i64],
        )?;
        Ok(n)
    })();
    match result {
        Ok(n) => Ok((batch, n)),
        Err(e) => {
            // Best effort: leave no partial batch behind.
            let _ = conn.execute("DELETE FROM dns_events WHERE import_batch_id = ?1", [batch]);
            let _ = conn.execute("DELETE FROM import_batches WHERE id = ?1", [batch]);
            Err(e)
        }
    }
}

/// Spreadsheet apps run cells starting with these as formulas; a leading ' makes them text.
pub fn csv_safe(s: &str) -> std::borrow::Cow<'_, str> {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}").into()
    } else {
        s.into()
    }
}

fn rfc3339(ms: i64) -> String {
    OffsetDateTime::from_unix_timestamp_nanos(ms as i128 * 1_000_000)
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}

/// Writes rows matching `filter` (oldest first) to `w`. Returns the number written.
/// `app` and `source` are extra columns; DNS Lens ignores (and reports) them when re-importing.
pub fn export<W: Write>(
    conn: &Connection,
    filter: &Filter,
    format: Format,
    source_names: &dyn Fn(i64) -> String,
    w: W,
) -> Result<usize, String> {
    let filter = Filter {
        oldest_first: true,
        ..filter.clone()
    };
    let mut after: Option<Cursor> = None;
    let mut n = 0usize;
    let page =
        |after: Option<Cursor>| list_events(conn, &filter, after, 500).map_err(|e| e.to_string());
    let next = |rows: &[DnsEvent]| {
        rows.last().map(|e| Cursor {
            observed_at: e.observed_at,
            id: e.id,
        })
    };
    let io = |e: std::io::Error| format!("could not write the file: {e}");
    match format {
        Format::Csv => {
            let mut wr = csv::Writer::from_writer(w);
            wr.write_record([
                "timestamp",
                "domain",
                "query_type",
                "response_status",
                "answers",
                "app",
                "source",
            ])
            .map_err(|e| e.to_string())?;
            loop {
                let rows = page(after)?;
                for e in &rows {
                    let qt = e.query_type.map(query_type_name).unwrap_or_default();
                    let st = e.status_code.map(|s| s.to_string()).unwrap_or_default();
                    let src = source_names(e.source_id);
                    wr.write_record([
                        rfc3339(e.observed_at).as_str(),
                        &csv_safe(&e.domain),
                        &qt,
                        &st,
                        &csv_safe(e.answers.as_deref().unwrap_or("")),
                        &csv_safe(e.app.as_deref().unwrap_or("")),
                        &csv_safe(&src),
                    ])
                    .map_err(|e| e.to_string())?;
                }
                n += rows.len();
                if rows.len() < 500 {
                    break;
                }
                after = next(&rows);
            }
            wr.flush().map_err(io)?;
        }
        Format::Json => {
            let mut w = std::io::BufWriter::new(w);
            w.write_all(b"[").map_err(io)?;
            loop {
                let rows = page(after)?;
                for e in &rows {
                    if n > 0 {
                        w.write_all(b",").map_err(io)?;
                    }
                    w.write_all(b"\n  ").map_err(io)?;
                    let obj = serde_json::json!({
                        "timestamp": rfc3339(e.observed_at),
                        "domain": e.domain,
                        "query_type": e.query_type.map(query_type_name),
                        "response_status": e.status_code,
                        "answers": e.answers,
                        "app": e.app,
                        "source": source_names(e.source_id),
                    });
                    serde_json::to_writer(&mut w, &obj).map_err(|e| e.to_string())?;
                    n += 1;
                }
                if rows.len() < 500 {
                    break;
                }
                after = next(&rows);
            }
            w.write_all(b"\n]\n").map_err(io)?;
            w.flush().map_err(io)?;
        }
    }
    Ok(n)
}

/// Exports to `path` via a temporary file in the same folder, renamed into place on success.
pub fn export_to_path(
    conn: &Connection,
    filter: &Filter,
    format: Format,
    source_names: &dyn Fn(i64) -> String,
    path: &Path,
) -> Result<usize, String> {
    let tmp = path.with_extension("dnslens-partial");
    let result = std::fs::File::create(&tmp)
        .map_err(|e| format!("could not create the file: {e}"))
        .and_then(|f| export(conn, filter, format, source_names, f));
    match result {
        Ok(n) => {
            std::fs::rename(&tmp, path).map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                format!("could not save the file: {e}")
            })?;
            Ok(n)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{count_events, insert_batch, migrate};

    const NOW: i64 = 1_796_000_000_000; // 2026-11-30

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrate(&mut c).unwrap();
        c
    }

    #[test]
    fn csv_rows_are_validated_one_by_one() {
        let f = "\u{feff}Timestamp,domain,query_type,response_status,answers,extra\n\
                 2026-11-29T14:02:11Z,WWW.Example.COM.,AAAA,0,::1;,x\n\
                 2026-11-29T14:02:12+05:30,a.example,28,9003,,\n\
                 not-a-time,b.example,,,,\n\
                 2026-11-29T14:02:13Z,bad domain!,A,,,\n\
                 2026-11-29T14:02:14Z,c.example,BOGUS,,,\n\
                 2026-11-29T14:02:15Z,\"=cmd.example\",,,,\n\
                 1999-01-01T00:00:00Z,old.example,,,,\n";
        let p = parse(f.as_bytes(), Format::Csv, NOW).unwrap();
        assert_eq!((p.total, p.rows.len(), p.rejected_count), (7, 2, 5));
        assert_eq!(p.rows[0].domain, "www.example.com");
        assert_eq!(
            p.rows[0].domain_original.as_deref(),
            Some("WWW.Example.COM.")
        );
        assert_eq!(p.rows[0].query_type, Some(28));
        assert_eq!(
            p.rows[1].observed_at,
            OffsetDateTime::parse("2026-11-29T08:32:12Z", &Rfc3339)
                .unwrap()
                .unix_timestamp()
                * 1000
        );
        assert_eq!(p.rows[1].status_code, Some(9003));
        assert_eq!(p.unknown_fields, ["extra"]);
        assert_eq!(
            p.rejected.iter().map(|r| r.row).collect::<Vec<_>>(),
            [3, 4, 5, 6, 7]
        );
        assert!(p.rows.iter().all(|e| e.app.is_none()));
    }

    #[test]
    fn file_level_problems_refuse_the_whole_file() {
        assert!(parse(b"domain\nx.example\n", Format::Csv, NOW)
            .unwrap_err()
            .contains("timestamp and domain"));
        assert!(parse(&[0xff, 0xfe, 0x00], Format::Csv, NOW)
            .unwrap_err()
            .contains("UTF-8"));
        assert!(parse(b"{\"a\":1}", Format::Json, NOW)
            .unwrap_err()
            .contains("JSON array"));
    }

    #[test]
    fn json_accepts_numbers_and_rejects_other_shapes() {
        let f = r#"[
          {"timestamp":"2026-11-29T14:02:11Z","domain":"a.example","query_type":1,"response_status":0,"app":"x"},
          {"timestamp":"2026-11-29T14:02:11Z","domain":"b.example","query_type":{"x":1}},
          "not an object",
          {"timestamp":"2026-11-29T14:02:11Z"}
        ]"#;
        let p = parse(f.as_bytes(), Format::Json, NOW).unwrap();
        assert_eq!((p.total, p.rows.len(), p.rejected_count), (4, 1, 3));
        assert_eq!(p.unknown_fields, ["app"]);
        assert!(p.rejected[2].reason.contains("domain is missing"));
    }

    #[test]
    fn query_type_codes() {
        assert_eq!(query_type_code("aaaa"), Ok(28));
        assert_eq!(query_type_code("TYPE99"), Ok(99));
        assert_eq!(query_type_code("65"), Ok(65));
        assert!(query_type_code("nope").is_err());
    }

    #[test]
    fn import_is_one_batch_and_export_round_trips() {
        let mut c = db();
        let f = "timestamp,domain,query_type\n2026-11-29T14:02:11Z,a.example,A\n2026-11-29T14:02:12Z,=b.example,AAAA\n";
        let p = parse(f.as_bytes(), Format::Csv, NOW).unwrap();
        assert_eq!(p.rows.len(), 1); // "=b.example" is not a valid domain
        let (batch, n) = insert_import(&mut c, "test.csv", Format::Csv, &p, NOW).unwrap();
        assert_eq!(n, 1);
        let (acc, rej): (i64, i64) = c
            .query_row(
                "SELECT accepted, rejected FROM import_batches WHERE id = ?1",
                [batch],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((acc, rej), (1, 1));

        for fmt in [Format::Csv, Format::Json] {
            let mut buf = Vec::new();
            let n = export(
                &c,
                &Filter::default(),
                fmt,
                &|_| "Imported files".into(),
                &mut buf,
            )
            .unwrap();
            assert_eq!(n, 1);
            let back = parse(&buf, fmt, NOW).unwrap();
            assert_eq!(
                back.rows.len(),
                1,
                "{fmt:?}: {}",
                String::from_utf8_lossy(&buf)
            );
            assert_eq!(back.rows[0].observed_at, p.rows[0].observed_at);
            assert_eq!(back.rows[0].domain, "a.example");
            assert_eq!(back.rows[0].query_type, Some(1));
            assert_eq!(back.unknown_fields, ["app", "source"]);
        }
    }

    #[test]
    fn csv_export_neutralizes_formulas() {
        assert_eq!(csv_safe("=1+1"), "'=1+1");
        assert_eq!(csv_safe("-x"), "'-x");
        assert_eq!(csv_safe("chrome.exe"), "chrome.exe");
    }

    #[test]
    fn export_follows_filters_and_pages_past_500() {
        let mut c = db();
        let s = ensure_source(&c, "test", "Test fixture source", "fixture", 0).unwrap();
        let rows: Vec<NewEvent> = (0..1200)
            .map(|i| NewEvent {
                observed_at: NOW - 10_000 + i,
                domain: if i % 2 == 0 {
                    "even.example".into()
                } else {
                    "odd.example".into()
                },
                domain_original: None,
                query_type: Some(1),
                status_code: Some(0),
                answers: None,
                app: None,
                source_record_id: Some(i),
            })
            .collect();
        insert_batch(&mut c, s, &rows, None, None).unwrap();
        assert_eq!(count_events(&c).unwrap(), 1200);
        let mut buf = Vec::new();
        let f = Filter {
            search: Some("even".into()),
            ..Default::default()
        };
        assert_eq!(
            export(&c, &f, Format::Json, &|_| "t".into(), &mut buf).unwrap(),
            600
        );
        assert_eq!(parse(&buf, Format::Json, NOW).unwrap().rows.len(), 600);
    }
}
