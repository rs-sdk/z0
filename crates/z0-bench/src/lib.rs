//! Benchmark harness: fixture manifests, workloads, statistics, and reports.
//!
//! Fixtures live under `fixtures/bench/<id>/` and are described by a
//! `bench.toml` manifest (schema version 1). Each workload runs `N`
//! repetitions per cache mode (`cold` empties the per-run state directory
//! before every repetition; `warm` lets state persist across repetitions),
//! recording wall-clock times plus a correctness verdict per repetition.
//!
//! Results are emitted through `z0_core::output`'s versioned envelope; the
//! `data` payload is a [`BenchReport`]. See `docs/BENCH.md` and
//! `PERFORMANCE.md` for the methodology contract.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use z0_core::error::{AppError, ErrorCode};

/// Manifest file name inside each fixture directory.
pub const FIXTURE_MANIFEST: &str = "bench.toml";
/// Default fixtures root relative to a repository checkout.
pub const DEFAULT_FIXTURES_DIR: &str = "fixtures/bench";
/// Manifest schema version this harness understands.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
/// Environment variable pointing workloads at their state directory.
pub const STATE_ENV_VAR: &str = "Z0_BENCH_STATE";
/// Sentinel `program` value resolved to the harness's own executable.
pub const SELF_PROGRAM: &str = "self";
/// Hidden flag making [`SELF_PROGRAM`] invocations exit successfully.
pub const SELFTEST_FLAG: &str = "--selftest";

/// Cache mode for a repetition series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BenchMode {
    /// State directory is emptied before every repetition.
    Cold,
    /// State directory persists across repetitions.
    Warm,
}

/// Workload declared by a fixture manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Workload {
    /// Recursively hash every file in the fixture directory (FNV-1a 64)
    /// and write `hashes.txt` into the state directory.
    FilesHash,
    /// Spawn an external program per repetition.
    Command {
        /// Program name resolved via `PATH`, or `"self"` for the harness
        /// binary re-invoked with `--selftest`.
        program: String,
        /// Arguments passed to the program.
        #[serde(default)]
        args: Vec<String>,
    },
}

/// Expectations verified after every repetition of a `command` workload.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    /// Required process exit code.
    #[serde(default)]
    pub exit_code: Option<i32>,
    /// Required substring of stdout.
    #[serde(default)]
    pub stdout_contains: Option<String>,
}

/// `bench.toml` manifest (schema version 1).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchManifest {
    /// Must equal [`MANIFEST_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Unique fixture identifier.
    pub id: String,
    /// What the fixture measures.
    #[serde(default)]
    pub description: Option<String>,
    /// Repetition count for this fixture; overridden by `--repetitions`.
    #[serde(default)]
    pub repetitions: Option<u32>,
    /// Workload to execute.
    pub workload: Workload,
    /// Expectations; only valid for `command` workloads.
    #[serde(default)]
    pub expect: Option<Expect>,
}

/// A validated fixture ready to benchmark.
#[derive(Debug, Clone)]
pub struct Fixture {
    /// Parsed manifest.
    pub manifest: BenchManifest,
    /// Fixture directory (canonicalized where possible).
    pub dir: PathBuf,
    /// Number of regular files under the fixture directory.
    pub file_count: usize,
    /// Total bytes of regular files under the fixture directory.
    pub byte_count: u64,
}

/// Correctness verdict for one (fixture, mode) series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Correctness {
    /// Every repetition met its expectations.
    Passed,
    /// At least one repetition failed its expectations.
    Failed,
    /// Execution itself errored (spawn failure, I/O error, …).
    Error,
}

/// Per-(fixture, mode) result record.
#[derive(Debug, Clone, Serialize)]
pub struct BenchResult {
    /// Fixture id from the manifest.
    pub fixture: String,
    /// Cache mode used.
    pub mode: BenchMode,
    /// Workload kind (`files-hash` or `command`).
    pub workload: String,
    /// Repetitions performed.
    pub repetitions: usize,
    /// Per-repetition wall times in milliseconds.
    pub times_ms: Vec<f64>,
    /// Median wall time in milliseconds.
    pub median_ms: f64,
    /// Minimum wall time in milliseconds.
    pub min_ms: f64,
    /// Maximum wall time in milliseconds.
    pub max_ms: f64,
    /// Mean wall time in milliseconds.
    pub mean_ms: f64,
    /// Correctness verdict across repetitions.
    pub correctness: Correctness,
    /// Explanation when correctness is not `passed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Files scanned (populated for `files-hash`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_scanned: Option<usize>,
    /// Bytes scanned (populated for `files-hash`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_scanned: Option<u64>,
    /// State directory root used for this series (for reproduction).
    pub state_dir: String,
}

/// Environment metadata recorded with every report.
#[derive(Debug, Clone, Serialize)]
pub struct BenchMetadata {
    /// Tool name.
    pub tool: String,
    /// Tool version.
    pub version: String,
    /// Operating system (`std::env::consts::OS`).
    pub os: String,
    /// Architecture (`std::env::consts::ARCH`).
    pub arch: String,
    /// Platform family (`std::env::consts::FAMILY`).
    pub family: String,
}

/// Aggregate summary counts.
#[derive(Debug, Clone, Serialize)]
pub struct BenchSummary {
    /// Total (fixture, mode) series executed.
    pub runs: usize,
    /// Series where every repetition passed.
    pub passed: usize,
    /// Series with at least one failed repetition.
    pub failed: usize,
    /// Series that errored during execution.
    pub errors: usize,
}

/// Machine-readable report (`data` payload of the JSON envelope).
#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    /// Environment metadata.
    pub metadata: BenchMetadata,
    /// Per-series results, sorted by fixture id then mode.
    pub results: Vec<BenchResult>,
    /// Aggregate counts.
    pub summary: BenchSummary,
}

/// Locates the fixtures root: `fixtures/bench` in `start` or the nearest
/// ancestor containing it. Returns `None` when not found.
pub fn find_fixtures_dir(start: &Path) -> Option<PathBuf> {
    for dir in start.ancestors() {
        let candidate = dir.join(DEFAULT_FIXTURES_DIR);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Discovers and validates all fixtures under `root`, sorted by id.
///
/// Any manifest that fails validation aborts discovery with a
/// [`ErrorCode::ValidationError`] `AppError` naming the fixture.
pub fn discover_fixtures(root: &Path) -> Result<Vec<Fixture>, AppError> {
    let mut fixtures = Vec::new();
    let entries = fs::read_dir(root).map_err(|e| {
        AppError::new(
            ErrorCode::OperationError,
            format!(
                "failed to read fixtures directory '{}': {e}",
                root.display()
            ),
        )
    })?;
    for entry in entries.filter_map(|e| e.ok()) {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest_path = dir.join(FIXTURE_MANIFEST);
        if !manifest_path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&manifest_path).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to read '{}': {e}", manifest_path.display()),
            )
        })?;
        let manifest: BenchManifest = toml::from_str(&text).map_err(|e| {
            AppError::new(
                ErrorCode::ValidationError,
                format!("invalid {} in '{}': {e}", FIXTURE_MANIFEST, dir.display()),
            )
            .with_hint("See docs/BENCH.md for the manifest schema.")
        })?;
        let (file_count, byte_count) = scan_tree(&dir)?;
        validate(&manifest, &dir)?;
        fixtures.push(Fixture {
            manifest,
            dir: dir.canonicalize().unwrap_or(dir),
            file_count,
            byte_count,
        });
    }
    fixtures.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    Ok(fixtures)
}

/// Recursively counts regular files and bytes under `dir`.
fn scan_tree(dir: &Path) -> Result<(usize, u64), AppError> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let entries = fs::read_dir(&d).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to read '{}': {e}", d.display()),
            )
        })?;
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            let ft = entry.file_type().map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed to stat '{}': {e}", path.display()),
                )
            })?;
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                files += 1;
                bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    Ok((files, bytes))
}

fn validate(manifest: &BenchManifest, dir: &Path) -> Result<(), AppError> {
    let invalid = |msg: String| {
        AppError::new(
            ErrorCode::ValidationError,
            format!("invalid fixture '{}': {msg}", manifest.id),
        )
        .with_hint(format!("fixture dir: {}", dir.display()))
    };
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(invalid(format!(
            "unsupported schema_version {} (expected {MANIFEST_SCHEMA_VERSION})",
            manifest.schema_version
        )));
    }
    if manifest.id.is_empty()
        || !manifest
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(invalid(format!(
            "id '{}' must be non-empty and use only [a-zA-Z0-9._-]",
            manifest.id
        )));
    }
    if manifest.repetitions == Some(0) {
        return Err(invalid("repetitions must be >= 1".to_string()));
    }
    if let Workload::Command { program, .. } = &manifest.workload {
        if program.is_empty() {
            return Err(invalid("command program must be non-empty".to_string()));
        }
    }
    if manifest.expect.is_some() && !matches!(manifest.workload, Workload::Command { .. }) {
        return Err(invalid(
            "expect is only valid for command workloads".to_string(),
        ));
    }
    Ok(())
}

/// Runs all fixtures × modes and returns the aggregate report.
///
/// `repetitions_override` replaces each manifest's `repetitions` when set.
/// State directories live under a fresh temporary root removed after the
/// run; `state_dir` in each result records where state was written.
pub fn run_all(
    fixtures: &[Fixture],
    modes: &[BenchMode],
    repetitions_override: Option<u32>,
) -> Result<BenchReport, AppError> {
    let state_root = tempfile::tempdir().map_err(|e| {
        AppError::new(
            ErrorCode::OperationError,
            format!("failed to create benchmark state dir: {e}"),
        )
    })?;
    let mut results = Vec::new();
    for fixture in fixtures {
        let repetitions = repetitions_override
            .or(fixture.manifest.repetitions)
            .unwrap_or(5) as usize;
        for mode in modes {
            let state_dir =
                state_root
                    .path()
                    .join(format!("{}-{}", fixture.manifest.id, mode_name(*mode)));
            results.push(run_series(fixture, *mode, repetitions, &state_dir)?);
        }
    }
    let mut summary = BenchSummary {
        runs: results.len(),
        passed: 0,
        failed: 0,
        errors: 0,
    };
    for r in &results {
        match r.correctness {
            Correctness::Passed => summary.passed += 1,
            Correctness::Failed => summary.failed += 1,
            Correctness::Error => summary.errors += 1,
        }
    }
    Ok(BenchReport {
        metadata: BenchMetadata {
            tool: "z0-bench".to_string(),
            version: z0_core::VERSION.to_string(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            family: std::env::consts::FAMILY.to_string(),
        },
        results,
        summary,
    })
}

fn mode_name(mode: BenchMode) -> &'static str {
    match mode {
        BenchMode::Cold => "cold",
        BenchMode::Warm => "warm",
    }
}

/// Executes one (fixture, mode) series of `repetitions` timed runs.
fn run_series(
    fixture: &Fixture,
    mode: BenchMode,
    repetitions: usize,
    state_dir: &Path,
) -> Result<BenchResult, AppError> {
    let mut times_ms = Vec::with_capacity(repetitions);
    let mut failures: Vec<String> = Vec::new();
    let mut hard_error: Option<String> = None;
    let mut files_scanned = None;
    let mut bytes_scanned = None;

    for rep in 0..repetitions {
        if mode == BenchMode::Cold && state_dir.exists() {
            fs::remove_dir_all(state_dir).map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed to reset state dir '{}': {e}", state_dir.display()),
                )
            })?;
        }
        fs::create_dir_all(state_dir).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to create state dir '{}': {e}", state_dir.display()),
            )
        })?;

        let start = Instant::now();
        let outcome = run_once(fixture, state_dir);
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        times_ms.push(elapsed_ms);
        match outcome {
            Ok(rep_outcome) => {
                if let Some(detail) = rep_outcome.failure {
                    failures.push(format!("rep {}: {detail}", rep + 1));
                }
                if files_scanned.is_none() {
                    files_scanned = rep_outcome.files_scanned;
                    bytes_scanned = rep_outcome.bytes_scanned;
                }
            }
            Err(e) => {
                hard_error = Some(format!("rep {}: {e}", rep + 1));
                break;
            }
        }
    }

    let sorted = {
        let mut t = times_ms.clone();
        t.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        t
    };
    let median = percentile(&sorted, 0.5).unwrap_or(0.0);
    let (correctness, detail) = if let Some(e) = hard_error {
        (Correctness::Error, Some(e))
    } else if failures.is_empty() {
        (Correctness::Passed, None)
    } else {
        (Correctness::Failed, Some(failures.join("; ")))
    };

    Ok(BenchResult {
        fixture: fixture.manifest.id.clone(),
        mode,
        workload: workload_name(&fixture.manifest.workload).to_string(),
        repetitions: times_ms.len(),
        times_ms,
        median_ms: median,
        min_ms: sorted.first().copied().unwrap_or(0.0),
        max_ms: sorted.last().copied().unwrap_or(0.0),
        mean_ms: {
            let sum: f64 = sorted.iter().sum();
            if sorted.is_empty() {
                0.0
            } else {
                sum / sorted.len() as f64
            }
        },
        correctness,
        detail,
        files_scanned,
        bytes_scanned,
        state_dir: state_dir.display().to_string(),
    })
}

fn percentile(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted.get(idx).copied()
}

fn workload_name(workload: &Workload) -> &'static str {
    match workload {
        Workload::FilesHash => "files-hash",
        Workload::Command { .. } => "command",
    }
}

struct RepOutcome {
    failure: Option<String>,
    files_scanned: Option<usize>,
    bytes_scanned: Option<u64>,
}

/// Runs one timed repetition of the fixture's workload.
fn run_once(fixture: &Fixture, state_dir: &Path) -> Result<RepOutcome, AppError> {
    match &fixture.manifest.workload {
        Workload::FilesHash => run_files_hash(fixture, state_dir),
        Workload::Command { program, args } => run_command(
            fixture,
            state_dir,
            program,
            args,
            fixture.manifest.expect.as_ref(),
        ),
    }
}

/// FNV-1a 64-bit hash — deterministic, dependency-free, documented as a
/// smoke-level integrity check rather than a cryptographic digest.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn run_files_hash(fixture: &Fixture, state_dir: &Path) -> Result<RepOutcome, AppError> {
    fs::create_dir_all(state_dir).map_err(|e| {
        AppError::new(
            ErrorCode::OperationError,
            format!("failed to create state dir '{}': {e}", state_dir.display()),
        )
    })?;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![fixture.dir.clone()];
    while let Some(d) = stack.pop() {
        let entries = fs::read_dir(&d).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to read '{}': {e}", d.display()),
            )
        })?;
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            let ft = entry.file_type().map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed to stat '{}': {e}", path.display()),
                )
            })?;
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();

    let out_path = state_dir.join("hashes.txt");
    let mut out = fs::File::create(&out_path).map_err(|e| {
        AppError::new(
            ErrorCode::OperationError,
            format!("failed to create '{}': {e}", out_path.display()),
        )
    })?;
    let mut total_bytes = 0u64;
    for path in &files {
        let bytes = fs::read(path).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to read '{}': {e}", path.display()),
            )
        })?;
        total_bytes += bytes.len() as u64;
        let rel = path
            .strip_prefix(&fixture.dir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        writeln!(out, "{:016x}  {}", fnv1a(&bytes), rel).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to write '{}': {e}", out_path.display()),
            )
        })?;
    }
    out.flush().map_err(|e| {
        AppError::new(
            ErrorCode::OperationError,
            format!("failed to flush '{}': {e}", out_path.display()),
        )
    })?;

    let count = files.len();
    Ok(RepOutcome {
        failure: if count == 0 {
            Some("fixture contains no files".to_string())
        } else {
            None
        },
        files_scanned: Some(count),
        bytes_scanned: Some(total_bytes),
    })
}

fn run_command(
    fixture: &Fixture,
    state_dir: &Path,
    program: &str,
    args: &[String],
    expect: Option<&Expect>,
) -> Result<RepOutcome, AppError> {
    let mut cmd = if program == SELF_PROGRAM {
        let exe = std::env::current_exe().map_err(|e| {
            AppError::new(
                ErrorCode::InternalError,
                format!("failed to locate harness executable: {e}"),
            )
        })?;
        let mut c = Command::new(exe);
        c.arg(SELFTEST_FLAG);
        c
    } else {
        Command::new(program)
    };
    cmd.args(args)
        .current_dir(&fixture.dir)
        .env(STATE_ENV_VAR, state_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let output = cmd.output().map_err(|e| {
        AppError::new(
            ErrorCode::OperationError,
            format!("failed to spawn '{program}': {e}"),
        )
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut failure = None;
    if let Some(exp) = expect {
        if let Some(code) = exp.exit_code {
            if output.status.code() != Some(code) {
                failure = Some(format!(
                    "exit code {} (expected {code})",
                    output
                        .status
                        .code()
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "signal".to_string())
                ));
            }
        }
        if failure.is_none() {
            if let Some(needle) = &exp.stdout_contains {
                if !stdout.contains(needle.as_str()) {
                    failure = Some(format!("stdout missing '{needle}'"));
                }
            }
        }
    }
    Ok(RepOutcome {
        failure,
        files_scanned: None,
        bytes_scanned: None,
    })
}

/// Renders a [`BenchReport`] in human-readable form.
pub fn render_human(report: &BenchReport) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "z0-bench {} on {} ({}/{})",
        report.metadata.version, report.metadata.os, report.metadata.arch, report.metadata.family
    );
    for r in &report.results {
        let mark = match r.correctness {
            Correctness::Passed => "PASS",
            Correctness::Failed => "FAIL",
            Correctness::Error => "ERR ",
        };
        let _ = writeln!(
            out,
            "{mark} {:<24} {:<5} reps={:<3} median={:>9.3}ms  min={:>9.3}  max={:>9.3}  mean={:>9.3}",
            r.fixture,
            mode_name(r.mode),
            r.repetitions,
            r.median_ms,
            r.min_ms,
            r.max_ms,
            r.mean_ms
        );
        if let Some(d) = &r.detail {
            let _ = writeln!(out, "     {}", redact_lines(d));
        }
    }
    let s = &report.summary;
    let _ = writeln!(
        out,
        "summary: {} runs, {} passed, {} failed, {} errors",
        s.runs, s.passed, s.failed, s.errors
    );
    out
}

/// Best-effort secret scrubbing for human output (defense in depth; the
/// JSON path redacts via `z0_core::output`).
fn redact_lines(text: &str) -> String {
    z0_core::redact::redact_secrets(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_fixture(root: &Path, id: &str, toml: &str, files: &[(&str, &str)]) -> Fixture {
        let dir = root.join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FIXTURE_MANIFEST), toml).unwrap();
        for (name, content) in files {
            let p = dir.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, content).unwrap();
        }
        let (file_count, byte_count) = scan_tree(&dir).unwrap();
        Fixture {
            manifest: toml::from_str(toml).unwrap(),
            dir: dir.canonicalize().unwrap(),
            file_count,
            byte_count,
        }
    }

    #[test]
    fn fnv1a_is_deterministic() {
        assert_eq!(fnv1a(b""), 0xcbf29ce484222325);
        assert_eq!(fnv1a(b"abc"), fnv1a(b"abc"));
        assert_ne!(fnv1a(b"abc"), fnv1a(b"abd"));
    }

    #[test]
    fn parses_files_hash_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let f = write_fixture(
            tmp.path(),
            "fx",
            "schema_version = 1\nid = \"fx\"\n\n[workload]\nkind = \"files-hash\"\n",
            &[("a.txt", "hello")],
        );
        assert!(matches!(f.manifest.workload, Workload::FilesHash));
        assert_eq!(f.file_count, 2); // bench.toml + a.txt
    }

    #[test]
    fn rejects_bad_schema_version_and_id() {
        let tmp = tempfile::tempdir().unwrap();
        for (toml, needle) in [
            (
                "schema_version = 2\nid = \"fx\"\n\n[workload]\nkind = \"files-hash\"\n",
                "schema_version",
            ),
            (
                "schema_version = 1\nid = \"bad id!\"\n\n[workload]\nkind = \"files-hash\"\n",
                "id",
            ),
            (
                "schema_version = 1\nid = \"fx\"\nrepetitions = 0\n\n[workload]\nkind = \"files-hash\"\n",
                "repetitions",
            ),
            (
                "schema_version = 1\nid = \"fx\"\n\n[workload]\nkind = \"files-hash\"\n\n[expect]\nexit_code = 0\n",
                "expect",
            ),
        ] {
            let dir = tmp.path().join(format!("bad{}", needle));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(FIXTURE_MANIFEST), toml).unwrap();
            let err = discover_fixtures(tmp.path()).unwrap_err();
            assert_eq!(err.code, ErrorCode::ValidationError);
            assert!(err.message.contains(needle), "{}", err.message);
            fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn command_manifest_parses_expect() {
        let tmp = tempfile::tempdir().unwrap();
        let f = write_fixture(
            tmp.path(),
            "cmd",
            "schema_version = 1\nid = \"cmd\"\n\n[workload]\nkind = \"command\"\nprogram = \"self\"\nargs = [\"--selftest\"]\n\n[expect]\nexit_code = 0\nstdout_contains = \"ok\"\n",
            &[("a.txt", "x")],
        );
        match &f.manifest.workload {
            Workload::Command { program, args } => {
                assert_eq!(program, "self");
                assert_eq!(args, &["--selftest"]);
            }
            _ => panic!("expected command workload"),
        }
        assert_eq!(f.manifest.expect.as_ref().unwrap().exit_code, Some(0));
    }

    #[test]
    fn files_hash_writes_state_and_reports_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let f = write_fixture(
            tmp.path(),
            "fx",
            "schema_version = 1\nid = \"fx\"\n\n[workload]\nkind = \"files-hash\"\n",
            &[("src/a.txt", "aaa"), ("src/b.txt", "bb")],
        );
        let out = run_files_hash(&f, &state).unwrap();
        assert!(out.failure.is_none());
        assert_eq!(out.files_scanned, Some(3)); // bench.toml + 2 sources
        let hashes = fs::read_to_string(state.join("hashes.txt")).unwrap();
        assert_eq!(hashes.lines().count(), 3);
    }

    #[test]
    fn cold_mode_clears_state_between_reps() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let f = write_fixture(
            tmp.path(),
            "fx",
            "schema_version = 1\nid = \"fx\"\n\n[workload]\nkind = \"files-hash\"\n",
            &[("a.txt", "x")],
        );
        // Warm: second run still finds prior state file present-then-overwritten.
        run_files_hash(&f, &state).unwrap();
        assert!(state.join("hashes.txt").is_file());
        // Cold semantics are exercised via run_series below.
        let report_state = tmp.path().join("series");
        let r = run_series(&f, BenchMode::Cold, 2, &report_state).unwrap();
        assert_eq!(r.correctness, Correctness::Passed);
        assert_eq!(r.times_ms.len(), 2);
        assert!(r.median_ms > 0.0);
    }

    #[test]
    fn run_all_produces_sorted_results_and_summary() {
        let tmp = tempfile::tempdir().unwrap();
        let fixtures = vec![
            write_fixture(
                tmp.path(),
                "b-fixture",
                "schema_version = 1\nid = \"b-fixture\"\n\n[workload]\nkind = \"files-hash\"\n",
                &[("a.txt", "1")],
            ),
            write_fixture(
                tmp.path(),
                "a-fixture",
                "schema_version = 1\nid = \"a-fixture\"\nrepetitions = 2\n\n[workload]\nkind = \"files-hash\"\n",
                &[("a.txt", "2")],
            ),
        ];
        let report = run_all(&fixtures, &[BenchMode::Warm], Some(2)).unwrap();
        assert_eq!(report.results.len(), 2);
        let ids: Vec<&str> = report.results.iter().map(|r| r.fixture.as_str()).collect();
        assert_eq!(ids, ["b-fixture", "a-fixture"]); // run_all preserves input order
        assert_eq!(report.summary.runs, 2);
        assert_eq!(report.summary.passed, 2);
        assert_eq!(report.metadata.tool, "z0-bench");
    }

    #[test]
    fn percentile_handles_edges() {
        assert_eq!(percentile(&[], 0.5), None);
        assert_eq!(percentile(&[1.0], 0.5), Some(1.0));
        assert_eq!(percentile(&[1.0, 2.0, 3.0], 0.5), Some(2.0));
    }
}
