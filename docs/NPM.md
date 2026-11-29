# npm metadata and semver resolution (`z0-npm`)

Prototype (Z0-014): registry packument model + npm semver range engine +
dependency-spec resolution. Pure semantics — no transport, cache, or
extraction wired yet (those are `z0-net`/`z0-cache`/`z0-archive`).

## Semver ranges (`range::Range`)

`Range::parse(&str)` implements the node-semver grammar:

| Form | Example | Meaning |
|---|---|---|
| `*` / empty / `x` | `*` | any stable version (prereleases excluded) |
| exact / partial | `1.2.3`, `1.2`, `1`, `1.x`, `1.2.*` | `1.2` → `>=1.2.0 <1.3.0` |
| comparators | `>=1.2.3 <2.0.0` | AND within a set; `>= 1.2.3` (space) ok |
| tilde | `~1.2.3`, `~1.2`, `~1` | `~1.2` → `>=1.2.0 <1.3.0` |
| caret | `^1.2.3`, `^0.2.3`, `^0.0.3`, `^0` | leftmost-nonzero increment |
| hyphen | `1.2.3 - 2.3.4`, `1.2 - 2` | partial upper → `<next` |
| union | `<1.0.0 \|\| >=2.0.0` | OR of comparator sets |

- **Prerelease rule** (npm): a prerelease version only satisfies a set
  if a comparator in that set shares its `[major, minor, patch]` tuple
  and carries a prerelease. `Range::mentions_prerelease()` exposes this
  for candidate filtering.
- **Build metadata** (`+sha`) ignored, per semver spec — including in
  `Eq` comparisons (`semver::Version`'s `Eq` counts build; ours doesn't).
- Ordering uses `semver::Version` (full semver 2.0 precedence).

## Packuments (`packument::Packument`)

Serde model of the registry document: `name`, `dist-tags`,
`versions{version → {dependencies, optionalDependencies,
peerDependencies, devDependencies, bundleDependencies, engines, os, cpu,
deprecated, dist{tarball, integrity, shasum}}}`, `time`. Unknown fields
ignored (registry additions don't break parsing).

## Resolution (`resolve`)

```rust
let spec = DepSpec::parse("^4.17.0")?;
let resolved = resolve(&packument, &spec)?;   // → Resolved{version, tarball, integrity, shasum, deprecated}
let map = resolve_direct(&manifest_dependencies, |name| fetch_packument(name))?;
```

- `DepSpec` classes: `Range`, `Tag` (dist-tag), `Alias` (`npm:name@spec`),
  `Unsupported` (`file:`/`link:`/`workspace:`/git/URL — parsed, rejected
  at resolve time with `VALIDATION_ERROR`).
- `Range` resolution picks the **maximum** satisfying published
  version; prereleases are candidates only when the range mentions one.
- `Tag` resolution requires `dist-tags[tag]` → published version.
- `resolve_direct` handles flat `dependencies` maps incl. `npm:`
  aliases (recorded under the alias name, resolved against the real
  package). Transitive deps and the workspace graph are Z0-017.

## Not in scope (later tasks)

- Transitive dependency graph + dedup/peer resolution — Z0-017.
- `file:`/`link:`/`workspace:`/git/URL specs — later resolver tasks.
- Registry fetching itself — compose `z0-net` + this crate.
- Python PEP 440/508 — Z0-015 (`z0-python` crate).
