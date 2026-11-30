# Python packaging metadata (`z0-python`)

Prototype (Z0-015): PEP 440 versions, PEP 508 requirements + environment
markers, wheel filename/tag compatibility, and the PyPI JSON-API model.
Built on `pep440_rs` 0.7 / `pep508_rs` 0.9 (PyO3 ecosystem, MIT/Apache)
rather than hand-rolled parsers — PEP 440/508 edge cases are subtle and
already battle-tested there.

## PEP 440 (`Version`, `VersionSpecifiers`)

Re-exported from `pep440_rs`: full PEP 440 parsing (epoch `!`,
pre/dev/post releases, local versions) and specifier matching
(`~=`, `==`/`!=` incl. `.*` wildcards and implicit padding, `<=`, `>=`,
`<`, `>`, `===`, comma-AND sets).

**Prerelease policy is the caller's job**, matching `packaging`:
`VersionSpecifiers::contains` does raw operator matching; use
`pypi::max_satisfying` (or equivalent) to exclude prereleases unless the
specifier mentions one.

## PEP 508 (`Requirement`, markers, extras)

- `parse_requirement("requests[security] >=2.8.1 ; python_version > '3.8'")`
  → `Requirement` with `name`, `extras`, `version_or_url`
  (`VersionSpecifier` set or direct-URL `Url`), `marker` tree.
- `req.evaluate_markers(&env, &extras)` — `extras` are the extras
  requested of the *requiring* package (`extra == "…"` markers).
- `MarkerEnvironment` built via `MarkerEnvironmentBuilder` (all marker
  variables: `python_version`, `python_full_version`, `sys_platform`,
  `os_name`, `platform_machine`, `implementation_*`, `platform_*`).
- Grammar note: unary `not` is **not** part of PEP 508 (only `not in`);
  `pep508_rs` rejects it, matching `packaging`.

## Wheel tags (`wheel`)

- `parse_wheel_filename("dist-ver[-build]?-pytag-abitag-plattag.whl")`
  validates components: PEP 440 version, digit-leading build tag,
  non-empty `.`-separated tag sets.
- `InterpreterTags::accepts(&wheel)` — cartesian-product semantics:
  each tag position must intersect the interpreter's set, **plus the
  abi3 forward-compat rule**: a `cp3N-abi3` wheel is accepted by any
  `cp3M` interpreter with `M >= N`.
- `InterpreterTags::pure_python()` covers `py3-none-any` wheels.
- Generating a *real* interpreter's full tag list (abi3 fallbacks,
  `py30`-style tags, platform tag enumeration) is runtime/platform work —
  not in this prototype.

## PyPI JSON (`pypi`)

`PypiResponse` models `/pypi/{name}/json`: `info` (name, version,
`requires_python`, `requires_dist`, `provides_extra`), `releases` and
`urls` file lists with `filename`, `packagetype`, `url`, `hashes`
(sha256/sha512/blake2b/md5), per-file `requires_python`/`requires_dist`.

Helpers:

- `version_satisfies(spec, &Version)` — `requires_python` checks.
- `parse_specifiers` / `max_satisfying` — PEP 440 spec sets + highest
  compatible version with prerelease policy.
- `applicable_requires_dist(specs, &env, &extras)` — parses each
  `requires_dist` entry and keeps marker-applicable ones for the given
  extras; unparseable entries are errors, not silent drops.

## Not in scope (later tasks)

- Transitive resolution + conflict handling — Z0-017 (shared with npm).
- Lockfile — Z0-016. sdist building, `pyproject.toml` build backends,
  installed-layout/tag generation — runtime tasks.
- Simple-API (PEP 691/658) and index mirrors — transport composition.
