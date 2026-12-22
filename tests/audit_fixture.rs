use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use lawslean::audit::{audit_archive_files, AuditContext};
use lawslean::model::Severity;
use serde_json::{json, Value};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "lawslean_test_{}_{}_{}_{}",
            std::process::id(),
            tag,
            nanos,
            n
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn meta(code: &str, title: &str) -> Value {
    json!({
        "changeHistory": "", "title": title, "createTime": "2024-1-2", "office": "测试机关",
        "publishTime": "2024-01-02 00:00:00", "lawCode": code, "establishTime": "",
        "isDeleted": false, "actionTime": "2024-02-01 00:00:00", "expiryTime": "",
        "status": "1", "modifiedTime": "", "hierarchy": "0", "location": "全国"
    })
}

fn full_line(code: &str, title: &str, text: &str) -> String {
    let mut m = meta(code, title);
    m["text"] = json!(text);
    m.to_string()
}

#[allow(clippy::too_many_arguments)]
fn split_line(
    code: &str,
    title: &str,
    text: &str,
    article: &str,
    paragraph: &str,
    in_document_id: &str,
    chapter: &str,
) -> String {
    let mut m = meta(code, title);
    m["text"] = json!(text);
    m["chapter"] = json!(chapter);
    m["section"] = json!("");
    m["article"] = json!(article);
    m["paragraph"] = json!(paragraph);
    m["inDocumentID"] = json!(in_document_id);
    m.to_string()
}

fn run_fixture(
    tag: &str,
    full: &[String],
    split: &[String],
) -> (AuditContext, lawslean::model::ArchiveStats) {
    let dir = TempDir::new(tag);
    let full_path = dir.path.join("full.jsonl");
    let split_path = dir.path.join("split.jsonl");
    {
        let mut f = File::create(&full_path).unwrap();
        for l in full {
            writeln!(f, "{l}").unwrap();
        }
        let mut s = File::create(&split_path).unwrap();
        for l in split {
            writeln!(s, "{l}").unwrap();
        }
    }
    let mut ctx = AuditContext::new();
    let stats =
        audit_archive_files("测试类别", "fixture.zip", &full_path, &split_path, &mut ctx).unwrap();
    drop(dir);
    (ctx, stats)
}

fn codes(ctx: &AuditContext, severity: Severity) -> BTreeSet<String> {
    ctx.findings
        .iter()
        .filter(|f| f.severity == severity)
        .map(|f| f.code.clone())
        .collect()
}

fn count_code(ctx: &AuditContext, code: &str) -> usize {
    ctx.findings.iter().filter(|f| f.code == code).count()
}

#[test]
fn clean_archive_passes_and_extracts_candidate() {
    let full = vec![full_line(
        "CLEAN",
        "测试法",
        r"第一条 当事人应当依法提出申请。\n当事人不得依法提出申请。",
    )];
    let split = vec![
        split_line(
            "CLEAN",
            "测试法",
            "第一条 当事人应当依法提出申请。",
            "第一条",
            "0",
            "0",
            "",
        ),
        split_line(
            "CLEAN",
            "测试法",
            "当事人不得依法提出申请。",
            "第一条",
            "1",
            "1",
            "",
        ),
    ];
    let (ctx, stats) = run_fixture("clean", &full, &split);
    assert!(
        ctx.findings.iter().all(|f| f.severity != Severity::Error),
        "unexpected errors: {:?}",
        ctx.findings
    );
    assert_eq!(stats.full_rows, 1);
    assert_eq!(stats.split_rows, 2);
    assert_eq!(stats.ws_equal, 1);
    assert_eq!(stats.unique_full_codes, 1);
    assert_eq!(stats.clauses_scanned, 2);
    let built = ctx.index.finish();
    assert_eq!(built.candidates.len(), 1);
    assert_eq!(built.candidates[0].conflict_kind, "required_vs_forbidden");
    assert_eq!(built.candidates[0].left.article, "第一条");
    assert_eq!(built.candidates[0].right.paragraph, "1");
}

#[test]
fn hard_error_families_are_all_detected() {
    let dup_text = r"第一章 总则\n第一条 不得伪造会计记录。";
    let full = vec![
        full_line("DUP", "重复法", dup_text),
        full_line("DUP", "重复法", dup_text),
        full_line("META", "元数据法", "第一条 应当保存会计记录。"),
        full_line("TXT", "文本差异法", "第一条 应当保存完整会计记录。"),
        full_line("PUNC", "标点差异法", "第一条 应当保存会计记录，不得遗漏。"),
        full_line("IDSEQ", "编号法", "第一条 应当登记会计记录。"),
        full_line("MISS", "缺失法", "第一条 应当报送会计记录。"),
    ];
    let split = vec![
        split_line(
            "DUP",
            "重复法",
            "第一条 不得伪造会计记录。",
            "第一条",
            "0",
            "0",
            "第一章 总则",
        ),
        split_line(
            "META",
            "错误标题",
            "第一条 应当保存会计记录。",
            "第一条",
            "0",
            "0",
            "",
        ),
        split_line(
            "TXT",
            "文本差异法",
            "第一条 应当保存部分会计记录。",
            "第一条",
            "0",
            "0",
            "",
        ),
        split_line(
            "PUNC",
            "标点差异法",
            "第一条 应当保存会计记录不得遗漏",
            "第一条",
            "0",
            "0",
            "",
        ),
        split_line(
            "IDSEQ",
            "编号法",
            "第一条 应当登记会计记录。",
            "第一条",
            "0",
            "3",
            "",
        ),
        split_line(
            "DUP",
            "重复法",
            "第一条 不得伪造会计记录。",
            "第一条",
            "0",
            "0",
            "第一章 总则",
        ),
        split_line(
            "EXTRA",
            "多出法",
            "第一条 应当公告会计记录。",
            "第一条",
            "0",
            "0",
            "",
        ),
    ];
    let (ctx, stats) = run_fixture("errors", &full, &split);
    let errs = codes(&ctx, Severity::Error);
    for code in [
        "E_DUPLICATE_KEY",
        "E_METADATA",
        "E_TEXT_MISMATCH",
        "E_COVERAGE",
        "E_ID_SEQUENCE",
    ] {
        assert!(
            errs.contains(code),
            "missing {code}; findings={:?}",
            ctx.findings
        );
    }
    assert_eq!(
        count_code(&ctx, "E_DUPLICATE_KEY"),
        2,
        "one full table finding and one split table finding for DUP"
    );
    assert_eq!(count_code(&ctx, "E_METADATA"), 1);
    assert_eq!(count_code(&ctx, "E_TEXT_MISMATCH"), 1);
    assert!(ctx
        .findings
        .iter()
        .any(|f| f.code == "E_COVERAGE" && f.law_code.as_deref() == Some("MISS")));
    assert!(ctx
        .findings
        .iter()
        .any(|f| f.code == "E_COVERAGE" && f.law_code.as_deref() == Some("EXTRA")));
    assert_eq!(count_code(&ctx, "E_ID_SEQUENCE"), 1);
    // PUNC only differs by punctuation and becomes a review warning, not a text error.
    assert!(ctx
        .findings
        .iter()
        .any(|f| f.code == "W_PUNCT_NORMALIZED" && f.law_code.as_deref() == Some("PUNC")));
    assert!(!ctx
        .findings
        .iter()
        .any(|f| f.code == "E_TEXT_MISMATCH" && f.law_code.as_deref() == Some("PUNC")));
    assert_eq!(stats.unique_full_codes, 6);
    assert_eq!(stats.full_duplicate_groups, 1);
    assert_eq!(stats.split_duplicate_groups, 1);
    assert_eq!(
        stats.ws_equal, 4,
        "both DUP occurrences plus META and IDSEQ match before punctuation normalization"
    );
}

#[test]
fn numbering_and_date_warnings_are_review_only() {
    let text = r"第一条 当事人应当依法提出申请。\n第二条 当事人应当保存材料。\n第四条 当事人应当报告情况。\n第三条 当事人应当接受监督。";
    let full = vec![full_line("NUM", "编号日期法", text)];
    let split = vec![
        split_line(
            "NUM",
            "编号日期法",
            "第一条 当事人应当依法提出申请。",
            "第一条",
            "0",
            "0",
            "",
        ),
        split_line("NUM", "编号日期法", "本条第二款。", "第一条", "2", "1", ""),
        split_line(
            "NUM",
            "编号日期法",
            "第二条 当事人应当保存材料。",
            "第二条",
            "0",
            "2",
            "",
        ),
        split_line(
            "NUM",
            "编号日期法",
            "第四条 当事人应当报告情况。",
            "第四条",
            "0",
            "3",
            "",
        ),
        split_line(
            "NUM",
            "编号日期法",
            "第三条 当事人应当接受监督。",
            "第三条",
            "0",
            "4",
            "",
        ),
    ];
    // change date fields in the first (and only) meta of both files by rebuilding strings
    let mut full_value: Value = serde_json::from_str(&full[0]).unwrap();
    full_value["publishTime"] = json!("2024-05-01 00:00:00");
    full_value["actionTime"] = json!("2024-04-01 00:00:00");
    full_value["createTime"] = json!("2024-02-30");
    let full = vec![full_value.to_string()];
    // split rows carry the same changed metadata as full
    let split: Vec<String> = split
        .into_iter()
        .map(|l| {
            let mut v: Value = serde_json::from_str(&l).unwrap();
            v["publishTime"] = json!("2024-05-01 00:00:00");
            v["actionTime"] = json!("2024-04-01 00:00:00");
            v["createTime"] = json!("2024-02-30");
            v.to_string()
        })
        .collect();
    // full text and split text cannot match now because split rows lack some text; only checking warnings here,
    // so use matching full text by joining split rows with literal \n.
    let mut full_meta = full[0].clone();
    // simplest: accept the E_TEXT_MISMATCH; the review warnings under test are independent.
    let _ = &mut full_meta;
    let (ctx, _) = run_fixture("warnings", &full, &split);
    assert!(ctx
        .findings
        .iter()
        .any(|f| f.code == "W_PARAGRAPH_SEQUENCE"));
    assert!(ctx.findings.iter().any(|f| f.code == "W_ARTICLE_GAP"));
    assert!(ctx
        .findings
        .iter()
        .any(|f| f.code == "W_ARTICLE_NONMONOTONIC"));
    assert!(ctx.findings.iter().any(|f| f.code == "W_DATE_CHRONOLOGY"));
    assert!(ctx.findings.iter().any(|f| f.code == "W_INVALID_DATE"));
}
#[test]
fn real_context_distinctions_are_suppressed_in_jsonl_pipeline() {
    let art34 = r#"第三十四条 下列财产可以抵押:\n(一)抵押人所有的房屋和其他地上定着物;\n(二)抵押人所有的机器、交通运输工具和其他财产;\n(三)抵押人依法有权处分的国有的土地使用权、房屋和其他地上定着物;\n(四)抵押人依法有权处分的国有的机器、交通运输工具和其他财产;\n(五)抵押人依法承包并经发包方同意抵押的荒山、荒沟、荒丘、荒滩等荒地的土地使用权;\n(六)依法可以抵押的其他财产。"#;
    let art37 = r#"第三十七条 下列财产不得抵押:\n(一)土地所有权;\n(二)耕地、宅基地、自留地、自留山等集体所有的土地使用权,但本法第三十四条第(五)项、第三十六条第三款规定的除外;\n(三)学校、幼儿园、医院等以公益为目的的事业单位、社会团体的教育设施、医疗卫生设施和其他社会公益设施;\n(四)所有权、使用权不明或者有争议的财产;\n(五)依法被查封、扣押、监管的财产;\n(六)依法不得抵押的其他财产。"#;
    let art426 = "第四百二十六条 对小额诉讼案件的判决、裁定,当事人以民事诉讼法第二百条规定的事由向原审人民法院申请再审的,人民法院应当受理。申请再审事由成立的,应当裁定再审,组成合议庭进行审理。作出的再审判决、裁定,当事人不得上诉。当事人以不应按小额诉讼案件审理为由向原审人民法院申请再审的,人民法院应当受理。理由成立的,应当裁定再审,组成合议庭审理。作出的再审判决、裁定,当事人可以上诉。";
    let full = vec![
        full_line(
            "GUARANTEE",
            "中华人民共和国担保法",
            &format!("{art34}\\n{art37}"),
        ),
        full_line(
            "CPL",
            "最高人民法院关于适用《中华人民共和国民事诉讼法》的解释",
            art426,
        ),
    ];
    let split = vec![
        split_line(
            "GUARANTEE",
            "中华人民共和国担保法",
            art34,
            "第三十四条",
            "0",
            "0",
            "",
        ),
        split_line(
            "GUARANTEE",
            "中华人民共和国担保法",
            art37,
            "第三十七条",
            "1",
            "1",
            "",
        ),
        split_line(
            "CPL",
            "最高人民法院关于适用《中华人民共和国民事诉讼法》的解释",
            art426,
            "第四百二十六条",
            "0",
            "0",
            "",
        ),
    ];
    let (ctx, stats) = run_fixture("context_regression", &full, &split);
    assert_eq!(
        stats.text_mismatch, 0,
        "fixture full/split text should agree"
    );
    assert_eq!(stats.ws_equal, 2);
    let built = ctx.index.finish();
    assert!(
        built.candidates.is_empty(),
        "the two audited context distinctions must not be candidates"
    );
    assert_eq!(built.suppressed_candidates.len(), 2);
    let reasons: Vec<&str> = built
        .suppressed_candidates
        .iter()
        .map(|s| s.reason_code.as_str())
        .collect();
    assert!(reasons.contains(&"DIFFERENT_ENUMERATION_FRAME"));
    assert!(reasons.contains(&"DIFFERENT_CASE_BRANCH"));
    let enum_s = built
        .suppressed_candidates
        .iter()
        .find(|s| s.reason_code == "DIFFERENT_ENUMERATION_FRAME")
        .unwrap();
    assert_eq!(enum_s.left.title, "中华人民共和国担保法");
    assert!(enum_s.explanation.contains("第三十四条") && enum_s.explanation.contains("第三十七条"));
    let branch_s = built
        .suppressed_candidates
        .iter()
        .find(|s| s.reason_code == "DIFFERENT_CASE_BRANCH")
        .unwrap();
    assert_eq!(branch_s.left.law_code, "CPL");
    assert!(branch_s.left_context.contains("不应按小额诉讼案件审理为由"));
    assert!(branch_s.right_context.contains("第二百条规定的事由"));
    assert!(branch_s.explanation.contains("分情形规定"));
}
