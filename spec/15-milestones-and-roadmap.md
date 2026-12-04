# 15 — Milestones and Roadmap

## Phase 0 — Repository and feasibility review

Deliver:
- inspect current environment and repository;
- confirm target Windows version;
- verify preferred stack/toolchain;
- investigate Windows DNS event sources;
- prove a minimal read-only collection experiment;
- identify permissions and configuration;
- define source adapter contract;
- identify risks and unresolved decisions.

Exit gate: approved architecture and credible collection method. No broad UI implementation before this gate.

## Phase 1 — Technical vertical slice

Deliver:
- minimal Tauri shell;
- Rust backend;
- SQLite initialization/migration;
- one verified source adapter or a clearly separate import-only vertical slice if OS source feasibility is blocked;
- normalized event model;
- persist and query one real/test event;
- basic diagnostics;
- the approved design tokens (06) as the central stylesheet, used by every UI built from this phase on.

Exit gate: demonstrate source → normalized event → database → query. If source collection is blocked, report the exact blocker; do not fake success.

## Phase 2 — Core history experience

Deliver:
- app shell and navigation;
- DNS history table;
- search/filter/pagination;
- record detail;
- empty/loading/error states;
- real persisted data connection.

Exit gate: user can inspect and search stored records.

## Phase 3 — Overview and live monitor

Deliver:
- source status;
- last event;
- summary metrics;
- recent activity;
- real live event stream;
- pause display versus stop collection behavior.

Exit gate: no simulated activity; state reflects the actual collector.

## Phase 4 — Analytics and data portability

Deliver:
- top domains;
- activity trends;
- query-type distribution where supported;
- CSV/JSON import and export;
- retention and deletion.

Exit gate: aggregates reconcile with underlying records; import/export validation passes.

## Phase 5 — UX polish and hardening

Deliver:
- visual QA against the approved tokens and references (the tokens themselves were approved in Phase 0);
- dark/light themes;
- keyboard/accessibility improvements;
- diagnostics;
- error recovery;
- performance profiling;
- security review.

Exit gate: acceptance checklist passes.

## Phase 6 — Windows release

Deliver:
- production build;
- installer;
- clean-install test;
- upgrade/uninstall test;
- documentation;
- release notes;
- known limitations.

## Phase 7 — Linux feasibility and implementation

Begin only after Windows MVP is stable. Investigate resolver-specific collection per distribution. Reuse shared app layers but implement and test Linux-specific adapters separately.

## Phase 8 — Optional integrations

Evaluate Pi-hole, AdGuard Home and other resolver integrations. Each integration needs explicit setup, authentication handling, coverage notes and tests.

## Checkpoint cadence

Checkpoint after:
- feasibility;
- vertical slice;
- backend/database;
- collection;
- each major UI module;
- integration;
- security/performance;
- release packaging.

Critical failures block progression.
