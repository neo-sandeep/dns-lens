//! Overview aggregates (FR-030–034, FR-060–062). Every number is computed from stored rows for
//! one stated scope (time range + optional "browsers only"); nothing is estimated.

use super::FAILED_CODES;
use crate::dns::site_of;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;

/// Requesting apps counted as browsers for the "Browsers only" scope (Q13 attribution).
pub const BROWSER_APPS: &str =
    "'chrome.exe', 'msedge.exe', 'firefox.exe', 'brave.exe', 'opera.exe', 'vivaldi.exe'";
pub const MAX_SITES: usize = 1000;

pub struct Scope {
    pub since: Option<i64>,
    pub browsers_only: bool,
    pub bucket_ms: i64,
    /// Local-time offset so day buckets start at local midnight.
    pub tz_offset_ms: i64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SiteCount {
    pub site: String,
    pub lookups: i64,
    /// Distinct names under the site (www.reddit.com, old.reddit.com, …).
    pub names: i64,
    pub last_seen: i64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    pub start: i64,
    pub lookups: i64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub lookups: i64,
    pub failed: i64,
    pub unique_domains: i64,
    pub unique_sites: i64,
    /// Most-looked-up first, at most MAX_SITES. Single-label names (wpad) have no site and are omitted.
    pub sites: Vec<SiteCount>,
    pub sites_truncated: bool,
    pub activity: Vec<Bucket>,
    pub bucket_ms: i64,
    /// Query-type distribution (FR-062); `None` = not provided by the source.
    pub query_types: Vec<Share<Option<u16>>>,
    /// Requesting-app distribution (FR-063, Q13); `None` = Windows did not identify the app.
    pub apps: Vec<Share<Option<String>>>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Share<K> {
    pub key: K,
    pub lookups: i64,
}

pub const MAX_APPS: i64 = 15;

// shortcut: grouping by site happens in Rust over per-domain counts (sites are derived, not stored);
// fine while distinct domains stay in the thousands — store a site column if Phase 5 profiling disagrees.
pub fn overview(conn: &Connection, s: &Scope) -> rusqlite::Result<Overview> {
    // A concrete bound (not `?1 IS NULL OR …`) lets SQLite range-scan the time index.
    let scope = format!("observed_at >= ?1 AND (?2 = 0 OR app IN ({BROWSER_APPS}))");
    let since = s.since.unwrap_or(i64::MIN);
    // One range scan, aggregated here: separate GROUP BY queries made SQLite walk the domain
    // index with a row lookup each (9 s for "browsers only" at 1 M rows, Phase 5 benchmark).
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT domain, observed_at, COALESCE(status_code IN ({FAILED_CODES}), 0), query_type, app
           FROM dns_events INDEXED BY ix_events_time WHERE {scope}"
    ))?;
    let (mut lookups, mut failed) = (0i64, 0i64);
    let mut by_domain: HashMap<String, (i64, i64)> = HashMap::new();
    let mut buckets: std::collections::BTreeMap<i64, i64> = Default::default();
    let mut types: HashMap<Option<u16>, i64> = HashMap::new();
    let mut app_counts: HashMap<Option<String>, i64> = HashMap::new();
    let mut rows = stmt.query(params![since, s.browsers_only])?;
    while let Some(r) = rows.next()? {
        let t: i64 = r.get(1)?;
        lookups += 1;
        failed += r.get::<_, i64>(2)?;
        let domain = r.get_ref(0)?.as_str()?;
        match by_domain.get_mut(domain) {
            Some((n, last)) => (*n, *last) = (*n + 1, (*last).max(t)),
            None => _ = by_domain.insert(domain.to_owned(), (1, t)),
        }
        // Integer division truncates toward zero, matching the SQL it replaces.
        *buckets
            .entry((t + s.tz_offset_ms) / s.bucket_ms)
            .or_default() += 1;
        *types.entry(r.get(3)?).or_default() += 1;
        *app_counts.entry(r.get(4)?).or_default() += 1;
    }

    let mut by_site: HashMap<String, SiteCount> = HashMap::new();
    let unique_domains = by_domain.len() as i64;
    for (domain, (n, last)) in by_domain {
        let Some(site) = site_of(&domain) else {
            continue;
        };
        let e = by_site.entry(site.clone()).or_insert(SiteCount {
            site,
            lookups: 0,
            names: 0,
            last_seen: last,
        });
        e.lookups += n;
        e.names += 1;
        e.last_seen = e.last_seen.max(last);
    }
    let unique_sites = by_site.len() as i64;
    let mut sites: Vec<SiteCount> = by_site.into_values().collect();
    sites.sort_by(|a, b| b.lookups.cmp(&a.lookups).then_with(|| a.site.cmp(&b.site)));
    let sites_truncated = sites.len() > MAX_SITES;
    sites.truncate(MAX_SITES);

    let activity = buckets
        .into_iter()
        .map(|(k, lookups)| Bucket {
            start: k * s.bucket_ms - s.tz_offset_ms,
            lookups,
        })
        .collect();
    let query_types = ranked(types, usize::MAX);
    let apps = ranked(app_counts, MAX_APPS as usize);

    Ok(Overview {
        lookups,
        failed,
        unique_domains,
        unique_sites,
        sites,
        sites_truncated,
        activity,
        bucket_ms: s.bucket_ms,
        query_types,
        apps,
    })
}

/// Most lookups first; ties by key so the order is stable between refreshes.
fn ranked<K: Ord>(counts: HashMap<K, i64>, limit: usize) -> Vec<Share<K>> {
    let mut v: Vec<Share<K>> = counts
        .into_iter()
        .map(|(key, lookups)| Share { key, lookups })
        .collect();
    v.sort_by(|a, b| b.lookups.cmp(&a.lookups).then_with(|| a.key.cmp(&b.key)));
    v.truncate(limit);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dns::NewEvent;
    use crate::storage::{ensure_source, insert_batch, migrate};

    const H: i64 = 3_600_000;

    fn ev(t: i64, d: &str, rec: i64, status: u32, app: &str) -> NewEvent {
        NewEvent {
            observed_at: t,
            domain: d.into(),
            domain_original: None,
            query_type: Some(1),
            status_code: Some(status),
            answers: None,
            app: Some(app.into()),
            source_record_id: Some(rec),
        }
    }

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrate(&mut c).unwrap();
        let s = ensure_source(&c, "test", "Test fixture source", "fixture", 0).unwrap();
        let batch = vec![
            ev(10 * H, "www.reddit.com", 1, 0, "chrome.exe"),
            ev(10 * H + 5, "old.reddit.com", 2, 0, "chrome.exe"),
            ev(11 * H, "reddit.com", 3, 0, "msedge.exe"),
            ev(11 * H + 1, "www.youtube.com", 4, 9003, "chrome.exe"),
            ev(12 * H, "wpad", 5, 9003, "svchost.exe"),
            ev(12 * H + 1, "telemetry.example.com", 6, 0, "svchost.exe"),
        ];
        insert_batch(&mut c, s, &batch, None, None).unwrap();
        c
    }

    fn scope(since: Option<i64>, browsers_only: bool) -> Scope {
        Scope {
            since,
            browsers_only,
            bucket_ms: H,
            tz_offset_ms: 0,
        }
    }

    #[test]
    fn groups_names_into_sites_and_counts_reconcile() {
        let o = overview(&db(), &scope(None, false)).unwrap();
        assert_eq!(
            (o.lookups, o.failed, o.unique_domains, o.unique_sites),
            (6, 2, 6, 3)
        );
        let r = &o.sites[0];
        assert_eq!(
            (r.site.as_str(), r.lookups, r.names, r.last_seen),
            ("reddit.com", 3, 3, 11 * H)
        );
        // wpad has no site: site totals plus the one site-less row equal all lookups.
        assert_eq!(
            o.sites.iter().map(|s| s.lookups).sum::<i64>() + 1,
            o.lookups
        );
        assert_eq!(o.activity.iter().map(|b| b.lookups).sum::<i64>(), o.lookups);
        assert_eq!(
            o.activity[0],
            Bucket {
                start: 10 * H,
                lookups: 2
            }
        );
    }

    #[test]
    fn browsers_only_and_since_narrow_the_scope() {
        let o = overview(&db(), &scope(None, true)).unwrap();
        assert_eq!(o.lookups, 4);
        assert!(o.sites.iter().all(|s| s.site != "example.com"));
        let o = overview(&db(), &scope(Some(11 * H), true)).unwrap();
        assert_eq!(o.lookups, 2);
    }

    #[test]
    fn local_offset_moves_bucket_edges() {
        // A +30 min zone: 10:00 UTC is 10:30 local, in the local 10:00 bucket that starts 09:30 UTC.
        let s = Scope {
            tz_offset_ms: H / 2,
            ..scope(None, false)
        };
        let o = overview(&db(), &s).unwrap();
        assert_eq!(o.activity[0].start, 10 * H - H / 2);
        assert_eq!(
            o.query_types,
            [Share {
                key: Some(1),
                lookups: 6
            }]
        );
        assert_eq!(
            o.apps[0],
            Share {
                key: Some("chrome.exe".to_string()),
                lookups: 3
            }
        );
        assert_eq!(o.apps.iter().map(|a| a.lookups).sum::<i64>(), o.lookups);
    }
}
