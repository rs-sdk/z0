//! PyPI JSON-API metadata model and requirement filtering.
//!
//! Covers the fields z0 needs: `info` (name, version, `requires_python`,
//! `requires_dist`, `provides_extra`) and per-version file lists
//! (`releases`/`urls`) with hashes and wheel filenames. Unknown fields
//! are ignored.

use std::collections::BTreeMap;
use std::str::FromStr;

use pep440_rs::{Version, VersionSpecifiers};
use pep508_rs::{ExtraName, MarkerEnvironment, Requirement};
use serde::Deserialize;

use z0_core::error::{AppError, ErrorCode};

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationError, msg)
}

/// Top-level PyPI JSON response (`/pypi/{name}/json`).
#[derive(Debug, Clone, Deserialize)]
pub struct PypiResponse {
    /// Project metadata for the *latest* release.
    pub info: Info,
    /// All releases keyed by version string.
    #[serde(default)]
    pub releases: BTreeMap<String, Vec<File>>,
    /// Files for the latest release (convenience copy of `releases[info.version]`).
    #[serde(default)]
    pub urls: Vec<File>,
}

/// `info` block of the JSON API.
#[derive(Debug, Clone, Deserialize)]
pub struct Info {
    /// Project name.
    pub name: String,
    /// Latest version string.
    pub version: String,
    /// PEP 440 specifier constraining compatible Python versions
    /// (e.g. `">=3.8"`).
    #[serde(default)]
    pub requires_python: Option<String>,
    /// PEP 508 requirement strings (may include `; extra == "…"` markers
    /// and parenthesized extras on the *requiring* side are not present
    /// here — extras in `requires_dist` appear as markers).
    #[serde(default)]
    pub requires_dist: Vec<String>,
    /// Extras this project provides (`Provides-Extra`).
    #[serde(default)]
    pub provides_extra: Vec<String>,
    /// Deprecation summary, when set.
    #[serde(default)]
    pub summary: Option<String>,
}

/// One distribution file (wheel or sdist).
#[derive(Debug, Clone, Deserialize)]
pub struct File {
    /// Artifact filename — wheel names parse via [`crate::wheel`].
    pub filename: String,
    /// `"bdist_wheel"` or `"sdist"`.
    #[serde(default)]
    pub packagetype: Option<String>,
    /// Download URL.
    pub url: String,
    /// Hash digests keyed by algorithm (`sha256`, `sha512`, `blake2b_256`, `md5`).
    #[serde(default)]
    pub hashes: BTreeMap<String, String>,
    /// Per-file `Requires-Python`, when present (JSON API `releases` form).
    #[serde(default)]
    pub requires_python: Option<String>,
    /// Per-file `Requires-Dist` entries, when present.
    #[serde(default)]
    pub requires_dist: Vec<String>,
}

/// Parses `requires_python`-style PEP 440 specifier text.
pub fn parse_specifiers(spec: &str) -> Result<VersionSpecifiers, AppError> {
    VersionSpecifiers::from_str(spec)
        .map_err(|e| invalid(format!("invalid PEP 440 specifier '{spec}': {e}")))
}

/// Whether `version` satisfies a `requires_python`/specifier string.
/// Empty/`*` specifiers accept everything.
pub fn version_satisfies(spec: &str, version: &Version) -> Result<bool, AppError> {
    let spec = spec.trim();
    if spec.is_empty() || spec == "*" {
        return Ok(true);
    }
    Ok(parse_specifiers(spec)?.contains(version))
}

/// Parses one PEP 508 requirement string.
pub fn parse_requirement(spec: &str) -> Result<Requirement, AppError> {
    Requirement::parse(spec, std::path::Path::new("."))
        .map_err(|e| invalid(format!("invalid PEP 508 requirement '{spec}': {e}")))
}

/// Parses all `requires_dist` entries, keeping those whose environment
/// markers accept `env` with `extras` (the extras requested of *this*
/// package — `extra == "…"` markers evaluate against them).
///
/// Returns `(requirement, raw_string)` pairs in input order; entries
/// with unparseable markers/requirements are errors, not silent drops.
pub fn applicable_requires_dist<'a>(
    specs: impl Iterator<Item = &'a String>,
    env: &MarkerEnvironment,
    extras: &[ExtraName],
) -> Result<Vec<(Requirement, &'a str)>, AppError> {
    let mut out = Vec::new();
    for raw in specs {
        let req = parse_requirement(raw)?;
        if req.evaluate_markers(env, extras) {
            out.push((req, raw.as_str()));
        }
    }
    Ok(out)
}

/// Highest version in `versions` satisfying `specifiers`, or `None`.
/// Prereleases are excluded unless the specifier set mentions one
/// (PEP 440 rule, same as pip).
pub fn max_satisfying(
    versions: impl Iterator<Item = Version>,
    specifiers: &VersionSpecifiers,
) -> Option<Version> {
    versions
        .filter(|v| {
            (specifiers.iter().any(|s| s.any_prerelease()) || !v.any_prerelease())
                && specifiers.contains(v)
        })
        .max()
}
