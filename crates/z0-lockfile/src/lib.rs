//! `z0.lock` — the native z0 lockfile.
//!
//! Format, versioning, determinism, and migration policy are defined by
//! ADR-0006 (`docs/decisions/ADR-0006-lockfile-strategy.md`); the file
//! contract is documented in `docs/LOCKFILE.md`.
//!
//! Design summary:
//!
//! - One TOML file per project, `z0.lock`, with per-ecosystem sections
//!   (`[npm]`, `[python]`). Ecosystem semantics stay separate — no shared
//!   lossy package model.
//! - `schema_version` is a single integer. Any format change bumps it;
//!   readers migrate older versions forward and reject newer ones.
//! - Serialization is deterministic: identical resolution content always
//!   produces identical bytes regardless of construction order.
//! - Writes are atomic (temp file + fsync + rename + dir fsync), matching
//!   the cache/lockfile durability rule in `AGENTS.md`/`SECURITY.md`.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};
use z0_core::error::{AppError, ErrorCode};

/// Lockfile file name at the project root.
pub const LOCKFILE_NAME: &str = "z0.lock";

/// The schema version this build reads and writes.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// The oldest schema version that can be migrated to [`CURRENT_SCHEMA_VERSION`].
pub const MIN_SUPPORTED_SCHEMA_VERSION: u32 = 1;

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationError, msg)
        .with_hint("The lockfile may be corrupted or written by a different tool; regenerate it")
}

/// Where a locked package's bytes come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// A package registry (npm registry, PyPI/simple index).
    #[default]
    Registry,
    /// A direct artifact URL (tarball, wheel, sdist).
    Url,
    /// A git repository (npm ecosystem).
    Git,
    /// A project-local path; recorded relative to the project root.
    Local,
}

/// A resolved npm package entry (`[[npm.packages]]`).
///
/// Field order matters: TOML requires scalar values before sub-tables, so
/// `dependencies` is declared last and is the only table-typed field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpmPackage {
    /// Package name as installed (the alias name for `npm:` aliases).
    pub name: String,
    /// Resolved semver version.
    pub version: String,
    /// Artifact origin kind.
    #[serde(default)]
    pub source: Source,
    /// Tarball URL, git URL, or project-relative path for `local`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<String>,
    /// SRI integrity string (`algo-base64`), e.g. `sha512-...`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity: Option<String>,
    /// Installed only under `--omit=dev` exclusion / dev flag.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dev: bool,
    /// Satisfies an `optionalDependencies` entry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Satisfies a `peerDependencies` entry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub peer: bool,
    /// For `npm:` aliases: the real package name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias_of: Option<String>,
    /// Declared dependency specs (`name -> range`), sorted on write.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dependencies: BTreeMap<String, String>,
}

/// The `[npm]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpmSection {
    /// Resolved packages, sorted canonically on write.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<NpmPackage>,
}

/// Kind of Python artifact a package entry points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PythonArtifactKind {
    /// A `.whl` binary wheel.
    Wheel,
    /// A source distribution.
    Sdist,
}

/// A downloadable Python artifact (wheel or sdist) with its digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PythonArtifact {
    /// Wheel or sdist.
    pub kind: PythonArtifactKind,
    /// Artifact URL.
    pub url: String,
    /// Content digest in `algo:hex` form (e.g. `sha256:...`), matching
    /// `z0-cache`'s digest rendering.
    pub hash: String,
}

/// A resolved dependency edge recorded on a Python package — mirrors the
/// relevant slice of PEP 508 `requires_dist` after resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PythonDependency {
    /// Dependency project name (normalized).
    pub name: String,
    /// PEP 440 specifier set the edge was resolved against.
    pub specifier: String,
    /// PEP 508 environment marker, if the edge is conditional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    /// Extra that pulls in this edge, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<String>,
}

/// A resolved Python package entry (`[[python.packages]]`).
///
/// Scalar fields precede the `artifacts`/`dependencies` arrays of tables
/// so the emitted TOML is always well-formed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PythonPackage {
    /// Project name (normalized).
    pub name: String,
    /// Resolved version (normalized PEP 440).
    pub version: String,
    /// Artifact origin kind.
    #[serde(default)]
    pub source: Source,
    /// The project's `requires-python` constraint for this release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_python: Option<String>,
    /// Acceptable artifacts (wheels/sdists) with digests, sorted on write.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<PythonArtifact>,
    /// Resolved dependency edges, sorted on write.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<PythonDependency>,
}

/// The `[python]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PythonSection {
    /// Project-level `requires-python` constraint from `pyproject.toml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_python: Option<String>,
    /// Resolved packages, sorted canonically on write.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<PythonPackage>,
}

/// The `z0.lock` document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lockfile {
    /// Schema version; see [`CURRENT_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// npm ecosystem resolution, when the project uses npm packages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub npm: Option<NpmSection>,
    /// Python ecosystem resolution, when the project uses Python packages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub python: Option<PythonSection>,
}

impl Lockfile {
    /// An empty lockfile at the current schema version.
    pub fn new() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            npm: None,
            python: None,
        }
    }

    /// Returns a clone with all package collections sorted into canonical
    /// order. [`to_toml`](Self::to_toml) applies this automatically.
    pub fn sorted(&self) -> Self {
        let mut out = self.clone();
        if let Some(npm) = out.npm.as_mut() {
            npm.packages.sort_by(|a, b| {
                (&a.name, &a.version, a.resolved.as_deref().unwrap_or("")).cmp(&(
                    &b.name,
                    &b.version,
                    b.resolved.as_deref().unwrap_or(""),
                ))
            });
        }
        if let Some(py) = out.python.as_mut() {
            for pkg in &mut py.packages {
                pkg.artifacts.sort_by(|a, b| {
                    (kind_rank(a.kind), &a.url, &a.hash).cmp(&(kind_rank(b.kind), &b.url, &b.hash))
                });
                pkg.dependencies.sort_by(|a, b| {
                    (
                        &a.name,
                        &a.specifier,
                        a.marker.as_deref().unwrap_or(""),
                        a.extra.as_deref().unwrap_or(""),
                    )
                        .cmp(&(
                            &b.name,
                            &b.specifier,
                            b.marker.as_deref().unwrap_or(""),
                            b.extra.as_deref().unwrap_or(""),
                        ))
                });
            }
            py.packages.sort_by(|a, b| {
                (&a.name, &a.version, pkg_key(a)).cmp(&(&b.name, &b.version, pkg_key(b)))
            });
        }
        out
    }

    /// Serializes to canonical TOML bytes. Deterministic: the same
    /// resolution content always produces the same string.
    pub fn to_toml(&self) -> Result<String, AppError> {
        let sorted = self.sorted();
        let mut text = toml::to_string(&sorted).map_err(|e| {
            AppError::new(
                ErrorCode::InternalError,
                format!("failed to serialize lockfile: {e}"),
            )
        })?;
        if !text.ends_with('\n') {
            text.push('\n');
        }
        Ok(text)
    }

    /// Reads and parses a lockfile from `path`.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, AppError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to read lockfile '{}': {e}", path.display()),
            )
        })?;
        Self::parse(&text)
    }

    /// Parses lockfile TOML text, applying schema migrations.
    pub fn parse(text: &str) -> Result<Self, AppError> {
        let value: toml::Value =
            toml::from_str(text).map_err(|e| invalid(format!("invalid TOML in lockfile: {e}")))?;
        let version = schema_version_of(&value)?;
        if version > CURRENT_SCHEMA_VERSION {
            return Err(AppError::new(
                ErrorCode::ValidationError,
                format!(
                    "lockfile schema_version {version} is newer than supported {}",
                    CURRENT_SCHEMA_VERSION
                ),
            )
            .with_hint("Upgrade z0 to a version that supports this lockfile format"));
        }
        if version < MIN_SUPPORTED_SCHEMA_VERSION {
            return Err(AppError::new(
                ErrorCode::ValidationError,
                format!("lockfile schema_version {version} is too old to migrate"),
            )
            .with_hint("Regenerate the lockfile with a current z0"));
        }
        let migrated = migrate_forward(value, MIGRATIONS)?;
        let lf: Lockfile = migrated.try_into().map_err(|e: toml::de::Error| {
            invalid(format!(
                "lockfile does not match schema_version {version}: {e}"
            ))
        })?;
        Ok(lf)
    }

    /// Writes the lockfile atomically: temp file in the same directory,
    /// fsync, rename, directory fsync. A crash can never leave a
    /// half-written `z0.lock`.
    pub fn write_atomic(&self, path: impl AsRef<Path>) -> Result<(), AppError> {
        let path = path.as_ref();
        let text = self.to_toml()?;
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to create '{}': {e}", parent.display()),
            )
        })?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!(
                    "failed to create temp lockfile in '{}': {e}",
                    parent.display()
                ),
            )
        })?;
        tmp.write_all(text.as_bytes()).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed writing lockfile: {e}"),
            )
        })?;
        tmp.as_file().sync_all().map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed syncing lockfile: {e}"),
            )
        })?;
        tmp.persist(path).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!(
                    "failed to move lockfile into '{}': {}",
                    path.display(),
                    e.error
                ),
            )
        })?;
        sync_dir(path).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to sync directory for '{}': {e}", path.display()),
            )
        })?;
        Ok(())
    }
}

fn kind_rank(kind: PythonArtifactKind) -> u8 {
    match kind {
        PythonArtifactKind::Wheel => 0,
        PythonArtifactKind::Sdist => 1,
    }
}

/// Canonical sort key for a Python package: name, version, then the URL
/// of its first artifact (empty when it has none).
fn pkg_key(pkg: &PythonPackage) -> &str {
    pkg.artifacts.first().map(|a| a.url.as_str()).unwrap_or("")
}

/// Extracts `schema_version` from the raw TOML value before typed decode.
fn schema_version_of(value: &toml::Value) -> Result<u32, AppError> {
    let table = value
        .as_table()
        .ok_or_else(|| invalid("lockfile top level must be a TOML table"))?;
    let raw = table
        .get("schema_version")
        .ok_or_else(|| invalid("lockfile is missing required key 'schema_version'"))?;
    let n = raw
        .as_integer()
        .ok_or_else(|| invalid("lockfile 'schema_version' must be an integer"))?;
    u32::try_from(n).map_err(|_| invalid("lockfile 'schema_version' must be non-negative"))
}

/// A single schema migration step over the raw TOML value.
#[derive(Clone, Copy)]
pub struct Migration {
    /// Version being migrated away from.
    pub from: u32,
    /// Version produced by [`Self::apply`].
    pub to: u32,
    /// Rewrites the document's contents (except `schema_version`, which the
    /// machinery updates).
    pub apply: fn(&mut toml::Value) -> Result<(), AppError>,
}

/// Registered migrations, oldest first. Empty at schema v1 — the first
/// real migration lands with the first format change (ADR-0006).
static MIGRATIONS: &[Migration] = &[];

/// Applies `migrations` until `value` reaches [`CURRENT_SCHEMA_VERSION`].
/// Steps chain in `from` order; a gap produces `VALIDATION_ERROR`.
/// Exposed for tests and future tooling.
pub fn migrate_forward(
    mut value: toml::Value,
    migrations: &[Migration],
) -> Result<toml::Value, AppError> {
    loop {
        let version = schema_version_of(&value)?;
        if version >= CURRENT_SCHEMA_VERSION {
            return Ok(value);
        }
        let step = migrations
            .iter()
            .find(|m| m.from == version && m.to > version && m.to <= CURRENT_SCHEMA_VERSION)
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::ValidationError,
                    format!(
                        "no migration path from lockfile schema_version {version} to {CURRENT_SCHEMA_VERSION}"
                    ),
                )
                .with_hint("Regenerate the lockfile with a current z0")
            })?;
        (step.apply)(&mut value)?;
        set_schema_version(&mut value, step.to)?;
    }
}

fn set_schema_version(value: &mut toml::Value, version: u32) -> Result<(), AppError> {
    value
        .as_table_mut()
        .ok_or_else(|| invalid("lockfile top level must be a TOML table"))?
        .insert(
            "schema_version".to_string(),
            toml::Value::Integer(i64::from(version)),
        );
    Ok(())
}

/// fsyncs the directory containing `path` so the rename is durable.
fn sync_dir(path: &Path) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(path);
    File::open(dir)?.sync_all()
}
