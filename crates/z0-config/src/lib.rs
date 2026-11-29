//! Layered `z0.toml` configuration discovery, loading, and schema validation.
//!
//! Configuration is layered, lowest to highest precedence:
//!
//! 1. Global config (`$XDG_CONFIG_HOME/z0/z0.toml` or
//!    `$HOME/.config/z0/z0.toml` on Unix; `%APPDATA%/z0/z0.toml` on Windows).
//! 2. Ancestor `z0.toml` files, from the filesystem root down toward the
//!    working directory (farther ancestors are lower precedence).
//! 3. The nearest `z0.toml` to the working directory (highest precedence).
//!
//! Tables merge recursively; scalar and array values are replaced by
//! higher-precedence layers. The accepted key schema is the v1 set defined
//! by ADR-0004 (`docs/decisions/ADR-0004-z0-toml-responsibilities.md`);
//! unknown keys produce warning diagnostics so older binaries tolerate
//! newer config files.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use z0_core::diagnostics::{Diagnostic, Level};
use z0_core::error::{AppError, ErrorCode};

/// File name recognized as z0 configuration in every directory layer.
pub const CONFIG_FILE_NAME: &str = "z0.toml";

/// Which configuration layer a [`Layer`] represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerKind {
    /// User-level global configuration.
    Global,
    /// Project-level configuration found in an ancestor directory.
    Project,
}

/// A single configuration file in the layer stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    /// Layer classification.
    pub kind: LayerKind,
    /// Absolute or relative path to the `z0.toml` file.
    pub path: PathBuf,
}

impl Layer {
    /// Reads the layer's TOML contents.
    pub fn read(&self) -> Result<String, AppError> {
        fs::read_to_string(&self.path).map_err(|e| {
            let code = if e.kind() == std::io::ErrorKind::PermissionDenied {
                ErrorCode::PermissionError
            } else {
                ErrorCode::ConfigError
            };
            AppError::new(
                code,
                format!("failed to read config file '{}': {e}", self.path.display()),
            )
        })
    }
}

/// Returns the platform default path for the global `z0.toml`, if the
/// environment provides enough information to compute one.
///
/// Unix: `$XDG_CONFIG_HOME/z0/z0.toml`, falling back to
/// `$HOME/.config/z0/z0.toml`. Windows: `%APPDATA%/z0/z0.toml`, falling back
/// to `%USERPROFILE%/.config/z0/z0.toml`.
pub fn default_global_path() -> Option<PathBuf> {
    #[cfg(unix)]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return Some(PathBuf::from(xdg).join("z0").join(CONFIG_FILE_NAME));
            }
        }
        std::env::var_os("HOME").filter(|h| !h.is_empty()).map(|h| {
            PathBuf::from(h)
                .join(".config")
                .join("z0")
                .join(CONFIG_FILE_NAME)
        })
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            if !appdata.is_empty() {
                return Some(PathBuf::from(appdata).join("z0").join(CONFIG_FILE_NAME));
            }
        }
        std::env::var_os("USERPROFILE")
            .filter(|h| !h.is_empty())
            .map(|h| {
                PathBuf::from(h)
                    .join(".config")
                    .join("z0")
                    .join(CONFIG_FILE_NAME)
            })
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

/// Finds every `z0.toml` in `start`'s ancestor directories (including `start`
/// itself), ordered lowest to highest precedence: farthest ancestor first,
/// nearest last. Does not consult the global layer; use [`discover`].
pub fn discover_project_layers(start: &Path) -> Vec<Layer> {
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in start.ancestors() {
        let candidate = dir.join(CONFIG_FILE_NAME);
        if candidate.is_file() {
            found.push(candidate);
        }
    }
    // `ancestors` yields nearest first; reverse for low→high precedence.
    found.reverse();
    found
        .into_iter()
        .map(|path| Layer {
            kind: LayerKind::Project,
            path,
        })
        .collect()
}

/// Discovers the full configuration layer stack applicable at `start`,
/// ordered lowest to highest precedence.
///
/// `global` is the optional global config path (typically
/// [`default_global_path`]); it is included only when the file exists.
pub fn discover(start: &Path, global: Option<&Path>) -> Vec<Layer> {
    let mut layers = Vec::new();
    if let Some(global) = global {
        if global.is_file() {
            layers.push(Layer {
                kind: LayerKind::Global,
                path: global.to_path_buf(),
            });
        }
    }
    layers.extend(discover_project_layers(start));
    layers
}

/// The v1 `z0.toml` key schema from ADR-0004, as dotted key paths.
///
/// `z0.toml` configures z0 tool behavior only; dependency and project
/// metadata remain owned by `package.json`/`pyproject.toml`.
pub const V1_SCHEMA_KEYS: &[&str] = &["log.level", "cache.dir", "network.offline", "shell.prefer"];

/// The accepted `z0.toml` key schema, expressed as dotted key paths.
///
/// A path in the set is a leaf value; any proper prefix of a path must be a
/// TOML table. See ADR-0004 for responsibilities and precedence.
#[derive(Debug, Clone, Default)]
pub struct Schema {
    leaves: BTreeSet<String>,
}

impl Schema {
    /// Creates a schema that accepts no keys.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Creates a schema from dotted key paths such as `"cache.max_size"`.
    /// Intermediate path segments are implicitly tables.
    pub fn new<I, S>(paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            leaves: paths.into_iter().map(Into::into).collect(),
        }
    }

    /// The v1 schema defined by ADR-0004.
    pub fn v1() -> Self {
        Self::new(V1_SCHEMA_KEYS.iter().copied())
    }

    fn check(&self, dotted: &str) -> KeyKind {
        if self.leaves.contains(dotted) {
            return KeyKind::Leaf;
        }
        let prefix = format!("{dotted}.");
        if self.leaves.iter().any(|p| p.starts_with(&prefix)) {
            return KeyKind::Table;
        }
        KeyKind::Unknown
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyKind {
    Leaf,
    Table,
    Unknown,
}

/// Result of loading and merging a layer stack.
#[derive(Debug)]
pub struct LoadedConfig {
    /// Layers that were applied, lowest to highest precedence.
    pub layers: Vec<Layer>,
    /// Merged configuration table.
    pub values: toml::Table,
    /// Non-fatal diagnostics (currently: unknown-key warnings).
    pub diagnostics: Vec<Diagnostic>,
}

/// Loads, validates, and merges the given layers.
///
/// Malformed TOML or unreadable files are fatal [`AppError`]s with
/// [`ErrorCode::ConfigError`]/[`ErrorCode::PermissionError`]; schema issues
/// are collected as warning [`Diagnostic`]s.
pub fn load(layers: &[Layer], schema: &Schema) -> Result<LoadedConfig, AppError> {
    let mut merged = toml::Table::new();
    let mut diagnostics = Vec::new();

    for layer in layers {
        let text = layer.read()?;
        let (table, layer_diags) =
            parse_and_validate(&layer.path.display().to_string(), &text, schema)?;
        diagnostics.extend(layer_diags);
        merge_tables(&mut merged, &table);
    }

    Ok(LoadedConfig {
        layers: layers.to_vec(),
        values: merged,
        diagnostics,
    })
}

/// Parses TOML text, validates it against `schema`, and returns the table
/// plus any non-fatal diagnostics. `name` is used in error messages.
pub fn parse_and_validate(
    name: &str,
    text: &str,
    schema: &Schema,
) -> Result<(toml::Table, Vec<Diagnostic>), AppError> {
    let value: toml::Value = toml::from_str(text).map_err(|e| {
        AppError::new(
            ErrorCode::ConfigError,
            format!("invalid TOML in {name}: {e}"),
        )
        .with_hint("Fix the TOML syntax and try again.")
    })?;
    let table = match value {
        toml::Value::Table(t) => t,
        _ => {
            return Err(AppError::new(
                ErrorCode::ConfigError,
                format!("config file {name} must contain a TOML table at the top level"),
            ));
        }
    };
    let mut diagnostics = Vec::new();
    validate_table(&table, "", schema, &mut diagnostics);
    Ok((table, diagnostics))
}

fn validate_table(
    table: &toml::Table,
    prefix: &str,
    schema: &Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (key, value) in table {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match schema.check(&path) {
            KeyKind::Leaf => {}
            KeyKind::Table => match value {
                toml::Value::Table(inner) => validate_table(inner, &path, schema, diagnostics),
                _ => diagnostics.push(
                    Diagnostic::new(
                        Level::Warning,
                        format!("configuration key '{path}' must be a table"),
                    )
                    .with_hint(format!("'{path}' is a table in the z0.toml schema")),
                ),
            },
            KeyKind::Unknown => diagnostics.push(
                Diagnostic::new(
                    Level::Warning,
                    format!("unknown configuration key '{path}'"),
                )
                .with_hint("z0.toml keys are defined by the z0 schema; see docs/CONFIG.md"),
            ),
        }
    }
}

/// Recursively merges `overlay` into `base`; overlay wins on conflicts.
/// Tables merge key-by-key; all other values are replaced.
fn merge_tables(base: &mut toml::Table, overlay: &toml::Table) {
    for (key, value) in overlay {
        match (base.get_mut(key), value) {
            (Some(toml::Value::Table(base_inner)), toml::Value::Table(overlay_inner)) => {
                merge_tables(base_inner, overlay_inner);
            }
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

/// Convenience: discover layers at `start` and load them with the v1
/// schema from ADR-0004.
pub fn load_discovered(start: &Path) -> Result<LoadedConfig, AppError> {
    let layers = discover(start, default_global_path().as_deref());
    load(&layers, &Schema::v1())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_config(dir: &Path, text: &str) -> PathBuf {
        let path = dir.join(CONFIG_FILE_NAME);
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn discovers_ancestor_layers_in_precedence_order() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mid = root.join("a").join("b");
        let leaf = mid.join("c").join("d");
        fs::create_dir_all(&leaf).unwrap();
        write_config(root, "# root");
        write_config(&mid, "# mid");

        let layers = discover_project_layers(&leaf);
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].path, root.join(CONFIG_FILE_NAME));
        assert_eq!(layers[1].path, mid.join(CONFIG_FILE_NAME));
        assert!(layers.iter().all(|l| l.kind == LayerKind::Project));
    }

    #[test]
    fn no_config_files_yields_empty_layers() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(discover_project_layers(tmp.path()).is_empty());
        assert!(discover(tmp.path(), None).is_empty());
    }

    #[test]
    fn discover_prepends_existing_global_layer() {
        let tmp = tempfile::tempdir().unwrap();
        let global = tmp.path().join("global.toml");
        fs::write(&global, "# global").unwrap();
        write_config(tmp.path(), "# project");

        let layers = discover(tmp.path(), Some(&global));
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].kind, LayerKind::Global);
        assert_eq!(layers[1].kind, LayerKind::Project);
    }

    #[test]
    fn discover_skips_missing_global() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("nope.toml");
        assert!(discover(tmp.path(), Some(&missing)).is_empty());
    }

    #[test]
    fn empty_schema_warns_on_every_key() {
        let (_table, diags) =
            parse_and_validate("test", "foo = 1\n[bar]\nbaz = 2\n", &Schema::empty()).unwrap();
        // Unknown subtrees report only their top-level key.
        assert_eq!(diags.len(), 2);
        assert!(
            diags
                .iter()
                .all(|d| d.message.contains("unknown configuration key"))
        );
        assert!(diags[0].message.contains("'bar'"));
        assert!(diags[1].message.contains("'foo'"));
    }

    #[test]
    fn schema_allows_listed_leaf_and_implicit_tables() {
        let schema = Schema::new(["cache.max_size", "cache.dir"]);
        let (_t, diags) = parse_and_validate(
            "test",
            "[cache]\nmax_size = 10\ndir = \"/tmp\"\nother = 1\n",
            &schema,
        )
        .unwrap();
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("'cache.other'"));
    }

    #[test]
    fn leaf_keys_accept_any_value_shape() {
        // Leaf entries do not constrain the TOML value type; value kinds are
        // defined by Z0-009 when z0.toml responsibilities are finalized.
        let schema = Schema::new(["version"]);
        let (_t, diags) = parse_and_validate("test", "[version]\nmajor = 1\n", &schema).unwrap();
        assert!(diags.is_empty());
    }

    #[test]
    fn v1_schema_accepts_adr_keys_and_rejects_ecosystem_keys() {
        let (_t, diags) = parse_and_validate(
            "z0.toml",
            "[log]\nlevel = \"debug\"\n[cache]\ndir = \".z0/cache\"\n[network]\noffline = true\n[shell]\nprefer = \"bash\"\n",
            &Schema::v1(),
        )
        .unwrap();
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");

        // Dependency/project metadata belongs to ecosystem manifests
        // (ADR-0004); z0.toml must not redeclare it.
        let (_t, diags) = parse_and_validate(
            "z0.toml",
            "[dependencies]\nreact = \"^19\"\n",
            &Schema::v1(),
        )
        .unwrap();
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("'dependencies'"));
    }

    #[test]
    fn table_used_as_scalar_warns() {
        let schema = Schema::new(["cache.max_size"]);
        let (_t, diags) = parse_and_validate("test", "cache = 5\n", &schema).unwrap();
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("'cache' must be a table"));
    }

    #[test]
    fn malformed_toml_is_config_error() {
        let err =
            parse_and_validate("bad.toml", "this is = = not toml [", &Schema::empty()).unwrap_err();
        assert_eq!(err.code, ErrorCode::ConfigError);
        assert_eq!(err.exit_code(), 3);
        assert!(err.message.contains("bad.toml"));
    }

    #[test]
    fn merge_prefers_later_layers_and_merges_tables() {
        let mut base: toml::Table =
            toml::from_str("[cache]\nsize = 1\ndir = \"/old\"\nother = true\n").unwrap();
        let overlay: toml::Table =
            toml::from_str("[cache]\nsize = 2\ndir = \"/new\"\n[[bin]]\nname = \"x\"\n").unwrap();
        merge_tables(&mut base, &overlay);
        let cache = base["cache"].as_table().unwrap();
        assert_eq!(cache["size"].as_integer(), Some(2));
        assert_eq!(cache["dir"].as_str(), Some("/new"));
        assert_eq!(cache["other"].as_bool(), Some(true));
        assert!(base["bin"].is_array());
    }

    #[test]
    fn load_merges_global_and_project_with_project_winning() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let project = root.join("proj");
        fs::create_dir_all(&project).unwrap();
        let global = root.join("global.toml");
        let project_cfg = write_config(&project, "[cache]\nsize = 2\n");
        fs::write(&global, "[cache]\nsize = 1\ndir = \"/g\"\n").unwrap();

        let schema = Schema::new(["cache.size", "cache.dir"]);
        let layers = vec![
            Layer {
                kind: LayerKind::Global,
                path: global,
            },
            Layer {
                kind: LayerKind::Project,
                path: project_cfg,
            },
        ];
        let loaded = load(&layers, &schema).unwrap();
        let cache = loaded.values["cache"].as_table().unwrap();
        assert_eq!(cache["size"].as_integer(), Some(2));
        assert_eq!(cache["dir"].as_str(), Some("/g"));
        assert!(loaded.diagnostics.is_empty());
    }

    #[test]
    fn unreadable_or_invalid_layer_is_fatal() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing.toml");
        let layers = vec![Layer {
            kind: LayerKind::Project,
            path: missing,
        }];
        let err = load(&layers, &Schema::empty()).unwrap_err();
        assert_eq!(err.code, ErrorCode::ConfigError);
    }
}
