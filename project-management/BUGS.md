# DNS Lens — Bug and Risk Register

Use this file for confirmed bugs and material risks. Do not record guesses as confirmed defects.

## Open bugs

_No confirmed open bugs are recorded here. Known limitations of 0.1.0 are listed in `CHANGELOG.md`._

## Risk register

| ID | Risk | Likelihood | Impact | Mitigation | Status |
|---|---|---:|---:|---|---|
| R-001 | Windows source may not expose all expected DNS queries | Medium | High | Prove source coverage before UI claims | Open |
| R-002 | DoH/DoT, VPNs and custom resolvers create visibility gaps | High | Medium | Explain limitations and test representative cases | Open |
| R-003 | OS logging may require configuration or elevated permission | Medium | High | Prefer read-only access; document and obtain approval | Open |
| R-004 | Live event bursts may affect UI responsiveness | Medium | Medium | Bounded queues and batched updates | Open |
| R-005 | DNS history is sensitive local data | Medium | High | Local-first defaults, retention and deletion controls | Open |
| R-006 | 1 MB circular DNS-Client log holds ~70 uncached lookups; events written while the app is closed are lost quickly (F-7, verified) | High | High | Live collection, visible coverage gaps, consented log-size increase (Q11), optional tray mode (Q12) | Open |
| R-007 | DNS-Client event schema is not formally documented by Microsoft and may change between builds | Medium | High | Tolerate missing fields; re-verify on GA builds (F-9) | Open |
| R-008 | Dev machine runs preview build 26300; behaviour may differ on GA Windows 11 | Medium | Medium | Test on a GA build before declaring support | Open |
| R-009 | Chrome/Edge built-in DNS client bypasses the OS log — page lookups invisible by default (F-4, verified) | High | High | Explicit coverage text; optional consented browser policy (Q10) | Open |
| R-010 | PIDs are reused; process names must be resolved at ingest time or attribution is wrong | Medium | Medium | Resolve at ingest, store "unknown" on failure (Q13) | Open |
