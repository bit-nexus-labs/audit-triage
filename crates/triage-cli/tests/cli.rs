use assert_cmd::Command;
use std::path::PathBuf;
use std::{env, fs};

fn bin() -> Command {
    Command::cargo_bin("audit-triage").unwrap()
}

fn vault() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault")
}

/// A fresh empty directory under the system temp dir, removed by the caller.
fn scratch(name: &str) -> PathBuf {
    let d = env::temp_dir().join(format!("audit-triage-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn test_help_and_report_stub() {
    bin().arg("--help").assert().success();
    bin().args(["report", "."]).assert().code(2);
}

#[test]
fn test_scan_matches_expected_and_is_deterministic() {
    let expected = fs::read_to_string(vault().join("EXPECTED.txt")).unwrap();
    for _ in 0..2 {
        let out = bin().arg("scan").arg(vault()).assert().code(1);
        let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
        assert_eq!(stdout, expected);
    }
}

#[test]
fn test_scan_clean_dir_exits_zero() {
    let d = scratch("clean");
    fs::write(
        d.join("a.rs"),
        "fn f(a: u64) -> u64 { a.saturating_add(1) }",
    )
    .unwrap();
    bin().arg("scan").arg(&d).assert().code(0);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn test_scan_missing_path_exits_two() {
    let out = bin().args(["scan", "/no/such/path"]).assert().code(2);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(stderr.contains("no such path"));
}

#[test]
fn test_broken_file_exits_two_and_others_still_scanned() {
    let d = scratch("broken");
    fs::write(d.join("bad.rs"), "fn (").unwrap();
    fs::write(d.join("ok.rs"), "fn f(a: u64, b: u64) -> u64 { a + b }").unwrap();
    let out = bin().arg("scan").arg(&d).assert().code(2);
    let o = out.get_output();
    assert!(String::from_utf8_lossy(&o.stdout).contains("ok.rs:1"));
    assert!(String::from_utf8_lossy(&o.stderr).contains("bad.rs: parse error"));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn test_state_option_is_refused() {
    bin()
        .arg("scan")
        .arg(vault())
        .args(["--state", "x.json"])
        .assert()
        .code(2);
}
