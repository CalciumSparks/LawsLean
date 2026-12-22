use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use serde_json::Value;

use crate::model::{
    Candidate, ConflictReport, Finding, Report, RigorReport, RuleConflict, Severity, Statistics,
    SuppressedCandidate, ToolInfo, Totals,
};
use crate::normalize::Deontic;

pub struct ReportArgs {
    pub tool: ToolInfo,
    pub inputs: Vec<crate::model::InputInfo>,
    pub findings: Vec<Finding>,
    pub stats_by_archive: Vec<crate::model::ArchiveStats>,
    pub candidates: Vec<Candidate>,
    pub suppressed_candidates: Vec<SuppressedCandidate>,
    pub rule_conflicts: Vec<RuleConflict>,
    pub blockers: Vec<String>,
    pub rules_supplied: bool,
    pub fail_on_candidates: bool,
}

pub fn category_order(cat: &str) -> usize {
    crate::model::STATUS_ORDER
        .iter()
        .position(|c| *c == cat)
        .unwrap_or(99)
}

fn severity_rank(s: &Severity) -> u8 {
    match s {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Review => 2,
    }
}

fn conflict_polarities(r: &RuleConflict) -> String {
    let l = Deontic::parse(&r.left.deontic)
        .map(|d| d.as_str())
        .unwrap_or(&r.left.deontic);
    let rr = Deontic::parse(&r.right.deontic)
        .map(|d| d.as_str())
        .unwrap_or(&r.right.deontic);
    format!("{l} vs {rr}")
}

pub fn build_report(mut args: ReportArgs) -> Report {
    args.findings.sort_by(|a, b| {
        severity_rank(&a.severity)
            .cmp(&severity_rank(&b.severity))
            .then_with(|| {
                category_order(a.category.as_deref().unwrap_or(""))
                    .cmp(&category_order(b.category.as_deref().unwrap_or("")))
            })
            .then_with(|| a.code.cmp(&b.code))
            .then_with(|| a.law_code.cmp(&b.law_code))
            .then_with(|| a.line_no.cmp(&b.line_no))
            .then_with(|| a.message.cmp(&b.message))
    });
    let errors = args
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    let warnings = args
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Warning)
        .count();
    let reviews = args
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Review)
        .count();
    let mut code_counts: BTreeMap<String, usize> = BTreeMap::new();
    for f in &args.findings {
        *code_counts.entry(f.code.clone()).or_insert(0) += 1;
    }
    let mut totals = Totals::default();
    for s in &args.stats_by_archive {
        totals.add(s);
    }
    let rigor = RigorReport {
        status: if errors > 0 || !args.blockers.is_empty() {
            "FAIL".to_string()
        } else {
            "PASS".to_string()
        },
        hard_error_count: errors,
        warning_count: warnings + reviews,
        review_count: reviews,
        duplicate_key_groups: totals.full_duplicate_groups,
        code_counts,
    };
    let mut suppressed_reasons: BTreeMap<String, usize> = BTreeMap::new();
    for s in &args.suppressed_candidates {
        *suppressed_reasons.entry(s.reason_code.clone()).or_insert(0) += 1;
    }
    let conflict = ConflictReport {
        status: if !args.rule_conflicts.is_empty() {
            "VERIFIED_CONFLICT".to_string()
        } else if !args.candidates.is_empty() {
            "CANDIDATES_ONLY".to_string()
        } else {
            "NONE_VERIFIED".to_string()
        },
        verified_conflicts: args.rule_conflicts.len(),
        candidate_groups: args.candidates.len(),
        rules_supplied: args.rules_supplied,
        suppressed_groups: args.suppressed_candidates.len(),
        suppressed_reasons,
    };
    let exit_code = if !args.blockers.is_empty() {
        2
    } else if errors > 0
        || !args.rule_conflicts.is_empty()
        || (args.fail_on_candidates && !args.candidates.is_empty())
    {
        1
    } else {
        0
    };
    Report {
        schema_version: "1.1".to_string(),
        algorithm_version: "contextual-frame-v2".to_string(),
        tool: args.tool,
        inputs: args.inputs,
        rigor,
        conflict,
        statistics: Statistics {
            by_archive: args.stats_by_archive,
            totals,
        },
        findings: args.findings,
        candidates: args.candidates,
        suppressed_candidates: args.suppressed_candidates,
        rule_conflicts: args.rule_conflicts,
        blockers: args.blockers,
        exit_code,
    }
}

fn sev_str(s: &Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Review => "review",
    }
}

fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\r', '\n'], " ")
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.push('…');
    }
    out
}

fn json_brief(v: &Value, max: usize) -> String {
    truncate_chars(&v.to_string(), max)
}

fn status_label(s: &str) -> &'static str {
    match s {
        "PASS" => "通过（PASS）",
        "FAIL" => "未通过（FAIL）",
        "VERIFIED_CONFLICT" => "已证实冲突（VERIFIED_CONFLICT）",
        "CANDIDATES_ONLY" => "未证实；发现候选待人工复核（CANDIDATES_ONLY）",
        "NONE_VERIFIED" => "未发现已证实冲突（NONE_VERIFIED）",
        _ => "未知",
    }
}

pub fn render_markdown(report: &Report) -> String {
    let mut md = String::new();
    md.push_str("# LawsLean 法律文本严谨性与冲突候选验证报告\n\n");
    md.push_str(&format!(
        "- 工具: \x60{}\x60 v{}（Rust \x60{}\x60）\n",
        report.tool.name, report.tool.version, report.tool.rust_version
    ));
    md.push_str(&format!(
        "- 算法/模式: \x60{}\x60 / schema \x60{}\x60\n",
        report.algorithm_version, report.schema_version
    ));
    md.push_str(&format!(
        "- 7-Zip: \x60{}\x60\n",
        report.tool.seven_zip.replace('\x60', "'")
    ));
    md.push_str(&format!(
        "- 命令: \x60{}\x60\n",
        report.tool.command.replace('\x60', "'")
    ));
    md.push_str(&format!(
        "- 生成时间（Unix 秒）: {}\n\n",
        report.tool.generated_at_unix
    ));

    md.push_str("## 结论\n\n");
    md.push_str(&format!(
        "- **数据严谨性**: {}；硬错误 {} 条，告警/待复核 {} 条，重复主键组 {} 组（按全量表计）。\n",
        status_label(&report.rigor.status),
        report.rigor.hard_error_count,
        report.rigor.warning_count,
        report.rigor.duplicate_key_groups
    ));
    md.push_str(&format!("- **规范冲突**: {}；已形式化证实冲突 {} 条，未排除文本候选 {} 组，已排除旧版误报 {} 组，规则/规范已提供: {}。\n", status_label(&report.conflict.status), report.conflict.verified_conflicts, report.conflict.candidate_groups, report.conflict.suppressed_groups, report.conflict.rules_supplied));
    md.push_str(&format!("- **退出码**: \x60{}\x60（0=通过；1=严谨性失败或已有证实冲突；2=输入/工具/归档阻塞）。\n\n", report.exit_code));
    md.push_str("口径说明：数据严谨性只覆盖归档可读性、字段/类型、主键唯一性、跨表实例匹配、元数据与文本一致性及编号检查，不是对法律内容合法性的终局判断。冲突候选只从先重写得到的完整规范帧（列举框架/条件分支/自包含句）生成；仅字面义务词相反但语境不同的旧版误报列入“已排除的语境差异”，不计入候选或已证实冲突。\n\n");

    if !report.blockers.is_empty() {
        md.push_str("## 阻塞项\n\n");
        for b in &report.blockers {
            md.push_str(&format!("- {}\n", md_cell(b)));
        }
        md.push('\n');
    }

    md.push_str("## 输入清单\n\n| 类别 | 文件 | 字节 | SHA-256 |\n|---|---|---:|---|\n");
    for i in &report.inputs {
        md.push_str(&format!(
            "| {} | {} | {} | \x60{}\x60 |\n",
            md_cell(&i.category),
            md_cell(&i.path),
            i.bytes,
            i.sha256
        ));
    }
    md.push('\n');

    md.push_str("## 判定口径摘要\n\n");
    md.push_str("- 硬错误码：\x60E_JSON\x60（JSON 不可解析）、\x60E_SCHEMA\x60（字段/类型/必填值）、\x60E_DUPLICATE_KEY\x60（同文件同一 lawCode 多个实例/文档段）、\x60E_COVERAGE\x60（两表实例缺失或多余）、\x60E_METADATA\x60（14 个共通非文本字段不一致）、\x60E_TEXT_MISMATCH\x60（去标题和标点/空白归一后仍不同）、\x60E_ID_SEQUENCE\x60（段内 inDocumentID 非从 0 连续）。\n");
    md.push_str("- 文本归一：字面量 \x60\\\\n\x60 解码为换行，移除结构标题行（第…编/章/节），先比较去标题文本，再比较去全部空白及中英文标点文本；仅第二级相等记 \x60W_PUNCT_NORMALIZED\x60。\n");
    md.push_str("- 告警/待复核：段落/文章号不连续、日期格式或非法日期、字段间时序异常、标点归一。\x60status\x60/\x60isDeleted\x60/时间字段语义未给定，只统计不推断法律效力。\n");
    md.push_str("- 形式化优先：先把拆分段落重写为规范帧（列举整框、分情形条件分支、自包含句），再仅对完整规范帧比较规范剩余文本与道义极性；候选必须规范键相同且极性属于 required↔forbidden、required↔exempt、permitted↔forbidden。\n");
    md.push_str("- 冲突第二轴：\x60VERIFIED_RULE_CONFLICT\x60 仅来自 \x60--rules\x60 规则包或 \x60--lex\x60 LexLean 规范的内核证明；\x60CONFLICT_CANDIDATE\x60 只来自通过上下文校验的规范帧；旧版句级误报进入 \x60suppressedCandidates\x60，不参与冲突状态。\n\n");

    let t = &report.statistics.totals;
    md.push_str("## 全量统计\n\n");
    md.push_str("| 类别 | 完整行 | 拆分段落行 | 有效完整 | 有效拆分 | 唯一码(全量/拆分) | 重复键组(全量/拆分) | 去标题一致 | 仅标点一致 | 文本不一致 | 拆分段 | 拆分多出段 | 缺失拆分实例 | 规范单元 |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for s in &report.statistics.by_archive {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {}/{} | {}/{} | {} | {} | {} | {} | {} | {} | {} |\n",
            s.category,
            s.full_rows,
            s.split_rows,
            s.valid_full_rows,
            s.valid_split_rows,
            s.unique_full_codes,
            s.unique_split_codes,
            s.full_duplicate_groups,
            s.split_duplicate_groups,
            s.ws_equal,
            s.punct_equal,
            s.text_mismatch,
            s.split_groups,
            s.split_only_groups,
            s.missing_split_occurrences,
            s.clauses_scanned
        ));
    }
    md.push_str(&format!(
        "| **合计** | {} | {} | {} | {} | {}/{} | {}/{} | {} | {} | {} | {} | {} | {} | {} |\n\n",
        t.full_rows,
        t.split_rows,
        t.valid_full_rows,
        t.valid_split_rows,
        t.unique_full_codes_sum,
        t.unique_split_codes_sum,
        t.full_duplicate_groups,
        t.split_duplicate_groups,
        t.ws_equal,
        t.punct_equal,
        t.text_mismatch,
        t.split_groups,
        t.split_only_groups,
        t.missing_split_occurrences,
        t.clauses_scanned
    ));
    md.push_str("说明：重复 \x60lawCode\x60 会在全量遍和拆分遍各记一组 \x60E_DUPLICATE_KEY\x60，故报告中该错误 finding 数通常为重复键组数的两倍；\x60duplicate_key_groups\x60 只按全量表计不重复。\n\n");
    md.push_str(&format!(
        "规范帧构建器统计：扫描句 {}；产出规范单元 {}（列举框架 {}、分情形分支单元 {}、自包含单元 {}）；上下文不完整未入索引 {}。\n\n",
        t.sentences_scanned, t.clauses_scanned, t.enumeration_frames, t.case_frames, t.self_contained_units, t.incomplete_context_units
    ));

    md.push_str("### 状态分布（仅原始值计数，不映射法律含义）\n\n");
    for (k, v) in &t.status_distribution {
        md.push_str(&format!("- \x60{k}\x60: {v}\n"));
    }
    md.push_str("\n### 日期格式/时序待复核计数\n\n");
    if !t.date_format_warnings.is_empty() {
        md.push_str("非零填充日期（按字段聚合）:\n");
        for (k, v) in &t.date_format_warnings {
            md.push_str(&format!("- \x60{k}\x60: {v}\n"));
        }
    }
    if !t.date_chronology.is_empty() {
        md.push_str("时序异常（逐条列于 findings）:\n");
        for (k, v) in &t.date_chronology {
            md.push_str(&format!("- \x60{k}\x60: {v}\n"));
        }
    }
    md.push_str(&format!("- 非法日期: {}\n\n", t.invalid_dates));

    md.push_str("## 硬错误明细\n\n");
    let errors: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .collect();
    if errors.is_empty() {
        md.push_str("未发现硬错误。\n\n");
    } else {
        md.push_str("| # | 代码 | 类别 | 法规 / lawCode | 条/款 | 行号 | 说明 | 证据摘要 |\n|---:|---|---|---|---|---:|---|---|\n");
        for (i, f) in errors.iter().enumerate() {
            let law = format!(
                "{} / \x60{}\x60",
                f.title.as_deref().unwrap_or(""),
                f.law_code.as_deref().unwrap_or("")
            );
            let art = format!(
                "{} / {}",
                f.article.as_deref().unwrap_or(""),
                f.paragraph.as_deref().unwrap_or("")
            );
            md.push_str(&format!(
                "| {} | \x60{}\x60 | {} | {} | {} | {} | {} | \x60{}\x60 |\n",
                i + 1,
                f.code,
                md_cell(f.category.as_deref().unwrap_or("")),
                md_cell(&law),
                md_cell(&art),
                f.line_no.map(|n| n.to_string()).unwrap_or_default(),
                md_cell(&f.message),
                md_cell(&json_brief(&f.details, 240))
            ));
        }
        md.push('\n');
    }

    md.push_str("## 告警与待复核汇总\n\n| 代码 | 数量 | 说明 |\n|---|---:|---|\n");
    for (code, n) in &report.rigor.code_counts {
        if code.starts_with('W') {
            md.push_str(&format!(
                "| \x60{}\x60 | {} | 见 findings.csv；高体积格式告警在 JSON/统计中聚合计数 |\n",
                code, n
            ));
        }
    }
    md.push_str("\n日期格式非零填充告警（按归档/字段聚合，不逐行进入 findings）:\n\n");
    for s in &report.statistics.by_archive {
        if !s.date_format_warnings.is_empty() {
            let parts: Vec<String> = s
                .date_format_warnings
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            md.push_str(&format!("- {}: {}\n", s.category, parts.join(", ")));
        }
    }
    md.push_str("\n示例待复核条目（最多每代码 3 条）:\n\n");
    let mut per_code: BTreeMap<&str, usize> = BTreeMap::new();
    for f in report
        .findings
        .iter()
        .filter(|f| f.severity != Severity::Error)
    {
        let c = per_code.entry(f.code.as_str()).or_insert(0);
        if *c < 3 {
            md.push_str(&format!(
                "- \x60{}\x60 {} / {} 行 {:?}: {}\n",
                f.code,
                f.title.as_deref().unwrap_or(""),
                f.article.as_deref().unwrap_or(""),
                f.line_no,
                truncate_chars(&f.message, 180)
            ));
            *c += 1;
        }
    }
    md.push('\n');

    md.push_str("## 候选冲突（CONFLICT_CANDIDATE，待人工复核，不是已证实矛盾）\n\n");
    if report.candidates.is_empty() {
        md.push_str("未发现通过完整规范帧/条件上下文校验的候选。\n\n");
    } else {
        md.push_str("| # | 类型 | 同文档 | 左侧法规/条/款/状态/行 | 左侧原句 | 右侧法规/条/款/状态/行 | 右侧原句 |\n|---:|---|---|---|---|---|---|\n");
        for c in &report.candidates {
            let lc = format!(
                "{} | {} / {} / {} / {}",
                c.left.title, c.left.article, c.left.paragraph, c.left.status, c.left.line_no
            );
            let rc = format!(
                "{} | {} / {} / {} / {}",
                c.right.title, c.right.article, c.right.paragraph, c.right.status, c.right.line_no
            );
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                c.id,
                c.conflict_kind,
                c.same_document,
                md_cell(&lc),
                md_cell(&c.left.sentence),
                md_cell(&rc),
                md_cell(&c.right.sentence)
            ));
        }
        md.push('\n');
    }

    md.push_str("## 已排除的语境差异（非冲突，不计入候选或已证实冲突）\n\n");
    if report.suppressed_candidates.is_empty() {
        md.push_str("没有需要列出的旧版误报排除项。\n\n");
    } else {
        md.push_str(
            "以下条目来自旧版句级字面匹配；正式规范帧重写后因列举框架或条件分支不同而排除：\n\n",
        );
        md.push_str("| # | 原因代码 | 左侧形式化规范键 | 右侧形式化规范键 | 左侧引用与原句 | 右侧引用与原句 | 左侧条件/引导上下文 | 右侧条件/引导上下文 | 排除理由 |\n|---:|---|---|---|---|---|---|---|---|\n");
        for s in &report.suppressed_candidates {
            let l = &s.left;
            let r = &s.right;
            let lc = format!(
                "{} | {} / {} / 行 {} | {}",
                l.title, l.article, l.paragraph, l.line_no, l.sentence
            );
            let rc = format!(
                "{} | {} / {} / 行 {} | {}",
                r.title, r.article, r.paragraph, r.line_no, r.sentence
            );
            let lfk = s
                .left_formal_key
                .as_deref()
                .unwrap_or("（未形成完整规范键）");
            let rfk = s
                .right_formal_key
                .as_deref()
                .unwrap_or("（未形成完整规范键）");
            md.push_str(&format!(
                "| {} | \x60{}\x60 | \x60{}\x60 | \x60{}\x60 | {} | {} | {} | {} | {} |\n",
                s.id,
                s.reason_code,
                md_cell(&truncate_chars(lfk, 140)),
                md_cell(&truncate_chars(rfk, 140)),
                md_cell(&lc),
                md_cell(&rc),
                md_cell(&truncate_chars(&s.left_context, 220)),
                md_cell(&truncate_chars(&s.right_context, 220)),
                md_cell(&s.explanation)
            ));
        }
        md.push('\n');
    }

    md.push_str("## 已证实形式化冲突（--rules / --lex）\n\n");
    if report.rule_conflicts.is_empty() {
        md.push_str(&format!(
            "已证实冲突 0 条。规则包已提供: {}。{}\n\n",
            report.conflict.rules_supplied,
            if report.conflict.rules_supplied {
                "规则包未产生重叠且规范键相同的冲突极性对。"
            } else {
                "默认运行未提供形式化规则包；这不等于法律上不存在冲突。"
            }
        ));
    } else {
        md.push_str(
            "| # | 类型 | 规则 A / B | 规范键 | 重叠区间 | 说明 |\n|---:|---|---|---|---|---|\n",
        );
        for (i, r) in report.rule_conflicts.iter().enumerate() {
            md.push_str(&format!(
                "| {} | {} ({}) | {} / {} | \x60{}\x60 | {} .. {} | {} |\n",
                i + 1,
                r.conflict_kind,
                conflict_polarities(r),
                r.left.id,
                r.right.id,
                truncate_chars(&r.canonical_key, 120),
                r.overlap_start.as_deref().unwrap_or("-∞"),
                r.overlap_end.as_deref().unwrap_or("+∞"),
                md_cell(&r.message)
            ));
        }
        md.push('\n');
    }

    md.push_str("## 复现命令\n\n\x60\x60\x60bash\n./scripts/lawslean.sh test\n./scripts/lawslean.sh build\n./scripts/lawslean.sh verify --input . --out reports\n\x60\x60\x60\n\n规则包示例与字段定义见 README.md。\n");
    md
}

pub fn write_reports(out_dir: &Path, report: &Report) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("create output dir {}: {e}", out_dir.display()))?;
    let json_text =
        serde_json::to_string_pretty(report).map_err(|e| format!("serialize report JSON: {e}"))?;
    fs::write(out_dir.join("report.json"), json_text)
        .map_err(|e| format!("write report.json: {e}"))?;
    fs::write(out_dir.join("report.md"), render_markdown(report))
        .map_err(|e| format!("write report.md: {e}"))?;

    let mut wtr = csv::Writer::from_writer(Vec::<u8>::new());
    wtr.write_record([
        "severity",
        "code",
        "category",
        "archive",
        "law_code",
        "title",
        "article",
        "paragraph",
        "line_no",
        "message",
        "details_json",
    ])
    .map_err(|e| format!("write findings.csv header: {e}"))?;
    for f in &report.findings {
        let line_no = f.line_no.map(|n| n.to_string()).unwrap_or_default();
        let fields = [
            sev_str(&f.severity),
            &f.code,
            f.category.as_deref().unwrap_or(""),
            f.archive.as_deref().unwrap_or(""),
            f.law_code.as_deref().unwrap_or(""),
            f.title.as_deref().unwrap_or(""),
            f.article.as_deref().unwrap_or(""),
            f.paragraph.as_deref().unwrap_or(""),
            &line_no,
            &f.message,
        ];
        let details = f.details.to_string();
        let mut row: Vec<&str> = fields.iter().map(|s| s.as_ref()).collect();
        row.push(&details);
        wtr.write_record(row)
            .map_err(|e| format!("write findings.csv row: {e}"))?;
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| format!("finish findings.csv: {e}"))?;
    write_bom_file(&out_dir.join("findings.csv"), &bytes)?;

    let mut cw = csv::Writer::from_writer(Vec::<u8>::new());
    cw.write_record([
        "id",
        "conflict_kind",
        "same_document",
        "rest_key",
        "left_category",
        "left_law_code",
        "left_title",
        "left_article",
        "left_paragraph",
        "left_in_document_id",
        "left_status",
        "left_line_no",
        "left_sentence",
        "right_category",
        "right_law_code",
        "right_title",
        "right_article",
        "right_paragraph",
        "right_in_document_id",
        "right_status",
        "right_line_no",
        "right_sentence",
    ])
    .map_err(|e| format!("write candidates.csv header: {e}"))?;
    for c in &report.candidates {
        let l = &c.left;
        let r = &c.right;
        let fields = [
            c.id.to_string(),
            c.conflict_kind.clone(),
            c.same_document.to_string(),
            c.rest_key.clone(),
            l.category.clone(),
            l.law_code.clone(),
            l.title.clone(),
            l.article.clone(),
            l.paragraph.clone(),
            l.in_document_id.clone(),
            l.status.clone(),
            l.line_no.to_string(),
            l.sentence.clone(),
            r.category.clone(),
            r.law_code.clone(),
            r.title.clone(),
            r.article.clone(),
            r.paragraph.clone(),
            r.in_document_id.clone(),
            r.status.clone(),
            r.line_no.to_string(),
            r.sentence.clone(),
        ];
        cw.write_record(fields.iter().map(|s| s.as_str()))
            .map_err(|e| format!("write candidates.csv row: {e}"))?;
    }
    let bytes = cw
        .into_inner()
        .map_err(|e| format!("finish candidates.csv: {e}"))?;
    write_bom_file(&out_dir.join("candidates.csv"), &bytes)?;

    let mut sw = csv::Writer::from_writer(Vec::<u8>::new());
    sw.write_record([
        "id",
        "reason_code",
        "legacy_rest_key",
        "same_document",
        "same_article",
        "left_category",
        "left_law_code",
        "left_title",
        "left_article",
        "left_paragraph",
        "left_in_document_id",
        "left_status",
        "left_line_no",
        "left_sentence",
        "right_category",
        "right_law_code",
        "right_title",
        "right_article",
        "right_paragraph",
        "right_in_document_id",
        "right_status",
        "right_line_no",
        "right_sentence",
        "left_formal_key",
        "right_formal_key",
        "left_context",
        "right_context",
        "explanation",
    ])
    .map_err(|e| format!("write suppressed_candidates.csv header: {e}"))?;
    for s in &report.suppressed_candidates {
        let l = &s.left;
        let r = &s.right;
        let fields = [
            s.id.to_string(),
            s.reason_code.clone(),
            s.legacy_rest_key.clone(),
            s.same_document.to_string(),
            s.same_article.to_string(),
            l.category.clone(),
            l.law_code.clone(),
            l.title.clone(),
            l.article.clone(),
            l.paragraph.clone(),
            l.in_document_id.clone(),
            l.status.clone(),
            l.line_no.to_string(),
            l.sentence.clone(),
            r.category.clone(),
            r.law_code.clone(),
            r.title.clone(),
            r.article.clone(),
            r.paragraph.clone(),
            r.in_document_id.clone(),
            r.status.clone(),
            r.line_no.to_string(),
            r.sentence.clone(),
            s.left_formal_key.clone().unwrap_or_default(),
            s.right_formal_key.clone().unwrap_or_default(),
            s.left_context.clone(),
            s.right_context.clone(),
            s.explanation.clone(),
        ];
        sw.write_record(fields.iter().map(|v| v.as_str()))
            .map_err(|e| format!("write suppressed_candidates.csv row: {e}"))?;
    }
    let bytes = sw
        .into_inner()
        .map_err(|e| format!("finish suppressed_candidates.csv: {e}"))?;
    write_bom_file(&out_dir.join("suppressed_candidates.csv"), &bytes)?;
    Ok(())
}

fn write_bom_file(path: &Path, body: &[u8]) -> Result<(), String> {
    let mut f = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    f.write_all(&[0xEF, 0xBB, 0xBF])
        .map_err(|e| format!("write BOM {}: {e}", path.display()))?;
    f.write_all(body)
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(())
}

pub fn summary_line(report: &Report) -> String {
    format!(
        "rigor={} (hard_errors={}, warnings/reviews={}) | conflict={} (verified={}, candidates={}, suppressed={}) | exit={}",
        report.rigor.status, report.rigor.hard_error_count, report.rigor.warning_count,
        report.conflict.status, report.conflict.verified_conflicts, report.conflict.candidate_groups, report.conflict.suppressed_groups, report.exit_code
    )
}
