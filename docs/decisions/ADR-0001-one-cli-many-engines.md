# ADR-0001: One CLI, Multiple Specialized Language Engines

- Status: Accepted as product architecture
- Date: 2026-11-29

## Context

JavaScript and Python have different language semantics, package metadata, runtime models, native extension systems, and compatibility obligations. A single CLI is valuable, but forcing both ecosystems into one interpreter or one dependency model would reduce compatibility.

## Decision

Build one cross-platform CLI and shared Rust infrastructure, with distinct JavaScript and Python runtime/package adapters. Share networking, cache storage primitives, diagnostics, task scheduling, and process supervision where semantics genuinely match.

## Alternatives

- One custom interpreter for all languages: rejected as not meaningful/feasible.
- Shell wrapper around existing tools only: rejected as insufficient ownership of unified caching/orchestration and user experience.
- Rewrite all language engines in Rust: rejected as too expensive and compatibility-risky.

## Consequences

The system remains cohesive at the product and infrastructure layers while retaining language-specific behavior. More adapters and compatibility tests are required, but this is preferable to false abstraction.
