# TECH_STACK.md — Technology Selection

Technology choices here are proposed defaults, not unconditional dependencies. Phase 0 must verify API maturity, licenses, platform support, release cadence, build complexity, and compatibility with the selected Rust toolchain.

| Area | Candidate | Role | Evaluation notes |
|---|---|---|---|
| Systems language | Rust | Core implementation | Edition 2024; MSRV policy required |
| Async | Tokio | I/O, tasks, process orchestration | Keep CPU-heavy work off async executor |
| CLI | clap | Arguments and help | Add when command surface grows |
| Errors | thiserror / anyhow | Library and application errors | Stable codes in core |
| Serialization | serde | Config and metadata | Versioned schemas |
| Config | toml | z0-specific config | Standard manifests remain separate |
| JS engine | V8 via deno_core / rusty_v8 | JS execution | Validate V8 build and distribution cost |
| JS parser/transform | Oxc | JS/TS/JSX parsing and transforms | Pin compatible versions; track AST API changes |
| JS bundler | Rolldown | Bundling | Plugin compatibility must be tested |
| CSS | Lightning CSS | CSS transformations | Verify native distribution targets |
| Python | CPython + PyO3 | Production execution/integration | Preserve CPython ABI/native extensions |
| Experimental Python | RustPython | Alternative backend | Not production default until parity gate |
| Hashing | SHA-256 (e.g. RustCrypto) | Content identity/integrity | Algorithm/version domain separation |
| Compression | zstd / gzip / brotli | Package/artifact compression | Benchmark ratios and CPU cost |
| HTTP | reqwest or hyper | Registry/network requests | TLS, proxy, auth and retry requirements |
| Filesystem | std + platform-specific crates | Cache and safe paths | Atomic rename, fsync, symlink defense |
| Parallel CPU work | Rayon or scoped workers | CPU-bound transformations | Avoid nested oversubscription |
| Observability | tracing | Structured diagnostics/events | Redact secrets by construction |

## Selection rules

1. Prefer maintained upstream integrations over custom forks.
2. Record exact crate versions and feature flags in `Cargo.lock` once adopted.
3. Do not introduce a large runtime or compiler dependency before a benchmark/compatibility spike.
4. Avoid duplicating parsers or resolver logic without a clear correctness/performance reason.
5. Audit licenses and platform support before release-critical adoption.
6. Each external engine must have an adapter boundary and an upgrade plan.

## Initial Rust baseline

- Edition: 2024.
- Minimum Rust version: 1.85 (re-evaluate as dependencies evolve).
- CI should test the declared MSRV and current stable once dependency selection is established.
- Do not use nightly-only features in production crates without an ADR and fallback plan.
- Engine/infrastructure dependency audit completed in `docs/decisions/ADR-0005-engine-dependency-audit.md`; adoption remains gated per candidate there.
