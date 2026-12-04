# 04 — Non-Functional Requirements

## Reliability
- The application must not crash because a DNS event is malformed or a source becomes unavailable.
- Database writes must be transactional where appropriate.
- A restart must not silently erase history.
- Interrupted collection must be detectable.
- Failures must be visible and diagnosable.

## Performance
- The app should remain responsive with a large local history.
- Use indexed queries, pagination/virtualization and bounded event queues.
- Avoid busy polling.
- Batch UI updates.
- Define measurable performance targets after baseline profiling on the target machine.

## Privacy
- Local storage by default.
- No mandatory account.
- No default telemetry.
- No DNS-history upload.
- Clear retention and deletion controls.

## Security
- Least privilege.
- Strict input validation.
- Safe file handling.
- No arbitrary shell command construction from user-controlled data.
- Protect credentials for optional integrations using OS-supported secure storage where available.

## Maintainability
- Clear source-adapter boundary.
- Typed frontend/backend interfaces.
- Modular components and services.
- Automated tests.
- Documented schema migrations.
- No hidden cross-module coupling.

## Usability
- First-run setup must explain required permissions.
- Users must understand active versus unavailable monitoring.
- Technical terms must have concise explanations.
- Empty states must explain the next useful action.

## Compatibility
- Windows is the first supported target.
- Linux is a planned target requiring separate validation.
- Do not claim cross-platform support based only on a successful compile.

## Observability
- Structured application logs.
- No sensitive DNS history in logs by default.
- Diagnostics should identify source failures without exposing secrets.
