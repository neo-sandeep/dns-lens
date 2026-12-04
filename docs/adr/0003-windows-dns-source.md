# ADR-0003 — Windows DNS source: DNS-Client/Operational log via EvtSubscribe

- Status: accepted (2026-11-28); coverage mitigations pending (Q10–Q12)
- Related: spec 08, spec 10 §2, review §6.1 and §11

## Context
DNS Lens needs real local DNS activity without drivers, services, DNS-setting changes or a permanent admin requirement.

## Decision
Read `Microsoft-Windows-DNS-Client/Operational` with `EvtSubscribe` in pull mode (signal event + `EvtNext`), filtered to event ID 3008 (query completed). Persist a bookmark (EventRecordID) to resume and backfill. Enabling the log (disabled by default) is a one-time, user-initiated admin step: a UAC prompt for `wevtutil sl Microsoft-Windows-DNS-Client/Operational /e:true`, with a manual alternative and a disable path.

## Alternatives considered
Real-time ETW session (admin or Performance Log Users on every run); Npcap packet capture (driver, licence, blind to DoH); DNS cache polling (snapshot, undocumented); local DNS proxy (changes DNS settings — forbidden). See review §6.1.

## Evidence (Phase 0b, Windows 11 build 26300, standard user)
- F-1: a standard user can read and subscribe.
- F-2: delivery latency is 43–1,012 ms.
- F-3: cache-served requests are logged (3008), not only network queries.
- F-5: the 3006/3008 header ProcessID is the calling application.
- F-4: **Chrome/Edge page lookups are not logged by default** (Chromium's built-in DNS client); they become visible with the built-in client disabled.
- F-7: ~683 B/record, ~20 records per uncached lookup → the 1 MB default log holds ~70 lookups.

## Consequences
- Coverage text must state the browser gap explicitly; mitigation is decided in Q10.
- Collection is effectively live-only unless the log is enlarged (Q11) or background mode is added (Q12).
- The Event schema is not formally documented by Microsoft; the adapter tolerates missing fields, and support must be re-verified on GA builds (F-9).
