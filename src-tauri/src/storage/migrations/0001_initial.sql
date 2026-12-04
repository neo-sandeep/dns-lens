-- 0001: initial schema (spec 09). Times are unix ms UTC.
CREATE TABLE sources (
  id            INTEGER PRIMARY KEY,
  kind          TEXT    NOT NULL UNIQUE,
  name          TEXT    NOT NULL,
  created_at    INTEGER NOT NULL,
  last_event_at INTEGER,
  bookmark      TEXT,
  coverage      TEXT    NOT NULL
);

CREATE TABLE import_batches (
  id               INTEGER PRIMARY KEY,
  filename_display TEXT    NOT NULL,
  format           TEXT    NOT NULL,
  imported_at      INTEGER NOT NULL,
  accepted         INTEGER NOT NULL,
  rejected         INTEGER NOT NULL,
  summary          TEXT
);

CREATE TABLE dns_events (
  id               INTEGER PRIMARY KEY,
  observed_at      INTEGER NOT NULL,
  domain           TEXT    NOT NULL,
  domain_original  TEXT,
  query_type       INTEGER,
  status_code      INTEGER,
  answers          TEXT,
  app              TEXT,
  source_id        INTEGER NOT NULL REFERENCES sources(id),
  source_record_id INTEGER,
  import_batch_id  INTEGER REFERENCES import_batches(id),
  UNIQUE (source_id, source_record_id)
);
CREATE INDEX ix_events_time        ON dns_events(observed_at);
CREATE INDEX ix_events_domain_time ON dns_events(domain, observed_at);

CREATE TABLE coverage_gaps (
  id        INTEGER PRIMARY KEY,
  source_id INTEGER NOT NULL REFERENCES sources(id),
  gap_start INTEGER NOT NULL,
  gap_end   INTEGER NOT NULL,
  reason    TEXT    NOT NULL
);

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
