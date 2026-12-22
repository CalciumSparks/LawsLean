//! RoadMap P5: authoritative encoding source adapter (Akoma Ntoso-lite XML → LawCore).
//!
//! `import_xml` / `import_file` scan a small, hand-written XML subset:
//! elements with attributes, simple text content, comments (`<!-- ... -->`),
//! processing instructions and whitespace. Entity references are preserved
//! verbatim (no decoding), keeping the authoritative encoding byte-faithful.
//!
//! Supported shape:
//!
//! ```xml
//! <act eId="act-1" authority="国务院" version="2024-1">
//!   <article eId="art-10" effectiveFrom="2024-01-01" effectiveTo="2024-12-31">
//!     <scope>全国</scope><subject>用人单位</subject><action>提交</action>
//!     <object>年度报告</object><condition>每年三月前</condition>
//!     <deontic>required</deontic>
//!     <priorityOver>EXC_A</priorityOver><defeats>EXC_B</defeats>
//!     <interpRef>vague:及时</interpRef>
//!   </article>
//! </act>
//! ```
//!
//! `authority` and `version` are inherited from the enclosing `<act>` into
//! each norm's `SourceRef` (an explicit attribute on `<article>` overrides
//! the inherited value). `priorityOver`, `defeats` and `interpRef` accept
//! comma-separated member lists (ASCII `,` or full-width `，`) across one or
//! more elements.

use std::fs;
use std::path::Path;

use crate::lawcore::{LawCore, Norm, SourceRef};

#[derive(Debug)]
struct Element {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Element>,
    text: String,
}

#[derive(Debug)]
enum Token {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
        self_closing: bool,
    },
    End {
        name: String,
    },
    Text(String),
}

/// Parse a simplified Akoma Ntoso-lite XML encoding into a `LawCore`.
///
/// Each `<article>` becomes one `Norm` whose `id` is the article's `eId`
/// attribute. A missing/empty `eId` or a missing/empty `<deontic>` is an
/// error; the deterministic fallback name `norm-{index}` is reported in the
/// diagnostic but rejected for authoritative encodings.
pub fn import_xml(src: &str) -> Result<crate::lawcore::LawCore, String> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let tokens = tokenize(src)?;
    let roots = build_tree(tokens)?;

    let mut acts: Vec<&Element> = Vec::new();
    collect_acts(&roots, &mut acts);
    if acts.is_empty() {
        return Err("missing <act> element".to_string());
    }

    let mut norms: Vec<Norm> = Vec::new();
    let mut index: usize = 0;
    for act in acts {
        let mut articles: Vec<&Element> = Vec::new();
        collect_articles(act, &mut articles);
        for article in articles {
            norms.push(parse_article(act, article, index)?);
            index += 1;
        }
    }

    Ok(LawCore { norms })
}

/// Read an XML file from disk and import it with [`import_xml`].
pub fn import_file(path: &Path) -> Result<crate::lawcore::LawCore, String> {
    let src =
        fs::read_to_string(path).map_err(|e| format!("cannot read XML {}: {e}", path.display()))?;
    import_xml(&src)
}

/// Deterministic fallback id naming for the article at `index`. The
/// authoritative encoding path rejects missing eIds, so this name is only
/// used to make the error diagnostic explicit.
fn fallback_norm_id(index: usize) -> String {
    format!("norm-{index}")
}

fn parse_article(act: &Element, article: &Element, index: usize) -> Result<Norm, String> {
    let eid = attr(article, "eId")
        .or_else(|| attr(article, "eid"))
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            format!(
                "article at index {index}: missing required eId attribute (deterministic fallback {} rejected)",
                fallback_norm_id(index)
            )
        })?;
    let id = eid.clone();

    let version = attr(article, "version")
        .filter(|value| !value.is_empty())
        .or_else(|| attr(act, "version"))
        .unwrap_or("")
        .to_string();
    let authority = attr(article, "authority")
        .filter(|value| !value.is_empty())
        .or_else(|| attr(act, "authority"))
        .unwrap_or("")
        .to_string();
    let effective_from = attr(article, "effectiveFrom")
        .or_else(|| attr(article, "effective_from"))
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let effective_to = attr(article, "effectiveTo")
        .or_else(|| attr(article, "effective_to"))
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    let mut scope = String::new();
    let mut subject = String::new();
    let mut action = String::new();
    let mut object = String::new();
    let mut condition = String::new();
    let mut deontic: Option<String> = None;
    let mut priority_over: Vec<String> = Vec::new();
    let mut defeats: Vec<String> = Vec::new();
    let mut interp_ref: Vec<String> = Vec::new();

    for child in &article.children {
        match child.name.as_str() {
            "scope" => scope = text_content(child),
            "subject" => subject = text_content(child),
            "action" => action = text_content(child),
            "object" => object = text_content(child),
            "condition" => condition = text_content(child),
            "deontic" => {
                let value = text_content(child);
                if !value.is_empty() {
                    deontic = Some(value);
                }
            }
            "priorityOver" => priority_over.extend(parse_members(&text_content(child))),
            "defeats" => defeats.extend(parse_members(&text_content(child))),
            "interpRef" => interp_ref.extend(parse_members(&text_content(child))),
            _ => {}
        }
    }

    let deontic = deontic.ok_or_else(|| {
        format!("article '{id}' (eId={eid}) is missing required <deontic> element")
    })?;

    Ok(Norm {
        id,
        source_ref: SourceRef {
            eid,
            version,
            effective_from,
            effective_to,
            authority,
        },
        scope,
        subject,
        action,
        object,
        condition,
        deontic,
        priority_over,
        defeats,
        interp_ref,
    })
}

fn parse_members(text: &str) -> Vec<String> {
    text.split(|c| c == ',' || c == '，')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn attr<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attrs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.trim())
}

fn text_content(el: &Element) -> String {
    fn collect(el: &Element, out: &mut String) {
        out.push_str(&el.text);
        for child in &el.children {
            collect(child, out);
        }
    }
    let mut out = String::new();
    collect(el, &mut out);
    out.trim().to_string()
}

fn collect_acts<'a>(elements: &'a [Element], out: &mut Vec<&'a Element>) {
    for el in elements {
        if el.name == "act" {
            out.push(el);
        } else {
            collect_acts(&el.children, out);
        }
    }
}

fn collect_articles<'a>(el: &'a Element, out: &mut Vec<&'a Element>) {
    for child in &el.children {
        if child.name == "article" {
            out.push(child);
        } else {
            collect_articles(child, out);
        }
    }
}

fn is_name_end(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b'/' | b'>' | b'=' | b'<' | b'"' | b'\'')
}

fn tokenize(src: &str) -> Result<Vec<Token>, String> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut tokens: Vec<Token> = Vec::new();

    while i < len {
        if bytes[i] != b'<' {
            let next = match src[i..].find('<') {
                Some(rel) => i + rel,
                None => len,
            };
            tokens.push(Token::Text(src[i..next].to_string()));
            i = next;
            continue;
        }

        let rest = &src[i..];
        if rest.starts_with("<!--") {
            match rest[4..].find("-->") {
                Some(rel) => {
                    i += 4 + rel + 3;
                    continue;
                }
                None => return Err(format!("unterminated comment starting at byte {i}")),
            }
        }
        if rest.starts_with("<?") {
            match rest[2..].find("?>") {
                Some(rel) => {
                    i += 2 + rel + 2;
                    continue;
                }
                None => {
                    return Err(format!(
                        "unterminated processing instruction starting at byte {i}"
                    ))
                }
            }
        }
        if rest.starts_with("<!") {
            match rest[2..].find('>') {
                Some(rel) => {
                    i += 2 + rel + 1;
                    continue;
                }
                None => return Err(format!("unterminated declaration starting at byte {i}")),
            }
        }
        if rest.starts_with("</") {
            let (name, next) = parse_end_tag(src, i)?;
            tokens.push(Token::End { name });
            i = next;
        } else {
            let (token, next) = parse_start_tag(src, i)?;
            tokens.push(token);
            i = next;
        }
    }

    Ok(tokens)
}

fn parse_end_tag(src: &str, start: usize) -> Result<(String, usize), String> {
    let rest = &src[start + 2..];
    let rel = rest
        .find('>')
        .ok_or_else(|| format!("unterminated closing tag starting at byte {start}"))?;
    let name = rest[..rel].trim();
    if name.is_empty() {
        return Err(format!("empty closing tag name at byte {start}"));
    }
    if name.chars().any(|c| c.is_whitespace()) {
        return Err(format!("malformed closing tag at byte {start}"));
    }
    Ok((name.to_string(), start + 2 + rel + 1))
}

fn parse_start_tag(src: &str, start: usize) -> Result<(Token, usize), String> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut j = start + 1;

    let name_start = j;
    while j < len && !is_name_end(bytes[j]) {
        j += 1;
    }
    let name = &src[name_start..j];
    if name.is_empty() {
        return Err(format!(
            "malformed start tag at byte {start}: empty element name"
        ));
    }

    let mut attrs: Vec<(String, String)> = Vec::new();
    loop {
        while j < len && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= len {
            return Err(format!("unterminated start tag <{name}> at byte {start}"));
        }
        match bytes[j] {
            b'>' => {
                let token = Token::Start {
                    name: name.to_string(),
                    attrs,
                    self_closing: false,
                };
                return Ok((token, j + 1));
            }
            b'/' => {
                if j + 1 < len && bytes[j + 1] == b'>' {
                    let token = Token::Start {
                        name: name.to_string(),
                        attrs,
                        self_closing: true,
                    };
                    return Ok((token, j + 2));
                }
                return Err(format!(
                    "malformed self-closing tag <{name}> at byte {start}"
                ));
            }
            _ => {
                let attr_start = j;
                while j < len && !is_name_end(bytes[j]) {
                    j += 1;
                }
                if j == attr_start {
                    return Err(format!("malformed attribute in <{name}> at byte {start}"));
                }
                let attr_name = &src[attr_start..j];
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j >= len || bytes[j] != b'=' {
                    return Err(format!(
                        "attribute '{attr_name}' in <{name}> is missing '='"
                    ));
                }
                j += 1;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j >= len || (bytes[j] != b'"' && bytes[j] != b'\'') {
                    return Err(format!(
                        "attribute '{attr_name}' in <{name}> has an unquoted value"
                    ));
                }
                let quote = bytes[j];
                j += 1;
                let value_start = j;
                while j < len && bytes[j] != quote {
                    j += 1;
                }
                if j >= len {
                    return Err(format!(
                        "unterminated value for attribute '{attr_name}' in <{name}>"
                    ));
                }
                let value = &src[value_start..j];
                j += 1;
                attrs.push((attr_name.to_string(), value.to_string()));
            }
        }
    }
}

fn build_tree(tokens: Vec<Token>) -> Result<Vec<Element>, String> {
    let mut roots: Vec<Element> = Vec::new();
    let mut stack: Vec<Element> = Vec::new();

    for token in tokens {
        match token {
            Token::Start {
                name,
                attrs,
                self_closing,
            } => {
                let el = Element {
                    name,
                    attrs,
                    children: Vec::new(),
                    text: String::new(),
                };
                if self_closing {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(el);
                    } else {
                        roots.push(el);
                    }
                } else {
                    stack.push(el);
                }
            }
            Token::End { name } => {
                let el = stack
                    .pop()
                    .ok_or_else(|| format!("unexpected closing tag </{name}>"))?;
                if el.name != name {
                    return Err(format!(
                        "mismatched closing tag </{name}>; expected </{}>",
                        el.name
                    ));
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(el);
                } else {
                    roots.push(el);
                }
            }
            Token::Text(text) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&text);
                } else if !text.trim().is_empty() {
                    return Err(format!(
                        "unexpected text outside root element: {:?}",
                        text.trim()
                    ));
                }
            }
        }
    }

    if let Some(open) = stack.last() {
        return Err(format!("unclosed element <{}>", open.name));
    }
    Ok(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<!-- preamble -->
<act eId="act-1" authority="国务院" version="2024-1">
  <article eId="art-10" effectiveFrom="2024-01-01" effectiveTo="2024-12-31">
    <scope>全国</scope><subject>用人单位</subject><action>提交</action>
    <object>年度报告</object><condition>每年三月前</condition>
    <deontic>required</deontic>
    <priorityOver>EXC_A, EXC_C</priorityOver>
    <defeats>EXC_B</defeats>
    <interpRef>vague:及时, vague:合理</interpRef>
  </article>
  <article eId="art-11" effectiveFrom="2024-01-01">
    <scope>全省</scope><subject>企业</subject><action>披露</action>
    <object>信息</object><condition>每年</condition>
    <deontic>forbidden</deontic>
  </article>
</act>"#;

    #[test]
    fn imports_two_articles_with_inherited_metadata() {
        let core = import_xml(SAMPLE).expect("valid XML");
        assert_eq!(core.norms.len(), 2);

        let first = &core.norms[0];
        assert_eq!(first.id, "art-10");
        assert_eq!(first.source_ref.eid, "art-10");
        assert_eq!(first.source_ref.version, "2024-1");
        assert_eq!(first.source_ref.authority, "国务院");
        assert_eq!(
            first.source_ref.effective_from.as_deref(),
            Some("2024-01-01")
        );
        assert_eq!(first.source_ref.effective_to.as_deref(), Some("2024-12-31"));
        assert_eq!(first.scope, "全国");
        assert_eq!(first.subject, "用人单位");
        assert_eq!(first.action, "提交");
        assert_eq!(first.object, "年度报告");
        assert_eq!(first.condition, "每年三月前");
        assert_eq!(first.deontic, "required");
        assert_eq!(first.priority_over, vec!["EXC_A", "EXC_C"]);
        assert_eq!(first.defeats, vec!["EXC_B"]);
        assert_eq!(first.interp_ref, vec!["vague:及时", "vague:合理"]);

        let second = &core.norms[1];
        assert_eq!(second.id, "art-11");
        assert_eq!(second.source_ref.eid, "art-11");
        assert_eq!(second.source_ref.version, "2024-1");
        assert_eq!(second.source_ref.authority, "国务院");
        assert_eq!(
            second.source_ref.effective_from.as_deref(),
            Some("2024-01-01")
        );
        assert_eq!(second.source_ref.effective_to, None);
        assert_eq!(second.scope, "全省");
        assert_eq!(second.deontic, "forbidden");
        assert!(second.priority_over.is_empty());
        assert!(second.defeats.is_empty());
        assert!(second.interp_ref.is_empty());
    }

    #[test]
    fn missing_deontic_is_an_error() {
        let xml = r#"<act version="v" authority="a">
  <article eId="art-1"><scope>s</scope><deontic>   </deontic></article>
</act>"#;
        let err = import_xml(xml).unwrap_err();
        assert!(err.contains("deontic"), "unexpected error: {err}");
    }

    #[test]
    fn missing_eid_is_an_error() {
        let xml = r#"<act version="v" authority="a">
  <article><scope>s</scope><deontic>required</deontic></article>
</act>"#;
        let err = import_xml(xml).unwrap_err();
        assert!(err.contains("eId"), "unexpected error: {err}");
    }

    #[test]
    fn list_fields_split_on_commas_and_repeatable_elements() {
        let xml = r#"<act version="v" authority="a">
  <article eId="n1">
    <deontic>required</deontic>
    <priorityOver> A , B,, </priorityOver>
    <priorityOver>C，D</priorityOver>
    <defeats>E, F</defeats>
    <interpRef>vague:及时, vague:合理</interpRef>
  </article>
</act>"#;
        let core = import_xml(xml).expect("valid XML");
        let norm = &core.norms[0];
        assert_eq!(norm.priority_over, vec!["A", "B", "C", "D"]);
        assert_eq!(norm.defeats, vec!["E", "F"]);
        assert_eq!(norm.interp_ref, vec!["vague:及时", "vague:合理"]);
    }

    #[test]
    fn comments_whitespace_and_raw_entities_are_handled() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<act version="v1" authority="甲">
  <!-- <article eId="ghost"><deontic>required</deontic></article> -->
  <article eId="a1">
    <scope>A&amp;B</scope>
    <deontic>permitted</deontic>
  </article>
</act>"#;
        let core = import_xml(xml).expect("valid XML");
        assert_eq!(core.norms.len(), 1);
        assert_eq!(core.norms[0].id, "a1");
        assert_eq!(core.norms[0].scope, "A&amp;B");
        assert_eq!(core.norms[0].source_ref.version, "v1");
        assert_eq!(core.norms[0].source_ref.authority, "甲");
    }

    #[test]
    fn import_file_reads_xml_from_disk() {
        let path =
            std::env::temp_dir().join(format!("lawslean_import_test_{}.xml", std::process::id()));
        fs::write(&path, SAMPLE).expect("write temp XML");
        let core = import_file(&path).expect("import temp XML");
        let _ = fs::remove_file(&path);
        assert_eq!(core.norms.len(), 2);
        assert_eq!(core.norms[0].id, "art-10");
    }

    #[test]
    fn malformed_xml_is_rejected() {
        let xml = r#"<act><article eId="a"><deontic>required</deontic></act>"#;
        let err = import_xml(xml).unwrap_err();
        assert!(
            err.contains("closing tag") || err.contains("mismatched"),
            "unexpected error: {err}"
        );
    }
}
