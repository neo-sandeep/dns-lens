# DNS Lens

DNS Lens is a privacy-first Windows desktop app that shows the DNS lookups your own PC makes. It reads the Windows DNS Client event log, stores the records in a local SQLite database, and lets you browse, search, chart and export them. Nothing is uploaded and there is no telemetry.

DNS Lens shows the **names that were looked up**, not pages visited. It does not see full URLs, page content or search terms, it cannot tell Incognito from normal browsing, and it does not see other devices on your network.

## Status

Version 0.1.0, Windows only. It has been tested on Windows 11 x64 (an Insider build, 10.0.26300). Linux is planned but not implemented (see `spec/15-milestones-and-roadmap.md`). Features and known limitations: [CHANGELOG.md](CHANGELOG.md).

## Features

- **Overview**: collector status, lookup/site/name/failure counts for a chosen range, an activity chart with a table view, and the sites looked up with click-through to History.
- **Live**: real-time feed, with Pause display and a separate Stop/Start collection.
- **History**: search, filters (time, type, status, app, site, source), paging, record detail showing where each field came from, and export of the current filters.
- **Analytics**: query types and requesting apps.
- **Sources**: collector status, Windows log on/off and size, coverage notes, and Diagnostics. Turning on the Windows DNS log, enlarging it to 32 MB, and optional browser coverage for Chrome and Edge are done from here, each through a Windows admin prompt.
- **Settings**: storage location and size, retention (30 days by default), CSV/JSON import with preview, export of all records, delete history, compact database, theme, and opt-in background collection in the tray.

## How it works

```
Windows DNS Client log ──EvtSubscribe──▶ Rust collector ──▶ SQLite (local) ──▶ Tauri commands ──▶ React UI
```

- Frontend: React 19 + TypeScript + Vite (`src/`).
- Backend: Rust with Tauri 2 (`src-tauri/`), SQLite via `rusqlite` (bundled).
- History is stored in `%LOCALAPPDATA%\DNSLens\dns-lens.sqlite3`.
- The window's Tauri permissions are limited to listening for collector events (`src-tauri/capabilities/default.json`).

## Limitations

- Only lookups that go through the Windows DNS Client are seen. Chrome and Edge bypass it unless browser coverage is turned on. Firefox and other apps with their own DNS-over-HTTPS are not covered.
- The Windows DNS log is off by default, and turning it on needs administrator rights once.
- DNS Lens records only while it runs. The Windows log is circular (about 2,000 lookups at 32 MB), so lookups made while the app is closed for long are lost. Background collection in the tray reduces this.
- Browser coverage sets machine-wide Chrome/Edge policies, so the browsers show "Managed by your organization" while it is on.

The full list is in [CHANGELOG.md](CHANGELOG.md).

## Build from source

Requirements: Windows, Node.js with npm, Rust (stable, MSVC toolchain, with the Visual Studio C++ build tools), and WebView2 (built into Windows 11). See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```
npm ci
npm run typecheck
npm test                      # frontend tests (Vitest)
npm run build                 # frontend bundle into dist/

cd src-tauri
cargo test                    # backend tests
cd ..

npm run tauri dev             # run the app in development
npm run tauri build           # installer in src-tauri/target/release/bundle/nsis/
```

`cargo test -- --ignored` also runs real-lookup and end-to-end smoke tests; they need the Windows DNS log turned on.

Close a running DNS Lens before `tauri build`, because Windows locks its exe. A debug build opens a console window, and closing that console closes the app.

## Install and first run

The build produces a per-user NSIS installer (`DNS Lens_0.1.0_x64-setup.exe`) that needs no admin rights and installs into `%LOCALAPPDATA%\DNS Lens`. It is unsigned, so Windows SmartScreen may warn.

1. Open DNS Lens from the Start Menu.
2. If it says Windows DNS logging is off: **Sources** → **Turn on logging…**, and approve the admin prompt. Tick "Also increase the log to 32 MB" (the default 1 MB log holds about 70 lookups).
3. Optional, to see sites opened in Chrome and Edge: **Sources** → **Turn on browser coverage…**. **Undo browser coverage…** removes it.
4. Optional: **Settings** → **Background collection**, to keep collecting in the tray and start at sign-in. To quit, right-click the tray icon → **Quit DNS Lens**.

## Uninstall

1. Optionally, **Sources** → **Undo browser coverage…** first. Uninstalling does not remove the browser policies.
2. Windows Settings → Apps → DNS Lens → Uninstall. History is kept unless you tick "Delete the application data".
3. The Windows DNS log stays on. To turn it off, run in an administrator terminal: `wevtutil sl Microsoft-Windows-DNS-Client/Operational /e:false`

## Repository layout

| Path | Contents |
|---|---|
| `src/` | React frontend, feature pages and frontend tests |
| `src-tauri/` | Rust backend, Tauri config, icons, NSIS installer hook |
| `spec/` | Product specification (vision, requirements, architecture, acceptance criteria) |
| `docs/adr/` | Architecture decision records |
| `project-management/` | Decision log, task board, risk register |

## Contributing and security

- [CONTRIBUTING.md](CONTRIBUTING.md)
- [SECURITY.md](SECURITY.md)

## License

[MIT](LICENSE)
