# PLAN.md — Zero-Gap Delivery Plan

## Delivery strategy

Build a thin vertical slice first, then expand by subsystem. Every phase must leave the repository buildable and tested. Compatibility, security, and benchmarks are cross-cutting gates—not end-of-project cleanup.

## Phase 0 — Foundation and proof points

**Goal:** turn the scaffold into an executable engineering baseline and retire major architecture unknowns.

Deliverables:
- Cargo workspace, CLI command framework, structured diagnostics, config discovery.
- ADRs for runtime embedding, package lockfiles, cache, and script policy.
- Dependency/license/platform audit of proposed engines.
- Performance fixture harness and result schema.
- Compatibility test harness skeleton.
- CI on supported host platforms; MSRV policy.
- Architecture and configuration RFCs.

Exit criteria:
- `cargo fmt`, `clippy`, `test`, and `build` pass in CI.
- CLI help/version/doctor behavior is tested.
- Runtime and compiler spike reports exist with build-size and platform findings.
- No unresolved critical architecture question blocks Phase 1.

## Phase 1 — Project model and package foundations

**Goal:** discover workspaces and install existing JS/Python dependencies safely.

Deliverables:
- Project/workspace discovery.
- Registry transport, retry, auth abstraction, and integrity verification.
- JS dependency metadata and resolver prototype.
- Python metadata/index/wheel resolver prototype.
- Cache blob store, atomic writes, cross-process lock, offline mode.
- First lockfile design and reproducibility tests.

Exit criteria:
- Representative JS and Python fixtures install deterministically.
- Archive extraction rejects traversal and unsafe paths.
- Cache survives interruption and concurrent access tests.

## Phase 2 — JavaScript compiler pipeline

**Goal:** transform JS/TS/JSX reliably and quickly.

Deliverables:
- Oxc adapter, parser/transform pipeline, resolver integration.
- TypeScript transform and JSX runtime handling.
- Source maps and structured diagnostics.
- Type-check adapter contract with a separately invoked semantic checker.
- Golden tests and incremental compiler cache.

Exit criteria:
- Compatibility fixture suite passes for declared syntax support.
- Transform output is deterministic for fixed inputs/options.
- Benchmark reports include cold and warm results.

## Phase 3 — Bundler, CSS, HTML, and dev loop

**Goal:** produce web/server bundles and fast incremental feedback.

Deliverables:
- Rolldown adapter, CSS integration, HTML/asset graph.
- Code splitting, tree shaking, sourcemaps, minification.
- Watch mode, dev server, HMR.
- Artifact cache and invalidation explanation.

Exit criteria:
- Representative app/library builds match expected output behavior.
- Incremental changes invalidate only correct graph regions.
- Production output passes fixture tests.

## Phase 4 — JavaScript runtime

**Goal:** execute JS/TS projects with an explicit Web/Node compatibility surface.

Deliverables:
- V8 embedding proof and runtime host.
- ESM loader and module resolver.
- Selected Web APIs and event-loop behavior.
- Node compatibility modules in a published matrix.
- Node-API investigation and permission model.

Exit criteria:
- Runtime lifecycle, errors, timers, async I/O, imports, and cancellation are tested.
- All advertised API support has conformance evidence.
- Unsupported APIs fail transparently.

## Phase 5 — Python integration

**Goal:** provide production-oriented CPython project workflows.

Deliverables:
- Managed CPython discovery/install.
- Python environment creation and package installation.
- PyO3 integration and Rust module bridge.
- Wheel/native extension loading tests.
- Python test/task runner integration.
- RustPython experimental backend evaluation.

Exit criteria:
- Declared CPython versions pass selected regression/packaging fixtures.
- Native extensions work for the declared platform matrix or gaps are explicit.
- Python packaging lock/install behavior is reproducible.

## Phase 6 — Unified developer experience

**Goal:** unify tasks, tests, shell, diagnostics, and workflows.

Deliverables:
- Cross-language task graph and runner.
- JS/Python unified test orchestration.
- Portable process/shell API and native-shell passthrough.
- Lint/format/check integrations.
- Plugin API prototype with versioning and capability restrictions.

Exit criteria:
- Mixed-language workspace workflows run reliably on all supported OSes.
- Cancellation, timeouts, process trees, and exit codes are tested.

## Phase 7 — Standalone packaging and distribution

**Goal:** ship supported apps without requiring a separately installed development toolchain.

Deliverables:
- JS executable packager with runtime bootstrap/resources.
- Python application packager with compatible CPython payload and native libraries.
- Cross-target packaging matrix.
- Signing, checksums, SBOM, provenance, update strategy.

Exit criteria:
- Produced artifacts run on clean target environments.
- Native library and license notices are included appropriately.
- Reproducibility and security reviews pass.

## Phase 8 — 1.0 compatibility and production readiness

**Goal:** publish a stable, evidence-backed product contract.

Deliverables:
- Compatibility reports and documented tiers.
- Full security review and release pipeline.
- Benchmark report with realistic projects.
- Migration guides and troubleshooting docs.
- Stable CLI/config/lockfile policy and support matrix.

Exit criteria:
- `COMPATIBILITY.md`, `SECURITY.md`, and `PERFORMANCE.md` acceptance criteria pass.
- No critical or high-severity unresolved release blockers.
- Supported OS/architecture matrix passes CI.
- Upgrade, uninstall, cache recovery, and rollback behavior documented.

## Change control

Any change that alters compatibility, package resolution, lockfile format, cache identity, runtime permissions, or public CLI behavior requires tests and an ADR or explicit spec update.
