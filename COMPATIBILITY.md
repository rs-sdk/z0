# COMPATIBILITY.md — Compatibility Contract

## 1. Policy

Compatibility is explicit, tested, and versioned. A capability is not supported merely because a demo works. Publish the tested version range, platform matrix, known gaps, and relevant test suite.

## 2. Compatibility tiers

- **Tier 1 — Native supported:** implemented by z0 and covered by automated conformance/regression tests.
- **Tier 2 — Adapter supported:** implemented through a compatibility adapter or external engine and covered by tests.
- **Tier 3 — Partial/experimental:** known limitations; opt-in and clearly labeled.
- **Fallback:** delegated to an installed or managed upstream tool/runtime; behavior and dependency are disclosed.
- **Unsupported:** rejected with a clear diagnostic, not silently approximated.

## 3. JavaScript language

Track ECMAScript editions/features, ESM, dynamic import, CommonJS interoperability, top-level await, workers, source maps, and module resolution. Test against Test262 where applicable. Record exclusions and expected failures.

## 4. Web APIs

Maintain a capability matrix for fetch, Request/Response/Headers, URL, streams, AbortController, Blob/File/FormData, WebSocket, Web Crypto, encoding APIs, timers, and workers. Use relevant Web Platform Tests. A Web API being present does not imply full browser behavior.

## 5. Node.js compatibility

Track builtins independently: `node:fs`, `path`, `os`, `crypto`, `http`, `https`, `stream`, `buffer`, `events`, `util`, `process`, `url`, `worker_threads`, `child_process`, and others. Test package/module resolution, CJS/ESM interop, package exports/imports, conditions, native addons, and Node-API.

Do not promise V8 ABI addon compatibility. Prefer Node-API where possible. Classify each builtin as supported, partial, fallback, or unsupported.

## 6. TypeScript and JSX

Separate syntax transformation from semantic type checking. Test JSX runtime variants, TSX, decorators where supported, namespaces, enums, import type behavior, declaration output if supported, source maps, and compiler diagnostics. A fast transpile path must not be marketed as a type checker.

## 7. Python

Production baseline: managed/system CPython within a documented version range. Track standard library tests, `asyncio`, venv behavior, `pyproject.toml`, PEP 440/508/517/518, wheels, sdists, platform tags, native extensions, editable installs, and entry points. PyO3 integration must define interpreter lifecycle and GIL/thread behavior.

RustPython is experimental until its standard-library, package, and extension compatibility has passed an agreed test set.

## 8. Package manager interoperability

JS: `package.json`, npm registry metadata, npm lockfile import/export as specified, workspace behavior, peer/optional dependencies, lifecycle scripts, package exports, integrity, Git and local dependencies.

Python: `pyproject.toml`, requirements import, compatible indexes, PEP metadata, markers/extras, wheels/sdists, lockfile import/export policy, and build backend isolation.

Do not assume one shared lockfile format can represent every ecosystem detail losslessly.

## 9. Platform matrix

Target macOS, Linux, and Windows on x86_64 and ARM64 where the selected engine and dependencies support them. Publish exact minimum OS versions and libc/ABI requirements before 1.0. Cross-compilation must be tested separately from native CI.

## 10. Required conformance suites

- ECMAScript: Test262.
- Web APIs: Web Platform Tests, scoped to implemented APIs.
- Node: selected Node.js test suites and ecosystem fixtures.
- Python: CPython regression/stdlib tests and packaging interoperability tests.
- Package ecosystem: representative popular packages and real project fixtures.

### Fixture conventions

z0-native fixtures live in `fixtures/compat/<id>/` with a versioned
`fixture.toml` manifest and are executed by the `z0-compat` harness.
Manifest fields, kinds, and the machine-readable results schema are
defined in `docs/COMPAT-FIXTURES.md`. Until a runtime backend exists, the
harness reports fixtures as `unsupported` — never `passed`.

## 11. Release rule

Every release must generate a machine-readable compatibility report from tests. No release notes may claim full compatibility without a published scope and evidence.
