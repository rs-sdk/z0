# Prompt: Runtime Engine Feasibility Spike

Evaluate the proposed JavaScript runtime path (V8 via `deno_core`/`rusty_v8`) and Python path (managed CPython + PyO3, RustPython experimental).

Do not implement a complete runtime. Create small, reproducible spike projects that measure:
- Build and link complexity on macOS, Linux, and Windows where feasible.
- x86_64 and ARM64 support.
- Binary/distribution size and licensing obligations.
- Startup time, steady-state memory, and representative execution.
- ESM/module loading and one Web API integration for JS.
- CPython embedding, native extension/wheel compatibility, interpreter lifecycle, and PyO3 behavior for Python.
- Upgrade cadence, API stability, and CI maintenance burden.

Deliver an evidence-based comparison, risks, recommended adapter boundary, and ADR updates. Separate measured facts from assumptions. Do not call RustPython production-ready or claim blanket runtime speedups.
