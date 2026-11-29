# ADR-0004: `z0.toml` Responsibilities and Precedence

- Status: Accepted
- Date: 2026-11-29
- Task: Z0-009

## Context

z0 needs a first-class configuration file for z0-specific behavior, but
`package.json` and `pyproject.toml` already own dependency and project
metadata for their ecosystems. Without an explicit boundary, `z0.toml`
risks becoming a competing manifest with ambiguous precedence, or a dumping
ground that duplicates ecosystem settings.

## Decision

`z0.toml` configures **z0 tool behavior only**. It must never redeclare
dependency, script, or project metadata owned by `package.json` or
`pyproject.toml`. Where a concern could exist in both, the ecosystem
manifest wins for ecosystem semantics; `z0.toml` may only hold z0-specific
policy that references, but does not duplicate, those declarations.

### Precedence (lowest to highest)

1. Global layer: `$XDG_CONFIG_HOME/z0/z0.toml` or `$HOME/.config/z0/z0.toml`
   (Unix); `%APPDATA%/z0/z0.toml` (Windows).
2. Ancestor project layers, farthest to nearest `z0.toml`.
3. CLI flags (highest; per-command, defined in `docs/CLI.md`).

Environment-variable overrides will slot between layers 2 and 3 when
defined. Within `z0.toml` layers, tables merge recursively; scalars and
arrays are replaced by higher-precedence layers.

### v1 key schema

The initial schema is deliberately small — each key maps to a named
subsystem and may be extended only via ADR:

| Key | Type | Purpose | Subsystem |
|---|---|---|---|
| `log.level` | `error\|warning\|info\|debug\|trace` | Default diagnostic verbosity | diagnostics (Z0-002) |
| `cache.dir` | path string | Override the global content-addressed cache directory | cache (Z0-011) |
| `network.offline` | boolean | Require offline mode for registry/network access | transport (Z0-010) |
| `shell.prefer` | `auto\|bash\|zsh\|fish\|pwsh\|powershell\|cmd` | Preferred shell for task execution | process/shell (Z0-037) |

Value *kinds* are validated structurally today (table vs leaf); enum and
type checks land with the typed config layer that consumes each key.

### Examples

```toml
# ~/.config/z0/z0.toml — user-wide defaults
[log]
level = "warning"

[network]
offline = false
```

```toml
# repo/z0.toml — project overrides (wins over ancestors and global)
[cache]
dir = ".z0/cache"        # project-local cache override

[shell]
prefer = "bash"
```

Keys such as `dependencies`, `scripts`, or `name` are **not** valid
`z0.toml` keys: they belong to `package.json`/`pyproject.toml` and produce
"unknown configuration key" warnings.

## Alternatives

- **Empty `z0.toml` forever / config only via flags and env:** rejected —
  cross-platform defaults (cache location, offline mode, shell preference)
  need a persistent, project-scoped home.
- **Full manifest replacement:** rejected — duplicates ecosystem semantics
  and breaks the "standard manifests remain first-class" product rule.
- **Per-ecosystem config sections (`[javascript]`, `[python]`):** deferred —
  no z0-specific JS/Python setting has a demonstrated need yet; add via ADR
  when one does.

## Consequences

- `z0-config`'s schema is now the v1 set above; new keys require an ADR or
  explicit spec update (per `PLAN.md` change control).
- Precedence is documented in `docs/CONFIG.md` and enforced by layer
  ordering; CLI-flag precedence is per-command.
- Ecosystem manifests stay authoritative; z0 never merges dependency
  declarations across file types.
