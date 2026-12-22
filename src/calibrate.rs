//! L3.0 controlled-language normalization + L3.1 deterministic calibrator.
//!
//! Scans every normative field of each `Norm` for a fixed, deterministic
//! lexicon of Chinese legal vague terms and emits one closed-predicate
//! `Interpretation` candidate per `(term, source eId)` pair. The
//! interpretations produced here are deliberately *unfrozen*: they carry the
//! closed binding token but `roundtrip_certified = false`, so the L3.2–L3.4
//! closure in `roundtrip` (or the L6 kernel) must certify them before they can
//! enter the frozen set `L`.

use std::collections::BTreeSet;

use crate::audit_result::{CalibrationEvidence, Interpretation};
use crate::lawcore::{LawCore, Norm};

/// The deterministic model-quorum placeholder recorded by the calibrator.
pub const CALIBRATOR_QUORUM: &str = "deterministic-calibrator";

/// Fixed deterministic lexicon of Chinese legal vague terms (L3.0).
///
/// Ordered longest/compound-first within related families so that scanning is
/// reproducible; `find_vague_terms` reports matches in this slice's order.
pub const VAGUE_TERMS: &[&str] = &[
    // Core lexicon from the roadmap examples.
    "合理",
    "及时",
    "严重",
    "重大",
    "必要",
    "适当",
    "明显",
    "较大",
    "一定比例",
    "情节严重",
    "手段恶劣",
    "造成重大损失",
    // Additional typical Chinese legal vague terms.
    "公平",
    "诚实信用",
    "公序良俗",
    "恶意",
    "紧急",
    "显著",
    "轻微",
    "巨大",
    "足以",
    "难以",
    "妥善",
    "正当",
    "酌情",
    "原则上",
    "公共利益",
];

/// Return the terms from `terms` that occur in `text`.
///
/// Deterministic: terms are reported once each, in the order of `terms`,
/// independent of where they occur in `text`. Empty terms never match.
pub fn find_vague_terms(text: &str, terms: &[&str]) -> Vec<String> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut out: Vec<String> = Vec::new();
    if text.is_empty() {
        return out;
    }
    for &term in terms {
        if term.is_empty() {
            continue;
        }
        if seen.insert(term) && text.contains(term) {
            out.push(term.to_string());
        }
    }
    out
}

/// The normative text fields of a norm that are scanned for vague terms.
fn norm_fields(norm: &Norm) -> [&str; 5] {
    [
        norm.scope.as_str(),
        norm.subject.as_str(),
        norm.action.as_str(),
        norm.object.as_str(),
        norm.condition.as_str(),
    ]
}

/// L3.0 + L3.1: calibrate a `LawCore` into deterministic `CalibrationEvidence`.
///
/// For every `(norm, term)` pair where `term` occurs in any normative field
/// (`scope`, `subject`, `action`, `object`, `condition`), one `Interpretation`
/// is produced with key `vague:{term}@{eid}` and binding `closed({term})`.
/// Identical keys are deduplicated; interpretations are returned sorted by key.
/// Interpretation entries are unfrozen (`roundtrip_certified = false`,
/// `nli_drift = 0.0`, empty per-interpretation `quorum_models`).
pub fn calibrate_source(core: &LawCore) -> CalibrationEvidence {
    let mut seen_keys: BTreeSet<String> = BTreeSet::new();
    let mut interpretations: Vec<Interpretation> = Vec::new();
    let mut witness: Vec<String> = Vec::new();

    for norm in &core.norms {
        let eid = norm.source_ref.eid.clone();
        if !eid.is_empty() && !witness.contains(&eid) {
            witness.push(eid.clone());
        }
        for field in norm_fields(norm) {
            for term in find_vague_terms(field, VAGUE_TERMS) {
                let key = format!("vague:{}@{}", term, eid);
                if !seen_keys.insert(key.clone()) {
                    continue;
                }
                interpretations.push(Interpretation {
                    key,
                    term: term.clone(),
                    binding: format!("closed({})", term),
                    roundtrip_certified: false,
                    nli_drift: 0.0,
                    quorum_models: Vec::new(),
                    source_eids: vec![eid.clone()],
                    version: norm.source_ref.version.clone(),
                    effective_from: norm.source_ref.effective_from.clone(),
                    effective_to: norm.source_ref.effective_to.clone(),
                });
            }
        }
    }

    interpretations.sort_by(|a, b| a.key.cmp(&b.key));

    CalibrationEvidence {
        interpretations,
        certs: Vec::new(),
        quorum_models: vec![CALIBRATOR_QUORUM.to_string()],
        drift_stats: Default::default(),
        non_vacuity_witness: witness,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lawcore::{Norm, SourceRef};

    fn src(eid: &str) -> SourceRef {
        SourceRef {
            eid: eid.to_string(),
            version: "2024-1".to_string(),
            effective_from: Some("2024-01-01".to_string()),
            effective_to: None,
            authority: "国务院".to_string(),
        }
    }

    fn norm(id: &str, eid: &str) -> Norm {
        Norm {
            id: id.to_string(),
            source_ref: src(eid),
            scope: "全国".to_string(),
            subject: "经营者".to_string(),
            action: "披露".to_string(),
            object: "信息".to_string(),
            condition: "年度报告".to_string(),
            deontic: "required".to_string(),
            priority_over: vec![],
            defeats: vec![],
            interp_ref: vec![],
        }
    }

    #[test]
    fn find_vague_terms_reports_matches_in_lexicon_order() {
        let found = find_vague_terms("用人单位应当及时、合理披露信息", VAGUE_TERMS);
        assert_eq!(found, vec!["合理".to_string(), "及时".to_string()]);

        let none = find_vague_terms("年度报告", VAGUE_TERMS);
        assert!(none.is_empty());

        let empty = find_vague_terms("", VAGUE_TERMS);
        assert!(empty.is_empty());

        // Custom term slice is honored, empty terms are ignored.
        let custom = find_vague_terms("abab", &["", "ba", "zz", "ab"]);
        assert_eq!(custom, vec!["ba".to_string(), "ab".to_string()]);
    }

    #[test]
    fn find_vague_terms_dedupes_and_finds_compound_terms() {
        // Repeated occurrences are reported once.
        let once = find_vague_terms("合理合理合理", &["合理"]);
        assert_eq!(once, vec!["合理".to_string()]);

        // Compound and simple terms both match, in lexicon order.
        let compound = find_vague_terms("情节严重", VAGUE_TERMS);
        assert_eq!(compound, vec!["严重".to_string(), "情节严重".to_string()]);
    }

    #[test]
    fn calibrate_source_builds_unfrozen_interpretations_per_term_and_eid() {
        let mut n = norm("A", "art-1");
        n.subject = "经营者".to_string();
        n.action = "及时披露".to_string();
        n.object = "重大信息".to_string();
        n.source_ref.version = "2024-2".to_string();
        n.source_ref.effective_to = Some("2025-12-31".to_string());
        let core = LawCore { norms: vec![n] };

        let ev = calibrate_source(&core);
        let keys: Vec<&str> = ev.interpretations.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, vec!["vague:及时@art-1", "vague:重大@art-1"]);

        let timely = ev
            .interpretations
            .iter()
            .find(|i| i.key == "vague:及时@art-1")
            .unwrap();
        assert_eq!(timely.term, "及时");
        assert_eq!(timely.binding, "closed(及时)");
        assert!(!timely.roundtrip_certified);
        assert_eq!(timely.nli_drift, 0.0);
        assert!(timely.quorum_models.is_empty());
        assert_eq!(timely.source_eids, vec!["art-1".to_string()]);
        assert_eq!(timely.version, "2024-2");
        assert_eq!(timely.effective_from.as_deref(), Some("2024-01-01"));
        assert_eq!(timely.effective_to.as_deref(), Some("2025-12-31"));

        assert_eq!(ev.quorum_models, vec![CALIBRATOR_QUORUM.to_string()]);
        assert!(ev.drift_stats.is_empty());
        assert_eq!(ev.non_vacuity_witness, vec!["art-1".to_string()]);
        assert!(ev.certs.is_empty());
    }

    #[test]
    fn calibrate_source_is_deterministic_across_runs() {
        let mut a = norm("A", "art-1");
        a.action = "合理披露".to_string();
        let mut b = norm("B", "art-2");
        b.condition = "情节严重".to_string();
        let core = LawCore { norms: vec![a, b] };

        let first = calibrate_source(&core);
        let second = calibrate_source(&core);
        assert_eq!(
            serde_json::to_string(&first).unwrap(),
            serde_json::to_string(&second).unwrap()
        );
        // Sorted by key for a canonical order.
        let mut sorted: Vec<String> = first
            .interpretations
            .iter()
            .map(|i| i.key.clone())
            .collect();
        let original = sorted.clone();
        sorted.sort();
        assert_eq!(original, sorted);
    }

    #[test]
    fn calibrate_source_dedupes_same_term_across_fields() {
        let mut n = norm("A", "art-1");
        n.subject = "合理经营者".to_string();
        n.action = "合理披露".to_string();
        n.condition = "合理期限".to_string();
        let core = LawCore { norms: vec![n] };

        let ev = calibrate_source(&core);
        let reasonable: Vec<&Interpretation> = ev
            .interpretations
            .iter()
            .filter(|i| i.term == "合理")
            .collect();
        assert_eq!(reasonable.len(), 1);
        assert_eq!(reasonable[0].key, "vague:合理@art-1");
        assert_eq!(reasonable[0].binding, "closed(合理)");
    }

    #[test]
    fn calibrate_source_separates_eids_and_dedupes_witness() {
        let core = LawCore {
            norms: vec![norm("A", "art-1"), norm("B", "art-1"), norm("C", "art-2")],
        };
        let mut core_t = core.clone();
        core_t.norms[0].action = "合理披露".to_string();
        core_t.norms[1].object = "合理信息".to_string();
        core_t.norms[2].action = "及时报送".to_string();

        let ev = calibrate_source(&core_t);
        // Same eid + same term dedupes across norms; keys are sorted.
        let keys: Vec<&str> = ev.interpretations.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, vec!["vague:及时@art-2", "vague:合理@art-1"]);
        // Witness is unique source eids in core order.
        assert_eq!(
            ev.non_vacuity_witness,
            vec!["art-1".to_string(), "art-2".to_string()]
        );
    }

    #[test]
    fn calibrate_source_on_vacuous_core_is_empty() {
        let core = LawCore::default();
        let ev = calibrate_source(&core);
        assert!(ev.interpretations.is_empty());
        assert!(ev.certs.is_empty());
        assert!(ev.non_vacuity_witness.is_empty());
        assert!(ev.drift_stats.is_empty());
        assert_eq!(ev.quorum_models, vec![CALIBRATOR_QUORUM.to_string()]);
    }

    #[test]
    fn calibrate_source_clean_norm_has_no_vague_terms() {
        let core = LawCore {
            norms: vec![norm("A", "art-1")],
        };
        let ev = calibrate_source(&core);
        assert!(ev.interpretations.is_empty());
        // The core still has a source eid witness.
        assert_eq!(ev.non_vacuity_witness, vec!["art-1".to_string()]);
    }
}
