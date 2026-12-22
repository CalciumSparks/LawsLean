use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use lawslean::rules::{evaluate_rules, load_rule_pack};
use serde_json::json;

fn temp_json(tag: &str, value: &serde_json::Value) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = std::env::temp_dir().join(format!(
        "lawslean_rules_{}_{}_{}.json",
        std::process::id(),
        tag,
        nanos
    ));
    fs::write(&p, value.to_string()).unwrap();
    p
}

fn rule(
    id: &str,
    deontic: &str,
    from: Option<&str>,
    to: Option<&str>,
    condition: &str,
) -> serde_json::Value {
    json!({
        "id": id,
        "source": {"lawCode": format!("CODE-{id}"), "title": format!("示例法{id}"), "article": "第一条"},
        "scope": "全国",
        "subject": "用人单位",
        "action": "保存",
        "object": "工资台账",
        "condition": condition,
        "deontic": deontic,
        "validFrom": from,
        "validTo": to
    })
}

#[test]
fn rule_pack_json_roundtrip_and_overlap() {
    let path = temp_json(
        "overlap",
        &json!({
            "version": 1,
            "rules": [
                rule("R1", "required", Some("2024-01-01"), Some("2024-12-31"), "C"),
                rule("R2", "forbidden", Some("2024-06-01"), None, "C")
            ]
        }),
    );
    let pack = load_rule_pack(&path).unwrap();
    let conflicts = evaluate_rules(&pack).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].left.id, "R1");
    assert_eq!(conflicts[0].right.id, "R2");
    assert_eq!(conflicts[0].overlap_start.as_deref(), Some("2024-06-01"));
    assert_eq!(conflicts[0].overlap_end.as_deref(), Some("2024-12-31"));
}

#[test]
fn half_open_boundaries_and_conditions_prevent_conflict() {
    let path = temp_json(
        "nonoverlap",
        &json!({
            "rules": [
                rule("A", "required", Some("2024-01-01"), Some("2024-06-01"), "C"),
                rule("B", "forbidden", Some("2024-06-01"), Some("2024-12-31"), "C"),
                rule("C", "forbidden", Some("2024-01-01"), None, "其他条件"),
                rule("D", "permitted", Some("2024-01-01"), None, "独立条件"),
                rule("E", "forbidden", Some("2024-01-01"), None, "独立条件")
            ]
        }),
    );
    let pack = load_rule_pack(&path).unwrap();
    let conflicts = evaluate_rules(&pack).unwrap();
    let _ = fs::remove_file(&path);
    // A/B only touch at 2024-06-01; other conditions differ except D/E which truly overlap.
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].conflict_kind, "permitted_vs_forbidden");
    assert_eq!(conflicts[0].left.id, "D");
    assert_eq!(conflicts[0].right.id, "E");
}

#[test]
fn invalid_rule_pack_is_rejected() {
    let path = temp_json(
        "invalid",
        &json!({"rules": [rule("X", "must", None, None, "C")]}),
    );
    let err = load_rule_pack(&path).unwrap_err();
    let _ = fs::remove_file(&path);
    assert!(err.contains("invalid deontic"));
}
