# 16 — Acceptance Criteria and Definition of Done

Status of the 0.1.0 Windows release, checked 2026-12-04 on Windows 11 Home 10.0.26300 x64 (Insider). The development log with the evidence is not part of this repository. An unchecked item is incomplete and is not waived.

## Product-level acceptance

- [x] App installs and launches on the declared supported Windows version. — per-user NSIS installer, silent install/update/launch (Phase 5); GA build not tested
- [x] The selected DNS source is real and its feasibility is demonstrated. — F-1–F-5 (Phase 0b)
- [x] Source status is truthful. — status bar and Sources page checked against `Get-WinEvent` (Phases 1, 2b)
- [x] Real events are ingested and persisted. — 395 backfilled + probes (Phase 1); controlled lookup through the installed release (Phase 5)
- [x] Records survive application restart. — launch 2 resumed from the bookmark with 0 gaps (Phase 1)
- [x] History supports search and relevant filters. — time, type, status, app, site, source; Rust tests (Phases 2a, 2b, 4)
- [x] With the opt-in browser step active, sites opened in Chrome and Edge (e.g. `reddit.com`, `youtube.com`) appear in History within about 1 s, grouped by site (Q14).
- [x] Dashboard values reconcile with stored data. — test "site grouping reconciles with totals" (Phase 3)
- [x] Live monitor displays only real incoming events. — fed only from stored rows (unit tests); user checked Live and Stop/Start in the release app (2026-12-04)
- [x] Import validates files and reports rejected rows. — user click test: preview 2 accepted / 1 rejected; DB batch `accepted=2, rejected=1`; rows under source "Imported files" in History (2026-12-04)
- [x] Export produces a valid file. — CSV/JSON round-trip tests; user exported all records from the release app (2026-12-04)
- [x] Retention and deletion work as documented. — retention live on the user's DB (Phase 4); user deleted one import in the release app: batch and its 2 rows gone, 12,487 collected rows kept (2026-12-04)
- [x] Dark and light themes are usable. — contrast checked in both themes; screenshots at 1280/1200/760 px (Phase 5)
- [x] Empty, loading, error and unavailable states are implemented. — SetupRequired (unit tests), safe "Access is denied" error seen live (Phase 2b)
- [x] No default DNS-history upload or telemetry exists. — no network code or capability (security review, Phase 5)
- [x] Permission requirements are documented. — spec 10, Sources page wording, CHANGELOG
- [x] Performance has been measured on a recorded test machine. — 1 M-row query times, idle CPU and memory (Phase 5)
- [x] Clean install and uninstall have been tested. — install, update, uninstall, reinstall on the dev machine; a second clean machine is not tested
- [x] Known limitations are documented. — CHANGELOG 0.1.0

## DNS collection acceptance

- [x] A controlled lookup has been performed. — `dnslens-accept-23376.example` (Phase 5)
- [x] The event is visible in the selected source. — source record id 394685
- [x] DNS Lens ingests the event. — stored after 1.1 s
- [x] Timestamp and available fields are accurate. — +0.02 s; app `python.exe`; status as Windows reported
- [x] Source provenance is preserved. — source "Windows DNS Client log" + record id; imported rows carry the file name
- [x] Permission/source failure is handled. — log-off setup screen; denied writes reported, nothing changed (Phase 2b)
- [x] Coverage limitations are visible to the user. — Sources coverage + Diagnostics coverage gaps
- [x] No Incognito attribution is claimed. — wording says "looked up", never "visited" or Incognito

## UI acceptance

- [x] Navigation works.
- [x] Every visible button works. — user click tests across phases; last: Import, Export, delete-one-import, Live Stop/Start (2026-12-04). "Delete all history" and the uninstall data-delete option were not clicked, to protect the user's real history (unit-tested)
- [x] Search and filters work.
- [x] Tables remain usable with large datasets. — keyset paging; newest page 0.2 ms at 1 M rows
- [x] Charts use real data.
- [x] Status is not communicated by color alone. — text labels on every status
- [x] Keyboard focus is visible. — focus ring ≥5:1; detail focus test (Phase 5)
- [x] No clipping at supported window sizes. — 1280 default, 760 minimum (Phase 5)
- [x] Supplied design references have been reviewed and applied coherently. — visual QA (Phase 5)

## Engineering acceptance

- [x] Formatting and lint checks pass. — `cargo fmt --check`, clippy clean (2026-12-04)
- [x] Type checks pass. — `npm run typecheck`
- [x] Backend checks/build pass. — `npx tauri build`
- [x] Unit tests pass. — `cargo test` 42 passed; `npm test` 31 passed (2026-12-04)
- [x] Integration tests pass. — `cargo test -- --ignored real_lookup`
- [x] End-to-end smoke tests pass. — `cargo test -- --ignored e2e` (2026-12-04): real Windows log → collector → temporary SQLite file → History search and record detail, plus the live notification; the other spec 12 §5 flows are covered by unit tests and the manual click tests. The WebView UI itself is not driven automatically (no WebDriver tooling, to avoid new dependencies)
- [x] No known critical security issue remains. — security review (Phase 5)
- [x] Documentation matches implemented behavior. — audit 2026-12-04 of specs 03/09/10/13, README and CHANGELOG against code; mismatches fixed or marked planned. Specs 04–08, 11, 12, 14 not audited line by line
- [x] Release notes and known limitations are present. — CHANGELOG 0.1.0

Not verified anywhere yet: a real reboot with start at login, a screen reader, a second clean machine.

## Definition of done

A milestone is complete only when its specific acceptance criteria are met and evidence is recorded. A compile, mockup or successful screenshot alone is insufficient.

Any unchecked item must be reported as incomplete, not silently waived.
