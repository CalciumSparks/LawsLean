use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use crate::kernel::{prove_conflict, rule_conflict, KernelConflict, NormFacts, NormKey};
use crate::model::{RuleConflict, RulePack};
use crate::normalize::Deontic;

pub use crate::kernel::{
    canonical_rule_key, civil_from_days, days_from_civil, format_day_public, rule_bounds,
    HalfOpenInterval, NEG_INF, POS_INF,
};

pub fn load_rule_pack(path: &Path) -> Result<RulePack, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("cannot read rules file {}: {e}", path.display()))?;
    let pack: RulePack = serde_json::from_str(&text)
        .map_err(|e| format!("invalid rules JSON {}: {e}", path.display()))?;
    validate_rule_pack(&pack)?;
    Ok(pack)
}

pub fn validate_rule_pack(pack: &RulePack) -> Result<(), String> {
    let mut ids = HashSet::new();
    for (i, r) in pack.rules.iter().enumerate() {
        if r.id.trim().is_empty() {
            return Err(format!("rule[{i}] has empty id"));
        }
        if !ids.insert(r.id.as_str()) {
            return Err(format!("duplicate rule id '{}'", r.id));
        }
        if r.source.law_code.trim().is_empty() {
            return Err(format!("rule '{}' has empty source.lawCode", r.id));
        }
        NormFacts::from_rule(r)?;
    }
    Ok(())
}

pub fn evaluate_rules(pack: &RulePack) -> Result<Vec<RuleConflict>, String> {
    validate_rule_pack(pack)?;
    let mut groups: BTreeMap<NormKey, [Vec<usize>; 4]> = BTreeMap::new();
    let mut facts: Vec<NormFacts> = Vec::with_capacity(pack.rules.len());

    for (index, rule) in pack.rules.iter().enumerate() {
        let compiled = NormFacts::from_rule(rule)?;
        let bucket = compiled.deontic.index();
        let key = compiled.key.clone();
        facts.push(compiled);
        groups
            .entry(key)
            .or_insert_with(|| std::array::from_fn(|_| Vec::new()))[bucket]
            .push(index);
    }

    let polarities = [
        (Deontic::Required, Deontic::Forbidden),
        (Deontic::Required, Deontic::Exempt),
        (Deontic::Permitted, Deontic::Forbidden),
    ];
    let mut pairs: Vec<(usize, usize, KernelConflict)> = Vec::new();
    for rules in groups.values() {
        for (left_polarity, right_polarity) in polarities {
            for &left_index in &rules[left_polarity.index()] {
                for &right_index in &rules[right_polarity.index()] {
                    if let Ok(proof) = prove_conflict(&facts[left_index], &facts[right_index]) {
                        pairs.push((
                            left_index.min(right_index),
                            left_index.max(right_index),
                            proof,
                        ));
                    }
                }
            }
        }
    }
    pairs.sort_by_key(|(left, right, _)| (*left, *right));

    let mut out = Vec::with_capacity(pairs.len());
    for (left_index, right_index, proof) in pairs {
        out.push(rule_conflict(
            &pack.rules[left_index],
            &facts[left_index],
            &pack.rules[right_index],
            &facts[right_index],
            proof,
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Rule, RuleSource};

    fn rule(
        id: &str,
        deontic: &str,
        valid_from: Option<&str>,
        valid_to: Option<&str>,
        condition: &str,
    ) -> Rule {
        Rule {
            id: id.to_string(),
            source: RuleSource {
                law_code: format!("CODE_{id}"),
                title: format!("测试法{id}"),
                article: "第一条".to_string(),
            },
            scope: "全国".to_string(),
            subject: "用人单位".to_string(),
            action: "保存".to_string(),
            object: "工资台账".to_string(),
            condition: condition.to_string(),
            deontic: deontic.to_string(),
            valid_from: valid_from.map(str::to_string),
            valid_to: valid_to.map(str::to_string),
        }
    }

    #[test]
    fn overlap_conflict_verified() {
        let pack = RulePack {
            version: Some(1),
            rules: vec![
                rule(
                    "R1",
                    "required",
                    Some("2024-01-01"),
                    Some("2024-12-31"),
                    "C",
                ),
                rule("R2", "forbidden", Some("2024-06-01"), None, "C"),
            ],
        };
        let cs = evaluate_rules(&pack).unwrap();
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0].conflict_kind, "required_vs_forbidden");
        assert_eq!(cs[0].overlap_start.as_deref(), Some("2024-06-01"));
        assert_eq!(cs[0].overlap_end.as_deref(), Some("2024-12-31"));
    }

    #[test]
    fn boundary_and_nonoverlap_do_not_conflict() {
        let pack = RulePack {
            version: None,
            rules: vec![
                rule("A", "required", Some("2024-01-01"), Some("2024-06-01"), "C"),
                rule(
                    "B",
                    "forbidden",
                    Some("2024-06-01"),
                    Some("2024-12-31"),
                    "C",
                ),
                rule("C", "permitted", None, Some("2025-01-01"), "C"),
            ],
        };
        let cs = evaluate_rules(&pack).unwrap();
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0].conflict_kind, "permitted_vs_forbidden");
        assert_eq!(cs[0].left.id, "B");
        assert_eq!(cs[0].right.id, "C");
    }

    #[test]
    fn different_conditions_or_nonconflicting_polarities_do_not_conflict() {
        let pack = RulePack {
            version: None,
            rules: vec![
                rule("A", "required", None, None, "条件一"),
                rule("B", "forbidden", None, None, "条件二"),
                rule("C", "required", None, None, "条件一"),
                rule("D", "permitted", None, None, "条件一"),
            ],
        };
        let cs = evaluate_rules(&pack).unwrap();
        assert!(cs.is_empty());
    }

    #[test]
    fn invalid_deontic_or_date_rejected() {
        let mut bad = rule("A", "must", None, None, "");
        let pack = RulePack {
            version: None,
            rules: vec![bad.clone()],
        };
        assert!(evaluate_rules(&pack).unwrap_err().contains("deontic"));
        bad.deontic = "required".to_string();
        bad.valid_from = Some("2024-02-30".to_string());
        let pack = RulePack {
            version: None,
            rules: vec![bad],
        };
        assert!(evaluate_rules(&pack).is_err());
    }

    #[test]
    fn every_matching_rule_pair_is_reported() {
        let pack = RulePack {
            version: None,
            rules: vec![
                rule("A1", "required", None, None, "C"),
                rule("A2", "required", None, None, "C"),
                rule("B1", "forbidden", None, None, "C"),
                rule("B2", "forbidden", None, None, "C"),
            ],
        };
        let conflicts = evaluate_rules(&pack).unwrap();
        assert_eq!(conflicts.len(), 4);
        assert!(conflicts
            .iter()
            .all(|c| c.conflict_kind == "required_vs_forbidden"));
    }

    #[test]
    fn half_open_interval_intersection_excludes_touching_bounds() {
        let left = HalfOpenInterval { start: 10, end: 20 };
        let touching = HalfOpenInterval { start: 20, end: 30 };
        let overlapping = HalfOpenInterval { start: 15, end: 25 };
        assert_eq!(left.intersection(touching), None);
        assert_eq!(
            left.intersection(overlapping),
            Some(HalfOpenInterval { start: 15, end: 20 })
        );
    }

    #[test]
    fn day_conversion_roundtrips() {
        for (y, m, d) in [(1970, 1, 1), (2024, 2, 29), (2026, 12, 16), (1900, 3, 1)] {
            let z = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(z), (y, m, d));
        }
    }
}
