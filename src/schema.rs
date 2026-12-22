use serde_json::{Map, Value};

use crate::model::{FullRecord, Meta, SplitRecord};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseFailure {
    pub code: &'static str,
    pub message: String,
}

impl ParseFailure {
    fn json(message: impl Into<String>) -> Self {
        Self {
            code: "E_JSON",
            message: message.into(),
        }
    }
    fn schema(message: impl Into<String>) -> Self {
        Self {
            code: "E_SCHEMA",
            message: message.into(),
        }
    }
}

fn parse_object(line: &str) -> Result<Map<String, Value>, ParseFailure> {
    let value: Value =
        serde_json::from_str(line).map_err(|e| ParseFailure::json(format!("invalid JSON: {e}")))?;
    match value {
        Value::Object(map) => Ok(map),
        other => Err(ParseFailure::schema(format!(
            "JSON line is not an object (got {})",
            json_kind(&other)
        ))),
    }
}

fn json_kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn req_str(map: &Map<String, Value>, key: &str) -> Result<String, ParseFailure> {
    match map.get(key) {
        None => Err(ParseFailure::schema(format!("missing field '{key}'"))),
        Some(Value::String(s)) => Ok(s.clone()),
        Some(v) => Err(ParseFailure::schema(format!(
            "field '{key}' must be string, got {}",
            json_kind(v)
        ))),
    }
}

fn req_bool(map: &Map<String, Value>, key: &str) -> Result<bool, ParseFailure> {
    match map.get(key) {
        None => Err(ParseFailure::schema(format!("missing field '{key}'"))),
        Some(Value::Bool(b)) => Ok(*b),
        Some(v) => Err(ParseFailure::schema(format!(
            "field '{key}' must be bool, got {}",
            json_kind(v)
        ))),
    }
}

fn require_nonempty(value: &str, key: &str) -> Result<(), ParseFailure> {
    if value.trim().is_empty() {
        Err(ParseFailure::schema(format!(
            "required field '{key}' is empty"
        )))
    } else {
        Ok(())
    }
}

fn parse_meta(map: &Map<String, Value>) -> Result<Meta, ParseFailure> {
    let meta = Meta {
        change_history: req_str(map, "changeHistory")?,
        title: req_str(map, "title")?,
        create_time: req_str(map, "createTime")?,
        office: req_str(map, "office")?,
        publish_time: req_str(map, "publishTime")?,
        law_code: req_str(map, "lawCode")?,
        establish_time: req_str(map, "establishTime")?,
        is_deleted: req_bool(map, "isDeleted")?,
        action_time: req_str(map, "actionTime")?,
        expiry_time: req_str(map, "expiryTime")?,
        status: req_str(map, "status")?,
        modified_time: req_str(map, "modifiedTime")?,
        hierarchy: req_str(map, "hierarchy")?,
        location: req_str(map, "location")?,
    };
    require_nonempty(&meta.law_code, "lawCode")?;
    require_nonempty(&meta.title, "title")?;
    require_nonempty(&meta.status, "status")?;
    Ok(meta)
}

pub fn parse_full_line(line: &str) -> Result<FullRecord, ParseFailure> {
    let map = parse_object(line)?;
    let meta = parse_meta(&map)?;
    let text = req_str(&map, "text")?;
    require_nonempty(&text, "text")?;
    Ok(FullRecord { meta, text })
}

pub fn parse_split_line(line: &str) -> Result<SplitRecord, ParseFailure> {
    let map = parse_object(line)?;
    let meta = parse_meta(&map)?;
    let chapter = req_str(&map, "chapter")?;
    let section = req_str(&map, "section")?;
    let article = req_str(&map, "article")?;
    let paragraph = req_str(&map, "paragraph")?;
    let text = req_str(&map, "text")?;
    let in_document_id = req_str(&map, "inDocumentID")?;
    require_nonempty(&text, "text")?;
    require_nonempty(&in_document_id, "inDocumentID")?;
    Ok(SplitRecord {
        meta,
        chapter,
        section,
        article,
        paragraph,
        text,
        in_document_id,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParsedDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateCheck {
    pub parsed: ParsedDate,
    pub zero_padded: bool,
    pub has_time: bool,
}

fn leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn parse_component(s: &str, min_len: usize, max_len: usize) -> Option<u32> {
    if s.len() < min_len || s.len() > max_len || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok()
}

/// Returns Ok(None) for an empty optional field, Ok(Some(check)) for valid dates
/// (including non-zero-padded ones), Err for syntactically or calendrically invalid dates.
pub fn parse_date(s: &str) -> Result<Option<DateCheck>, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let (date_part, time_part) = match s.split_once(' ') {
        Some((d, t)) => (d, Some(t)),
        None => (s, None),
    };
    let dparts: Vec<&str> = date_part.split('-').collect();
    if dparts.len() != 3 || dparts[0].len() != 4 {
        return Err(format!("invalid date syntax: {s}"));
    }
    let year = parse_component(dparts[0], 4, 4).ok_or_else(|| format!("invalid year: {s}"))? as i32;
    let month = parse_component(dparts[1], 1, 2).ok_or_else(|| format!("invalid month: {s}"))?;
    let day = parse_component(dparts[2], 1, 2).ok_or_else(|| format!("invalid day: {s}"))?;
    if !(1..=12).contains(&month) {
        return Err(format!("month out of range: {s}"));
    }
    let dim = days_in_month(year, month);
    if day == 0 || day > dim {
        return Err(format!("day out of range: {s}"));
    }
    let mut zero_padded = date_part == format!("{year:04}-{month:02}-{day:02}");
    let (mut hour, mut minute, mut second) = (0u32, 0u32, 0u32);
    let has_time = time_part.is_some();
    if let Some(tp) = time_part {
        let tparts: Vec<&str> = tp.split(':').collect();
        if tparts.len() != 3 {
            return Err(format!("invalid time syntax: {s}"));
        }
        hour = parse_component(tparts[0], 1, 2).ok_or_else(|| format!("invalid hour: {s}"))?;
        minute = parse_component(tparts[1], 1, 2).ok_or_else(|| format!("invalid minute: {s}"))?;
        second = parse_component(tparts[2], 1, 2).ok_or_else(|| format!("invalid second: {s}"))?;
        if hour > 23 || minute > 59 || second > 59 {
            return Err(format!("time out of range: {s}"));
        }
        if tp != format!("{hour:02}:{minute:02}:{second:02}") {
            zero_padded = false;
        }
    }
    Ok(Some(DateCheck {
        parsed: ParsedDate {
            year,
            month,
            day,
            hour,
            minute,
            second,
        },
        zero_padded,
        has_time,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_full() -> Value {
        json!({
            "changeHistory": "", "title": "测试法", "createTime": "2024-1-2", "office": "测试机关",
            "publishTime": "2024-01-02 00:00:00", "lawCode": "CODE1", "establishTime": "",
            "isDeleted": false, "actionTime": "2024-02-01 00:00:00", "expiryTime": "",
            "status": "1", "modifiedTime": "", "text": "第一条 为了测试制定本法。",
            "hierarchy": "0", "location": "全国"
        })
    }

    #[test]
    fn full_record_parses() {
        let r = parse_full_line(&valid_full().to_string()).unwrap();
        assert_eq!(r.meta.law_code, "CODE1");
        assert_eq!(r.text, "第一条 为了测试制定本法。");
    }

    #[test]
    fn missing_and_wrong_type_are_schema_errors() {
        let mut v = valid_full();
        v.as_object_mut().unwrap().remove("title");
        let e = parse_full_line(&v.to_string()).unwrap_err();
        assert_eq!(e.code, "E_SCHEMA");
        assert!(e.message.contains("title"));
        let mut v = valid_full();
        v["isDeleted"] = json!("false");
        let e = parse_full_line(&v.to_string()).unwrap_err();
        assert_eq!(e.code, "E_SCHEMA");
        assert!(e.message.contains("isDeleted"));
        let mut v = valid_full();
        v["title"] = json!("   ");
        let e = parse_full_line(&v.to_string()).unwrap_err();
        assert!(e.message.contains("empty"));
    }

    #[test]
    fn bad_json_is_json_error() {
        let e = parse_full_line("{not json").unwrap_err();
        assert_eq!(e.code, "E_JSON");
    }

    #[test]
    fn split_requires_extra_fields() {
        let mut v = valid_full();
        v["chapter"] = json!("第一章 总则");
        v["section"] = json!("");
        v["article"] = json!("第一条");
        v["paragraph"] = json!("0");
        v["inDocumentID"] = json!("0");
        let r = parse_split_line(&v.to_string()).unwrap();
        assert_eq!(r.article, "第一条");
        v.as_object_mut().unwrap().remove("inDocumentID");
        assert_eq!(
            parse_split_line(&v.to_string()).unwrap_err().code,
            "E_SCHEMA"
        );
    }

    #[test]
    fn dates_flexible_and_validated() {
        assert!(parse_date("").unwrap().is_none());
        let d = parse_date("2024-1-2").unwrap().unwrap();
        assert!(!d.zero_padded);
        assert_eq!((d.parsed.year, d.parsed.month, d.parsed.day), (2024, 1, 2));
        let d = parse_date("2024-02-29 03:04:05").unwrap().unwrap();
        assert!(d.zero_padded && d.has_time);
        assert!(parse_date("2023-02-29").is_err());
        assert!(parse_date("2024-13-01").is_err());
        assert!(parse_date("2024-01-01 24:00:00").is_err());
        assert!(parse_date("2024/01/01").is_err());
    }
}
