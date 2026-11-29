//! Integration tests for the `z0-bench` harness binary.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn bench_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_z0-bench"))
}

fn write_fixture(root: &Path, id: &str, toml: &str, files: &[(&str, &str)]) {
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bench.toml"), toml).unwrap();
    for (name, content) in files {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }
}

fn files_hash_fixture(root: &Path) {
    write_fixture(
        root,
        "fx-hash",
        "schema_version = 1\nid = \"fx-hash\"\nrepetitions = 2\n\n[workload]\nkind = \"files-hash\"\n",
        &[("a.txt", "alpha")],
    );
}

fn command_fixture(root: &Path) {
    write_fixture(
        root,
        "fx-cmd",
        "schema_version = 1\nid = \"fx-cmd\"\nrepetitions = 2\n\n[workload]\nkind = \"command\"\nprogram = \"self\"\nargs = []\n\n[expect]\nexit_code = 0\nstdout_contains = \"selftest ok\"\n",
        &[("a.txt", "alpha")],
    );
}

#[test]
fn json_report_has_envelope_and_results() {
    let tmp = tempfile::tempdir().unwrap();
    files_hash_fixture(tmp.path());
    command_fixture(tmp.path());

    let out = bench_bin()
        .args(["--fixtures"])
        .arg(tmp.path())
        .arg("--json")
        .arg("--mode")
        .arg("cold")
        .arg("--repetitions")
        .arg("2")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let stdout = String::from_utf8(out.stdout).unwrap();
    let v: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["ok"], true);
    let results = v["data"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2); // 2 fixtures x 1 mode
    for r in results {
        assert_eq!(r["correctness"], "passed");
        assert_eq!(r["repetitions"], 2);
        assert!(r["times_ms"].as_array().unwrap().len() == 2);
        assert!(r["median_ms"].as_f64().unwrap() >= 0.0);
    }
    let cmd = results.iter().find(|r| r["fixture"] == "fx-cmd").unwrap();
    assert_eq!(cmd["workload"], "command");
    let hash = results.iter().find(|r| r["fixture"] == "fx-hash").unwrap();
    assert_eq!(hash["workload"], "files-hash");
    assert!(hash["files_scanned"].as_u64().unwrap() >= 2);
    assert_eq!(v["data"]["summary"]["passed"], 2);
    assert_eq!(v["data"]["metadata"]["tool"], "z0-bench");
}

#[test]
fn both_modes_produce_cold_and_warm_results() {
    let tmp = tempfile::tempdir().unwrap();
    files_hash_fixture(tmp.path());

    let out = bench_bin()
        .args(["--fixtures"])
        .arg(tmp.path())
        .arg("--json")
        .arg("--mode")
        .arg("both")
        .arg("--repetitions")
        .arg("1")
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_str(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let modes: Vec<&str> = v["data"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["mode"].as_str().unwrap())
        .collect();
    assert_eq!(modes, ["cold", "warm"]);
}

#[test]
fn human_output_is_readable() {
    let tmp = tempfile::tempdir().unwrap();
    files_hash_fixture(tmp.path());

    let out = bench_bin()
        .args(["--fixtures"])
        .arg(tmp.path())
        .arg("--repetitions")
        .arg("1")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("z0-bench"));
    assert!(stdout.contains("fx-hash"));
    assert!(stdout.contains("PASS"));
    assert!(stdout.contains("summary:"));
}

#[test]
fn list_prints_fixture_ids() {
    let tmp = tempfile::tempdir().unwrap();
    files_hash_fixture(tmp.path());
    command_fixture(tmp.path());

    let out = bench_bin()
        .args(["--fixtures"])
        .arg(tmp.path())
        .arg("--list")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("fx-cmd"));
    assert!(stdout.contains("fx-hash"));
}

#[test]
fn missing_fixtures_dir_exits_operation_error() {
    let out = bench_bin()
        .args(["--fixtures"])
        .arg("/nonexistent/path/xyz")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(6));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("failed to read fixtures directory"));
}

#[test]
fn invalid_manifest_exits_validation_error() {
    let tmp = tempfile::tempdir().unwrap();
    write_fixture(
        tmp.path(),
        "bad",
        "schema_version = 99\nid = \"bad\"\n\n[workload]\nkind = \"files-hash\"\n",
        &[("a.txt", "x")],
    );
    let out = bench_bin()
        .args(["--fixtures"])
        .arg(tmp.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
}

#[test]
fn json_mode_failure_emits_json_diagnostic_on_stderr() {
    let out = bench_bin()
        .args(["--fixtures"])
        .arg("/nonexistent/path/xyz")
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(6));
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&out.stderr);
    let diag: Value = serde_json::from_str(stderr.trim()).unwrap();
    assert_eq!(diag["severity"], "error");
    assert_eq!(diag["code"], "OPERATION_ERROR");
}

#[test]
fn invalid_mode_is_usage_error() {
    let out = bench_bin().args(["--mode", "bogus"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn zero_repetitions_is_usage_error() {
    let out = bench_bin().args(["--repetitions", "0"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn failing_expectation_marks_failed_not_error() {
    let tmp = tempfile::tempdir().unwrap();
    write_fixture(
        tmp.path(),
        "fx-fail",
        "schema_version = 1\nid = \"fx-fail\"\nrepetitions = 1\n\n[workload]\nkind = \"command\"\nprogram = \"self\"\nargs = []\n\n[expect]\nexit_code = 3\n",
        &[("a.txt", "x")],
    );
    let out = bench_bin()
        .args(["--fixtures"])
        .arg(tmp.path())
        .arg("--json")
        .arg("--mode")
        .arg("cold")
        .output()
        .unwrap();
    assert!(out.status.success()); // harness ran; correctness is in the payload
    let v: Value = serde_json::from_str(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let r = &v["data"]["results"][0];
    assert_eq!(r["correctness"], "failed");
    assert_eq!(v["data"]["summary"]["failed"], 1);
}
