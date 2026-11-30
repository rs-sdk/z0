use std::collections::BTreeMap;

use z0_core::error::ErrorCode;
use z0_lockfile::{
    CURRENT_SCHEMA_VERSION, LOCKFILE_NAME, Lockfile, Migration, NpmPackage, NpmSection,
    PythonArtifact, PythonArtifactKind, PythonDependency, PythonPackage, PythonSection, Source,
    migrate_forward,
};

fn npm_pkg(name: &str, version: &str) -> NpmPackage {
    NpmPackage {
        name: name.to_string(),
        version: version.to_string(),
        source: Source::Registry,
        resolved: Some(format!(
            "https://registry.npmjs.org/{name}/-/{name}-{version}.tgz"
        )),
        integrity: Some("sha512-AAAA".to_string()),
        dev: false,
        optional: false,
        peer: false,
        alias_of: None,
        dependencies: BTreeMap::new(),
    }
}

fn py_pkg(name: &str, version: &str) -> PythonPackage {
    PythonPackage {
        name: name.to_string(),
        version: version.to_string(),
        source: Source::Registry,
        requires_python: None,
        artifacts: vec![PythonArtifact {
            kind: PythonArtifactKind::Wheel,
            url: format!("https://files.pythonhosted.org/{name}-{version}-py3-none-any.whl"),
            hash: "sha256:bbbb".to_string(),
        }],
        dependencies: vec![],
    }
}

#[test]
fn empty_lockfile_is_minimal() {
    let lf = Lockfile::new();
    assert_eq!(lf.to_toml().unwrap(), "schema_version = 1\n");
}

#[test]
fn full_lockfile_roundtrips() {
    let mut dep = npm_pkg("react", "19.0.0");
    dep.dependencies
        .insert("loose-envify".to_string(), "^1.1.0".to_string());
    let mut alias = npm_pkg("ui", "1.0.0");
    alias.alias_of = Some("react".to_string());

    let mut requests = py_pkg("requests", "2.32.3");
    requests.requires_python = Some(">=3.8".to_string());
    requests.dependencies.push(PythonDependency {
        name: "certifi".to_string(),
        specifier: ">=2017.4.17".to_string(),
        marker: Some("python_version >= '3.6'".to_string()),
        extra: None,
    });

    let lf = Lockfile {
        schema_version: CURRENT_SCHEMA_VERSION,
        npm: Some(NpmSection {
            packages: vec![dep, alias],
        }),
        python: Some(PythonSection {
            requires_python: Some(">=3.9".to_string()),
            packages: vec![requests],
        }),
    };

    let text = lf.to_toml().unwrap();
    let parsed = Lockfile::parse(&text).unwrap();
    assert_eq!(parsed, lf.sorted());

    // Spot-check canonical TOML shape.
    assert!(text.starts_with("schema_version = 1\n"));
    // `[npm]` has no scalar keys of its own, so TOML implies it via
    // `[[npm.packages]]` rather than emitting a bare `[npm]` header.
    assert!(text.contains("[[npm.packages]]\n"));
    assert!(text.contains("alias_of = \"react\""));
    assert!(text.contains("[npm.packages.dependencies]\n"));
    assert!(text.contains("[python]\n"));
    assert!(text.contains("requires_python = \">=3.9\""));
    assert!(text.contains("[[python.packages.artifacts]]\n"));
    assert!(text.contains("[[python.packages.dependencies]]\n"));
    assert!(text.contains("marker = \"python_version >= '3.6'\""));
    assert!(text.ends_with('\n'));
}

#[test]
fn serialization_is_deterministic_regardless_of_insertion_order() {
    let a = Lockfile {
        schema_version: CURRENT_SCHEMA_VERSION,
        npm: Some(NpmSection {
            packages: vec![
                npm_pkg("zeta", "2.0.0"),
                npm_pkg("alpha", "1.0.0"),
                npm_pkg("mid", "1.5.0"),
            ],
        }),
        python: None,
    };
    let b = Lockfile {
        schema_version: CURRENT_SCHEMA_VERSION,
        npm: Some(NpmSection {
            packages: vec![
                npm_pkg("mid", "1.5.0"),
                npm_pkg("zeta", "2.0.0"),
                npm_pkg("alpha", "1.0.0"),
            ],
        }),
        python: None,
    };
    assert_eq!(a.to_toml().unwrap(), b.to_toml().unwrap());

    // Canonical order is by (name, version, resolved).
    let text = a.to_toml().unwrap();
    let alpha = text.find("name = \"alpha\"").unwrap();
    let mid = text.find("name = \"mid\"").unwrap();
    let zeta = text.find("name = \"zeta\"").unwrap();
    assert!(alpha < mid && mid < zeta);
}

#[test]
fn python_artifacts_and_dependencies_sort_canonically() {
    let mut pkg = py_pkg("demo", "1.0");
    pkg.artifacts = vec![
        PythonArtifact {
            kind: PythonArtifactKind::Sdist,
            url: "https://x/demo-1.0.tar.gz".to_string(),
            hash: "sha256:sdist".to_string(),
        },
        PythonArtifact {
            kind: PythonArtifactKind::Wheel,
            url: "https://x/demo-1.0-py3-none-any.whl".to_string(),
            hash: "sha256:wheel".to_string(),
        },
    ];
    pkg.dependencies = vec![
        PythonDependency {
            name: "zdep".to_string(),
            specifier: ">=1".to_string(),
            marker: None,
            extra: None,
        },
        PythonDependency {
            name: "adep".to_string(),
            specifier: ">=1".to_string(),
            marker: None,
            extra: Some("test".to_string()),
        },
    ];
    let lf = Lockfile {
        schema_version: CURRENT_SCHEMA_VERSION,
        npm: None,
        python: Some(PythonSection {
            requires_python: None,
            packages: vec![pkg],
        }),
    };
    let text = lf.to_toml().unwrap();
    // Wheels sort before sdists; dependencies by name.
    assert!(text.find("py3-none-any.whl").unwrap() < text.find(".tar.gz").unwrap());
    assert!(text.find("name = \"adep\"").unwrap() < text.find("name = \"zdep\"").unwrap());
    // Roundtrip preserves content.
    assert_eq!(Lockfile::parse(&text).unwrap(), lf.sorted());
}

#[test]
fn default_fields_are_omitted_from_output() {
    let lf = Lockfile {
        schema_version: CURRENT_SCHEMA_VERSION,
        npm: Some(NpmSection {
            packages: vec![NpmPackage {
                dev: false,
                optional: false,
                peer: false,
                ..npm_pkg("bare", "0.0.1")
            }],
        }),
        python: None,
    };
    let text = lf.to_toml().unwrap();
    assert!(!text.contains("dev ="));
    assert!(!text.contains("optional ="));
    assert!(!text.contains("peer ="));
    assert!(text.contains("source = \"registry\""));
}

#[test]
fn newer_schema_version_is_rejected() {
    let err = Lockfile::parse("schema_version = 99\n").unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
    assert_eq!(err.exit_code(), 4);
    assert!(err.message.contains("99"));
    assert!(err.hint.unwrap().contains("Upgrade z0"));
}

#[test]
fn missing_or_bad_schema_version_is_rejected() {
    for text in [
        "[npm]\n",
        "schema_version = \"1\"\n",
        "schema_version = -1\n",
        "schema_version = 1.5\n",
    ] {
        let err = Lockfile::parse(text).unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError, "input: {text}");
        assert!(err.message.contains("schema_version"), "input: {text}");
    }
}

#[test]
fn too_old_version_is_rejected() {
    let err = Lockfile::parse("schema_version = 0\n").unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
    assert!(err.message.contains("too old"));
}

#[test]
fn unknown_fields_are_rejected() {
    let err = Lockfile::parse("schema_version = 1\nfuture_field = true\n").unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
    assert!(err.message.contains("future_field"));

    let err = Lockfile::parse(
        "schema_version = 1\n[[npm.packages]]\nname = \"x\"\nversion = \"1\"\nbogus = 1\n",
    )
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
}

#[test]
fn malformed_toml_is_validation_error() {
    let err = Lockfile::parse("this is = = not toml [").unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
    assert_eq!(err.exit_code(), 4);
}

#[test]
fn unknown_top_level_key_is_rejected() {
    let err = Lockfile::parse("schema_version = 1\npackages = []\n").unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
}

#[test]
fn write_atomic_then_read_roundtrips() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(LOCKFILE_NAME);
    let lf = Lockfile {
        schema_version: CURRENT_SCHEMA_VERSION,
        npm: Some(NpmSection {
            packages: vec![npm_pkg("left-pad", "1.3.0")],
        }),
        python: None,
    };
    lf.write_atomic(&path).unwrap();
    let parsed = Lockfile::read(&path).unwrap();
    assert_eq!(parsed, lf.sorted());
    // No temp files left behind.
    let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name() != LOCKFILE_NAME)
        .collect();
    assert!(leftovers.is_empty(), "leftover files: {leftovers:?}");
}

#[test]
fn read_missing_file_is_operation_error() {
    let tmp = tempfile::tempdir().unwrap();
    let err = Lockfile::read(tmp.path().join("nope.lock")).unwrap_err();
    assert_eq!(err.code, ErrorCode::OperationError);
    assert_eq!(err.exit_code(), 6);
}

#[test]
fn migrate_forward_applies_registered_steps() {
    // Synthetic v0 -> v1 migration: renames `old_name` to `name`.
    fn v0_to_v1(value: &mut toml::Value) -> Result<(), z0_core::error::AppError> {
        let table = value.as_table_mut().unwrap();
        if let Some(toml::Value::Table(pkg)) = table.get_mut("pkg") {
            if let Some(old) = pkg.remove("old_name") {
                pkg.insert("name".to_string(), old);
            }
        }
        Ok(())
    }
    let migrations = [Migration {
        from: 0,
        to: 1,
        apply: v0_to_v1,
    }];
    let value: toml::Value =
        toml::from_str("schema_version = 0\n[pkg]\nold_name = \"demo\"\nversion = \"1.0\"\n")
            .unwrap();
    let migrated = migrate_forward(value, &migrations).unwrap();
    let pkg = migrated.get("pkg").unwrap();
    assert_eq!(pkg.get("name").unwrap().as_str(), Some("demo"));
    assert!(pkg.get("old_name").is_none());
    assert_eq!(
        migrated.get("schema_version").unwrap().as_integer(),
        Some(1)
    );
}

#[test]
fn migrate_forward_rejects_missing_path_and_overshoot() {
    // No migration registered for version 0.
    let value: toml::Value = toml::from_str("schema_version = 0\n").unwrap();
    let err = migrate_forward(value, &[]).unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
    assert!(err.message.contains("no migration path"));

    // A step targeting beyond CURRENT is not eligible.
    fn noop(_: &mut toml::Value) -> Result<(), z0_core::error::AppError> {
        Ok(())
    }
    let value: toml::Value = toml::from_str("schema_version = 0\n").unwrap();
    let err = migrate_forward(
        value,
        &[Migration {
            from: 0,
            to: CURRENT_SCHEMA_VERSION + 1,
            apply: noop,
        }],
    )
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);
}

#[test]
fn migrate_forward_is_noop_at_current_version() {
    let value: toml::Value = toml::from_str("schema_version = 1\nextra = 1\n").unwrap();
    let out = migrate_forward(value, &[]).unwrap();
    assert_eq!(out.get("schema_version").unwrap().as_integer(), Some(1));
}
