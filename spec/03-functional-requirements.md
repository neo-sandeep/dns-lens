# 03 — Functional Requirements

Requirement IDs are stable references for implementation and tests.

## 1. Application shell

- FR-001: The app shall launch into a usable desktop window.
- FR-002: Primary navigation shall expose Overview, DNS History, Live Monitor, Analytics, Sources and Settings.
- FR-003: The current source/collection state shall be visible globally or within one consistent status location.
- FR-004: Navigation shall preserve user context where practical.
- FR-005: The app shall support dark and light themes.

## 2. Source management

- FR-010: The app shall identify the active source and its type.
- FR-011: The app shall report source availability and permission status.
- FR-012: The app shall expose the last successful event time when known.
- FR-013: The app shall distinguish the source states defined in `08-dns-monitoring.md` §6. "Waiting for events" is shown when the state is `running` and no event has been received yet.
- FR-014: The app shall explain source coverage limitations.
- FR-015: The app shall not imply that local monitoring covers other LAN devices.

## 3. Event ingestion

- FR-020: Events shall enter through a source adapter.
- FR-021: Each event shall be validated before persistence.
- FR-022: Invalid events shall be rejected or quarantined with a reason; they shall not crash the app. *Imports list a reason per rejected row; for live Windows events the count is shown and the last 10 reasons are listed in Sources → Diagnostics.*
- FR-023: The system shall preserve original source fields where useful.
- FR-024: The system shall normalize timestamps to a consistent internal representation while retaining source timestamp/provenance as needed.
- FR-025: The system shall avoid unsafe assumptions when optional fields are absent.
- FR-026: Duplicate handling shall be documented and must not incorrectly discard legitimate repeated queries.

## 4. Dashboard

- FR-030: Total record count shall be calculated from the selected scope and clearly defined filters.
- FR-031: Unique domain count shall use a documented normalization rule. MVP rule: distinct normalized FQDN (09 §4), plus a registrable-domain (eTLD+1, "Site") grouping from a bundled Public Suffix List (Q14).
- FR-032: Recent activity shall show actual stored records.
- FR-033: Top domains shall be calculated from actual records.
- FR-034: Activity charts shall show the selected time range and aggregation.
- FR-035: Empty, loading and error states shall be distinct.
- FR-036: Dashboard refresh shall not cause full-database reads on every update. *0.1.0: live updates re-query the chosen range at most every 10 s (one indexed range scan; "All" scans every stored row). Precomputed summaries are deferred until long retention needs them.*

## 5. DNS history

- FR-040: Users shall search by domain.
- FR-041: Users shall filter by time range, query type and source where available. *0.1.0: the time filter is a recent period (last hour, day, …), not an arbitrary start–end range. The Source filter appears once more than one source exists.*
- FR-042: Users shall sort by timestamp and supported columns.
- FR-043: Results shall be paginated or virtualized.
- FR-044: Users shall inspect record details.
- FR-045: Record detail shall show field provenance or availability where relevant.
- FR-046: Users shall clear history only after explicit confirmation.

## 6. Live monitor

- FR-050: Live view shall receive events from the real source pipeline.
- FR-051: The UI shall never synthesize events to make the feed appear active.
- FR-052: Pausing the display shall be distinct from stopping collection.
- FR-053: If collection stops or fails, the state shall update and explain why.
- FR-054: The interface shall batch updates to avoid excessive rendering.
- FR-055: The user shall be able to navigate away without losing already persisted records.

## 7. Analytics

- FR-060: Show most frequently observed domains.
- FR-061: Show activity over time.
- FR-062: Show query-type distribution when query type exists.
- FR-063: Show source/device distribution only when attribution data exists.
- FR-064: Analytics shall disclose the selected time range and dataset scope.
- FR-065: Empty or incomplete data shall not be presented as a definitive network-wide view.

## 8. Import/export

- FR-070: Support documented CSV import.
- FR-071: Support documented JSON import.
- FR-072: Validate file size, encoding, schema and row values.
- FR-073: Provide preview and import summary before/after confirmation.
- FR-074: Mark imported records with source type and import metadata.
- FR-075: Support CSV and JSON export.
- FR-076: Export shall respect active filters when the user chooses filtered export.
- FR-077: Export failures shall be reported without data loss.

## 9. Settings and retention

- FR-080: Users shall configure retention duration or disable automatic pruning.
- FR-081: Users shall see approximate storage usage where feasible.
- FR-082: Users shall choose theme. *Settings → Appearance: Same as Windows (default), Light or Dark.*
- FR-083: Users shall access diagnostics.
- FR-084: Users shall delete stored records.
- FR-085: Settings shall persist across restarts.
- FR-086: No setting shall silently transmit DNS records externally.

## 10. Diagnostics

- FR-090: Show source name, status, last event, permission status and recent errors.
- FR-091: Allow users to export diagnostic logs without DNS history by default. *Sources → Diagnostics → "Save diagnostics…" writes a JSON file: app version, OS, collector status, recent problems, rejection reasons and coverage-gap times. It never contains DNS records, domain or app names.*
- FR-092: Warn before including sensitive record data in a diagnostic bundle. *Met by design: the bundle has no option to include record data, and the page states what it contains.*
- FR-093: Diagnostic messages shall be actionable and avoid exposing secrets.

## 11. Accessibility and usability

- FR-100: All interactive controls shall have accessible names.
- FR-101: Keyboard navigation shall work for primary flows.
- FR-102: Status shall not rely on color alone.
- FR-103: Text and controls shall maintain readable contrast.
- FR-104: Tooltips or help text shall explain technical terms.
