# 09 — Data Model and Database

## 1. Storage principles

- SQLite local database.
- Schema migrations from the first persisted release.
- Parameterized queries.
- Indexed filtering and sorting.
- Transactional writes.
- Bounded query results.
- Configurable retention.
- No raw secrets in logs.

## 2. Candidate entities

### `dns_events`
Candidate columns:
- `id` — internal primary key;
- `domain` — normalized display/search domain;
- `domain_original` — original source value if useful;
- `query_type` — nullable;
- `observed_at_utc` — normalized timestamp;
- `source_timestamp` — original timestamp representation if needed;
- `source_id` — foreign key/reference;
- `source_kind` — local, resolver integration, import;
- `client_ip` — nullable;
- `resolver` — nullable;
- `response_status` — nullable;
- `raw_metadata_json` — optional, bounded and validated;
- `import_batch_id` — nullable.

Do not create columns that imply guaranteed availability. Keep source-specific data in controlled metadata only when justified.

**Approved initial schema (2026-11-28):** `src-tauri/src/storage/migrations/0001_initial.sql`.
- `observed_at` is unix milliseconds UTC and NOT NULL. Import rows without a valid timestamp are rejected with a reason.
- `answers` (≤ 1 KB, from `QueryResults`) and `source_record_id` (EventRecordID, unique per source) are added.
- `app` (nullable text) holds the requesting process image name, resolved at ingest from the event's ProcessID (Q13). NULL means it could not be resolved; never guess.
- A `coverage_gaps` table records periods that are known not to have been collected.
- `client_ip`, `resolver` and raw metadata are deferred until a source provides them.
- The schema actually built is `src-tauri/src/storage/migrations/`. Notable differences from the candidate lists below: `sources` has `kind` (unique), `bookmark`, `last_event_at` and `coverage`, with no `status` or `configuration_reference` (live status is in memory); `import_batches` uses `accepted`/`rejected`, and `summary` is unused (NULL).

### Import/export format — DNS Lens Format v1
CSV (UTF-8, header row) or JSON (array of objects) with the fields:
- `timestamp` — required; RFC 3339 with an offset.
- `domain` — required.
- `query_type` — optional; a number or mnemonic such as `AAAA`.
- `response_status` — optional; a number.
- `answers` — optional.

Unknown fields are ignored and reported. Export also writes `app` and `source` for reading; re-importing such a file ignores and reports those two columns (imported rows have no app). Provisional limits: 100 MB and 1,000,000 rows. CSV export prefixes any cell starting with `=`, `+`, `-`, `@`, tab or CR with `'` to prevent spreadsheet formula execution.

### `sources`
- `id`;
- `name`;
- `kind`;
- `configuration_reference` (never plaintext credentials);
- `created_at`;
- `last_seen_at`;
- `status`;
- `coverage_description`.

### `import_batches`
- `id`;
- `filename_display` (sanitized);
- `imported_at`;
- `accepted_count`;
- `rejected_count`;
- `format`;
- `summary`.

### `settings`
Store application preferences. Keep secrets out of ordinary settings storage.

## 3. Index strategy

Evaluate indexes for:
- observed timestamp;
- normalized domain;
- query type;
- source ID;
- combinations used by common filters.

Do not add every possible index blindly; measure write overhead and query plans.

## 4. Domain normalization

Define normalization rules carefully:
- trim surrounding whitespace;
- handle case-insensitive DNS names consistently;
- preserve original value where useful;
- handle trailing dot consistently;
- validate length and label syntax;
- do not silently transform malformed values into valid-looking domains;
- support internationalized domain names deliberately if included.

## 5. Timestamp handling

- Store normalized timestamps in UTC.
- Render in the user's local timezone.
- Preserve source timestamp/offset where required for auditability.
- Handle invalid or missing timestamps explicitly.
- Do not invent a timestamp for records that lack one; mark it as unknown or use import time only as separate metadata.

## 6. Import safety

- Limit file size and row count based on tested resource limits.
- Validate schema and encoding.
- Preview before import.
- Use transactions or batches with recoverable outcomes.
- Report rejected rows and reasons.
- Do not execute formulas, scripts or embedded content.
- Treat filenames and cell values as untrusted input.

## 7. Retention and deletion

- Retention must be configurable. Default: 30 days.
- Deletion must be explicit.
- Pruning must run in bounded batches.
- Explain whether deletion is logical or physical at the SQLite/file-system level.
- Consider database vacuuming only as an explicit maintenance operation or safe scheduled task.

## 8. Query patterns

Implement paginated queries for history. Dashboard aggregates must use SQL aggregation or bounded cached summaries, not transfer the entire event table to the frontend.

## 9. Migrations and recovery

- Version the schema.
- Test upgrades from previous schema versions.
- Back up or safely recover before destructive migration where feasible.
- Handle corrupt/unreadable database errors with clear guidance.
- Never silently recreate a database and discard existing history.
