# Configuration — `z0.toml`

Status: machinery implemented by Z0-003; the v1 key schema and precedence
rules are finalized by ADR-0004
(`docs/decisions/ADR-0004-z0-toml-responsibilities.md`). Standard ecosystem
manifests (`package.json`, `pyproject.toml`) remain authoritative for
dependency and project metadata — `z0.toml` configures z0 tool behavior
only and must not redeclare ecosystem keys such as `dependencies` or
`scripts`.

## Layers and precedence

Configuration is read from layered `z0.toml` files, lowest to highest
precedence:

1. **Global** — platform config directory:
   - Unix: `$XDG_CONFIG_HOME/z0/z0.toml`, falling back to
     `$HOME/.config/z0/z0.toml`
   - Windows: `%APPDATA%/z0/z0.toml`, falling back to
     `%USERPROFILE%/.config/z0/z0.toml`
2. **Ancestor project files** — every `z0.toml` found while walking from the
   filesystem root down toward the working directory. Farther ancestors are
   lower precedence; the nearest `z0.toml` wins.

When the same key is set in multiple layers, the higher-precedence layer
wins. Tables merge recursively; scalar and array values are replaced (arrays
are not concatenated). CLI flags outrank all file layers; environment
overrides will sit between project layers and CLI flags (ADR-0004).

`z0 doctor` reports the discovered layer paths (`config:` line in human
output, `config_files` array in `--json` output).

## Schema (v1, per ADR-0004)

The schema is expressed as dotted key paths. v1 accepts exactly:

| Key | Type | Purpose |
|---|---|---|
| `log.level` | `error\|warning\|info\|debug\|trace` | Default diagnostic verbosity |
| `cache.dir` | path string | Override the global cache directory |
| `network.offline` | boolean | Require offline mode for registry/network access |
| `shell.prefer` | `auto\|bash\|zsh\|fish\|pwsh\|powershell\|cmd` | Preferred shell for task execution |

Intermediate segments must be TOML tables; leaf values are not yet
type-checked (enum/type validation lands with the typed config consumers).
New keys are added only via ADR.

## Examples

```toml
# ~/.config/z0/z0.toml — user-wide defaults
[log]
level = "warning"
```

```toml
# repo/z0.toml — project layer wins over ancestors and global
[cache]
dir = ".z0/cache"

[shell]
prefer = "bash"
```

## Unknown keys

Keys outside the schema — including ecosystem keys such as `dependencies`
or `scripts`, which belong to `package.json`/`pyproject.toml` — produce a
warning diagnostic of the form:

```text
warning: unknown configuration key 'cache.size'
  = hint: z0.toml keys are defined by the z0 schema; see docs/CONFIG.md
```

Unknown subtrees report only their top-level key. Diagnostics are warnings,
not fatal errors, so config files written by newer z0 versions do not break
older binaries.

## Error behavior

- Malformed TOML → `CONFIG_ERROR`, exit code `3`, message includes the file
  path and the parser's line/column information.
- Unreadable file → `CONFIG_ERROR` (exit `3`), or `PERMISSION_ERROR`
  (exit `5`) when the OS denies access.
- Top-level value that is not a table → `CONFIG_ERROR`, exit `3`.

## Environment overrides

Environment-variable overrides are not implemented yet; precedence will be
CLI flags > environment > project layers > global layer, per ADR-0004.
