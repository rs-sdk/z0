# CONTEXT.md — Current Project Context

Last updated: 2026-11-29
Project: `z0`
Status: Phase 0 complete (Z0-001–Z0-009); P1 in progress — Z0-010–Z0-016 done; Z0-017+ pending

## 1. What z0 is

z0 is a Rust-powered all-in-one developer toolchain intended to support JavaScript, TypeScript, JSX, and Python project workflows through one CLI. It combines package management, runtimes, compilation, bundling, testing, task orchestration, caching, and standalone packaging.

## 2. Current repository state

- Workspace crates: `z0-core` (errors, diagnostics, JSON output, redaction), `z0-config` (layered `z0.toml` discovery/validation — v1 schema per ADR-0004), `z0-workspace` (`package.json`/`pyproject.toml` root discovery + npm workspaces expansion), `z0-compat` (compat fixture harness — fixtures report `unsupported` until runtimes exist), `z0-bench` (benchmark harness — cold/warm modes, repetitions, correctness checks, JSON results per `docs/BENCH.md`), `z0-net` (registry HTTP transport — reqwest+rustls, retry/backoff, proxy, credential-safe errors per `docs/NET.md`), `z0-cache` (content-addressed blob store — sha256/384/512 digests incl. SRI form, verified atomic writes, cross-process per-key file locks per `docs/CACHE.md`), `z0-archive` (safe tar/zip extraction — traversal/symlink/hardlink/type guards per `docs/ARCHIVE.md`), `z0-npm` (npm packuments + semver ranges + spec resolution per `docs/NPM.md`), `z0-python` (PEP 440/508 via pep440_rs/pep508_rs, wheel tags, PyPI JSON model per `docs/PYTHON.md`), `z0-lockfile` (`z0.lock` envelope — schema_version gating, deterministic TOML, migration machinery, atomic writes per `docs/LOCKFILE.md`/ADR-0006), `z0-cli`.
- CLI: `help`, `version`, and `doctor` implemented with the documented contract in `docs/CLI.md` — global flags (`--json`, `--help`/`-h`, `--version`/`-V`), stable exit codes via `z0_core::error::ErrorCode`, versioned JSON envelopes via `z0_core::output`, structured diagnostics/tracing via `z0_core::diagnostics` (human + JSON rendering, secrets redacted via `z0_core::redact`). `doctor` reports discovered config layers and project/workspace discovery (`project_root`, `workspace_members`, `project_error`).
- Architecture/product documentation and ADRs are present.
- Agent instructions, skills, agents, and prompts are present.
- CI baseline runs fmt, clippy, tests, and build on Linux/macOS/Windows (stable) plus an MSRV 1.85.0 test+build job.
- Resolver prototypes exist (`z0-npm`: npm semver/packuments; `z0-python`: PEP 440/508 + wheel tags + PyPI model — both direct-deps/metadata only). `z0-lockfile` defines the `z0.lock` format but nothing writes it yet — resolver→lockfile wiring is pending. No runtime engine, compiler, bundler, Python manager, JS runtime, or standalone packager has been implemented yet.
- Benchmark harness exists (`z0-bench`, `fixtures/bench/`); only smoke fixtures measured so far — no real workload baselines yet.
- No compatibility claims should be inferred from the planned architecture.

## 3. Decisions already made

| Topic | Current decision | Status |
|---|---|---|
| Product name | `z0` | Confirmed by project owner |
| Primary implementation language | Rust | Product direction |
| Interface | One cross-platform `z0` CLI | Product direction |
| JS engine | V8 via `v8`/`rusty_v8` or `deno_core` — decided by Phase 1 spike (ADR-0005) | Audited; spike pending |
| JS/TS parser and transformer | Oxc | Audited (ADR-0005); MSRV 1.96–1.98 forces adapter-crate MSRV raise |
| JS bundler | Rolldown | Audited (ADR-0005); Rust crate is non-semver → adapter spike gate |
| CSS processing | Lightning CSS | Audited (ADR-0005); MPL-2.0 license, pre-1.0 alpha |
| Production Python runtime | Managed CPython + PyO3 | Proposed |
| Alternative Python runtime | RustPython, experimental only until parity proven | Proposed |
| Package ecosystem | npm-compatible and PyPI-compatible | Product requirement |
| Manifest strategy | Keep `package.json` and `pyproject.toml` first-class | Product requirement |
| Cache | Shared content-addressed storage | Product requirement |
| Lockfile | Single `z0.lock` TOML, per-ecosystem sections, versioned + migrated (ADR-0006) | Decided |
| OS targets | macOS, Linux, Windows | Target platforms |
| Architecture targets | x86_64 and ARM64, gated by dependency support | Target architectures |

## 4. Compatibility rules

- Do not claim that Web APIs imply Node.js compatibility.
- Do not claim that TypeScript transpilation performs semantic type checking.
- Do not claim that a Rust-written interpreter is automatically faster than CPython for all workloads.
- Do not claim that packaging Python creates native machine code from Python source.
- Preserve npm and Python packaging semantics independently.
- Treat Node-API as the preferred native-addon compatibility boundary; document unsupported V8 internals.
- Each runtime API must be classified stable, experimental, partial, fallback, or unsupported.

## 5. Performance rules

- No universal 10–100× claim.
- Benchmark cold and warm cache separately.
- Use the same workload, output, hardware, process lifetime, and dependency state.
- Compare against relevant tools (Bun, Deno, Node, npm, pnpm, TypeScript, esbuild, Rolldown, uv, pip, CPython).
- Performance changes must preserve correctness and report memory/I/O as well as wall time.

## 6. Open decisions for Phase 0

1. ~~Final `z0.toml` scope and precedence~~ — resolved by ADR-0004.
2. Minimum supported macOS, Linux, and Windows versions.
3. Exact V8 embedding route and build/distribution strategy — narrowed by ADR-0005 (v8 vs deno_core spike; Windows x64 only).
4. Node compatibility target and first supported builtin modules.
5. ~~Lockfile format strategy~~ — resolved by ADR-0006: single `z0.lock` TOML, per-ecosystem sections, integer schema_version + migration chain; package-lock.json/uv.lock interop remains a converter task.
6. Registry/authentication and lifecycle-script policy.
7. Global cache quota, eviction, and cross-process lock design.
8. Plugin API stability and process isolation.
9. Distribution/update channels and signing/notarization requirements.
10. Engine MSRV policy — resolved directionally by ADR-0005: infrastructure stays at 1.85; engine adapter crates declare their own higher `rust-version` as engines land.

## 7. Documentation precedence

`PRODUCT.md` defines what; `ARCHITECTURE.md` defines boundaries; `TECH_STACK.md` defines intended technology; ADRs record decisions; `COMPATIBILITY.md`, `SECURITY.md`, and `PERFORMANCE.md` define quality gates; `PLAN.md` sequences work; `TODO.md` tracks tasks. Actual code and tests define what currently works.

## 8. Agent operating rule

Before editing, inspect the relevant files and current code. Work only on the requested task and its dependencies. Update `TODO.md`, `CONTEXT.md`, and relevant specs when decisions or shipped behavior change. Never mark a task complete without tests or an explicit reason tests could not run.
