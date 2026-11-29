//! Integration tests for the `z0-compat` harness binary.

use std::path::PathBuf;
use std::process::{Command, Output};

fn repo_fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("compat")
}

fn z0_compat(args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_z0-compat"));
    cmd.args(args);
    cmd.output().expect("failed to run z0-compat")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn runs_all_repo_fixtures_as_unsupported() {
    let dir = repo_fixtures();
    let out = z0_compat(&["--fixtures", dir.to_str().unwrap()]);
    assert!(out.status.success());
    let so = stdout(&out);
    for id in [
        "js-basic",
        "tsx-transform",
        "web-api-fetch",
        "node-api-fs",
        "python-packaging",
    ] {
        assert!(so.contains(id), "missing fixture {id} in output");
    }
    assert!(so.contains("5 unsupported"));
    assert!(stderr(&out).is_empty());
}

#[test]
fn json_report_matches_schema_v1() {
    let dir = repo_fixtures();
    let out = z0_compat(&["--fixtures", dir.to_str().unwrap(), "--json"]);
    assert!(out.status.success());
    assert!(stderr(&out).is_empty());
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["ok"], true);
    let results = v["data"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 5);
    for r in results {
        assert_eq!(r["status"], "unsupported");
        assert!(r["reason"].is_string());
    }
    assert_eq!(v["data"]["summary"]["unsupported"], 5);
}

#[test]
fn list_prints_fixture_ids() {
    let dir = repo_fixtures();
    let out = z0_compat(&["--fixtures", dir.to_str().unwrap(), "--list"]);
    assert!(out.status.success());
    let so = stdout(&out);
    assert!(so.contains("js-basic\tjavascript"));
    assert!(so.contains("python-packaging\tpython-packaging"));
}

#[test]
fn missing_fixtures_dir_is_operation_error() {
    let out = z0_compat(&["--fixtures", "/nonexistent/z0-compat-dir"]);
    assert_eq!(out.status.code(), Some(6));
    assert!(stderr(&out).contains("failed to read fixtures directory"));
}

#[test]
fn invalid_manifest_exits_validation_error() {
    let tmp = tempfile::tempdir().unwrap();
    let bad = tmp.path().join("badfix");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(
        bad.join("fixture.toml"),
        "schema_version = 99\nid = \"badfix\"\nkind = \"javascript\"\nentry = \"main.js\"\n",
    )
    .unwrap();
    std::fs::write(bad.join("main.js"), "// x\n").unwrap();

    let out = z0_compat(&["--fixtures", tmp.path().to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(4));
    assert!(stderr(&out).contains("unsupported schema_version"));

    let out = z0_compat(&["--fixtures", tmp.path().to_str().unwrap(), "--json"]);
    assert_eq!(out.status.code(), Some(4));
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "VALIDATION_ERROR");
    assert_eq!(v["error"]["exit_code"], 4);
}

#[test]
fn unknown_option_is_usage_error() {
    let out = z0_compat(&["--bogus"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("unknown option '--bogus'"));
}
