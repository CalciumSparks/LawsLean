use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const STATUS_ORDER: [&str; 6] = [
    "宪法法律",
    "法律法规",
    "行政法规",
    "监察法规",
    "司法解释",
    "地方性法规",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub change_history: String,
    pub title: String,
    pub create_time: String,
    pub office: String,
    pub publish_time: String,
    #[serde(rename = "lawCode")]
    pub law_code: String,
    pub establish_time: String,
    #[serde(rename = "isDeleted")]
    pub is_deleted: bool,
    pub action_time: String,
    pub expiry_time: String,
    pub status: String,
    pub modified_time: String,
    pub hierarchy: String,
    pub location: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDiff {
    pub field: String,
    pub full: String,
    pub split: String,
}

impl Meta {
    pub fn fields(&self) -> [(&'static str, String); 14] {
        [
            ("title", self.title.clone()),
            ("office", self.office.clone()),
            ("publishTime", self.publish_time.clone()),
            ("actionTime", self.action_time.clone()),
            ("status", self.status.clone()),
            ("isDeleted", self.is_deleted.to_string()),
            ("expiryTime", self.expiry_time.clone()),
            ("location", self.location.clone()),
            ("hierarchy", self.hierarchy.clone()),
            ("changeHistory", self.change_history.clone()),
            ("createTime", self.create_time.clone()),
            ("modifiedTime", self.modified_time.clone()),
            ("establishTime", self.establish_time.clone()),
            ("lawCode", self.law_code.clone()),
        ]
    }

    pub fn field_diffs(&self, other: &Meta) -> Vec<FieldDiff> {
        if self.same_metadata_fields(other) {
            return Vec::new();
        }
        let a = self.fields();
        let b = other.fields();
        let mut out = Vec::new();
        for ((name, av), (_, bv)) in a.into_iter().zip(b) {
            if av != bv {
                out.push(FieldDiff {
                    field: name.to_string(),
                    full: av,
                    split: bv,
                });
            }
        }
        out
    }

    fn same_metadata_fields(&self, other: &Meta) -> bool {
        self.title == other.title
            && self.office == other.office
            && self.publish_time == other.publish_time
            && self.action_time == other.action_time
            && self.status == other.status
            && self.is_deleted == other.is_deleted
            && self.expiry_time == other.expiry_time
            && self.location == other.location
            && self.hierarchy == other.hierarchy
            && self.change_history == other.change_history
            && self.create_time == other.create_time
            && self.modified_time == other.modified_time
            && self.establish_time == other.establish_time
            && self.law_code == other.law_code
    }
}

#[derive(Clone, Debug)]
pub struct FullRecord {
    pub meta: Meta,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct SplitRecord {
    pub meta: Meta,
    pub chapter: String,
    pub section: String,
    pub article: String,
    pub paragraph: String,
    pub text: String,
    pub in_document_id: String,
}

#[derive(Clone, Debug)]
pub struct FullOcc {
    pub line_no: u64,
    pub meta: Meta,
    pub clean_raw: String,
    pub raw_len: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Review,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    pub code: String,
    pub category: Option<String>,
    pub archive: Option<String>,
    pub law_code: Option<String>,
    pub title: Option<String>,
    pub article: Option<String>,
    pub paragraph: Option<String>,
    pub line_no: Option<u64>,
    pub message: String,
    pub details: Value,
}

impl Finding {
    pub fn error(code: &str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            code: code.to_string(),
            category: None,
            archive: None,
            law_code: None,
            title: None,
            article: None,
            paragraph: None,
            line_no: None,
            message: message.into(),
            details: Value::Null,
        }
    }

    pub fn review(code: &str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Review,
            ..Self::error(code, message)
        }
    }

    pub fn with_category(mut self, category: &str, archive: &str) -> Self {
        self.category = Some(category.to_string());
        self.archive = Some(archive.to_string());
        self
    }

    pub fn with_law(mut self, law_code: &str, title: &str) -> Self {
        self.law_code = Some(law_code.to_string());
        self.title = Some(title.to_string());
        self
    }

    pub fn with_article(mut self, article: &str, paragraph: &str) -> Self {
        self.article = Some(article.to_string());
        self.paragraph = Some(paragraph.to_string());
        self
    }

    pub fn with_line(mut self, line_no: u64) -> Self {
        self.line_no = Some(line_no);
        self
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = details;
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputInfo {
    pub category: String,
    pub path: String,
    pub bytes: u64,
    pub mtime_unix: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveStats {
    pub category: String,
    pub archive: String,
    pub full_rows: u64,
    pub split_rows: u64,
    pub valid_full_rows: u64,
    pub valid_split_rows: u64,
    pub unique_full_codes: usize,
    pub unique_split_codes: usize,
    pub full_duplicate_groups: usize,
    pub split_duplicate_groups: usize,
    pub ws_equal: u64,
    pub punct_equal: u64,
    pub text_mismatch: u64,
    pub split_groups: u64,
    pub split_only_groups: u64,
    pub missing_split_occurrences: u64,
    pub clauses_scanned: u64,
    pub sentences_scanned: u64,
    pub enumeration_frames: u64,
    pub case_frames: u64,
    pub self_contained_units: u64,
    pub incomplete_context_units: u64,
    pub status_distribution: BTreeMap<String, u64>,
    pub missing_fields: BTreeMap<String, u64>,
    pub date_format_warnings: BTreeMap<String, u64>,
    pub date_chronology: BTreeMap<String, u64>,
    pub invalid_dates: u64,
}

impl ArchiveStats {
    pub fn new(category: &str, archive: &str) -> Self {
        Self {
            category: category.to_string(),
            archive: archive.to_string(),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub archives: usize,
    pub full_rows: u64,
    pub split_rows: u64,
    pub valid_full_rows: u64,
    pub valid_split_rows: u64,
    pub unique_full_codes_sum: usize,
    pub unique_split_codes_sum: usize,
    pub full_duplicate_groups: usize,
    pub split_duplicate_groups: usize,
    pub ws_equal: u64,
    pub punct_equal: u64,
    pub text_mismatch: u64,
    pub split_groups: u64,
    pub split_only_groups: u64,
    pub missing_split_occurrences: u64,
    pub clauses_scanned: u64,
    pub sentences_scanned: u64,
    pub enumeration_frames: u64,
    pub case_frames: u64,
    pub self_contained_units: u64,
    pub incomplete_context_units: u64,
    pub status_distribution: BTreeMap<String, u64>,
    pub missing_fields: BTreeMap<String, u64>,
    pub date_format_warnings: BTreeMap<String, u64>,
    pub date_chronology: BTreeMap<String, u64>,
    pub invalid_dates: u64,
}

impl Totals {
    pub fn add(&mut self, s: &ArchiveStats) {
        self.archives += 1;
        self.full_rows += s.full_rows;
        self.split_rows += s.split_rows;
        self.valid_full_rows += s.valid_full_rows;
        self.valid_split_rows += s.valid_split_rows;
        self.unique_full_codes_sum += s.unique_full_codes;
        self.unique_split_codes_sum += s.unique_split_codes;
        self.full_duplicate_groups += s.full_duplicate_groups;
        self.split_duplicate_groups += s.split_duplicate_groups;
        self.ws_equal += s.ws_equal;
        self.punct_equal += s.punct_equal;
        self.text_mismatch += s.text_mismatch;
        self.split_groups += s.split_groups;
        self.split_only_groups += s.split_only_groups;
        self.missing_split_occurrences += s.missing_split_occurrences;
        self.clauses_scanned += s.clauses_scanned;
        self.sentences_scanned += s.sentences_scanned;
        self.enumeration_frames += s.enumeration_frames;
        self.case_frames += s.case_frames;
        self.self_contained_units += s.self_contained_units;
        self.incomplete_context_units += s.incomplete_context_units;
        merge_counts(&mut self.status_distribution, &s.status_distribution);
        merge_counts(&mut self.missing_fields, &s.missing_fields);
        merge_counts(&mut self.date_format_warnings, &s.date_format_warnings);
        merge_counts(&mut self.date_chronology, &s.date_chronology);
        self.invalid_dates += s.invalid_dates;
    }
}

fn merge_counts(dst: &mut BTreeMap<String, u64>, src: &BTreeMap<String, u64>) {
    for (k, v) in src {
        *dst.entry(k.clone()).or_insert(0) += *v;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Occ {
    pub category: String,
    pub archive: String,
    pub law_code: String,
    pub title: String,
    pub article: String,
    pub paragraph: String,
    pub in_document_id: String,
    pub status: String,
    pub line_no: u64,
    pub sentence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    pub id: usize,
    pub conflict_kind: String,
    pub same_document: bool,
    pub rest_key: String,
    pub left: Occ,
    pub right: Occ,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuppressedCandidate {
    pub id: usize,
    pub reason_code: String,
    pub legacy_rest_key: String,
    pub same_document: bool,
    pub same_article: bool,
    pub left_formal_key: Option<String>,
    pub right_formal_key: Option<String>,
    pub left: Occ,
    pub right: Occ,
    pub left_context: String,
    pub right_context: String,
    pub explanation: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuleSource {
    #[serde(rename = "lawCode")]
    pub law_code: String,
    pub title: String,
    pub article: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub source: RuleSource,
    pub scope: String,
    pub subject: String,
    pub action: String,
    pub object: String,
    pub condition: String,
    pub deontic: String,
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RulePack {
    pub version: Option<u32>,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleConflict {
    pub conflict_kind: String,
    pub canonical_key: String,
    pub overlap_start: Option<String>,
    pub overlap_end: Option<String>,
    pub left: Rule,
    pub right: Rule,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RigorReport {
    pub status: String,
    pub hard_error_count: usize,
    pub warning_count: usize,
    pub review_count: usize,
    pub duplicate_key_groups: usize,
    pub code_counts: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictReport {
    pub status: String,
    pub verified_conflicts: usize,
    pub candidate_groups: usize,
    pub rules_supplied: bool,
    pub suppressed_groups: usize,
    pub suppressed_reasons: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub version: String,
    pub rust_version: String,
    pub seven_zip: String,
    pub command: String,
    pub generated_at_unix: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    pub by_archive: Vec<ArchiveStats>,
    pub totals: Totals,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub schema_version: String,
    pub algorithm_version: String,
    pub tool: ToolInfo,
    pub inputs: Vec<InputInfo>,
    pub rigor: RigorReport,
    pub conflict: ConflictReport,
    pub statistics: Statistics,
    pub findings: Vec<Finding>,
    pub candidates: Vec<Candidate>,
    pub suppressed_candidates: Vec<SuppressedCandidate>,
    pub rule_conflicts: Vec<RuleConflict>,
    pub blockers: Vec<String>,
    pub exit_code: i32,
}
