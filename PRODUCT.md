# PRODUCT.md — z0 Product Specification

## 1. Vision

Build one fast, reliable, cross-platform developer toolchain for JavaScript, TypeScript, JSX, and Python. z0 consolidates common development workflows—project management, dependency management, runtimes, compilation, bundling, testing, task execution, and standalone packaging—behind one native Rust-powered CLI.

## 2. Problem

Today, a multi-language repository often combines several package managers, runtimes, transpilers, bundlers, test runners, environment managers, caches, and shell scripts. This creates duplicated downloads, inconsistent configuration, repeated parsing/build work, high process startup overhead, and difficult cross-platform workflows.

z0 should reduce this fragmentation without breaking the ecosystems developers already depend on.

## 3. Target users

- JavaScript/TypeScript application and library developers.
- Python application and library developers.
- Full-stack and polyglot teams using JS/TS and Python together.
- Monorepo maintainers.
- CI/build infrastructure engineers.
- Teams shipping standalone application artifacts.

## 4. Product principles

1. **One interface, specialized engines:** a coherent CLI must not mean one interpreter for every language.
2. **Rust for systems work:** orchestration, resolution, storage, scheduling, process management, and integration infrastructure should be native Rust where practical.
3. **Reuse mature engines:** integrate proven runtimes and compiler technology rather than rewriting standards implementations prematurely.
4. **Compatibility before novelty:** existing projects should continue using standard manifests and common ecosystem conventions.
5. **Evidence-based speed:** publish repeatable benchmark results, including correctness, cold-cache, and warm-cache conditions.
6. **Secure by default:** package integrity, controlled lifecycle scripts, least-privilege runtime permissions, and reproducible outputs.
7. **Incremental delivery:** every milestone must produce a usable, testable capability.

## 5. Goals

- One cross-platform `z0` CLI.
- JavaScript, TypeScript, JSX, and Python project workflows.
- npm-compatible package management and PyPI-compatible Python package management.
- Workspaces, catalogs, overrides, lockfiles, and a shared global cache.
- Fast JS/TS/JSX transformation and JS/CSS/HTML bundling.
- JavaScript runtime with declared Web API and Node compatibility levels.
- CPython-based Python execution and environment management.
- Unified task orchestration and portable scripting API.
- Standalone packaging for supported JS and Python applications.
- Observable, reproducible performance and compatibility tests.

## 6. Non-goals for the initial release

- Replacing every Node.js API or native addon implementation in the first release.
- Claiming complete browser, Node, or Python compatibility before conformance evidence exists.
- Implementing a new JavaScript engine or a complete Python interpreter from scratch.
- Automatically translating arbitrary Python into native machine code.
- Requiring developers to migrate away from `package.json` or `pyproject.toml`.
- Running package lifecycle scripts with unrestricted privileges by default.
- Promising universal 10–100× speedups.

## 7. Functional requirements

### CLI and project model
- `z0 init`, `install`, `add`, `remove`, `update`, `run`, `exec`, `dev`, `build`, `compile`, `test`, `check`, `lint`, `fmt`, `task`, `cache`, `publish`, and `doctor`.
- Consistent help, exit codes, machine-readable output, diagnostics, and cancellation.
- Detect and operate on standard JS and Python manifests.

### Package management
- npm-compatible manifests, semver, registry metadata, lockfiles, workspaces, catalogs, overrides, peer/optional dependencies, integrity, and lifecycle policy.
- Python project metadata, PEP 440, PEP 508, PEP 517/518, wheels, sdists, indexes, markers, extras, environments, and lockfiles.
- Shared storage/network primitives, but language-specific resolution semantics.

### Compiler and bundler
- JS, TS, JSX, TSX transformation; source maps; module resolution; CSS and HTML processing; asset graph; tree shaking; code splitting; watch/incremental build.
- Type stripping/transformation must remain distinct from semantic TypeScript type checking.

### Runtime
- JavaScript ECMAScript execution; ESM; Web APIs; explicit Node compatibility layer.
- CPython execution, standard library, venvs, wheel/native-extension loading, and Rust bindings.

### Cross-language workflow
- Workspace task graph, shared cache, process execution, test orchestration, consistent diagnostics, and portable shell helpers.

## 8. Performance objectives

The 10–100× ambition is a hypothesis and selective target, not a blanket product guarantee. Target large gains where repeated work can be eliminated: warm/no-op builds, incremental builds, package extraction, repeated resolver work, compiler startup, and task graph scheduling. Compare equivalent cold/warm states and identical outputs against named baselines.

Every published performance claim must include hardware, OS, tool versions, fixture, cache state, thread count, repetitions, wall time, CPU time, peak memory, I/O, and correctness result.

## 9. UX requirements

- Predictable command syntax and actionable errors.
- Explicitly display which runtime/backend and compatibility mode are selected.
- Make cache hit/miss and build invalidation reasons inspectable.
- Clearly distinguish planned, experimental, and stable capabilities.
- Preserve ecosystem-native configuration and expose z0-specific settings in `z0.toml` only where needed.

## 10. Release definition

A feature is complete only when implementation, tests, documentation, compatibility status, error behavior, and performance impact are reviewed. Version 1.0 requires the acceptance gates in `COMPATIBILITY.md`, `SECURITY.md`, and `PERFORMANCE.md`.
