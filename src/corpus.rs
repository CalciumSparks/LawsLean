use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::archive::{cleanup_extracted, discover_inputs, extract_archive, locate_archive_tools};
use crate::extract::{extract_row, RowAuditCounts, StructuredNorm};
use crate::jsonl::JsonlReader;
use crate::kernel::{adjudicate, bounds_from_dates, NormFacts, NormKey, Verdict};
use crate::model::Occ;
use crate::schema::parse_split_line;

pub struct CorpusOptions {
    pub input_dir: Option<PathBuf>,
    pub archive_tool: Option<String>,
    pub work_dir: Option<PathBuf>,
    pub keep_work: bool,
    pub json_out: Option<PathBuf>,
    pub max_samples: usize,
}

#[derive(Clone, Debug)]
struct CorpusUnit {
    facts: NormFacts,
    occ: Occ,
}

#[derive(Clone, Debug)]
pub struct CorpusConflict {
    pub kind: String,
    pub canonical_key: String,
    pub overlap_start: Option<String>,
    pub overlap_end: Option<String>,
    pub left: Occ,
    pub right: Occ,
}

pub struct CorpusSummary {
    pub files_scanned: usize,
    pub rows_scanned: u64,
    pub rows_parsed: u64,
    pub rows_empty_article: u64,
    pub counts: RowAuditCounts,
    pub norm_units_indexed: u64,
    pub distinct_norm_keys: usize,
    pub invalid_bounds: u64,
    pub adjudicated_pairs: usize,
    pub kernel_conflicts: usize,
    pub excluded_by_reason: BTreeMap<String, usize>,
    pub conflicts: Vec<CorpusConflict>,
    pub blockers: Vec<String>,
    pub elapsed_ms: u128,
}

impl CorpusSummary {
    pub fn summary_line(&self) -> String {
        let excluded: Vec<String> = self
            .excluded_by_reason
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        format!(
            "kernel_parse: files={} rows={} units={} keys={} pairs={} conflicts={} excluded=[{}] invalid_bounds={} elapsed_ms={}",
            self.files_scanned,
            self.rows_parsed,
            self.norm_units_indexed,
            self.distinct_norm_keys,
            self.adjudicated_pairs,
            self.kernel_conflicts,
            excluded.join(","),
            self.invalid_bounds,
            self.elapsed_ms
        )
    }
}

struct CorpusIndex {
    /// Exact canonical norm key -> four deontic-polarity slots (first occurrence wins).
    /// Conflicting verdicts consume these directly.
    exact_units: HashMap<NormKey, [Option<CorpusUnit>; 4]>,
    /// Theme key (subject, action) -> per polarity -> representative per distinct
    /// (scope, object, condition) signature.
    themes: HashMap<(String, String), [HashMap<String, CorpusUnit>; 4]>,
    counts: RowAuditCounts,
    rows_scanned: u64,
    rows_parsed: u64,
    rows_empty_article: u64,
    norm_units_indexed: u64,
    invalid_bounds: u64,
}

impl CorpusIndex {
    fn new() -> Self {
        Self {
            exact_units: HashMap::new(),
            themes: HashMap::new(),
            counts: RowAuditCounts::default(),
            rows_scanned: 0,
            rows_parsed: 0,
            rows_empty_article: 0,
            norm_units_indexed: 0,
            invalid_bounds: 0,
        }
    }

    fn observe_unit(&mut self, unit: CorpusUnit) {
        let slot = unit.facts.deontic.index();
        let reps = self
            .exact_units
            .entry(unit.facts.key.clone())
            .or_insert_with(|| std::array::from_fn(|_| None));
        if let Some(existing) = &mut reps[slot] {
            let _ = existing;
        } else {
            reps[slot] = Some(unit);
            self.norm_units_indexed += 1;
        }
    }

    fn observe_theme(&mut self, unit: &CorpusUnit) {
        let slot = unit.facts.deontic.index();
        let key = (
            unit.facts.key.subject.clone(),
            unit.facts.key.action.clone(),
        );
        let sig = format!(
            "{}\u{1f}{}\u{1f}{}",
            unit.facts.key.scope, unit.facts.key.object, unit.facts.key.condition
        );
        let reps = self
            .themes
            .entry(key)
            .or_insert_with(|| std::array::from_fn(|_| HashMap::new()));
        reps[slot].entry(sig).or_insert_with(|| unit.clone());
    }

    fn finish(
        self,
        max_samples: usize,
        elapsed_ms: u128,
        files_scanned: usize,
        blockers: Vec<String>,
    ) -> CorpusSummary {
        let mut adjudicated_pairs = 0usize;
        let mut conflicts = Vec::new();
        let mut total_conflicts = 0usize;
        let mut excluded_by_reason: BTreeMap<String, usize> = BTreeMap::new();

        for reps in self.themes.values() {
            for (li, ri) in [(0, 1), (0, 3), (2, 1)] {
                let (lefts, rights) = (&reps[li], &reps[ri]);
                if lefts.is_empty() || rights.is_empty() {
                    continue;
                }
                for left in lefts.values() {
                    for right in rights.values() {
                        adjudicated_pairs += 1;
                        match adjudicate(&left.facts, &right.facts) {
                            Verdict::Conflict(proof) => {
                                total_conflicts += 1;
                                if conflicts.len() < max_samples {
                                    conflicts.push(CorpusConflict {
                                        kind: proof.kind,
                                        canonical_key: proof.canonical_key,
                                        overlap_start: proof.overlap_start,
                                        overlap_end: proof.overlap_end,
                                        left: left.occ.clone(),
                                        right: right.occ.clone(),
                                    });
                                }
                            }
                            Verdict::Excluded(reason) => {
                                *excluded_by_reason
                                    .entry(reason.code().to_string())
                                    .or_insert(0) += 1;
                            }
                        }
                    }
                }
            }
        }

        conflicts.sort_by(|a, b| {
            a.canonical_key
                .cmp(&b.canonical_key)
                .then_with(|| a.left.law_code.cmp(&b.left.law_code))
                .then_with(|| a.right.law_code.cmp(&b.right.law_code))
        });
        CorpusSummary {
            files_scanned,
            rows_scanned: self.rows_scanned,
            rows_parsed: self.rows_parsed,
            rows_empty_article: self.rows_empty_article,
            counts: self.counts,
            norm_units_indexed: self.norm_units_indexed,
            distinct_norm_keys: self.exact_units.len(),
            invalid_bounds: self.invalid_bounds,
            adjudicated_pairs,
            kernel_conflicts: total_conflicts,
            excluded_by_reason,
            conflicts,
            blockers,
            elapsed_ms,
        }
    }
}

/// Map a corpus normative unit to the kernel's five-part norm key.
/// scope = dataset `location`;
/// subject = deontic subject (before modal); action = predicate after modal;
/// object = complete enumeration list for enumeration frames (empty otherwise);
/// condition = sentence syntax condition (branch context only when deictic).
fn norm_key_for(meta: &crate::model::Meta, structured: &StructuredNorm) -> NormKey {
    NormKey::from_fields(
        &meta.location,
        &structured.subject,
        &structured.predicate,
        &structured.object,
        &structured.condition,
    )
}

fn scan_split_jsonl(
    path: &Path,
    archive: &str,
    category: &str,
    idx: &mut CorpusIndex,
) -> Result<(), String> {
    let file =
        File::open(path).map_err(|e| format!("E_ARCHIVE cannot open {}: {e}", path.display()))?;
    let mut reader = JsonlReader::new(BufReader::new(file));
    while let Some(view) = reader.next_line() {
        idx.rows_scanned += 1;
        let Ok(text) = view.text else { continue };
        let Ok(rec) = parse_split_line(text) else {
            continue;
        };
        idx.rows_parsed += 1;
        let article = rec.article.trim();
        if article.is_empty() {
            idx.rows_empty_article += 1;
        }
        let extraction = extract_row(
            category,
            archive,
            &rec.meta,
            article,
            &rec.paragraph,
            &rec.in_document_id,
            view.line_no,
            &rec.text,
        );
        let c = &extraction.counts;
        idx.counts.sentences += c.sentences;
        idx.counts.units += c.units;
        idx.counts.enumeration_frames += c.enumeration_frames;
        idx.counts.case_frames += c.case_frames;
        idx.counts.self_contained_units += c.self_contained_units;
        idx.counts.incomplete_context_units += c.incomplete_context_units;

        let bounds =
            match bounds_from_dates(Some(&rec.meta.action_time), Some(&rec.meta.expiry_time)) {
                Ok(bounds) => bounds,
                Err(_) => {
                    idx.invalid_bounds += 1;
                    continue;
                }
            };
        for unit in extraction.context_units {
            let key = norm_key_for(&rec.meta, &unit.structured);
            let corpus_unit = CorpusUnit {
                facts: NormFacts {
                    key,
                    deontic: unit.structured.polarity,
                    bounds,
                },
                occ: unit.occ,
            };
            idx.observe_theme(&corpus_unit);
            idx.observe_unit(corpus_unit);
        }
    }
    Ok(())
}

pub fn run_corpus_parse(opts: &CorpusOptions) -> Result<CorpusSummary, String> {
    let started = Instant::now();
    let input = opts
        .input_dir
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let discovery = discover_inputs(&input);
    let mut blockers = discovery.blockers;

    let tools = match locate_archive_tools(opts.archive_tool.as_deref()) {
        Ok(tools) => Some(tools),
        Err(e) => {
            blockers.push(e);
            None
        }
    };

    let work_dir = opts.work_dir.clone().unwrap_or_else(|| {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("work")
            .join("corpus")
    });
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("E_WORK_DIR cannot create {}: {e}", work_dir.display()))?;

    let mut index = CorpusIndex::new();
    let mut files_scanned = 0usize;
    if let Some(tools) = &tools {
        for discovered in &discovery.inputs {
            match extract_archive(tools, discovered, &work_dir, opts.keep_work) {
                Ok(extracted) => {
                    let archive_name = discovered.path.display().to_string();
                    if let Err(e) = scan_split_jsonl(
                        &extracted.split_jsonl,
                        &archive_name,
                        &discovered.category,
                        &mut index,
                    ) {
                        blockers.push(e);
                    } else {
                        files_scanned += 1;
                    }
                }
                Err(e) => blockers.push(e),
            }
            if !opts.keep_work {
                cleanup_extracted(&work_dir, &discovered.category);
            }
        }
    }

    let elapsed_ms = started.elapsed().as_millis();
    let summary = index.finish(opts.max_samples, elapsed_ms, files_scanned, blockers);

    if let Some(out) = &opts.json_out {
        let doc = json!({
            "kernel": "lawslean-shared-kernel-v2",
            "inputDir": input.display().to_string(),
            "filesScanned": summary.files_scanned,
            "rowsScanned": summary.rows_scanned,
            "rowsParsed": summary.rows_parsed,
            "rowsEmptyArticle": summary.rows_empty_article,
            "builderCounts": {
                "sentences": summary.counts.sentences,
                "units": summary.counts.units,
                "enumerationFrames": summary.counts.enumeration_frames,
                "caseFrames": summary.counts.case_frames,
                "selfContainedUnits": summary.counts.self_contained_units,
                "incompleteContextUnits": summary.counts.incomplete_context_units
            },
            "normUnitsIndexed": summary.norm_units_indexed,
            "distinctNormKeys": summary.distinct_norm_keys,
            "invalidBounds": summary.invalid_bounds,
            "adjudicatedPairs": summary.adjudicated_pairs,
            "kernelConflicts": summary.kernel_conflicts,
            "excludedByReason": summary.excluded_by_reason,
            "conflicts": summary.conflicts.iter().map(|c| json!({
                "kind": c.kind,
                "canonicalKey": c.canonical_key,
                "overlapStart": c.overlap_start,
                "overlapEnd": c.overlap_end,
                "left": c.left,
                "right": c.right
            })).collect::<Vec<_>>(),
            "blockers": summary.blockers,
            "elapsedMs": summary.elapsed_ms as u64,
            "generatedAtUnix": SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
        });
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create {}: {e}", parent.display()))?;
            }
        }
        let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
        std::fs::write(out, text).map_err(|e| format!("write {}: {e}", out.display()))?;
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Meta, Occ};

    fn meta_with_location(location: &str) -> Meta {
        Meta {
            change_history: String::new(),
            title: "测试法".to_string(),
            create_time: String::new(),
            office: String::new(),
            publish_time: String::new(),
            law_code: "LAW-1".to_string(),
            establish_time: String::new(),
            is_deleted: false,
            action_time: "2024-01-01 00:00:00".to_string(),
            expiry_time: String::new(),
            status: "1".to_string(),
            modified_time: String::new(),
            hierarchy: "0".to_string(),
            location: location.to_string(),
        }
    }

    fn occ(sentence: &str) -> Occ {
        Occ {
            category: "测试".to_string(),
            archive: "fixture".to_string(),
            law_code: "LAW-1".to_string(),
            title: "测试法".to_string(),
            article: "第一条".to_string(),
            paragraph: "0".to_string(),
            in_document_id: "0".to_string(),
            status: "1".to_string(),
            line_no: 1,
            sentence: sentence.to_string(),
        }
    }

    fn observe_all(
        idx: &mut CorpusIndex,
        meta: &Meta,
        bounds: crate::kernel::Bounds,
        sentence: &str,
    ) {
        let extraction = extract_row("测试", "fixture", meta, "第一条", "0", "0", 1, sentence);
        for unit in extraction.context_units {
            let key = norm_key_for(meta, &unit.structured);
            let corpus_unit = CorpusUnit {
                facts: NormFacts {
                    key,
                    deontic: unit.polarity,
                    bounds,
                },
                occ: occ(sentence),
            };
            idx.observe_theme(&corpus_unit);
            idx.observe_unit(corpus_unit);
        }
    }

    #[test]
    fn kernel_parse_reports_opposite_polarity_conflict_for_same_key() {
        let meta = meta_with_location("全国");
        let mut idx = CorpusIndex::new();
        let bounds = bounds_from_dates(Some(&meta.action_time), Some(&meta.expiry_time)).unwrap();
        for sentence in ["当事人可以依法提出申请。", "当事人不得依法提出申请。"]
        {
            observe_all(&mut idx, &meta, bounds, sentence);
        }
        let summary = idx.finish(10, 0, 1, vec![]);
        assert_eq!(summary.kernel_conflicts, 1);
        assert_eq!(summary.conflicts[0].kind, "permitted_vs_forbidden");
        assert_eq!(summary.adjudicated_pairs, 1);
    }

    #[test]
    fn kernel_parse_keys_are_scoped_by_location() {
        let a = meta_with_location("甲省");
        let b = meta_with_location("乙省");
        let unit = StructuredNorm {
            subject: "当事人".to_string(),
            predicate: "申请".to_string(),
            condition: String::new(),
            object: String::new(),
            polarity: crate::normalize::Deontic::Required,
        };
        let key_a = norm_key_for(&a, &unit);
        let key_b = norm_key_for(&b, &unit);
        assert_ne!(key_a, key_b);
    }

    #[test]
    fn kernel_parse_proves_national_and_local_scope_overlap_conflict() {
        let national = meta_with_location("全国");
        let local = meta_with_location("甲省");
        let bounds = bounds_from_dates(Some(&national.action_time), None).unwrap();
        let mut idx = CorpusIndex::new();
        observe_all(&mut idx, &national, bounds, "当事人可以依法提出申请。");
        observe_all(&mut idx, &local, bounds, "当事人不得依法提出申请。");
        let summary = idx.finish(10, 0, 1, vec![]);
        assert_eq!(summary.kernel_conflicts, 1);
        assert_eq!(summary.conflicts[0].kind, "permitted_vs_forbidden");
    }

    #[test]
    fn kernel_parse_excludes_condition_mismatch_deterministically() {
        let meta = meta_with_location("全国");
        let bounds = bounds_from_dates(Some(&meta.action_time), None).unwrap();
        let mut idx = CorpusIndex::new();
        for sentence in [
            "经委托人同意,受托人可以转委托。",
            "未经委托人同意,受托人不得转委托。",
        ] {
            observe_all(&mut idx, &meta, bounds, sentence);
        }
        let summary = idx.finish(10, 0, 1, vec![]);
        assert_eq!(summary.kernel_conflicts, 0);
        assert_eq!(summary.adjudicated_pairs, 1);
        assert_eq!(
            summary.excluded_by_reason.get("DIFFERENT_CONDITION"),
            Some(&1)
        );
    }

    #[test]
    fn kernel_parse_excludes_disjoint_scopes_deterministically() {
        let a = meta_with_location("甲省");
        let b = meta_with_location("乙省");
        let bounds = bounds_from_dates(Some(&a.action_time), None).unwrap();
        let mut idx = CorpusIndex::new();
        observe_all(&mut idx, &a, bounds, "当事人可以依法提出申请。");
        observe_all(&mut idx, &b, bounds, "当事人不得依法提出申请。");
        let summary = idx.finish(10, 0, 1, vec![]);
        assert_eq!(summary.kernel_conflicts, 0);
        assert_eq!(summary.adjudicated_pairs, 1);
        assert_eq!(summary.excluded_by_reason.get("DIFFERENT_SCOPE"), Some(&1));
    }

    #[test]
    fn kernel_parse_excludes_different_enumeration_objects() {
        let meta = meta_with_location("全国");
        let bounds = bounds_from_dates(Some(&meta.action_time), None).unwrap();
        let mut idx = CorpusIndex::new();
        observe_all(
            &mut idx,
            &meta,
            bounds,
            "下列财产可以抵押:\n(一)房屋;\n(二)机器。",
        );
        observe_all(
            &mut idx,
            &meta,
            bounds,
            "下列财产不得抵押:\n(一)土地所有权;\n(二)耕地。",
        );
        let summary = idx.finish(10, 0, 1, vec![]);
        assert_eq!(summary.kernel_conflicts, 0);
        assert_eq!(summary.adjudicated_pairs, 1);
        assert_eq!(summary.excluded_by_reason.get("DIFFERENT_OBJECT"), Some(&1));
    }
}
