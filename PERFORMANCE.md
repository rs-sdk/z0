# PERFORMANCE.md — Performance Engineering Contract

## 1. Objective

Deliver large, repeatable improvements in developer feedback loops through native systems infrastructure, concurrency, shared storage, persistent workers, and incremental computation. The phrase “10–100× faster” is an ambition for selected workloads, not a universal guarantee.

## 2. Baselines

Compare relevant components against Node.js, Bun, Deno, npm, pnpm, Yarn, TypeScript, esbuild, Rolldown, Vite/Webpack where relevant, uv, pip, and CPython. Record exact versions and commands.

## 3. Benchmark categories

- CLI startup and command dispatch.
- Cold and warm dependency install.
- Registry metadata resolution.
- Archive extraction and cache materialization.
- JS/TS/JSX transform throughput.
- Type-check time (semantic check, separately measured).
- JS/CSS/HTML bundling.
- Cold, warm, and no-op builds.
- Incremental rebuild after controlled changes.
- Runtime startup and representative execution.
- Python environment creation and package install.
- Test discovery and execution overhead.
- Monorepo task scheduling and cache reuse.

## 4. Required metadata

Each result records revision, dirty state, tool versions, OS/kernel, CPU model/architecture/core count, memory, storage, fixture revision, file count/bytes, dependency count, cache state, thread count, command, repetitions, wall time, CPU time, peak RSS, bytes read/written, output size, and correctness result.

## 5. Methodology

- Compare identical inputs and outputs.
- Keep cold and warm results separate.
- Run enough repetitions and report median plus spread (p95 where useful).
- Avoid background load and thermal throttling where possible.
- Pin CPU/thread settings when comparing parallel scaling.
- Validate output hashes or test results before accepting timing.
- Report cache hit rates and invalidation reasons.
- Do not compare a no-op cached build against a competitor's forced clean build.

## 6. Initial hypotheses (not achieved results)

- Warm dependency installation: target 2–10× improvement on fixtures where cache reuse dominates.
- Incremental builds: target 5–20× on suitable monorepos through precise invalidation.
- Repeated no-op builds: target 10–100× versus forced full rebuilds where the correct output is already cached.
- Other workloads: establish baselines first; no speedup claim until measured.

## 7. Performance budgets

Set numeric budgets after baseline data exists. Initial Phase 0 must create reproducible fixtures, scripts, result schema, and CI artifact publication before declaring targets achieved.

## 8. Regression policy

A performance regression is actionable only with a reproducible test and confidence interval/variance context. Correctness and compatibility always outrank microbenchmark wins.
