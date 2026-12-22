use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use serde_json::json;

use crate::conflict::{CandidateIndex, RowAuditCounts};
use crate::jsonl::JsonlReader;
use crate::model::{ArchiveStats, FieldDiff, Finding, FullOcc, Meta, Severity, SplitRecord};
use crate::normalize::{article_number, clean_text, first_diff_context, strip_punctuation_ws};
use crate::schema::{parse_date, parse_full_line, parse_split_line, ParsedDate};

pub struct AuditContext {
    pub index: CandidateIndex,
    pub findings: Vec<Finding>,
    pub stats_by_archive: Vec<ArchiveStats>,
}

impl Default for AuditContext {
    fn default() -> Self {
        Self::new()
    }
}

impl AuditContext {
    pub fn new() -> Self {
        Self {
            index: CandidateIndex::new(),
            findings: Vec::new(),
            stats_by_archive: Vec::new(),
        }
    }
}

struct SplitGroup {
    code: String,
    title: String,
    first_line: u64,
    last_line: u64,
    first_meta: Meta,
    first_article: String,
    first_paragraph: String,
    parts: Vec<String>,
    rows_count: u64,
    prev_article: String,
    art_para: Option<u32>,
    last_art_num: Option<u32>,
}

impl SplitGroup {
    fn new(rec: &SplitRecord, line_no: u64) -> Self {
        Self {
            code: rec.meta.law_code.clone(),
            title: rec.meta.title.clone(),
            first_line: line_no,
            last_line: line_no,
            first_meta: rec.meta.clone(),
            first_article: rec.article.clone(),
            first_paragraph: rec.paragraph.clone(),
            parts: Vec::new(),
            rows_count: 0,
            prev_article: String::new(),
            art_para: None,
            last_art_num: None,
        }
    }
}

fn add_count(map: &mut BTreeMap<String, u64>, key: &str) {
    *map.entry(key.to_string()).or_insert(0) += 1;
}

#[allow(clippy::too_many_arguments)]
fn parse_record_date(
    field: &str,
    raw: &str,
    category: &str,
    archive: &str,
    meta: &Meta,
    line_no: u64,
    stats: &mut ArchiveStats,
    findings: &mut Vec<Finding>,
) -> Option<ParsedDate> {
    if raw.trim().is_empty() {
        return None;
    }
    match parse_date(raw) {
        Ok(Some(dc)) => {
            if !dc.zero_padded {
                *stats
                    .date_format_warnings
                    .entry(field.to_string())
                    .or_insert(0) += 1;
            }
            Some(dc.parsed)
        }
        Ok(None) => None,
        Err(err) => {
            stats.invalid_dates += 1;
            findings.push(
                Finding::review(
                    "W_INVALID_DATE",
                    format!("{field} 无法解析为有效日期: {raw} ({err})"),
                )
                .with_category(category, archive)
                .with_law(&meta.law_code, &meta.title)
                .with_line(line_no)
                .with_details(json!({"field": field, "value": raw, "error": err})),
            );
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_full_meta_dates(
    meta: &Meta,
    category: &str,
    archive: &str,
    line_no: u64,
    stats: &mut ArchiveStats,
    findings: &mut Vec<Finding>,
) {
    for (field, value) in [
        ("changeHistory", &meta.change_history),
        ("createTime", &meta.create_time),
        ("office", &meta.office),
        ("publishTime", &meta.publish_time),
        ("establishTime", &meta.establish_time),
        ("actionTime", &meta.action_time),
        ("expiryTime", &meta.expiry_time),
        ("modifiedTime", &meta.modified_time),
        ("hierarchy", &meta.hierarchy),
        ("location", &meta.location),
    ] {
        if value.trim().is_empty() {
            add_count(&mut stats.missing_fields, field);
        }
    }
    add_count(&mut stats.status_distribution, &meta.status);

    let publish = parse_record_date(
        "publishTime",
        &meta.publish_time,
        category,
        archive,
        meta,
        line_no,
        stats,
        findings,
    );
    let action = parse_record_date(
        "actionTime",
        &meta.action_time,
        category,
        archive,
        meta,
        line_no,
        stats,
        findings,
    );
    let expiry = parse_record_date(
        "expiryTime",
        &meta.expiry_time,
        category,
        archive,
        meta,
        line_no,
        stats,
        findings,
    );
    let create = parse_record_date(
        "createTime",
        &meta.create_time,
        category,
        archive,
        meta,
        line_no,
        stats,
        findings,
    );
    let modified = parse_record_date(
        "modifiedTime",
        &meta.modified_time,
        category,
        archive,
        meta,
        line_no,
        stats,
        findings,
    );

    let mut chronology = |name: &str, cond: bool, message: String, detail: serde_json::Value| {
        if cond {
            add_count(&mut stats.date_chronology, name);
            findings.push(
                Finding::review("W_DATE_CHRONOLOGY", message)
                    .with_category(category, archive)
                    .with_law(&meta.law_code, &meta.title)
                    .with_line(line_no)
                    .with_details(detail),
            );
        }
    };
    chronology(
        "action_lt_publish",
        matches!((publish, action), (Some(p), Some(a)) if a < p),
        "actionTime 早于 publishTime（字段语义未给定，供人工复核）".to_string(),
        json!({"relation": "actionTime < publishTime", "publishTime": meta.publish_time, "actionTime": meta.action_time}),
    );
    chronology(
        "expiry_lt_action",
        matches!((expiry, action), (Some(e), Some(a)) if e < a),
        "expiryTime 早于 actionTime（字段语义未给定，供人工复核）".to_string(),
        json!({"relation": "expiryTime < actionTime", "actionTime": meta.action_time, "expiryTime": meta.expiry_time}),
    );
    chronology(
        "expiry_lt_publish",
        matches!((expiry, publish), (Some(e), Some(p)) if e < p),
        "expiryTime 早于 publishTime（字段语义未给定，供人工复核）".to_string(),
        json!({"relation": "expiryTime < publishTime", "publishTime": meta.publish_time, "expiryTime": meta.expiry_time}),
    );
    chronology(
        "create_gt_publish",
        matches!((create, publish), (Some(c), Some(p)) if c > p),
        "createTime 晚于 publishTime（字段语义未给定，供人工复核）".to_string(),
        json!({"relation": "createTime > publishTime", "createTime": meta.create_time, "publishTime": meta.publish_time}),
    );
    chronology(
        "modified_gt_publish",
        matches!((modified, publish), (Some(m), Some(p)) if m > p),
        "modifiedTime 晚于 publishTime（字段语义未给定，供人工复核）".to_string(),
        json!({"relation": "modifiedTime > publishTime", "modifiedTime": meta.modified_time, "publishTime": meta.publish_time}),
    );
}

#[allow(clippy::too_many_arguments)]
fn finish_split_group(
    ctx: &mut AuditContext,
    category: &str,
    archive: &str,
    group: SplitGroup,
    full_by_code: &HashMap<String, Vec<FullOcc>>,
    results: &mut ArchiveStats,
    used: &mut HashMap<String, usize>,
    split_ranges: &mut HashMap<String, Vec<(u64, u64)>>,
) {
    results.split_groups += 1;
    let occ_idx = *used.get(&group.code).unwrap_or(&0);
    *used.entry(group.code.clone()).or_insert(0) += 1;
    split_ranges
        .entry(group.code.clone())
        .or_default()
        .push((group.first_line, group.last_line));

    let Some(arr) = full_by_code.get(&group.code) else {
        results.split_only_groups += 1;
        ctx.findings.push(
            Finding::error("E_COVERAGE", format!("拆分文本存在全量表中没有的 lawCode 文档段（行 {}-{}）", group.first_line, group.last_line))
                .with_category(category, archive)
                .with_law(&group.code, &group.title)
                .with_article(&group.first_article, &group.first_paragraph)
                .with_line(group.first_line)
                .with_details(json!({"table": "split_paragraph", "occurrence": occ_idx, "line_start": group.first_line, "line_end": group.last_line})),
        );
        return;
    };
    let Some(full) = arr.get(occ_idx) else {
        results.split_only_groups += 1;
        ctx.findings.push(
            Finding::error("E_COVERAGE", format!("拆分表 lawCode 出现次数多于全量表（第 {} 个拆分实例，行 {}-{}）", occ_idx + 1, group.first_line, group.last_line))
                .with_category(category, archive)
                .with_law(&group.code, &group.title)
                .with_article(&group.first_article, &group.first_paragraph)
                .with_line(group.first_line)
                .with_details(json!({"table": "split_paragraph", "occurrence": occ_idx, "full_occurrences": arr.len(), "line_start": group.first_line, "line_end": group.last_line})),
        );
        return;
    };

    let diffs: Vec<FieldDiff> = full.meta.field_diffs(&group.first_meta);
    if !diffs.is_empty() {
        let details = json!({
            "occurrence": occ_idx,
            "full_line": full.line_no,
            "split_line_start": group.first_line,
            "split_line_end": group.last_line,
            "diffs": diffs.iter().map(|d| json!({"field": d.field, "full": d.full, "split": d.split})).collect::<Vec<_>>()
        });
        let field_list = diffs
            .iter()
            .map(|d| d.field.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        ctx.findings.push(
            Finding::error(
                "E_METADATA",
                format!("全量与拆分元数据不一致: {field_list}"),
            )
            .with_category(category, archive)
            .with_law(&group.code, &group.title)
            .with_article(&group.first_article, &group.first_paragraph)
            .with_line(group.first_line)
            .with_details(details),
        );
    }

    let split_joined = group.parts.join("\n");
    let split_clean = clean_text(&split_joined);
    if split_clean == full.clean_raw {
        results.ws_equal += 1;
    } else {
        let full_np = strip_punctuation_ws(&full.clean_raw);
        let split_np = strip_punctuation_ws(&split_clean);
        if full_np == split_np {
            results.punct_equal += 1;
            ctx.findings.push(
                Finding::review(
                    "W_PUNCT_NORMALIZED",
                    "全量与拆分文本仅在标点/空白归一后一致，已按标点差异告警",
                )
                .with_category(category, archive)
                .with_law(&group.code, &group.title)
                .with_article(&group.first_article, &group.first_paragraph)
                .with_line(group.first_line)
                .with_details(json!({
                    "occurrence": occ_idx,
                    "full_line": full.line_no,
                    "split_line_start": group.first_line,
                    "split_line_end": group.last_line,
                    "full_raw_chars": full.raw_len,
                    "split_raw_rows": group.rows_count
                })),
            );
        } else {
            results.text_mismatch += 1;
            let d = first_diff_context(&full_np, &split_np, 40);
            ctx.findings.push(
                Finding::error(
                    "E_TEXT_MISMATCH",
                    format!(
                        "全量与拆分文本在标点归一后仍在字符 {} 处分歧",
                        d.first_diff_char
                    ),
                )
                .with_category(category, archive)
                .with_law(&group.code, &group.title)
                .with_article(&group.first_article, &group.first_paragraph)
                .with_line(group.first_line)
                .with_details(json!({
                    "occurrence": occ_idx,
                    "full_line": full.line_no,
                    "split_line_start": group.first_line,
                    "split_line_end": group.last_line,
                    "full_raw_chars": full.raw_len,
                    "split_rows": group.rows_count,
                    "first_diff_char": d.first_diff_char,
                    "full_normalized_chars": d.full_chars,
                    "split_normalized_chars": d.split_chars,
                    "full_context": d.full_snippet,
                    "split_context": d.split_snippet
                })),
            );
        }
    }
}

/// Audit one archive's already-extracted full_file and split_paragraph JSONL streams.
/// Returns Err only when a file cannot be opened/read at the IO level; malformed lines become findings.
pub fn audit_archive_files(
    category: &str,
    archive: &str,
    full_path: &Path,
    split_path: &Path,
    ctx: &mut AuditContext,
) -> Result<ArchiveStats, String> {
    let mut results = ArchiveStats::new(category, archive);
    let full_file = File::open(full_path)
        .map_err(|e| format!("E_ARCHIVE cannot open {}: {e}", full_path.display()))?;
    let split_file = File::open(split_path)
        .map_err(|e| format!("E_ARCHIVE cannot open {}: {e}", split_path.display()))?;
    let full_reader = BufReader::new(full_file);
    let mut full_by_code: HashMap<String, Vec<FullOcc>> = HashMap::new();
    let mut builder_counts = RowAuditCounts::default();

    let mut full_reader = JsonlReader::new(full_reader);
    while let Some(view) = full_reader.next_line() {
        let line_no = view.line_no;
        results.full_rows += 1;
        let line = match view.text {
            Ok(l) => l,
            Err(e) => {
                ctx.findings.push(
                    Finding::error("E_JSON", format!("读取全量 JSONL 行失败: {e}"))
                        .with_category(category, archive)
                        .with_line(line_no),
                );
                continue;
            }
        };
        let rec = match parse_full_line(line) {
            Ok(r) => r,
            Err(e) => {
                ctx.findings.push(
                    Finding::error(e.code, e.message)
                        .with_category(category, archive)
                        .with_line(line_no),
                );
                continue;
            }
        };
        results.valid_full_rows += 1;
        validate_full_meta_dates(
            &rec.meta,
            category,
            archive,
            line_no,
            &mut results,
            &mut ctx.findings,
        );
        let clean_raw = clean_text(&rec.text);
        let full_occ = FullOcc {
            line_no,
            meta: rec.meta,
            clean_raw,
            raw_len: rec.text.chars().count(),
        };
        full_by_code
            .entry(full_occ.meta.law_code.clone())
            .or_default()
            .push(full_occ);
    }

    results.unique_full_codes = full_by_code.len();
    for (code, occs) in &full_by_code {
        if occs.len() > 1 {
            results.full_duplicate_groups += 1;
            let first_clean: &str = &occs[0].clean_raw;
            let canonical_identical = occs.iter().all(|o| o.clean_raw == first_clean);
            let lines: Vec<u64> = occs.iter().map(|o| o.line_no).collect();
            let lengths: Vec<usize> = occs.iter().map(|o| o.raw_len).collect();
            ctx.findings.push(
                Finding::error(
                    "E_DUPLICATE_KEY",
                    format!("full_file 中 lawCode 出现 {} 次（主键不唯一）", occs.len()),
                )
                .with_category(category, archive)
                .with_law(code, &occs[0].meta.title)
                .with_line(occs[0].line_no)
                .with_details(json!({
                    "table": "full_file",
                    "occurrence_count": occs.len(),
                    "lines": lines,
                    "canonical_identical": canonical_identical,
                    "raw_char_lengths": lengths
                })),
            );
        }
    }

    let split_reader = BufReader::new(split_file);
    let mut group: Option<SplitGroup> = None;
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut split_ranges: HashMap<String, Vec<(u64, u64)>> = HashMap::new();
    let mut split_codes: HashSet<String> = HashSet::new();

    let mut split_reader = JsonlReader::new(split_reader);
    while let Some(view) = split_reader.next_line() {
        let line_no = view.line_no;
        results.split_rows += 1;
        let line = match view.text {
            Ok(l) => l,
            Err(e) => {
                ctx.findings.push(
                    Finding::error("E_JSON", format!("读取拆分 JSONL 行失败: {e}"))
                        .with_category(category, archive)
                        .with_line(line_no),
                );
                continue;
            }
        };
        let rec = match parse_split_line(line) {
            Ok(r) => r,
            Err(e) => {
                ctx.findings.push(
                    Finding::error(e.code, e.message)
                        .with_category(category, archive)
                        .with_line(line_no),
                );
                continue;
            }
        };
        results.valid_split_rows += 1;
        let code = rec.meta.law_code.clone();
        split_codes.insert(code.clone());
        let need_new = group.as_ref().map(|g| g.code != code).unwrap_or(true);
        if need_new {
            if let Some(g) = group.take() {
                finish_split_group(
                    &mut *ctx,
                    category,
                    archive,
                    g,
                    &full_by_code,
                    &mut results,
                    &mut used,
                    &mut split_ranges,
                );
            }
            group = Some(SplitGroup::new(&rec, line_no));
        }
        let g = group.as_mut().expect("split group initialized");

        let expected_id = g.rows_count.to_string();
        if rec.in_document_id != expected_id {
            ctx.findings.push(
                Finding::error("E_ID_SEQUENCE", format!("inDocumentID 应为 {}，实际为 {}", expected_id, rec.in_document_id))
                    .with_category(category, archive)
                    .with_law(&rec.meta.law_code, &rec.meta.title)
                    .with_article(&rec.article, &rec.paragraph)
                    .with_line(line_no)
                    .with_details(json!({"expected": expected_id, "actual": rec.in_document_id, "group_row_index": g.rows_count})),
            );
        }

        if g.rows_count > 0 {
            let diffs = g.first_meta.field_diffs(&rec.meta);
            if !diffs.is_empty() {
                let fields = diffs
                    .iter()
                    .map(|d| d.field.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                ctx.findings.push(
                    Finding::error("E_METADATA", format!("拆分段内后续行元数据与段首行不一致: {fields}"))
                        .with_category(category, archive)
                        .with_law(&rec.meta.law_code, &rec.meta.title)
                        .with_article(&rec.article, &rec.paragraph)
                        .with_line(line_no)
                        .with_details(json!({
                            "field": "same_group_vs_first_row",
                            "diffs": diffs.iter().map(|d| json!({"field": d.field, "first": d.full, "row": d.split})).collect::<Vec<_>>()
                        })),
                );
            }
        }

        let article = rec.article.trim();
        if !article.is_empty() {
            if article != g.prev_article {
                if let Some(num) = article_number(article) {
                    if let Some(last) = g.last_art_num {
                        if num <= last {
                            ctx.findings.push(
                                Finding::review("W_ARTICLE_NONMONOTONIC", format!("文章号非递增: {} -> {}", last, num))
                                    .with_category(category, archive)
                                    .with_law(&rec.meta.law_code, &rec.meta.title)
                                    .with_article(article, &rec.paragraph)
                                    .with_line(line_no)
                                    .with_details(json!({"previous_article_number": last, "current_article_number": num})),
                            );
                        } else if num > last + 1 {
                            ctx.findings.push(
                                Finding::review("W_ARTICLE_GAP", format!("文章号跳号: {} -> {}", last, num))
                                    .with_category(category, archive)
                                    .with_law(&rec.meta.law_code, &rec.meta.title)
                                    .with_article(article, &rec.paragraph)
                                    .with_line(line_no)
                                    .with_details(json!({"previous_article_number": last, "current_article_number": num, "missing_count": num - last - 1})),
                            );
                        }
                    }
                    g.last_art_num = Some(num);
                }
                if rec.paragraph != "0" {
                    ctx.findings.push(
                        Finding::review("W_PARAGRAPH_SEQUENCE", format!("新 article '{}' 的首个 paragraph 应为 0，实际为 {}", article, rec.paragraph))
                            .with_category(category, archive)
                            .with_law(&rec.meta.law_code, &rec.meta.title)
                            .with_article(article, &rec.paragraph)
                            .with_line(line_no)
                            .with_details(json!({"expected_paragraph": "0", "actual_paragraph": rec.paragraph, "article": article})),
                    );
                }
                g.art_para = rec.paragraph.parse::<u32>().ok();
                g.prev_article = article.to_string();
            } else {
                let actual = rec.paragraph.parse::<u32>().ok();
                let ok = matches!((g.art_para, actual), (Some(prev), Some(cur)) if cur == prev + 1);
                if !ok {
                    ctx.findings.push(
                        Finding::review("W_PARAGRAPH_SEQUENCE", format!("同一 article '{}' 内 paragraph 未连续递增: 前值 {:?}，当前 {}", article, g.art_para, rec.paragraph))
                            .with_category(category, archive)
                            .with_law(&rec.meta.law_code, &rec.meta.title)
                            .with_article(article, &rec.paragraph)
                            .with_line(line_no)
                            .with_details(json!({"article": article, "previous_paragraph": g.art_para, "actual_paragraph": rec.paragraph})),
                    );
                }
                g.art_para = actual;
            }
        } else {
            g.prev_article.clear();
            g.art_para = None;
        }

        if !article.is_empty() {
            let rc = ctx.index.observe_row(
                category,
                archive,
                &rec.meta,
                article,
                &rec.paragraph,
                &rec.in_document_id,
                line_no,
                &rec.text,
            );
            builder_counts.sentences += rc.sentences;
            builder_counts.units += rc.units;
            builder_counts.enumeration_frames += rc.enumeration_frames;
            builder_counts.case_frames += rc.case_frames;
            builder_counts.self_contained_units += rc.self_contained_units;
            builder_counts.incomplete_context_units += rc.incomplete_context_units;
        }

        g.parts.push(rec.text.clone());
        g.rows_count += 1;
        g.last_line = line_no;
    }

    if let Some(g) = group.take() {
        finish_split_group(
            &mut *ctx,
            category,
            archive,
            g,
            &full_by_code,
            &mut results,
            &mut used,
            &mut split_ranges,
        );
    }

    results.unique_split_codes = split_codes.len();
    for (code, ranges) in &split_ranges {
        if ranges.len() > 1 {
            results.split_duplicate_groups += 1;
            let first_title = full_by_code
                .get(code)
                .and_then(|v| v.first())
                .map(|o| o.meta.title.clone())
                .unwrap_or_else(|| code.clone());
            let lines: Vec<Vec<u64>> = ranges.iter().map(|(a, b)| vec![*a, *b]).collect();
            ctx.findings.push(
                Finding::error(
                    "E_DUPLICATE_KEY",
                    format!(
                        "split_paragraph 中 lawCode 出现 {} 个文档段（主键不唯一）",
                        ranges.len()
                    ),
                )
                .with_category(category, archive)
                .with_law(code, &first_title)
                .with_line(ranges[0].0)
                .with_details(json!({
                    "table": "split_paragraph",
                    "group_count": ranges.len(),
                    "line_ranges": lines,
                    "canonical_identical_across_groups": "not_evaluated"
                })),
            );
        }
    }

    for (code, occs) in &full_by_code {
        let used_n = used.get(code).copied().unwrap_or(0);
        for full in occs.iter().skip(used_n) {
            results.missing_split_occurrences += 1;
            ctx.findings.push(
                Finding::error("E_COVERAGE", format!("全量表 occurrence {} 在拆分表中没有对应文档段", full.line_no))
                    .with_category(category, archive)
                    .with_law(code, &full.meta.title)
                    .with_line(full.line_no)
                    .with_details(json!({"table": "full_file", "full_line": full.line_no, "full_occurrences": occs.len(), "split_occurrences": used_n})),
            );
        }
    }

    results.clauses_scanned = builder_counts.units;
    results.sentences_scanned = builder_counts.sentences;
    results.enumeration_frames = builder_counts.enumeration_frames;
    results.case_frames = builder_counts.case_frames;
    results.self_contained_units = builder_counts.self_contained_units;
    results.incomplete_context_units = builder_counts.incomplete_context_units;
    ctx.stats_by_archive.push(results.clone());
    Ok(results)
}

pub fn severity_counts(findings: &[Finding]) -> (usize, usize, usize) {
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    let warnings = findings
        .iter()
        .filter(|f| f.severity == Severity::Warning)
        .count();
    let reviews = findings
        .iter()
        .filter(|f| f.severity == Severity::Review)
        .count();
    (errors, warnings, reviews)
}
