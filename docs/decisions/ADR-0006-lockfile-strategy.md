# ADR-0006: Lockfile strategy

Status: accepted (Z0-016)
Date: 2026-11-29

## Context

z0 must produce reproducible installs for both npm and Python ecosystems
(`COMPATIBILITY.md`, `PLAN.md` "first lockfile design and reproducibility
tests"). `COMPATIBILITY.md` explicitly warns: "Do not assume one shared
lockfile format can represent every ecosystem detail losslessly." npm's
`package-lock.json` and Python's `uv.lock`/`requirements.txt --hashes`
encode genuinely different graphs (npm's physical `node_modules` tree vs.
Python's marker/extras-aware resolution).

## Decision

### One native file: `z0.lock`

A single TOML file at the project root, named `z0.lock`, with per-ecosystem
sections. Polyglot projects (both `package.json` and `pyproject.toml`)
share one file; each ecosystem's section is independent.

Rationale: one file means one atomic write, one version, one `--frozen`
check, and no cross-file consistency problem. Per-ecosystem sections
inside it preserve ecosystem-specific semantics (npm tree/depth flags,
Python markers/extras) without forcing a lossy common denominator.

### Envelope

```toml
schema_version = 1

[npm]
[[npm.packages]]
name = "left-pad"
version = "1.3.0"
source = "registry"
resolved = "https://registry.npmjs.org/left-pad/-/left-pad-1.3.0.tgz"
integrity = "sha512-..."
dependencies = { "dep" = "^1.0.0" }   # declared specs, sorted
dev = false
optional = false
peer = false
alias_of = "real-name"                # only for npm: aliases

[python]
requires_python = ">=3.9"             # project constraint, optional
[[python.packages]]
name = "requests"
version = "2.32.3"                    # normalized PEP 440
source = "registry"                   # registry | url | local
url = "https://files.pythonhosted.org/...whl"
hashes = ["sha256:..."]               # acceptable artifact digests
requires_python = ">=3.8"             # package's own constraint
[[python.packages.dependencies]]
name = "certifi"
specifier = ">=2017.4.17"
marker = "python_version >= '3.6'"    # optional
extra = "security"                    # optional: pulling extra
```

- `schema_version` is a top-level integer. It is the **only** version that
  gates readability.
- Package entries are a **flat sorted set**, not a tree. npm's nested
  `node_modules` layout is an install detail, not resolution data; z0
  records the resolved graph (name/version/source/integrity + declared
  dependency specs) and lets the installer lay it out.
- Integrity is stored as strings in the same formats registries emit
  (SRI `algo-base64` for npm `dist.integrity`, `algo:hex` digest list for
  Python) — parsed/validated via `z0-cache::Digest` where used.
- **No credentials, tokens, or environment-specific absolute paths** in
  the lockfile (`SECURITY.md`). Local/path dependencies record a
  project-relative path only.
- **No timestamps and no generator version** inside the file: the lockfile
  must be byte-reproducible for identical resolution inputs.

### Deterministic serialization

`z0-lockfile` guarantees: identical resolution content → identical bytes,
regardless of construction order.

- `schema_version` first, then `[npm]` then `[python]` (fixed section
  order).
- Package arrays sorted by canonical key before serialization:
  npm `(name, version, resolved)`, Python `(name, version, url)`.
- Within entries, fields emit in schema order; dependency maps are
  `BTreeMap` (sorted); Python dependency edges sort by
  `(name, specifier, marker, extra)`.
- UTF-8, LF line endings, trailing newline, via `toml::to_string`.
- Unknown keys are rejected on read (`deny_unknown_fields`) — see
  migration policy for why this is safe.

### Schema versioning and migration

- `schema_version` starts at `1`. **Any** format change — field add,
  remove, rename, or semantic change — bumps it. There are no
  "minor" versions; a single integer keeps the rule simple and prevents
  the silent-field-dropping failure mode where an old reader rewrites a
  file and loses data it didn't understand.
- Readers accept versions in `[MIN_SUPPORTED, CURRENT]`. Older versions
  are migrated forward through a registered migration chain
  (`u32 -> u32` steps over the raw TOML value, before typed decoding).
- Newer-than-`CURRENT` files are rejected with `VALIDATION_ERROR` and a
  hint to upgrade z0 — never silently ignored or partially read.
- Writers always emit `CURRENT`. There is no "write in old format"
  option.
- At v1 the migration chain is empty; the machinery and its tests exist
  so the first real migration (v1→v2) has a tested path.

### Interop is a separate concern

`z0.lock` is the native canonical format. Import/export of
`package-lock.json` (v3) and Python formats (`uv.lock`,
`requirements.txt --hashes`) are converter tasks layered on top — they
translate at the boundary and never leak ecosystem-specific shapes into
`z0.lock`. This mirrors ADR-0003's separation of storage from semantics.

## Alternatives considered

- **Adopt `package-lock.json` as canonical for JS**: rejected — it cannot
  represent Python, and its `packages` tree encodes npm's install layout,
  not just resolution. We still must *import* it (compat requirement).
- **One shared package model across ecosystems**: rejected per
  `COMPATIBILITY.md` — markers/extras vs. peer/dev/optional trees do not
  map losslessly.
- **JSON instead of TOML**: rejected — TOML is human-editable/diffable
  (lockfiles get reviewed in PRs), matches `z0.toml`, and `toml` is
  already a workspace dependency.
- **Content-hash the whole file / embed generator version**: rejected —
  breaks byte-reproducibility across tool versions; freshness is enforced
  by re-resolution comparison, not self-description.

## Consequences

- `z0-lockfile` crate owns the envelope, entry types, canonical
  serializer, migration machinery, and atomic write.
- Resolver work (Z0-014/015 crates) produces the data; a later task wires
  resolution → lockfile write and `--frozen` verification.
- The first schema change requires writing the first real migration —
  the machinery is already tested with synthetic migrations.
