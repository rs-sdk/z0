use std::collections::BTreeMap;

use z0_npm::{DepSpec, Packument, resolve, resolve_direct, resolve_str};

fn packument(json: &str) -> Packument {
    serde_json::from_str(json).unwrap()
}

const LODASH: &str = r#"{
  "name": "lodash",
  "dist-tags": { "latest": "4.17.21", "beta": "5.0.0-rc.1" },
  "versions": {
    "4.17.20": {
      "version": "4.17.20",
      "dist": { "tarball": "https://r/lodash/-/lodash-4.17.20.tgz",
                "integrity": "sha512-AAAA", "shasum": "abc" }
    },
    "4.17.21": {
      "version": "4.17.21",
      "dependencies": { "dep-a": "^1.0.0" },
      "dist": { "tarball": "https://r/lodash/-/lodash-4.17.21.tgz",
                "integrity": "sha512-BBBB" }
    },
    "5.0.0-rc.1": {
      "version": "5.0.0-rc.1",
      "deprecated": "use lodash-es",
      "dist": { "tarball": "https://r/lodash/-/lodash-5.0.0-rc.1.tgz",
                "integrity": "sha512-CCCC" }
    }
  }
}"#;

#[test]
fn packument_parses_registry_shape() {
    let p = packument(LODASH);
    assert_eq!(p.name, "lodash");
    assert_eq!(p.dist_tags["latest"], "4.17.21");
    assert_eq!(p.versions.len(), 3);
    assert_eq!(p.versions["4.17.21"].dependencies["dep-a"], "^1.0.0");
    assert_eq!(
        p.versions["4.17.21"].dist.integrity.as_deref(),
        Some("sha512-BBBB")
    );
}

#[test]
fn dist_tag_resolution() {
    let p = packument(LODASH);
    let r = resolve_str(&p, "latest").unwrap();
    assert_eq!(r.version, "4.17.21");
    assert_eq!(r.tarball, "https://r/lodash/-/lodash-4.17.21.tgz");
    assert_eq!(r.integrity.as_deref(), Some("sha512-BBBB"));

    // beta tag → prerelease version
    let r = resolve_str(&p, "beta").unwrap();
    assert_eq!(r.version, "5.0.0-rc.1");
    assert_eq!(r.deprecated.as_deref(), Some("use lodash-es"));

    // missing tag → error
    assert!(resolve_str(&p, "nonexistent").is_err());
}

#[test]
fn range_resolution_picks_max_satisfying() {
    let p = packument(LODASH);
    let r = resolve_str(&p, "^4.0.0").unwrap();
    assert_eq!(r.version, "4.17.21");

    let r = resolve_str(&p, "4.17.20").unwrap();
    assert_eq!(r.version, "4.17.20");

    // prerelease excluded unless range mentions one
    assert!(resolve_str(&p, "*").is_ok()); // resolves to 4.17.21, not rc
    let r = resolve_str(&p, "*").unwrap();
    assert_eq!(r.version, "4.17.21");
    let r = resolve_str(&p, ">=5.0.0-rc.1").unwrap();
    assert_eq!(r.version, "5.0.0-rc.1");

    // unsatisfiable
    assert!(resolve_str(&p, ">=6.0.0").is_err());
}

#[test]
fn spec_classification() {
    assert!(matches!(
        DepSpec::parse("^1.2.3").unwrap(),
        DepSpec::Range(_)
    ));
    assert!(matches!(DepSpec::parse("latest").unwrap(), DepSpec::Tag(_)));
    assert!(matches!(DepSpec::parse("beta").unwrap(), DepSpec::Tag(_)));
    assert!(matches!(
        DepSpec::parse("file:../local").unwrap(),
        DepSpec::Unsupported(_)
    ));
    assert!(matches!(
        DepSpec::parse("git+https://x/y.git").unwrap(),
        DepSpec::Unsupported(_)
    ));
    assert!(matches!(
        DepSpec::parse("workspace:*"),
        Ok(DepSpec::Unsupported(_))
    ));
    match DepSpec::parse("npm:lodash@^4.17.0").unwrap() {
        DepSpec::Alias { name, spec } => {
            assert_eq!(name, "lodash");
            assert_eq!(spec, "^4.17.0");
        }
        other => panic!("expected alias, got {other:?}"),
    }
}

#[test]
fn resolve_direct_fetches_and_records() {
    let p = packument(LODASH);
    let mut deps = BTreeMap::new();
    deps.insert("lodash".to_string(), "^4.0.0".to_string());
    deps.insert("left-pad".to_string(), "1.3.0".to_string());

    let other = r#"{
      "name": "left-pad",
      "dist-tags": { "latest": "1.3.0" },
      "versions": {
        "1.3.0": { "version": "1.3.0",
          "dist": { "tarball": "https://r/lp.tgz", "integrity": "sha512-DDD" } }
      }
    }"#;
    let other = packument(other);

    let out = resolve_direct(&deps, |name| {
        Ok(if name == "lodash" {
            p.clone()
        } else {
            other.clone()
        })
    })
    .unwrap();
    assert_eq!(out["lodash"].version, "4.17.21");
    assert_eq!(out["left-pad"].version, "1.3.0");
}

#[test]
fn alias_resolves_against_real_package() {
    let p = packument(LODASH);
    let mut deps = BTreeMap::new();
    deps.insert("my-lodash".to_string(), "npm:lodash@^4.0.0".to_string());
    let out = resolve_direct(&deps, |_| Ok(p.clone())).unwrap();
    assert_eq!(out["my-lodash"].version, "4.17.21");
    assert!(out["my-lodash"].tarball.contains("lodash-4.17.21"));
}

#[test]
fn unsupported_spec_errors_in_resolution() {
    let p = packument(LODASH);
    let mut deps = BTreeMap::new();
    deps.insert("local".to_string(), "file:../x".to_string());
    let r = resolve_direct(&deps, |_| Ok(p.clone()));
    assert!(r.is_err());
}

#[test]
fn resolve_on_alias_and_unsupported_errors() {
    let p = packument(LODASH);
    assert!(resolve(&p, &DepSpec::parse("npm:lodash@^4").unwrap()).is_err());
    assert!(resolve(&p, &DepSpec::parse("file:../x").unwrap()).is_err());
}
