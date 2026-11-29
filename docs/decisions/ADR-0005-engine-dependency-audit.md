# ADR-0005: Engine Dependency, Platform, and License Audit

- Status: Accepted (audit complete; adoption still gated per candidate)
- Date: 2026-11-29
- Scope: Z0-005 — audit of proposed engines and infrastructure dependencies
  before any is adopted into the workspace.

## Context

`TECH_STACK.md` lists proposed defaults. PLAN.md requires a
dependency/license/platform audit before release-critical adoption, and
AGENTS.md requires license and platform review for every new dependency.
This ADR records the audit findings so adoption decisions are evidence-based.
Versions/licenses below were checked against crates.io and upstream
repositories on the audit date; they are snapshots, not pins.

## Audit summary

| Candidate | License | Platforms | Build complexity | MSRV (observed) | Verdict |
|---|---|---|---|---|---|
| `v8` (rusty_v8) | MIT | Tier-1 + riscv64; **Windows x64 only** (no 32-bit) | **High** — prebuilt static lib (~40–100 MB) downloaded by default, or `V8_FROM_SOURCE=1` gn/ninja build (~30+ min) | Recent stable; verify at adoption | Adopt via adapter after spike |
| `deno_core` | MIT | Same as `v8` | High — ~40 deps (tokio, serde_v8, sourcemap, …) | Tracks recent stable (edition 2024) | Defer; prefer `v8` + own runtime loop, spike both |
| `oxc` family (`oxc_parser`, `oxc_ast`, `oxc_transformer`, `oxc_codegen`, …) | MIT | All Rust targets incl. wasm | Low–moderate, pure Rust | **1.96–1.98** (N-2 policy) | Adopt; forces MSRV raise — see below |
| `rolldown` crate | MIT (contains MIT-derived Rollup/esbuild code) | Wherever Rust builds | Moderate | Edition 2024, recent | **Caution** — see risks |
| `lightningcss` crate | **MPL-2.0** | Broad incl. Windows, wasm | Low–moderate, pure Rust (+ optional napi) | Recent; alpha releases | Adopt behind adapter; notice obligations |
| `pyo3` | MIT OR Apache-2.0 | All CPython platforms; `abi3` stable ABI | Moderate — links libpython; `auto-initialize` feature | **1.85 — matches our MSRV** | Adopt for CPython integration |
| CPython runtime | PSF License | All tier-1+ | Distribution/bundling decision (ADR-0002) | n/a | Production baseline per ADR-0002 |
| `rustpython` crates | MIT | Rust targets | Moderate | **1.95–1.99** (moving) | Experimental only per ADR-0002; not production |
| `reqwest` | MIT OR Apache-2.0 | All | Moderate — rustls default, **no OpenSSL dep** | **1.85 — matches** | Adopt for registry transport (Z0-010) |
| `hyper`/`hyper-util` | MIT | All | Moderate–high wiring | ~1.7x | Keep as fallback; reqwest preferred |
| `tokio` | MIT | All | Low | 1.71 | Adopt when async I/O lands |
| `clap` | MIT OR Apache-2.0 | All | Low | Recent | Deferred until command surface grows |
| `tracing` | MIT | All | Low | ~1.6x | Adopt with first emitters |
| `tempfile` | MIT OR Apache-2.0 | All major | Low | 1.63 | Already in use (`z0-bench`) |
| `sha2` (RustCrypto) | MIT OR Apache-2.0 | All + SIMD backends | Low, pure Rust | **0.11.x: 1.88**; 0.10.x lower | Pin 0.10.x now or adopt 0.11 with MSRV bump |
| `zstd` | BSD-3-Clause (crate; C library BSD/GPL dual) | All | Low–moderate (`cc` build or `zstd-safe`) | 1.64 | Adopt for package compression |
| `sevenz-rust2` | Apache-2.0 | All | Low, pure Rust | 1.93 | Candidate for 7z extraction (Z0-013) |

## Key findings

### 1. Oxc forces an MSRV raise — the biggest scheduling constraint

Oxc crates currently declare `rust-version` 1.96–1.98 and follow an N-2
policy (~12 weeks behind latest stable), so their floor rises continuously.
Our declared MSRV is 1.85, and the local toolchain audited here is 1.93.1 —
**Oxc cannot be built on either today.**

Decision: keep infrastructure crates (`z0-core`, `z0-config`,
`z0-workspace`, `z0-compat`, `z0-bench`, `z0-cli`) at `rust-version = "1.85"`,
and declare the higher floor only on engine adapter crates (per-package
`rust-version`, not a workspace-wide bump). Revisit the workspace MSRV when
the first engine adapter lands; CI's MSRV job already runs test+build on
1.85.0 and will need per-package scoping at that point.

### 2. `rolldown` Rust crate is explicitly unsupported

The rolldown docs state the crates.io Rust crates **do not follow semver**,
carry no documentation, and issues affecting only the Rust crates will be
closed without team support. The JS/npm package is the maintained surface.

Decision: do not consume `rolldown` as a direct Rust dependency without an
adapter spike proving stability. Preferred path: isolate behind a
`z0-bundler` adapter crate pinned to an exact version, or evaluate the
napi/JS boundary later. Re-audit if VoidZero commits to Rust-crate
maintenance.

### 3. `deno_core` vs raw `v8`

`deno_core` (MIT) now lives in the `denoland/deno` monorepo and pulls a
large dependency tree (tokio, serde_v8, sourcemap, ~40 crates). It provides
`JsRuntime` + event-loop integration but couples us to its API churn. The
`v8` crate alone offers thinner bindings.

Decision: Phase 1 spike must compare (a) `v8` crate + minimal own runtime
loop vs (b) `deno_core`. Default lean is (a) for dependency weight; (b) is
acceptable if it materially reduces runtime-engineering risk. Either way the
V8 static-lib download (~40–100 MB per platform, sha256-published release
assets) and `V8_FROM_SOURCE` escape hatch must be documented in build docs,
and Windows support is x64-only.

### 4. `lightningcss` is MPL-2.0, not MIT

MPL-2.0 is file-level weak copyleft: unmodified use and dynamic linking are
compatible with proprietary distribution, but (a) any modifications to
lightningcss source files must remain MPL-2.0, and (b) license notices must
ship. `PLAN.md` already requires native-library/license notices; this adds
MPL-2.0 to the notices list. Crate versions are `1.0.0-alpha.x` — pre-1.0
maturity is a risk to record, mitigated by the adapter boundary.

### 5. PyO3 aligns exactly with our MSRV

`pyo3` 0.30.x declares `rust-version = "1.85"` — identical to ours — with
`abi3` (PEP 384 stable ABI, `abi3-py3xx` features) and `auto-initialize`.
This removes the Python integration's toolchain risk. Open item for the
CPython spike (ADR-0002 validation): distribution strategy for the Python
shared library on each platform (system vs bundled).

### 6. `rustpython` stays experimental

MIT-licensed but pre-1.0 (0.6.x), MSRV already 1.95+ and rising, and
upstream states it is "not totally production-ready." Consistent with
ADR-0002: no production claims; evaluate only behind the compatibility
gate.

### 7. Network and storage picks are low-risk

`reqwest` (MIT/Apache, MSRV 1.85, rustls-by-default → no OpenSSL native
dependency, proxy + retry surface needed by Z0-010) is the registry
transport choice; `hyper` remains the fallback if reqwest's weight or API
proves wrong. `tokio`, `tempfile`, `tracing`, `clap` are all permissive and
platform-clean. For cache storage: `sha2` (RustCrypto, MIT/Apache) for
content identity — note 0.11.x wants Rust 1.88, so either pin 0.10.x or
absorb the bump with the engine MSRV raise; `zstd` (BSD-3-Clause) for
compression; `tempfile` already proven in `z0-bench` for atomic-write
patterns.

## Decision

1. Adopt `reqwest`+rustls, `tokio`, `tempfile`, `tracing`, `serde`/`toml`
   (already in use) for Phase 1 infrastructure with no license concerns.
2. Adopt `pyo3` (abi3 + auto-initialize) for CPython integration; CPython
   distribution strategy deferred to the ADR-0002 validation spike.
3. Gate `oxc`, `v8`, `lightningcss`, `rolldown`, `sha2`/`zstd` behind
   adapter crates (`z0-js-engine`, `z0-transform`, `z0-bundler`,
   `z0-css`, `z0-python`, `z0-cache`) with exact version pins, per-crate
   `rust-version` declarations, and upgrade plans per TECH_STACK rule 6.
4. Raise MSRV only on engine adapter crates when they land; keep
   infrastructure at 1.85 until then.
5. Maintain a THIRD-PARTY-NOTICES file once the first non-MIT/Apache
   dependency (lightningcss/MPL-2.0, zstd/BSD) is adopted — tracked as a
   follow-up to Z0-010/Z0-011.

## Consequences

- Phase 0 remains buildable on Rust 1.85 (verified by the MSRV CI job).
- First engine adoption will require a toolchain bump locally and per-crate
  MSRV declarations; CI MSRV job must be scoped accordingly.
- Rolldown carries the highest adoption risk; the adapter + spike gate is
  mandatory before any bundler work.
- License surface is compatible with a permissive distribution provided
  MPL-2.0 and BSD notices ship; no GPL/AGPL dependencies are admitted.

## Validation required (follow-ups)

- V8 spike: measure prebuilt-lib download, `V8_FROM_SOURCE` time, startup
  cost, and Windows x64 packaging before committing to `deno_core` vs `v8`.
- Oxc spike: confirm exact MSRV of the pinned version set and AST API
  stability across one minor release.
- PyO3 spike: `auto-initialize` + `abi3` smoke test on all three desktop
  OSes; decide system-vs-bundled CPython.
- Re-run this audit (versions/licenses move quickly) before each engine
  crate's first adoption.
