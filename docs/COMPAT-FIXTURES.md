# Compatibility Fixtures and Results

Status: implemented by Z0-006 (`z0-compat` crate + `fixtures/compat/`).

This document defines the conventions for compatibility fixtures and the
machine-readable results schema produced by the `z0-compat` harness. It
implements the fixture side of the conformance policy in
`COMPATIBILITY.md` §10–11.

## Fixture layout

```text
fixtures/compat/
  <fixture-id>/
    fixture.toml      # manifest (required)
    <source files>    # anything the manifest's `entry` needs
```

Each fixture is one directory containing a `fixture.toml` manifest and its
inputs. Fixture ids are unique across the tree and use `[a-zA-Z0-9._-]`.

## Manifest schema (version 1)

```toml
schema_version = 1
id = "js-basic"
kind = "javascript"          # see kinds below
entry = "main.js"            # path relative to the fixture dir
description = "What this exercises."
notes = "Optional reviewer notes."
```

| Field | Required | Rules |
|---|---|---|
| `schema_version` | yes | Must be `1`; other versions are rejected |
| `id` | yes | Unique, `[a-zA-Z0-9._-]` only |
| `kind` | yes | One of the kinds below |
| `entry` | yes | Relative path inside the fixture dir; must exist; no `..` or absolute paths |
| `description` | no | Human-readable purpose |
| `notes` | no | Known gaps / reviewer notes |

Unknown manifest fields are rejected (`deny_unknown_fields`).

### Kinds

| `kind` | Surface | Current fixture |
|---|---|---|
| `javascript` | ECMAScript execution | `js-basic` |
| `tsx` | TypeScript/TSX transformation | `tsx-transform` |
| `web-api` | Web-standard APIs | `web-api-fetch` |
| `node-api` | Node.js builtins/compat | `node-api-fs` |
| `python-packaging` | Python packaging metadata/layout | `python-packaging` |

## Running the harness

```bash
cargo run -p z0-compat -- --list                 # list fixtures
cargo run -p z0-compat                           # human-readable report
cargo run -p z0-compat -- --json                 # machine-readable report
cargo run -p z0-compat -- --fixtures DIR         # explicit fixture root
```

The harness finds `fixtures/compat` by walking ancestors of the working
directory; `--fixtures` overrides.

## Results schema (version 1)

`--json` emits the standard z0 envelope (`schema_version: 1`, `ok`,
`data`/`error`) where `data` is:

```json
{
  "results": [
    {
      "fixture": "js-basic",
      "kind": "javascript",
      "status": "unsupported",
      "reason": "no JavaScript runtime implemented yet (see PLAN.md runtime phases)",
      "duration_ms": 0
    }
  ],
  "summary": { "total": 5, "passed": 0, "failed": 0, "unsupported": 5, "errors": 0 }
}
```

`status` is one of `passed`, `failed`, `unsupported`, `error`.
`reason` is present for every non-`passed` status.

## Placeholder execution policy

Until runtime backends exist, the executor validates every fixture and
reports `unsupported` with a reason naming the missing backend. This is
deliberate: fixtures must never report `passed` without a real execution
evidence path. When runtimes land (PLAN.md P2–P4), per-kind executors plug
into `z0_compat::execute` and `passed`/`failed` become meaningful. A failed
*expectation* is `failed`; a harness/backend crash is `error`.

## Error behavior

- Missing fixtures dir → `OPERATION_ERROR`, exit `6`.
- Empty fixtures dir → `OPERATION_ERROR`, exit `6`.
- Invalid manifest (bad TOML, wrong `schema_version`, bad `id`, traversal
  or missing `entry`, unknown fields) → `VALIDATION_ERROR`, exit `4`, and
  the run aborts before any results are produced.
- Unknown CLI option/argument → `USAGE_ERROR`, exit `2`.
