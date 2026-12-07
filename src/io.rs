//! Input/output helpers: CSV parsing and JSON Lines emission.

use std::collections::HashMap;
use std::fmt;

/// Errors parsing CSV input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CsvError {
    /// A quoted field was never closed.
    UnterminatedQuote(usize),
    /// Rows have inconsistent column counts.
    RaggedRow {
        row: usize,
        expected: usize,
        got: usize,
    },
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnterminatedQuote(r) => write!(f, "unterminated quote on row {r}"),
            Self::RaggedRow { row, expected, got } => {
                write!(f, "row {row}: expected {expected} fields, got {got}")
            }
        }
    }
}
impl std::error::Error for CsvError {}

/// Parse RFC-4180-ish CSV: header row, quoted fields with `""` escapes,
/// CRLF or LF endings. Returns rows as `HashMap<header, value>`.
pub fn parse_csv(text: &str) -> Result<Vec<HashMap<String, String>>, CsvError> {
    let rows = parse_rows(text)?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let header = &rows[0];
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate().skip(1) {
        if row.len() != header.len() {
            return Err(CsvError::RaggedRow {
                row: i + 1,
                expected: header.len(),
                got: row.len(),
            });
        }
        let map = header
            .iter()
            .cloned()
            .zip(row.iter().cloned())
            .collect::<HashMap<_, _>>();
        out.push(map);
    }
    Ok(out)
}

fn parse_rows(text: &str) -> Result<Vec<Vec<String>>, CsvError> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut row_num = 1usize;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                row.push(std::mem::take(&mut field));
            }
            '\n' if !in_quotes => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                row_num += 1;
            }
            '\r' if !in_quotes => {}
            _ => field.push(c),
        }
    }
    if in_quotes {
        return Err(CsvError::UnterminatedQuote(row_num));
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

/// Serialize records as JSON Lines (one JSON object per line).
pub fn records_to_jsonl(records: &[crate::Record]) -> String {
    let mut out = String::new();
    for r in records {
        let obj: serde_json::Map<String, serde_json::Value> = r
            .values
            .iter()
            .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
            .collect();
        if let Ok(j) = serde_json::to_string(&obj) {
            out.push_str(&j);
            out.push('\n');
        }
    }
    out
}

/// Parse a JSON array of flat string objects into raw records.
pub fn parse_jsonl(text: &str) -> Result<Vec<HashMap<String, String>>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let v: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        let obj = v
            .as_object()
            .ok_or_else(|| format!("line {}: not an object", i + 1))?;
        let mut map = HashMap::new();
        for (k, val) in obj {
            match val {
                serde_json::Value::String(s) => {
                    map.insert(k.clone(), s.clone());
                }
                serde_json::Value::Number(n) => {
                    map.insert(k.clone(), n.to_string());
                }
                serde_json::Value::Bool(b) => {
                    map.insert(k.clone(), b.to_string());
                }
                serde_json::Value::Null => {}
                other => {
                    map.insert(k.clone(), other.to_string());
                }
            };
        }
        out.push(map);
    }
    Ok(out)
}

/// Parse a JSON array `[{...}, ...]` into raw records.
pub fn parse_json_array(text: &str) -> Result<Vec<HashMap<String, String>>, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let arr = v
        .as_array()
        .ok_or_else(|| "input is not a JSON array".to_string())?;
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("item {i}: not an object"))?;
        let mut map = HashMap::new();
        for (k, val) in obj {
            match val {
                serde_json::Value::String(s) => {
                    map.insert(k.clone(), s.clone());
                }
                serde_json::Value::Number(n) => {
                    map.insert(k.clone(), n.to_string());
                }
                serde_json::Value::Bool(b) => {
                    map.insert(k.clone(), b.to_string());
                }
                serde_json::Value::Null => {}
                other => {
                    map.insert(k.clone(), other.to_string());
                }
            };
        }
        out.push(map);
    }
    Ok(out)
}
