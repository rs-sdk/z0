# Prompt: z0 Performance Benchmark and Optimization

Read `PERFORMANCE.md` and `.agents/skills/z0-performance/SKILL.md`.

Establish a reproducible baseline before optimization. Record tool versions, commit, machine, OS, CPU, memory, storage, fixture, command, cache state, thread count, repetitions, wall time, CPU time, peak RSS, I/O, output size, and correctness. Separate cold, warm, incremental, and no-op workloads.

Profile the bottleneck, propose a minimal optimization, implement it, rerun the identical benchmark, and report variance and correctness. Never claim 10–100× improvement without a named workload and reproducible evidence.
