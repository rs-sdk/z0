//! Project and workspace discovery for `package.json` and `pyproject.toml`.
//!
//! Discovery finds the *nearest* ancestor directory containing at least one
//! recognized manifest — that directory is the project root. JavaScript
//! workspaces declared via the `workspaces` field in `package.json` are
//! expanded into member directories. Python packaging has no equivalent
//! standard workspace mechanism yet, so `pyproject.toml` projects report
//! their root only.
//!
//! All returned paths are canonicalized where possible so symlinked
//! directories cannot produce duplicate members.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use z0_core::error::{AppError, ErrorCode};

/// Manifest file names recognized during project discovery.
pub const PACKAGE_JSON: &str = "package.json";
/// Python project manifest.
pub const PYPROJECT_TOML: &str = "pyproject.toml";

/// A recognized project manifest kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManifestKind {
    /// Node/npm `package.json`.
    PackageJson,
    /// Python `pyproject.toml` (PEP 621/517).
    PyprojectToml,
}

impl ManifestKind {
    /// The manifest file name for this kind.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::PackageJson => PACKAGE_JSON,
            Self::PyprojectToml => PYPROJECT_TOML,
        }
    }
}

/// A discovered project root: the nearest ancestor directory containing at
/// least one recognized manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRoot {
    /// Canonicalized project root directory.
    pub dir: PathBuf,
    /// Manifests present in the root directory.
    pub manifests: Vec<ManifestKind>,
    /// Path to the `package.json`, when present.
    pub package_json: Option<PathBuf>,
    /// Path to the `pyproject.toml`, when present.
    pub pyproject_toml: Option<PathBuf>,
}

/// Returns the manifest kinds present in `dir`, deterministically ordered.
pub fn manifests_in(dir: &Path) -> Vec<ManifestKind> {
    let mut kinds = Vec::new();
    if dir.join(PACKAGE_JSON).is_file() {
        kinds.push(ManifestKind::PackageJson);
    }
    if dir.join(PYPROJECT_TOML).is_file() {
        kinds.push(ManifestKind::PyprojectToml);
    }
    kinds
}

/// Finds the nearest ancestor of `start` (including `start` itself) that
/// contains a `package.json` or `pyproject.toml`.
///
/// Only the nearest root is returned: a nested project shadows its parent,
/// matching how package managers treat nested manifests.
pub fn discover_root(start: &Path) -> Option<ProjectRoot> {
    for dir in start.ancestors() {
        let manifests = manifests_in(dir);
        if manifests.is_empty() {
            continue;
        }
        return Some(ProjectRoot {
            dir: canonicalize(dir),
            package_json: manifests
                .contains(&ManifestKind::PackageJson)
                .then(|| dir.join(PACKAGE_JSON)),
            pyproject_toml: manifests
                .contains(&ManifestKind::PyprojectToml)
                .then(|| dir.join(PYPROJECT_TOML)),
            manifests,
        });
    }
    None
}

/// Reads the `workspaces` declaration from a `package.json` file.
///
/// Accepts both the array form (`"workspaces": ["packages/*"]`) and the
/// object form (`"workspaces": {"packages": [...]}`). Returns an empty list
/// when the field is absent. Malformed JSON is a [`ErrorCode::ValidationError`].
pub fn read_workspace_patterns(package_json: &Path) -> Result<Vec<String>, AppError> {
    let text = fs::read_to_string(package_json).map_err(|e| {
        AppError::new(
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                ErrorCode::PermissionError
            } else {
                ErrorCode::OperationError
            },
            format!("failed to read '{}': {e}", package_json.display()),
        )
    })?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| {
        AppError::new(
            ErrorCode::ValidationError,
            format!("invalid JSON in '{}': {e}", package_json.display()),
        )
        .with_hint("Fix the package.json syntax and try again.")
    })?;

    let patterns = value
        .get("workspaces")
        .and_then(|w| {
            w.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .or_else(|| {
                    w.get("packages").and_then(|p| p.as_array()).map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect()
                    })
                })
        })
        .unwrap_or_default();
    Ok(patterns)
}

/// Expands workspace patterns relative to `root_dir` into member
/// directories that contain a `package.json`.
///
/// Supports `*` (within a path segment), `?`, and `**` (any depth).
/// `node_modules` and dot-directories are skipped. Results are deduplicated
/// by canonical path and sorted for deterministic output; the root itself is
/// excluded.
pub fn expand_members(root_dir: &Path, patterns: &[String]) -> Vec<PathBuf> {
    let root = canonicalize(root_dir);
    let mut members = BTreeSet::new();
    for pattern in patterns {
        for path in expand_pattern(&root, pattern) {
            let canonical = canonicalize(&path);
            if canonical == root {
                continue;
            }
            if canonical.join(PACKAGE_JSON).is_file() {
                members.insert(canonical);
            }
        }
    }
    members.into_iter().collect()
}

/// Discovers the project at `start` and, for npm workspaces, its members.
///
/// Returns `None` when no ancestor contains a recognized manifest.
pub fn discover(start: &Path) -> Result<Option<DiscoveredProject>, AppError> {
    let Some(root) = discover_root(start) else {
        return Ok(None);
    };
    let mut members = Vec::new();
    if let Some(package_json) = &root.package_json {
        let patterns = read_workspace_patterns(package_json)?;
        members = expand_members(&root.dir, &patterns);
    }
    Ok(Some(DiscoveredProject { root, members }))
}

/// A discovered project plus its resolved workspace members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredProject {
    /// The project root.
    pub root: ProjectRoot,
    /// Workspace member directories (npm `workspaces` only), sorted.
    pub members: Vec<PathBuf>,
}

fn canonicalize(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    /// `**` — matches zero or more directory levels.
    GlobStar,
    /// A literal name or a segment containing `*`/`?` wildcards.
    Pattern(String),
}

fn expand_pattern(root: &Path, pattern: &str) -> Vec<PathBuf> {
    let segments: Vec<Segment> = pattern
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .map(|s| {
            if s == "**" {
                Segment::GlobStar
            } else {
                Segment::Pattern(s.to_owned())
            }
        })
        .collect();
    let mut out = Vec::new();
    expand_at(root, &segments, &mut out);
    out
}

fn expand_at(dir: &Path, segments: &[Segment], out: &mut Vec<PathBuf>) {
    let Some((first, rest)) = segments.split_first() else {
        out.push(dir.to_path_buf());
        return;
    };
    match first {
        Segment::GlobStar => {
            // Zero directories consumed.
            expand_at(dir, rest, out);
            // One or more: recurse into each subdirectory keeping `**`.
            for sub in child_dirs(dir) {
                expand_at(&sub, segments, out);
            }
        }
        Segment::Pattern(pat) => {
            for entry in child_dirs(dir) {
                let name = entry.file_name().map(|n| n.to_string_lossy());
                if let Some(name) = name {
                    if segment_matches(pat, &name) {
                        expand_at(&entry, rest, out);
                    }
                }
            }
        }
    }
}

/// Returns immediate subdirectories of `dir`, sorted by name, skipping
/// `node_modules` and hidden entries for determinism and safety.
fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .map(|n| {
                            let n = n.to_string_lossy();
                            !n.starts_with('.') && n != "node_modules"
                        })
                        .unwrap_or(false)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    dirs.sort();
    dirs
}

/// Matches a single path segment against a pattern supporting `*` (any run
/// of characters) and `?` (single character).
fn segment_matches(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    segment_match_inner(&p, &n)
}

fn segment_match_inner(p: &[char], n: &[char]) -> bool {
    match (p.first(), n.first()) {
        (None, None) => true,
        (Some('*'), _) => {
            // `*` matches zero or more characters.
            (0..=n.len()).any(|skip| segment_match_inner(&p[1..], &n[skip..]))
        }
        (Some('?'), Some(_)) => segment_match_inner(&p[1..], &n[1..]),
        (Some(a), Some(b)) if a == b => segment_match_inner(&p[1..], &n[1..]),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn pkg(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(PACKAGE_JSON), "{}").unwrap();
    }

    #[test]
    fn detects_manifest_kinds() {
        let tmp = tempfile::tempdir().unwrap();
        pkg(tmp.path());
        fs::write(tmp.path().join(PYPROJECT_TOML), "[project]\nname='x'\n").unwrap();
        let kinds = manifests_in(tmp.path());
        assert_eq!(
            kinds,
            vec![ManifestKind::PackageJson, ManifestKind::PyprojectToml]
        );
    }

    #[test]
    fn discovers_nearest_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let nested = root.join("nested");
        pkg(&root);
        pkg(&nested);
        let deep = nested.join("a").join("b");
        fs::create_dir_all(&deep).unwrap();

        let found = discover_root(&deep).unwrap();
        assert_eq!(found.dir, canonicalize(&nested));
        assert_eq!(found.manifests, vec![ManifestKind::PackageJson]);
    }

    #[test]
    fn no_manifest_returns_none() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(discover_root(tmp.path()).is_none());
        assert!(discover(tmp.path()).unwrap().is_none());
    }

    #[test]
    fn nested_root_shadows_parent() {
        let tmp = tempfile::tempdir().unwrap();
        pkg(tmp.path());
        let inner = tmp.path().join("inner");
        fs::create_dir_all(inner.join("sub")).unwrap();
        fs::write(inner.join(PYPROJECT_TOML), "[project]\nname='y'\n").unwrap();
        let found = discover_root(&inner.join("sub")).unwrap();
        assert_eq!(found.dir, canonicalize(&inner));
        assert_eq!(found.manifests, vec![ManifestKind::PyprojectToml]);
    }

    #[test]
    fn reads_both_workspace_forms() {
        let tmp = tempfile::tempdir().unwrap();
        let pj = tmp.path().join(PACKAGE_JSON);
        fs::write(&pj, r#"{"workspaces": ["packages/*"]}"#).unwrap();
        assert_eq!(read_workspace_patterns(&pj).unwrap(), vec!["packages/*"]);
        fs::write(
            &pj,
            r#"{"workspaces": {"packages": ["apps/*", "libs/**"]}}"#,
        )
        .unwrap();
        assert_eq!(
            read_workspace_patterns(&pj).unwrap(),
            vec!["apps/*", "libs/**"]
        );
        fs::write(&pj, "{}").unwrap();
        assert!(read_workspace_patterns(&pj).unwrap().is_empty());
    }

    #[test]
    fn malformed_package_json_is_validation_error() {
        let tmp = tempfile::tempdir().unwrap();
        let pj = tmp.path().join(PACKAGE_JSON);
        fs::write(&pj, "{not json").unwrap();
        let err = read_workspace_patterns(&pj).unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert_eq!(err.exit_code(), 4);
    }

    #[test]
    fn expands_star_and_globstar_members() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        pkg(&root.join("packages/a"));
        pkg(&root.join("packages/b"));
        // Two levels below packages/* — must NOT match the single-level glob.
        pkg(&root.join("packages/b/nested/deep"));
        pkg(&root.join("libs/x"));
        pkg(&root.join("libs/x/y/z"));
        pkg(&root.join("apps/web"));
        // Non-member dirs and non-package dirs must be excluded.
        fs::create_dir_all(root.join("packages/not-a-package")).unwrap();
        fs::create_dir_all(root.join("node_modules/evil")).unwrap();

        let members = expand_members(
            root,
            &[
                "packages/*".to_owned(),
                "libs/**".to_owned(),
                "apps/**".to_owned(),
            ],
        );
        let names: Vec<String> = members
            .iter()
            .map(|p| {
                p.strip_prefix(canonicalize(root))
                    .unwrap()
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .collect();
        assert_eq!(
            names,
            vec![
                "apps/web".to_owned(),
                "libs/x".to_owned(),
                "libs/x/y/z".to_owned(),
                "packages/a".to_owned(),
                "packages/b".to_owned(),
            ]
        );
    }

    #[test]
    fn dedupes_overlapping_patterns() {
        let tmp = tempfile::tempdir().unwrap();
        pkg(&tmp.path().join("packages/a"));
        let members = expand_members(tmp.path(), &["packages/*".into(), "packages/a".into()]);
        assert_eq!(members.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_member_dirs_dedupe() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        pkg(&root.join("real/a"));
        std::os::unix::fs::symlink(root.join("real"), root.join("alias")).unwrap();
        let members = expand_members(root, &["*/a".to_owned()]);
        assert_eq!(members.len(), 1);
        assert!(members[0].ends_with("real/a"));
    }

    #[test]
    fn discover_returns_project_and_members() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("mono");
        pkg(&root);
        pkg(&root.join("packages/x"));
        fs::write(
            root.join(PACKAGE_JSON),
            r#"{"name":"mono","workspaces":["packages/*"]}"#,
        )
        .unwrap();
        // A member dir has its own package.json, so discovery from inside it
        // correctly resolves the member as the nearest root. Discover from a
        // manifest-free subdirectory to get the monorepo root.
        let deep = root.join("ci").join("job");
        fs::create_dir_all(&deep).unwrap();

        let found = discover(&deep).unwrap().unwrap();
        assert_eq!(found.root.dir, canonicalize(&root));
        assert_eq!(found.members.len(), 1);
        assert!(found.members[0].ends_with("packages/x"));
    }
}
