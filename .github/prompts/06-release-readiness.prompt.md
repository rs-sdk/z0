# Prompt: z0 Release Readiness Review

Perform a no-edit release audit against `COMPATIBILITY.md`, `SECURITY.md`, `PERFORMANCE.md`, and `PLAN.md`.

Check build/test health, supported platform matrix, dependency/license audit, registry/auth handling, archive extraction, lifecycle-script policy, runtime permissions, cache integrity/recovery, lockfile reproducibility, SBOM/provenance/signing, compatibility reports, benchmark artifacts, docs, migration/rollback, and known issues.

Classify every finding as release blocker, high, medium, low, or informational. Cite code paths and test evidence. Do not infer compliance from documentation alone. Provide a go/no-go recommendation and prioritized remediation tasks.
