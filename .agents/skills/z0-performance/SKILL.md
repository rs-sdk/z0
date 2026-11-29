---
name: z0-performance
description: Build reproducible benchmarks, profile Rust systems code, and evaluate startup, package install, cache, compiler, bundler, runtime, and monorepo performance for z0.
---

# z0 Performance Engineering Skill

1. Read `PERFORMANCE.md` and `CONTEXT.md`.
2. Name the workload, baseline tool/version, fixture, and expected output.
3. Capture machine, OS, CPU, RAM, storage, thread count, tool revision, and dependency versions.
4. Separate cold-cache, warm-cache, incremental, and no-op measurements.
5. Use repeated runs and report median and spread; avoid background load.
6. Validate output hashes/tests before trusting timings.
7. Record wall time, CPU time, peak RSS, I/O, cache hit rate, and output size.
8. Profile before optimizing; avoid benchmark-only code paths that do not represent product behavior.
9. Publish scripts and fixture revisions with results.
10. Phrase conclusions narrowly. A result on one cached fixture is not a universal product speedup.
