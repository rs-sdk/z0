# ARCHITECTURE.md — System Architecture

## 1. Architecture goals

- Single CLI and consistent developer experience.
- Modular Rust workspace with testable subsystem contracts.
- Separate JS and Python engine semantics.
- Reusable infrastructure for cache, networking, scheduler, diagnostics, and process execution.
- Replaceable runtime/compiler backends.
- Incremental, deterministic, inspectable build graph.

## 2. Logical layers

```text
┌──────────────────────────────────────────────────────────────┐
│ CLI / Commands / Human + machine-readable diagnostics         │
├──────────────────────────────────────────────────────────────┤
│ Project model / Workspace / Config / Task graph               │
├─────────────────────┬────────────────────────────────────────┤
│ JavaScript toolchain│ Python toolchain                        │
│ V8 + Web + Node     │ CPython + PyO3 + packaging               │
│ Oxc + Rolldown      │ wheel/sdist + environment management    │
├─────────────────────┴────────────────────────────────────────┤
│ Shared systems services                                       │
│ Resolver primitives · HTTP · cache · scheduler · filesystem  │
│ process supervision · diagnostics · telemetry                │
├──────────────────────────────────────────────────────────────┤
│ macOS · Linux · Windows / x86_64 · ARM64                      │
└──────────────────────────────────────────────────────────────┘
```

## 3. Workspace boundaries

### `z0-core`
Shared domain types, errors, capability descriptors, platform metadata, and stable internal interfaces. Must not depend on CLI presentation.

### `z0-cli`
Argument parsing, command routing, output formatting, exit-code mapping, and user-facing help. Business logic belongs in library crates.

### Future crate families

- `config`, `workspace`, `diagnostics`
- `net`, `registry`, `resolver-npm`, `resolver-python`
- `cache`, `artifact-store`, `lockfile`
- `scheduler`, `task-graph`, `process`
- `runtime-js`, `runtime-python`, `runtime-web`, `runtime-node`
- `compiler-js`, `compiler-ts`, `compiler-jsx`, `source-map`
- `bundler`, `css`, `html`, `assets`
- `dev-server`, `test-runner`, `shell`, `standalone`, `publisher`, `plugin-api`

Avoid creating dozens of empty crates before boundaries are justified by code. Extract a crate when it has a coherent API, independent tests, or a separate dependency/build profile.

## 4. Runtime separation

`RuntimeBackend` should be an internal interface, not a promise that all backends have identical semantics. A JavaScript runtime needs ECMAScript, module loading, event loop integration, Web APIs, and an explicit Node compatibility layer. Python requires interpreter lifecycle, environment/site-packages, native extension loading, and Python packaging behavior.

CPython is the production compatibility baseline. RustPython is experimental until supported standard-library, packaging, and extension compatibility has been measured.

## 5. Compiler and bundler

Use Oxc for parser/AST/transform operations and Rolldown for JS bundling where their APIs and release compatibility permit. Use Lightning CSS for CSS processing. HTML processing and asset graph integration require explicit contracts. TypeScript type checking is separate from transpilation; provide an adapter boundary.

## 6. Package management

Share transport, integrity, storage, concurrency, and diagnostics. Keep npm and Python version solving, metadata interpretation, platform markers, lockfile semantics, and install layouts separate. Standard manifests remain authoritative inputs.

## 7. Cache architecture

Content-addressed immutable blobs; metadata/index records; build artifacts; managed toolchain artifacts; reference tracking; atomic writes; checksum verification; per-key cross-process synchronization; safe garbage collection. Project-specific mutable state must not leak into global shared artifacts.

Cache keys must include all output-affecting inputs: content digests, tool/compiler versions, target triple, relevant environment/config, dependency graph, feature flags, and build mode. Avoid timestamps as sole invalidation signals.

## 8. Cross-platform process layer

Use platform-specific implementations behind a stable process API. Define environment, cwd, stdio, cancellation, timeout, signal, exit status, and process-tree semantics. A portable shell DSL is not a claim that Bash and PowerShell scripts are interchangeable; support native-shell passthrough where required.

## 9. Data flow

Project discovery → config/manifests → workspace graph → resolution/lockfile → cache materialization → compilation/build/runtime → output and diagnostics. Each phase exposes structured events and deterministic inputs for testing.

## 10. Error model

Errors should include stable machine-readable codes, human-readable message, contextual path/package/module, optional remediation, and causal chain. Avoid leaking registry tokens, credentials, environment secrets, or source contents in logs.

## 11. Extension points

Plugin APIs must be versioned and capability-scoped. Do not expose unstable internal Rust types as a public ABI. Prefer documented JSON-RPC/WASM or versioned Rust traits only after isolation, security, and compatibility requirements are defined.

## 12. Key architectural invariants

- CLI does not own business logic.
- JS and Python dependency semantics remain distinct.
- Cache entries are immutable and integrity-checked.
- Build outputs are keyed by complete input identity.
- Runtime permissions are explicit and observable.
- No feature is called compatible without tests and a declared tier.
- No benchmark claim without reproducible fixtures and correctness validation.
