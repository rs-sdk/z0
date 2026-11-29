//! Dependency-spec parsing and version resolution against a
//! [`Packument`].
//!
//! Prototype scope (Z0-014): registry ranges, exact versions, and
//! dist-tags. `file:`/`link:`/`workspace:`/git/URL/`npm:` alias specs
//! are parsed but reported as unsupported — they belong to later
//! resolver work.

use semver::Version;

use crate::packument::{Packument, VersionMeta};
use crate::range::Range;
use z0_core::error::{AppError, ErrorCode};

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationError, msg)
}

/// A parsed `package.json` dependency spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepSpec {
    /// Semver range or exact version (`^1.2.3`, `1.2.3`, `*`, `1.x`).
    Range(Range),
    /// Dist-tag lookup (`latest`, `next`, `beta`).
    Tag(String),
    /// `npm:` alias — resolves `inner_name` with `inner_spec`.
    Alias {
        /// Real package name after `npm:`.
        name: String,
        /// Spec applied to the real package.
        spec: String,
    },
    /// Recognized but unsupported spec kinds.
    Unsupported(String),
}

impl DepSpec {
    /// Parses a raw `dependencies` value.
    pub fn parse(spec: &str) -> Result<Self, AppError> {
        let spec = spec.trim();
        if spec.is_empty() {
            return Err(invalid("empty dependency spec"));
        }
        // Local/path/git/URL/workspace specs — recognized, unsupported.
        for prefix in [
            "file:",
            "link:",
            "workspace:",
            "git:",
            "git+",
            "github:",
            "gitlab:",
            "bitbucket:",
            "http:",
            "https:",
            "ssh:",
        ] {
            if spec.starts_with(prefix) || spec.contains("://") {
                return Ok(Self::Unsupported(spec.to_string()));
            }
        }
        // npm:alias@spec — alias name may itself contain no '@' for
        // scoped packages it looks like `npm:@scope/pkg@^1`.
        if let Some(rest) = spec.strip_prefix("npm:") {
            let at = rest
                .rfind('@')
                .ok_or_else(|| invalid(format!("npm: alias '{spec}' missing version spec")))?;
            if at == 0 {
                return Err(invalid(format!("npm: alias '{spec}' has empty name")));
            }
            return Ok(Self::Alias {
                name: rest[..at].to_string(),
                spec: rest[at + 1..].to_string(),
            });
        }
        // Range first; on failure treat as a dist-tag (registry will
        // 404 unknown tags at fetch time).
        match Range::parse(spec) {
            Ok(r) => Ok(Self::Range(r)),
            Err(_) => {
                if spec
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                {
                    Ok(Self::Tag(spec.to_string()))
                } else {
                    Err(invalid(format!("invalid dependency spec '{spec}'")))
                }
            }
        }
    }
}

/// The resolution outcome for one dependency.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// Selected version string.
    pub version: String,
    /// Tarball URL for the selected version.
    pub tarball: String,
    /// SRI integrity string, when published.
    pub integrity: Option<String>,
    /// Legacy sha1, when published.
    pub shasum: Option<String>,
    /// Whether the selected version is deprecated.
    pub deprecated: Option<String>,
}

impl Resolved {
    fn from_meta(meta: &VersionMeta) -> Self {
        Self {
            version: meta.version.clone(),
            tarball: meta.dist.tarball.clone(),
            integrity: meta.dist.integrity.clone(),
            shasum: meta.dist.shasum.clone(),
            deprecated: meta.deprecated.clone(),
        }
    }
}

/// Resolves `spec` against `packument`, returning the selected version's
/// download metadata.
///
/// - `Tag` → `dist-tags[tag]` must exist and name a published version.
/// - `Range` → highest published version satisfying the range.
///   Prerelease versions are only eligible when the range mentions a
///   prerelease (npm rule).
/// - `Alias`/`Unsupported` → error (callers resolve aliases against the
///   aliased package's own packument).
pub fn resolve(packument: &Packument, spec: &DepSpec) -> Result<Resolved, AppError> {
    match spec {
        DepSpec::Tag(tag) => {
            let v = packument.dist_tags.get(tag).ok_or_else(|| {
                invalid(format!(
                    "dist-tag '{tag}' not found for '{}'",
                    packument.name
                ))
            })?;
            let meta = packument.versions.get(v).ok_or_else(|| {
                invalid(format!(
                    "dist-tag '{tag}' of '{}' points to unpublished version {v}",
                    packument.name
                ))
            })?;
            Ok(Resolved::from_meta(meta))
        }
        DepSpec::Range(range) => {
            let mut best: Option<(&String, Version)> = None;
            for vs in packument.versions.keys() {
                let Ok(v) = Version::parse(vs) else {
                    continue; // non-semver keys (rare) are not candidates
                };
                if !v.pre.is_empty() && !range.mentions_prerelease() {
                    continue;
                }
                if !range.matches(&v) {
                    continue;
                }
                if best.as_ref().is_none_or(|(_, bv)| v > *bv) {
                    best = Some((vs, v));
                }
            }
            let Some((vs, _)) = best else {
                return Err(invalid(format!(
                    "no version of '{}' satisfies the requested range",
                    packument.name
                )));
            };
            Ok(Resolved::from_meta(&packument.versions[vs]))
        }
        DepSpec::Alias { .. } => Err(invalid(
            "npm: aliases must be resolved against the aliased package",
        )),
        DepSpec::Unsupported(s) => Err(invalid(format!(
            "unsupported dependency spec '{s}' (local/git/URL specs are not yet supported)"
        ))),
    }
}

/// Convenience: parse a raw spec string and resolve it.
pub fn resolve_str(packument: &Packument, spec: &str) -> Result<Resolved, AppError> {
    resolve(packument, &DepSpec::parse(spec)?)
}

/// Resolves a flat `dependencies` map (name → spec) by fetching each
/// package's packument through `fetch`. Prototype scope: direct
/// dependencies only — transitive resolution and the workspace graph
/// are Z0-017.
///
/// `fetch` receives the package name and returns its packument.
pub fn resolve_direct(
    dependencies: &std::collections::BTreeMap<String, String>,
    mut fetch: impl FnMut(&str) -> Result<Packument, AppError>,
) -> Result<std::collections::BTreeMap<String, Resolved>, AppError> {
    let mut out = std::collections::BTreeMap::new();
    for (name, spec_str) in dependencies {
        let spec = DepSpec::parse(spec_str)?;
        if let DepSpec::Alias {
            name: real,
            spec: inner,
        } = &spec
        {
            // Aliases fetch the real package but record under the alias.
            let pack = fetch(real)?;
            let inner_spec = DepSpec::parse(inner)?;
            let resolved = resolve(&pack, &inner_spec)?;
            out.insert(name.clone(), resolved);
            continue;
        }
        let pack = fetch(name)?;
        let resolved = resolve(&pack, &spec)?;
        out.insert(name.clone(), resolved);
    }
    Ok(out)
}
