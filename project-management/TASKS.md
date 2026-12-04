# DNS Lens — Task Board

Use Markdown checkboxes. Keep tasks small enough to verify.

## Phase 0 — Feasibility
- [x] Inspect repository and environment.
- [x] Confirm target Windows version (Windows 11 x64 23H2+, Q6).
- [x] Verify Rust, Node and package-manager versions.
- [x] Verify Tauri 2 compatibility (debug build runs on Windows 11 build 26300).
- [x] Investigate Windows DNS event sources.
- [x] Prove read-only access to selected source (F-1, F-2).
- [x] Document required permissions and setup (ADR-0003, spec 08 §11).
- [x] Approve architecture and source adapter contract (Q1, Q9).
- [x] Review dashboard and typography references; approve tokens (spec 06).
- [x] Decide Q10–Q13 (browser coverage, log size, tray mode, process attribution).
- [ ] F-8: re-check that the log stays enabled after a reboot.
- [ ] F-9: repeat F-1/F-2 on a GA Windows 11 build.

## Phase 1 — Vertical slice
- [x] Create desktop shell.
- [x] Create backend module boundaries.
- [x] Initialize SQLite and migrations.
- [x] Define DNS event model.
- [x] Implement first source adapter (Windows DNS-Client log, bookmark resume, gap recording).
- [x] Normalize and validate events.
- [x] Persist events.
- [x] Query persisted events (keyset paging).
- [~] Add diagnostics — global status bar and setup/error notices done; Diagnostics tab moves to the Sources page (Phase 2–3).
- [x] Single-instance guard (M-10): named mutex `Local\DNSLens.SingleInstance`; a second launch focuses the window and exits.
- [x] In-app "Enable logging" (UAC) and opt-in 32 MB log size (Q11). 32 MB path verified live; the enable-from-off path is unit-tested only (log was already on).
- [ ] Verify light theme visually (the OS is in dark mode on the dev machine).
- [ ] Investigate why History opened scrolled to the bottom in the second end-to-end run (unconfirmed).

## Phase 2 — History
- [x] Build app navigation (all six pages; unbuilt pages say which phase brings them).
- [x] Build DNS history table.
- [x] Add search (domain substring, wildcards literal).
- [~] Add filters and sorting — time range, query type, status, requesting app; sort by time asc/desc. Source filter waits for a second source (Phase 4 import); sorting by other columns not built.
- [x] Add pagination (keyset, 100/page, view capped at 2,000 rows).
- [x] Add record detail panel (spec-sheet, SRC/APP provenance, overlay drawer < 1100 px).
- [x] Add empty/loading/error states (plus "no matches" and "N new events · Refresh" for filtered views).
- [x] **First (Q14):** browser coverage step (now HKLM via UAC, see DECISIONS 2026-11-29) — HKCU `BuiltInDnsClientEnabled=0` + `DnsOverHttpsMode="off"` for Chrome and Edge, with disclosure and Undo; verify reddit.com/youtube.com appear.
- [x] Site (eTLD+1) grouping from a bundled Public Suffix List: Site column + filter in History (Q14).
- [x] Sources page: in-app UAC enable + opt-in 32 MB (Q11), browser `BuiltInDnsClientEnabled=0` HKCU step with Undo (Q10), Diagnostics tab.

## Phase 3 — Overview and live
- [x] Build overview metrics (lookups, sites, names, did-not-resolve %; stated scope; browsers-only switch).
- [x] Add source status and last-event display.
- [x] Add recent events; top sites with click-through to History (pulled forward from Phase 4: top domains + activity over time).
- [x] Add real event notifications (Live feed from the collector's batches; Overview refreshes at most every 10 s).
- [x] Add pause-display behavior (held rows shown on resume).
- [x] Add stop/start collection (session-only; catches up from the bookmark on start).

## Phase 4 — Analytics and portability
- [x] Top domains — done in Phase 3 as top sites on Overview.
- [x] Activity over time — done in Phase 3 (hourly/daily, local time, table view).
- [x] Query-type distribution (Analytics page, with requesting apps).
- [x] CSV import (preview, per-row rejection reasons, all-or-nothing batches).
- [x] JSON import.
- [x] CSV export (formula-safe; all or History's current filters).
- [x] JSON export.
- [x] Retention (default 30 days per spec 09; 7/30/90/365/keep everything; hourly, bounded batches; shortening asks first).
- [x] Delete history (older than N days, all, or one import; confirmation dialog; Compact database).

## Background collection (Q12, pulled forward from Phase 6)
- [x] Opt-in tray mode: close hides, tray Open/Quit, collection continues.
- [x] Start at login hidden (HKCU Run value, `--background`); removed when turned off.
- [x] Live test: close → tray, second launch reopens the hidden window, Quit, `--background` start stays hidden.
- [ ] Reboot test: confirm it really starts at the next login.

## Phase 5 — Polish and release
- [x] Visual QA against approved tokens and references — all pages, both themes, 1280 / 1200 / 760 px via a scratchpad DEMO stub (2026-12-04); History layout fixed.
- [x] Dark/light theme — both screenshotted (browser stub, same CSS as the app); light not yet seen inside the real WebView.
- [x] Accessibility review — contrast computed for both themes (2 light tokens darkened), labels, focus ring, reduced motion, dialogs; record-detail focus move/return added and tested (2026-12-04). No screen-reader run.
- [x] Performance profiling — 1 M-row query bench (Overview fixed); idle hidden ≈0.7 % of one core, 8 MB Rust + ~190 MB WebView2 (2026-12-04). Cold start not timed.
- [x] Security review — independent review 2026-12-04: no critical/high; medium (start-at-login re-created after opt-out) fixed; log-shrink and CSP lows fixed; JSON import memory noted.
- [x] Installer and clean-install test — per-user NSIS, silent install/update/uninstall verified 2026-12-04 (the "delete app data" branch not run on the real machine).
- [x] Final acceptance checklist — spec 16 at 43/45 (2026-12-04); open: automated e2e, docs audit (done in Phase 6).

## Phase 6 — Windows release
- [x] Production build, installer, upgrade/uninstall test, release notes, known limitations (Phase 5).
- [x] User docs: README install / first run / uninstall / build (2026-12-04).
- [x] Docs audit, specs 03/09/10/13 + README/CHANGELOG vs code (2026-12-04): docs corrected; on-screen text fixed (Analytics scope, retention "while collecting", stale theme note).
- [-] Clean-install test on a second machine or clean account — skipped by user decision 2026-12-04; kept as a known limitation (install/update/uninstall/reinstall verified on the dev machine).
- [x] Automated end-to-end smoke test (`cargo test -- --ignored e2e`): real log → collector → temp DB → History query/detail; UI not driven (no WebDriver, by choice).
- [ ] Code signing (needs a certificate) — deferred; installer ships unsigned (known limitation).

## Code gaps found by the docs audit (not blocking 0.1.0)
- [x] FR-022: last 10 rejection reasons for live events, listed in Diagnostics (2026-12-04).
- [x] Retention also checked in the collector's outer loop, so it prunes while stopped or backing off.
- [x] Spec 13 §3: collector errors reworded with impact, next step and "existing history is safe".
- [x] Spec 13 §1: database size shows "size unknown" on a read error; an unreadable tray setting is reported in Diagnostics instead of silently off.
- [x] FR-091/092: "Save diagnostics…" (JSON: version, OS, status, problems, rejection reasons, gap times; no records; unit-tested).
- [x] FR-082: theme choice (Same as Windows / Light / Dark), localStorage.
- [-] Analytics source switch — not done: text now states imports are included, and "Browsers only" already excludes imported rows; revisit if imports become common.

## Later
- [ ] Linux feasibility.
- [ ] Linux collector.
- [ ] Pi-hole integration.
- [ ] AdGuard Home integration.
