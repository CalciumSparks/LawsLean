use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use lawslean::model::{
    ArchiveStats, Candidate, Finding, Occ, Report, Rule, RuleConflict, RuleSource,
    SuppressedCandidate, ToolInfo,
};
use lawslean::report::{build_report, render_markdown, summary_line, write_reports, ReportArgs};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = std::env::temp_dir().join(format!(
        "lawslean_report_{}_{}_{}",
        std::process::id(),
        tag,
        nanos
    ));
    fs::create_dir_all(&p).unwrap();
    p
}

fn tool() -> ToolInfo {
    ToolInfo {
        name: "LawsLean".to_string(),
        version: "1.0.0".to_string(),
        rust_version: "test".to_string(),
        seven_zip: "test".to_string(),
        command: "lawslean verify".to_string(),
        generated_at_unix: 1,
    }
}

fn args(
    findings: Vec<Finding>,
    candidates: Vec<Candidate>,
    rule_conflicts: Vec<RuleConflict>,
    fail_on_candidates: bool,
) -> ReportArgs {
    let mut stats = ArchiveStats::new("测试类别", "fixture.zip");
    stats.full_rows = 2;
    stats.split_rows = 2;
    ReportArgs {
        tool: tool(),
        inputs: vec![],
        findings,
        stats_by_archive: vec![stats],
        candidates,
        suppressed_candidates: vec![],
        rule_conflicts,
        blockers: vec![],
        rules_supplied: false,
        fail_on_candidates,
    }
}

fn candidate() -> Candidate {
    let occ = |title: &str, law: &str, sentence: &str| Occ {
        category: "司法解释".to_string(),
        archive: "fixture.zip".to_string(),
        law_code: law.to_string(),
        title: title.to_string(),
        article: "第一条".to_string(),
        paragraph: "0".to_string(),
        in_document_id: "0".to_string(),
        status: "1".to_string(),
        line_no: 1,
        sentence: sentence.to_string(),
    };
    Candidate {
        id: 1,
        conflict_kind: "permitted_vs_forbidden".to_string(),
        same_document: true,
        rest_key: "当事人上诉".to_string(),
        left: occ("甲法", "A", "当事人可以上诉"),
        right: occ("甲法", "A", "当事人不得上诉"),
    }
}

fn rule(id: &str, deontic: &str) -> Rule {
    Rule {
        id: id.to_string(),
        source: RuleSource {
            law_code: format!("L-{id}"),
            title: "示例法".to_string(),
            article: "第一条".to_string(),
        },
        scope: "全国".to_string(),
        subject: "用人单位".to_string(),
        action: "保存".to_string(),
        object: "台账".to_string(),
        condition: "存续".to_string(),
        deontic: deontic.to_string(),
        valid_from: Some("2024-01-01".to_string()),
        valid_to: None,
    }
}

fn suppressed() -> SuppressedCandidate {
    let c = candidate();
    SuppressedCandidate {
        id: 1,
        reason_code: "DIFFERENT_CASE_BRANCH".to_string(),
        legacy_rest_key: "当事人上诉".to_string(),
        same_document: true,
        same_article: true,
        left_formal_key: Some("formal-key-left".to_string()),
        right_formal_key: Some("formal-key-right".to_string()),
        left: c.left,
        right: c.right,
        left_context: "前提一".to_string(),
        right_context: "前提二".to_string(),
        explanation: "分情形规定，不构成候选。".to_string(),
    }
}

fn rule_conflict() -> RuleConflict {
    RuleConflict {
        conflict_kind: "lexlean_required_vs_forbidden".to_string(),
        canonical_key: "key".to_string(),
        overlap_start: Some("2024-01-01".to_string()),
        overlap_end: None,
        left: rule("R1", "required"),
        right: rule("R2", "forbidden"),
        message: "kernel checked".to_string(),
    }
}

#[test]
fn report_axes_are_independent() {
    let err = Finding::error("E_DUPLICATE_KEY", "重复主键").with_law("A", "甲法");
    let fail = build_report(args(vec![err], vec![candidate()], vec![], false));
    assert_eq!(fail.rigor.status, "FAIL");
    assert_eq!(fail.conflict.status, "CANDIDATES_ONLY");
    assert_eq!(fail.exit_code, 1);
    let md = render_markdown(&fail);
    assert!(md.contains("数据严谨性"));
    assert!(md.contains("候选冲突"));
    assert!(!md.contains("已证实冲突（VERIFIED_CONFLICT）"));

    let clean_with_candidate = build_report(args(vec![], vec![candidate()], vec![], false));
    assert_eq!(clean_with_candidate.rigor.status, "PASS");
    assert_eq!(clean_with_candidate.conflict.status, "CANDIDATES_ONLY");
    assert_eq!(clean_with_candidate.exit_code, 0);
    assert!(summary_line(&clean_with_candidate).contains("conflict=CANDIDATES_ONLY"));

    let failed_by_candidate = build_report(args(vec![], vec![candidate()], vec![], true));
    assert_eq!(failed_by_candidate.exit_code, 1);

    let verified = build_report(args(
        vec![],
        vec![candidate()],
        vec![rule_conflict()],
        false,
    ));
    assert_eq!(verified.rigor.status, "PASS");
    assert_eq!(verified.conflict.status, "VERIFIED_CONFLICT");
    assert_eq!(verified.conflict.verified_conflicts, 1);
    assert_eq!(verified.conflict.candidate_groups, 1);
    assert_eq!(verified.exit_code, 1);
}

#[test]
fn suppressed_only_is_not_a_candidate_or_verified_conflict() {
    let mut a = args(vec![], vec![], vec![], false);
    a.suppressed_candidates = vec![suppressed()];
    let report = build_report(a);
    assert_eq!(report.rigor.status, "PASS");
    assert_eq!(report.conflict.status, "NONE_VERIFIED");
    assert_eq!(report.conflict.candidate_groups, 0);
    assert_eq!(report.conflict.suppressed_groups, 1);
    assert_eq!(
        report
            .conflict
            .suppressed_reasons
            .get("DIFFERENT_CASE_BRANCH"),
        Some(&1)
    );
    assert_eq!(report.exit_code, 0);
    let md = render_markdown(&report);
    assert!(md.contains("已排除的语境差异（非冲突"));
    assert!(md.contains("DIFFERENT_CASE_BRANCH"));
    assert!(summary_line(&report).contains("candidates=0, suppressed=1"));
}

#[test]
fn writers_emit_json_markdown_and_utf8_bom_csv() {
    let finding =
        Finding::error("E_TEXT_MISMATCH", "含逗号, 引号\" 和\n换行").with_law("A", "甲法");
    let mut report_args = args(vec![finding], vec![candidate()], vec![], false);
    report_args.suppressed_candidates = vec![suppressed()];
    let report: Report = build_report(report_args);
    let dir = temp_dir("write");
    write_reports(&dir, &report).unwrap();
    let json_text = fs::read_to_string(dir.join("report.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(parsed["rigor"]["status"], "FAIL");
    assert_eq!(parsed["conflict"]["status"], "CANDIDATES_ONLY");
    assert_eq!(parsed["schemaVersion"], "1.1");
    assert_eq!(parsed["algorithmVersion"], "contextual-frame-v2");
    let md = fs::read_to_string(dir.join("report.md")).unwrap();
    assert!(md.contains("硬错误明细"));
    assert!(md.contains("已排除的语境差异"));
    for name in [
        "findings.csv",
        "candidates.csv",
        "suppressed_candidates.csv",
    ] {
        let bytes = fs::read(dir.join(name)).unwrap();
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF], "{name} lacks UTF-8 BOM");
        let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
        assert!(text.contains("code") || text.contains("conflict_kind"));
    }
    let fcsv = fs::read_to_string(dir.join("findings.csv")).unwrap();
    assert!(fcsv.contains("E_TEXT_MISMATCH"));
    assert!(fcsv.contains("\"含逗号"));
    let scsv = fs::read_to_string(dir.join("suppressed_candidates.csv")).unwrap();
    assert!(scsv.contains("DIFFERENT_CASE_BRANCH"));
    assert!(scsv.contains("分情形规定"));
    let _ = fs::remove_dir_all(&dir);
}
