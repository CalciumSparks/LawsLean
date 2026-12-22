use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Deontic {
    Required,
    Forbidden,
    Permitted,
    Exempt,
}

impl Deontic {
    pub const ALL: [Deontic; 4] = [
        Deontic::Required,
        Deontic::Forbidden,
        Deontic::Permitted,
        Deontic::Exempt,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Deontic::Required => "required",
            Deontic::Forbidden => "forbidden",
            Deontic::Permitted => "permitted",
            Deontic::Exempt => "exempt",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Deontic::Required => 0,
            Deontic::Forbidden => 1,
            Deontic::Permitted => 2,
            Deontic::Exempt => 3,
        }
    }

    pub fn from_index(i: usize) -> Option<Self> {
        Self::ALL.get(i).copied()
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "required" => Some(Deontic::Required),
            "forbidden" => Some(Deontic::Forbidden),
            "permitted" => Some(Deontic::Permitted),
            "exempt" => Some(Deontic::Exempt),
            _ => None,
        }
    }
}

pub fn is_conflict_pair(a: Deontic, b: Deontic) -> bool {
    matches!(
        (a, b),
        (Deontic::Required, Deontic::Forbidden)
            | (Deontic::Forbidden, Deontic::Required)
            | (Deontic::Required, Deontic::Exempt)
            | (Deontic::Exempt, Deontic::Required)
            | (Deontic::Permitted, Deontic::Forbidden)
            | (Deontic::Forbidden, Deontic::Permitted)
    )
}

pub fn conflict_kind(a: Deontic, b: Deontic) -> Option<&'static str> {
    if !is_conflict_pair(a, b) {
        return None;
    }
    let pair = if a.index() <= b.index() {
        (a, b)
    } else {
        (b, a)
    };
    match pair {
        (Deontic::Required, Deontic::Forbidden) => Some("required_vs_forbidden"),
        (Deontic::Required, Deontic::Permitted) => None,
        (Deontic::Required, Deontic::Exempt) => Some("required_vs_exempt"),
        (Deontic::Forbidden, Deontic::Permitted) => Some("permitted_vs_forbidden"),
        _ => None,
    }
}

pub fn decode_literal_newlines(s: &str) -> String {
    s.replace("\\n", "\n")
}

pub fn is_numeral_char(c: char) -> bool {
    c.is_ascii_digit()
        || matches!(
            c,
            '零' | '〇'
                | '一'
                | '二'
                | '两'
                | '三'
                | '四'
                | '五'
                | '六'
                | '七'
                | '八'
                | '九'
                | '十'
                | '百'
                | '千'
        )
}

pub fn is_structural_heading(line: &str) -> bool {
    let t = line.trim();
    let mut it = t.chars();
    if it.next() != Some('第') {
        return false;
    }
    let rest: Vec<char> = it.collect();
    let mut i = 0usize;
    while i < rest.len() && is_numeral_char(rest[i]) {
        i += 1;
    }
    if i == 0 || i >= rest.len() {
        return false;
    }
    if !matches!(rest[i], '编' | '章' | '节') {
        return false;
    }
    i += 1;
    while i < rest.len() && (rest[i].is_whitespace() || rest[i] == '　') {
        i += 1;
    }
    let tail_len = rest.len() - i;
    tail_len <= 50
}

pub fn clean_text(s: &str) -> String {
    let decoded = decode_literal_newlines(s);
    let kept: Vec<&str> = decoded
        .split('\n')
        .filter(|line| !is_structural_heading(line))
        .collect();
    kept.join("\n")
}

pub fn is_punctuation_or_ws(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '，' | '。'
                | '；'
                | '：'
                | '、'
                | ','
                | '.'
                | ';'
                | ':'
                | '!'
                | '?'
                | '！'
                | '？'
                | '（'
                | '）'
                | '('
                | ')'
                | '['
                | ']'
                | '【'
                | '】'
                | '“'
                | '”'
                | '"'
                | '\''
                | '‘'
                | '’'
                | '《'
                | '》'
                | '<'
                | '>'
                | '—'
                | '－'
                | '-'
                | '…'
                | '·'
        )
}

pub fn strip_punctuation_ws(s: &str) -> String {
    s.chars().filter(|c| !is_punctuation_or_ws(*c)).collect()
}

pub fn normalize_key_part(s: &str) -> String {
    strip_punctuation_ws(s)
}

pub fn cn_number(s: &str) -> Option<u32> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if t.chars().all(|c| c.is_ascii_digit()) {
        return t.parse::<u32>().ok();
    }
    let mut total: u32 = 0;
    let mut cur: u32 = 0;
    let mut seen = false;
    let mut last_unit: Option<u32> = None;
    for ch in t.chars() {
        let digit = match ch {
            '零' | '〇' => Some(0),
            '一' => Some(1),
            '二' | '两' => Some(2),
            '三' => Some(3),
            '四' => Some(4),
            '五' => Some(5),
            '六' => Some(6),
            '七' => Some(7),
            '八' => Some(8),
            '九' => Some(9),
            _ => None,
        };
        if let Some(d) = digit {
            cur = d;
            seen = true;
            continue;
        }
        let unit = match ch {
            '十' => Some(10u32),
            '百' => Some(100u32),
            '千' => Some(1000u32),
            _ => None,
        };
        let Some(u) = unit else {
            return None;
        };
        if let Some(prev) = last_unit {
            if u >= prev {
                return None;
            }
        }
        if !seen && u == 10 {
            cur = 1;
        }
        total = total.checked_add(cur.checked_mul(u)?)?;
        cur = 0;
        seen = false;
        last_unit = Some(u);
    }
    if seen {
        total = total.checked_add(cur)?;
    }
    Some(total)
}

pub fn article_number(article: &str) -> Option<u32> {
    let t = article.trim();
    let rest = t.strip_prefix('第')?.strip_suffix('条')?;
    if rest.is_empty() {
        return None;
    }
    cn_number(rest)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub polarity: Deontic,
    pub rest_key: String,
    pub sentence: String,
}

pub const DEONTIC_TOKENS: [(&str, Deontic); 12] = [
    ("不得", Deontic::Forbidden),
    ("禁止", Deontic::Forbidden),
    ("严禁", Deontic::Forbidden),
    ("应当", Deontic::Required),
    ("必须", Deontic::Required),
    ("可以", Deontic::Permitted),
    ("有权", Deontic::Permitted),
    ("无需", Deontic::Exempt),
    ("无须", Deontic::Exempt),
    ("不需", Deontic::Exempt),
    ("不必", Deontic::Exempt),
    ("无权", Deontic::Forbidden),
];

#[derive(Clone, Copy, Debug)]
pub struct DeonticMatch {
    pub start: usize,
    pub end: usize,
    pub polarity: Deontic,
    pub token_index: usize,
    pub negated: bool,
}

/// Scan deontic markers while avoiding substring false positives:
/// `所有权`/`享有权`/`有权利`/`有权机关` are not modal 有权, and
/// `不应当`/`不可以` are negated (forbidden) rather than required/permitted.
fn deontic_matches(s: &str) -> Vec<DeonticMatch> {
    let mut raw: Vec<(usize, usize, Deontic, usize, bool)> = Vec::new();
    for (idx, (tok, pol)) in DEONTIC_TOKENS.iter().enumerate() {
        for (pos, _) in s.match_indices(tok) {
            match *tok {
                "应当" | "必须" => {
                    if s[..pos].ends_with('不') {
                        raw.push((
                            pos - '不'.len_utf8(),
                            pos + tok.len(),
                            Deontic::Forbidden,
                            idx,
                            true,
                        ));
                    } else {
                        raw.push((pos, pos + tok.len(), *pol, idx, false));
                    }
                }
                "可以" => {
                    if s[..pos].ends_with('不') {
                        raw.push((
                            pos - '不'.len_utf8(),
                            pos + tok.len(),
                            Deontic::Forbidden,
                            idx,
                            true,
                        ));
                    } else {
                        raw.push((pos, pos + tok.len(), *pol, idx, false));
                    }
                }
                "有权" => {
                    let before = s[..pos].chars().next_back();
                    let after = &s[pos + tok.len()..];
                    if matches!(before, Some('所') | Some('享'))
                        || after.starts_with('利')
                        || after.starts_with("机关")
                    {
                        continue;
                    }
                    raw.push((pos, pos + tok.len(), *pol, idx, false));
                }
                "无权" => {
                    // 无权占有/无权处分 are forbidden modality
                    raw.push((pos, pos + tok.len(), *pol, idx, false));
                }
                "不得" => {
                    if s[pos + tok.len()..].starts_with('不') {
                        raw.push((
                            pos,
                            pos + tok.len() + '不'.len_utf8(),
                            Deontic::Required,
                            idx,
                            true,
                        ));
                    } else {
                        raw.push((pos, pos + tok.len(), *pol, idx, false));
                    }
                }
                _ => raw.push((pos, pos + tok.len(), *pol, idx, false)),
            }
        }
    }
    raw.sort_by(|a, b| a.0.cmp(&b.0).then((b.1 - b.0).cmp(&(a.1 - a.0))));
    let mut out: Vec<DeonticMatch> = Vec::new();
    let mut last_end = 0usize;
    for (start, end, polarity, token_index, negated) in raw {
        if start < last_end {
            continue;
        }
        out.push(DeonticMatch {
            start,
            end,
            polarity,
            token_index,
            negated,
        });
        last_end = end;
    }
    out
}

pub fn first_deontic_match(s: &str) -> Option<DeonticMatch> {
    deontic_matches(s).into_iter().next()
}

pub fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if matches!(ch, '。' | '；' | ';' | '！' | '？' | '\n') {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn extract_clauses(text: &str) -> Vec<Clause> {
    let mut out = Vec::new();
    for raw in split_sentences(text) {
        let s = raw.trim();
        if s.chars().count() < 8 {
            continue;
        }
        let ms = deontic_matches(s);
        let mut kinds: Vec<(usize, bool)> = Vec::new();
        for m in &ms {
            let kind = (m.token_index, m.negated);
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        if kinds.len() != 1 {
            continue;
        }
        let m = &ms[0];
        let without = format!("{}{}", &s[..m.start], &s[m.end..]);
        let rest_key = strip_punctuation_ws(&without);
        if rest_key.chars().count() < 6 {
            continue;
        }
        out.push(Clause {
            polarity: m.polarity,
            rest_key,
            sentence: s.to_string(),
        });
    }
    out
}

/// Remove every deontic marker, used when building a formal norm remainder key.
pub fn remove_all_deontic_tokens(s: &str) -> String {
    remove_markers(s, false)
}

/// For an enumerated object list, remove modal operators from the frame lead-in and restated
/// residual item, but preserve capacity phrases such as 有权处分 inside property descriptions.
pub fn remove_frame_operator_tokens(s: &str) -> String {
    remove_markers(s, true)
}

fn remove_markers(s: &str, keep_capacity: bool) -> String {
    let ms = deontic_matches(s);
    if ms.is_empty() {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut last = 0usize;
    for m in &ms {
        if keep_capacity && m.token_index == 6 && !m.negated {
            continue;
        }
        out.push_str(&s[last..m.start]);
        last = m.end;
    }
    out.push_str(&s[last..]);
    out
}

/// Distinct deontic polarities present in a string, in canonical polarity order.
pub fn present_polarities(s: &str) -> Vec<Deontic> {
    let ms = deontic_matches(s);
    let mut out = Vec::new();
    for pol in Deontic::ALL {
        if ms.iter().any(|m| m.polarity == pol) {
            out.push(pol);
        }
    }
    out
}

/// Drop a leading article label such as 第三十四条 (and following whitespace);
/// article numbers are citation metadata, not part of a norm's substantive key.
pub fn strip_article_prefix(s: &str) -> String {
    let t = s.trim_start();
    let chars: Vec<char> = t.chars().collect();
    if chars.first() != Some(&'第') {
        return t.to_string();
    }
    let mut i = 1usize;
    while i < chars.len() && is_numeral_char(chars[i]) {
        i += 1;
    }
    if i == 1 || i >= chars.len() || chars[i] != '条' {
        return t.to_string();
    }
    let mut j = i + 1;
    while j < chars.len() && chars[j].is_whitespace() {
        j += 1;
    }
    chars[j..].iter().collect::<String>()
}

pub fn has_strong_case_cue(sentence: &str) -> bool {
    let t = sentence.trim_start();
    if t.contains("为由") || t.contains("有下列情形") {
        return true;
    }
    ["如果", "若", "凡", "对于", "因"]
        .iter()
        .any(|cue| t.starts_with(cue))
}

pub fn is_deictic_start(sentence: &str) -> bool {
    let t = sentence.trim_start();
    [
        "作出的",
        "该",
        "其",
        "前款",
        "上述",
        "本条",
        "其他",
        "据此",
        "因此",
        "此",
    ]
    .iter()
    .any(|cue| t.starts_with(cue))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumerationFrame {
    pub lead_in: String,
    pub items: Vec<String>,
    pub full_text: String,
    pub deontic: Option<Deontic>,
    pub full_key: String,
}

fn list_markers(chars: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '(' || chars[i] == '（' {
            let start = i;
            let mut j = i + 1;
            let mut digits = 0usize;
            while j < chars.len() && is_numeral_char(chars[j]) {
                digits += 1;
                j += 1;
            }
            if digits > 0 && j < chars.len() && (chars[j] == ')' || chars[j] == '）') {
                let at_boundary = chars[..start]
                    .iter()
                    .rev()
                    .find(|c| !c.is_whitespace())
                    .map(|c| matches!(c, ';' | '；' | '。' | ':' | '：'))
                    .unwrap_or(true);
                if at_boundary {
                    out.push((start, j + 1));
                    i = j + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// Recognise '下列/以下...：' followed by enumerated items as one complete normative frame.
pub fn detect_enumeration_frame(text: &str) -> Option<EnumerationFrame> {
    let decoded = decode_literal_newlines(text);
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let colon = chars.iter().position(|c| *c == '：' || *c == ':')?;
    let lead_in: String = chars[..=colon].iter().collect();
    if !(lead_in.contains("下列") || lead_in.contains("以下") || lead_in.contains("如下")) {
        return None;
    }
    let rest = &chars[colon + 1..];
    let markers = list_markers(rest);
    if markers.is_empty() {
        return None;
    }
    let first_non_ws = rest.iter().position(|c| !c.is_whitespace())?;
    if markers[0].0 != first_non_ws {
        return None;
    }
    let mut items = Vec::new();
    for (idx, (start, _end)) in markers.iter().enumerate() {
        let stop = markers.get(idx + 1).map(|(s, _)| *s).unwrap_or(rest.len());
        let item: String = rest[*start..stop]
            .iter()
            .collect::<String>()
            .trim()
            .to_string();
        if !item.is_empty() {
            items.push(item);
        }
    }
    let pols = present_polarities(&lead_in);
    let deontic = if pols.len() == 1 { Some(pols[0]) } else { None };
    let without_article = strip_article_prefix(trimmed);
    let full_key = strip_punctuation_ws(&remove_frame_operator_tokens(&without_article));
    Some(EnumerationFrame {
        lead_in: lead_in.trim().to_string(),
        items,
        full_text: trimmed.to_string(),
        deontic,
        full_key,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffContext {
    pub first_diff_char: usize,
    pub full_chars: usize,
    pub split_chars: usize,
    pub full_snippet: String,
    pub split_snippet: String,
}

pub fn first_diff_context(full: &str, split: &str, radius: usize) -> DiffContext {
    let a: Vec<char> = full.chars().collect();
    let b: Vec<char> = split.chars().collect();
    let mut i = 0usize;
    let min_len = a.len().min(b.len());
    while i < min_len && a[i] == b[i] {
        i += 1;
    }
    let start = i.saturating_sub(radius);
    let a_end = (i + radius).min(a.len());
    let b_end = (i + radius).min(b.len());
    let full_snippet: String = a[start..a_end.min(a.len()).max(start)].iter().collect();
    let split_snippet: String = b[start..b_end.max(start)].iter().collect();
    DiffContext {
        first_diff_char: i,
        full_chars: a.len(),
        split_chars: b.len(),
        full_snippet,
        split_snippet,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_newline_and_headings() {
        assert_eq!(decode_literal_newlines("a\\nb"), "a\nb");
        assert!(is_structural_heading("第一章 总则"));
        assert!(is_structural_heading("第六章执法监督"));
        assert!(is_structural_heading("  第二节　机构 "));
        assert!(!is_structural_heading("第一条 为了规范"));
        assert!(!is_structural_heading(
            "第六章IIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIII"
        ));
        let raw = "序  言\\n第一章 总则\\n第一条 正文还\\n在继续";
        assert_eq!(clean_text(raw), "序  言\n第一条 正文还\n在继续");
    }

    #[test]
    fn punctuation_normalization() {
        assert_eq!(
            strip_punctuation_ws("作出的再审判决、裁定，当事人可以上诉。"),
            "作出的再审判决裁定当事人可以上诉"
        );
        assert_eq!(normalize_key_part(" A ，B。C "), "ABC");
    }

    #[test]
    fn chinese_numbers() {
        assert_eq!(cn_number("十"), Some(10));
        assert_eq!(cn_number("十一"), Some(11));
        assert_eq!(article_number("第十条"), Some(10));
        assert_eq!(article_number("第一百零二条"), Some(102));
        assert_eq!(article_number("第一千零一条"), Some(1001));
        assert_eq!(article_number("第023条"), Some(23));
        assert_eq!(article_number("第一条 "), Some(1));
        assert_eq!(article_number("附件"), None);
        assert_eq!(cn_number("十百"), None);
    }

    #[test]
    fn clauses_basic_and_tricky() {
        let text = "作出的再审判决、裁定，当事人可以上诉。作出的再审判决、裁定，当事人不得上诉。";
        let clauses = extract_clauses(text);
        assert_eq!(clauses.len(), 2);
        assert_eq!(clauses[0].polarity, Deontic::Permitted);
        assert_eq!(clauses[1].polarity, Deontic::Forbidden);
        assert_eq!(clauses[0].rest_key, clauses[1].rest_key);
        assert_eq!(clauses[0].rest_key, "作出的再审判决裁定当事人上诉");
        assert!(extract_clauses("当事人应当并且可以申请。").is_empty());
        assert!(extract_clauses("应当可以。").is_empty());
        assert!(extract_clauses("当事人应当遵守。").is_empty());
        assert!(conflict_kind(Deontic::Permitted, Deontic::Forbidden).is_some());
        assert!(conflict_kind(Deontic::Required, Deontic::Permitted).is_none());
    }

    #[test]
    fn contextual_frame_helpers() {
        assert_eq!(
            strip_article_prefix("第三十四条 下列财产可以抵押"),
            "下列财产可以抵押"
        );
        assert_eq!(strip_article_prefix("第四百二十六条 对下列"), "对下列");
        assert_eq!(
            remove_all_deontic_tokens("当事人不得并且可以申请"),
            "当事人并且申请"
        );
        assert_eq!(
            present_polarities("当事人应当受理且不得上诉"),
            vec![Deontic::Required, Deontic::Forbidden]
        );
        assert!(has_strong_case_cue(
            "当事人以不应按小额诉讼案件审理为由申请再审的"
        ));
        assert!(!has_strong_case_cue("申请再审事由成立的"));
        assert!(is_deictic_start("作出的再审判决、裁定"));
        let raw = r"第三十四条 下列财产可以抵押:\n(一)房屋;\n(二)机器。";
        let frame = detect_enumeration_frame(raw).unwrap();
        assert_eq!(frame.deontic, Some(Deontic::Permitted));
        assert_eq!(frame.items.len(), 2);
        assert!(frame.lead_in.contains("下列财产可以抵押"));
        assert_eq!(frame.full_key, "下列财产抵押一房屋二机器");
        assert!(detect_enumeration_frame("第一条 当事人可以申请。").is_none());
    }

    #[test]
    fn diff_context() {
        let d = first_diff_context("abcdef", "abXdef", 2);
        assert_eq!(d.first_diff_char, 2);
        assert_eq!(d.full_snippet, "abcd");
        assert_eq!(d.split_snippet, "abXd");
        let d2 = first_diff_context("abc", "abcdef", 2);
        assert_eq!(d2.first_diff_char, 3);
        assert_eq!(d2.full_snippet, "bc");
        assert_eq!(d2.split_snippet, "bcde");
    }

    #[test]
    fn deontic_scanner_avoids_substring_false_positives() {
        // 所有权 / 享有权 / 有权机关 are not modal 有权
        assert!(present_polarities("国家保护公民的财产所有权").is_empty());
        assert!(present_polarities("权利人依法享有权利").is_empty());
        assert!(present_polarities("由有权机关依法处理").is_empty());
        // negated forms map to forbidden, not required/permitted
        assert_eq!(
            present_polarities("不应当作出该决定"),
            vec![Deontic::Forbidden]
        );
        assert_eq!(present_polarities("不可以转委托"), vec![Deontic::Forbidden]);
        assert_eq!(
            present_polarities("任何组织无权处分"),
            vec![Deontic::Forbidden]
        );
        // genuine modal tokens still work
        assert_eq!(
            present_polarities("当事人可以申请"),
            vec![Deontic::Permitted]
        );
        assert_eq!(
            remove_all_deontic_tokens("国家保护公民的财产所有权"),
            "国家保护公民的财产所有权"
        );
    }
}
