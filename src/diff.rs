//! RoadMap P4: revision regression diff between two LawCore versions.
//!
//! `diff_cores` compares norms by `id` and reports added, removed and
//! changed norms in a deterministic channel order (added → removed →
//! changed) and then lexicographic `id` order. A "changed" entry lists which
//! fields differ; the set-valued fields (`priority_over`, `defeats`,
//! `interp_ref`) are compared by membership, not vector order.

use std::collections::{BTreeMap, BTreeSet};

use crate::lawcore::{LawCore, Norm};

#[derive(Clone, Debug, serde::Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NormChange {
    pub id: String,
    pub kind: String,
    pub eids: Vec<String>,
    pub detail: String,
}

/// Compare `old` and `new` by norm id.
///
/// `kind` is `"added"`, `"removed"` or `"changed"`. For `"changed"`, `detail`
/// lists the differing fields (in `Norm` field order) among `scope`,
/// `subject`, `action`, `object`, `condition`, `deontic`, `priority_over`,
/// `defeats` and `interp_ref`. `eids` come from the new norm, or from the old
/// norm for removals. Output is sorted by (kind rank: added, removed,
/// changed) then id.
pub fn diff_cores(old: &LawCore, new: &LawCore) -> Vec<NormChange> {
    let old_by_id: BTreeMap<&str, &Norm> = old.norms.iter().map(|n| (n.id.as_str(), n)).collect();
    let new_by_id: BTreeMap<&str, &Norm> = new.norms.iter().map(|n| (n.id.as_str(), n)).collect();

    let mut changes: Vec<NormChange> = Vec::new();

    for (&id, &new_norm) in &new_by_id {
        match old_by_id.get(id) {
            None => changes.push(NormChange {
                id: id.to_string(),
                kind: "added".to_string(),
                eids: vec![new_norm.source_ref.eid.clone()],
                detail: String::new(),
            }),
            Some(old_norm) => {
                let detail = changed_fields(old_norm, new_norm);
                if !detail.is_empty() {
                    changes.push(NormChange {
                        id: id.to_string(),
                        kind: "changed".to_string(),
                        eids: vec![new_norm.source_ref.eid.clone()],
                        detail,
                    });
                }
            }
        }
    }

    for (&id, &old_norm) in &old_by_id {
        if !new_by_id.contains_key(id) {
            changes.push(NormChange {
                id: id.to_string(),
                kind: "removed".to_string(),
                eids: vec![old_norm.source_ref.eid.clone()],
                detail: String::new(),
            });
        }
    }

    changes.sort_by(|a, b| {
        kind_rank(&a.kind)
            .cmp(&kind_rank(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
    });
    changes
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "added" => 0,
        "removed" => 1,
        "changed" => 2,
        _ => 3,
    }
}

fn changed_fields(old: &Norm, new: &Norm) -> String {
    let mut diffs: Vec<&'static str> = Vec::new();

    if old.scope != new.scope {
        diffs.push("scope");
    }
    if old.subject != new.subject {
        diffs.push("subject");
    }
    if old.action != new.action {
        diffs.push("action");
    }
    if old.object != new.object {
        diffs.push("object");
    }
    if old.condition != new.condition {
        diffs.push("condition");
    }
    if old.deontic != new.deontic {
        diffs.push("deontic");
    }
    if !same_members(&old.priority_over, &new.priority_over) {
        diffs.push("priority_over");
    }
    if !same_members(&old.defeats, &new.defeats) {
        diffs.push("defeats");
    }
    if !same_members(&old.interp_ref, &new.interp_ref) {
        diffs.push("interp_ref");
    }

    diffs.join(", ")
}

fn same_members(old: &[String], new: &[String]) -> bool {
    let old_set: BTreeSet<&str> = old.iter().map(String::as_str).collect();
    let new_set: BTreeSet<&str> = new.iter().map(String::as_str).collect();
    old_set == new_set
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(id: &str, eid: &str) -> Norm {
        Norm {
            id: id.to_string(),
            source_ref: crate::lawcore::SourceRef {
                eid: eid.to_string(),
                version: "1".to_string(),
                effective_from: None,
                effective_to: None,
                authority: "国务院".to_string(),
            },
            scope: "全国".to_string(),
            subject: "用人单位".to_string(),
            action: "提交".to_string(),
            object: "年度报告".to_string(),
            condition: "每年三月前".to_string(),
            deontic: "required".to_string(),
            priority_over: vec![],
            defeats: vec![],
            interp_ref: vec![],
        }
    }

    fn core(norms: Vec<Norm>) -> LawCore {
        LawCore { norms }
    }

    #[test]
    fn identical_cores_produce_no_changes() {
        let a = core(vec![norm("A", "art-1"), norm("B", "art-2")]);
        let b = a.clone();
        assert!(diff_cores(&a, &b).is_empty());
    }

    #[test]
    fn detects_added_removed_and_changed() {
        let old = core(vec![
            norm("A", "art-1"),
            norm("B", "art-2"),
            norm("R", "art-9"),
        ]);
        let mut changed = norm("A", "art-1");
        changed.deontic = "forbidden".to_string();
        changed.defeats = vec!["B".to_string()];
        changed.scope = "全省".to_string();
        let new = core(vec![changed, norm("B", "art-2"), norm("C", "art-3")]);

        let diff = diff_cores(&old, &new);
        assert_eq!(diff.len(), 3);
        assert_eq!(diff[0].id, "C");
        assert_eq!(diff[0].kind, "added");
        assert_eq!(diff[0].eids, vec!["art-3"]);
        assert_eq!(diff[1].id, "R");
        assert_eq!(diff[1].kind, "removed");
        assert_eq!(diff[1].eids, vec!["art-9"]);
        assert_eq!(diff[2].id, "A");
        assert_eq!(diff[2].kind, "changed");
        assert_eq!(diff[2].eids, vec!["art-1"]);
        assert_eq!(diff[2].detail, "scope, deontic, defeats");
    }

    #[test]
    fn changed_uses_new_eid_and_membership_for_set_fields() {
        let old = core(vec![norm("A", "art-1")]);
        let mut new_norm = norm("A", "art-10");
        new_norm.priority_over = vec!["X".to_string(), "Y".to_string()];
        new_norm.defeats = vec!["Z".to_string()];
        new_norm.interp_ref = vec!["vague:及时".to_string()];
        let new = core(vec![new_norm]);

        let diff = diff_cores(&old, &new);
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].kind, "changed");
        assert_eq!(diff[0].eids, vec!["art-10"]);
        assert_eq!(diff[0].detail, "priority_over, defeats, interp_ref");

        // Reordering set-valued members is not a change.
        let mut reordered = norm("A", "art-1");
        reordered.priority_over = vec!["Y".to_string(), "X".to_string()];
        reordered.defeats = vec!["Z".to_string()];
        reordered.interp_ref = vec!["vague:及时".to_string()];
        let old_with_sets = core(vec![{
            let mut n = norm("A", "art-1");
            n.priority_over = vec!["X".to_string(), "Y".to_string()];
            n.defeats = vec!["Z".to_string()];
            n.interp_ref = vec!["vague:及时".to_string()];
            n
        }]);
        assert!(diff_cores(&old_with_sets, &core(vec![reordered])).is_empty());
    }

    #[test]
    fn output_order_is_deterministic_by_channel_then_id() {
        let old = core(vec![
            norm("Z_OLD", "art-z"),
            norm("A_OLD", "art-a"),
            norm("M_CHG", "art-m"),
        ]);
        let mut changed = norm("M_CHG", "art-m");
        changed.subject = "企业".to_string();
        let new = core(vec![
            changed,
            norm("Z_NEW", "art-z2"),
            norm("A_NEW", "art-a2"),
        ]);

        let first = diff_cores(&old, &new);
        let second = diff_cores(&old, &new);
        assert_eq!(first, second);

        let order: Vec<(&str, &str)> = first
            .iter()
            .map(|c| (c.kind.as_str(), c.id.as_str()))
            .collect();
        assert_eq!(
            order,
            vec![
                ("added", "A_NEW"),
                ("added", "Z_NEW"),
                ("removed", "A_OLD"),
                ("removed", "Z_OLD"),
                ("changed", "M_CHG"),
            ]
        );
    }
}
