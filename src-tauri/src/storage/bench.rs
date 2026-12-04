//! Phase 5 query-latency benchmark at 1 M rows (spec 14 §3). Synthetic rows in a temp file DB,
//! never the user's database. Run: `cargo test --release -- --ignored --nocapture bench_1m`.

use super::stats::{overview, Scope};
use super::*;
use std::time::Instant;

const ROWS: i64 = 1_000_000;
const DAY: i64 = 86_400_000;
const NOW: i64 = 1_800_000_000_000;

fn build(path: &Path) -> Connection {
    let _ = std::fs::remove_file(path);
    let mut c = open_writer(path).unwrap();
    let s = ensure_source(&c, "bench", "Bench", "synthetic", 0).unwrap();
    let apps = [
        "chrome.exe",
        "msedge.exe",
        "svchost.exe",
        "Code.exe",
        "Teams.exe",
        "rare.exe",
    ];
    let mut batch = Vec::with_capacity(10_000);
    for i in 0..ROWS {
        // Skewed domain popularity: low ids are common, like real browsing.
        let d = (i * i) % 5_000 / ((i % 7) + 1);
        batch.push(NewEvent {
            observed_at: NOW - 30 * DAY + i * (30 * DAY / ROWS),
            domain: format!("host{}.site{}.com", d % 3, d),
            domain_original: None,
            query_type: Some(if i % 3 == 0 { 28 } else { 1 }),
            status_code: Some(if i % 50 == 0 { 9003 } else { 0 }),
            answers: Some("192.0.2.1".into()),
            app: Some(apps[if i % 10_000 == 0 { 5 } else { (i % 5) as usize }].into()),
            source_record_id: Some(i),
        });
        if batch.len() == 10_000 {
            insert_batch(&mut c, s, &batch, None, None).unwrap();
            batch.clear();
        }
    }
    c
}

/// Returns (median, max) in ms over 9 runs after one warm-up.
fn time<T>(mut f: impl FnMut() -> T) -> (f64, f64) {
    f();
    let mut v: Vec<f64> = (0..9)
        .map(|_| {
            let t = Instant::now();
            std::hint::black_box(f());
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (v[4], v[8])
}

#[test]
#[ignore]
fn bench_1m() {
    let path = std::env::temp_dir().join("dnslens-bench-1m.sqlite");
    // Reuse a complete DB from an earlier run; building takes about a minute.
    if open_reader(&path).and_then(|c| count_events(&c)).ok() != Some(ROWS) {
        let t = Instant::now();
        drop(build(&path));
        println!("insert {ROWS} rows: {:.1} s", t.elapsed().as_secs_f64());
    }
    let c = open_reader(&path).unwrap();
    assert_eq!(count_events(&c).unwrap(), ROWS);

    let f = |g: fn(&mut Filter)| {
        let mut x = Filter::default();
        g(&mut x);
        x
    };
    let cases: Vec<(&str, Filter)> = vec![
        ("newest page", f(|_| {})),
        (
            "search common 'site1'",
            f(|x| x.search = Some("site1".into())),
        ),
        ("search no match", f(|x| x.search = Some("zzz-none".into()))),
        ("app rare.exe", f(|x| x.app = Some("rare.exe".into()))),
        ("outcome failed", f(|x| x.outcome = Some(Outcome::Failed))),
        ("site site42.com", f(|x| x.site = Some("site42.com".into()))),
        (
            "type AAAA, oldest",
            f(|x| {
                x.query_type = Some(28);
                x.oldest_first = true
            }),
        ),
    ];
    let mut rows = Vec::new();
    for (name, filt) in &cases {
        rows.push((
            name.to_string(),
            time(|| list_events(&c, filt, None, 100).unwrap()),
        ));
    }
    rows.push((
        "filter_options".into(),
        time(|| filter_options(&c).unwrap()),
    ));
    rows.push((
        "get_event".into(),
        time(|| get_event(&c, ROWS / 2).unwrap()),
    ));
    for (name, since, bucket, browsers) in [
        ("overview 24h", Some(NOW - DAY), 3_600_000, false),
        ("overview 7d", Some(NOW - 7 * DAY), DAY, false),
        ("overview 30d", Some(NOW - 30 * DAY), DAY, false),
        ("overview 30d browsers", Some(NOW - 30 * DAY), DAY, true),
    ] {
        let s = Scope {
            since,
            browsers_only: browsers,
            bucket_ms: bucket,
            tz_offset_ms: 0,
        };
        rows.push((name.into(), time(|| overview(&c, &s).unwrap())));
    }
    for (name, (med, max)) in &rows {
        println!("{name:<26} median {med:>8.1} ms   max {max:>8.1} ms");
    }
    println!(
        "db size: {:.0} MB",
        std::fs::metadata(&path).unwrap().len() as f64 / 1e6
    );
}
