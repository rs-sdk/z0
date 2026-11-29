---
name: z0-project-engineering
description: Plan, implement, review, and validate changes in the z0 Rust-powered JavaScript, TypeScript, JSX, and Python toolchain repository. Use for architecture, Rust workspace work, compatibility, cache, package management, compiler, runtime, and release tasks.
---

# z0 Project Engineering Skill

## Start with repository truth

Read `AGENTS.md` and `CONTEXT.md` first. Then read the relevant product/architecture/compatibility/security/performance spec, ADRs, `PLAN.md`, and target TODO item. Inspect the current code and tests. Do not infer implementation from roadmap text.

## Scope discipline

- Map the request to a TODO ID or create a scoped task proposal.
- Identify affected crates, public interfaces, compatibility surfaces, and migration risks.
- Prefer vertical slices over placeholder modules.
- Do not create an abstraction until at least one real caller and test clarify its contract.

## Rust implementation rules

- Keep library code independent of CLI output.
- Use typed errors and preserve causal context.
- Avoid panics for recoverable user input, I/O, or registry data.
- Bound concurrency, queue sizes, response sizes, and decompression limits.
- Make cancellation and shutdown behavior explicit.
- Use atomic writes for persistent state.
- Validate archive paths, links, and platform-specific filesystem behavior.
- Add dependencies only after reviewing maintenance, license, MSRV, and target support.

## Runtime and ecosystem rules

- Keep npm and Python resolution semantics separate.
- Preserve `package.json` and `pyproject.toml` compatibility.
- Separate TS transformation from semantic type checking.
- Separate Web APIs from Node compatibility.
- Use CPython as the initial production Python baseline; classify RustPython separately.
- Declare support tiers and test evidence for every API/module/package feature.

## Performance rules

- Profile or benchmark before optimization.
- Measure cold and warm cache separately.
- Preserve output correctness and reproducibility.
- Report environment, fixture, repetitions, wall time, CPU time, memory, and I/O.
- Do not use “10–100× faster” as a claim without a named workload and reproducible evidence.

## Required close-out

Run focused tests and the repository checks. Update `TODO.md`, `CONTEXT.md`, and relevant specs/ADRs. Report what changed, exact validation commands, skipped tests, compatibility risks, and measured or unmeasured performance.
