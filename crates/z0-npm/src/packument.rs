//! npm registry packument (metadata document) model.
//!
//! Field names mirror the registry JSON (`dist-tags`, `versions`,
//! `dist.tarball`/`dist.integrity`). Unknown fields are ignored so
//! registry additions don't break parsing.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The full metadata document for one package name.
#[derive(Debug, Clone, Deserialize)]
pub struct Packument {
    /// Package name (unscoped or `@scope/name`).
    pub name: String,
    /// `dist-tags` — e.g. `latest`, `next`, `beta`.
    #[serde(rename = "dist-tags", default)]
    pub dist_tags: BTreeMap<String, String>,
    /// Published versions keyed by version string.
    #[serde(default)]
    pub versions: BTreeMap<String, VersionMeta>,
    /// Publish timestamps (ISO-8601), when present.
    #[serde(default)]
    pub time: Option<BTreeMap<String, String>>,
}

/// Per-version metadata.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionMeta {
    /// Version string (should equal the map key).
    pub version: String,
    /// `dependencies` — runtime deps, spec → version range/tag.
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    /// `optionalDependencies`.
    #[serde(default, rename = "optionalDependencies")]
    pub optional_dependencies: BTreeMap<String, String>,
    /// `peerDependencies`.
    #[serde(default, rename = "peerDependencies")]
    pub peer_dependencies: BTreeMap<String, String>,
    /// `devDependencies` (not installed for consumers).
    #[serde(default, rename = "devDependencies")]
    pub dev_dependencies: BTreeMap<String, String>,
    /// `bundleDependencies`/`bundledDependencies`.
    #[serde(default, rename = "bundleDependencies")]
    pub bundle_dependencies: Vec<String>,
    /// `engines` constraints (e.g. `node`, `npm`).
    #[serde(default)]
    pub engines: BTreeMap<String, String>,
    /// `os`/`cpu` allow-lists, when present.
    #[serde(default)]
    pub os: Vec<String>,
    #[serde(default)]
    pub cpu: Vec<String>,
    /// Deprecation message, when the version is deprecated.
    #[serde(default)]
    pub deprecated: Option<String>,
    /// Tarball location and integrity metadata.
    pub dist: Dist,
}

/// Distribution artifact pointers for one version.
#[derive(Debug, Clone, Deserialize)]
pub struct Dist {
    /// Tarball URL.
    pub tarball: String,
    /// SRI integrity (`sha512-…`), when published.
    #[serde(default)]
    pub integrity: Option<String>,
    /// Legacy SHA-1 hex, when published.
    #[serde(default)]
    pub shasum: Option<String>,
}
