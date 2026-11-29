---
name: z0-compatibility
description: Design and audit JavaScript, TypeScript, JSX, Web API, Node.js, Python, and package-manager compatibility for z0 using explicit support tiers and conformance evidence.
---

# z0 Compatibility Engineering Skill

1. Read `COMPATIBILITY.md` and `CONTEXT.md`.
2. Identify the exact compatibility surface: syntax, runtime API, package behavior, native extension, lockfile, or platform ABI.
3. Define expected upstream behavior and a minimal fixture before implementation.
4. Classify the feature as Tier 1, Tier 2, Tier 3, fallback, or unsupported.
5. Add positive, negative, edge-case, and regression tests. Use Test262/WPT/CPython/Node suites where applicable and legally/practically appropriate.
6. Record deviations and supported version ranges.
7. Never conflate TS transpilation with type checking, Web APIs with Node APIs, or Python packaging with native compilation.
8. Generate a machine-readable result for compatibility changes and update the matrix.

A compatibility claim is complete only when the tests can reproduce it.
