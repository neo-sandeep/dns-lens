# Contributing to DNS Lens

## Ground rules

- DNS Lens must show only real, collected or imported records. Do not add mock or seeded data to production code.
- Never imply that DNS records reveal full URLs, page content, search terms or Incognito status, or that DNS Lens sees other devices.
- Keep data local. Do not add network calls, uploads or telemetry.
- Do not elevate privileges silently. Every system change needs the user's explicit consent and a way to undo it.
- Avoid new dependencies unless they are clearly needed.

## Before you change code

Read the specification for the area you are changing in [`spec/`](spec/), and the decisions in [`project-management/DECISIONS.md`](project-management/DECISIONS.md) and [`docs/adr/`](docs/adr/). If a change alters data meaning, update [`spec/09-data-and-database.md`](spec/09-data-and-database.md). Record significant architectural decisions as a new ADR.

## Checks

Run these before submitting a change:

```
npm ci
npm run typecheck
npm test
npm run build
cd src-tauri && cargo test
```

Add tests for bug fixes and new behavior. Update [`CHANGELOG.md`](CHANGELOG.md) for user-visible changes.

## Change categories

Use one of these prefixes in commit messages and pull request titles: `feat`, `fix`, `docs`, `refactor`, `test`, `perf`, `security`.

## Review checklist

- Does the change match the specification?
- Is collected data real and accurately labelled?
- Are permission failures and unavailable sources handled?
- Does the change keep data local?
- Are empty, loading, success and error states covered?
- Are large histories handled efficiently?
- Are tests and documentation updated?
