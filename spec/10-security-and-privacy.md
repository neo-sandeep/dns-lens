# 10 — Security and Privacy

## 1. Privacy posture

DNS history can reveal sensitive interests and behavior. Treat it as sensitive local data.

Defaults:
- local-only storage;
- no account requirement;
- no cloud sync;
- no analytics telemetry;
- no DNS-history upload;
- no external network request except explicitly configured integrations or user-initiated update checks, if later approved.

## 2. Consent and system changes

- Explain required permissions before requesting them.
- Never silently elevate privileges.
- Never silently enable OS logging.
- Never alter DNS servers, proxy settings, firewall rules or VPN configuration.
- Never install a driver or background service without explicit user approval and documented need.
- Provide a safe uninstall/disable path for any optional helper.

## 3. Secrets

- Do not store integration passwords or API tokens in plaintext settings.
- Use OS credential storage where feasible.
- Redact secrets from logs and diagnostics.
- Do not include credentials in exported diagnostic bundles.

## 4. Input boundaries

Treat as untrusted:
- imported files;
- domain strings;
- source metadata;
- resolver responses;
- configuration values;
- file names;
- external integration responses.

Validate types, lengths, formats and paths. Use parameterized SQL. Prevent path traversal and command injection.

Exports are an output boundary: CSV export must neutralize spreadsheet formulas (09 §2, Format v1).

## 5. Tauri security

- Use a restrictive capability/permission model.
- Expose only required commands.
- Avoid broad filesystem and shell permissions.
- Validate command arguments in Rust.
- Keep frontend content local and controlled.
- Follow current Tauri security guidance for the selected version.

## 6. Logging

- Do not log full DNS history by default.
- Logs should contain operational diagnostics, source state and error codes.
- Redact tokens, credentials and sensitive configuration.
- Let users review diagnostic contents before export. *(The page lists exactly what the file holds, and it never holds DNS records.)*

## 7. Data lifecycle

Explain:
- where the database is stored;
- how long records are retained;
- how to export;
- how to delete;
- what deletion does and does not guarantee at the file-system level.

## 8. Threat model baseline

Consider:
- malicious or malformed import files;
- corrupted database;
- compromised optional resolver credentials;
- untrusted source metadata;
- local access by another OS user;
- unsafe deep links or external URLs;
- accidental exposure through logs or screenshots.

## 9. Release review

Before release, review dependencies, permissions, update behavior, file access, credential storage and data transmission. Document known risks and mitigations.
