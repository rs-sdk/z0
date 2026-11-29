# Configuration — `z0.toml`

Status: machinery implemented by Z0-003; the accepted key schema is
**provisional** and will be finalized by Z0-009. Standard ecosystem manifests
(`package.json`, `pyproject.toml`) remain authoritative for dependency and
project metadata — `z0.toml` is only for z0-specific settings.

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
are not concatenated).

`z0 doctor` reports the discovered layer paths (`config:` line in human
output, `config_files` array in `--json` output).

## Schema validation

The schema is expressed as dotted key paths (e.g. `cache.max_size`). A listed
path is a leaf; intermediate segments must be TOML tables. Until Z0-009 lands,
`Schema::provisional()` accepts **no keys**, so every key currently produces
a warning diagnostic of the form:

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

Environment-variable overrides are not implemented yet; they will be defined
together with the final schema in Z0-009.
