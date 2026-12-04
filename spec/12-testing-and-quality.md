# 12 — Testing and Quality Strategy

## 1. Testing principle

Test behavior and evidence, not just compilation. Tests must cover real source behavior where possible and controlled fixtures where real OS integration is impractical.

Fixtures must be clearly identified as test data and must never leak into production activity.

## 2. Rust/backend tests

Test:
- domain validation and normalization;
- timestamp conversion;
- event schema validation;
- source state transitions;
- error mapping;
- repository CRUD;
- migrations;
- filters and pagination;
- aggregate queries;
- retention;
- import parsing;
- export serialization;
- shutdown and resource cleanup.

## 3. Frontend tests

Test:
- navigation;
- loading, empty, populated and error states;
- filters and search;
- pagination;
- record details;
- source status labels;
- settings persistence;
- confirmation dialogs;
- keyboard accessibility;
- theme switching.

## 4. Integration tests

Verify:
- source adapter → normalizer;
- normalizer → database;
- database → history query;
- event notification → live UI;
- import → persistence → history;
- filters → export;
- source failure → diagnostics and UI state.

## 5. End-to-end tests

At minimum:
- clean launch;
- first-run state;
- source unavailable state;
- supported collection flow;
- history search;
- export;
- retention/deletion;
- app restart with persisted history.

## 6. Real DNS smoke test

On a controlled test machine:
1. record source status;
2. perform a known DNS lookup using a documented test command;
3. verify the event in the OS/source log;
4. verify ingestion by DNS Lens;
5. verify database persistence;
6. verify UI display and timestamp;
7. document if the test query is not captured and why.

Do not make a successful test depend on a public domain remaining available. Use a stable controlled test name or a known test environment.

## 7. Negative tests

- missing permission;
- source disabled/unavailable;
- malformed event;
- invalid import;
- oversized import;
- unreadable database;
- full disk/write failure where testable;
- resolver integration timeout;
- unexpected shutdown;
- empty history;
- very large history.

## 8. Static checks

Run available:
- formatter;
- linter;
- TypeScript type check;
- Rust check/build;
- unit tests;
- integration tests;
- frontend production build;
- dependency/security audit where appropriate.

## 9. Visual QA

Capture screenshots for:
- first-run;
- overview empty;
- overview populated;
- history populated;
- live active;
- source unavailable;
- analytics;
- settings;
- dark and light themes;
- narrow and normal window sizes.

Compare against user-provided references and approved design tokens.

## 10. Test reporting

Every milestone report must list exact commands, results, failures and untested areas. Do not use vague claims such as "everything works".
