//! Trusted conflict kernel shared by rule packs and LexLean.
//!
//! A conflict is proven only when two compiled norms have the same canonical
//! five-part normative key, opposite deontic polarities, and an overlapping
//! half-open validity interval.

use crate::model::{Rule, RuleConflict};
use crate::normalize::{conflict_kind, is_conflict_pair, normalize_key_part, Deontic};
use crate::schema::parse_date;

pub const NEG_INF: i64 = i64::MIN / 4;
pub const POS_INF: i64 = i64::MAX / 4;

/// Days since 1970-01-01 in the proleptic Gregorian calendar.
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = m as i64 + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as u32, d as u32)
}

fn format_day(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn format_day_public(day: i64) -> String {
    format_day(day)
}

/// Canonical five-part normative key (scope / subject / action / object / condition).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NormKey {
    pub scope: String,
    pub subject: String,
    pub action: String,
    pub object: String,
    pub condition: String,
}

impl NormKey {
    pub fn from_fields(
        scope: &str,
        subject: &str,
        action: &str,
        object: &str,
        condition: &str,
    ) -> Self {
        Self {
            scope: normalize_key_part(scope),
            subject: normalize_key_part(subject),
            action: normalize_key_part(action),
            object: normalize_key_part(object),
            condition: normalize_key_part(condition),
        }
    }

    pub fn from_rule(rule: &Rule) -> Self {
        Self::from_fields(
            &rule.scope,
            &rule.subject,
            &rule.action,
            &rule.object,
            &rule.condition,
        )
    }

    pub fn display_key(&self) -> String {
        [
            self.scope.as_str(),
            self.subject.as_str(),
            self.action.as_str(),
            self.object.as_str(),
            self.condition.as_str(),
        ]
        .join("\u{1f}")
    }

    /// Same normative behaviour apart from applicability scope.
    pub fn same_body(&self, other: &Self) -> bool {
        self.subject == other.subject
            && self.action == other.action
            && self.object == other.object
            && self.condition == other.condition
    }

    pub fn scope_overlaps(&self, other: &Self) -> bool {
        scope_overlaps(&self.scope, &other.scope)
    }
}

fn is_national_scope(scope: &str) -> bool {
    matches!(scope, "全国" | "国家" | "中国" | "中华人民共和国")
}

fn admin_provinces() -> &'static std::collections::HashMap<&'static str, Vec<&'static str>> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<&'static str, Vec<&'static str>>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let raw = include_str!("admin_scope.tsv");
        let mut map: std::collections::HashMap<&'static str, Vec<&'static str>> =
            std::collections::HashMap::new();
        for line in raw.lines() {
            let mut parts = line.split('\t');
            let Some(name) = parts.next() else { continue };
            let provs: Vec<&'static str> = parts.collect();
            if !name.is_empty() && !provs.is_empty() {
                map.insert(name, provs);
            }
        }
        map
    })
}

/// Applicability scopes overlap when identical, when either side omits its scope,
/// when either side is a national-level norm (which applies within every local scope),
/// or when both name administrative divisions that belong to the same province.
pub fn scope_overlaps(left: &str, right: &str) -> bool {
    if left == right
        || left.is_empty()
        || right.is_empty()
        || is_national_scope(left)
        || is_national_scope(right)
    {
        return true;
    }
    let map = admin_provinces();
    if let (Some(a), Some(b)) = (map.get(left), map.get(right)) {
        return a.iter().any(|p| b.contains(p));
    }
    false
}

pub fn canonical_rule_key(rule: &Rule) -> String {
    NormKey::from_rule(rule).display_key()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HalfOpenInterval {
    pub start: i64,
    pub end: i64,
}

impl HalfOpenInterval {
    pub fn intersection(self, other: Self) -> Option<Self> {
        let overlap = Self {
            start: self.start.max(other.start),
            end: self.end.min(other.end),
        };
        (overlap.start < overlap.end).then_some(overlap)
    }
}

pub type Bounds = HalfOpenInterval;

fn day_from_optional(raw: Option<&str>, unbounded: i64) -> Result<i64, String> {
    let Some(raw) = raw else { return Ok(unbounded) };
    if raw.trim().is_empty() {
        return Ok(unbounded);
    }
    match parse_date(raw)? {
        Some(parsed) => Ok(days_from_civil(
            parsed.parsed.year,
            parsed.parsed.month,
            parsed.parsed.day,
        )),
        None => Err("empty date".to_string()),
    }
}

pub fn bounds_from_dates(
    valid_from: Option<&str>,
    valid_to: Option<&str>,
) -> Result<Bounds, String> {
    let start = day_from_optional(valid_from, NEG_INF).map_err(|e| format!("validFrom: {e}"))?;
    let end = day_from_optional(valid_to, POS_INF).map_err(|e| format!("validTo: {e}"))?;
    if start > end {
        return Err("validFrom is after validTo".to_string());
    }
    Ok(HalfOpenInterval { start, end })
}

pub fn rule_bounds(rule: &Rule) -> Result<Bounds, String> {
    bounds_from_dates(rule.valid_from.as_deref(), rule.valid_to.as_deref())
        .map_err(|e| format!("rule '{}' {e}", rule.id))
}

/// Compiled normative facts consumed by the conflict kernel.
#[derive(Clone, Debug)]
pub struct NormFacts {
    pub key: NormKey,
    pub deontic: Deontic,
    pub bounds: Bounds,
}

impl NormFacts {
    pub fn from_rule(rule: &Rule) -> Result<Self, String> {
        let deontic = Deontic::parse(&rule.deontic).ok_or_else(|| {
            format!(
                "rule '{}' has invalid deontic '{}' (expected required|forbidden|permitted|exempt)",
                rule.id, rule.deontic
            )
        })?;
        let bounds = rule_bounds(rule)?;
        Ok(Self {
            key: NormKey::from_rule(rule),
            deontic,
            bounds,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelConflict {
    pub kind: String,
    pub canonical_key: String,
    pub overlap_start: Option<String>,
    pub overlap_end: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictRejection {
    KeyMismatch,
    IncompatibleDeontic { left: Deontic, right: Deontic },
    DisjointIntervals,
}

/// Prove `Conflict(left, right)` under the SAME-KEY / DEONTIC-OPP / OVERLAP rules.
pub fn prove_conflict(
    left: &NormFacts,
    right: &NormFacts,
) -> Result<KernelConflict, ConflictRejection> {
    if left.key != right.key {
        return Err(ConflictRejection::KeyMismatch);
    }
    prove_conflict_body(left, right)
}

/// Prove a conflict when the two norms share the same subject/action/object/condition
/// and their applicability scopes overlap (e.g. a national norm applies within a local scope),
/// even if the scope strings differ.
pub fn prove_conflict_scoped(
    left: &NormFacts,
    right: &NormFacts,
) -> Result<KernelConflict, ConflictRejection> {
    if !left.key.same_body(&right.key) || !left.key.scope_overlaps(&right.key) {
        return Err(ConflictRejection::KeyMismatch);
    }
    prove_conflict_body(left, right)
}

fn prove_conflict_body(
    left: &NormFacts,
    right: &NormFacts,
) -> Result<KernelConflict, ConflictRejection> {
    if !is_conflict_pair(left.deontic, right.deontic) {
        return Err(ConflictRejection::IncompatibleDeontic {
            left: left.deontic,
            right: right.deontic,
        });
    }
    let Some(overlap) = left.bounds.intersection(right.bounds) else {
        return Err(ConflictRejection::DisjointIntervals);
    };
    let kind = conflict_kind(left.deontic, right.deontic)
        .unwrap_or("deontic_conflict")
        .to_string();
    Ok(KernelConflict {
        kind,
        canonical_key: left.key.display_key(),
        overlap_start: (overlap.start > NEG_INF).then(|| format_day(overlap.start)),
        overlap_end: (overlap.end < POS_INF).then(|| format_day(overlap.end)),
    })
}

/// Deterministic exclusion reason for a pair that is not a proven conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExclusionReason {
    ScopeDisjoint,
    SubjectDifferent,
    ActionDifferent,
    ObjectDifferent,
    ConditionDifferent,
    DeonticNotOpposing,
    ValidityDisjoint,
}

impl ExclusionReason {
    pub fn code(self) -> &'static str {
        match self {
            ExclusionReason::ScopeDisjoint => "DIFFERENT_SCOPE",
            ExclusionReason::SubjectDifferent => "DIFFERENT_SUBJECT",
            ExclusionReason::ActionDifferent => "DIFFERENT_ACTION",
            ExclusionReason::ObjectDifferent => "DIFFERENT_OBJECT",
            ExclusionReason::ConditionDifferent => "DIFFERENT_CONDITION",
            ExclusionReason::DeonticNotOpposing => "NON_OPPOSING_DEONTIC",
            ExclusionReason::ValidityDisjoint => "DISJOINT_VALIDITY",
        }
    }
}

/// Complete deterministic verdict for any ordered pair of norms:
/// either a proven conflict or the first (in fixed order) dimension that differs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Conflict(KernelConflict),
    Excluded(ExclusionReason),
}

/// Adjudicate a pair of norms across all five key dimensions plus polarity/validity.
/// Fixed precedence: scope overlap -> subject -> action -> object -> condition
/// -> opposing deontic -> validity overlap.
pub fn adjudicate(left: &NormFacts, right: &NormFacts) -> Verdict {
    if !scope_overlaps(&left.key.scope, &right.key.scope) {
        return Verdict::Excluded(ExclusionReason::ScopeDisjoint);
    }
    if left.key.subject != right.key.subject {
        return Verdict::Excluded(ExclusionReason::SubjectDifferent);
    }
    if left.key.action != right.key.action {
        return Verdict::Excluded(ExclusionReason::ActionDifferent);
    }
    if left.key.object != right.key.object {
        return Verdict::Excluded(ExclusionReason::ObjectDifferent);
    }
    if left.key.condition != right.key.condition {
        return Verdict::Excluded(ExclusionReason::ConditionDifferent);
    }
    if !is_conflict_pair(left.deontic, right.deontic) {
        return Verdict::Excluded(ExclusionReason::DeonticNotOpposing);
    }
    match prove_conflict_body(left, right) {
        Ok(proof) => Verdict::Conflict(proof),
        Err(ConflictRejection::DisjointIntervals) => {
            Verdict::Excluded(ExclusionReason::ValidityDisjoint)
        }
        Err(_) => Verdict::Excluded(ExclusionReason::DeonticNotOpposing),
    }
}

/// Convert a proven kernel conflict into the report's `RuleConflict` shape.
pub fn rule_conflict(
    left: &Rule,
    left_facts: &NormFacts,
    right: &Rule,
    right_facts: &NormFacts,
    proof: KernelConflict,
) -> RuleConflict {
    let message = message_with_deontics(left, left_facts.deontic, right, right_facts.deontic);
    RuleConflict {
        conflict_kind: proof.kind,
        canonical_key: proof.canonical_key,
        overlap_start: proof.overlap_start,
        overlap_end: proof.overlap_end,
        left: left.clone(),
        right: right.clone(),
        message,
    }
}

fn message_with_deontics(
    left: &Rule,
    left_deontic: Deontic,
    right: &Rule,
    right_deontic: Deontic,
) -> String {
    format!(
        "规则 {}（{}）与 {}（{}）规范键相同且有效期重叠，构成已形式化证实的义务冲突",
        left.id,
        left_deontic.as_str(),
        right.id,
        right_deontic.as_str()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RuleSource;

    fn rule(
        id: &str,
        deontic: &str,
        condition: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> Rule {
        Rule {
            id: id.to_string(),
            source: RuleSource {
                law_code: format!("CODE-{id}"),
                title: "测试法".to_string(),
                article: "第一条".to_string(),
            },
            scope: "全国".to_string(),
            subject: "用人单位".to_string(),
            action: "保存".to_string(),
            object: "台账".to_string(),
            condition: condition.to_string(),
            deontic: deontic.to_string(),
            valid_from: from.map(str::to_string),
            valid_to: to.map(str::to_string),
        }
    }

    #[test]
    fn proves_conflict_and_intersects_validity() {
        let left = NormFacts::from_rule(&rule(
            "A",
            "required",
            "C",
            Some("2024-01-01"),
            Some("2024-12-31"),
        ))
        .unwrap();
        let right =
            NormFacts::from_rule(&rule("B", "forbidden", "C", Some("2024-06-01"), None)).unwrap();
        let proof = prove_conflict(&left, &right).unwrap();
        assert_eq!(proof.kind, "required_vs_forbidden");
        assert_eq!(proof.overlap_start.as_deref(), Some("2024-06-01"));
        assert_eq!(proof.overlap_end.as_deref(), Some("2024-12-31"));
    }

    #[test]
    fn rejects_different_key_incompatible_deontic_and_disjoint_bounds() {
        let a = NormFacts::from_rule(&rule("A", "required", "C1", None, None)).unwrap();
        let b = NormFacts::from_rule(&rule("B", "forbidden", "C2", None, None)).unwrap();
        assert_eq!(prove_conflict(&a, &b), Err(ConflictRejection::KeyMismatch));

        let same_key_ok = NormFacts::from_rule(&rule("C", "permitted", "C1", None, None)).unwrap();
        assert_eq!(
            prove_conflict(&a, &same_key_ok),
            Err(ConflictRejection::IncompatibleDeontic {
                left: Deontic::Required,
                right: Deontic::Permitted,
            })
        );

        let early = NormFacts::from_rule(&rule(
            "D",
            "required",
            "C1",
            Some("2024-01-01"),
            Some("2024-06-01"),
        ))
        .unwrap();
        let late = NormFacts::from_rule(&rule(
            "E",
            "forbidden",
            "C1",
            Some("2024-06-01"),
            Some("2024-12-31"),
        ))
        .unwrap();
        assert_eq!(
            prove_conflict(&early, &late),
            Err(ConflictRejection::DisjointIntervals)
        );
    }

    #[test]
    fn day_conversion_roundtrips() {
        for (y, m, d) in [(1970, 1, 1), (2024, 2, 29), (2026, 12, 16), (1900, 3, 1)] {
            let z = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(z), (y, m, d));
        }
    }

    #[test]
    fn scoped_proof_allows_national_rules_to_overlap_local_scope() {
        let mut national = rule("N", "required", "C", None, None);
        national.scope = "全国".to_string();
        let mut local = rule("L", "forbidden", "C", None, None);
        local.scope = "广东省".to_string();
        let nf = NormFacts::from_rule(&national).unwrap();
        let lf = NormFacts::from_rule(&local).unwrap();
        // Strict same-key proof rejects differing scope text...
        assert_eq!(
            prove_conflict(&nf, &lf),
            Err(ConflictRejection::KeyMismatch)
        );
        // ...while scoped proof proves conflict because 全国 applies inside 广东省.
        let proof = prove_conflict_scoped(&nf, &lf).unwrap();
        assert_eq!(proof.kind, "required_vs_forbidden");
    }

    #[test]
    fn scoped_proof_requires_matching_body_and_body_scope_overlap() {
        let mut a = rule("A", "required", "C", None, None);
        a.scope = "甲省".to_string();
        let mut b = rule("B", "forbidden", "C", None, None);
        b.scope = "乙省".to_string();
        let fa = NormFacts::from_rule(&a).unwrap();
        let fb = NormFacts::from_rule(&b).unwrap();
        // Two disjoint local scopes do not overlap.
        assert_eq!(
            prove_conflict_scoped(&fa, &fb),
            Err(ConflictRejection::KeyMismatch)
        );
        // Same scope but different body still rejected.
        let mut different = rule("C", "forbidden", "C2", None, None);
        different.scope = "甲省".to_string();
        let fc = NormFacts::from_rule(&different).unwrap();
        assert_eq!(
            prove_conflict_scoped(&fa, &fc),
            Err(ConflictRejection::KeyMismatch)
        );
    }

    #[test]
    fn admin_scope_overlap_detects_city_inside_province() {
        assert!(scope_overlaps("西安市", "陕西省"));
        assert!(scope_overlaps("陕西省", "西安市"));
        assert!(scope_overlaps("深圳市", "广东省"));
        assert!(scope_overlaps("西安市", "西安市"));
        assert!(!scope_overlaps("西安市", "河北省"));
        assert!(!scope_overlaps("深圳市", "浙江省"));
        assert!(scope_overlaps("全国", "深圳市"));
    }

    #[test]
    fn adjudicate_returns_first_differing_dimension() {
        let mut base = rule("A", "required", "C", None, None);
        base.scope = "广东省".to_string();
        base.subject = "用人单位".to_string();
        base.action = "保存".to_string();
        base.object = "台账".to_string();
        base.condition = "存续".to_string();
        let fa = NormFacts::from_rule(&base).unwrap();

        let mut scope = base.clone();
        scope.scope = "浙江省".to_string();
        scope.deontic = "forbidden".to_string();
        assert_eq!(
            adjudicate(&fa, &NormFacts::from_rule(&scope).unwrap()),
            Verdict::Excluded(ExclusionReason::ScopeDisjoint)
        );

        let mut subj = base.clone();
        subj.subject = "劳动者".to_string();
        subj.deontic = "forbidden".to_string();
        assert_eq!(
            adjudicate(&fa, &NormFacts::from_rule(&subj).unwrap()),
            Verdict::Excluded(ExclusionReason::SubjectDifferent)
        );

        let mut action = base.clone();
        action.action = "销毁".to_string();
        action.deontic = "forbidden".to_string();
        assert_eq!(
            adjudicate(&fa, &NormFacts::from_rule(&action).unwrap()),
            Verdict::Excluded(ExclusionReason::ActionDifferent)
        );

        let mut obj = base.clone();
        obj.object = "档案".to_string();
        obj.deontic = "forbidden".to_string();
        assert_eq!(
            adjudicate(&fa, &NormFacts::from_rule(&obj).unwrap()),
            Verdict::Excluded(ExclusionReason::ObjectDifferent)
        );

        let mut cond = base.clone();
        cond.condition = "终止".to_string();
        cond.deontic = "forbidden".to_string();
        assert_eq!(
            adjudicate(&fa, &NormFacts::from_rule(&cond).unwrap()),
            Verdict::Excluded(ExclusionReason::ConditionDifferent)
        );

        let mut same_pol = base.clone();
        same_pol.deontic = "permitted".to_string();
        assert_eq!(
            adjudicate(&fa, &NormFacts::from_rule(&same_pol).unwrap()),
            Verdict::Excluded(ExclusionReason::DeonticNotOpposing)
        );

        let mut ok = base.clone();
        ok.deontic = "forbidden".to_string();
        match adjudicate(&fa, &NormFacts::from_rule(&ok).unwrap()) {
            Verdict::Conflict(c) => assert_eq!(c.kind, "required_vs_forbidden"),
            other => panic!("expected conflict, got {other:?}"),
        }
    }
}
