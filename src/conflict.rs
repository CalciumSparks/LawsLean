use std::collections::HashMap;

use crate::extract::{clean_display, extract_row, FrameKind, LegacyOcc};
use crate::model::{Candidate, Meta, Occ, SuppressedCandidate};

pub use crate::extract::RowAuditCounts;
use crate::normalize::{decode_literal_newlines, strip_punctuation_ws, Deontic};

pub struct CandidateBuild {
    pub candidates: Vec<Candidate>,
    pub suppressed_candidates: Vec<SuppressedCandidate>,
    pub clauses_scanned: u64,
    pub keys_indexed: usize,
    pub sentences_scanned: u64,
    pub enumeration_frames: u64,
    pub case_frames: u64,
    pub self_contained_units: u64,
    pub incomplete_context_units: u64,
    pub legacy_keys_indexed: usize,
}

pub struct CandidateIndex {
    /// Formalized norm remainders keyed by the complete contextual normative frame.
    ctx_map: HashMap<String, [Option<Box<Occ>>; 4]>,
    /// Legacy sentence-only index retained solely to audit and explain removed false positives.
    legacy_map: HashMap<String, [Option<Box<LegacyOcc>>; 4]>,
    clauses_scanned: u64,
    keys_indexed: usize,
    sentences_scanned: u64,
    enumeration_frames: u64,
    case_frames: u64,
    self_contained_units: u64,
    incomplete_context_units: u64,
}

impl Default for CandidateIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl CandidateIndex {
    pub fn new() -> Self {
        Self {
            ctx_map: HashMap::new(),
            legacy_map: HashMap::new(),
            clauses_scanned: 0,
            keys_indexed: 0,
            sentences_scanned: 0,
            enumeration_frames: 0,
            case_frames: 0,
            self_contained_units: 0,
            incomplete_context_units: 0,
        }
    }

    fn record_context(&mut self, key: &str, polarity: Deontic, occ: Occ) {
        let reps = self
            .ctx_map
            .entry(key.to_string())
            .or_insert_with(|| std::array::from_fn(|_| None));
        let slot = polarity.index();
        if reps[slot].is_none() {
            reps[slot] = Some(Box::new(occ));
            self.keys_indexed += 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn observe_row(
        &mut self,
        category: &str,
        archive: &str,
        meta: &Meta,
        article: &str,
        paragraph: &str,
        in_document_id: &str,
        line_no: u64,
        text: &str,
    ) -> RowAuditCounts {
        let extraction = extract_row(
            category,
            archive,
            meta,
            article,
            paragraph,
            in_document_id,
            line_no,
            text,
        );
        for unit in extraction.context_units {
            self.record_context(&unit.key, unit.polarity, unit.occ);
        }
        for entry in extraction.legacy_entries {
            self.record_legacy_with_polarity(entry.key, entry.polarity, entry.legacy);
        }
        let rc = extraction.counts;
        self.clauses_scanned += rc.units;
        self.enumeration_frames += rc.enumeration_frames;
        self.case_frames += rc.case_frames;
        self.self_contained_units += rc.self_contained_units;
        self.incomplete_context_units += rc.incomplete_context_units;
        self.sentences_scanned += rc.sentences;
        rc
    }

    fn record_legacy_with_polarity(&mut self, key: String, polarity: Deontic, leg: LegacyOcc) {
        let reps = self
            .legacy_map
            .entry(key)
            .or_insert_with(|| std::array::from_fn(|_| None));
        let slot = polarity.index();
        if reps[slot].is_none() {
            reps[slot] = Some(Box::new(leg));
        }
    }

    fn legacy_explanation(reason: &str, l: &LegacyOcc, r: &LegacyOcc) -> String {
        match reason {
            "DIFFERENT_ENUMERATION_FRAME" => format!(
                "两侧位于不同列举框架：左侧引导“{}”（{}个列举项），右侧引导“{}”（{}个列举项）；“其他财产”等列举项只在各自清单内回指，按完整引导句+清单重写后规范剩余文本不同，属于不同适用框架，不构成候选。",
                clean_display(&l.frame_label), l.item_count, clean_display(&r.frame_label), r.item_count
            ),
            "DIFFERENT_CASE_BRANCH" => format!(
                "同文档同条/款的不同条件分支：左侧（{}）前提上下文“{}”；右侧（{}）前提上下文“{}”。两侧属于同一问题的分情形规定，补全各自条件后规范键不同，不构成候选。",
                l.occ.sentence, clean_display(&l.context_text), r.occ.sentence, clean_display(&r.context_text)
            ),
            "INCOMPLETE_CONTEXT" => "结论句依赖前文条件或指代对象，但所在段落没有可用上下文，无法形成完整规范键，已排除。".to_string(),
            "DIFFERENT_CONDITION_CONTEXT" => format!(
                "两侧条件上下文不同：左侧“{}”，右侧“{}”；补全条件后规范键不同，不构成候选。",
                clean_display(&l.context_text), clean_display(&r.context_text)
            ),
            _ => format!(
                "两侧属于不同适用框架/范围：左侧上下文“{}”，右侧上下文“{}”，不构成候选。",
                clean_display(&l.context_text), clean_display(&r.context_text)
            ),
        }
    }

    pub fn finish(self) -> CandidateBuild {
        let pairs: [(usize, usize, &str); 3] = [
            (0, 1, "required_vs_forbidden"),
            (0, 3, "required_vs_exempt"),
            (2, 1, "permitted_vs_forbidden"),
        ];

        let mut out: Vec<(String, String, bool, Occ, Occ)> = Vec::new();
        for (key, reps) in &self.ctx_map {
            for (li, ri, kind) in pairs {
                if let (Some(l), Some(r)) = (&reps[li], &reps[ri]) {
                    let same_document = l.law_code == r.law_code;
                    out.push((
                        key.clone(),
                        kind.to_string(),
                        same_document,
                        (**l).clone(),
                        (**r).clone(),
                    ));
                }
            }
        }
        out.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.3.law_code.cmp(&b.3.law_code))
                .then_with(|| a.4.law_code.cmp(&b.4.law_code))
        });
        let candidates = out
            .into_iter()
            .enumerate()
            .map(
                |(i, (rest_key, conflict_kind, same_document, left, right))| Candidate {
                    id: i + 1,
                    conflict_kind,
                    same_document,
                    rest_key,
                    left,
                    right,
                },
            )
            .collect();

        let mut sup_raw: Vec<(String, String, bool, bool, LegacyOcc, LegacyOcc, String)> =
            Vec::new();
        for (key, reps) in &self.legacy_map {
            for (li, ri, _kind) in pairs {
                let (Some(l), Some(r)) = (&reps[li], &reps[ri]) else {
                    continue;
                };
                if let (Some(lk), Some(rk)) = (&l.indexed_unit_key, &r.indexed_unit_key) {
                    if lk == rk {
                        // This legacy pair is already represented by a contextual candidate.
                        continue;
                    }
                }
                let same_document = l.occ.law_code == r.occ.law_code;
                let same_article = same_document
                    && l.occ.article == r.occ.article
                    && l.occ.paragraph == r.occ.paragraph;
                let both_enum = l.frame_kind == FrameKind::Enumeration
                    && r.frame_kind == FrameKind::Enumeration;
                let reason = if both_enum && l.contextual_key != r.contextual_key {
                    "DIFFERENT_ENUMERATION_FRAME"
                } else if both_enum {
                    "DIFFERENT_SCOPE_FRAME"
                } else if same_article && l.branch_id != r.branch_id {
                    "DIFFERENT_CASE_BRANCH"
                } else if l.context_missing || r.context_missing {
                    "INCOMPLETE_CONTEXT"
                } else if l.contextual_key.is_some()
                    && r.contextual_key.is_some()
                    && l.contextual_key != r.contextual_key
                {
                    if same_article {
                        "DIFFERENT_CASE_BRANCH"
                    } else {
                        "DIFFERENT_CONDITION_CONTEXT"
                    }
                } else {
                    "DIFFERENT_SCOPE_FRAME"
                };
                let explanation = Self::legacy_explanation(reason, l, r);
                let clean_key = strip_punctuation_ws(&decode_literal_newlines(key));
                sup_raw.push((
                    clean_key,
                    reason.to_string(),
                    same_document,
                    same_article,
                    (**l).clone(),
                    (**r).clone(),
                    explanation,
                ));
            }
        }
        sup_raw.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.4.occ.law_code.cmp(&b.4.occ.law_code))
                .then_with(|| a.5.occ.law_code.cmp(&b.5.occ.law_code))
        });
        let suppressed_candidates = sup_raw
            .into_iter()
            .enumerate()
            .map(
                |(
                    i,
                    (legacy_rest_key, reason_code, same_document, same_article, l, r, explanation),
                )| SuppressedCandidate {
                    id: i + 1,
                    reason_code,
                    legacy_rest_key,
                    same_document,
                    same_article,
                    left_formal_key: l.contextual_key.clone(),
                    right_formal_key: r.contextual_key.clone(),
                    left_context: l.context_text.clone(),
                    right_context: r.context_text.clone(),
                    left: l.occ,
                    right: r.occ,
                    explanation,
                },
            )
            .collect();

        CandidateBuild {
            candidates,
            suppressed_candidates,
            clauses_scanned: self.clauses_scanned,
            keys_indexed: self.keys_indexed,
            sentences_scanned: self.sentences_scanned,
            enumeration_frames: self.enumeration_frames,
            case_frames: self.case_frames,
            self_contained_units: self.self_contained_units,
            incomplete_context_units: self.incomplete_context_units,
            legacy_keys_indexed: self.legacy_map.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(code: &str, title: &str) -> Meta {
        Meta {
            change_history: String::new(),
            title: title.to_string(),
            create_time: String::new(),
            office: String::new(),
            publish_time: String::new(),
            law_code: code.to_string(),
            establish_time: String::new(),
            is_deleted: false,
            action_time: String::new(),
            expiry_time: String::new(),
            status: "1".to_string(),
            modified_time: String::new(),
            hierarchy: "0".to_string(),
            location: "全国".to_string(),
        }
    }

    fn add(
        idx: &mut CandidateIndex,
        m: &Meta,
        article: &str,
        para: &str,
        id: &str,
        line: u64,
        text: &str,
    ) -> RowAuditCounts {
        idx.observe_row("测试", "fixture.zip", m, article, para, id, line, text)
    }

    #[test]
    fn self_contained_opposites_make_candidate() {
        let mut idx = CandidateIndex::new();
        let m1 = meta("A", "甲法");
        let m2 = meta("B", "乙法");
        let c1 = add(
            &mut idx,
            &m1,
            "第一条",
            "0",
            "0",
            1,
            "当事人可以依法提出申请。",
        );
        let c2 = add(
            &mut idx,
            &m2,
            "第一条",
            "0",
            "0",
            2,
            "当事人不得依法提出申请。",
        );
        assert_eq!(c1.units, 1);
        assert_eq!(c2.units, 1);
        let built = idx.finish();
        assert_eq!(built.candidates.len(), 1);
        assert_eq!(built.candidates[0].conflict_kind, "permitted_vs_forbidden");
        assert!(!built.candidates[0].same_document);
        assert_eq!(built.candidates[0].left.sentence, "当事人可以依法提出申请");
        assert_eq!(built.candidates[0].right.sentence, "当事人不得依法提出申请");
        assert!(built.suppressed_candidates.is_empty());
        assert_eq!(built.sentences_scanned, 2);
    }

    #[test]
    fn first_occurrence_and_same_polarity_are_preserved() {
        let mut idx = CandidateIndex::new();
        let m = meta("A", "甲法");
        add(
            &mut idx,
            &m,
            "第一条",
            "0",
            "0",
            1,
            "当事人应当依法提出申请。",
        );
        add(
            &mut idx,
            &m,
            "第二条",
            "0",
            "1",
            2,
            "当事人必须依法提出申请。",
        );
        add(
            &mut idx,
            &m,
            "第三条",
            "0",
            "2",
            3,
            "当事人不得依法提出申请。",
        );
        let built = idx.finish();
        assert_eq!(built.candidates.len(), 1);
        assert_eq!(built.candidates[0].conflict_kind, "required_vs_forbidden");
        assert_eq!(built.candidates[0].left.sentence, "当事人应当依法提出申请");
        assert_eq!(built.candidates[0].right.sentence, "当事人不得依法提出申请");
        assert!(built.suppressed_candidates.is_empty());
    }

    #[test]
    fn different_enumeration_frames_are_suppressed_not_candidates() {
        let mut idx = CandidateIndex::new();
        let m = meta("GUARANTEE", "中华人民共和国担保法");
        let art34 = r#"第三十四条 下列财产可以抵押:\n(一)抵押人所有的房屋和其他地上定着物;\n(二)抵押人所有的机器、交通运输工具和其他财产;\n(三)抵押人依法有权处分的国有的土地使用权、房屋和其他地上定着物;\n(四)抵押人依法有权处分的国有的机器、交通运输工具和其他财产;\n(五)抵押人依法承包并经发包方同意抵押的荒山、荒沟、荒丘、荒滩等荒地的土地使用权;\n(六)依法可以抵押的其他财产。"#;
        let art37 = r#"第三十七条 下列财产不得抵押:\n(一)土地所有权;\n(二)耕地、宅基地、自留地、自留山等集体所有的土地使用权,但本法第三十四条第(五)项、第三十六条第三款规定的除外;\n(三)学校、幼儿园、医院等以公益为目的的事业单位、社会团体的教育设施、医疗卫生设施和其他社会公益设施;\n(四)所有权、使用权不明或者有争议的财产;\n(五)依法被查封、扣押、监管的财产;\n(六)依法不得抵押的其他财产。"#;
        let c1 = add(&mut idx, &m, "第三十四条", "0", "47", 18257, art34);
        let c2 = add(&mut idx, &m, "第三十七条", "0", "54", 18264, art37);
        assert_eq!(c1.enumeration_frames, 1);
        assert_eq!(c2.enumeration_frames, 1);
        let built = idx.finish();
        assert!(
            built.candidates.is_empty(),
            "different enumeration frames must not be candidates"
        );
        assert_eq!(built.suppressed_candidates.len(), 1);
        let s = &built.suppressed_candidates[0];
        assert_eq!(s.reason_code, "DIFFERENT_ENUMERATION_FRAME");
        assert_eq!(s.left.article, "第三十四条");
        assert_eq!(s.right.article, "第三十七条");
        assert!(s.left.sentence.contains("依法可以抵押的其他财产"));
        assert!(s.right.sentence.contains("依法不得抵押的其他财产"));
        assert!(s.explanation.contains("不同列举框架"));
        assert!(s.explanation.contains("第三十四条"));
        assert!(s.explanation.contains("第三十七条"));
    }

    #[test]
    fn identical_enumeration_list_with_opposite_leads_is_candidate() {
        let mut idx = CandidateIndex::new();
        let m1 = meta("A", "示例法甲");
        let m2 = meta("B", "示例法乙");
        add(
            &mut idx,
            &m1,
            "第一条",
            "0",
            "0",
            1,
            "第一条 下列财产可以抵押:\n(一)房屋;\n(二)机器。",
        );
        add(
            &mut idx,
            &m2,
            "第二条",
            "0",
            "0",
            2,
            "第二条 下列财产不得抵押:\n(一)房屋;\n(二)机器。",
        );
        let built = idx.finish();
        assert_eq!(
            built.candidates.len(),
            1,
            "identical complete enumeration frames with opposite deontics should remain candidates"
        );
        assert_eq!(built.candidates[0].conflict_kind, "permitted_vs_forbidden");
        assert!(built.suppressed_candidates.is_empty());
        assert_eq!(built.enumeration_frames, 2);
    }

    #[test]
    fn different_case_branches_are_suppressed_not_candidates() {
        let mut idx = CandidateIndex::new();
        let m = meta(
            "CPL",
            "最高人民法院关于适用《中华人民共和国民事诉讼法》的解释",
        );
        let art426 = "第四百二十六条 对小额诉讼案件的判决、裁定,当事人以民事诉讼法第二百条规定的事由向原审人民法院申请再审的,人民法院应当受理。申请再审事由成立的,应当裁定再审,组成合议庭进行审理。作出的再审判决、裁定,当事人不得上诉。当事人以不应按小额诉讼案件审理为由向原审人民法院申请再审的,人民法院应当受理。理由成立的,应当裁定再审,组成合议庭审理。作出的再审判决、裁定,当事人可以上诉。";
        let counts = add(&mut idx, &m, "第四百二十六条", "0", "491", 18288, art426);
        assert_eq!(counts.case_frames, 5, "branch 1 yields sentences 2-3; branch 2 head and its continuations yield sentences 4-6");
        assert_eq!(
            counts.self_contained_units, 1,
            "only sentence 1 opens the first self-contained branch head"
        );
        let built = idx.finish();
        assert!(
            built.candidates.is_empty(),
            "different retrial case branches must not be candidates"
        );
        assert_eq!(built.suppressed_candidates.len(), 1);
        let s = &built.suppressed_candidates[0];
        assert_eq!(s.reason_code, "DIFFERENT_CASE_BRANCH");
        assert!(s.same_document && s.same_article);
        assert!(s.left.sentence.contains("可以上诉"));
        assert!(s.right.sentence.contains("不得上诉"));
        assert!(s.left_context.contains("不应按小额诉讼案件审理为由"));
        assert!(s.right_context.contains("第二百条规定的事由"));
        assert!(s.explanation.contains("分情形规定"));
    }

    #[test]
    fn same_condition_in_different_self_contained_paragraphs_still_candidate() {
        let mut idx = CandidateIndex::new();
        let m = meta("A", "示例法");
        add(
            &mut idx,
            &m,
            "第一条",
            "0",
            "0",
            1,
            "当事人以未按期申报为由申请补办的，当事人不得补办。",
        );
        add(
            &mut idx,
            &m,
            "第二条",
            "0",
            "1",
            2,
            "当事人以未按期申报为由申请补办的，当事人可以补办。",
        );
        let built = idx.finish();
        assert_eq!(built.candidates.len(), 1);
        assert_eq!(built.candidates[0].conflict_kind, "permitted_vs_forbidden");
        assert!(built.suppressed_candidates.is_empty());
    }

    #[test]
    fn deictic_conclusions_without_context_are_incomplete() {
        let mut idx = CandidateIndex::new();
        let m1 = meta("A", "甲法");
        let m2 = meta("B", "乙法");
        let c1 = add(
            &mut idx,
            &m1,
            "第一条",
            "0",
            "0",
            1,
            "作出的再审判决、裁定，当事人不得上诉。",
        );
        let c2 = add(
            &mut idx,
            &m2,
            "第一条",
            "0",
            "0",
            2,
            "作出的再审判决、裁定，当事人可以上诉。",
        );
        assert_eq!(c1.incomplete_context_units, 1);
        assert_eq!(c2.incomplete_context_units, 1);
        let built = idx.finish();
        assert!(built.candidates.is_empty());
        assert_eq!(built.suppressed_candidates.len(), 1);
        assert_eq!(
            built.suppressed_candidates[0].reason_code,
            "INCOMPLETE_CONTEXT"
        );
        assert_eq!(built.incomplete_context_units, 2);
        assert_eq!(built.clauses_scanned, 0);
    }
}
