//! L1 controlled legal DSL: `syntax → macro → elab` producing L2 `LawCore` Norm sets.
//!
//! The surface format is line-oriented:
//!
//! ```text
//! norm REPORT_DUTY where
//!   eid := "art-10"
//!   version := "2024-1"
//!   authority := "国务院"
//!   effectiveFrom := 2024-01-01
//!   effectiveTo := ∞
//!   scope := "全国"
//!   subject := "用人单位"
//!   action := "提交"
//!   object := "年度报告"
//!   condition := "每年三月前"
//!   deontic := required
//!   priorityOver := EXC_A, EXC_B
//!   defeats := EXC_C
//!   interpRef := vague:及时, "vague:合理"
//! ```
//!
//! `--` line comments and `/- ... -/` block comments are stripped before parsing
//! (newlines are preserved so diagnostics keep 1-based line numbers). Parsing and
//! elaboration never panic: every problem becomes a diagnostic and the offending
//! norm is omitted from the resulting `LawCore`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::lawcore::{LawCore, Norm, SourceRef};
use crate::normalize::Deontic;

/// One parse or elaboration problem, anchored at a 1-based source line.
#[derive(Clone, Debug, Serialize)]
pub struct LdslDiagnostic {
    pub stage: String,
    pub line: usize,
    pub message: String,
}

impl LdslDiagnostic {
    fn parse(line: usize, message: impl Into<String>) -> Self {
        Self {
            stage: "parse".to_string(),
            line,
            message: message.into(),
        }
    }

    fn elaborate(line: usize, message: impl Into<String>) -> Self {
        Self {
            stage: "elaborate".to_string(),
            line,
            message: message.into(),
        }
    }
}

/// Result of compiling a DSL source: the elaborated `LawCore` plus all diagnostics.
/// Norms with errors are omitted from `core`; `core.norms` only contains well-formed
/// elaborations.
#[derive(Clone, Debug, Serialize)]
pub struct LdslCompile {
    pub core: LawCore,
    pub diagnostics: Vec<LdslDiagnostic>,
}

struct RawNorm {
    name: String,
    line: usize,
    fields: HashMap<String, (usize, String)>,
}

const KNOWN_FIELDS: [&str; 14] = [
    "eid",
    "version",
    "authority",
    "effectiveFrom",
    "effectiveTo",
    "scope",
    "subject",
    "action",
    "object",
    "condition",
    "deontic",
    "priorityOver",
    "defeats",
    "interpRef",
];

const REQUIRED_FIELDS: [&str; 9] = [
    "eid",
    "version",
    "authority",
    "scope",
    "subject",
    "action",
    "object",
    "condition",
    "deontic",
];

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

/// Strip `--` line comments and `/- ... -/` block comments while preserving
/// newlines (and therefore line numbers) and never touching string literals.
fn strip_comments(src: &str) -> (String, Vec<LdslDiagnostic>) {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut in_block = false;
    let mut in_string = false;
    let mut escape = false;
    let mut block_start_line = 0usize;
    let mut string_start_line = 0usize;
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
                diags.push(LdslDiagnostic::parse(
                    string_start_line,
                    "unterminated string literal",
                ));
                in_string = false;
                escape = false;
                line += 1;
            } else if escape {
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
            string_start_line = line;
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
        diags.push(LdslDiagnostic::parse(
            block_start_line,
            "unterminated block comment",
        ));
    }
    (out, diags)
}

fn parse_string_literal(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.len() < 2 || !t.starts_with('"') || !t.ends_with('"') {
        return Err(format!("expected double-quoted string literal, got: {raw}"));
    }
    serde_json::from_str::<String>(t).map_err(|e| format!("invalid string literal {t}: {e}"))
}

/// Parse an effective bound: `YYYY-MM-DD`, or an infinity marker (`∞`, `*`,
/// `-∞`, `+∞`) / empty value → `None`.
fn parse_effective_bound(raw: &str) -> Result<Option<String>, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let inner = if t.starts_with('"') || t.ends_with('"') {
        parse_string_literal(t)?
    } else {
        t.to_string()
    };
    let v = inner.trim();
    if v.is_empty() || matches!(v, "∞" | "*" | "-∞" | "+∞") {
        return Ok(None);
    }
    match crate::schema::parse_date(v) {
        Ok(Some(check)) => {
            if check.has_time {
                return Err(format!(
                    "invalid effective date '{v}' (expected YYYY-MM-DD, not a date-time)"
                ));
            }
            Ok(Some(v.to_string()))
        }
        Ok(None) => Ok(None),
        Err(e) => Err(format!("invalid effective date '{v}': {e}")),
    }
}

fn parse_list_item(item: &str) -> Result<String, String> {
    if item.starts_with('"') || item.ends_with('"') {
        return parse_string_literal(item);
    }
    if item.chars().any(|c| c.is_whitespace()) {
        return Err(format!(
            "invalid identifier '{}' (quote strings containing whitespace)",
            item
        ));
    }
    Ok(item.to_string())
}

/// Split a comma / `、` separated list; quoted items may contain separators.
fn split_list(raw: &str) -> Result<Vec<String>, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(Vec::new());
    }
    let chars: Vec<char> = t.chars().collect();
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut i = 0usize;
    let mut in_quotes = false;
    let mut escape = false;
    while i < chars.len() {
        let c = chars[i];
        if in_quotes {
            cur.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_quotes = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_quotes = true;
            cur.push(c);
            i += 1;
            continue;
        }
        if c == ',' || c == '、' {
            let item = cur.trim();
            if !item.is_empty() {
                items.push(parse_list_item(item)?);
            }
            cur.clear();
            i += 1;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    if in_quotes {
        return Err(format!("unterminated string literal in list: {raw}"));
    }
    let item = cur.trim();
    if !item.is_empty() {
        items.push(parse_list_item(item)?);
    }
    Ok(items)
}

fn parse_list_field(
    raw: &RawNorm,
    field: &str,
    diags: &mut Vec<LdslDiagnostic>,
) -> Option<Vec<String>> {
    let Some((ln, val)) = raw.fields.get(field) else {
        return Some(Vec::new());
    };
    match split_list(val) {
        Ok(items) => Some(items),
        Err(e) => {
            diags.push(LdslDiagnostic::elaborate(
                *ln,
                format!("norm {} field {}: {e}", raw.name, field),
            ));
            None
        }
    }
}

/// Syntax stage: strip comments, split lines, collect `norm` headers and their
/// indented `field := value` lines. All diagnostics are stage "parse".
fn parse_source(src: &str) -> (Vec<RawNorm>, Vec<LdslDiagnostic>) {
    let (clean, mut diags) = strip_comments(src);
    let lines: Vec<(usize, &str)> = clean
        .split('\n')
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim_end_matches('\r')))
        .collect();
    let mut norms: Vec<RawNorm> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let (line_no, raw_line) = lines[i];
        let t = raw_line.trim();
        if t.is_empty() {
            i += 1;
            continue;
        }
        if raw_line.starts_with(' ') || raw_line.starts_with('\t') {
            diags.push(LdslDiagnostic::parse(
                line_no,
                format!("unexpected indented line outside a norm block: {t}"),
            ));
            i += 1;
            continue;
        }
        let toks: Vec<&str> = t.split_whitespace().collect();
        if toks.first() == Some(&"norm") {
            if toks.len() != 3 || toks[2] != "where" || !is_ident(toks[1]) {
                diags.push(LdslDiagnostic::parse(
                    line_no,
                    "expected 'norm <name> where'",
                ));
                i += 1;
                continue;
            }
            let name = toks[1].to_string();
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
                    diags.push(LdslDiagnostic::parse(
                        fl,
                        format!("expected '<field> := <value>', got: {body}"),
                    ));
                    i += 1;
                    continue;
                };
                let key = k.trim().to_string();
                if key.is_empty() {
                    diags.push(LdslDiagnostic::parse(
                        fl,
                        format!("missing field name before ':=' in norm {name}"),
                    ));
                    i += 1;
                    continue;
                }
                match fields.entry(key.clone()) {
                    std::collections::hash_map::Entry::Occupied(_) => {
                        diags.push(LdslDiagnostic::parse(
                            fl,
                            format!("duplicate field '{key}' in norm {name}"),
                        ));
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
        diags.push(LdslDiagnostic::parse(
            line_no,
            format!("unknown declaration or directive: {t}"),
        ));
        i += 1;
    }
    (norms, diags)
}

/// Elaboration stage: turn one collected `RawNorm` into a typed `Norm`.
fn build_norm(raw: &RawNorm, diags: &mut Vec<LdslDiagnostic>) -> Option<Norm> {
    let mut ok = true;
    for req in REQUIRED_FIELDS {
        if !raw.fields.contains_key(req) {
            diags.push(LdslDiagnostic::elaborate(
                raw.line,
                format!("norm {}: missing required field '{}'", raw.name, req),
            ));
            ok = false;
        }
    }
    let mut unknown: Vec<(&String, usize)> = raw
        .fields
        .iter()
        .filter(|(k, _)| !KNOWN_FIELDS.contains(&k.as_str()))
        .map(|(k, (line, _))| (k, *line))
        .collect();
    unknown.sort_by_key(|(_, line)| *line);
    for (key, line) in unknown {
        diags.push(LdslDiagnostic::elaborate(
            line,
            format!("norm {}: unknown field '{}'", raw.name, key),
        ));
        ok = false;
    }

    let get_str = |field: &str, diags: &mut Vec<LdslDiagnostic>| -> Option<String> {
        let (ln, val) = raw.fields.get(field)?;
        match parse_string_literal(val) {
            Ok(s) => Some(s),
            Err(e) => {
                diags.push(LdslDiagnostic::elaborate(
                    *ln,
                    format!("norm {} field {}: {e}", raw.name, field),
                ));
                None
            }
        }
    };

    let eid = get_str("eid", diags);
    let version = get_str("version", diags);
    let authority = get_str("authority", diags);
    let scope = get_str("scope", diags);
    let subject = get_str("subject", diags);
    let action = get_str("action", diags);
    let object = get_str("object", diags);
    let condition = get_str("condition", diags);

    for (fname, value) in [("eid", eid.as_deref()), ("authority", authority.as_deref())] {
        if let Some(v) = value {
            if v.trim().is_empty() {
                let ln = raw.fields.get(fname).map(|(l, _)| *l).unwrap_or(raw.line);
                diags.push(LdslDiagnostic::elaborate(
                    ln,
                    format!("norm {}: field '{}' must not be empty", raw.name, fname),
                ));
                ok = false;
            }
        }
    }

    let deontic = match raw.fields.get("deontic") {
        Some((ln, val)) => {
            let text = val.trim();
            match Deontic::parse(text) {
                Some(d) => Some(d.as_str().to_string()),
                None => {
                    diags.push(LdslDiagnostic::elaborate(
                        *ln,
                        format!(
                            "norm {}: invalid deontic '{}' (expected required|forbidden|permitted|exempt)",
                            raw.name, text
                        ),
                    ));
                    None
                }
            }
        }
        None => None,
    };

    let mut effective_from: Option<String> = None;
    let mut effective_to: Option<String> = None;
    let mut dates_ok = true;
    if let Some((ln, val)) = raw.fields.get("effectiveFrom") {
        match parse_effective_bound(val) {
            Ok(v) => effective_from = v,
            Err(e) => {
                diags.push(LdslDiagnostic::elaborate(
                    *ln,
                    format!("norm {} field effectiveFrom: {e}", raw.name),
                ));
                dates_ok = false;
            }
        }
    }
    if let Some((ln, val)) = raw.fields.get("effectiveTo") {
        match parse_effective_bound(val) {
            Ok(v) => effective_to = v,
            Err(e) => {
                diags.push(LdslDiagnostic::elaborate(
                    *ln,
                    format!("norm {} field effectiveTo: {e}", raw.name),
                ));
                dates_ok = false;
            }
        }
    }
    if dates_ok {
        if let Err(e) =
            crate::kernel::bounds_from_dates(effective_from.as_deref(), effective_to.as_deref())
        {
            let ln = raw
                .fields
                .get("effectiveTo")
                .map(|(l, _)| *l)
                .or_else(|| raw.fields.get("effectiveFrom").map(|(l, _)| *l))
                .unwrap_or(raw.line);
            diags.push(LdslDiagnostic::elaborate(
                ln,
                format!("norm {}: {e}", raw.name),
            ));
            dates_ok = false;
        }
    }

    let priority_over = parse_list_field(raw, "priorityOver", diags);
    let defeats = parse_list_field(raw, "defeats", diags);
    let interp_ref = parse_list_field(raw, "interpRef", diags);

    let (
        Some(eid),
        Some(version),
        Some(authority),
        Some(scope),
        Some(subject),
        Some(action),
        Some(object),
        Some(condition),
        Some(deontic),
        Some(priority_over),
        Some(defeats),
        Some(interp_ref),
    ) = (
        eid,
        version,
        authority,
        scope,
        subject,
        action,
        object,
        condition,
        deontic,
        priority_over,
        defeats,
        interp_ref,
    )
    else {
        return None;
    };

    if !ok || !dates_ok {
        return None;
    }

    Some(Norm {
        id: raw.name.clone(),
        source_ref: SourceRef {
            eid,
            version,
            effective_from,
            effective_to,
            authority,
        },
        scope,
        subject,
        action,
        object,
        condition,
        deontic,
        priority_over,
        defeats,
        interp_ref,
    })
}

/// Compile DSL text into a `LawCore`. Parse/elaboration problems are returned as
/// diagnostics (with 1-based line numbers); norms containing errors are dropped.
pub fn compile_source(src: &str) -> LdslCompile {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let (raw_norms, mut diags) = parse_source(src);
    let mut norms: Vec<Norm> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw in &raw_norms {
        if !seen.insert(raw.name.clone()) {
            diags.push(LdslDiagnostic::elaborate(
                raw.line,
                format!("duplicate norm declaration '{}'", raw.name),
            ));
            continue;
        }
        if let Some(norm) = build_norm(raw, &mut diags) {
            norms.push(norm);
        }
    }
    LdslCompile {
        core: LawCore { norms },
        diagnostics: diags,
    }
}

/// Compile a DSL file. Returns `Err` only for IO errors; parse/elaboration
/// errors are reported through `LdslCompile::diagnostics`.
pub fn compile_file(path: &Path) -> Result<LdslCompile, String> {
    let src = fs::read_to_string(path)
        .map_err(|e| format!("cannot read ldsl file {}: {e}", path.display()))?;
    Ok(compile_source(&src))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn norm_block(id: &str, deontic: &str, extra: &str) -> String {
        format!(
            "norm {id} where\n  eid := \"art-1\"\n  version := \"2024-1\"\n  authority := \"国务院\"\n  effectiveFrom := 2024-01-01\n  effectiveTo := ∞\n  scope := \"全国\"\n  subject := \"用人单位\"\n  action := \"提交\"\n  object := \"年度报告\"\n  condition := \"每年三月前\"\n  deontic := {deontic}\n{extra}"
        )
    }

    fn line_containing(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("line containing {needle:?} not found"))
    }

    #[test]
    fn compiles_valid_multi_norm_source() {
        let src = r#"
norm REPORT_DUTY where
  eid := "art-10"
  version := "2024-1"
  authority := "国务院"
  effectiveFrom := 2024-01-01
  effectiveTo := ∞
  scope := "全国"
  subject := "用人单位"
  action := "提交"
  object := "年度报告"
  condition := "每年三月前"
  deontic := required
  priorityOver := EXC_A, EXC_B
  defeats := EXC_C
  interpRef := vague:及时, vague:合理

norm REPORT_EXCEPTION where
  eid := "art-11"
  version := "2024-1"
  authority := "国务院"
  effectiveFrom := 2024-01-01
  effectiveTo :=
  scope := "全国"
  subject := "用人单位"
  action := "提交"
  object := "年度报告"
  condition := "每年三月前"
  deontic := forbidden
  priorityOver :=
  defeats := REPORT_DUTY
  interpRef :=
"#;
        let compiled = compile_source(src);
        assert!(
            compiled.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            compiled.diagnostics
        );
        assert_eq!(compiled.core.norms.len(), 2);

        let duty = &compiled.core.norms[0];
        assert_eq!(duty.id, "REPORT_DUTY");
        assert_eq!(duty.source_ref.eid, "art-10");
        assert_eq!(duty.source_ref.version, "2024-1");
        assert_eq!(
            duty.source_ref.effective_from.as_deref(),
            Some("2024-01-01")
        );
        assert!(duty.source_ref.effective_to.is_none());
        assert_eq!(duty.source_ref.authority, "国务院");
        assert_eq!(duty.scope, "全国");
        assert_eq!(duty.subject, "用人单位");
        assert_eq!(duty.action, "提交");
        assert_eq!(duty.object, "年度报告");
        assert_eq!(duty.condition, "每年三月前");
        assert_eq!(duty.deontic, "required");
        assert_eq!(duty.priority_over, vec!["EXC_A", "EXC_B"]);
        assert_eq!(duty.defeats, vec!["EXC_C"]);
        assert_eq!(duty.interp_ref, vec!["vague:及时", "vague:合理"]);

        let exception = &compiled.core.norms[1];
        assert_eq!(exception.id, "REPORT_EXCEPTION");
        assert_eq!(exception.source_ref.eid, "art-11");
        assert_eq!(exception.deontic, "forbidden");
        assert_eq!(exception.defeats, vec!["REPORT_DUTY"]);
        assert!(exception.priority_over.is_empty());
        assert!(exception.interp_ref.is_empty());

        // LawCore serializes with camelCase fields.
        let json = serde_json::to_value(&compiled.core).unwrap();
        assert_eq!(json["norms"][0]["sourceRef"]["effectiveFrom"], "2024-01-01");
        assert_eq!(json["norms"][0]["priorityOver"][0], "EXC_A");
        assert_eq!(json["norms"][1]["defeats"][0], "REPORT_DUTY");
    }

    #[test]
    fn comments_are_stripped_and_line_numbers_preserved() {
        let src = "-- leading line comment\n/- block comment\n   spanning lines -/\nnorm C1 where -- trailing header comment\n  eid := \"art-1\"\n  version := \"2024-1\"\n  authority := \"国务院\"\n  effectiveFrom := 2024-01-01 -- trailing\n  effectiveTo := ∞\n  scope := \"全国\"\n  subject := \"用人单位\"\n  action := \"提交\"\n  object := \"年度报告\"\n  condition := \"-- 注释符号 /- 在字符串内\"\n  deontic := permitted\n  priorityOver :=\n  defeats :=\n  interpRef :=\n";
        let compiled = compile_source(src);
        assert!(
            compiled.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            compiled.diagnostics
        );
        assert_eq!(compiled.core.norms.len(), 1);
        assert_eq!(
            compiled.core.norms[0].condition,
            "-- 注释符号 /- 在字符串内"
        );

        // A block comment spanning lines must not shift diagnostic line numbers.
        let broken = "/- first line\n   second line -/\nnorm BROKEN where\n  eid := art-1\n";
        let compiled = compile_source(broken);
        let bad = compiled
            .diagnostics
            .iter()
            .find(|d| d.message.contains("eid"))
            .expect("bad eid diagnostic");
        assert_eq!(bad.line, 4);
    }

    #[test]
    fn missing_required_field_reports_elaborate_diagnostic_with_header_line() {
        let src = "/- multi\nline -/\n\nnorm BROKEN where\n  eid := \"art-1\"\n  version := \"2024-1\"\n  authority := \"国务院\"\n  scope := \"全国\"\n  subject := \"用人单位\"\n  object := \"年度报告\"\n  condition := \"条件\"\n  deontic := required\n";
        let compiled = compile_source(src);
        assert_eq!(line_containing(src, "norm BROKEN where"), 4);
        assert!(compiled.core.norms.is_empty());
        let d = compiled
            .diagnostics
            .iter()
            .find(|d| d.message.contains("missing required field 'action'"))
            .expect("missing action diagnostic");
        assert_eq!(d.stage, "elaborate");
        assert_eq!(d.line, 4);
        // effectiveFrom/effectiveTo/priorityOver/defeats/interpRef are optional.
        assert_eq!(compiled.diagnostics.len(), 1);
    }

    #[test]
    fn invalid_deontic_is_diagnosed_at_field_line() {
        let src = norm_block("BAD_DEONTIC", "must", "");
        let expected_line = line_containing(&src, "deontic :=");
        let compiled = compile_source(&src);
        assert!(compiled.core.norms.is_empty());
        let d = compiled
            .diagnostics
            .iter()
            .find(|d| d.message.contains("invalid deontic"))
            .expect("invalid deontic diagnostic");
        assert_eq!(d.stage, "elaborate");
        assert_eq!(d.line, expected_line);
        assert!(d.message.contains("must"));
    }

    #[test]
    fn accepts_all_four_deontic_values() {
        let src = ["required", "forbidden", "permitted", "exempt"]
            .iter()
            .enumerate()
            .map(|(i, d)| norm_block(&format!("N{i}"), d, ""))
            .collect::<Vec<_>>()
            .join("\n");
        let compiled = compile_source(&src);
        assert!(
            compiled.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            compiled.diagnostics
        );
        let got: Vec<&str> = compiled
            .core
            .norms
            .iter()
            .map(|n| n.deontic.as_str())
            .collect();
        assert_eq!(got, vec!["required", "forbidden", "permitted", "exempt"]);
    }

    #[test]
    fn bad_string_literal_is_diagnosed_at_field_line() {
        let src = norm_block("BAD_STR", "required", "").replace("eid := \"art-1\"", "eid := art-1");
        let expected_line = line_containing(&src, "eid :=");
        let compiled = compile_source(&src);
        assert!(compiled.core.norms.is_empty());
        let d = compiled
            .diagnostics
            .iter()
            .find(|d| d.message.contains("double-quoted string literal"))
            .expect("bad string diagnostic");
        assert_eq!(d.stage, "elaborate");
        assert_eq!(d.line, expected_line);

        // A string with trailing junk after the closing quote is also rejected.
        let trailing = norm_block("TRAILING", "required", "")
            .replace("action := \"提交\"", "action := \"提交\" extra");
        let compiled = compile_source(&trailing);
        assert!(compiled.core.norms.is_empty());
        assert!(compiled.diagnostics.iter().any(
            |d| d.message.contains("action") && d.line == line_containing(&trailing, "action")
        ));
    }

    #[test]
    fn list_fields_split_on_commas_and_enumeration_marks() {
        let extra = "  priorityOver := EXC_A、EXC_B, \"EXC C\"\n  defeats := EXC_D, 、 EXC_E\n  interpRef := \"vague:合理、注意\", vague:及时\n";
        let src = norm_block("LIST_NORM", "required", extra);
        let compiled = compile_source(&src);
        assert!(
            compiled.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            compiled.diagnostics
        );
        let norm = &compiled.core.norms[0];
        assert_eq!(norm.priority_over, vec!["EXC_A", "EXC_B", "EXC C"]);
        assert_eq!(norm.defeats, vec!["EXC_D", "EXC_E"]);
        assert_eq!(norm.interp_ref, vec!["vague:合理、注意", "vague:及时"]);

        // Empty list values are allowed and produce empty vectors.
        let empty = norm_block(
            "EMPTY_LISTS",
            "required",
            "  priorityOver :=\n  defeats :=\n  interpRef :=\n",
        );
        let compiled = compile_source(&empty);
        assert!(compiled.diagnostics.is_empty());
        let norm = &compiled.core.norms[0];
        assert!(norm.priority_over.is_empty());
        assert!(norm.defeats.is_empty());
        assert!(norm.interp_ref.is_empty());
    }

    #[test]
    fn effective_bounds_accept_dates_and_infinity_markers() {
        let mut src = String::new();
        for (id, to) in [
            ("D_INF", "∞"),
            ("D_STAR", "*"),
            ("D_NEG", "-∞"),
            ("D_POS", "+∞"),
            ("D_EMPTY", ""),
            ("D_DATE", "2024-12-31"),
        ] {
            let block = norm_block(id, "required", "")
                .replace("effectiveTo := ∞", &format!("effectiveTo := {to}"));
            src.push_str(&block);
            src.push('\n');
        }
        let compiled = compile_source(&src);
        assert!(
            compiled.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            compiled.diagnostics
        );
        assert_eq!(compiled.core.norms.len(), 6);
        for norm in &compiled.core.norms {
            assert_eq!(
                norm.source_ref.effective_from.as_deref(),
                Some("2024-01-01"),
                "norm {}",
                norm.id
            );
            match norm.id.as_str() {
                "D_DATE" => assert_eq!(norm.source_ref.effective_to.as_deref(), Some("2024-12-31")),
                _ => assert!(
                    norm.source_ref.effective_to.is_none(),
                    "norm {} should have open end",
                    norm.id
                ),
            }
        }

        // Invalid dates and reversed intervals are elaboration diagnostics.
        let bad_date = norm_block("BAD_DATE", "required", "")
            .replace("effectiveFrom := 2024-01-01", "effectiveFrom := 2024-13-40");
        let compiled = compile_source(&bad_date);
        assert!(compiled.core.norms.is_empty());
        let d = compiled
            .diagnostics
            .iter()
            .find(|d| d.message.contains("effectiveFrom"))
            .expect("bad date diagnostic");
        assert_eq!(d.stage, "elaborate");
        assert_eq!(d.line, line_containing(&bad_date, "effectiveFrom"));
        assert!(d.message.contains("invalid effective date"));

        let reversed = norm_block("REVERSED", "required", "")
            .replace("effectiveFrom := 2024-01-01", "effectiveFrom := 2024-12-31")
            .replace("effectiveTo := ∞", "effectiveTo := 2024-01-01");
        let compiled = compile_source(&reversed);
        assert!(compiled.core.norms.is_empty());
        assert!(compiled
            .diagnostics
            .iter()
            .any(|d| d.message.contains("validFrom") && d.message.contains("validTo")));
    }

    #[test]
    fn unknown_field_and_duplicate_norm_are_diagnosed() {
        let first = norm_block("DUP", "required", "  bogus := 1\n");
        let src = format!("{first}{}", norm_block("DUP", "permitted", ""));
        let compiled = compile_source(&src);
        assert!(compiled.core.norms.is_empty());
        let unknown = compiled
            .diagnostics
            .iter()
            .find(|d| d.message.contains("unknown field 'bogus'"))
            .expect("unknown field diagnostic");
        assert_eq!(unknown.stage, "elaborate");
        assert_eq!(unknown.line, line_containing(&src, "bogus :="));
        let dup = compiled
            .diagnostics
            .iter()
            .find(|d| d.message.contains("duplicate norm declaration 'DUP'"))
            .expect("duplicate norm diagnostic");
        assert_eq!(dup.stage, "elaborate");
        assert_eq!(dup.line, first.lines().count() + 1);
    }

    #[test]
    fn unterminated_block_comment_reports_parse_diagnostic() {
        let src = "norm X where\n  eid := \"a\"\n/- never closed\n";
        let compiled = compile_source(src);
        let d = compiled
            .diagnostics
            .iter()
            .find(|d| d.stage == "parse" && d.message.contains("unterminated block comment"))
            .expect("unterminated block comment diagnostic");
        assert_eq!(d.line, 3);
    }

    #[test]
    fn compile_file_roundtrips_through_temp_path() {
        let src = norm_block("FILE_NORM", "exempt", "  interpRef := vague:及时\n");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "lawslean_ldsl_test_{}_{}.ldsl",
            std::process::id(),
            nanos
        ));
        fs::write(&path, &src).unwrap();
        let from_file = compile_file(&path).expect("temp file readable");
        let from_source = compile_source(&src);
        assert!(
            from_file.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            from_file.diagnostics
        );
        assert_eq!(from_file.core.norms, from_source.core.norms);
        assert_eq!(from_file.core.norms.len(), 1);
        assert_eq!(from_file.core.norms[0].id, "FILE_NORM");
        assert_eq!(from_file.core.norms[0].interp_ref, vec!["vague:及时"]);
        let _ = fs::remove_file(&path);
        assert!(compile_file(&path).is_err());
    }

    #[test]
    fn compiles_repository_report_duty_example() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("examples")
            .join("lawcore")
            .join("report_duty.ldsl");
        let compiled = compile_file(&path).expect("example readable");
        assert!(
            compiled.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            compiled.diagnostics
        );
        assert_eq!(compiled.core.norms.len(), 2);
        let duty = compiled
            .core
            .norms
            .iter()
            .find(|n| n.id == "REPORT_DUTY")
            .expect("REPORT_DUTY present");
        let exception = compiled
            .core
            .norms
            .iter()
            .find(|n| n.id == "REPORT_EXCEPTION")
            .expect("REPORT_EXCEPTION present");
        assert_eq!(duty.deontic, "required");
        assert_eq!(exception.deontic, "forbidden");
        assert_eq!(exception.defeats, vec!["REPORT_DUTY"]);
        assert_eq!(duty.interp_ref, vec!["vague:及时"]);
        assert_eq!(
            duty.source_ref.effective_from.as_deref(),
            Some("2024-01-01")
        );
        assert!(duty.source_ref.effective_to.is_none());
    }
}
