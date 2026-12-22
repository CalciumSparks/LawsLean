use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path(suffix: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "lawslean_lawcore_{}_{}_{}",
        std::process::id(),
        nanos,
        suffix
    ))
}

fn repo_file(rel: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

#[test]
fn clean_core_is_rigorous_and_signed_off() {
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lawcore", "audit"])
        .arg("--core")
        .arg(repo_file("examples/lawcore/clean_core.json"))
        .arg("--calibration")
        .arg(repo_file("examples/lawcore/clean_calibration.json"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={stdout} stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("status=rigorous"), "stdout={stdout}");
}

#[test]
fn defective_core_reports_d2_and_d4_with_exit_one() {
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lawcore", "audit"])
        .arg("--core")
        .arg(repo_file("examples/lawcore/defective_core.json"))
        .arg("--calibration")
        .arg(repo_file("examples/lawcore/clean_calibration.json"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "stdout={stdout}");
    assert!(stdout.contains("status=defective"), "stdout={stdout}");
    assert!(stdout.contains("D4"), "stdout={stdout}");
    assert!(stdout.contains("D2"), "stdout={stdout}");
}

#[test]
fn json_out_has_camel_case_fields_and_kernel_signoff() {
    let out_path = temp_path("out.json");
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lawcore", "audit"])
        .arg("--core")
        .arg(repo_file("examples/lawcore/clean_core.json"))
        .arg("--calibration")
        .arg(repo_file("examples/lawcore/clean_calibration.json"))
        .arg("--json-out")
        .arg(&out_path)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = fs::read_to_string(&out_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["kernelSignOff"]["accepted"], true);
    assert_eq!(parsed["auditResult"]["rigorous"]["proofTerm"].is_string(), true);
    assert_eq!(parsed["auditResult"]["rigorous"]["evidence"]["interpretations"].is_array(), true);
    let _ = fs::remove_file(&out_path);
}

#[test]
fn pending_d5_flag_produces_d5_defect() {
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lawcore", "audit"])
        .arg("--core")
        .arg(repo_file("examples/lawcore/clean_core.json"))
        .arg("--calibration")
        .arg(repo_file("examples/lawcore/clean_calibration.json"))
        .arg("--pending-d5")
        .arg("art-99")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "stdout={stdout}");
    assert!(stdout.contains("status=defective"), "stdout={stdout}");
    assert!(stdout.contains("D5"), "stdout={stdout}");
}

#[test]
fn malformed_core_payload_is_rejected_as_exit_two() {
    let bad = temp_path("bad.json");
    fs::write(&bad, "{ not valid json").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lawcore", "audit"])
        .arg("--core")
        .arg(&bad)
        .arg("--calibration")
        .arg(repo_file("examples/lawcore/clean_calibration.json"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let _ = fs::remove_file(&bad);
}
