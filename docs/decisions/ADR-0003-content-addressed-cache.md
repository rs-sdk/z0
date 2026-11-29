# ADR-0003: Shared Content-Addressed Cache

- Status: Accepted as design direction
- Date: 2026-11-29

## Context

JS and Python toolchains repeatedly download, extract, transform, and rebuild identical content. A shared immutable content store can reduce duplicated I/O and improve cache reuse.

## Decision

Use a content-addressed store for immutable package blobs and build artifacts, with checksums, atomic writes, per-key concurrency control, reference tracking, and safe garbage collection. Keep project-specific mutable state isolated.

## Alternatives

- One mutable cache directory per project: simple but duplicates data.
- Unverified global path-based cache: unsafe and prone to stale/corrupt artifacts.

## Consequences

Cache key design, lock ordering, integrity validation, and garbage collection become critical. Keys must include all output-affecting inputs and toolchain versions.
