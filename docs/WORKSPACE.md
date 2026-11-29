# Project and Workspace Discovery

Status: implemented by Z0-004 (`z0-workspace` crate). `z0 doctor` exposes the
results (`project:`, `workspace members:` lines; `project_root`,
`workspace_members`, `project_error` fields in `--json` output).

## Project roots

A **project root** is the nearest ancestor directory of the working
directory that contains `package.json` and/or `pyproject.toml`. Both
manifests may coexist in one directory (polyglot projects); both are
reported.

- Only the *nearest* root is returned — a nested manifest shadows its
  parent, matching package-manager behavior for nested projects.
- A directory without manifests yields no project (`project: none`).
- Returned paths are canonicalized, so symlinked directories resolve to
  their real location.

## npm workspaces

When the root `package.json` declares `workspaces`, member directories are
expanded relative to the root:

```json
{ "workspaces": ["packages/*", "apps/**"] }
```

Both forms are accepted: a plain array, or an object with a `packages`
array (`"workspaces": { "packages": [...] }`).

Glob syntax:

- `*` and `?` match within a single path segment.
- `**` as a full segment matches any depth, including zero directories.
- Literal segments match exactly.
- `node_modules` and dot-directories are never traversed.

A matched directory is a member only if it contains its own `package.json`.
The root itself is excluded. Results are deduplicated by canonical path
(symlinked members cannot appear twice) and sorted for deterministic
output.

Malformed `package.json` is a `VALIDATION_ERROR` (exit `4`); unreadable
files map to `OPERATION_ERROR`/`PERMISSION_ERROR` per `docs/CLI.md`.
`z0 doctor` surfaces discovery failures in `project_error` instead of
failing.

## Python workspaces

`pyproject.toml` projects report their root only. There is no
Python-standard workspace manifest yet; when a convention is adopted (e.g.
uv/PEP 735 workspaces) it will be added here without changing the
`ProjectRoot` shape.
