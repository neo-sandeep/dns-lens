# DNS Lens — Decision Log

Record important decisions with date, context, options, decision, rationale and consequences.

Decisions Q1–Q9 were approved on 2026-11-28. The Phase 0 review that listed the options is not part of this repository.

## Pending decisions

- [ ] Confirm whether the first release supports only local collection plus import (assumed yes; integrations are Phase 8).

## Accepted decisions

### 2026-12-01 — Background collection pulled forward from Phase 6 (Q12, supersedes Q2's live-only), approved by the user
- Context: DNS Lens collected only while open. The 32 MB log holds about 2,000 lookups (under a day of use), so lookups were lost whenever the app stayed closed.
- Decision: an **opt-in** "Background collection" switch in Settings (setting `tray_mode`, off by default). When on: closing the window hides it and collection continues; a tray icon offers Open and Quit; a per-user `HKCU\…\Run` value "DNS Lens" = `"<exe>" --background` starts it hidden at login. Turning it off removes the Run value. No admin, no service.
- Verified live 2026-12-04.

### 2026-11-29 — Browser policies need admin; written machine-wide (amends Q10/Q14), chosen by the user
- Context: the live test of the HKCU step failed with "Access is denied": Windows makes `HKCU\Software\Policies` writable only by administrators, so the Q10 assumption "no admin" was wrong. Nothing was written; the app reported the error.
- Options offered: UAC writing to the user's own hive · **UAC writing HKLM (whole computer)** · instructions only.
- Decision: **HKLM via one UAC prompt** per change. DNS Lens reads the values unprivileged, then runs one elevated `cmd.exe /d /c` chain of fixed `reg.exe add|delete` commands (System32 full paths; a guard refuses any shell metacharacter). Undo deletes only values that hold exactly what DNS Lens writes, and needs approval too.
- Consequence: the policies apply to **every Windows account on the PC**; the UI says so before the user clicks.

### 2026-11-29 — Browser sites must be visible (Q14), required by the user
- Context: the user saw `wpad` but never `reddit.com` in History. Chrome and Edge resolve names with their own DNS client by default, which bypasses the Windows DNS Client log (F-4). The user requires that the final product shows sites like `reddit.com` and `youtube.com`.
- Decision:
  1. **Coverage (Phase 2b, first item):** the opt-in, consented browser step (Q10) sets two per-user policies for Chrome and Edge under HKCU: `BuiltInDnsClientEnabled = 0` and `DnsOverHttpsMode = "off"` (browser Secure DNS also bypasses the log). Both are reverted by Undo. The disclosure says the browser will show "Managed by your organization" and that browser Secure DNS is turned off while the step is active. Windows-level DNS-over-HTTPS still works and is still logged.
  2. **Display (Phase 2b/3):** add a **Site** (registrable domain, eTLD+1) alongside the full name, using a bundled Public Suffix List snapshot, so `www.reddit.com` and `old.reddit.com` read as `reddit.com`. History gets a Site column and filter; Overview/Analytics rank top sites. This supersedes the "later option" in FR-031 / C-10.
- Honest limits shown in the UI: a site's media hosts are separate sites (YouTube video comes from `googlevideo.com` and `ytimg.com`); browsers keep a short internal host cache, so a quick revisit may not create a new lookup; Firefox needs its own check (not installed on the dev machine).
- Acceptance: after the browser step, opening `reddit.com` and `youtube.com` in Chrome and in Edge shows both sites in History within about 1 s (spec 16).

### 2026-11-28 — Phase 0b follow-ups (Q10–Q13), chosen by the user
- Q10 Browser coverage: **opt-in fix + explanation.** An optional, consented setup step sets `BuiltInDnsClientEnabled = 0` for Chrome and Edge under HKCU (no admin), with an Undo button. Disclose that the browser will show "Managed by your organization" and that browser Secure DNS still bypasses. The coverage warning is always shown.
- Q11 Log size: **offer 32 MB, opt-in** (unchecked) in the same UAC step as enabling.
- Q12 Background: **live-only for the vertical slice; an opt-in tray mode (and optional start at login) before the MVP release.**
- Q13 Requesting app: **include.** Store the process image name resolved at ingest ("unknown" on failure); label it "Requesting app (from Windows)"; filterable.

### 2026-11-28 — Windows DNS source (Q1) — ADR-0003
- Status: accepted
- Decision: collect from `Microsoft-Windows-DNS-Client/Operational` using `EvtSubscribe` pull mode + a stored bookmark. Enabling the log is a one-time, consented admin step (UAC prompt running a fixed `wevtutil` command), with manual instructions as an alternative.
- Evidence: Phase 0b F-1, F-2, F-3 pass; F-4 shows a browser coverage gap (see Q10).

### 2026-11-28 — Collection lifetime (Q2)
- Status: accepted for Phases 1–3; revisit with Q12.
- Decision: collect only while the app runs; backfill from the bookmark on start; record visible coverage gaps.
- Consequence: F-7 shows the 1 MB log holds ~70 uncached lookups, so backfill is minimal.

### 2026-11-28 — Typography (Q3)
- Status: accepted
- Decision: Saira (display), Inter (text), JetBrains Mono (data), all bundled locally. **No dot-matrix wordmark** for now (optional in the review; left out to keep the font set to three).

### 2026-11-28 — Palette and themes (Q4)
- Status: accepted
- Decision: tokens as in `spec/06-design-inspirations.md`; the theme follows the OS by default.

### 2026-11-28 — Data rules (Q5)
- Status: accepted
- Decision: one record per 3008 event, repeats preserved; identity = (source, EventRecordID); imports without a valid timestamp are rejected; unique domain = normalized FQDN; 30-day default retention.

### 2026-11-28 — Supported OS (Q6)
- Status: accepted
- Decision: Windows 11 x64, 23H2+, Home and Pro. Windows 10 is not supported.

### 2026-11-28 — No app-level database encryption (Q7)
- Status: accepted
- Decision: rely on per-user profile ACLs; document BitLocker.

### 2026-11-28 — Packaging (Q8)
- Status: accepted
- Decision: Tauri NSIS per-user installer. Code signing is decided before release.

### 2026-11-28 — Stack and dependency trims (Q9) — ADR-0001, ADR-0002
- Status: accepted
- Decision: Tauri 2 + Rust + React + TypeScript + Vite + SQLite (rusqlite, bundled). Plain CSS custom-property tokens (no Tailwind), hand-built SVG charts, keyset pagination (no virtualiser), no component/state/chart libraries.

## Decision template

### YYYY-MM-DD — Decision title
- Status: proposed / accepted / superseded
- Context:
- Options considered:
- Decision:
- Rationale:
- Consequences:
- Related specifications:
