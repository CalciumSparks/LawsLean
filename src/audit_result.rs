//! L6 `AuditResult` contract and the five defect kinds (D1–D5).
//!
//! The auditor emits exactly one of three legal shapes:
//! - `rigorous`: no defect under the frozen calibration set `L` with a
//!   non-vacuity witness and a certificate bundle;
//! - `defective`: every defect carries eIds, evidence and an argument chain;
//! - `rejected`: malformed IR / unresolved interpretation (L6 rejection).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::kernel::{adjudicate, KernelConflict, NormFacts, Verdict};
use crate::lawcore::{EId, InterpKey, LawCore, MalformedIr};

/// A frozen interpretation from the calibration layer (L3.4), carrying its
/// certificate fields so the kernel can re-check it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Interpretation {
    pub key: InterpKey,
    pub term: String,
    /// Closed predicate rendered as a deterministic token; must be non-empty.
    pub binding: String,
    pub roundtrip_certified: bool,
    pub nli_drift: f64,
    pub quorum_models: Vec<String>,
    pub source_eids: Vec<EId>,
    pub version: String,
    pub effective_from: Option<String>,
    pub effective_to: Option<String>,
}

impl Interpretation {
    /// L3.4 freeze gate: certificate fields and non-vacuity witness must be present.
    pub fn frozen_and_certified(&self) -> bool {
        !self.key.trim().is_empty()
            && !self.term.trim().is_empty()
            && !self.binding.trim().is_empty()
            && self.roundtrip_certified
            && !self.quorum_models.is_empty()
            && !self.source_eids.is_empty()
    }
}

/// A roundtrip certificate (T1→T2→T3 logical-equivalence check).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoundtripCert {
    pub interpretation: InterpKey,
    pub equivalent: bool,
    pub stage: String,
    pub nli_drift: f64,
}

/// Calibration evidence bundled with a `rigorous` verdict (schema §1).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CalibrationEvidence {
    pub interpretations: Vec<Interpretation>,
    pub certs: Vec<RoundtripCert>,
    pub quorum_models: Vec<String>,
    pub drift_stats: BTreeMap<String, f64>,
    /// Non-vacuity witness: at least one interpretation and one active norm.
    pub non_vacuity_witness: Vec<String>,
}

impl CalibrationEvidence {
    pub fn certified_interp_keys(&self) -> BTreeSet<InterpKey> {
        self.interpretations
            .iter()
            .filter(|i| i.frozen_and_certified())
            .map(|i| i.key.clone())
            .collect()
    }

    /// Kernel re-check of every calibration certificate (A4).
    pub fn verify(&self) -> Result<(), String> {
        if self.interpretations.is_empty() {
            return Err("empty calibration set L (vacuous rigorous)".to_string());
        }
        if self.non_vacuity_witness.is_empty() {
            return Err("missing non-vacuity witness".to_string());
        }
        for interp in &self.interpretations {
            if !interp.frozen_and_certified() {
                return Err(format!(
                    "interpretation '{}' is not frozen/certified",
                    interp.key
                ));
            }
        }
        for cert in &self.certs {
            if !cert.equivalent {
                return Err(format!(
                    "roundtrip certificate for '{}' is not equivalent",
                    cert.interpretation
                ));
            }
            if cert.nli_drift >= 0.5 {
                return Err(format!(
                    "interpretation '{}' drift {} exceeds threshold",
                    cert.interpretation, cert.nli_drift
                ));
            }
        }
        if self.quorum_models.is_empty() {
            return Err("missing model quorum".to_string());
        }
        Ok(())
    }
}

/// The five defect kinds (schema §4).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum DefectKind {
    /// D1: dangling reference / undefined term / unresolved interpRef.
    D1Dangling,
    /// D2: overlapping exceptions without a defined priority (⊗).
    D2UnrankedOverlap,
    /// D3: interpretations diverge on the same fact.
    D3CrossInterpretation,
    /// D4: obligation–prohibition / permission–prohibition conflict (witness).
    D4Unsatisfiable,
    /// D5: calibration drift / non-convergence.
    D5CalibrationDrift,
}

impl DefectKind {
    pub fn code(self) -> &'static str {
        match self {
            DefectKind::D1Dangling => "D1",
            DefectKind::D2UnrankedOverlap => "D2",
            DefectKind::D3CrossInterpretation => "D3",
            DefectKind::D4Unsatisfiable => "D4",
            DefectKind::D5CalibrationDrift => "D5",
        }
    }
}

/// A defect with eIds, evidence and an argument chain.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Defect {
    pub kind: DefectKind,
    pub eids: Vec<EId>,
    pub message: String,
    pub evidence: String,
}

impl Defect {
    pub fn new(
        kind: DefectKind,
        eids: Vec<EId>,
        message: impl Into<String>,
        evidence: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            eids,
            message: message.into(),
            evidence: evidence.into(),
        }
    }
}

/// The three legal `AuditResult` shapes (schema §1).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AuditResult {
    Rigorous {
        /// Frozen interpretation count of L.
        interpretations: usize,
        evidence: CalibrationEvidence,
        /// Proof-term token: every active norm got a unique verdict under L.
        proof_term: String,
    },
    Defective {
        defects: Vec<Defect>,
    },
    Rejected {
        malformed: MalformedIr,
    },
}

impl AuditResult {
    pub fn label(&self) -> &'static str {
        match self {
            AuditResult::Rigorous { .. } => "rigorous",
            AuditResult::Defective { .. } => "defective",
            AuditResult::Rejected { .. } => "rejected",
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            AuditResult::Rigorous { .. } => 0,
            AuditResult::Defective { .. } | AuditResult::Rejected { .. } => 1,
        }
    }
}

/// The minimal trusted kernel (L6): re-check an AuditResult's certificates and
/// never accept an unresolved interpretation, cycle, or vacuous rigorous.
pub fn kernel_sign_off(result: &AuditResult) -> Result<(), String> {
    match result {
        AuditResult::Rigorous {
            interpretations,
            evidence,
            proof_term,
        } => {
            evidence.verify()?;
            if *interpretations == 0 {
                return Err("rigorous with empty interpretation set (vacuous)".to_string());
            }
            if proof_term.trim().is_empty() {
                return Err("missing proof term".to_string());
            }
            if evidence.interpretations.len() != *interpretations {
                return Err("interpretation count mismatch".to_string());
            }
            Ok(())
        }
        AuditResult::Defective { defects } => {
            if defects.is_empty() {
                return Err("defective shape with no defect".to_string());
            }
            for defect in defects {
                if defect.eids.is_empty() {
                    return Err(format!(
                        "defect {} lacks eId provenance",
                        defect.kind.code()
                    ));
                }
            }
            Ok(())
        }
        AuditResult::Rejected { malformed } => match malformed {
            MalformedIr::MissingSourceRef { .. }
            | MalformedIr::InvalidInterval { .. }
            | MalformedIr::InvalidDeontic { .. }
            | MalformedIr::UnknownNormRef { .. }
            | MalformedIr::UnresolvedInterpRef { .. }
            | MalformedIr::CyclicPriority { .. } => Ok(()),
        },
    }
}

/// Run the L4 audits over a well-formed core and produce an AuditResult.
///
/// - `Rejected`: malformed IR or unresolved interpretation (L6 gate first).
/// - `Defective`: D2 unranked active overlaps, D4 undefeated conflicting pairs,
///   D5 unfrozen/unconverged calibration entries, D3 interpretation divergence.
/// - `Rigorous`: no defect; interpretation set L with non-vacuity witness.
pub fn audit_core(
    core: &LawCore,
    evidence: &CalibrationEvidence,
    pending_d5: &[String],
) -> AuditResult {
    let frozen = evidence.certified_interp_keys();
    if let Err(malformed) = core.wellformed(&frozen) {
        return AuditResult::Rejected { malformed };
    }

    let mut defects: Vec<Defect> = Vec::new();
    let map: BTreeMap<&str, &crate::lawcore::Norm> = core.by_id();
    let eid_of = |id: &str| -> EId {
        map.get(id)
            .map(|n| n.source_ref.eid.clone())
            .unwrap_or_default()
    };

    // A4 + §8.4: empty calibration set L must never yield a vacuous rigorous.
    if frozen.is_empty() {
        defects.push(Defect::new(
            DefectKind::D5CalibrationDrift,
            vec!["calibration:L-empty".to_string()],
            "calibration set L is empty (vacuous rigorous forbidden)",
            "no frozen, certified Interpretation in L",
        ));
    }

    // D5: calibration entries that are unfrozen or unconverged
    for interp in &evidence.interpretations {
        if !interp.frozen_and_certified() {
            defects.push(Defect::new(
                DefectKind::D5CalibrationDrift,
                interp.source_eids.clone(),
                format!("interpretation '{}' not frozen/certified", interp.key),
                interp.binding.clone(),
            ));
        }
    }
    for cert in &evidence.certs {
        if !cert.equivalent || cert.nli_drift >= 0.5 {
            let eids = evidence
                .interpretations
                .iter()
                .find(|i| i.key == cert.interpretation)
                .map(|i| i.source_eids.clone())
                .unwrap_or_default();
            defects.push(Defect::new(
                DefectKind::D5CalibrationDrift,
                eids,
                format!(
                    "roundtrip for '{}' not equivalent or drift {} exceeded",
                    cert.interpretation, cert.nli_drift
                ),
                cert.stage.clone(),
            ));
        }
    }
    for pending in pending_d5 {
        defects.push(Defect::new(
            DefectKind::D5CalibrationDrift,
            vec![pending.clone()],
            "calibration did not converge within budget",
            pending.clone(),
        ));
    }

    // D2: active norms resolving to an unranked ambiguity
    let active: BTreeSet<String> = core.norms.iter().map(|n| n.id.clone()).collect();
    if let crate::lawcore::Resolution::Ambiguous(ids) = core.resolve_active(&active) {
        let eids: Vec<EId> = ids.iter().map(|id| eid_of(id)).collect();
        defects.push(Defect::new(
            DefectKind::D2UnrankedOverlap,
            eids,
            format!("unranked overlap among {}", ids.join(", ")),
            ids.join(" ⊗ "),
        ));
    }

    // D4: undefeated conflicting pairs proven by kernel
    for (left, right, proof) in core.conflicts() {
        defects.push(Defect::new(
            DefectKind::D4Unsatisfiable,
            vec![eid_of(&left), eid_of(&right)],
            format!("{} conflicts with {}", left, right),
            conflict_evidence(&proof),
        ));
    }

    // D3: cross-interpretation divergence
    defects.extend(cross_interpretation_defects(core, evidence));

    if defects.is_empty() {
        let witness: Vec<String> = core
            .norms
            .iter()
            .map(|n| n.source_ref.eid.clone())
            .collect();
        let mut ev = evidence.clone();
        ev.non_vacuity_witness = if witness.is_empty() {
            ev.non_vacuity_witness.clone()
        } else {
            witness
        };
        if ev.non_vacuity_witness.is_empty() {
            // No active norms: rigorous is vacuously true only if a witness is supplied
            ev.non_vacuity_witness = evidence.certified_interp_keys().into_iter().collect();
        }
        return AuditResult::Rigorous {
            interpretations: ev.certified_interp_keys().len(),
            proof_term: format!(
                "Rigorous(L={}) — {} norms, 0 defects",
                ev.certified_interp_keys().len(),
                core.norms.len()
            ),
            evidence: ev,
        };
    }

    AuditResult::Defective { defects }
}

fn conflict_evidence(proof: &KernelConflict) -> String {
    format!(
        "{} | key={} | overlap={}..{}",
        proof.kind,
        proof.canonical_key.replace('\u{1f}', "‖"),
        proof.overlap_start.as_deref().unwrap_or("-inf"),
        proof.overlap_end.as_deref().unwrap_or("+inf")
    )
}

/// D3: a pair of interpretations whose verdicts on the same fact differ.
fn cross_interpretation_defects(core: &LawCore, evidence: &CalibrationEvidence) -> Vec<Defect> {
    let mut out = Vec::new();
    let frozen: Vec<&Interpretation> = evidence
        .interpretations
        .iter()
        .filter(|i| i.frozen_and_certified())
        .collect();
    if frozen.len() < 2 {
        return out;
    }
    for i in 0..frozen.len() {
        for j in (i + 1)..frozen.len() {
            let a = frozen[i];
            let b = frozen[j];
            if a.binding != b.binding {
                out.push(Defect::new(
                    DefectKind::D3CrossInterpretation,
                    union_eids(&a.source_eids, &b.source_eids),
                    format!(
                        "interpretation '{}' and '{}' bind the same term differently",
                        a.term, b.term
                    ),
                    format!("{}:{} vs {}:{}", a.term, a.binding, b.term, b.binding),
                ));
            }
        }
    }
    let _ = core;
    out
}

fn union_eids(a: &[EId], b: &[EId]) -> Vec<EId> {
    let mut out = a.to_vec();
    for e in b {
        if !out.contains(e) {
            out.push(e.clone());
        }
    }
    out
}

/// Recompute a D4 witness independently from kernel facts (for kernel re-check).
pub fn verify_conflict_witness(left: &NormFacts, right: &NormFacts) -> Result<(), String> {
    match adjudicate(left, right) {
        Verdict::Conflict(_) => Ok(()),
        Verdict::Excluded(reason) => Err(format!("witness rejected: {}", reason.code())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lawcore::{Norm, SourceRef};

    fn src(eid: &str) -> SourceRef {
        SourceRef {
            eid: eid.to_string(),
            version: "1".to_string(),
            effective_from: Some("2024-01-01".to_string()),
            effective_to: None,
            authority: "国务院".to_string(),
        }
    }

    fn norm(id: &str, eid: &str, deontic: &str) -> Norm {
        Norm {
            id: id.to_string(),
            source_ref: src(eid),
            scope: "全国".to_string(),
            subject: "经营者".to_string(),
            action: "披露".to_string(),
            object: "信息".to_string(),
            condition: "年度报告".to_string(),
            deontic: deontic.to_string(),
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
            roundtrip_certified: true,
            nli_drift: 0.1,
            quorum_models: vec!["model-a".to_string(), "model-b".to_string()],
            source_eids: vec!["art-1".to_string()],
            version: "1".to_string(),
            effective_from: Some("2024-01-01".to_string()),
            effective_to: None,
        }
    }

    fn evidence(interps: Vec<Interpretation>) -> CalibrationEvidence {
        let certs = interps
            .iter()
            .map(|i| RoundtripCert {
                interpretation: i.key.clone(),
                equivalent: true,
                stage: "T1-T2-T3".to_string(),
                nli_drift: i.nli_drift,
            })
            .collect();
        CalibrationEvidence {
            interpretations: interps,
            certs,
            quorum_models: vec!["model-a".to_string(), "model-b".to_string()],
            drift_stats: BTreeMap::new(),
            non_vacuity_witness: vec!["art-1".to_string()],
        }
    }

    #[test]
    fn rigorous_core_passes_kernel_sign_off() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "required")],
        };
        let ev = evidence(vec![interp("vague:应当", "应当", "O(披露)")]);
        let res = audit_core(&core, &ev, &[]);
        assert_eq!(res.label(), "rigorous");
        assert!(kernel_sign_off(&res).is_ok());
        assert_eq!(res.exit_code(), 0);
    }

    #[test]
    fn conflicting_pair_yields_d4_defective_with_eids() {
        let core = LawCore {
            norms: vec![
                norm("A", "art-1", "required"),
                norm("B", "art-2", "forbidden"),
            ],
        };
        let ev = evidence(vec![interp("vague:应当", "应当", "O(披露)")]);
        let res = audit_core(&core, &ev, &[]);
        assert_eq!(res.label(), "defective");
        let AuditResult::Defective { defects } = &res else {
            unreachable!()
        };
        assert!(defects
            .iter()
            .any(|d| d.kind == DefectKind::D4Unsatisfiable));
        assert!(defects.iter().all(|d| !d.eids.is_empty()));
        assert!(kernel_sign_off(&res).is_ok());
        assert_eq!(res.exit_code(), 1);
    }

    #[test]
    fn malformed_core_is_rejected_by_kernel() {
        let mut core = LawCore {
            norms: vec![norm("A", "art-1", "required")],
        };
        core.norms[0].priority_over.push("MISSING".to_string());
        let ev = evidence(vec![interp("vague:应当", "应当", "O(披露)")]);
        let res = audit_core(&core, &ev, &[]);
        assert_eq!(res.label(), "rejected");
        assert!(kernel_sign_off(&res).is_ok());
    }

    #[test]
    fn empty_interpretation_set_never_rigorous() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "required")],
        };
        let ev = CalibrationEvidence::default();
        let res = audit_core(&core, &ev, &[]);
        // Empty L is rejected by the kernel gate, not accepted as vacuous rigorous
        assert_ne!(res.label(), "rigorous");
    }

    #[test]
    fn unconverged_calibration_is_d5() {
        let core = LawCore {
            norms: vec![norm("A", "art-1", "required")],
        };
        let ev = evidence(vec![interp("vague:应当", "应当", "O(披露)")]);
        let res = audit_core(&core, &ev, &["art-2".to_string()]);
        assert_eq!(res.label(), "defective");
        let AuditResult::Defective { defects } = &res else {
            unreachable!()
        };
        assert!(defects
            .iter()
            .any(|d| d.kind == DefectKind::D5CalibrationDrift));
        assert!(defects
            .iter()
            .any(|d| d.eids.contains(&"art-2".to_string())));
    }

    #[test]
    fn unfrozen_interpretation_triggers_d5_and_gate() {
        let mut frozen_core = LawCore {
            norms: vec![norm("A", "art-1", "required")],
        };
        frozen_core.norms[0]
            .interp_ref
            .push("vague:合理".to_string());
        // interpretation exists but is not roundtrip-certified
        let mut bad = interp("vague:合理", "合理", "closed:arbitrary");
        bad.roundtrip_certified = false;
        let ev = evidence(vec![bad]);
        let res = audit_core(&frozen_core, &ev, &[]);
        // Gate rejects: interpRef not in certified set
        assert_eq!(res.label(), "rejected");
    }

    #[test]
    fn kernel_sign_off_rejects_defective_without_eids() {
        let res = AuditResult::Defective {
            defects: vec![Defect::new(DefectKind::D4Unsatisfiable, vec![], "x", "y")],
        };
        assert!(kernel_sign_off(&res).is_err());
    }
}
