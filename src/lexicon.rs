//! Lexical normalization for norm-structure extraction:
//! - synonym predicate canonicalization (交纳→缴纳, 检举→举报, …)
//! - embedded negation in predicates (可以不予公示 → exempt 公示; 应当不低于 → forbidden 低于)
//! - proviso/exception conditions (但是X除外 → condition 非:X; 除X外 → condition 非:X)
//! - article cross-reference numeral normalization (第二百零七条 → 第207条)

use crate::normalize::{cn_number, is_numeral_char, strip_punctuation_ws, Deontic};

/// Synonym replacement map applied inside normative text fields.
pub const SYNONYMS: [(&str, &str); 12] = [
    ("交纳", "缴纳"),
    ("缴付", "缴纳"),
    ("缴交", "缴纳"),
    ("拒收", "拒绝接收"),
    ("拒付", "拒绝支付"),
    ("呈报", "报送"),
    ("上报", "报送"),
    ("检举", "举报"),
    ("控告", "举报"),
    ("揭发", "举报"),
    ("知悉", "知道"),
    ("准许", "批准"),
];

/// Negation prefixes that flip the outer deontic polarity when they head a predicate.
/// Longest-match; bare 不 is handled separately.
pub const NEG_PREFIXES: [&str; 13] = [
    "不得", "不准", "不许", "不能", "禁止", "严禁", "不予", "不再", "不经", "无权", "拒绝", "免予",
    "免于",
];

/// Lexical words that begin with a negation character but are not predicate negation.
const LEXICAL_GUARDS: [&str; 22] = [
    "不动产",
    "不可抗力",
    "不可分割",
    "不可避免",
    "不利",
    "不同",
    "不仅",
    "不论",
    "不管",
    "不断",
    "不必要",
    "不服",
    "不行",
    "不对",
    "不满",
    "未成年",
    "未满",
    "无偿",
    "无期",
    "无效",
    "无民事",
    "无理",
];

const COORDINATORS: [&str; 9] = ["、", "，", "；", "或者", "以及", "和", "及", "与", "或"];

fn flip_polarity(d: Deontic) -> Deontic {
    match d {
        Deontic::Required => Deontic::Forbidden,
        Deontic::Forbidden => Deontic::Required,
        Deontic::Permitted => Deontic::Exempt,
        Deontic::Exempt => Deontic::Permitted,
    }
}

fn has_coordinator(s: &str) -> bool {
    COORDINATORS.iter().any(|c| s.contains(c))
}

/// Replace common legal synonym predicates with one canonical form.
pub fn apply_synonyms(text: &str) -> String {
    let mut out = text.to_string();
    for (from, to) in SYNONYMS {
        out = out.replace(from, to);
    }
    out
}

fn starts_with_negation(word: &str) -> bool {
    if word.starts_with('不') || word.starts_with("未") {
        return true;
    }
    NEG_PREFIXES.iter().any(|p| word.starts_with(p))
}

/// Strip an embedded negation prefix from a predicate and flip deontic polarity.
/// Returns `(new_polarity, base_predicate)`; unchanged input when no safe flip applies.
pub fn canonical_predicate(polarity: Deontic, predicate: &str) -> (Deontic, String) {
    let pred = predicate.trim();
    if pred.is_empty() {
        return (polarity, String::new());
    }
    for guard in LEXICAL_GUARDS {
        if pred.starts_with(guard) {
            return (polarity, apply_synonyms(pred));
        }
    }
    if pred.starts_with("未经") || pred.starts_with("未满") || pred.starts_with("未曾") {
        return (polarity, apply_synonyms(pred));
    }
    let mut best: Option<&str> = None;
    for prefix in NEG_PREFIXES {
        if pred.starts_with(prefix)
            && pred.len() > prefix.len()
            && best.map(|b| prefix.len() > b.len()).unwrap_or(true)
        {
            best = Some(prefix);
        }
    }
    if pred.starts_with('未')
        && pred.len() > '未'.len_utf8()
        && best.map(|b| '未'.len_utf8() > b.len()).unwrap_or(true)
    {
        best = Some("未");
    }
    if pred.starts_with('不')
        && pred.len() > '不'.len_utf8()
        && best.map(|b| '不'.len_utf8() > b.len()).unwrap_or(true)
    {
        best = Some("不");
    }
    let Some(prefix) = best else {
        return (polarity, apply_synonyms(pred));
    };
    let base = &pred[prefix.len()..];
    if base.chars().count() < 2 || has_coordinator(base) || starts_with_negation(base) {
        return (polarity, apply_synonyms(pred));
    }
    // 禁止未取得…生产 / 不得未经… are double-scoped readings; keep intact.
    if matches!(prefix, "未" | "不") && polarity == Deontic::Forbidden {
        return (polarity, apply_synonyms(pred));
    }
    (flip_polarity(polarity), apply_synonyms(base))
}

const SUBJECT_CONJUNCTIONS: [&str; 9] = [
    "但是", "但", "并且", "并", "且", "同时", "或者", "或", "以及",
];

/// Strip a leading conjunction (但是/但/并/或者/…) from a clause subject such as
/// `但每届任期` → `每届任期`; used after proviso or clause splits.
pub fn strip_subject_conjunction(subject: &str) -> String {
    let s = subject.trim();
    for pre in SUBJECT_CONJUNCTIONS {
        if let Some(rest) = s.strip_prefix(pre) {
            let rest = rest.trim();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    s.to_string()
}

/// Characters that may precede 除 when it is part of a word such as 解除/消除/扣除,
/// not a `除X外` proviso marker.
const NON_PROVISO_PREV: [char; 12] = [
    '解', '消', '清', '扣', '免', '排', '开', '删', '去', '除', '涤', '剔',
];

/// Split a sentence holding a proviso/exception:
/// - `除X外，…` / `除X以外，…` / `除X之外，…` (leading or mid-sentence) → (main, Some(X))
/// - `…但是X除外` / `…但X除外`                                        → (main, Some(X))
///
/// Returns `(main_text, exception_text)` with trailing 的 stripped from the exception.
pub fn split_proviso(sentence: &str) -> (String, Option<String>) {
    let s = sentence.trim();
    // Form 1: 除X外 anywhere (leading or mid-sentence); skip word-internal 除 (解除/消除/…)
    let mut search_from = 0usize;
    while let Some(rel) = s[search_from..].find('除') {
        let start = search_from + rel;
        search_from = start + '除'.len_utf8();
        if start > 0 {
            if let Some(prev) = s[..start].chars().next_back() {
                if NON_PROVISO_PREV.contains(&prev) {
                    continue;
                }
            }
        }
        let rest = &s[start + '除'.len_utf8()..];
        let clause_end = rest
            .find(['，', ',', '。', '；', ';', '：', ':'])
            .unwrap_or(rest.len());
        let clause = &rest[..clause_end];
        for token in ["以外", "之外", "外"] {
            if let Some(i) = clause.find(token) {
                if i > 0 {
                    let exc = clause[..i].trim().trim_end_matches('的').trim();
                    let after = &rest[clause_end..];
                    let main = format!("{}{}", &s[..start], after);
                    let main = main
                        .trim_start_matches(['，', ',', ' ', '\u{3000}'])
                        .trim()
                        .trim_end_matches(['，', ','])
                        .trim();
                    if !exc.is_empty() && !main.is_empty() {
                        return (main.to_string(), Some(exc.to_string()));
                    }
                    break;
                }
            }
        }
    }
    // Form 2: trailing …但是X除外 / …但X除外
    for marker in ["但是", "但"] {
        if let Some(pos) = s.rfind(marker) {
            if pos > 0 {
                if let Some(prev) = s[..pos].chars().next_back() {
                    if NON_PROVISO_PREV.contains(&prev) {
                        continue;
                    }
                }
            }
            let tail = &s[pos + marker.len()..];
            if let Some(end) = tail.rfind("除外") {
                if end > 0 {
                    let exc = tail[..end].trim().trim_end_matches('的').trim();
                    let main = s[..pos].trim().trim_end_matches(['，', ',']).trim();
                    if !exc.is_empty() && !main.is_empty() {
                        return (main.to_string(), Some(exc.to_string()));
                    }
                }
            }
            break;
        }
    }
    (s.to_string(), None)
}

/// Canonicalize article cross-reference numerals: `第二百零七条` → `第207条`.
pub fn normalize_article_refs(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '第' {
            let mut j = i + 1;
            while j < chars.len() && is_numeral_char(chars[j]) {
                j += 1;
            }
            if j > i + 1 && j < chars.len() && chars[j] == '条' {
                let num_str: String = chars[i + 1..j].iter().collect();
                if let Some(n) = cn_number(&num_str) {
                    out.push_str(&format!("第{n}条"));
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Split a `…,但是/但…` sentence whose trailing clause carries its own deontic norm:
/// `董事任期由公司章程规定,但每届任期不得超过三年` → (prefix, Some(sub)).
/// Used when the trailing clause has a deontic marker and is not an 除外 proviso.
pub fn split_but_clause(clean: &str) -> (String, Option<String>) {
    let s = clean.trim();
    // longest marker first; the trailing clause must contain a deontic modal
    for marker in ["但是", "但"] {
        if let Some(pos) = s.rfind(marker) {
            if pos == 0 {
                continue;
            }
            if let Some(prev) = s[..pos].chars().next_back() {
                if NON_PROVISO_PREV.contains(&prev) {
                    continue;
                }
            }
            let sub = s[pos + marker.len()..].trim();
            if sub.is_empty() || sub.contains("除外") {
                continue;
            }
            if crate::normalize::first_deontic_match(sub).is_none() {
                continue;
            }
            let prefix = s[..pos].trim().trim_end_matches(['，', ',']).trim();
            if prefix.is_empty() {
                continue;
            }
            return (prefix.to_string(), Some(sub.to_string()));
        }
    }
    (s.to_string(), None)
}

/// Normalize a proviso exception into a condition marker `非:...`.
pub fn exception_condition(exception: &str) -> String {
    format!("非:{}", strip_punctuation_ws(exception))
}

/// Full normalization for free-text fields (subject/condition/object):
/// synonyms + article reference numerals.
pub fn normalize_field(text: &str) -> String {
    normalize_article_refs(&apply_synonyms(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synonyms_canonicalize() {
        assert_eq!(
            apply_synonyms("交纳旅游服务质量保证金"),
            "缴纳旅游服务质量保证金"
        );
        assert_eq!(
            apply_synonyms("对违反本条例的行为进行检举"),
            "对违反本条例的行为进行举报"
        );
        assert_eq!(apply_synonyms("拒收投标文件"), "拒绝接收投标文件");
    }

    #[test]
    fn embedded_negation_flips_polarity() {
        assert_eq!(
            canonical_predicate(Deontic::Permitted, "不予公示"),
            (Deontic::Exempt, "公示".to_string())
        );
        assert_eq!(
            canonical_predicate(Deontic::Permitted, "不再提取"),
            (Deontic::Exempt, "提取".to_string())
        );
        assert_eq!(
            canonical_predicate(Deontic::Required, "不低于当地公务员的平均工资水平"),
            (
                Deontic::Forbidden,
                "低于当地公务员的平均工资水平".to_string()
            )
        );
        assert_eq!(
            canonical_predicate(Deontic::Permitted, "拒绝检查"),
            (Deontic::Exempt, "检查".to_string())
        );
    }

    #[test]
    fn lexical_guards_not_flipped() {
        assert_eq!(
            canonical_predicate(Deontic::Required, "不动产登记"),
            (Deontic::Required, "不动产登记".to_string())
        );
        assert_eq!(
            canonical_predicate(Deontic::Required, "不断提高知识产权质量"),
            (Deontic::Required, "不断提高知识产权质量".to_string())
        );
        assert_eq!(
            canonical_predicate(Deontic::Forbidden, "无偿向关联方提供资金"),
            (Deontic::Forbidden, "无偿向关联方提供资金".to_string())
        );
    }

    #[test]
    fn coordinated_and_forbidden_negations_kept_intact() {
        assert_eq!(
            canonical_predicate(Deontic::Permitted, "不占或者少占耕地"),
            (Deontic::Permitted, "不占或者少占耕地".to_string())
        );
        assert_eq!(
            canonical_predicate(Deontic::Forbidden, "未取得许可生产"),
            (Deontic::Forbidden, "未取得许可生产".to_string())
        );
    }

    #[test]
    fn proviso_split_handles_both_forms() {
        let (main, exc) =
            split_proviso("承租人应当妥善保管民用航空器,但是合理损耗和出租人同意的改变除外");
        assert!(main.ends_with("妥善保管民用航空器"));
        assert_eq!(exc.as_deref(), Some("合理损耗和出租人同意的改变"));

        let (main, exc) =
            split_proviso("除因国家安全需要外,任何组织或者个人不得侵犯公民的通信自由");
        assert!(main.starts_with("任何组织或者个人"));
        assert_eq!(exc.as_deref(), Some("因国家安全需要"));

        let (main, exc) = split_proviso("法律另有规定的除外");
        assert_eq!(main, "法律另有规定的除外");
        assert!(exc.is_none());
    }

    #[test]
    fn article_refs_normalized() {
        assert_eq!(
            normalize_article_refs("依照本法第二百零七条处理"),
            "依照本法第207条处理"
        );
        assert_eq!(normalize_article_refs("第十一条"), "第11条");
        assert_eq!(normalize_article_refs("无条号"), "无条号");
    }

    #[test]
    fn proviso_split_handles_mid_sentence_except() {
        let (main, exc) = split_proviso("第一百七十一条 公司除法定的会计账簿外,不得另立会计账簿");
        assert!(main.contains("不得另立会计账簿"));
        assert!(!main.contains("会计账簿外"));
        assert_eq!(exc.as_deref(), Some("法定的会计账簿"));
    }

    #[test]
    fn proviso_split_handles_yiwai_yizhi_variants() {
        let (main, exc) =
            split_proviso("死刑除依法由最高人民法院判决的以外,应当报请最高人民法院核准");
        assert!(main.starts_with("死刑"));
        assert!(main.contains("应当报请最高人民法院核准"));
        assert!(!main.contains("以外"));
        assert_eq!(exc.as_deref(), Some("依法由最高人民法院判决"));
    }

    #[test]
    fn but_clause_split_extracts_subordinate_norm() {
        let (prefix, sub) = split_but_clause("董事任期由公司章程规定,但每届任期不得超过三年");
        assert_eq!(prefix, "董事任期由公司章程规定");
        assert_eq!(sub.as_deref(), Some("每届任期不得超过三年"));
        // sentence with no deontic in the subordinate clause is not split
        let (unchanged, none) = split_but_clause("公司存续,但不参加诉讼的除外");
        assert!(none.is_none());
        assert!(unchanged.contains("但不参加诉讼"));
    }

    #[test]
    fn subject_conjunction_is_stripped() {
        assert_eq!(strip_subject_conjunction("但每届任期"), "每届任期");
        assert_eq!(strip_subject_conjunction("并且申请人"), "申请人");
        assert_eq!(strip_subject_conjunction("或者有关机关"), "有关机关");
        assert_eq!(strip_subject_conjunction("当事人"), "当事人");
    }

    #[test]
    fn normalize_field_combines_synonym_and_refs() {
        assert_eq!(
            normalize_field("依照本法第二百零七条交纳费用"),
            "依照本法第207条缴纳费用"
        );
    }
}
