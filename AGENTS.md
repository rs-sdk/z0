# AGENTS.md — Instructions for Coding Agents

## Mission

Help build z0: a Rust-powered, cross-platform, all-in-one toolchain for JavaScript, TypeScript, JSX, and Python. Optimize for correctness, compatibility, maintainability, security, and measured performance—in that order.

## Read before working

1. `CONTEXT.md`
2. `PRODUCT.md`
3. `ARCHITECTURE.md` and `TECH_STACK.md`
4. Relevant contract: `COMPATIBILITY.md`, `SECURITY.md`, or `PERFORMANCE.md`
5. `PLAN.md` and the task in `TODO.md`
6. Relevant ADRs under `docs/decisions/`

## Non-negotiable rules

- Inspect current code before proposing or editing it. Do not assume planned features exist.
- Work on one clearly scoped TODO/task at a time unless the user explicitly requests a broader change.
- Preserve Rust workspace boundaries; CLI presentation must not become core business logic.
- Keep JavaScript and Python packaging/runtime semantics separate where standards differ.
- Prefer Oxc/Rolldown/Lightning CSS/V8/CPython integrations over speculative rewrites, subject to validation.
- TypeScript transpilation is not type checking.
- Web API support is not Node.js support.
- Do not call RustPython production-ready without test evidence.
- Never claim 10–100× speedups without reproducible benchmark results.
- Do not silently downgrade security, integrity, permissions, or reproducibility to improve speed.
- Never commit secrets, registry tokens, private environment files, downloaded runtime binaries, or generated caches.
- Avoid broad refactors unrelated to the assigned task.

## Implementation workflow

1. Restate task scope and acceptance criteria in the PR/implementation summary.
2. Inspect relevant modules, manifests, tests, and existing conventions.
3. Identify affected interfaces and compatibility implications.
4. Write/adjust tests before or alongside implementation.
5. Implement the smallest coherent change.
6. Run focused tests, then `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` when applicable.
7. Update docs, ADRs, `TODO.md`, and `CONTEXT.md` if behavior or decisions changed.
8. Report exact commands, results, skipped tests, and remaining risks. Never fabricate test results.

## Rust quality

- Keep public APIs minimal and documented.
- Prefer explicit types and error contexts; avoid panics in library code.
- Avoid blocking I/O on async executor threads.
- Avoid unbounded concurrency and unbounded memory buffers.
- Use cancellation-safe operations where possible.
- Validate paths and archive entries before filesystem writes.
- Use atomic writes and integrity checks for cache/lockfile operations.
- Keep lock scope short; document lock ordering.
- Do not add dependencies without a reason, platform/license review, and version policy.

## Compatibility discipline

Every feature that affects runtime or package behavior needs a fixture and declared support tier. Record intentional deviations. Do not fake or silently approximate upstream behavior.

## Performance discipline

Benchmark before and after when a change is performance-motivated. Record environment, fixture, cache state, repetitions, correctness, wall time, CPU time, and memory. Avoid micro-optimizations without a profile or repeatable benchmark.

## Completion report format

- **Implemented:** concise summary.
- **Files:** major files changed.
- **Validation:** exact commands and outcomes.
- **Compatibility/security:** affected surfaces and test evidence.
- **Performance:** measurements or “not measured”.
- **Remaining work:** blockers and follow-up TODO IDs.
