# 13 — Error Handling and Recovery

## 1. Principles

- Errors must be explicit, actionable and non-destructive.
- Do not convert errors into empty results.
- Do not show monitoring as healthy after a source failure.
- Preserve already collected data when possible.
- Avoid exposing secrets or unnecessary low-level details to end users.

## 2. Error categories

- configuration;
- permission;
- source unavailable;
- source interrupted;
- source timeout;
- malformed event;
- database read/write;
- migration;
- import validation;
- export;
- integration authentication;
- integration rate limit;
- storage capacity;
- internal unexpected error.

## 3. User-facing message pattern

Each error should provide:
1. what happened;
2. what it affects;
3. what the user can do next;
4. whether existing history is safe.

Example:

**DNS source unavailable**  
DNS Lens cannot currently read events from the configured Windows source. No new records are being received. Existing history remains stored. Check source configuration and permissions, then retry.

## 4. Recovery

- Retry transient failures with bounded exponential backoff.
- Avoid infinite retry loops. *0.1.0: the collector retries with backoff capped at 5 minutes and keeps retrying, with the retry state visible in the status bar and Sources; it never spins.*
- Expose retry state.
- Preserve source health timestamps.
- Ensure repeated failures do not flood logs or UI notifications.
- Do not automatically change system configuration to recover.

## 5. Data integrity

- Use transactions.
- Handle partial imports with clear summaries.
- Do not silently drop failed writes.
- If persistence fails, indicate that new events may not be saved.
- Do not report a successful export until the file has been written and closed successfully.

## 6. Diagnostics

Include source status, last successful event, recent error codes and app version. Exclude DNS record contents and secrets by default. *Sources → Diagnostics shows the app version, recent problems, rejection reasons and coverage gaps, and "Save diagnostics…" exports them without DNS records (FR-091).*

## 7. Fault-injection tests

Test permission loss, source disappearance, malformed events, database write failure, invalid configuration and integration timeout.
