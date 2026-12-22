use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::kernel::{prove_conflict, rule_bounds, ConflictRejection, NormFacts};
use crate::model::{Rule, RuleConflict, RuleSource};
use crate::normalize::Deontic;

pub const LEXLANG_NAME: &str = "LexLean";
pub const LEXLANG_VERSION: &str = "0.1.0";

#[derive(Clone, Debug, Serialize)]
pub struct LexDiagnostic {
    pub stage: String,
    pub line: usize,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LexConflict {
    pub kind: String,
    pub left: String,
    pub right: String,
    pub canonical_key: String,
    pub overlap_start: Option<String>,
    pub overlap_end: Option<String>,
    pub proof: String,
    pub explicit_theorem: Option<String>,
    pub message: String,
    #[serde(skip)]
    pub left_rule: Rule,
    #[serde(skip)]
    pub right_rule: Rule,
}

#[derive(Clone, Debug, Serialize)]
pub struct LexResult {
    pub language: String,
    pub version: String,
    pub source: String,
    pub status: String,
    pub norms: usize,
    pub explicit_theorems_checked: usize,
    pub auto_proofs_checked: usize,
    pub conflicts: Vec<LexConflict>,
    pub diagnostics: Vec<LexDiagnostic>,
}

impl LexResult {
    pub fn exit_code(&self) -> i32 {
        if self.status == "INVALID" {
            2
        } else if !self.conflicts.is_empty() {
            1
        } else {
            0
        }
    }

    pub fn to_rule_conflicts(&self) -> Vec<RuleConflict> {
        self.conflicts
            .iter()
            .enumerate()
            .map(|(i, c)| RuleConflict {
                conflict_kind: format!("lexlean_{}", c.kind),
                canonical_key: c.canonical_key.clone(),
                overlap_start: c.overlap_start.clone(),
                overlap_end: c.overlap_end.clone(),
                left: c.left_rule.clone(),
                right: c.right_rule.clone(),
                message: format!(
                    "LexLean 内核已检查证明项 {}：规范 {} 与 {} 的规范键相同、义务极性相反且有效期重叠[{}]",
                    c.proof, c.left, c.right, i + 1
                ),
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
struct RawNorm {
    name: String,
    line: usize,
    fields: HashMap<String, (usize, String)>,
}

#[derive(Clone, Debug)]
struct RawTheorem {
    name: String,
    line: usize,
    claimed_left: String,
    claimed_right: String,
    tactic: String,
    proof_left: String,
    proof_right: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofTerm {
    DeonticConflict { left: String, right: String },
}

/// Use the shared trusted kernel definition.
pub use crate::kernel::KernelConflict;

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '\'')
}

fn strip_comments(src: &str) -> (String, Vec<LexDiagnostic>) {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut in_block = false;
    let mut in_string = false;
    let mut escape = false;
    let mut block_start_line = 0usize;
    let mut diags = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if in_block {
            if c == '-' && next == Some('/') {
                in_block = false;
                i += 2;
                continue;
            }
            if c == '\n' {
                out.push('\n');
                line += 1;
            }
            i += 1;
            continue;
        }
        if in_string {
            out.push(c);
            if c == '\n' {
                diags.push(LexDiagnostic {
                    stage: "parse".to_string(),
                    line,
                    message: "unterminated string literal".to_string(),
                });
                return (out, diags);
            }
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '-' && next == Some('-') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && next == Some('-') {
            in_block = true;
            block_start_line = line;
            i += 2;
            continue;
        }
        if c == '\n' {
            line += 1;
        }
        out.push(c);
        i += 1;
    }
    if in_block {
        diags.push(LexDiagnostic {
            stage: "parse".to_string(),
            line: block_start_line,
            message: "unterminated block comment".to_string(),
        });
    }
    (out, diags)
}

fn parse_string_literal(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if !(t.starts_with('"') && t.ends_with('"')) || t.len() < 2 {
        return Err(format!("expected double-quoted string literal, got: {raw}"));
    }
    serde_json::from_str::<String>(t).map_err(|e| format!("invalid string literal {t}: {e}"))
}

fn parse_bound(raw: &str, which: &str) -> Result<Option<String>, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(format!("empty {which} bound"));
    }
    if matches!(t, "-∞" | "+∞" | "∞" | "*") {
        return Ok(None);
    }
    match crate::schema::parse_date(t) {
        Ok(Some(_)) => Ok(Some(t.to_string())),
        Ok(None) => Err(format!("empty {which} bound")),
        Err(e) => Err(format!("invalid {which} date '{t}': {e}")),
    }
}

fn parse_valid(
    raw: &str,
    line: usize,
    diags: &mut Vec<LexDiagnostic>,
) -> Option<(Option<String>, Option<String>)> {
    let t = raw.trim();
    if !(t.starts_with('[') && t.ends_with(')')) {
        diags.push(LexDiagnostic {
            stage: "parse".to_string(),
            line,
            message: format!("valid must use half-open interval [start, end), got: {raw}"),
        });
        return None;
    }
    let inner = &t[1..t.len() - 1];
    let Some((a, b)) = inner.split_once(',') else {
        diags.push(LexDiagnostic {
            stage: "parse".to_string(),
            line,
            message: format!("valid interval needs two bounds separated by comma: {raw}"),
        });
        return None;
    };
    let start = match parse_bound(a, "start") {
        Ok(v) => v,
        Err(e) => {
            diags.push(LexDiagnostic {
                stage: "parse".to_string(),
                line,
                message: e,
            });
            return None;
        }
    };
    let end = match parse_bound(b, "end") {
        Ok(v) => v,
        Err(e) => {
            diags.push(LexDiagnostic {
                stage: "parse".to_string(),
                line,
                message: e,
            });
            return None;
        }
    };
    Some((start, end))
}

fn parse_source(
    src: &str,
) -> (
    Vec<RawNorm>,
    Vec<RawTheorem>,
    Vec<String>,
    Vec<LexDiagnostic>,
) {
    let (clean, mut diags) = strip_comments(src);
    let lines: Vec<(usize, &str)> = clean
        .split('\n')
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim_end_matches('\r')))
        .collect();
    let mut norms: Vec<RawNorm> = Vec::new();
    let mut theorems: Vec<RawTheorem> = Vec::new();
    let mut checks: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let (line_no, raw_line) = lines[i];
        let t = raw_line.trim();
        if t.is_empty() {
            i += 1;
            continue;
        }
        if raw_line.starts_with(' ') || raw_line.starts_with('\t') {
            diags.push(LexDiagnostic {
                stage: "parse".to_string(),
                line: line_no,
                message: format!("unexpected indented line outside a declaration: {t}"),
            });
            i += 1;
            continue;
        }
        if t == "#audit" {
            i += 1;
            continue;
        }
        if let Some(rest) = t.strip_prefix("#check ") {
            checks.push(rest.trim().to_string());
            i += 1;
            continue;
        }
        if let Some(rest) = t.strip_prefix("norm ") {
            let toks: Vec<&str> = rest.split_whitespace().collect();
            if toks.len() != 2 || toks[1] != "where" || !is_ident(toks[0]) {
                diags.push(LexDiagnostic {
                    stage: "parse".to_string(),
                    line: line_no,
                    message: "expected 'norm <name> where'".to_string(),
                });
                i += 1;
                continue;
            }
            let name = toks[0].to_string();
            let header_line = line_no;
            let mut fields: HashMap<String, (usize, String)> = HashMap::new();
            i += 1;
            while i < lines.len() {
                let (fl, fl_raw) = lines[i];
                if fl_raw.trim().is_empty() {
                    i += 1;
                    continue;
                }
                if !(fl_raw.starts_with(' ') || fl_raw.starts_with('\t')) {
                    break;
                }
                let body = fl_raw.trim();
                let Some((k, v)) = body.split_once(":=") else {
                    diags.push(LexDiagnostic {
                        stage: "parse".to_string(),
                        line: fl,
                        message: format!("expected '<field> := <value>', got: {body}"),
                    });
                    i += 1;
                    continue;
                };
                let key = k.trim().to_string();
                match fields.entry(key.clone()) {
                    std::collections::hash_map::Entry::Occupied(_) => {
                        diags.push(LexDiagnostic {
                            stage: "parse".to_string(),
                            line: fl,
                            message: format!("duplicate field '{key}' in norm {name}"),
                        });
                    }
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert((fl, v.trim().to_string()));
                    }
                }
                i += 1;
            }
            norms.push(RawNorm {
                name,
                line: header_line,
                fields,
            });
            continue;
        }
        if let Some(rest) = t.strip_prefix("theorem ") {
            let toks: Vec<&str> = rest.split_whitespace().collect();
            // theorem <name> : Conflict <a> <b> := by <tactic> <c> <d>
            if toks.len() != 10
                || toks[1] != ":"
                || toks[2] != "Conflict"
                || toks[5] != ":="
                || toks[6] != "by"
            {
                diags.push(LexDiagnostic { stage: "parse".to_string(), line: line_no, message: "expected 'theorem <name> : Conflict <r1> <r2> := by deontic_conflict <r1> <r2>'".to_string() });
                i += 1;
                continue;
            }
            if !is_ident(toks[0]) {
                diags.push(LexDiagnostic {
                    stage: "parse".to_string(),
                    line: line_no,
                    message: format!("invalid theorem name '{}'", toks[0]),
                });
                i += 1;
                continue;
            }
            theorems.push(RawTheorem {
                name: toks[0].to_string(),
                line: line_no,
                claimed_left: toks[3].to_string(),
                claimed_right: toks[4].to_string(),
                tactic: toks[7].to_string(),
                proof_left: toks[8].to_string(),
                proof_right: toks[9].to_string(),
            });
            i += 1;
            continue;
        }
        diags.push(LexDiagnostic {
            stage: "parse".to_string(),
            line: line_no,
            message: format!("unknown declaration or directive: {t}"),
        });
        i += 1;
    }
    (norms, theorems, checks, diags)
}

fn build_rule(raw: &RawNorm, diags: &mut Vec<LexDiagnostic>) -> Option<Rule> {
    const REQUIRED: [&str; 10] = [
        "lawCode",
        "title",
        "article",
        "scope",
        "subject",
        "action",
        "object",
        "condition",
        "deontic",
        "valid",
    ];
    let mut ok = true;
    for req in REQUIRED {
        if !raw.fields.contains_key(req) {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: raw.line,
                message: format!("norm {}: missing required field '{}'", raw.name, req),
            });
            ok = false;
        }
    }
    for key in raw.fields.keys() {
        if !REQUIRED.contains(&key.as_str()) {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: raw.fields[key].0,
                message: format!("norm {}: unknown field '{}'", raw.name, key),
            });
            ok = false;
        }
    }
    if !ok {
        return None;
    }
    let get_str = |field: &str, diags: &mut Vec<LexDiagnostic>| -> Option<String> {
        let (ln, val) = &raw.fields[field];
        match parse_string_literal(val) {
            Ok(s) => Some(s),
            Err(e) => {
                diags.push(LexDiagnostic {
                    stage: "elaborate".to_string(),
                    line: *ln,
                    message: format!("norm {} field {}: {e}", raw.name, field),
                });
                None
            }
        }
    };
    let law_code = get_str("lawCode", diags);
    let title = get_str("title", diags);
    let article = get_str("article", diags);
    let scope = get_str("scope", diags);
    let subject = get_str("subject", diags);
    let action = get_str("action", diags);
    let object = get_str("object", diags);
    let condition = get_str("condition", diags);
    let (d_line, d_raw) = &raw.fields["deontic"];
    let deontic_str = d_raw.trim();
    let deontic = match Deontic::parse(deontic_str) {
        Some(d) => Some(d),
        None => {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: *d_line,
                message: format!(
                    "norm {}: invalid deontic '{}' (expected required|forbidden|permitted|exempt)",
                    raw.name, deontic_str
                ),
            });
            None
        }
    };
    let (v_line, v_raw) = &raw.fields["valid"];
    let valid = parse_valid(v_raw, *v_line, diags);
    let (
        Some(law_code),
        Some(title),
        Some(article),
        Some(scope),
        Some(subject),
        Some(action),
        Some(object),
        Some(condition),
        Some(_deontic),
        Some((valid_from, valid_to)),
    ) = (
        law_code, title, article, scope, subject, action, object, condition, deontic, valid,
    )
    else {
        return None;
    };
    for (fname, val) in [
        ("lawCode", &law_code),
        ("title", &title),
        ("article", &article),
        ("scope", &scope),
        ("subject", &subject),
        ("action", &action),
    ] {
        if val.trim().is_empty() {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: raw.line,
                message: format!("norm {}: field '{}' must not be empty", raw.name, fname),
            });
            ok = false;
        }
    }
    if !ok {
        return None;
    }
    let rule = Rule {
        id: raw.name.clone(),
        source: RuleSource {
            law_code,
            title,
            article,
        },
        scope,
        subject,
        action,
        object,
        condition,
        deontic: deontic_str.to_string(),
        valid_from,
        valid_to,
    };
    match rule_bounds(&rule) {
        Ok(b) => {
            if b.start > b.end {
                diags.push(LexDiagnostic {
                    stage: "elaborate".to_string(),
                    line: raw.line,
                    message: format!("norm {}: valid interval start is after end", raw.name),
                });
                return None;
            }
            Some(rule)
        }
        Err(e) => {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: raw.line,
                message: format!("norm {}: {e}", raw.name),
            });
            None
        }
    }
}

fn kernel_check_conflict(
    env: &HashMap<String, Rule>,
    left: &str,
    right: &str,
) -> Result<KernelConflict, String> {
    let ra = env
        .get(left)
        .ok_or_else(|| format!("unknown norm '{left}'"))?;
    let rb = env
        .get(right)
        .ok_or_else(|| format!("unknown norm '{right}'"))?;
    let fa = NormFacts::from_rule(ra).map_err(|e| format!("norm '{left}': {e}"))?;
    let fb = NormFacts::from_rule(rb).map_err(|e| format!("norm '{right}': {e}"))?;
    prove_conflict(&fa, &fb).map_err(|rejection| match rejection {
        ConflictRejection::KeyMismatch => {
            format!("norm '{left}' and norm '{right}' do not have the same canonical normative key")
        }
        ConflictRejection::IncompatibleDeontic { left, right } => format!(
            "deontics {} and {} are not a conflict pair",
            left.as_str(),
            right.as_str()
        ),
        ConflictRejection::DisjointIntervals => format!(
            "validity intervals of '{left}' and '{right}' do not overlap (half-open [start, end))"
        ),
    })
}

/// The trusted kernel: checks that a proof term proves the claimed proposition Conflict(left, right).
pub fn kernel_check_proof(
    env: &HashMap<String, Rule>,
    claimed: (&str, &str),
    term: &ProofTerm,
) -> Result<KernelConflict, String> {
    match term {
        ProofTerm::DeonticConflict { left, right } => {
            if left.as_str() != claimed.0 || right.as_str() != claimed.1 {
                return Err(format!(
                    "proof term concludes Conflict({left}, {right}) but claimed type is Conflict({}, {})",
                    claimed.0, claimed.1
                ));
            }
            kernel_check_conflict(env, left, right)
        }
    }
}

pub fn check_source(src: &str, source_name: &str) -> LexResult {
    let (raw_norms, raw_theorems, checks, mut diags) = parse_source(src);
    let mut env: HashMap<String, Rule> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut names: HashSet<String> = HashSet::new();

    for raw in &raw_norms {
        if !names.insert(raw.name.clone()) {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: raw.line,
                message: format!("duplicate declaration name '{}'", raw.name),
            });
            continue;
        }
        if let Some(rule) = build_rule(raw, &mut diags) {
            env.insert(raw.name.clone(), rule);
            order.push(raw.name.clone());
        }
    }

    let mut theorem_names: HashSet<String> = HashSet::new();
    for th in &raw_theorems {
        if !is_ident(&th.name) {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: th.line,
                message: format!("invalid theorem name '{}'", th.name),
            });
            continue;
        }
        if names.contains(&th.name) || !theorem_names.insert(th.name.clone()) {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: th.line,
                message: format!("duplicate theorem name '{}'", th.name),
            });
        }
    }
    for c in &checks {
        if !names.contains(c) && !theorem_names.contains(c) {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: 0,
                message: format!("#check: unknown name '{}'", c),
            });
        }
    }

    let mut conflicts: Vec<LexConflict> = Vec::new();
    let mut seen_pairs: HashMap<(String, String), usize> = HashMap::new();
    let mut explicit_checked = 0usize;
    for th in &raw_theorems {
        explicit_checked += 1;
        if th.tactic != "deontic_conflict" {
            diags.push(LexDiagnostic {
                stage: "elaborate".to_string(),
                line: th.line,
                message: format!("theorem {}: unknown proof tactic '{}'", th.name, th.tactic),
            });
            continue;
        }
        let term = ProofTerm::DeonticConflict {
            left: th.proof_left.clone(),
            right: th.proof_right.clone(),
        };
        match kernel_check_proof(&env, (&th.claimed_left, &th.claimed_right), &term) {
            Ok(kc) => {
                let pair = if th.proof_left <= th.proof_right {
                    (th.proof_left.clone(), th.proof_right.clone())
                } else {
                    (th.proof_right.clone(), th.proof_left.clone())
                };
                if let Some(&idx) = seen_pairs.get(&pair) {
                    conflicts[idx].proof = format!(
                        "{} ; theorem {} (kernel checked)",
                        conflicts[idx].proof.trim_end_matches(" (kernel checked)"),
                        th.name
                    );
                    if conflicts[idx].explicit_theorem.is_none() {
                        conflicts[idx].explicit_theorem = Some(th.name.clone());
                    }
                } else {
                    let left_rule = env
                        .get(&th.claimed_left)
                        .cloned()
                        .expect("kernel checked norm exists");
                    let right_rule = env
                        .get(&th.claimed_right)
                        .cloned()
                        .expect("kernel checked norm exists");
                    let message = format!(
                        "LexLean 内核已证实：norm {} ({}) 与 norm {} ({}) 规范键相同、义务极性相反且有效期重叠",
                        th.claimed_left, left_rule.deontic, th.claimed_right, right_rule.deontic
                    );
                    seen_pairs.insert(pair, conflicts.len());
                    conflicts.push(LexConflict {
                        kind: kc.kind,
                        left: th.claimed_left.clone(),
                        right: th.claimed_right.clone(),
                        canonical_key: kc.canonical_key,
                        overlap_start: kc.overlap_start,
                        overlap_end: kc.overlap_end,
                        proof: format!(
                            "theorem {} := by deontic_conflict {} {} (kernel checked)",
                            th.name, th.proof_left, th.proof_right
                        ),
                        explicit_theorem: Some(th.name.clone()),
                        message,
                        left_rule,
                        right_rule,
                    });
                }
            }
            Err(e) => diags.push(LexDiagnostic {
                stage: "kernel".to_string(),
                line: th.line,
                message: format!("theorem {} rejected by kernel: {e}", th.name),
            }),
        }
    }

    let mut auto_proofs_checked = 0usize;
    for i in 0..order.len() {
        for j in (i + 1)..order.len() {
            let left = &order[i];
            let right = &order[j];
            let term = ProofTerm::DeonticConflict {
                left: left.clone(),
                right: right.clone(),
            };
            if let Ok(kc) = kernel_check_proof(&env, (left, right), &term) {
                let pair = if left <= right {
                    (left.clone(), right.clone())
                } else {
                    (right.clone(), left.clone())
                };
                if seen_pairs.contains_key(&pair) {
                    continue;
                }
                auto_proofs_checked += 1;
                let left_rule = env.get(left).expect("norm exists").clone();
                let right_rule = env.get(right).expect("norm exists").clone();
                let message = format!(
                    "LexLean 自动证明并经内核检查：norm {} ({}) 与 norm {} ({}) 规范键相同、义务极性相反且有效期重叠",
                    left, left_rule.deontic, right, right_rule.deontic
                );
                seen_pairs.insert(pair, conflicts.len());
                conflicts.push(LexConflict {
                    kind: kc.kind,
                    left: left.clone(),
                    right: right.clone(),
                    canonical_key: kc.canonical_key,
                    overlap_start: kc.overlap_start,
                    overlap_end: kc.overlap_end,
                    proof: format!("deontic_conflict {left} {right} (kernel checked)"),
                    explicit_theorem: None,
                    message,
                    left_rule,
                    right_rule,
                });
            }
        }
    }

    let status = if !diags.is_empty() {
        "INVALID".to_string()
    } else if !conflicts.is_empty() {
        "VERIFIED_CONFLICT".to_string()
    } else {
        "NONE_VERIFIED".to_string()
    };
    LexResult {
        language: LEXLANG_NAME.to_string(),
        version: LEXLANG_VERSION.to_string(),
        source: source_name.to_string(),
        status,
        norms: env.len(),
        explicit_theorems_checked: explicit_checked,
        auto_proofs_checked,
        conflicts,
        diagnostics: diags,
    }
}

pub fn check_file(path: &Path) -> Result<LexResult, String> {
    let src = fs::read_to_string(path)
        .map_err(|e| format!("cannot read LexLean file {}: {e}", path.display()))?;
    Ok(check_source(&src, &path.display().to_string()))
}

fn usage() -> &'static str {
    "USAGE: lawslean lex check <spec.lex> [--json-out <result.json>]\n\nLexLean 0.1 syntax:\n  norm R1 where\n    lawCode := \"...\"\n    title := \"...\"\n    article := \"...\"\n    scope := \"...\"\n    subject := \"...\"\n    action := \"...\"\n    object := \"...\"\n    condition := \"...\"\n    deontic := required|forbidden|permitted|exempt\n    valid := [YYYY-MM-DD, YYYY-MM-DD)   -- use infinity sign or * for an open bound\n  theorem T : Conflict R1 R2 := by deontic_conflict R1 R2\n  #check R1\n  #audit\n"
}

pub fn run_lex_cli(args: &[String]) -> i32 {
    if args.is_empty() || args[0] != "check" {
        eprint!("{}", usage());
        return 2;
    }
    let mut path: Option<String> = None;
    let mut json_out: Option<String> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json-out" => {
                if i + 1 >= args.len() {
                    eprintln!("E_ARGS missing value for --json-out");
                    return 2;
                }
                json_out = Some(args[i + 1].clone());
                i += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("E_ARGS unknown lex option '{other}'");
                return 2;
            }
            other => {
                if path.is_some() {
                    eprintln!("E_ARGS unexpected positional argument '{other}'");
                    return 2;
                }
                path = Some(other.to_string());
                i += 1;
            }
        }
    }
    let Some(path) = path else {
        eprint!("{}", usage());
        return 2;
    };
    let result = match check_file(Path::new(&path)) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("E_LEX {e}");
            return 2;
        }
    };
    if let Some(out) = json_out {
        match serde_json::to_string_pretty(&result) {
            Ok(text) => {
                if let Some(parent) = Path::new(&out).parent() {
                    if !parent.as_os_str().is_empty() {
                        if let Err(e) = fs::create_dir_all(parent) {
                            eprintln!("E_IO cannot create {}: {e}", parent.display());
                            return 2;
                        }
                    }
                }
                if let Err(e) = fs::write(&out, text) {
                    eprintln!("E_IO cannot write {}: {e}", out);
                    return 2;
                }
            }
            Err(e) => {
                eprintln!("E_IO cannot serialize lex result: {e}");
                return 2;
            }
        }
    }
    println!(
        "LexLean {} | status={} | norms={} | explicit_theorems_checked={} | auto_proofs_checked={} | conflicts={} | diagnostics={}",
        result.version, result.status, result.norms, result.explicit_theorems_checked, result.auto_proofs_checked, result.conflicts.len(), result.diagnostics.len()
    );
    for c in &result.conflicts {
        println!(
            "[VERIFIED_CONFLICT] {} vs {} | {} | overlap {} .. {} | proof: {}",
            c.left,
            c.right,
            c.kind,
            c.overlap_start.as_deref().unwrap_or("-inf"),
            c.overlap_end.as_deref().unwrap_or("+inf"),
            c.proof
        );
    }
    for d in &result.diagnostics {
        println!("[{}] line {}: {}", d.stage, d.line, d.message);
    }
    result.exit_code()
}
#[cfg(test)]
mod tests {
    use super::*;

    fn norm(name: &str, article: &str, condition: &str, deontic: &str, valid: &str) -> String {
        format!(
            "norm {name} where\n  lawCode := \"DEMO-{name}\"\n  title := \"示例法\"\n  article := \"{article}\"\n  scope := \"全国\"\n  subject := \"用人单位\"\n  action := \"保存\"\n  object := \"工资台账\"\n  condition := \"{condition}\"\n  deontic := {deontic}\n  valid := {valid}\n"
        )
    }

    #[test]
    fn explicit_proof_and_auto_audit_verify_conflict() {
        let src = format!(
            "-- kernel test\n{}\n{}\ntheorem R1_forbids_R2 : Conflict R1 R2 := by deontic_conflict R1 R2\n#check R1\n#audit\n",
            norm("R1", "第一条", "劳动关系存续", "required", "[2024-01-01, 2024-12-31)"),
            norm("R2", "第二条", "劳动关系存续", "forbidden", "[2024-06-01, ∞)")
        );
        let res = check_source(&src, "memory.lex");
        assert_eq!(
            res.status, "VERIFIED_CONFLICT",
            "diagnostics: {:?}",
            res.diagnostics
        );
        assert_eq!(res.norms, 2);
        assert_eq!(res.conflicts.len(), 1);
        assert_eq!(res.explicit_theorems_checked, 1);
        assert_eq!(
            res.auto_proofs_checked, 0,
            "auto discovery must not duplicate an explicit proof"
        );
        assert_eq!(res.conflicts[0].kind, "required_vs_forbidden");
        assert_eq!(
            res.conflicts[0].overlap_start.as_deref(),
            Some("2024-06-01")
        );
        assert_eq!(res.conflicts[0].overlap_end.as_deref(), Some("2024-12-31"));
        assert!(res.conflicts[0].proof.contains("R1_forbids_R2"));
        assert_eq!(res.exit_code(), 1);
        assert_eq!(res.to_rule_conflicts().len(), 1);
    }

    #[test]
    fn auto_discovery_produces_kernel_checked_proof() {
        let src = format!(
            "{}\n{}",
            norm(
                "A",
                "第一条",
                "情形甲",
                "permitted",
                "[2024-01-01, 2025-01-01)"
            ),
            norm(
                "B",
                "第二条",
                "情形甲",
                "forbidden",
                "[2024-03-01, 2024-04-01)"
            )
        );
        let res = check_source(&src, "auto.lex");
        assert_eq!(
            res.status, "VERIFIED_CONFLICT",
            "diagnostics: {:?}",
            res.diagnostics
        );
        assert_eq!(res.conflicts.len(), 1);
        assert_eq!(res.auto_proofs_checked, 1);
        assert_eq!(res.conflicts[0].kind, "permitted_vs_forbidden");
        assert!(res.conflicts[0].explicit_theorem.is_none());
        assert!(res.conflicts[0].proof.contains("deontic_conflict A B"));
    }

    #[test]
    fn different_condition_or_disjoint_interval_is_consistent() {
        let src = format!(
            "{}\n{}\n{}",
            norm(
                "A",
                "第一条",
                "情形甲",
                "required",
                "[2024-01-01, 2024-06-01)"
            ),
            norm(
                "B",
                "第二条",
                "情形甲",
                "forbidden",
                "[2024-06-01, 2024-12-31)"
            ),
            norm(
                "C",
                "第三条",
                "情形乙",
                "forbidden",
                "[2024-01-01, 2024-12-31)"
            )
        );
        let res = check_source(&src, "consistent.lex");
        assert_eq!(
            res.status, "NONE_VERIFIED",
            "diagnostics: {:?}",
            res.diagnostics
        );
        assert_eq!(res.conflicts.len(), 0);
        assert_eq!(res.exit_code(), 0);
    }

    #[test]
    fn kernel_rejects_false_conflict_theorem() {
        let src = format!(
            "{}\n{}\ntheorem bogus : Conflict A B := by deontic_conflict A B\n",
            norm(
                "A",
                "第一条",
                "情形甲",
                "required",
                "[2024-01-01, 2024-06-01)"
            ),
            norm(
                "B",
                "第二条",
                "情形甲",
                "forbidden",
                "[2024-06-01, 2024-12-31)"
            )
        );
        let res = check_source(&src, "bogus.lex");
        assert_eq!(res.status, "INVALID");
        assert_eq!(res.exit_code(), 2);
        assert!(res
            .diagnostics
            .iter()
            .any(|d| d.stage == "kernel" && d.message.contains("do not overlap")));
    }

    #[test]
    fn proof_conclusion_must_match_claimed_type() {
        let src = format!(
            "{}\n{}\ntheorem wrong : Conflict A B := by deontic_conflict B A\n",
            norm(
                "A",
                "第一条",
                "情形甲",
                "required",
                "[2024-01-01, 2025-01-01)"
            ),
            norm(
                "B",
                "第二条",
                "情形甲",
                "forbidden",
                "[2024-01-01, 2025-01-01)"
            )
        );
        let res = check_source(&src, "wrong.lex");
        assert_eq!(res.status, "INVALID");
        assert!(res
            .diagnostics
            .iter()
            .any(|d| d.stage == "kernel" && d.message.contains("concludes")));
    }

    #[test]
    fn comments_strings_and_syntax_errors() {
        let src = format!(
            "/- block comment\nspanning lines -/\n{}\n{}",
            norm("A", "第一条", "情形甲", "required", "[2024-01-01, ∞)")
                .replace("示例法", "含 -- 的示例法"),
            norm("B", "第二条", "情形甲", "forbidden", "[2024-01-01, ∞)")
        );
        let ok = check_source(&src, "comments.lex");
        assert_eq!(
            ok.status, "VERIFIED_CONFLICT",
            "diagnostics: {:?}",
            ok.diagnostics
        );
        assert_eq!(ok.conflicts[0].left_rule.source.title, "含 -- 的示例法");

        let bad = "norm X where\n  deontic := sometimes\n";
        let res = check_source(bad, "bad.lex");
        assert_eq!(res.status, "INVALID");
        assert!(res.diagnostics.iter().any(|d| d.stage == "elaborate"));

        let unterminated = "/- never closed\nnorm A where\n";
        let res = check_source(unterminated, "bad2.lex");
        assert_eq!(res.status, "INVALID");
        assert!(res
            .diagnostics
            .iter()
            .any(|d| d.message.contains("unterminated block comment")));
    }

    #[test]
    fn required_vs_exempt_is_verified() {
        let src = format!(
            "{}\n{}",
            norm("A", "第一条", "情形甲", "required", "[2024-01-01, ∞)"),
            norm("B", "第二条", "情形甲", "exempt", "[2024-01-01, ∞)")
        );
        let res = check_source(&src, "exempt.lex");
        assert_eq!(
            res.status, "VERIFIED_CONFLICT",
            "diagnostics: {:?}",
            res.diagnostics
        );
        assert_eq!(res.conflicts[0].kind, "required_vs_exempt");
    }
}
