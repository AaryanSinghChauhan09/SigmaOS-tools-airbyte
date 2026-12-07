//! SigmaOS-tools-airbyte — ELT connector CLI.
//!
//! Reads a schema JSON (`{"stream": "...", "fields": [{"name", "type", "required"}]}`)
//! and CSV / JSONL / JSON-array input, runs extract → transform → load, and
//! emits validated records as JSONL plus a sync report.

use std::io::Write;
use std::process::ExitCode;
use SigmaOS_tools_airbyte::io::{parse_csv, parse_json_array, parse_jsonl, records_to_jsonl};
use SigmaOS_tools_airbyte::{AirbyteConnector, Record, SchemaField, SyncReport};

fn usage() -> ! {
    eprintln!(
        "usage: sigmaos-tools-airbyte sync --schema FILE --input FILE [--out FILE] | validate --schema FILE --input FILE | schema FILE"
    );
    std::process::exit(2);
}

fn load_schema(path: &str) -> Result<AirbyteConnector, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

fn load_input(path: &str) -> Result<Vec<std::collections::HashMap<String, String>>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    if path.ends_with(".csv") {
        parse_csv(&text).map_err(|e| e.to_string())
    } else if path.ends_with(".jsonl") || path.ends_with(".ndjson") {
        parse_jsonl(&text)
    } else {
        // Try JSON array first, then JSONL.
        match parse_json_array(&text) {
            Ok(v) => Ok(v),
            Err(_) => parse_jsonl(&text),
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let cmd = args[0].as_str();
    let mut schema_path = None;
    let mut input_path = None;
    let mut out_path = None;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--schema" if i + 1 < args.len() => {
                schema_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--input" if i + 1 < args.len() => {
                input_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_path = Some(args[i + 1].clone());
                i += 2;
            }
            a if !a.starts_with('-') => {
                positional.push(a.to_string());
                i += 1;
            }
            _ => usage(),
        }
    }

    match cmd {
        "schema" => {
            // Emit a starter schema for the named stream.
            let stream = positional.first().map(String::as_str).unwrap_or("stream");
            let schema = AirbyteConnector::new(
                stream,
                vec![SchemaField {
                    name: "id".into(),
                    field_type: SigmaOS_tools_airbyte::FieldType::Integer,
                    required: true,
                }],
            );
            match serde_json::to_string_pretty(&schema) {
                Ok(j) => println!("{j}"),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        "validate" | "sync" => {
            let (Some(sp), Some(ip)) = (schema_path, input_path) else {
                usage();
            };
            let connector = match load_schema(&sp) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let raw = match load_input(&ip) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let mut sink: Vec<Record> = Vec::new();
            let report: SyncReport = connector.sync(raw, &mut sink);
            eprintln!(
                "extracted={} transformed={} loaded={} errors={}",
                report.records_extracted,
                report.records_transformed,
                report.records_loaded,
                report.validation_errors
            );
            let jsonl = records_to_jsonl(&sink);
            if cmd == "sync" {
                if let Some(out) = out_path {
                    if let Err(e) = std::fs::write(&out, &jsonl) {
                        eprintln!("error writing {out}: {e}");
                        return ExitCode::FAILURE;
                    }
                } else {
                    print!("{jsonl}");
                    let _ = std::io::stdout().flush();
                }
            }
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}
