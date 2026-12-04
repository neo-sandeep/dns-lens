# 01 — Product Requirements

## 1. Product scope

Deliver a desktop application that collects DNS activity from a verified supported source on the local computer, stores it locally, and provides a useful interface for browsing and analyzing those records.

Importing logs is a separate supported path. Network-wide collection is a later, explicitly configured integration path.

## 2. Release scope

### MVP — required
- Windows desktop shell.
- First verified Windows DNS data source.
- Clear setup and permission explanation.
- Local SQLite persistence.
- Overview dashboard based on real records.
- Searchable DNS history.
- Start/stop or source-status controls appropriate to the selected collection method.
- Import of a documented CSV/JSON format.
- Export of filtered records.
- Basic analytics.
- Dark and light themes.
- Diagnostics and understandable error states.
- Automated tests and installable build.

### Later release candidates
- Linux collector.
- Optional Pi-hole integration.
- Optional AdGuard Home integration.
- Multi-source management.
- More advanced analytics and configurable alerts.

### Explicitly out of scope for MVP
- Browser extension or browser-history extraction.
- Complete URL capture.
- Incognito-session detection.
- Packet payload inspection.
- Covert monitoring of other users/devices.
- Mandatory cloud account or cloud sync.
- Automatic DNS setting changes.
- Installing kernel drivers or privileged services without explicit design, justification and consent.

## 3. Core product modules

1. Overview
2. DNS History
3. Live Monitor
4. Analytics
5. Sources / Devices
6. Settings
7. Diagnostics

The navigation label "Devices" must not imply network-wide visibility unless device-aware records are available. **Decided (2026-11-28):** the MVP label is "Sources". Diagnostics is a tab within Sources, linked from Settings and the global status bar; it is not a separate navigation item (FR-002 lists the six nav items).

## 4. Functional expectations

- All displayed metrics derive from stored records or explicit source status.
- All records retain provenance.
- Users can identify whether data is live-collected or imported.
- Users can search, filter, sort and export records.
- Users can configure retention and delete history.
- Monitoring failure must not be represented as zero activity.
- The app must distinguish "no events observed" from "collector unavailable".

## 5. Data-source strategy

The product must support a source abstraction so the UI and storage layers do not depend on one OS-specific collection mechanism.

A source reports:
- source identity and type;
- availability;
- permission status;
- collection state;
- last successful event time;
- source-specific coverage notes;
- normalized events;
- structured errors.

Do not claim that a source exposes fields it does not provide.

## 6. User experience requirements

A first-time user should be able to:
1. understand what DNS Lens can and cannot see;
2. see which source is configured;
3. complete any required setup with clear guidance;
4. verify whether records are arriving;
5. open the history and inspect a record.

## 7. Product constraints

- Local-first.
- No mandatory account.
- No default cloud transmission.
- No fake data in release builds.
- Minimal background work.
- Explicit permissions.
- Cross-platform behavior must be verified separately.

## 8. Open questions to resolve during feasibility review

- Which Windows DNS event/log source gives the best practical coverage on supported Windows versions?
- Does the chosen source provide query names, timestamps, query types and response information?
- What permissions are needed to read it?
- Is event delivery sufficiently timely for a live view?
- What gaps result from caching, DoH/DoT, VPNs and custom resolvers?
- Which import formats should be supported first?
- Is a privileged helper necessary? Prefer not, unless evidence shows it is required and the user approves the design.
