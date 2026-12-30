# Security Policy

If you discover a security vulnerability in Uchat, please **do not** open a
public issue with exploit details or credentials. Use GitHub Security
Advisories / private vulnerability reporting for this repository instead.

Please include:

- affected version or commit;
- affected component (server, admin proxy/panel, Rust client, Flutter app);
- reproduction steps or a minimal proof of concept;
- whether real secrets, sessions, or user data may have been exposed.

## Operational reminders

- Never commit `config.toml`, `.env`, database URLs, push provider secrets,
  session tokens, or private keys. Use `config.toml.example` placeholders.
- Logs captured by `uchat_logging` are redacted for common secret patterns, but
  review snippets before sharing them publicly.
- Rotate any credential that may have appeared in a log, issue, screenshot, or
  commit.
