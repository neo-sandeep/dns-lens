# ADR-0002 — SQLite (rusqlite, bundled) for local storage

- Status: accepted (2026-11-28)
- Related: spec 09, review §6.4–6.5

## Context
Local-first, transactional storage of potentially millions of DNS events, with indexed filtering, aggregation and migrations.

## Decision
SQLite through `rusqlite` with the `bundled` feature, in WAL mode, stored at `%LOCALAPPDATA%\DNSLens\`. A single writer thread does batched transactions (≤ 250 ms or 500 rows). Migrations are versioned via `PRAGMA user_version`. The initial schema is in review §6.4.

## Alternatives considered
- `sqlx`: async + compile-time checks add a runtime and build complexity we don't need.
- Embedded key-value stores (sled, redb): no SQL aggregation; analytics would need hand-written indexes.

## Consequences
- No system SQLite dependency; small binary cost.
- Deletion is logical until `VACUUM` (an explicit user action) — documented per spec 10 §7.
