//! L2 LawCore IR: a Norm carries sourceRef, applicability key, authority,
//! temporal interval, explicit priority edges, defeats (exceptions/provisos)
//! and frozen interpretation keys.
//!
//! L4 default-calculus adjudication resolves competing exceptions once per
//! active fact; unresolved ambiguity is a D2 defect (`⊗`), never a guess.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::kernel::{
    adjudicate, bounds_from_dates, Bounds, KernelConflict, NormFacts, NormKey, Verdict,
};
use crate::normalize::Deontic;

pub type NormId = String;
pub type EId = String;
pub type InterpKey = String;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    pub eid: EId,
    pub version: String,
    #[serde(default)]
    pub effective_from: Option<String>,
    #[serde(default)]
    pub effective_to: Option<String>,
    pub authority: String,
}

impl SourceRef {
    pub fn bounds(&self) -> Result<Bounds, String> {
        bounds_from_dates(self.effective_from.as_deref(), self.effective_to.as_deref())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Norm {
    pub id: NormId,
    pub source_ref: SourceRef,
    pub scope: String,
    pub subject: String,
    pub action: String,
    pub object: String,
    pub condition: String,
    pub deontic: String,
    /// Explicit partial order: norms this norm takes priority over (`self > target`).
    #[serde(default)]
    pub priority_over: Vec<NormId>,
    /// Exception / proviso targets this norm defeats.
    #[serde(default)]
    pub defeats: Vec<NormId>,
    /// Frozen interpretation keys this norm depends on (must be resolved).
    #[serde(default)]
    pub interp_ref: Vec<InterpKey>,
}

impl Norm {
    pub fn key(&self) -> NormKey {
        NormKey::from_fields(
            &self.scope,
            &self.subject,
            &self.action,
            &self.object,
            &self.condition,
        )
    }

    pub fn facts(&self) -> Result<NormFacts, MalformedIr> {
        let deontic = Deontic::parse(&self.deontic).ok_or_else(|| MalformedIr::InvalidDeontic {
            norm: self.id.clone(),
            deontic: self.deontic.clone(),
        })?;
        let bounds = self
            .source_ref
            .bounds()
            .map_err(|message| MalformedIr::InvalidInterval {
                norm: self.id.clone(),
                message,
            })?;
        Ok(NormFacts {
            key: self.key(),
            deontic,
            bounds,
        })
    }

    fn beats(&self, other: &NormId) -> bool {
        self.priority_over.contains(other) || self.defeats.contains(other)
    }
}

/// L6 rejection reasons for malformed LawCore IR (A1/A4 enforcement).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MalformedIr {
    MissingSourceRef { norm: NormId },
    InvalidInterval { norm: NormId, message: String },
    InvalidDeontic { norm: NormId, deontic: String },
    UnknownNormRef { norm: NormId, target: NormId },
    UnresolvedInterpRef { norm: NormId, interp: InterpKey },
    CyclicPriority { cycle: Vec<NormId> },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LawCore {
    pub norms: Vec<Norm>,
}

/// Result of default-calculus resolution over an active set of norms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Exactly one undefeated norm remains.
    Unique(NormId),
    /// Several undefeated norms remain with no defined priority → D2 (`⊗`).
    Ambiguous(Vec<NormId>),
    /// Nothing active (or every norm defeated).
    Empty,
}

impl LawCore {
    pub fn by_id(&self) -> BTreeMap<&str, &Norm> {
        self.norms.iter().map(|n| (n.id.as_str(), n)).collect()
    }

    /// Check every norm's sourceRef, interval, deontic, references and priority acyclicity.
    pub fn wellformed(&self, frozen_interps: &BTreeSet<InterpKey>) -> Result<(), MalformedIr> {
        let ids: BTreeSet<&str> = self.norms.iter().map(|n| n.id.as_str()).collect();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for norm in &self.norms {
            if norm.id.trim().is_empty() {
                return Err(MalformedIr::MissingSourceRef {
                    norm: norm.id.clone(),
                });
            }
            if !seen.insert(norm.id.as_str()) {
                return Err(MalformedIr::UnknownNormRef {
                    norm: norm.id.clone(),
                    target: norm.id.clone(),
                });
            }
            if norm.source_ref.eid.trim().is_empty() || norm.source_ref.authority.trim().is_empty()
            {
                return Err(MalformedIr::MissingSourceRef {
                    norm: norm.id.clone(),
                });
            }
            norm.facts()?;
            for target in norm.priority_over.iter().chain(norm.defeats.iter()) {
                if !ids.contains(target.as_str()) {
                    return Err(MalformedIr::UnknownNormRef {
                        norm: norm.id.clone(),
                        target: target.clone(),
                    });
                }
            }
            for interp in &norm.interp_ref {
                if !frozen_interps.contains(interp) {
                    return Err(MalformedIr::UnresolvedInterpRef {
                        norm: norm.id.clone(),
                        interp: interp.clone(),
                    });
                }
            }
        }
        if let Some(cycle) = self.priority_cycle() {
            return Err(MalformedIr::CyclicPriority { cycle });
        }
        Ok(())
    }

    /// Detect a cycle in the directed priority/defeat graph (None when acyclic).
    pub fn priority_cycle(&self) -> Option<Vec<NormId>> {
        let map = self.by_id();
        let mut state: BTreeMap<&str, u8> = BTreeMap::new();
        let mut stack: Vec<&str> = Vec::new();
        fn dfs<'a>(
            node: &'a str,
            map: &BTreeMap<&'a str, &'a Norm>,
            state: &mut BTreeMap<&'a str, u8>,
            stack: &mut Vec<&'a str>,
        ) -> Option<Vec<NormId>> {
            state.insert(node, 1);
            stack.push(node);
            if let Some(norm) = map.get(node) {
                for target in norm.priority_over.iter().chain(norm.defeats.iter()) {
                    let target = target.as_str();
                    if !map.contains_key(target) {
                        continue;
                    }
                    match state.get(target).copied().unwrap_or(0) {
                        1 => {
                            let pos = stack.iter().position(|x| *x == target).unwrap_or(0);
                            let mut cycle: Vec<NormId> =
                                stack[pos..].iter().map(|s| s.to_string()).collect();
                            cycle.push(target.to_string());
                            return Some(cycle);
                        }
                        0 => {
                            if let Some(cycle) = dfs(target, map, state, stack) {
                                return Some(cycle);
                            }
                        }
                        _ => {}
                    }
                }
            }
            stack.pop();
            state.insert(node, 2);
            None
        }
        for norm in &self.norms {
            let id = norm.id.as_str();
            if state.get(id).copied().unwrap_or(0) == 0 {
                if let Some(cycle) = dfs(id, &map, &mut state, &mut stack) {
                    return Some(cycle);
                }
            }
        }
        None
    }

    /// Default-calculus resolution of an active set: top = active norms not
    /// beaten by any other active norm. Exactly one → Unique; several with no
    /// priority → Ambiguous (D2).
    pub fn resolve_active(&self, active: &BTreeSet<NormId>) -> Resolution {
        let map = self.by_id();
        let active_norms: Vec<&Norm> = active
            .iter()
            .filter_map(|id| map.get(id.as_str()).copied())
            .collect();
        let top: Vec<&Norm> = active_norms
            .iter()
            .filter(|norm| {
                !active_norms
                    .iter()
                    .any(|other| other.id != norm.id && other.beats(&norm.id))
            })
            .copied()
            .collect();
        match top.len() {
            0 => Resolution::Empty,
            1 => Resolution::Unique(top[0].id.clone()),
            _ => {
                let mut ids: Vec<NormId> = top.iter().map(|n| n.id.clone()).collect();
                ids.sort();
                Resolution::Ambiguous(ids)
            }
        }
    }

    /// L4 D4: pairs whose kernel adjudication proves a conflict and that are
    /// not defeasible through priority_defeats.
    pub fn conflicts(&self) -> Vec<(NormId, NormId, KernelConflict)> {
        let mut out = Vec::new();
        for i in 0..self.norms.len() {
            for j in (i + 1)..self.norms.len() {
                let a = &self.norms[i];
                let b = &self.norms[j];
                if a.beats(&b.id) || b.beats(&a.id) {
                    continue;
                }
                let (Ok(fa), Ok(fb)) = (a.facts(), b.facts()) else {
                    continue;
                };
                if let Verdict::Conflict(proof) = adjudicate(&fa, &fb) {
                    out.push((a.id.clone(), b.id.clone(), proof));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn wellformed_accepts_clean_core_and_detects_cycle() {
        let mut core = LawCore {
            norms: vec![
                norm("A", "art-1", "required"),
                norm("B", "art-2", "forbidden"),
            ],
        };
        let frozen = BTreeSet::new();
        assert!(core.wellformed(&frozen).is_ok());
        // A > B and B > A is a cyclic priority DAG
        core.norms[0].priority_over.push("B".to_string());
        core.norms[1].priority_over.push("A".to_string());
        assert!(matches!(
            core.wellformed(&frozen),
            Err(MalformedIr::CyclicPriority { .. })
        ));
    }

    #[test]
    fn wellformed_rejects_dangling_refs_and_missing_source() {
        let mut core = LawCore {
            norms: vec![norm("A", "art-1", "required")],
        };
        core.norms[0].defeats.push("NOPE".to_string());
        assert!(matches!(
            core.wellformed(&BTreeSet::new()),
            Err(MalformedIr::UnknownNormRef { .. })
        ));

        let missing = LawCore {
            norms: vec![norm("A", "", "required")],
        };
        assert!(matches!(
            missing.wellformed(&BTreeSet::new()),
            Err(MalformedIr::MissingSourceRef { .. })
        ));

        let bad_deontic = LawCore {
            norms: vec![norm("A", "art-1", "must")],
        };
        assert!(matches!(
            bad_deontic.wellformed(&BTreeSet::new()),
            Err(MalformedIr::InvalidDeontic { .. })
        ));
    }

    #[test]
    fn wellformed_rejects_unresolved_interpretation() {
        let mut core = LawCore {
            norms: vec![norm("A", "art-1", "required")],
        };
        core.norms[0].interp_ref.push("vague:合理注意".to_string());
        assert!(matches!(
            core.wellformed(&BTreeSet::new()),
            Err(MalformedIr::UnresolvedInterpRef { .. })
        ));
        let frozen: BTreeSet<String> = ["vague:合理注意".to_string()].into_iter().collect();
        assert!(core.wellformed(&frozen).is_ok());
    }

    #[test]
    fn default_calculus_resolves_exception_by_priority() {
        let mut core = LawCore {
            norms: vec![
                norm("BASE", "art-1", "required"),
                norm("EXC", "art-2", "exempt"),
            ],
        };
        let active: BTreeSet<String> = ["BASE", "EXC"].iter().map(|s| s.to_string()).collect();
        // Without priority the two active norms are ambiguous (D2)
        assert_eq!(
            core.resolve_active(&active),
            Resolution::Ambiguous(vec!["BASE".to_string(), "EXC".to_string()])
        );
        // EXC defeats BASE (proviso) → unique resolution
        core.norms[1].defeats.push("BASE".to_string());
        assert_eq!(
            core.resolve_active(&active),
            Resolution::Unique("EXC".to_string())
        );
    }

    #[test]
    fn conflicts_skips_defeated_pairs_and_reports_undefeated() {
        let core = LawCore {
            norms: vec![
                norm("A", "art-1", "required"),
                norm("B", "art-2", "forbidden"),
            ],
        };
        let found = core.conflicts();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].2.kind, "required_vs_forbidden");

        let mut resolved = core.clone();
        resolved.norms[1].defeats.push("A".to_string());
        assert!(resolved.conflicts().is_empty());
    }
}
