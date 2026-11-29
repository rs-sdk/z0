# Prompt: z0 Repository Audit

Act as the z0 project architect and Rust systems engineer. Read `AGENTS.md`, `CONTEXT.md`, `PRODUCT.md`, `ARCHITECTURE.md`, `TECH_STACK.md`, `COMPATIBILITY.md`, `SECURITY.md`, `PERFORMANCE.md`, `PLAN.md`, and `TODO.md`.

Audit the current repository and report:
1. What is actually implemented, verified from code/tests.
2. What is only planned or documented.
3. Build/test/CI status and reproducible commands.
4. Architecture/documentation contradictions.
5. Missing design decisions and dependency/platform risks.
6. Top five actionable tasks with TODO IDs, dependency order, and acceptance criteria.

Do not edit files during this audit. Do not invent test results or claim planned functionality exists. End with the smallest recommended next implementation slice.
