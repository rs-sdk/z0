# Prompt: Design and Implement Package Cache

Design the z0 shared content-addressed cache and package-manager storage foundations. Read `ARCHITECTURE.md`, `SECURITY.md`, `COMPATIBILITY.md`, `PERFORMANCE.md`, and ADR-0003.

First produce an implementation design covering digest scheme/versioning, immutable blob layout, metadata indexes, atomic writes, per-key process locks, crash recovery, reference tracking, GC, offline behavior, archive safety, permissions, symlinks, Windows/macOS/Linux semantics, and cache observability.

Then implement only the first coherent vertical slice with tests: store bytes by content digest, verify on read, write atomically, and handle concurrent writers safely. Do not implement npm/PyPI solving in the same change unless specifically tasked. Benchmark only after correctness tests exist. Update ADR/TODO/context and report exact validation.
