# 07 — Application Architecture

## 1. Preferred stack

Subject to Phase 0 feasibility verification:
- Desktop shell: Tauri 2.
- Backend: Rust.
- Frontend: React + TypeScript + Vite.
- Styling: Tailwind CSS or a similarly lightweight token-driven approach.
- Persistence: SQLite.
- Tests: Rust unit/integration tests, frontend tests and end-to-end tests appropriate to the selected stack.

Do not add a state-management library or component library unless complexity justifies it.

## 2. Logical architecture

```mermaid
flowchart TD
    A[OS DNS source / configured resolver / imported file] --> B[Source adapter]
    B --> C[Validation and normalization]
    C --> D[Event service]
    D --> E[SQLite repository]
    D --> F[Event notification channel]
    E --> G[Query and analytics services]
    F --> H[Live UI updates]
    G --> I[Tauri commands]
    I --> J[React UI]
    H --> J
```

## 3. Layer responsibilities

### Source adapters
- interact with platform or configured DNS log sources;
- report source health and permissions;
- convert source-specific records into the internal event contract;
- never own UI state or database schema.

### Normalization
- validate fields;
- normalize domain representation carefully;
- preserve original values where useful;
- standardize timestamps;
- retain source provenance;
- reject malformed records with structured reasons.

### Event service
- coordinate ingestion;
- apply deduplication only where semantically safe;
- batch persistence;
- publish event notifications;
- expose source state.

### Persistence
- own SQLite connections and migrations;
- use parameterized queries;
- provide bounded, indexed reads;
- manage retention safely.

### Query and analytics services
- provide paginated history;
- execute aggregate queries;
- respect filters and time ranges;
- avoid loading the full database into memory.

### Tauri command boundary
- expose narrow, typed operations;
- validate inputs again at trust boundaries;
- return structured errors;
- avoid arbitrary command execution.

### Frontend
- render data and state;
- request data through typed commands;
- avoid direct database access;
- batch live updates;
- never invent records or source health.

## 4. Suggested module boundaries

Exact filenames may change after architecture approval, but keep equivalent boundaries:

```text
src-tauri/
  src/
    main.rs
    app/
    commands/
    sources/
      mod.rs
      windows/
      import/
      integrations/
    dns/
      event.rs
      normalize.rs
      validation.rs
    storage/
      mod.rs
      migrations/
      repository.rs
    services/
      monitoring.rs
      history.rs
      analytics.rs
      retention.rs
    diagnostics/
    errors/

src/
  app/
  components/
  features/
    overview/
    history/
    live-monitor/
    analytics/
    sources/
    settings/
  hooks/
  lib/
  styles/
  types/
```

## 5. Typed event contract

Define an internal DNS event model based only on fields supported by sources. Candidate fields:

- internal ID;
- domain name;
- query type;
- observed timestamp;
- source timestamp, if different;
- source ID;
- source kind;
- source device/interface, if known;
- client/source IP, if known;
- resolver IP/name, if known;
- response/status, if known;
- import batch ID, if imported;
- raw source metadata in a bounded, safe form.

Use optional values for unavailable fields. Do not fill missing fields with guesses.

## 6. Event delivery

Prefer event-driven delivery from source adapters. If a source only supports polling:
- document polling interval and latency;
- use bounded polling;
- back off on errors;
- avoid tight loops;
- expose stale-source status.

## 7. Concurrency

- Keep blocking OS calls and database work off the UI thread.
- Bound queues.
- Define backpressure behavior.
- Ensure shutdown closes resources.
- Avoid unbounded event accumulation.
- Make start/stop transitions idempotent.

## 8. Database access

- Use parameterized SQL.
- Keep transactions short.
- Add indexes based on query patterns.
- Use migrations.
- Never run expensive aggregate queries on every UI render.

## 9. Architecture verification

Before implementation, provide:
- component diagram;
- data-flow diagram;
- source adapter interface;
- event schema proposal;
- permission model;
- failure-mode analysis;
- rationale for each dependency;
- proof-of-feasibility plan for the selected Windows source.
