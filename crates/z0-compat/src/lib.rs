//! Compatibility fixture model, discovery, and placeholder execution.
//!
//! Fixtures live under `fixtures/compat/<id>/` and are described by a
//! `fixture.toml` manifest (schema version 1). The harness validates each
//! manifest, then "executes" it through a per-kind executor. Until runtime
//! backends exist, every fixture reports [`FixtureStatus::Unsupported`] —
//! results are honest placeholders, never fabricated passes.
//!
//! Results are emitted through `z0_core::output`'s versioned envelope; the
//! `data` payload is a [`CompatReport`]. See `docs/COMPAT-FIXTURES.md`.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use z0_core::error::{AppError, ErrorCode};

/// Manifest file name inside each fixture directory.
pub const FIXTURE_MANIFEST: &str = "fixture.toml";
/// Default fixtures root relative to a repository checkout.
pub const DEFAULT_FIXTURES_DIR: &str = "fixtures/compat";
/// Manifest schema version this harness understands.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

/// The kind of compatibility surface a fixture exercises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FixtureKind {
    /// Plain JavaScript execution.
    Javascript,
    /// TypeScript/TSX transformation.
    Tsx,
    /// Web-standard APIs (fetch, streams, encoding, …).
    WebApi,
    /// Node.js builtin compatibility.
    NodeApi,
    /// Python packaging metadata and module layout.
    PythonPackaging,
}

impl FixtureKind {
    /// Human-readable backend name used in `unsupported` reasons.
    pub const fn backend_name(self) -> &'static str {
        match self {
            Self::Javascript => "JavaScript runtime",
            Self::Tsx => "TypeScript/TSX transform",
            Self::WebApi => "Web API runtime",
            Self::NodeApi => "Node.js compatibility layer",
            Self::PythonPackaging => "Python packaging/runtime",
        }
    }
}

/// Outcome of executing one fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FixtureStatus {
    /// Fixture executed and met its expectations.
    Passed,
    /// Fixture executed and failed its expectations.
    Failed,
    /// No backend exists yet; fixture was validated but not executed.
    Unsupported,
    /// Execution itself errored (distinct from expectation failure).
    Error,
}

/// `fixture.toml` manifest (schema version 1).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureManifest {
    /// Must equal [`MANIFEST_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Unique fixture identifier (directory name convention).
    pub id: String,
    /// Compatibility surface under test.
    pub kind: FixtureKind,
    /// Entry file relative to the fixture directory.
    pub entry: String,
    /// What the fixture exercises.
    #[serde(default)]
    pub description: Option<String>,
    /// Known gaps or notes for reviewers.
    #[serde(default)]
    pub notes: Option<String>,
}

/// A validated fixture ready for execution.
#[derive(Debug, Clone)]
pub struct Fixture {
    /// Parsed manifest.
    pub manifest: FixtureManifest,
    /// Fixture directory (canonicalized where possible).
    pub dir: PathBuf,
}

/// Per-fixture result record (schema version 1 `data.results[]` entry).
#[derive(Debug, Clone, Serialize)]
pub struct FixtureResult {
    /// Fixture id from the manifest.
    pub fixture: String,
    /// Compatibility surface.
    pub kind: FixtureKind,
    /// Execution outcome.
    pub status: FixtureStatus,
    /// Human-readable explanation (required for non-passed statuses).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Wall-clock execution time in milliseconds.
    pub duration_ms: u64,
}

/// Aggregate summary counts.
#[derive(Debug, Clone, Serialize)]
pub struct ReportSummary {
    /// Total fixtures discovered.
    pub total: usize,
    /// Fixtures that passed.
    pub passed: usize,
    /// Fixtures that failed expectations.
    pub failed: usize,
    /// Fixtures with no backend available.
    pub unsupported: usize,
    /// Fixtures that errored during execution.
    pub errors: usize,
}

/// Machine-readable report (`data` payload of the JSON envelope).
#[derive(Debug, Clone, Serialize)]
pub struct CompatReport {
    /// Per-fixture results, sorted by fixture id.
    pub results: Vec<FixtureResult>,
    /// Aggregate counts.
    pub summary: ReportSummary,
}

/// Locates the fixtures root: `fixtures/compat` in `start` or the nearest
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
        let manifest: FixtureManifest = toml::from_str(&text).map_err(|e| {
            AppError::new(
                ErrorCode::ValidationError,
                format!("invalid {} in '{}': {e}", FIXTURE_MANIFEST, dir.display()),
            )
            .with_hint("See docs/COMPAT-FIXTURES.md for the manifest schema.")
        })?;
        validate(&manifest, &dir)?;
        fixtures.push(Fixture {
            manifest,
            dir: dir.canonicalize().unwrap_or(dir),
        });
    }
    fixtures.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    Ok(fixtures)
}

fn validate(manifest: &FixtureManifest, dir: &Path) -> Result<(), AppError> {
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
    let entry = Path::new(&manifest.entry);
    if entry.is_absolute()
        || entry
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(invalid(format!(
            "entry '{}' must be a relative path inside the fixture directory",
            manifest.entry
        )));
    }
    if !dir.join(entry).is_file() {
        return Err(invalid(format!(
            "entry file '{}' does not exist",
            manifest.entry
        )));
    }
    Ok(())
}

/// Executes all fixtures and returns the aggregate report.
///
/// This is the placeholder executor: every fixture is structurally
/// validated, then reported [`FixtureStatus::Unsupported`] until a real
/// backend is wired in. Per-fixture panics are caught and reported as
/// [`FixtureStatus::Error`] so one bad fixture cannot abort the run.
pub fn run_all(fixtures: &[Fixture]) -> CompatReport {
    let results: Vec<FixtureResult> = fixtures.iter().map(execute).collect();
    let mut summary = ReportSummary {
        total: results.len(),
        passed: 0,
        failed: 0,
        unsupported: 0,
        errors: 0,
    };
    for r in &results {
        match r.status {
            FixtureStatus::Passed => summary.passed += 1,
            FixtureStatus::Failed => summary.failed += 1,
            FixtureStatus::Unsupported => summary.unsupported += 1,
            FixtureStatus::Error => summary.errors += 1,
        }
    }
    CompatReport { results, summary }
}

fn execute(fixture: &Fixture) -> FixtureResult {
    let start = Instant::now();
    let result = std::panic::catch_unwind(|| {
        // Placeholder: no runtime backends exist yet. When they do, dispatch
        // on fixture.manifest.kind here.
        FixtureResult {
            fixture: fixture.manifest.id.clone(),
            kind: fixture.manifest.kind,
            status: FixtureStatus::Unsupported,
            reason: Some(format!(
                "no {} implemented yet (see PLAN.md runtime phases)",
                fixture.manifest.kind.backend_name()
            )),
            duration_ms: 0,
        }
    });
    let mut result = result.unwrap_or_else(|_| FixtureResult {
        fixture: fixture.manifest.id.clone(),
        kind: fixture.manifest.kind,
        status: FixtureStatus::Error,
        reason: Some("fixture executor panicked".to_owned()),
        duration_ms: 0,
    });
    result.duration_ms = start.elapsed().as_millis() as u64;
    result
}

/// Renders the report as human-readable text.
pub fn render_human(report: &CompatReport) -> String {
    let mut out = String::new();
    for r in &report.results {
        let reason = r.reason.as_deref().unwrap_or("");
        out.push_str(&format!(
            "{} [{}] {}{}\n",
            r.fixture,
            kind_label(r.kind),
            status_label(r.status),
            if reason.is_empty() {
                String::new()
            } else {
                format!(" — {reason}")
            }
        ));
    }
    let s = &report.summary;
    out.push_str(&format!(
        "summary: {} fixtures — {} passed, {} failed, {} unsupported, {} errors\n",
        s.total, s.passed, s.failed, s.unsupported, s.errors
    ));
    out
}

fn kind_label(kind: FixtureKind) -> &'static str {
    match kind {
        FixtureKind::Javascript => "javascript",
        FixtureKind::Tsx => "tsx",
        FixtureKind::WebApi => "web-api",
        FixtureKind::NodeApi => "node-api",
        FixtureKind::PythonPackaging => "python-packaging",
    }
}

fn status_label(status: FixtureStatus) -> &'static str {
    match status {
        FixtureStatus::Passed => "passed",
        FixtureStatus::Failed => "failed",
        FixtureStatus::Unsupported => "unsupported",
        FixtureStatus::Error => "error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_fixture(root: &Path, id: &str, toml: &str, entry: &str) {
        let dir = root.join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FIXTURE_MANIFEST), toml).unwrap();
        fs::write(dir.join(entry), "// fixture\n").unwrap();
    }

    #[test]
    fn discovers_and_validates_fixtures_sorted() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write_fixture(
            root,
            "b-fixture",
            "schema_version = 1\nid = \"b-fixture\"\nkind = \"javascript\"\nentry = \"main.js\"\n",
            "main.js",
        );
        write_fixture(
            root,
            "a-fixture",
            "schema_version = 1\nid = \"a-fixture\"\nkind = \"python-packaging\"\nentry = \"pyproject.toml\"\n",
            "pyproject.toml",
        );
        let fixtures = discover_fixtures(root).unwrap();
        assert_eq!(fixtures.len(), 2);
        assert_eq!(fixtures[0].manifest.id, "a-fixture");
        assert_eq!(fixtures[1].manifest.id, "b-fixture");
    }

    #[test]
    fn rejects_bad_schema_version() {
        let tmp = tempfile::tempdir().unwrap();
        write_fixture(
            tmp.path(),
            "bad",
            "schema_version = 99\nid = \"bad\"\nkind = \"javascript\"\nentry = \"main.js\"\n",
            "main.js",
        );
        let err = discover_fixtures(tmp.path()).unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert_eq!(err.exit_code(), 4);
    }

    #[test]
    fn rejects_traversal_entry() {
        let tmp = tempfile::tempdir().unwrap();
        write_fixture(
            tmp.path(),
            "evil",
            "schema_version = 1\nid = \"evil\"\nkind = \"javascript\"\nentry = \"../escape.js\"\n",
            "main.js",
        );
        let err = discover_fixtures(tmp.path()).unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
    }

    #[test]
    fn rejects_missing_entry_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("nofile");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(FIXTURE_MANIFEST),
            "schema_version = 1\nid = \"nofile\"\nkind = \"javascript\"\nentry = \"ghost.js\"\n",
        )
        .unwrap();
        assert!(discover_fixtures(tmp.path()).is_err());
    }

    #[test]
    fn unknown_manifest_fields_are_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        write_fixture(
            tmp.path(),
            "extra",
            "schema_version = 1\nid = \"extra\"\nkind = \"javascript\"\nentry = \"main.js\"\nsurprise = true\n",
            "main.js",
        );
        assert!(discover_fixtures(tmp.path()).is_err());
    }

    #[test]
    fn run_all_reports_unsupported_placeholders() {
        let tmp = tempfile::tempdir().unwrap();
        write_fixture(
            tmp.path(),
            "js-one",
            "schema_version = 1\nid = \"js-one\"\nkind = \"javascript\"\nentry = \"main.js\"\n",
            "main.js",
        );
        let fixtures = discover_fixtures(tmp.path()).unwrap();
        let report = run_all(&fixtures);
        assert_eq!(report.summary.total, 1);
        assert_eq!(report.summary.unsupported, 1);
        assert_eq!(report.results[0].status, FixtureStatus::Unsupported);
        assert!(
            report.results[0]
                .reason
                .as_deref()
                .unwrap()
                .contains("JavaScript")
        );
    }

    #[test]
    fn report_serializes_schema_v1_shape() {
        let tmp = tempfile::tempdir().unwrap();
        write_fixture(
            tmp.path(),
            "w",
            "schema_version = 1\nid = \"w\"\nkind = \"web-api\"\nentry = \"main.js\"\n",
            "main.js",
        );
        let fixtures = discover_fixtures(tmp.path()).unwrap();
        let report = run_all(&fixtures);
        let json = z0_core::output::success_json(&report).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["schema_version"], 1);
        assert_eq!(v["ok"], true);
        assert_eq!(v["data"]["results"][0]["status"], "unsupported");
        assert_eq!(v["data"]["results"][0]["kind"], "web-api");
        assert_eq!(v["data"]["summary"]["unsupported"], 1);
    }

    #[test]
    fn find_fixtures_dir_walks_ancestors() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let deep = root.join("a").join("b");
        fs::create_dir_all(root.join(DEFAULT_FIXTURES_DIR)).unwrap();
        fs::create_dir_all(&deep).unwrap();
        assert_eq!(
            find_fixtures_dir(&deep).unwrap(),
            root.join(DEFAULT_FIXTURES_DIR)
        );
    }
}
