# Contributing to z0

## Before opening a change

- Read `AGENTS.md`, `CONTEXT.md`, and the relevant specifications.
- Link the work to a TODO ID or explain why a new task is needed.
- Keep PRs focused and include tests for behavior changes.

## Local validation

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

## Pull request checklist

- [ ] Scope and acceptance criteria are clear.
- [ ] Tests cover success, failure, and relevant edge cases.
- [ ] Compatibility documentation is updated if behavior changes.
- [ ] Security implications are reviewed for filesystem, network, scripts, and secrets.
- [ ] Performance claims include reproducible evidence.
- [ ] `TODO.md` and `CONTEXT.md` are synchronized.
- [ ] No generated cache, binaries, secrets, or unrelated formatting changes are included.

## Commit guidance

Use focused, imperative commit messages, for example:

- `feat(cli): add config discovery`
- `feat(cache): add content-addressed blob store`
- `test(compat): add package exports fixtures`
- `docs(architecture): record runtime embedding decision`

## Design decisions

For changes to public CLI/config/lockfile/runtime behavior, create or update an ADR under `docs/decisions/`. Include context, decision, alternatives, consequences, and validation required.
