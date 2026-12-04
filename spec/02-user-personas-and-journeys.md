# 02 — User Personas and Journeys

## 1. Persona: everyday desktop user

**Goal:** Understand which domains their own computer is requesting without learning command-line tools.

Needs:
- simple setup;
- clear monitoring status;
- readable domain list;
- understandable explanations;
- safe defaults.

Avoid exposing protocol jargon without explanation.

## 2. Persona: student or developer

**Goal:** Learn how DNS works and inspect query metadata.

Needs:
- query type and timestamps when available;
- source and resolver metadata;
- filtering and export;
- transparent collection limitations.

Provide optional technical detail without overwhelming the overview.

## 3. Persona: privacy-conscious user

**Goal:** Inspect DNS activity while keeping the data local.

Needs:
- clear local storage behavior;
- no silent uploads;
- retention controls;
- delete/export controls;
- clear permissions and diagnostics.

Do not imply that DNS Lens provides anonymity or complete surveillance visibility.

## 4. First-run journey

1. User launches DNS Lens.
2. Welcome screen explains the purpose and limitations in plain language.
3. User sees the selected platform and proposed collection source.
4. App checks source availability and permissions without changing system settings.
5. If setup is required, app explains exactly what is needed and why.
6. User explicitly chooses to enable the supported source.
7. App reports verified status.
8. User sees an empty state until real records arrive.
9. First record appears with provenance and timestamp.

Success condition: the user understands whether the application is actually collecting records.

## 5. Monitoring journey

1. User opens Overview or Live Monitor.
2. Current source status is visible.
3. New events appear only after the source delivers them.
4. User can pause the visual stream without silently stopping collection, if supported.
5. User can stop collection where the source design supports it.
6. Errors are visible and actionable.
7. Collected records persist according to retention settings.

## 6. History investigation journey

1. User opens DNS History.
2. User searches for a domain or filters by time/type/source.
3. Results update efficiently.
4. User opens a record detail view.
5. App displays available fields and marks unavailable fields as unavailable rather than guessing.
6. User can export the filtered results.

## 7. Import journey

1. User chooses Import.
2. App displays supported formats and expected columns.
3. User selects a file.
4. App validates it and previews a sample.
5. App reports invalid rows and import assumptions.
6. User confirms.
7. Imported records are marked as imported and retain original timestamps where valid.
8. Import summary reports accepted, skipped and rejected rows.

## 8. Troubleshooting journey

1. Monitoring status changes to unavailable or degraded.
2. App explains the observed error in plain language.
3. Diagnostics show source, last successful event and permission state.
4. User receives safe, reversible remediation steps.
5. App does not silently elevate privileges or alter DNS/network settings.

## 9. UX language

Prefer:
- "No DNS events received yet"
- "Source unavailable"
- "Permission required"
- "Last event received 4 minutes ago"
- "Some DNS traffic may not be visible through this source"

Avoid:
- "No websites visited"
- "Incognito detected"
- "All browsing captured"
- "Device fully monitored"
