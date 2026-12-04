# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| 0.1.x | Yes |

## Reporting a vulnerability

Please do not open a public issue for a security problem. Use GitHub's private vulnerability reporting for this repository (the **Security** tab → **Report a vulnerability**), if it is enabled. Otherwise, open an issue that asks for a private contact and leave out the details.

Include the affected version, the steps to reproduce, and the impact you expect.

## Security model

- DNS history is stored only on the local PC, in `%LOCALAPPDATA%\DNSLens\dns-lens.sqlite3`. DNS Lens makes no network requests and has no telemetry.
- The app window's Tauri permissions allow only listening for collector events (`src-tauri/capabilities/default.json`). A Content Security Policy is set in `src-tauri/tauri.conf.json`.
- Administrator rights are requested only when the user asks to turn on the Windows DNS log, enlarge it, or turn browser coverage on or off. Each uses the Windows admin prompt.
- "Save diagnostics…" writes a file without DNS records.

## Sensitive data

DNS history can reveal which sites and services a person uses. When you report a bug, do not attach your database, exported history or diagnostics unless you have checked their contents.
