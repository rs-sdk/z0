# CLI Contract — `z0`

This document is the authoritative contract for the `z0` command-line
interface: naming, flags, help behavior, exit codes, and machine-readable
output. It covers **implemented** behavior only; planned commands are listed
separately and must not be treated as available.

Status: implemented by Z0-001. Schema version: `1`.

## 1. Executable and command naming

- Executable name: `z0` (Cargo package `z0-cli`, binary `z0`).
- Commands are lowercase single words (`doctor`, `version`, `help`).
  Multi-word commands, when added, use space-separated subcommands
  (`cache status`), never hyphens or camelCase.
- Subcommand and argument names use `kebab-case`.
- Arguments that take values use `<value>` in help; flags use `--kebab-case`.

## 2. Implemented commands

| Command | Aliases | Description |
|---|---|---|
| `z0 help [command]` | `z0 --help`, `z0 -h`, `z0` (no args) | Show general or command-specific help |
| `z0 version` | `z0 --version`, `z0 -V` | Print `z0 <version>` |
| `z0 doctor` | — | Print version and host platform diagnostics |

`z0 help <command>` accepts only implemented commands (`help`, `version`,
`doctor`); anything else is a usage error.

### Planned commands (not implemented)

`init`, `install`, `add`, `remove`, `update`, `run`, `exec`, `dev`, `build`,
`compile`, `test`, `check`, `lint`, `fmt`, `task`, `cache`, `publish` are
documented in `PRODUCT.md` as product goals. Invoking them today produces
`USAGE_ERROR` ("unknown command"). They will be added with their own
acceptance criteria; this contract will be extended, not rewritten.

## 3. Global flags

| Flag | Effect |
|---|---|
| `--json` | Emit a single versioned JSON document on stdout instead of human text |
| `--help`, `-h` | Show help (command-specific when a command is given) |
| `--version`, `-V` | Print version and exit |

Rules:

- Global flags may appear before or after the command token.
- `--version` takes precedence over `--help`, which takes precedence over an
  explicit command. `z0` with no arguments behaves like `z0 help`.
- `--json` is a standalone flag; `--json=true`-style values are not supported
  and are rejected as unknown options.
- Commands that take no arguments reject unexpected positional arguments.

## 4. Help behavior

- `z0 --help` prints general help: usage, global flags, implemented commands,
  and a pointer to `docs/CLI.md` and `PRODUCT.md`.
- `z0 <command> --help` and `z0 help <command>` print command-specific help.
- In `--json` mode, help is returned as `data.help` containing the same text.

## 5. Exit codes

| Code | Meaning |
|---|---|
| `0` | Success |
| `2` | Usage error (`USAGE_ERROR`) |
| `3` | Configuration error (`CONFIG_ERROR`) |
| `4` | Validation error (`VALIDATION_ERROR`) |
| `5` | Permission/policy error (`PERMISSION_ERROR`) |
| `6` | Operation failure (`OPERATION_ERROR`) |
| `70` | Internal error (`INTERNAL_ERROR`) |

Exit codes are stable and part of the public contract. New error classes get
new codes in the gaps or appended values; existing mappings never change.
Codes 1, 7–69, and 71+ are unassigned and reserved.

## 6. Machine-readable output (`--json`)

With `--json`, stdout contains exactly one JSON document and nothing else.
Human diagnostics are always written to stderr and never mixed into stdout.

Success envelope (schema version 1):

```json
{
  "schema_version": 1,
  "ok": true,
  "data": { }
}
```

Failure envelope:

```json
{
  "schema_version": 1,
  "ok": false,
  "error": {
    "code": "USAGE_ERROR",
    "exit_code": 2,
    "message": "unknown command 'bogus'",
    "hint": "Run `z0 --help` for usage."
  }
}
```

- `schema_version` versions the envelope shape; consumers must check it.
- `error.code` is a stable `SCREAMING_SNAKE_CASE` string from
  `z0_core::error::ErrorCode`.
- `error.exit_code` duplicates the process exit code for convenience.
- `error.hint` is optional and omitted when absent.
- `error.message` is actionable and passes through secret redaction
  (`token=…`, `password: …`, `Bearer …`, JSON `"key": "value"` forms are
  replaced with `***`). Redaction is best-effort defense-in-depth; callers
  must not place secrets into diagnostics.
- The process exit code always equals `error.exit_code` on failure and `0`
  on success, in both output modes.

### Implemented `data` payloads

| Command | `data` fields |
|---|---|
| `help` | `help` (string) |
| `version` | `version` (string) |
| `doctor` | `version`, `host_os`, `host_arch`, `status`, `config_files`, `project_root`, `workspace_members`, `project_error` |

## 7. Error behavior and diagnostics

All errors are represented internally as `z0_core::error::AppError` (stable
`ErrorCode` + message + optional hint) and rendered as structured
`z0_core::diagnostics::Diagnostic` values. Renderers apply secret redaction
(`token=…`, `password: …`, `Bearer …`, JSON `"key": "value"` forms → `***`)
in both formats.

- Unknown command → exit `2`, `USAGE_ERROR`, hint to run `z0 --help`.
- Unknown option → exit `2`, `USAGE_ERROR`.
- Unexpected positional argument → exit `2`, `USAGE_ERROR`.
- Unknown `z0 help <topic>` → exit `2`, `USAGE_ERROR`.

### Human diagnostics (stderr, default mode)

```text
error[USAGE_ERROR]: unknown command 'bogus'
  = hint: Run `z0 --help` for usage.
```

### JSON diagnostics (stderr, `--json` mode)

One JSON object per diagnostic line; stdout still carries only the result
envelope:

```json
{"severity":"error","code":"USAGE_ERROR","message":"unknown command 'bogus'","hint":"Run `z0 --help` for usage."}
```

Optional `span` (`{path, line, column}`) and `hint` fields are omitted when
absent. Internal trace events use the same level/severity vocabulary via
`z0_core::diagnostics::TraceEvent` (`error`, `warning`, `info`, `debug`,
`trace`) rendered by the same human/JSON renderers.
