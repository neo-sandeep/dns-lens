# ADR-0001 — Tauri 2 + Rust + React/TypeScript/Vite desktop shell

- Status: accepted (2026-11-28)
- Related: spec 07 §1, spec 14, review §6.6

## Context
DNS Lens must be a lightweight Windows desktop app with a native-access backend (Windows Event Log API) and a polished UI. The spec's preferred stack was subject to Phase 0 verification.

## Decision
Tauri 2 shell; Rust backend; React + TypeScript + Vite frontend. Styling with plain CSS custom properties (central token file) and per-feature CSS. Charts are hand-built SVG. History uses keyset pagination. Dependencies are limited to those in `package.json` and `src-tauri/Cargo.toml`.

## Alternatives considered
- Electron: bundles Chromium + Node (≈ 150–250 MB working set); rejected on weight.
- .NET WinUI 3 / WPF: native, but makes the planned Linux port a rewrite of the UI.
- Tailwind / component library / chart library: unnecessary for a small, token-driven UI (project rule: avoid unnecessary dependencies).

## Consequences
- WebView2 is required (present on Windows 11; version 158 verified on the dev machine).
- WebView2 sets the working-set floor (~60–100 MB).
- The UI code ports to Linux (WebKitGTK); collectors stay platform-specific.

## Evidence
Toolchain verified: Rust 1.99.1 MSVC, VS Build Tools 2026, Node 24.21 / npm 11.19. A Rust `windows` 0.62.2 probe compiled and ran against the Event Log API.
