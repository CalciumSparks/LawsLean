use crate::lexicon;
use crate::model::{Meta, Occ};
use crate::normalize::{
    decode_literal_newlines, detect_enumeration_frame, extract_clauses, has_strong_case_cue,
    is_deictic_start, present_polarities, remove_all_deontic_tokens, split_sentences,
    strip_article_prefix, strip_punctuation_ws, Deontic,
};

pub use crate::normalize::{first_deontic_match, DeonticMatch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    Enumeration,
    CaseBranch,
    SelfContained,
    Incomplete,
}

#[derive(Clone, Debug)]
pub struct LegacyOcc {
    pub occ: Occ,
    pub frame_kind: FrameKind,
    pub branch_id: Option<usize>,
    pub contextual_key: Option<String>,
    pub indexed_unit_key: Option<String>,
    pub context_text: String,
    pub frame_label: String,
    pub item_count: usize,
    pub context_missing: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RowAuditCounts {
    pub sentences: u64,
    pub units: u64,
    pub enumeration_frames: u64,
    pub case_frames: u64,
    pub self_contained_units: u64,
    pub incomplete_context_units: u64,
}

#[derive(Clone, Debug)]
pub struct StructuredNorm {
    pub subject: String,
    pub predicate: String,
    pub condition: String,
    /// Complete enumeration list content (items joined) for enumeration frames.
    pub object: String,
    /// Deontic polarity after embedded-negation normalization (e.g. 可以不予公示 → Exempt).
    pub polarity: Deontic,
}

#[derive(Clone, Debug)]
pub struct ContextUnit {
    pub key: String,
    pub polarity: Deontic,
    pub occ: Occ,
    pub structured: StructuredNorm,
}

#[derive(Clone, Debug)]
pub struct LegacyEntry {
    pub key: String,
    pub polarity: Deontic,
    pub legacy: LegacyOcc,
}

#[derive(Clone, Debug, Default)]
pub struct RowExtraction {
    pub counts: RowAuditCounts,
    pub context_units: Vec<ContextUnit>,
    pub legacy_entries: Vec<LegacyEntry>,
}

impl RowExtraction {
    fn push_context(
        &mut self,
        key: String,
        polarity: Deontic,
        occ: Occ,
        structured: StructuredNorm,
    ) {
        self.counts.units += 1;
        self.context_units.push(ContextUnit {
            key,
            polarity,
            occ,
            structured,
        });
    }

    fn push_legacy(&mut self, key: String, polarity: Deontic, legacy: LegacyOcc) {
        self.legacy_entries.push(LegacyEntry {
            key,
            polarity,
            legacy,
        });
    }
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.push('…');
    }
    out
}

pub fn clean_display(s: &str) -> String {
    let decoded = decode_literal_newlines(s);
    let joined = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_chars(&joined, 220)
}

#[allow(clippy::too_many_arguments)]
pub fn make_occ(
    category: &str,
    archive: &str,
    meta: &Meta,
    article: &str,
    paragraph: &str,
    in_document_id: &str,
    line_no: u64,
    sentence: String,
) -> Occ {
    Occ {
        category: category.to_string(),
        archive: archive.to_string(),
        law_code: meta.law_code.clone(),
        title: meta.title.clone(),
        article: article.to_string(),
        paragraph: paragraph.to_string(),
        in_document_id: in_document_id.to_string(),
        status: meta.status.clone(),
        line_no,
        sentence,
    }
}

/// Pure output of rewriting one source paragraph into formal norm units.
#[allow(clippy::too_many_arguments)]
pub fn extract_row(
    category: &str,
    archive: &str,
    meta: &Meta,
    article: &str,
    paragraph: &str,
    in_document_id: &str,
    line_no: u64,
    text: &str,
) -> RowExtraction {
    let mut out = RowExtraction::default();
    let decoded = decode_literal_newlines(text);
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        return out;
    }
    if let Some(frame) = detect_enumeration_frame(text) {
        out.counts.sentences = split_sentences(&frame.full_text).len() as u64;
        // Keep legacy sentence rows (extracted from the untouched source text) for suppression audits.
        for clause in extract_clauses(text) {
            let occ = make_occ(
                category,
                archive,
                meta,
                article,
                paragraph,
                in_document_id,
                line_no,
                clean_display(&clause.sentence),
            );
            let broken = LegacyOcc {
                occ,
                frame_kind: FrameKind::Enumeration,
                branch_id: None,
                contextual_key: Some(frame.full_key.clone()),
                indexed_unit_key: None,
                context_text: frame.lead_in.clone(),
                frame_label: frame.lead_in.clone(),
                item_count: frame.items.len(),
                context_missing: false,
            };
            out.push_legacy(clause.rest_key, clause.polarity, broken);
        }
        if let Some(pol) = frame.deontic {
            let occ = make_occ(
                category,
                archive,
                meta,
                article,
                paragraph,
                in_document_id,
                line_no,
                clean_display(&frame.full_text),
            );
            out.counts.enumeration_frames += 1;
            let lead = strip_article_prefix(&frame.lead_in);
            let mut structured = structure_clean(&lead, pol);
            // Keep the complete enumeration list in object so different lists do not collide.
            structured.object = frame
                .items
                .iter()
                .map(|item| lexicon::normalize_field(&strip_punctuation_ws(item)))
                .collect::<Vec<_>>()
                .join("\u{1f}");
            out.push_context(frame.full_key.clone(), pol, occ, structured);
        }
        return out;
    }

    let sentences = split_sentences(trimmed);
    let mut branch_id = 0usize;
    let mut branch_has_deontic = false;
    let mut prior_readable: Vec<String> = Vec::new();

    for raw in sentences {
        let orig = raw.trim().to_string();
        if orig.is_empty() {
            continue;
        }
        out.counts.sentences += 1;
        let clean = strip_article_prefix(&orig);

        if branch_has_deontic && has_strong_case_cue(&clean) {
            branch_id += 1;
            branch_has_deontic = false;
            prior_readable.clear();
        }

        let pols = present_polarities(&clean);
        let branch_kind = if branch_id == 0 && prior_readable.is_empty() {
            FrameKind::SelfContained
        } else {
            FrameKind::CaseBranch
        };

        let context_norm_full = prior_readable
            .iter()
            .map(|s| strip_punctuation_ws(&remove_all_deontic_tokens(&strip_article_prefix(s))))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\u{1f}");
        let context_norm = truncate_chars(&context_norm_full, 400);
        let context_readable = prior_readable.join(" ");

        let legacy_clause = extract_clauses(&orig).into_iter().next();
        let mut indexed_key: Option<String> = None;
        let mut context_missing = false;

        if pols.len() == 1 {
            let pol = pols[0];
            let rest = strip_punctuation_ws(&remove_all_deontic_tokens(&clean));
            if !rest.is_empty() {
                if context_norm.is_empty() && is_deictic_start(&clean) {
                    context_missing = true;
                    out.counts.incomplete_context_units += 1;
                } else {
                    let key = if context_norm.is_empty() {
                        rest.clone()
                    } else {
                        format!("{context_norm}\u{1f}{rest}")
                    };
                    indexed_key = Some(key.clone());
                    let occ = make_occ(
                        category,
                        archive,
                        meta,
                        article,
                        paragraph,
                        in_document_id,
                        line_no,
                        orig.clone(),
                    );
                    let structured = build_structured(clean.as_str(), pol, &context_norm);
                    out.push_context(key, pol, occ, structured);
                    match branch_kind {
                        FrameKind::SelfContained => out.counts.self_contained_units += 1,
                        FrameKind::CaseBranch => out.counts.case_frames += 1,
                        _ => {}
                    }
                }
            }
        }

        if let Some(clause) = legacy_clause {
            let kind = if context_missing {
                FrameKind::Incomplete
            } else {
                branch_kind
            };
            let occ = make_occ(
                category,
                archive,
                meta,
                article,
                paragraph,
                in_document_id,
                line_no,
                clean_display(&clause.sentence),
            );
            let legacy = LegacyOcc {
                occ,
                frame_kind: kind,
                branch_id: Some(branch_id),
                contextual_key: indexed_key.clone(),
                indexed_unit_key: indexed_key,
                context_text: context_readable,
                frame_label: String::new(),
                item_count: 0,
                context_missing,
            };
            out.push_legacy(clause.rest_key, clause.polarity, legacy);
        }

        if !pols.is_empty() {
            branch_has_deontic = true;
        }
        prior_readable.push(clean);
        if prior_readable.len() > 3 {
            prior_readable.remove(0);
        }
    }
    out
}

/// Split a deontic sentence into (condition, subject, predicate, modal token):
/// `[condition,] subject + modal + predicate`.
pub fn structure_parts(clean: &str) -> (String, String, String, String) {
    let Some(m) = first_deontic_match(clean) else {
        return (
            String::new(),
            String::new(),
            strip_punctuation_ws(clean),
            String::new(),
        );
    };
    let left = &clean[..m.start];
    let right = &clean[m.end..];
    let token = clean[m.start..m.end].to_string();
    let mut condition = String::new();
    let mut subject = left;
    let parts: Vec<&str> = left
        .split(['，', ','])
        .filter(|p| !p.trim().is_empty())
        .collect();
    if parts.len() > 1 {
        let head = parts[..parts.len() - 1].join(",");
        condition = strip_punctuation_ws(&head);
        subject = parts[parts.len() - 1];
    }
    (
        condition,
        strip_punctuation_ws(subject),
        strip_punctuation_ws(right),
        token,
    )
}

/// Structure a lead-in or sentence whose article prefix has already been removed.
pub fn structure_clean(clean: &str, polarity: Deontic) -> StructuredNorm {
    let (condition, subject, predicate, _tok) = structure_parts(clean);
    let (flipped, predicate) = lexicon::canonical_predicate(polarity, &predicate);
    StructuredNorm {
        subject: lexicon::normalize_field(&subject),
        predicate,
        condition: lexicon::normalize_field(&condition),
        object: String::new(),
        polarity: flipped,
    }
}

/// Build the four-extension structured norm from a deontic sentence:
/// proviso split -> but-clause split -> embedded negation -> synonym/ref normalization.
pub fn build_structured(clean: &str, polarity: Deontic, context_norm: &str) -> StructuredNorm {
    // 1) Proviso/exception split: 除X外… / …但X除外
    let (main, exception) = lexicon::split_proviso(clean);

    // 1b) Mid-sentence but-clause carrying its own deontic norm:
    //     「董事任期由公司章程规定,但每届任期不得超过三年」
    //     → leading clause becomes the condition, trailing clause is the norm.
    let (but_prefix, main) = match lexicon::split_but_clause(&main) {
        (prefix, Some(sub)) => (Some(prefix), sub),
        (_, None) => (None, main),
    };

    // 2) Structure the main clause
    let (syntax_condition, subject, predicate, _tok) = structure_parts(&main);

    // 3) Embedded negation in predicate flips the polarity
    let (flipped, predicate) = lexicon::canonical_predicate(polarity, &predicate);

    // 4) Condition assembly: deictic clauses bind prior branch context
    let mut condition = if is_deictic_start(&main) && !context_norm.is_empty() {
        if syntax_condition.is_empty() {
            context_norm.to_string()
        } else {
            format!("{context_norm}\u{1f}{syntax_condition}")
        }
    } else {
        syntax_condition
    };
    if let Some(prefix) = but_prefix {
        let prefix_norm = lexicon::normalize_field(&strip_punctuation_ws(&prefix));
        condition = if condition.is_empty() {
            prefix_norm
        } else {
            format!("{prefix_norm}\u{1f}{condition}")
        };
    }
    if let Some(exception_text) = exception {
        let marker = lexicon::exception_condition(&exception_text);
        condition = if condition.is_empty() {
            marker
        } else {
            format!("{condition}\u{1f}{marker}")
        };
    }

    StructuredNorm {
        subject: lexicon::strip_subject_conjunction(&lexicon::normalize_field(&subject)),
        predicate,
        condition: lexicon::normalize_field(&condition),
        object: String::new(),
        polarity: flipped,
    }
}
