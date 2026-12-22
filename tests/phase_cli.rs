use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path(suffix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "lawslean_phase_{}_{}_{}",
        std::process::id(),
        nanos,
        suffix
    ))
}

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

#[test]
fn dsl_calibrate_roundtrip_pipeline_is_certified() {
    let core = temp_path("core.json");
    let cal = temp_path("cal.json");
    let rt = temp_path("rt.json");

    let (code, stdout, stderr) = run(&[
        "lawcore",
        "dsl",
        repo_file("examples/lawcore/report_duty.ldsl").to_str().unwrap(),
        "--json-out",
        core.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("status=ok norms=2"), "stdout={stdout}");

    let (code, stdout, stderr) = run(&[
        "lawcore",
        "calibrate",
        core.to_str().unwrap(),
        "--json-out",
        cal.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("interpretations=2"), "stdout={stdout}");

    let (code, stdout, stderr) = run(&[
        "lawcore",
        "roundtrip",
        core.to_str().unwrap(),
        "--calibration",
        cal.to_str().unwrap(),
        "--json-out",
        rt.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("certified=2 defects=0"), "stdout={stdout}");

    let _ = fs::remove_file(&core);
    let _ = fs::remove_file(&cal);
    let _ = fs::remove_file(&rt);
}

#[test]
fn dsl_reports_diagnostics_for_malformed_source() {
    let bad = temp_path("bad.ldsl");
    fs::write(&bad, "norm X where\n  deontic := sometimes\n").unwrap();
    let (code, _stdout, stderr) = run(&["lawcore", "dsl", bad.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(stderr.contains("elaborate") || stderr.contains("parse"), "stderr={stderr}");
    let _ = fs::remove_file(&bad);
}

#[test]
fn import_xml_produces_norms_and_missing_deontic_fails() {
    let out = temp_path("imported.json");
    let (code, stdout, stderr) = run(&[
        "lawcore",
        "import",
        repo_file("examples/lawcore/sample_act.xml").to_str().unwrap(),
        "--json-out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("import: norms=2"), "stdout={stdout}");
    let parsed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(parsed["norms"].as_array().unwrap().len(), 2);
    let _ = fs::remove_file(&out);

    let bad = temp_path("bad.xml");
    fs::write(&bad, "<act eId=\"a\"><article eId=\"x\"></article></act>").unwrap();
    let (code, _stdout, stderr) = run(&["lawcore", "import", bad.to_str().unwrap()]);
    assert_eq!(code, 2, "stderr={stderr}");
    let _ = fs::remove_file(&bad);
}

#[test]
fn diff_reports_added_and_removed_norms() {
    let old = temp_path("old.json");
    let new = temp_path("new.json");
    fs::write(
        &old,
        r#"{"norms":[{"id":"A","sourceRef":{"eid":"art-1","version":"1","effectiveFrom":"2024-01-01","effectiveTo":null,"authority":"国务院"},"scope":"全国","subject":"经营者","action":"披露","object":"信息","condition":"年度报告","deontic":"required","priorityOver":[],"defeats":[],"interpRef":[]}]}"#,
    )
    .unwrap();
    fs::write(
        &new,
        r#"{"norms":[{"id":"B","sourceRef":{"eid":"art-2","version":"1","effectiveFrom":"2024-01-01","effectiveTo":null,"authority":"国务院"},"scope":"全国","subject":"经营者","action":"披露","object":"信息","condition":"年度报告","deontic":"required","priorityOver":[],"defeats":[],"interpRef":[]}]}"#,
    )
    .unwrap();
    let (code, stdout, stderr) = run(&[
        "lawcore",
        "diff",
        old.to_str().unwrap(),
        new.to_str().unwrap(),
    ]);
    assert_eq!(code, 1, "stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("diff: changes=2"), "stdout={stdout}");
    let _ = fs::remove_file(&old);
    let _ = fs::remove_file(&new);
}

#[test]
fn roundtrip_reports_d5_for_empty_calibration() {
    let core = temp_path("core2.json");
    let empty_cal = temp_path("empty_cal.json");
    fs::write(
        &core,
        r#"{"norms":[{"id":"A","sourceRef":{"eid":"art-1","version":"1","effectiveFrom":"2024-01-01","effectiveTo":null,"authority":"国务院"},"scope":"全国","subject":"经营者","action":"披露","object":"信息","condition":"年度报告","deontic":"required","priorityOver":[],"defeats":[],"interpRef":[]}]}"#,
    )
    .unwrap();
    fs::write(
        &empty_cal,
        r#"{"interpretations":[],"certs":[],"quorumModels":[],"driftStats":{},"nonVacuityWitness":[]}"#,
    )
    .unwrap();
    let (code, stdout, stderr) = run(&[
        "lawcore",
        "roundtrip",
        core.to_str().unwrap(),
        "--calibration",
        empty_cal.to_str().unwrap(),
    ]);
    assert_eq!(code, 1, "stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("defects=1"), "stdout={stdout}");
    assert!(stderr.contains("D5"), "stderr={stderr}");
    let _ = fs::remove_file(&core);
    let _ = fs::remove_file(&empty_cal);
}
