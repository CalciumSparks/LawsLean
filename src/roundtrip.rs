//! L3.2 roundtrip closure, L3.3 redundant signals, L3.4 freeze, and D5 on
//! non-convergence.
//!
//! Deterministic simulation of the T1→T2→T3 roundtrip closure: every
//! candidate `Interpretation` (typically from `calibrate::calibrate_source`)
//! is grounded against the source norm text, assigned a deterministic NLI
//! drift figure, repaired up to the iteration budget, and — only when every
//! candidate certifies — frozen into the certified set `L`. Candidates that
//! still fail after `max_iters` iterations produce one
//! `D5CalibrationDrift` defect each and are never marked certified.
//!
//! An empty candidate set is vacuous and always yields D5: a vacuous
//! `rigorous` is forbidden (schema §8.4).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audit_result::{CalibrationEvidence, Defect, DefectKind, Interpretation, RoundtripCert};
use crate::lawcore::LawCore;

/// Default roundtrip iteration budget (L3.2).
pub const MAX_ROUNDTRIP_ITERS: usize = 3;

/// Drift threshold: `nli_drift >= NLI_DRIFT_LIMIT` fails verification.
pub const NLI_DRIFT_LIMIT: f64 = 0.5;

/// Stage label carried by every roundtrip certificate.
pub const ROUNDTRIP_STAGE: &str = "T1->T2->T3";

/// Placeholder model quorum recorded by the deterministic calibrator.
pub const DETERMINISTIC_CALIBRATOR: &str = "deterministic-calibrator";

/// Repair stage labels: T1 rewrites a non-closed binding, T2 synthesizes a
/// missing binding, T3 re-aligns a closed binding that lost its term.
pub const REPAIR_STAGE_T1: &str = "T1";
pub const REPAIR_STAGE_T2: &str = "T2";
pub const REPAIR_STAGE_T3: &str = "T3";

/// A single deterministic binding repair the closure would apply to a
/// candidate (optional diagnostic view; see `repair_plan`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RepairCandidate {
    pub interpretation_key: String,
    pub stage: String,
    pub drift: f64,
}

/// Deterministic drift signal for a term over grounded norm text:
/// `0.1 + 0.05 * occurrences`, capped at `0.9` (16 or more occurrences).
/// Clean decimal stepping (`(10 + 5*n) / 100`) keeps the value reproducible.
pub fn deterministic_drift(term: &str, text: &str) -> f64 {
    let occurrences = if term.is_empty() {
        0
    } else {
        text.matches(term).count().min(16)
    };
    (10 + 5 * occurrences) as f64 / 100.0
}

/// Grounded normative text for an interpretation: every norm in `core` whose
/// `source_ref.eid` appears in `interp.source_eids` contributes its
/// `scope`, `subject`, `action`, `object` and `condition` fields, joined by
/// spaces (the same fields `calibrate_source` scans).
pub fn source_norm_text(core: &LawCore, interp: &Interpretation) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for norm in &core.norms {
        let matched = interp
            .source_eids
            .iter()
            .any(|eid| eid == &norm.source_ref.eid);
        if !matched {
            continue;
        }
        for field in [
            norm.scope.as_str(),
            norm.subject.as_str(),
            norm.action.as_str(),
            norm.object.as_str(),
            norm.condition.as_str(),
        ] {
            if !field.is_empty() {
                parts.push(field);
            }
        }
    }
    parts.join(" ")
}

/// Deterministic T1→T2→T3 roundtrip verification of one interpretation.
///
/// Equivalent iff the trimmed binding is non-empty, starts with `closed(`,
/// contains the (non-empty) term, and `nli_drift < 0.5`. `norm_text` is the
/// grounded source text the drift was computed from.
pub fn verify_interpretation(interp: &Interpretation, norm_text: &str) -> RoundtripCert {
    let _ = norm_text;
    let binding = interp.binding.trim();
    let term = interp.term.trim();
    let equivalent = !binding.is_empty()
        && !term.is_empty()
        && binding.starts_with("closed(")
        && binding.contains(term)
        && interp.nli_drift < NLI_DRIFT_LIMIT;
    RoundtripCert {
        interpretation: interp.key.clone(),
        equivalent,
        stage: ROUNDTRIP_STAGE.to_string(),
        nli_drift: interp.nli_drift,
    }
}

/// Which deterministic binding repair applies, if any. An empty term has
/// nothing to bind and is therefore unrepairable.
fn pending_repair_stage(interp: &Interpretation) -> Option<&'static str> {
    let term = interp.term.trim();
    if term.is_empty() {
        return None;
    }
    let binding = interp.binding.trim();
    if binding.is_empty() {
        return Some(REPAIR_STAGE_T2);
    }
    if !binding.starts_with("closed(") {
        return Some(REPAIR_STAGE_T1);
    }
    if !binding.contains(term) {
        return Some(REPAIR_STAGE_T3);
    }
    None
}

/// Apply the pending deterministic binding repair in place, returning the
/// stage that was applied.
fn apply_repair(interp: &mut Interpretation) -> Option<&'static str> {
    let stage = pending_repair_stage(interp)?;
    let term = interp.term.trim().to_string();
    interp.binding = format!("closed({})", term);
    Some(stage)
}

/// Deterministic list of repairs the closure would apply to `candidates`
/// (does not mutate; drift is computed from the grounded norm text).
pub fn repair_plan(core: &LawCore, candidates: &CalibrationEvidence) -> Vec<RepairCandidate> {
    let mut out = Vec::new();
    for interp in &candidates.interpretations {
        let text = source_norm_text(core, interp);
        let drift = deterministic_drift(&interp.term, &text);
        if let Some(stage) = pending_repair_stage(interp) {
            out.push(RepairCandidate {
                interpretation_key: interp.key.clone(),
                stage: stage.to_string(),
                drift,
            });
        }
    }
    out
}

/// L3.3 redundant freeze-gate signals: the roundtrip certificate must pass
/// and provenance/key signals needed by `Interpretation::frozen_and_certified`
/// must be present.
fn is_certifiable(interp: &Interpretation, norm_text: &str) -> bool {
    !interp.key.trim().is_empty()
        && !interp.source_eids.is_empty()
        && verify_interpretation(interp, norm_text).equivalent
}

/// L3.2–L3.4: close the roundtrip for every candidate, then freeze iff all
/// candidates certify within `max_iters` iterations.
///
/// Each iteration, for every candidate: recompute `nli_drift` from the
/// grounded norm text via `deterministic_drift`, apply a deterministic
/// scoped binding repair (T1/T2/T3) when applicable, and verify.
///
/// - If all candidates certify: freeze (`roundtrip_certified = true`,
///   placeholder `quorum_models` when empty, `certs` filled with
///   `equivalent = true`, `drift_stats` per key, and a non-vacuity witness
///   from source eIds) and return no defects.
/// - If the candidate set is empty: return a single vacuous-calibration D5.
/// - If any candidate still fails after `max_iters`: do not freeze, leave
///   failed candidates uncertified, and return one
///   `DefectKind::D5CalibrationDrift` per failing candidate.
pub fn close_roundtrip(
    core: &LawCore,
    candidates: &CalibrationEvidence,
    max_iters: usize,
) -> (CalibrationEvidence, Vec<Defect>) {
    let mut evidence = candidates.clone();

    if evidence.interpretations.is_empty() {
        return (
            evidence,
            vec![Defect::new(
                DefectKind::D5CalibrationDrift,
                vec!["calibration:L-empty".to_string()],
                "calibration set L is empty (vacuous rigorous forbidden)",
                "no interpretation candidates to close roundtrip",
            )],
        );
    }

    let mut certified = vec![false; evidence.interpretations.len()];

    for _ in 0..max_iters {
        let mut all_certified = true;
        for (i, interp) in evidence.interpretations.iter_mut().enumerate() {
            let text = source_norm_text(core, interp);
            interp.nli_drift = deterministic_drift(&interp.term, &text);
            apply_repair(interp);
            let ok = is_certifiable(interp, &text);
            certified[i] = ok;
            if !ok {
                all_certified = false;
            }
        }
        if all_certified {
            break;
        }
    }

    if certified.iter().all(|ok| *ok) {
        freeze(&mut evidence, core);
        return (evidence, Vec::new());
    }

    let mut defects = Vec::new();
    for (i, interp) in evidence.interpretations.iter_mut().enumerate() {
        if certified[i] {
            continue;
        }
        interp.roundtrip_certified = false;
        let eids = if interp.source_eids.is_empty() {
            if interp.key.trim().is_empty() {
                vec!["calibration:unknown".to_string()]
            } else {
                vec![interp.key.clone()]
            }
        } else {
            interp.source_eids.clone()
        };
        defects.push(Defect::new(
            DefectKind::D5CalibrationDrift,
            eids,
            format!(
                "roundtrip closure did not converge for '{}' within {} iteration(s)",
                interp.key, max_iters
            ),
            format!(
                "term={} binding={} drift={:.2} stage={}",
                interp.term, interp.binding, interp.nli_drift, ROUNDTRIP_STAGE
            ),
        ));
    }
    (evidence, defects)
}

/// L3.4 freeze: certify every interpretation, fill placeholder quorum when
/// empty, fill certificates, per-key drift stats and the non-vacuity witness.
fn freeze(evidence: &mut CalibrationEvidence, core: &LawCore) {
    for interp in &mut evidence.interpretations {
        interp.roundtrip_certified = true;
        if interp.quorum_models.is_empty() {
            interp.quorum_models = vec![DETERMINISTIC_CALIBRATOR.to_string()];
        }
    }

    evidence.certs = evidence
        .interpretations
        .iter()
        .map(|interp| RoundtripCert {
            interpretation: interp.key.clone(),
            equivalent: true,
            stage: ROUNDTRIP_STAGE.to_string(),
            nli_drift: interp.nli_drift,
        })
        .collect();

    if evidence.quorum_models.is_empty() {
        evidence.quorum_models = vec![DETERMINISTIC_CALIBRATOR.to_string()];
    }

    let mut drift_stats: BTreeMap<String, f64> = BTreeMap::new();
    for interp in &evidence.interpretations {
        drift_stats.insert(interp.key.clone(), interp.nli_drift);
    }
    evidence.drift_stats = drift_stats;

    if evidence.non_vacuity_witness.is_empty() {
        let mut witness: Vec<String> = Vec::new();
        for interp in &evidence.interpretations {
            for eid in &interp.source_eids {
                if !eid.is_empty() && !witness.contains(eid) {
                    witness.push(eid.clone());
                }
            }
        }
        if witness.is_empty() {
            for norm in &core.norms {
                let eid = &norm.source_ref.eid;
                if !eid.is_empty() && !witness.contains(eid) {
                    witness.push(eid.clone());
                }
            }
        }
        evidence.non_vacuity_witness = witness;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit_result::{audit_core, kernel_sign_off, AuditResult};
    use crate::calibrate::calibrate_source;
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

    fn norm(id: &str, eid: &str, action: &str) -> Norm {
        Norm {
            id: id.to_string(),
            source_ref: src(eid),
            scope: "全国".to_string(),
            subject: "经营者".to_string(),
            action: action.to_string(),
            object: "信息".to_string(),
            condition: "年度报告".to_string(),
            deontic: "required".to_string(),
            priority_over: vec![],
            defeats: vec![],
            interp_ref: vec![],
        }
    }

    fn interp(key: &str, term: &str, binding: &str) -> Interpretation {
        Interpretation {
            key: key.to_string(),
            term: term.to_string(),
            binding: binding.to_string(),
            roundtrip_certified: false,
            nli_drift: 0.0,
            quorum_models: Vec::new(),
            source_eids: vec!["art-1".to_string()],
            version: "2024-1".to_string(),
            effective_from: Some("2024-01-01".to_string()),
            effective_to: None,
        }
    }

    fn evidence(interps: Vec<Interpretation>) -> CalibrationEvidence {
        CalibrationEvidence {
            interpretations: interps,
            ..CalibrationEvidence::default()
        }
    }

    #[test]
    fn verify_interpretation_checks_closed_binding_term_and_drift() {
        let mut ok = interp("vague:合理@art-1", "合理", "closed(合理)");
        ok.nli_drift = 0.2;
        let cert = verify_interpretation(&ok, "合理披露");
        assert!(cert.equivalent);
        assert_eq!(cert.interpretation, "vague:合理@art-1");
        assert_eq!(cert.stage, "T1->T2->T3");
        assert_eq!(cert.nli_drift, 0.2);

        // Not a closed binding.
        assert!(!verify_interpretation(&interp("k", "合理", "O(披露)"), "").equivalent);
        // Empty binding.
        assert!(!verify_interpretation(&interp("k", "合理", "   "), "").equivalent);
        // Closed binding that does not contain the term.
        assert!(!verify_interpretation(&interp("k", "合理", "closed(及时)"), "").equivalent);
        // Empty term cannot certify even with `closed(` visible.
        assert!(!verify_interpretation(&interp("k", "", "closed("), "").equivalent);
        // Drift boundary: 0.49 passes, 0.5 fails.
        let mut low = interp("k", "合理", "closed(合理)");
        low.nli_drift = 0.49;
        assert!(verify_interpretation(&low, "").equivalent);
        let mut high = interp("k", "合理", "closed(合理)");
        high.nli_drift = 0.5;
        let cert = verify_interpretation(&high, "");
        assert!(!cert.equivalent);
        assert_eq!(cert.stage, "T1->T2->T3");
        assert_eq!(cert.nli_drift, 0.5);
    }

    #[test]
    fn deterministic_drift_counts_occurrences_and_caps() {
        assert_eq!(deterministic_drift("合理", "合理披露"), 0.15);
        assert_eq!(deterministic_drift("合理", "合理合理"), 0.2);
        assert_eq!(deterministic_drift("合理", "年度报告"), 0.1);
        assert_eq!(deterministic_drift("", "合理合理"), 0.1);
        assert_eq!(deterministic_drift("合理", &"合理".repeat(8)), 0.5);
        assert_eq!(deterministic_drift("合理", &"合理".repeat(16)), 0.9);
        assert_eq!(deterministic_drift("合理", &"合理".repeat(40)), 0.9);
    }

    #[test]
    fn close_roundtrip_freezes_calibrated_candidates_and_audits_rigorous() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "及时披露")],
        };
        let candidates = calibrate_source(&core);
        assert_eq!(candidates.interpretations.len(), 1);
        assert!(!candidates.interpretations[0].roundtrip_certified);
        assert!(candidates.verify().is_err());

        let (closed, defects) = close_roundtrip(&core, &candidates, MAX_ROUNDTRIP_ITERS);
        assert!(defects.is_empty(), "defects={defects:?}");
        assert!(closed.verify().is_ok());

        let frozen = &closed.interpretations[0];
        assert_eq!(frozen.key, "vague:及时@art-1");
        assert!(frozen.roundtrip_certified);
        assert!(frozen.frozen_and_certified());
        assert_eq!(frozen.nli_drift, 0.15);
        assert_eq!(
            frozen.quorum_models,
            vec![DETERMINISTIC_CALIBRATOR.to_string()]
        );
        assert_eq!(
            closed.quorum_models,
            vec![DETERMINISTIC_CALIBRATOR.to_string()]
        );
        assert_eq!(closed.certs.len(), 1);
        assert!(closed.certs[0].equivalent);
        assert_eq!(closed.certs[0].interpretation, "vague:及时@art-1");
        assert_eq!(closed.certs[0].stage, "T1->T2->T3");
        assert_eq!(closed.certs[0].nli_drift, 0.15);
        assert_eq!(closed.drift_stats.get("vague:及时@art-1"), Some(&0.15));
        assert_eq!(closed.non_vacuity_witness, vec!["art-1".to_string()]);

        // Frozen evidence audits as rigorous and passes kernel sign-off.
        let result = audit_core(&core, &closed, &[]);
        assert_eq!(result.label(), "rigorous");
        assert!(kernel_sign_off(&result).is_ok());

        // Input candidate evidence is untouched.
        assert!(!candidates.interpretations[0].roundtrip_certified);
    }

    #[test]
    fn close_roundtrip_repairs_bindings_within_budget() {
        let core = LawCore {
            norms: vec![
                norm("A", "art-1", "合理披露"),
                norm("B", "art-2", "合理报送"),
                norm("C", "art-3", "合理保存"),
            ],
        };
        // T1: non-closed binding; T2: empty binding; T3: closed but wrong term.
        let mut a = interp("vague:合理@art-1", "合理", "O(披露)");
        a.source_eids = vec!["art-1".to_string()];
        let mut b = interp("vague:合理@art-2", "合理", "");
        b.source_eids = vec!["art-2".to_string()];
        let mut c = interp("vague:合理@art-3", "合理", "closed(other)");
        c.source_eids = vec!["art-3".to_string()];
        let candidates = evidence(vec![a, b, c]);

        let plan = repair_plan(&core, &candidates);
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[0].stage, "T1");
        assert_eq!(plan[1].stage, "T2");
        assert_eq!(plan[2].stage, "T3");
        assert_eq!(plan[0].drift, 0.15);
        assert_eq!(plan[0].interpretation_key, "vague:合理@art-1");

        for budget in [1usize, MAX_ROUNDTRIP_ITERS] {
            let (closed, defects) = close_roundtrip(&core, &candidates, budget);
            assert!(defects.is_empty(), "budget {budget}: {defects:?}");
            assert_eq!(closed.interpretations.len(), 3);
            for frozen in &closed.interpretations {
                assert_eq!(frozen.binding, "closed(合理)");
                assert!(frozen.roundtrip_certified);
                assert!(frozen.frozen_and_certified());
                assert_eq!(frozen.nli_drift, 0.15);
            }
            assert!(closed.verify().is_ok());
            assert_eq!(closed.certs.len(), 3);
            assert!(closed.certs.iter().all(|c| c.equivalent));
            assert_eq!(closed.drift_stats.len(), 3);
        }
    }

    #[test]
    fn close_roundtrip_realigns_closed_binding_missing_term() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "合理披露")],
        };
        let candidates = evidence(vec![interp("vague:合理@art-1", "合理", "closed(")]);
        let (closed, defects) = close_roundtrip(&core, &candidates, 1);
        assert!(defects.is_empty(), "defects={defects:?}");
        assert_eq!(closed.interpretations[0].binding, "closed(合理)");
        assert!(closed.interpretations[0].roundtrip_certified);
        assert!(closed.verify().is_ok());
    }

    #[test]
    fn close_roundtrip_zero_budget_does_not_certify() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "合理披露")],
        };
        let candidates = evidence(vec![interp("vague:合理@art-1", "合理", "closed(合理)")]);
        let (out, defects) = close_roundtrip(&core, &candidates, 0);
        assert_eq!(defects.len(), 1);
        assert_eq!(defects[0].kind, DefectKind::D5CalibrationDrift);
        assert_eq!(defects[0].eids, vec!["art-1".to_string()]);
        assert!(!out.interpretations[0].roundtrip_certified);
        assert!(out.certs.is_empty());
        assert!(out.verify().is_err());
    }

    #[test]
    fn close_roundtrip_empty_term_is_unrepairable_d5() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "合理披露")],
        };
        let bad = interp("vague:@art-1", "", "closed(");
        let candidates = evidence(vec![bad]);
        assert!(repair_plan(&core, &candidates).is_empty());

        let (out, defects) = close_roundtrip(&core, &candidates, MAX_ROUNDTRIP_ITERS);
        assert_eq!(defects.len(), 1);
        assert_eq!(defects[0].kind, DefectKind::D5CalibrationDrift);
        assert_eq!(defects[0].eids, vec!["art-1".to_string()]);
        assert!(defects[0].message.contains("vague:@art-1"));
        assert!(!out.interpretations[0].roundtrip_certified);
        assert!(out.certs.is_empty());
        assert!(out.verify().is_err());

        // D5 defect carries non-empty eIds, so the kernel accepts the shape.
        let res = AuditResult::Defective {
            defects: defects.clone(),
        };
        assert!(kernel_sign_off(&res).is_ok());
    }

    #[test]
    fn close_roundtrip_high_drift_non_convergence_yields_d5() {
        let repeated = "合理".repeat(8); // 8 occurrences → drift 0.5, not < 0.5
        let core = LawCore {
            norms: vec![norm("A", "art-1", &repeated)],
        };
        let candidates = evidence(vec![interp("vague:合理@art-1", "合理", "closed(合理)")]);
        let (out, defects) = close_roundtrip(&core, &candidates, MAX_ROUNDTRIP_ITERS);
        assert_eq!(defects.len(), 1);
        assert_eq!(defects[0].kind, DefectKind::D5CalibrationDrift);
        assert_eq!(defects[0].eids, vec!["art-1".to_string()]);
        assert_eq!(out.interpretations[0].nli_drift, 0.5);
        assert_eq!(out.interpretations[0].binding, "closed(合理)");
        assert!(!out.interpretations[0].roundtrip_certified);
        assert!(out.certs.is_empty());
        assert!(out.verify().is_err());
    }

    #[test]
    fn close_roundtrip_vacuous_candidates_yield_d5() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "及时披露")],
        };
        let (out, defects) =
            close_roundtrip(&core, &CalibrationEvidence::default(), MAX_ROUNDTRIP_ITERS);
        assert_eq!(defects.len(), 1);
        assert_eq!(defects[0].kind, DefectKind::D5CalibrationDrift);
        assert!(!defects[0].eids.is_empty());
        assert!(out.interpretations.is_empty());
        assert!(out.verify().is_err());

        // A core with no vague terms calibrates to an empty set → vacuous D5.
        let clean = LawCore {
            norms: vec![norm("A", "art-1", "披露")],
        };
        let candidates = calibrate_source(&clean);
        assert!(candidates.interpretations.is_empty());
        let (out_clean, defects) = close_roundtrip(&clean, &candidates, MAX_ROUNDTRIP_ITERS);
        assert_eq!(defects.len(), 1);
        assert_eq!(defects[0].kind, DefectKind::D5CalibrationDrift);
        assert!(out_clean.interpretations.is_empty());
    }

    #[test]
    fn close_roundtrip_requires_provenance_signal() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "合理披露")],
        };
        let mut bad = interp("vague:合理", "合理", "closed(合理)");
        bad.source_eids.clear();
        let (out, defects) = close_roundtrip(&core, &evidence(vec![bad]), MAX_ROUNDTRIP_ITERS);
        assert_eq!(defects.len(), 1);
        assert_eq!(defects[0].kind, DefectKind::D5CalibrationDrift);
        assert_eq!(defects[0].eids, vec!["vague:合理".to_string()]);
        assert!(!out.interpretations[0].roundtrip_certified);
    }

    #[test]
    fn close_roundtrip_is_deterministic_and_idempotent() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "及时披露重大信息")],
        };
        let candidates = calibrate_source(&core);
        let (first, d1) = close_roundtrip(&core, &candidates, MAX_ROUNDTRIP_ITERS);
        let (second_run, d2) = close_roundtrip(&core, &candidates, MAX_ROUNDTRIP_ITERS);
        assert!(d1.is_empty());
        assert!(d2.is_empty());
        let first_json = serde_json::to_string(&first).unwrap();
        assert_eq!(first_json, serde_json::to_string(&second_run).unwrap());

        // Re-closing already frozen evidence changes nothing.
        let (again, d3) = close_roundtrip(&core, &first, MAX_ROUNDTRIP_ITERS);
        assert!(d3.is_empty());
        assert_eq!(first_json, serde_json::to_string(&again).unwrap());

        // Candidate order is canonical (sorted by key from calibrate_source).
        let keys: Vec<&str> = first
            .interpretations
            .iter()
            .map(|i| i.key.as_str())
            .collect();
        assert!(keys.windows(2).all(|w| w[0] <= w[1]));
    }
}
