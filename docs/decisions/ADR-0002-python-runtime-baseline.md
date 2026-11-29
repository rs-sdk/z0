# ADR-0002: CPython as Production Python Baseline

- Status: Proposed; confirm with Phase 0 spike
- Date: 2026-11-29

## Context

The Python ecosystem relies on CPython behavior, standard-library modules, binary wheels, and native extensions. RustPython offers a Rust-native interpreter path but should not be presumed to provide complete ecosystem compatibility.

## Decision

Use managed or system CPython as the production compatibility baseline, integrate Rust through PyO3 where appropriate, and evaluate RustPython as an optional experimental backend.

## Alternatives

- RustPython-only: defer until compatibility and extension support satisfy the agreed release matrix.
- Compile Python source to native code by default: rejected; packaging or embedding CPython is not equivalent to compiling arbitrary Python to native machine code.

## Consequences

Broad Python compatibility is achievable earlier, but distribution size and native library management become important. RustPython remains a strategic research track, not a production promise.

## Validation required

Measure CPython distribution size, interpreter startup, native wheel behavior, PyO3 lifecycle, and platform coverage. Revisit after test evidence exists.
