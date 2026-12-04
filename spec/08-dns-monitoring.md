# 08 — DNS Monitoring and Collection

## 1. Purpose

Define what DNS Lens can collect, how collection works and how coverage limitations are communicated.

The selected collection method must be proven on the target operating-system version before the UI describes it as supported.

## 2. Source types

### Local operating-system source
Reads DNS-related events/logs exposed by the local operating system. The implementation must verify:
- availability on supported OS editions/versions;
- event fields;
- event latency;
- required permissions;
- retention/rotation behavior;
- whether queries from applications using encrypted/custom DNS are visible.

### Authorized packet-level source
Consider only if OS event logging is insufficient and a packet-level method is justified. Verify permissions, interface selection, encrypted DNS limitations, resource cost and packaging implications. Do not install drivers or privileged components silently.

### Imported log source
Accepts documented CSV/JSON records. Imported data must be labelled and must not be represented as live collection.

### Configured DNS resolver integration
May connect to a user-configured Pi-hole, AdGuard Home or other supported DNS logging endpoint. Requires explicit configuration and secure credential handling.

## 3. Windows-first feasibility

Investigate supported Windows DNS Client operational logs and other OS-supported event sources. Do not assume that every DNS query is logged or that logs expose all desired fields.

Test on the actual target Windows version:
- event availability;
- event enablement requirements;
- administrator versus standard-user access;
- event schema;
- timestamps;
- query names and types;
- event latency;
- behavior after restart;
- event log rotation;
- behavior under DoH, VPN and custom resolver conditions.

Any setup step that changes OS configuration must be explained and explicitly approved by the user.

## 4. Linux feasibility

For the later Linux target, investigate the resolver stack actually in use (for example systemd-resolved, NetworkManager-managed configuration, dnsmasq or another resolver). Do not assume a universal log source.

Document distro-specific behavior and permissions. Test on named distributions before claiming support.

## 5. Coverage limitations

DNS Lens must explain that:
- DNS cache hits may not generate a new external query or event.
- DoH and DoT can hide DNS payloads from passive network observation.
- VPNs may route DNS through a tunnel or remote resolver.
- Applications may use custom DNS libraries/resolvers.
- Local OS logs may expose only a subset of activity.
- A DNS query does not prove a website was opened or a page loaded.
- DNS does not normally expose full URLs, page paths, search terms or page contents.
- DNS data cannot reliably label Incognito versus ordinary browsing.
- A device's own collector does not automatically monitor other LAN devices.

## 6. Monitoring states

Define explicit states:
- `not_configured`
- `checking`
- `ready`
- `running`
- `stopped`
- `permission_required`
- `unavailable`
- `degraded`
- `error`
- `setup_required` — the source exists but needs a consented system change before it can deliver events (for example, the Windows DNS-Client log is disabled).

"Waiting for events" is UI copy for `running` with no event received yet, not a separate state. Use a typed state model. The UI must not infer `running` merely because the process exists.

## 7. Source adapter contract

Each adapter should expose equivalent operations:
- inspect availability;
- request/validate configuration;
- start or attach;
- stop/detach where applicable;
- deliver normalized events;
- expose health;
- report last successful event;
- provide coverage description;
- return structured errors.

A source that cannot be stopped because it is an OS-owned logging facility should explain the difference between enabling/disabling collection and starting/stopping the viewer.

## 8. Deduplication

Do not deduplicate solely by domain and timestamp bucket. Repeated queries can be legitimate. Define a source-specific event identity or preserve repeated events. If approximate deduplication is used for imports, make it explicit and user-configurable.

## 9. Live view versus collection

Pausing the live UI must not stop collection unless the user explicitly selects Stop Monitoring. If collection continues while the UI is paused, events must still persist.

## 10. Validation plan

Before claiming local DNS monitoring is implemented, demonstrate:
1. a known test DNS lookup;
2. its appearance in the selected source;
3. ingestion by DNS Lens;
4. persistence in SQLite;
5. display in history;
6. accurate source/timestamp fields;
7. graceful behavior when permissions are removed or source becomes unavailable.

Record test environment and limitations.

## 11. Selected Windows source — verified facts (ADR-0003)

Source: `Microsoft-Windows-DNS-Client/Operational`, read with `EvtSubscribe` (pull mode) and a stored bookmark. Results from Phase 0b on Windows 11 build 26300 as a standard user (see also ADR-0003):

- The log is **disabled by default**. Enabling it requires administrator rights once and persists. It is 1 MB and circular by default.
- Standard users can read and subscribe once it is enabled.
- **Record definition:** one DNS Lens record = one event 3008 (query completed): `QueryName`, `QueryType`, `QueryStatus`, `QueryResults`, plus the header `TimeCreated`, `ProcessID` and `EventRecordID`. Repeated queries are kept; identity = (source, EventRecordID).
- Cache-served requests are logged as 3008 (no network event 3020), so this source sees application requests, not just network queries.
- The 3006/3008 header `ProcessID` is the requesting application.
- Delivery latency is ≤ ~1 s.
- ~20 log records per uncached lookup → the default 1 MB log holds ~70 lookups. Backfill after downtime is minimal.

Coverage statements for this source (replace the generic wording in §5 when shown in the UI):
- Lookups made through Windows' DNS Client are visible, including cache hits and Windows-level DNS-over-HTTPS.
- **Chrome and Edge resolve page hostnames with their own built-in DNS client by default; those lookups are not visible** (verified). Browsers' own "Secure DNS" (DoH) is also not visible.
- Apps that use their own resolver or DoH, and VPN clients with their own DNS stack, may not be visible.
- Events written while DNS Lens is not running survive only until the log wraps.
