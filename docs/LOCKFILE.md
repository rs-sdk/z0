# z0.lock — Lockfile Format

Status: implemented by Z0-016 (`z0-lockfile` crate). Strategy and
rationale: `docs/decisions/ADR-0006-lockfile-strategy.md`.

`z0.lock` is z0's native lockfile: one TOML file per project root that
records the resolved package graph for every ecosystem the project uses.
Standard manifests (`package.json`, `pyproject.toml`) remain authoritative
inputs — the lockfile records resolution *output*, not declared intent.

## File location and shape

- Path: `<project_root>/z0.lock` ([`LOCKFILE_NAME`]).
- Format: TOML, UTF-8, LF line endings, trailing newline.
- Top level: `schema_version` plus optional `[npm]` and `[python]`
  sections. A polyglot project locks both ecosystems in one file.

```toml
schema_version = 1

[[npm.packages]]
name = "react"
version = "19.0.0"
source = "registry"
resolved = "https://registry.npmjs.org/react/-/react-19.0.0.tgz"
integrity = "sha512-..."
dependencies = { loose-envify = "^1.1.0" }

[python]
requires_python = ">=3.9"

[[python.packages]]
name = "requests"
version = "2.32.3"
source = "registry"
requires_python = ">=3.8"

[[python.packages.artifacts]]
kind = "wheel"
url = "https://files.pythonhosted.org/...whl"
hash = "sha256:..."

[[python.packages.dependencies]]
name = "certifi"
specifier = ">=2017.4.17"
```

> Note: `dependencies` maps serialize as `[npm.packages.dependencies]`
> sub-tables in real output; the inline form above is shorthand.

## Schema versioning

- `schema_version` is the only version gate. `CURRENT_SCHEMA_VERSION = 1`,
  `MIN_SUPPORTED_SCHEMA_VERSION = 1`.
- **Any** format change bumps the integer — there are no minor versions.
- Readers accept `[MIN_SUPPORTED, CURRENT]`, migrating older documents
  forward through registered `Migration` steps over the raw TOML value.
- Newer-than-supported files fail with `VALIDATION_ERROR` (exit 4) and an
  "upgrade z0" hint — never partially read.
- Older-than-supported files fail with `VALIDATION_ERROR` and a
  "regenerate" hint.
- Unknown keys are rejected (`deny_unknown_fields`): because any field
  addition bumps `schema_version`, an unknown key in a known version means
  corruption or foreign tooling, not forward compatibility.
- Writers always emit `CURRENT_SCHEMA_VERSION`.

## Deterministic serialization

Identical resolution content produces byte-identical output regardless of
construction order:

- `schema_version` first, then `[npm]`, then `[python]`.
- npm packages sort by `(name, version, resolved)`.
- Python packages sort by `(name, version, first-artifact-url)`;
  artifacts sort by `(kind, url, hash)` with wheels before sdists;
  dependency edges sort by `(name, specifier, marker, extra)`.
- `dependencies` maps are `BTreeMap` (sorted keys).
- Default/false/empty fields are omitted (`dev`, `optional`, `peer`,
  `resolved`, `integrity`, `alias_of`, empty collections).
- No timestamps, no generator version — freshness is enforced by
  re-resolution comparison, not self-description.

## Integrity and secrets

- npm `integrity` stores the registry SRI string (`algo-base64`);
  Python artifact `hash` stores `algo:hex` digests compatible with
  `z0-cache`'s `Digest` rendering.
- **No credentials, tokens, or absolute machine-specific paths** may
  appear in the lockfile (`SECURITY.md`). `source = "local"` entries
  record project-relative paths only.
- `resolved`/`url` fields carry registry/artifact locations; tokens
  belong in transport config, never here.

## Writes

`Lockfile::write_atomic` writes via temp file in the same directory +
fsync + rename + directory fsync — a crash cannot leave a half-written
`z0.lock`. `Lockfile::read`/`parse` is the read path; both return
`AppError` (`VALIDATION_ERROR` for schema problems, `OPERATION_ERROR`
for I/O).

## Interop

`z0.lock` is canonical for z0. Import/export of `package-lock.json`
(npm) and `uv.lock`/`requirements.txt --hashes` (Python) are boundary
converters — they translate ecosystem formats at the edge and never leak
ecosystem shapes into `z0.lock`. Resolver → lockfile wiring and
`--frozen` install verification land with the install pipeline.
