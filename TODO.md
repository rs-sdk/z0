# TODO.md — Ordered Engineering Backlog

Task status: `[ ]` not started · `[-]` in progress · `[x]` complete · `[!]` blocked.
A task is complete only when its acceptance criteria are met and evidence is recorded.

## P0 — Repository foundation

- [x] **Z0-001** Define and document CLI command naming, help conventions, exit codes, and machine-readable output.
  - Acceptance: CLI contract table exists; errors map to stable codes; tests cover invalid commands and exit behavior.
  - Evidence: `docs/CLI.md` defines naming, flags, help, exit codes (0/2/3/4/5/6/70), and the versioned JSON envelope. `z0_core::error::ErrorCode`/`AppError` map errors to stable exit codes; `z0_core::output` emits `schema_version: 1` envelopes; `z0_core::redact` scrubs secrets from diagnostics. Tests: 9 core unit, 13 CLI unit, 10 CLI integration tests covering help/version/doctor, unknown command/option/argument (exit 2), JSON success/failure envelopes, stderr/stdout separation, and secret redaction. Validated with `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`, `cargo build --workspace` on macOS (rustc 1.93.1).
- [x] **Z0-002** Add structured diagnostics and tracing abstraction.
  - Acceptance: human and JSON output modes; secrets are redacted; unit tests cover error rendering.
  - Evidence: `z0_core::diagnostics` provides `Level`, `Diagnostic` (severity/code/message/hint/span), `TraceEvent`, and human+JSON renderers with redaction; `z0-cli` renders all errors through it (JSON mode emits a JSON diagnostic object on stderr). Unit tests cover rendering, spans, hints, redaction, and event fields; integration test asserts the JSON diagnostic on stderr. `TraceEvent` has no emitters yet — first producers arrive with cache/net/runtime subsystems. Validated with `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` (40 tests), `cargo build --workspace` on macOS (rustc 1.93.1).
- [x] **Z0-003** Implement layered configuration discovery and schema validation.
  - Acceptance: documented precedence; unknown keys produce actionable diagnostics; config tests cover workspace/root behavior.
  - Evidence: new `z0-config` crate — `discover`/`discover_project_layers` find global + ancestor `z0.toml` layers ordered low→high precedence; `load` merges tables recursively with higher layers winning; `Schema` validates dotted key paths and emits `unknown configuration key` warning `Diagnostic`s. Precedence and error behavior documented in `docs/CONFIG.md`. Provisional schema accepts no keys pending Z0-009. `z0 doctor` reports `config_files` (human `config:` line + JSON array). 12 unit tests cover ancestor ordering, global prepend/skip, unknown keys, table/scalar mismatch, malformed TOML → `CONFIG_ERROR` exit 3, merge precedence, missing-file fatal. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` (52 tests), `cargo build --workspace`, manual `z0 doctor` discovery check on macOS (rustc 1.93.1).
- [x] **Z0-004** Add workspace and project discovery for `package.json` and `pyproject.toml`.
  - Acceptance: monorepo fixtures discover roots/members deterministically; symlink and nested-root cases tested.
  - Evidence: new `z0-workspace` crate — `discover_root` finds the nearest ancestor with `package.json`/`pyproject.toml` (nested roots shadow parents; canonicalized paths); `read_workspace_patterns` accepts array and `{packages:[]}` forms; `expand_members` supports `*`/`?`/`**` globs, requires member `package.json`, skips `node_modules`/dot-dirs, dedupes canonical paths, sorted output. `z0 doctor` reports `project_root`, `workspace_members`, `project_error`. 10 unit tests cover manifest kinds, nearest/nested roots, both workspace forms, malformed JSON → `VALIDATION_ERROR` exit 4, glob expansion/exclusion, pattern dedupe, symlinked-member dedupe (unix), full discover. Discovery contract in `docs/WORKSPACE.md`. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` (62 tests), `cargo build --workspace`, manual `z0 doctor` monorepo check on macOS (rustc 1.93.1).
- [x] **Z0-005** Add dependency/platform/license audit for V8, Oxc, Rolldown, Lightning CSS, CPython/PyO3, and networking/storage candidates.
  - Acceptance: ADR/spike report lists platform support, license, build complexity, version policy, and risks.
  - Evidence: `docs/decisions/ADR-0005-engine-dependency-audit.md` audits 15 candidates (v8/rusty_v8, deno_core, oxc family, rolldown crate, lightningcss, pyo3, CPython, rustpython, reqwest/hyper, tokio, clap, tracing, tempfile, sha2, zstd, sevenz-rust2) with license, platform, build-complexity, observed MSRV, and risk columns plus per-candidate findings. Key results: Oxc MSRV 1.96–1.98 forces per-crate MSRV raises on engine adapters only (infrastructure stays at 1.85); rolldown Rust crate is explicitly non-semver/unsupported → adapter spike gate; deno_core vs raw v8 deferred to Phase 1 spike; lightningcss is MPL-2.0 (notices required, pre-1.0 alpha); pyo3 MSRV 1.85 matches ours exactly; reqwest+rustls chosen for Z0-010; rustpython stays experimental per ADR-0002.
- [x] **Z0-006** Create compatibility fixture conventions and machine-readable results schema.
  - Acceptance: one JS, one TSX, one Web API, one Node API, and one Python packaging fixture can be executed by a placeholder harness.
  - Evidence: `fixtures/compat/` holds 5 fixtures (`js-basic`, `tsx-transform`, `web-api-fetch`, `node-api-fs`, `python-packaging`) each with a versioned `fixture.toml` manifest; `z0-compat` crate provides discovery, manifest validation (schema_version, id charset, entry path traversal/missing-file checks, deny_unknown_fields), a placeholder executor reporting honest `unsupported` statuses, and a `CompatReport` results schema emitted via the Z0-001 JSON envelope. Conventions documented in `docs/COMPAT-FIXTURES.md`; COMPATIBILITY.md §10 links them. 8 unit + 6 integration tests cover discovery, validation failures (exit 4), JSON schema shape, `--list`, missing dir (exit 6), usage errors (exit 2). Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` (77 tests), `cargo build --workspace`, manual `z0-compat`/`--json`/`--list` runs on macOS (rustc 1.93.1).
- [x] **Z0-007** Create benchmark harness and fixture metadata schema.
  - Acceptance: cold/warm modes, repetitions, correctness verification, and JSON result output are documented and smoke-tested.
  - Evidence: `fixtures/bench/` holds 2 smoke fixtures (`files-hash-smoke`, `command-smoke`) each with a versioned `bench.toml` manifest (schema_version, id charset, workload kinds `files-hash`/`command`, `expect` exit-code/stdout checks, deny_unknown_fields). `z0-bench` crate provides discovery/validation, cold (state cleared per rep) and warm (state persists) modes, configurable repetitions (CLI override or manifest), per-rep wall times with median/min/max/mean, per-series correctness verdicts (`passed`/`failed`/`error`), environment metadata (tool/os/arch/family), and a `BenchReport` emitted via the Z0-001 JSON envelope. Conventions documented in `docs/BENCH.md`; methodology remains governed by `PERFORMANCE.md`. 8 unit + 10 integration tests cover manifest validation (exit 4), cold/warm result shape, correctness-failure reporting, JSON diagnostics on stderr, usage errors (exit 2), missing dir (exit 6), `--list`, and human output. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`, `cargo build --workspace`, manual `z0-bench`/`--json`/`--list` runs on macOS (rustc 1.93.1).
- [x] **Z0-008** Establish CI for stable Rust and declared MSRV.
  - Acceptance: fmt, clippy, tests, and builds run on Linux; add macOS/Windows jobs when runners/dependencies are ready.
  - Evidence: `.github/workflows/ci.yml` now runs fmt/clippy/test/build on `ubuntu-latest` (stable), `macos-latest`, and `windows-latest`, plus an MSRV job on `1.85.0` running test+build (fmt/clippy stay on stable — rustfmt drift). MSRV verified locally before enabling: `cargo test --workspace` with rustc/cargo 1.85.0 — all 62 tests pass on macOS x86_64. Windows job verified in CI: first run caught a path-separator bug in a z0-workspace test (fixed in `cb39a98`); subsequent run is fully green on ubuntu/macos/windows + MSRV.
- [x] **Z0-009** Finalize `z0.toml` responsibilities and precedence versus ecosystem manifests.
  - Acceptance: RFC + examples; no duplicated dependency declarations without an explicit precedence rule.
  - Evidence: `docs/decisions/ADR-0004-z0-toml-responsibilities.md` defines scope (z0 tool behavior only; ecosystem manifests stay authoritative), precedence (global < ancestor project layers < env < CLI flags), the v1 key schema (`log.level`, `cache.dir`, `network.offline`, `shell.prefer`), TOML examples, and the no-duplication rule. `z0-config` now exposes `V1_SCHEMA_KEYS`/`Schema::v1()` (replacing the empty provisional schema) with a test proving `dependencies` keys warn as unknown. `docs/CONFIG.md` documents layers, schema, examples, and error behavior. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` (63 tests), `cargo build --workspace` on macOS (rustc 1.93.1).

## P1 — Package and cache core

- [x] **Z0-010** Implement registry HTTP transport with retry/backoff, proxy support, and credential redaction.
  - Evidence: new `z0-net` crate — `Transport`/`TransportConfig` wrap reqwest 0.13 blocking + rustls (platform verifier, no OpenSSL). Retry on transport errors and 408/429/500/502/503/504 with exponential backoff + ≤25% jitter, `Retry-After` honored; other 4xx not retried. Proxy: env vars via reqwest `system-proxy` + explicit `proxy_url` override (invalid → `CONFIG_ERROR` exit 3). Credentials: `Auth::Bearer`/`Auth::Basic` applied per-request, never rendered (Debug prints `***`); URLs sanitized of userinfo before requests so reqwest errors can't leak secrets; `offline` mode fails fast. 7 unit + 11 integration tests against a scripted in-process HTTP server cover retry sequences, exhaustion counts, timeout retry, header delivery, token non-leakage, proxy absolute-URI form, offline. Contract in `docs/NET.md`. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test -p z0-net` (18 tests), macOS rustc 1.93.1.
- [x] **Z0-011** Implement content-addressed blob storage with checksum verification and atomic writes.
  - Evidence: new `z0-cache` crate — `BlobStore` CAS at `<root>/<algo>/<2-hex>/<rest>` for sha256/384/512; `Digest` with `algo:hex` parse/Display plus SRI `algo-base64` parse/render (npm `dist.integrity` ready); streaming `put` (64 KiB chunks, hash-while-write), `put_with_expected` enforcing registry integrity (`VALIDATION_ERROR` exit 4 on mismatch, temp auto-deleted), atomic publish via temp+fsync+rename+dir-fsync, idempotent skip on existing digest; `get`/`verify` re-hash on read and fail `OPERATION_ERROR` (exit 6) on corruption or cache miss. 8 unit tests cover roundtrips, expected-digest accept/reject, on-disk corruption detection, SRI roundtrip, bad-input rejection, 5 MiB streaming, idempotent no-rewrite. Contract in `docs/CACHE.md`. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test -p z0-cache` (8 tests), macOS rustc 1.93.1; sha2 0.10.9 resolved under MSRV 1.85.
- [x] **Z0-012** Implement cross-process per-key locking and crash recovery for cache writes.
  - Evidence: `z0-cache` gained key locking — `lock_path_for` (SHA-256 of arbitrary key → safe sharded path under `<root>/locks/`), `lock_key` (blocking `fs2` exclusive), `try_lock_key` (`WouldBlock` → `Ok(None)`), `with_key_lock` guard helper, `KeyLock` RAII guard. Crash recovery is implicit: OS file locks release on process death; stale `.lock` files are inert (contents informational only). 5 new tests: deterministic/safe key paths (hostile `../`+NUL key hashed), same-process contention + reacquire after drop, stale-file tolerance, closure execution, and a real cross-process test that re-executes the test binary as a child holding the lock then `kill()`s it verifying OS release. 13 z0-cache tests total pass on macOS rustc 1.93.1; fs2 0.4.3 (MIT/Apache) resolved under MSRV 1.85.
- [x] **Z0-013** Implement safe archive extraction (path traversal, symlink, hardlink, and file-type validation).
  - Evidence: new `z0-archive` crate — `extract` (magic-sniffed tar.gz/tar/zip), `extract_tar` (gzip auto-detected), `extract_zip`, `detect_format`, `ExtractOptions` budgets (`max_entries`, `max_total_bytes` enforced mid-copy), `ExtractStats`. Safety: relative-only names (`..`/absolute/drive/backslash rejected), symlink+hardlink targets lexically confined to dest, canonicalized-ancestor check defeats symlinked-dir redirects, only file/dir/symlink/hardlink types allowed (devices/FIFO/sparse rejected), unix modes preserved. 18 integration tests cover tar.gz/plain-tar/zip roundtrips, exec-bit preservation, in-dest links, and raw-crafted malicious archives (`../`, absolute, backslash, escaping symlink/hardlink, symlinked-dir write redirect, device node, zip traversal+link escape, entry/byte budgets, garbage input). Contract in `docs/ARCHIVE.md`. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test -p z0-archive` (18 tests), macOS rustc 1.93.1; tar 0.4.46/flate2 1.1.11/zip 2.6.1 resolved under MSRV 1.85.
- [x] **Z0-014** Prototype npm-compatible metadata resolution and semver solving.
  - Evidence: new `z0-npm` crate — `packument` serde model (dist-tags, versions with deps/engines/os/cpu/dist{tarball,integrity,shasum}, unknown fields ignored); `range` implements the node-semver grammar: `||` unions, AND sets, `< <= > >= =`, partials/x-ranges (`1`, `1.2`, `1.x`), `~`/`^` (incl. 0.x rules), hyphen ranges with partial bounds, prerelease gating (npm tuple rule via `mentions_prerelease`), build metadata ignored in `Eq`; `resolve` picks max-satisfying version or dist-tag, `DepSpec` parses Range/Tag/`npm:` alias and marks file:/link:/workspace:/git/URL unsupported; `resolve_direct` resolves flat dependency maps with alias support. 19 integration tests cover npm-doc range cases, prerelease gating, packument parsing, tag/range/alias resolution, unsupported specs. Contract in `docs/NPM.md`. Pure semantics — no transport/cache wiring (composition is later). Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test -p z0-npm` (19 tests), macOS rustc 1.93.1; semver 1.x resolved under MSRV 1.85.
- [x] **Z0-015** Prototype Python PEP 440/508 metadata, wheel tags, extras, and markers.
  - Evidence: new `z0-python` crate on `pep440_rs` 0.7.3 / `pep508_rs` 0.9.2 (PyO3 ecosystem, both resolve under MSRV 1.85) — `Version`/`VersionSpecifiers` re-exports (full PEP 440: epoch, pre/dev/post, local, `~=`, wildcards, `===`); `Requirement` parsing (name/extras/version-or-URL/markers) with `evaluate_markers(env, extras)`; `MarkerEnvironment` via builder; `wheel` module parses/validates `.whl` filenames and answers compressed-tag-set compatibility incl. the abi3 forward-compat rule (`cp3N-abi3` wheel on `cp3M`, M≥N) plus `pure_python()` tags; `pypi` module models the JSON API (`info`/`releases`/`urls` with hashes + per-file requires_*), `version_satisfies` for `requires_python`, `max_satisfying` with PEP 440 prerelease policy, `applicable_requires_dist` filtering markers against requested extras. 10 integration tests cover PEP 440 ordering edge cases (dev/pre/post/epoch), specifier matrix, requirement+marker+extra eval, wheel filename validation and tag compat, PyPI JSON parsing, extras-gated requires_dist. Contract in `docs/PYTHON.md`. Validated: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test -p z0-python` (10 tests), macOS rustc 1.93.1.
- [ ] **Z0-016** Define lockfile(s), schema versioning, deterministic serialization, and migration policy.
- [ ] **Z0-017** Implement workspace dependency graph and catalogs/overrides for JS; document Python-specific equivalent semantics.
- [ ] **Z0-018** Implement lifecycle-script approval and CI policy controls.

## P2 — Compiler and bundler

- [ ] **Z0-019** Build Oxc adapter and JS/TS/JSX golden test harness.
- [ ] **Z0-020** Implement TS/TSX transformation and source-map output.
- [ ] **Z0-021** Define semantic TypeScript checker adapter; measure native checker parity before selection.
- [ ] **Z0-022** Implement module resolution for ESM, CJS, package exports/imports, aliases, and workspace links.
- [ ] **Z0-023** Integrate Rolldown with deterministic build inputs and output manifests.
- [ ] **Z0-024** Integrate CSS processing and HTML/asset graph.
- [ ] **Z0-025** Implement incremental build graph, cache keys, and invalidation diagnostics.
- [ ] **Z0-026** Implement watch mode and development server/HMR.

## P3 — Runtimes

- [ ] **Z0-027** Produce V8 embedding spike with startup, binary size, memory, and platform report.
- [ ] **Z0-028** Implement JS runtime host and ESM loader.
- [ ] **Z0-029** Implement prioritized Web APIs and WPT coverage.
- [ ] **Z0-030** Implement Node compatibility inventory and selected builtin modules.
- [ ] **Z0-031** Evaluate Node-API addon loading and document V8-specific addon exclusions.
- [ ] **Z0-032** Implement managed CPython discovery/download/verification.
- [ ] **Z0-033** Implement Python environment and wheel installation.
- [ ] **Z0-034** Implement PyO3 bridge and test native extension loading.
- [ ] **Z0-035** Evaluate RustPython as an experimental backend with parity report.

## P4 — Unified workflow and shipping

- [ ] **Z0-036** Implement cross-language task graph with concurrency and cancellation.
- [ ] **Z0-037** Implement portable process API and shell helper for Rust/JS/Python.
- [ ] **Z0-038** Implement unified test orchestration and structured reports.
- [ ] **Z0-039** Implement standalone JS application packaging.
- [ ] **Z0-040** Implement CPython-based Python app packaging.
- [ ] **Z0-041** Add release signing, checksums, SBOM, and provenance.
- [ ] **Z0-042** Publish compatibility and benchmark reports for each release.
- [ ] **Z0-043** Complete 1.0 security, platform, and upgrade/recovery acceptance gates.

## Current sprint — first three tasks

Start with `Z0-001`, `Z0-002`, and `Z0-008`. Do not start large runtime or package-manager integrations until the Phase 0 architecture/build spikes are reviewed.

## Task completion record

For completed tasks, add a short evidence entry to the relevant PR or commit description: commands run, test counts, platform, benchmark artifact (if applicable), and known limitations. Keep this backlog status synchronized with actual repository state.
