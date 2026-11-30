use std::str::FromStr;

use z0_python::pypi::{self, PypiResponse};
use z0_python::wheel::{InterpreterTags, parse_wheel_filename};
use z0_python::{
    ExtraName, MarkerEnvironment, MarkerEnvironmentBuilder, Version, VersionSpecifiers,
    parse_requirement, version_satisfies,
};

fn env() -> MarkerEnvironment {
    MarkerEnvironment::try_from(MarkerEnvironmentBuilder {
        implementation_name: "cpython",
        implementation_version: "3.12.1",
        os_name: "posix",
        platform_machine: "x86_64",
        platform_python_implementation: "CPython",
        platform_release: "6.5.0",
        platform_system: "Linux",
        platform_version: "#1 SMP",
        python_full_version: "3.12.1",
        python_version: "3.12",
        sys_platform: "linux",
    })
    .unwrap()
}

fn extra(s: &str) -> ExtraName {
    ExtraName::from_str(s).unwrap()
}

// ---------- PEP 440 ----------

#[test]
fn pep440_versions_parse_and_order() {
    let ordered = [
        "1.0.dev1",
        "1.0a1.dev1", // dev release of a1 sorts before a1
        "1.0a1",
        "1.0a2",
        "1.0b1",
        "1.0rc1",
        "1.0",
        "1.0.post1.dev1", // dev release of post1 sorts before post1
        "1.0.post1",
        "1.0.1",
        "2.0",
        "1!1.0", // epoch dominates release: 1!0.0 > 2.0
    ];
    let vs: Vec<Version> = ordered
        .iter()
        .map(|s| Version::from_str(s).unwrap())
        .collect();
    for (i, w) in vs.windows(2).enumerate() {
        assert!(w[0] < w[1], "{} should be < {}", ordered[i], ordered[i + 1]);
    }
    // release padding: 1.0 == 1.0.0 in precedence
    assert_eq!(
        Version::from_str("1.0")
            .unwrap()
            .cmp(&Version::from_str("1.0.0").unwrap()),
        std::cmp::Ordering::Equal
    );
}

#[test]
fn pep440_specifiers() {
    let cases: &[(&str, &str, bool)] = &[
        (">=1.4.5", "1.4.5", true),
        (">=1.4.5", "1.4.4", false),
        ("~=2.2", "2.9", true),
        ("~=2.2", "3.0", false),
        ("~=1.4.5", "1.4.6", true),
        ("~=1.4.5", "1.5.0", false),
        ("==1.1.*", "1.1.9", true),
        ("==1.1.*", "1.2.0", false),
        ("==1.1", "1.1.0", true), // implicit wildcard padding
        ("!=1.1.3", "1.1.4", true),
        ("!=1.1.3", "1.1.3", false),
        (">=1.0,<2.0", "1.5.0", true),
        (">=1.0,<2.0", "2.0.0", false),
        ("===arbitrary-string", "1.0", false), // === is literal
    ];
    for (spec, ver, want) in cases {
        let v = Version::from_str(ver).unwrap();
        let got = if spec.starts_with("===") {
            // === compares verbatim strings
            VersionSpecifiers::from_str(spec).is_ok() && {
                let specifiers = VersionSpecifiers::from_str(spec).unwrap();
                specifiers.contains(&v)
            }
        } else {
            version_satisfies(spec, &v).unwrap()
        };
        assert_eq!(got, *want, "{spec} vs {ver}");
    }
    // `contains` is raw operator matching — prerelease exclusion is
    // caller policy (see max_satisfying), matching PEP 440/packaging.
    let v = Version::from_str("1.5.0rc1").unwrap();
    assert!(version_satisfies(">=1.0", &v).unwrap());
}

// ---------- PEP 508 ----------

#[test]
fn requirement_parsing() {
    let r =
        parse_requirement("requests[security,tests] >=2.8.1, ==2.8.* ; python_version > \"3.8\"")
            .unwrap();
    assert_eq!(r.name.to_string(), "requests");
    assert_eq!(r.extras.len(), 2);
    let env = env();
    assert!(r.evaluate_markers(&env, &[]));

    // name only, no spec, no marker
    let r2 = parse_requirement("simplejson").unwrap();
    assert!(r2.version_or_url.is_none());

    // direct URL reference parses (version_or_url = Url)
    let r3 = parse_requirement("pip @ https://github.com/pypa/pip/archive/22.0.2.zip").unwrap();
    assert!(matches!(
        r3.version_or_url,
        Some(pep508_rs::VersionOrUrl::Url(_))
    ));

    // invalid requirement errors
    assert!(parse_requirement("not a valid!!! requirement").is_err());
}

#[test]
fn markers_and_extras() {
    let env = env();
    // extra-gated dependency
    let r = parse_requirement("pytest ; extra == 'test'").unwrap();
    assert!(!r.evaluate_markers(&env, &[]));
    assert!(r.evaluate_markers(&env, &[extra("test")]));

    // compound markers
    let r = parse_requirement("foo ; python_version >= '3.8' and sys_platform == 'linux'").unwrap();
    assert!(r.evaluate_markers(&env, &[]));
    let r = parse_requirement("foo ; python_version < '3.0' or os_name == 'nt'").unwrap();
    assert!(!r.evaluate_markers(&env, &[]));
    // `not` is not part of the PEP 508 marker grammar (only `not in`),
    // so pep508_rs rejects it — rewrite without it.
    let r = parse_requirement("foo ; python_version >= '3.0'").unwrap();
    assert!(r.evaluate_markers(&env, &[]));

    // platform-specific
    let r = parse_requirement("pywin32 ; sys_platform == 'win32'").unwrap();
    assert!(!r.evaluate_markers(&env, &[]));
    let r = parse_requirement("colorama ; sys_platform == 'win32'").unwrap();
    assert!(!r.evaluate_markers(&env, &[]));
}

// ---------- wheel tags ----------

#[test]
fn wheel_filename_parsing() {
    let w = parse_wheel_filename("requests-2.31.0-py3-none-any.whl").unwrap();
    assert_eq!(w.distribution, "requests");
    assert_eq!(w.version, "2.31.0");
    assert!(w.build.is_none());
    assert_eq!(w.python_tags, ["py3"]);
    assert_eq!(w.abi_tags, ["none"]);
    assert_eq!(w.platform_tags, ["any"]);

    let w = parse_wheel_filename("foo_bar-1.0.0-1-py2.py3-none-macosx_10_9_x86_64.whl").unwrap();
    assert_eq!(w.build.as_deref(), Some("1"));
    assert_eq!(w.python_tags, ["py2", "py3"]);
    assert_eq!(w.platform_tags, ["macosx_10_9_x86_64"]);

    assert!(parse_wheel_filename("a-b-c-d.whl").is_err());
    assert!(parse_wheel_filename("a-1.0.0-none-py3-none-any.whl").is_err()); // build 'none' not digit-leading
    assert!(parse_wheel_filename("a-bad_ver-py3-none-any.whl").is_err());
    assert!(parse_wheel_filename("a-1.0-py3--any.whl").is_err());
    assert!(parse_wheel_filename("a-1.0-py3-none-any.whl.bak").is_err());
}

#[test]
fn wheel_tag_compatibility() {
    let pure = InterpreterTags::pure_python();
    assert!(pure.accepts(&parse_wheel_filename("foo-1.0-py3-none-any.whl").unwrap()));
    assert!(
        !pure.accepts(
            &parse_wheel_filename("foo-1.0-cp312-cp312-manylinux_2_17_x86_64.whl").unwrap()
        )
    );

    // compressed tag sets: py2.py3-none-any works on pure_python (py3 ∈ set)
    let w = parse_wheel_filename("foo-1.0-py2.py3-none-any.whl").unwrap();
    assert!(pure.accepts(&w));

    // cp39 abi3 wheel needs matching python+abi+platform
    let cpython = InterpreterTags {
        python_tags: vec!["cp312".into(), "cp311".into(), "py3".into()],
        abi_tags: vec!["cp312".into(), "abi3".into(), "none".into()],
        platform_tags: vec!["manylinux_2_17_x86_64".into(), "any".into()],
    };
    assert!(
        cpython
            .accepts(&parse_wheel_filename("foo-1.0-cp39-abi3-manylinux_2_17_x86_64.whl").unwrap())
    );
    // platform mismatch
    assert!(!cpython.accepts(&parse_wheel_filename("foo-1.0-cp39-abi3-win_amd64.whl").unwrap()));
    // abi mismatch
    assert!(
        !cpython
            .accepts(&parse_wheel_filename("foo-1.0-cp39-cp39-manylinux_2_17_x86_64.whl").unwrap())
    );
}

// ---------- PyPI model ----------

const PYPI_JSON: &str = r#"{
  "info": {
    "name": "requests",
    "version": "2.31.0",
    "requires_python": ">=3.7",
    "requires_dist": [
      "charset-normalizer (<4,>=2)",
      "idna (<4,>=2.5)",
      "urllib3 (<3,>=1.21.1)",
      "certifi (>=2017.4.17)",
      "PySocks (!=1.5.7,>=1.5.6) ; extra == 'socks'",
      "chardet (<6,>=3.0.2,<6) ; extra == 'use_chardet_on_py3'"
    ],
    "provides_extra": ["socks", "use_chardet_on_py3"]
  },
  "releases": {
    "2.31.0": [
      { "filename": "requests-2.31.0-py3-none-any.whl",
        "packagetype": "bdist_wheel",
        "url": "https://files/requests-2.31.0-py3-none-any.whl",
        "hashes": { "sha256": "deadbeef" } },
      { "filename": "requests-2.31.0.tar.gz",
        "packagetype": "sdist",
        "url": "https://files/requests-2.31.0.tar.gz",
        "hashes": { "sha256": "cafebabe" } }
    ],
    "2.30.0": [
      { "filename": "requests-2.30.0-py3-none-any.whl",
        "packagetype": "bdist_wheel", "url": "https://files/old.whl",
        "hashes": { "sha256": "0000" } }
    ]
  },
  "urls": []
}"#;

#[test]
fn pypi_response_parses() {
    let p: PypiResponse = serde_json::from_str(PYPI_JSON).unwrap();
    assert_eq!(p.info.name, "requests");
    assert_eq!(p.info.version, "2.31.0");
    assert_eq!(p.info.requires_dist.len(), 6);
    assert_eq!(p.info.provides_extra, ["socks", "use_chardet_on_py3"]);
    assert_eq!(p.releases["2.31.0"].len(), 2);
    assert_eq!(p.releases["2.31.0"][0].hashes["sha256"], "deadbeef");
}

#[test]
fn requires_python_and_dist_filtering() {
    let p: PypiResponse = serde_json::from_str(PYPI_JSON).unwrap();
    let env = env();

    // requires_python: 3.12 satisfies >=3.7
    assert!(
        pypi::version_satisfies(
            p.info.requires_python.as_deref().unwrap(),
            &Version::from_str("3.12.1").unwrap()
        )
        .unwrap()
    );
    assert!(
        !pypi::version_satisfies(
            p.info.requires_python.as_deref().unwrap(),
            &Version::from_str("3.6.0").unwrap()
        )
        .unwrap()
    );

    // base extras → only unconditional deps (4)
    let base = pypi::applicable_requires_dist(p.info.requires_dist.iter(), &env, &[]).unwrap();
    assert_eq!(base.len(), 4);
    assert!(base.iter().all(|(r, _)| r.marker.contents().is_none()));

    // socks extra → +1
    let socks =
        pypi::applicable_requires_dist(p.info.requires_dist.iter(), &env, &[extra("socks")])
            .unwrap();
    assert_eq!(socks.len(), 5);
    assert!(socks.iter().any(|(_, raw)| raw.contains("PySocks")));
}

#[test]
fn max_satisfying_picks_highest_compatible() {
    let spec = VersionSpecifiers::from_str(">=2.0,<3.0").unwrap();
    let versions = ["2.30.0", "2.31.0", "3.0.0", "1.9.9"]
        .iter()
        .map(|s| Version::from_str(s).unwrap());
    let best = pypi::max_satisfying(versions, &spec).unwrap();
    assert_eq!(best.to_string(), "2.31.0");
}

#[test]
fn requirement_specifier_matching_via_pep508() {
    // version_or_url specifier contains() delegates to pep440
    let r = parse_requirement("urllib3 (<3,>=1.21.1)").unwrap();
    match &r.version_or_url {
        Some(pep508_rs::VersionOrUrl::VersionSpecifier(specs)) => {
            assert!(specs.contains(&Version::from_str("1.26.0").unwrap()));
            assert!(!specs.contains(&Version::from_str("3.0.0").unwrap()));
        }
        other => panic!("expected version specifier, got {other:?}"),
    }
}
