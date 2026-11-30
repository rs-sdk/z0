# z0

**One Rust-powered toolchain for JavaScript, TypeScript, JSX, and Python.**

z0 aims to unify project management, dependency installation, runtime execution, compilation, bundling, testing, task orchestration, and standalone packaging behind one cross-platform CLI.

> **Status: architecture and repository scaffold.** The repository currently contains the project specifications, agent workflows, initial Rust workspace, and a minimal CLI. It does not yet implement the promised JavaScript/Python runtimes, package manager, compiler, bundler, or 10–100× performance improvements.

## Product direction

- One command: `z0`.
- One Rust systems core for orchestration, package resolution, caching, scheduling, diagnostics, and process management.
- Separate language engines behind stable internal interfaces.
- JavaScript execution based on V8; TypeScript/JSX transformation based on Oxc; bundling based on Rolldown.
- Production Python compatibility based on managed CPython and PyO3; RustPython remains an experimental backend until compatibility is demonstrated.
- Standard project manifests remain first-class: `package.json` and `pyproject.toml`.
- Shared, content-addressed global cache with integrity checks and safe concurrency.
- Compatibility and reproducible benchmark evidence are release gates.

## Quick start

Requirements: Rust 1.85 or newer (edition 2024).

```bash
git clone <your-z0-repository-url>
cd z0
cargo build --workspace
cargo test --workspace
cargo run -p z0-cli -- --help
cargo run -p z0-cli -- doctor
```

The initial CLI intentionally exposes only `help`, `version`, and `doctor`. Product commands will be implemented incrementally; do not treat planned commands as available functionality.

The CLI contract — command naming, global flags, exit codes, and the
versioned JSON output format (`z0 --json …`) — is specified in
[`docs/CLI.md`](docs/CLI.md).

## Repository map

```text
crates/                 Rust workspace crates
  z0-core/              Shared types and core contracts
  z0-config/            Layered z0.toml discovery and validation
  z0-workspace/         package.json/pyproject.toml project discovery
  z0-compat/            Compatibility fixture harness
  z0-bench/             Benchmark harness
  z0-net/               Registry HTTP transport (retries, proxy, auth)
  z0-cache/             Content-addressed blob store (integrity, atomic writes)
  z0-archive/           Safe tar/zip extraction (traversal/link/type guards)
  z0-npm/               npm packuments + semver range resolution
  z0-python/            PEP 440/508, wheel tags, PyPI metadata
  z0-lockfile/          z0.lock schema, deterministic serialization, migrations
  z0-cli/               `z0` executable
.agents/skills/         Reusable agent skills
.github/agents/         Specialized coding agents
.github/prompts/        Repeatable implementation prompts
.github/workflows/      CI baseline
docs/                   Architecture decisions and specifications
fixtures/             Compatibility fixtures (`z0-compat`) and benchmark fixtures (`z0-bench`)
scripts/                Cross-platform developer scripts
AGENTS.md               Repository-wide agent instructions
CONTEXT.md              Current project truth and constraints
PLAN.md                 Phased delivery plan
TODO.md                 Ordered, acceptance-driven backlog
```

## Source-of-truth order

1. `PRODUCT.md` — product goals, non-goals, and user-visible requirements.
2. `CONTEXT.md` — current state, decisions, constraints, and known gaps.
3. `ARCHITECTURE.md` and `TECH_STACK.md` — implementation boundaries and technology choices.
4. `COMPATIBILITY.md`, `SECURITY.md`, and `PERFORMANCE.md` — quality and release contracts.
5. `PLAN.md` — milestones and sequencing.
6. `TODO.md` — actionable work items.
7. Code and tests — actual behavior always overrides aspirational documentation; update docs when behavior changes.

When documents conflict, do not silently pick one. Identify the conflict, propose an ADR or edit, and keep the source-of-truth documents consistent.

## Commands

Implemented today: `z0 help [command]`, `z0 version`, `z0 doctor`, plus the
global flags `--help`/`-h`, `--version`/`-V`, and `--json`. See
[`docs/CLI.md`](docs/CLI.md) for the full contract, including exit codes and
the machine-readable output schema.

## Core commands (planned)

```bash
z0 init
z0 install
z0 add <package>
z0 remove <package>
z0 run <script-or-file>
z0 dev
z0 build
z0 compile
z0 test
z0 check
z0 lint
z0 fmt
z0 task <name>
z0 cache status
z0 doctor
```

The CLI will preserve JavaScript and Python ecosystem semantics instead of forcing both languages into an artificial common package model.

## Development standards

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

See `CONTRIBUTING.md`, `AGENTS.md`, `PLAN.md`, and `TODO.md` before starting implementation.
