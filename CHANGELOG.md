# Changelog

All notable user-visible changes to DNS Lens are recorded here.

## 0.1.0 — first Windows release (unsigned, 2026-12-04)

DNS Lens shows the DNS lookups your Windows PC makes, using the Windows DNS Client log. Everything stays on this PC: no network, no telemetry.

### What's in it
- **Overview** (start page): status, lookups, sites, names and failed lookups for a chosen range, an activity chart with a table view, the sites looked up with click-through to History, a "Browsers only" switch.
- **Live**: real-time feed, Pause display, and a separate Stop/Start collection.
- **History**: search, filters (time, type, status, app, site, source), paging, record detail showing where each field came from, export of the current filters.
- **Analytics**: query types and requesting apps.
- **Sources**: collector status, Windows log on/off and size, coverage, Diagnostics (recent problems, coverage gaps). Turn on logging and raise the log to 32 MB from the app (Windows admin prompt). Optional browser coverage for Chrome and Edge, so sites like reddit.com and youtube.com appear. Undo is available.
- **Settings**: storage location and size, retention (default 30 days), CSV/JSON import with preview and rejection reasons, export of all records, a list of imported files with delete, delete history, compact database, background collection.
- **Background collection** (off by default): closing the window keeps DNS Lens collecting in the tray, and it can start at login. Quit is in the tray menu.
- Installer (per-user, no admin): `DNS Lens_0.1.0_x64-setup.exe`. Uninstall keeps your history unless you tick "Delete the application data".
- Theme: Same as Windows (default), Light or Dark (Settings → Appearance). Keyboard navigation works throughout, and the record detail takes focus when it opens.
- Diagnostics (Sources): app version, recent problems, why recent events were rejected, coverage gaps, and "Save diagnostics…", a file with no DNS records in it.
- Error messages say what is affected, that existing history is safe, and what to do next. Retention runs hourly while DNS Lens is running, even when collection is stopped.

### Known limitations
- **Coverage**: only lookups that go through the Windows DNS Client are seen. Chrome and Edge bypass it unless browser coverage is turned on. Firefox and other apps with their own DNS-over-HTTPS are not covered. Other devices on the network are never seen.
- DNS records show names looked up, not pages visited. There are no full URLs, page content or search terms.
- **Lookups are only kept while DNS Lens runs.** The Windows log holds about 2,000 lookups at 32 MB, so lookups made while the app is closed for long are lost. Turn on background collection to avoid this. A coverage gap is listed in Diagnostics when this happens.
- The browser coverage policies are machine-wide (every account), and browsers show "Managed by your organization" while they are on. Undo can't tell them apart from identical policies an administrator set.
- Uninstalling does not undo browser coverage or the enabled Windows log. Use Sources → "Undo browser coverage…" before uninstalling. The app has no button to turn the Windows log off; run `wevtutil sl Microsoft-Windows-DNS-Client/Operational /e:false` in an administrator terminal (both need admin).
- A short-lived process can leave the app shown as "unknown".
- Imported rows have no requesting app. Importing the same file twice stores its rows twice. A very large export can't be cancelled.
- At very large histories (about 1 M rows), rare-term search, rare-app filters, the History filter lists and the 30-day Overview take 0.3–0.75 s. At the default 30-day retention this is about a tenth of that.
- About 190 MB of memory stays in use while hidden in the tray (WebView2).
- Stopping collection isn't remembered after a restart.
- The installer is unsigned, so Windows SmartScreen shows a warning.
- Not yet verified: a real reboot with start at login, a second clean machine, a GA (non-Insider) Windows build, and a screen reader.

## Development history
- Initial product specification and development governance prepared.
- Phase 1 vertical slice (not released): live collection from the Windows DNS Client log, local SQLite history, History list with live updates, requesting-app attribution, global source status, setup guidance when Windows DNS logging is off.
- Phase 2a (not released): full navigation; History search, filters (time, type, status, app), time sort, paging both ways, record detail with field provenance; a second launch focuses the running window.
- Phase 2b (not released): Sources page (status, Windows log on/size, coverage, Diagnostics with recent problems and coverage gaps); in-app logging setup and optional 32 MB log via the Windows admin prompt; optional browser coverage for Chrome and Edge (machine-wide policies, with Undo) so sites like reddit.com and youtube.com appear; Site column and site filter in History.
- Phase 3 (not released): Overview is the start page — status, lookups/sites/names/did-not-resolve for a chosen range, activity chart with table view, sites looked up (top 10 or all) with click-through to History, recent events, "Browsers only" switch; Live page with real-time feed, Pause display and a separate Stop/Start collection.
- Phase 4 (not released): Analytics page (query types, requesting apps); Settings page with storage location and size, retention (default 30 days), CSV/JSON import with preview and rejection reasons, export of all records, imported-file list with delete, delete history, compact database; History export of the current filters and a source filter; imported rows labelled "Imported files" with the file name in the record detail.
