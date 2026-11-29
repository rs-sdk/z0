# SECURITY.md — Security Model

## 1. Threat model

z0 processes untrusted package archives, registry metadata, project manifests, source code, build plugins, lifecycle scripts, native extensions, and potentially untrusted task commands. Protect developer credentials, host files, build integrity, and CI environments.

## 2. Package integrity

- Verify registry-provided integrity metadata and cryptographic digests.
- Validate archive paths before extraction; reject traversal, unsafe links, and unexpected file types.
- Use atomic installation and recover safely from interruption.
- Keep registry credentials out of logs, diagnostics, lockfiles, and cache keys.
- Make registry trust and TLS configuration explicit.

## 3. Lifecycle scripts and build hooks

- Define a deny/allow/approval policy for package install scripts.
- Show which package requests script execution and why.
- Support CI policy files and noninteractive failure when approval is needed.
- Never silently execute arbitrary package scripts with elevated privileges.

## 4. Runtime permissions

Design explicit capabilities for filesystem access, network access, subprocess execution, environment variables, and privileged operations. Permissions must be visible, auditable, and testable. Do not describe a runtime as sandboxed unless OS enforcement actually exists.

## 5. Cache security

- Content hashes identify immutable data, not user trust.
- Verify content on read or use a documented integrity policy.
- Prevent symlink/path traversal during materialization.
- Protect cache writes with per-key locks and atomic rename.
- Separate writable project data from immutable global blobs.
- Garbage collection must not delete referenced entries.

## 6. Secrets and diagnostics

Redact authorization headers, tokens, passwords, private keys, and configured sensitive environment values. Avoid dumping source code or full environment contents by default.

## 7. Supply chain

- Audit dependency licenses and vulnerabilities.
- Generate SBOM and release provenance.
- Sign release artifacts and publish checksums.
- Protect CI publishing credentials and use least privilege.
- Document reproducibility limits and native toolchain inputs.

## 8. Reporting

Provide a private security reporting route before public 1.0 release. Do not include secrets or exploit payloads in public issue templates.
