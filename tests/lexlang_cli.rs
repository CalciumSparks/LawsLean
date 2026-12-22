use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path(suffix: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "lawslean_lexcli_{}_{}_{}",
        std::process::id(),
        nanos,
        suffix
    ))
}

fn spec(deontic_b: &str, valid_b: &str) -> String {
    format!(
        "norm R1 where\n  lawCode := \"DEMO-1\"\n  title := \"示例法\"\n  article := \"第一条\"\n  scope := \"全国\"\n  subject := \"用人单位\"\n  action := \"保存\"\n  object := \"台账\"\n  condition := \"存续\"\n  deontic := required\n  valid := [2024-01-01, 2024-12-31)\n\nnorm R2 where\n  lawCode := \"DEMO-2\"\n  title := \"示例法\"\n  article := \"第二条\"\n  scope := \"全国\"\n  subject := \"用人单位\"\n  action := \"保存\"\n  object := \"台账\"\n  condition := \"存续\"\n  deontic := {deontic_b}\n  valid := {valid_b}\n\ntheorem R1_R2 : Conflict R1 R2 := by deontic_conflict R1 R2\n"
    )
}

#[test]
fn lex_check_cli_verified_conflict_exits_one_and_writes_json() {
    let lex = temp_path("conflict.lex");
    let json_out = temp_path("conflict.json");
    fs::write(&lex, spec("forbidden", "[2024-06-01, ∞)")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lex", "check"])
        .arg(&lex)
        .arg("--json-out")
        .arg(&json_out)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout={stdout} stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("status=VERIFIED_CONFLICT"));
    assert!(stdout.contains("[VERIFIED_CONFLICT] R1 vs R2"));
    let parsed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&json_out).unwrap()).unwrap();
    assert_eq!(parsed["status"], "VERIFIED_CONFLICT");
    assert_eq!(
        parsed["conflicts"][0]["proof"]
            .as_str()
            .unwrap()
            .contains("kernel checked"),
        true
    );
    let _ = fs::remove_file(&lex);
    let _ = fs::remove_file(&json_out);
}

#[test]
fn lex_check_cli_consistent_is_zero_and_false_proof_is_two() {
    let lex = temp_path("consistent.lex");
    let consistent = spec("forbidden", "[2025-01-01, ∞)")
        .lines()
        .filter(|l| !l.starts_with("theorem "))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&lex, consistent).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lex", "check"])
        .arg(&lex)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("status=NONE_VERIFIED"));
    let _ = fs::remove_file(&lex);

    let bad = temp_path("bad.lex");
    fs::write(
        &bad,
        spec("forbidden", "[2025-01-01, ∞)").replace("deontic := forbidden", "deontic := required"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lawslean"))
        .args(["lex", "check"])
        .arg(&bad)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("status=INVALID"));
    assert!(String::from_utf8_lossy(&out.stdout).contains("rejected by kernel"));
    let _ = fs::remove_file(&bad);
}
