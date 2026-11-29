# BENCH.md — Benchmark Harness Contract

`z0-bench` is the Phase 0 benchmark harness. It executes versioned fixture
manifests, records wall-clock timings under controlled cache modes, verifies
correctness on every repetition, and emits a machine-readable report through
the shared JSON envelope (`schema_version: 1`).

This document defines the fixture format, modes, statistics, and result
schema. Methodology requirements (baselines, repetitions, environment
recording, regression policy) live in `PERFORMANCE.md` and are not restated
here.

## Commands

```
z0-bench [--fixtures DIR] [--mode cold|warm|both] [--repetitions N]
         [--json] [--list]
```

| Flag | Meaning |
| ---- | ------- |
| `--fixtures DIR` | Fixtures root. Default: `fixtures/bench` in the cwd or nearest ancestor. |
| `--mode MODE` | `cold`, `warm`, or `both` (default `both`). |
| `--repetitions N` | Repetitions per (fixture, mode) series. Overrides manifest `repetitions`; default 5. Must be ≥ 1. |
| `--json` | Machine-readable report on stdout; diagnostics on stderr. |
| `--list` | Print discovered fixture ids and exit. |
| `--selftest` | Hidden flag used by `program = "self"` workloads; prints `z0-bench selftest ok` and exits 0. |

Exit codes follow `docs/CLI.md`: `0` success, `2` usage, `4` invalid
manifest, `6` missing/unreadable fixtures dir.

## Fixture layout

```
fixtures/bench/<id>/
  bench.toml      # manifest (required)
  ...             # workload inputs (any files)
```

`<id>` must match the manifest `id` and use only `[a-zA-Z0-9._-]`.

### Manifest schema (version 1)

```toml
schema_version = 1            # required; must be 1
id = "my-fixture"             # required; unique, charset above
description = "..."           # optional
repetitions = 3               # optional; overridden by --repetitions

[workload]
kind = "files-hash"           # or "command"

# only for kind = "command":
program = "self"              # PATH lookup, or "self" for z0-bench itself
args = []                     # optional arguments

# only for kind = "command":
[expect]
exit_code = 0                 # optional required exit code
stdout_contains = "ok"        # optional required stdout substring
```

Unknown fields are rejected (`deny_unknown_fields`). `expect` is invalid for
`files-hash` workloads.

### Workloads

- **`files-hash`** — recursively reads every regular file in the fixture
  directory (sorted for determinism), computes FNV-1a 64-bit hashes
  (non-cryptographic; integrity smoke check only), and writes `hashes.txt`
  into the state directory. Reports `files_scanned`/`bytes_scanned`.
- **`command`** — spawns `program` per repetition with `args`, working
  directory = fixture dir, `Z0_BENCH_STATE` = the series state directory,
  stdout piped, stderr discarded. `program = "self"` re-invokes the harness
  binary with `--selftest` — portable across platforms for smoke tests.

### Cache modes

Each (fixture, mode) series gets a fresh temporary state directory:

- **`cold`** — the state directory is emptied before *every* repetition.
  Measures cold-cache / no-reuse behavior.
- **`warm`** — the state directory persists across repetitions. Measures
  warm-cache / reuse behavior.

State directories are removed after the run; `state_dir` in each result
records the path used (for reproduction during the run).

## Correctness

Every repetition is verified, not just timed:

- `files-hash` fails if the fixture contains no files or any I/O error
  occurs (I/O errors are `error`, not `failed`).
- `command` fails when `expect` is unmet (exit code or stdout substring).

Verdicts: `passed` (all reps clean), `failed` (≥1 rep missed expectations),
`error` (harness/execution error — e.g. spawn failure, aborted series).

A completed run always exits `0` with `ok: true`; check `summary.failed` /
`summary.errors` or per-result `correctness` — correctness is data, not an
envelope error. Envelope `ok: false` means the harness itself failed
(bad manifest, missing dir, invalid flags).

## Result schema (`data` payload)

```json
{
  "metadata": {
    "tool": "z0-bench",
    "version": "0.1.0",
    "os": "macos", "arch": "x86_64", "family": "unix"
  },
  "results": [
    {
      "fixture": "files-hash-smoke",
      "mode": "cold",
      "workload": "files-hash",
      "repetitions": 3,
      "times_ms": [1.464, 1.587, 1.704],
      "median_ms": 1.587, "min_ms": 1.464, "max_ms": 1.704,
      "mean_ms": 1.585,
      "correctness": "passed",
      "files_scanned": 4, "bytes_scanned": 123,
      "state_dir": "/tmp/.../files-hash-smoke-cold"
    }
  ],
  "summary": { "runs": 4, "passed": 4, "failed": 0, "errors": 0 }
}
```

Statistics are computed over per-repetition wall times in milliseconds.
`median_ms` uses nearest-rank on the sorted samples. This is the Phase 0
subset of `PERFORMANCE.md` §4 metadata; richer environment capture (CPU
model, memory, storage, cache hit rates) arrives with real workloads.

## Smoke fixtures

- `files-hash-smoke` — recursive hashing over a small source tree.
- `command-smoke` — `program = "self"` process spawn with `expect` checks.

These exist to prove the harness end-to-end; they are not performance
baselines. Real workload fixtures arrive with the subsystems they measure.
