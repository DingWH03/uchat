## Summary

Describe the change and why it is needed. Link related issues (for example
`Closes #123`).

## Type of change

- [ ] Bug fix
- [ ] Feature / enhancement
- [ ] Refactor / performance
- [ ] Documentation / tooling
- [ ] Security hardening (describe impact; never include secrets)

## Testing

List commands/tests run and platforms verified. If a platform could not be
tested locally, say so explicitly.

- [ ] Rust checks (`cargo fmt --all -- --check`, clippy, tests)
- [ ] Flutter checks (`flutter analyze`, `flutter test`)
- [ ] Database migration / API docs / scripts checks when relevant
- [ ] Not applicable (explain why)

## Checklist

- [ ] I read `CONTRIBUTING.md`.
- [ ] I did not commit real config, tokens, passwords, or secrets.
- [ ] Generated files (`frb_generated.*`, `lib/src/rust/**`, `.sqlx/**`) were
      regenerated instead of hand-edited.
- [ ] Docs/CHANGELOG/architecture notes updated when behavior or interfaces changed.
- [ ] Tests avoid real network/DB dependencies by default (live E2E stays env-gated).
