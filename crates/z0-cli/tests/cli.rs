//! Integration tests for the `z0` binary: real process exit codes, stdout,
//! and stderr separation.

use std::process::{Command, Output};

fn z0(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_z0"))
        .args(args)
        .output()
        .expect("failed to run z0 binary")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn no_args_prints_help_and_exits_zero() {
    let out = z0(&[]);
    assert!(out.status.success());
    let so = stdout(&out);
    assert!(so.contains("USAGE:"));
    assert!(so.contains("AVAILABLE COMMANDS:") || so.contains("COMMANDS:"));
    assert!(so.contains("doctor"));
    assert!(stderr(&out).is_empty());
}

#[test]
fn help_variants_exit_zero() {
    for args in [&["--help"][..], &["-h"], &["help"]] {
        let out = z0(args);
        assert!(out.status.success(), "{args:?} failed");
        assert!(stdout(&out).contains("z0"));
    }
}

#[test]
fn help_for_command_shows_command_help() {
    let out = z0(&["help", "doctor"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("z0 doctor"));
}

#[test]
fn version_variants_exit_zero() {
    for args in [&["--version"][..], &["-V"], &["version"]] {
        let out = z0(args);
        assert!(out.status.success(), "{args:?} failed");
        let so = stdout(&out);
        assert!(so.starts_with("z0 "), "unexpected version output: {so}");
    }
}

#[test]
fn doctor_exits_zero_with_host_info() {
    let out = z0(&["doctor"]);
    assert!(out.status.success());
    let so = stdout(&out);
    assert!(so.contains("host:"));
    assert!(so.contains("config:"));
    assert!(so.contains("project:"));
    assert!(so.contains("workspace members:"));
    assert!(so.contains("status:"));
    assert!(stderr(&out).is_empty());
}

#[test]
fn unknown_command_exits_two_with_diagnostic_on_stderr() {
    let out = z0(&["frobnicate"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stdout(&out).is_empty());
    let se = stderr(&out);
    assert!(se.contains("unknown command 'frobnicate'"));
    assert!(se.contains("z0 --help"));
}

#[test]
fn unknown_option_exits_two() {
    let out = z0(&["--bogus"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("unknown option '--bogus'"));
}

#[test]
fn unexpected_argument_exits_two() {
    let out = z0(&["doctor", "surprise"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("unexpected argument 'surprise'"));
}

#[test]
fn json_version_is_machine_readable() {
    let out = z0(&["--json", "version"]);
    assert!(out.status.success());
    assert!(stderr(&out).is_empty());
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["ok"], true);
    assert!(v["data"]["version"].as_str().unwrap().starts_with('0'));
}

#[test]
fn json_doctor_is_machine_readable() {
    let out = z0(&["doctor", "--json"]);
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(v["ok"], true);
    assert!(v["data"]["host_os"].is_string());
    assert!(v["data"]["host_arch"].is_string());
    assert!(v["data"]["config_files"].is_array());
    assert!(v["data"]["workspace_members"].is_array());
}

#[test]
fn json_help_is_machine_readable() {
    let out = z0(&["--json", "--help"]);
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(v["ok"], true);
    assert!(v["data"]["help"].as_str().unwrap().contains("USAGE:"));
}

#[test]
fn json_failure_keeps_stdout_valid_and_stderr_diagnostic() {
    let out = z0(&["--json", "frobnicate"]);
    assert_eq!(out.status.code(), Some(2));
    // stdout must be a single parseable JSON document.
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "USAGE_ERROR");
    assert_eq!(v["error"]["exit_code"], 2);
    assert!(v["error"]["hint"].is_string());
    // Human diagnostic still goes to stderr.
    assert!(stderr(&out).contains("unknown command 'frobnicate'"));
}

#[test]
fn json_failure_emits_structured_diagnostic_on_stderr() {
    let out = z0(&["--json", "frobnicate"]);
    assert_eq!(out.status.code(), Some(2));
    let se = stderr(&out);
    let d: serde_json::Value = serde_json::from_str(se.trim()).unwrap();
    assert_eq!(d["severity"], "error");
    assert_eq!(d["code"], "USAGE_ERROR");
    assert!(d["message"].as_str().unwrap().contains("unknown command"));
    assert!(d["hint"].as_str().unwrap().contains("z0 --help"));
}

#[test]
fn json_failure_for_invalid_argument() {
    let out = z0(&["--json", "doctor", "extra"]);
    assert_eq!(out.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "USAGE_ERROR");
}
