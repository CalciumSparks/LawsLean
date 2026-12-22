//! CLI entry points for the RoadMap phases (P0–P5):
//! `lawcore dsl`, `lawcore calibrate`, `lawcore roundtrip`, `lawcore import`, `lawcore diff`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::audit_result::CalibrationEvidence;
use crate::calibrate::calibrate_source;
use crate::diff::diff_cores;
use crate::import::import_file;
use crate::lawcore::LawCore;
use crate::ldsl::compile_file;
use crate::roundtrip::close_roundtrip;

fn load_json<T: serde::de::DeserializeOwned>(path: &Path, what: &str) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("cannot read {what} {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("invalid {what} JSON {}: {e}", path.display()))
}

fn write_json<T: serde::Serialize>(
    out: Option<&Path>,
    value: &T,
    what: &str,
) -> Result<(), String> {
    let Some(out) = out else { return Ok(()) };
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| format!("serialize {what}: {e}"))?;
    fs::write(out, text).map_err(|e| format!("write {}: {e}", out.display()))
}

fn take_value(args: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    *i += 1;
    if *i >= args.len() {
        return Err(format!("missing value for {flag}"));
    }
    Ok(args[*i].clone())
}

/// `lawslean lawcore dsl <file.ldsl> [--json-out <out.json>]`
pub fn run_dsl(args: &[String]) -> i32 {
    let mut path: Option<String> = None;
    let mut json_out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json-out" => {
                json_out = Some(PathBuf::from(
                    take_value(args, &mut i, "--json-out").unwrap_or_default(),
                ))
            }
            other if other.starts_with("--") => {
                eprintln!("E_ARGS unknown dsl option '{other}'");
                return 2;
            }
            other => {
                if path.is_some() {
                    eprintln!("E_ARGS unexpected positional argument '{other}'");
                    return 2;
                }
                path = Some(other.to_string());
                i += 1;
                continue;
            }
        }
        i += 1;
    }
    let Some(path) = path else {
        eprintln!("E_ARGS usage: lawslean lawcore dsl <file.ldsl> [--json-out <out.json>]");
        return 2;
    };
    let compiled = match compile_file(Path::new(&path)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("E_LDSL {e}");
            return 2;
        }
    };
    for d in &compiled.diagnostics {
        eprintln!("[{}] line {}: {}", d.stage, d.line, d.message);
    }
    if let Err(e) = write_json(json_out.as_deref(), &compiled.core, "dsl compile") {
        eprintln!("E_IO {e}");
        return 2;
    }
    println!(
        "ldsl_compile: status={} norms={} diagnostics={}",
        if compiled.diagnostics.is_empty() {
            "ok"
        } else {
            "invalid"
        },
        compiled.core.norms.len(),
        compiled.diagnostics.len()
    );
    if compiled.diagnostics.is_empty() {
        0
    } else {
        2
    }
}

/// `lawslean lawcore calibrate <core.json> [--json-out <evidence.json>]`
pub fn run_calibrate(args: &[String]) -> i32 {
    let mut path: Option<String> = None;
    let mut json_out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json-out" => {
                json_out = Some(PathBuf::from(
                    take_value(args, &mut i, "--json-out").unwrap_or_default(),
                ))
            }
            other if other.starts_with("--") => {
                eprintln!("E_ARGS unknown calibrate option '{other}'");
                return 2;
            }
            other => {
                if path.is_some() {
                    eprintln!("E_ARGS unexpected positional argument '{other}'");
                    return 2;
                }
                path = Some(other.to_string());
                i += 1;
                continue;
            }
        }
        i += 1;
    }
    let Some(path) = path else {
        eprintln!(
            "E_ARGS usage: lawslean lawcore calibrate <core.json> [--json-out <evidence.json>]"
        );
        return 2;
    };
    let core: LawCore = match load_json(Path::new(&path), "LawCore") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_LAWCORE {e}");
            return 2;
        }
    };
    let evidence = calibrate_source(&core);
    if let Err(e) = write_json(json_out.as_deref(), &evidence, "calibration") {
        eprintln!("E_IO {e}");
        return 2;
    }
    println!(
        "calibrate: interpretations={} source_eids={}",
        evidence.interpretations.len(),
        evidence.non_vacuity_witness.len()
    );
    0
}

/// `lawslean lawcore roundtrip <core.json> --calibration <evidence.json> [--max-iters n] [--json-out]`
pub fn run_roundtrip(args: &[String]) -> i32 {
    let mut core_path: Option<String> = None;
    let mut cal_path: Option<String> = None;
    let mut max_iters: usize = crate::roundtrip::MAX_ROUNDTRIP_ITERS;
    let mut json_out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].clone();
        match arg.as_str() {
            "--calibration" => {
                cal_path = Some(take_value(args, &mut i, "--calibration").unwrap_or_default())
            }
            "--max-iters" => {
                let raw = take_value(args, &mut i, "--max-iters").unwrap_or_default();
                max_iters = match raw.parse::<usize>() {
                    Ok(v) => v,
                    Err(_) => {
                        eprintln!("E_ARGS invalid --max-iters value '{raw}'");
                        return 2;
                    }
                }
            }
            "--json-out" => {
                json_out = Some(PathBuf::from(
                    take_value(args, &mut i, "--json-out").unwrap_or_default(),
                ))
            }
            other if other.starts_with("--") => {
                eprintln!("E_ARGS unknown roundtrip option '{other}'");
                return 2;
            }
            _ => {
                if core_path.is_some() {
                    eprintln!("E_ARGS unexpected positional argument '{arg}'");
                    return 2;
                }
                core_path = Some(arg);
            }
        }
        i += 1;
    }
    let (Some(core_path), Some(cal_path)) = (core_path, cal_path) else {
        eprintln!("E_ARGS usage: lawslean lawcore roundtrip <core.json> --calibration <evidence.json> [--max-iters n] [--json-out <out.json>]");
        return 2;
    };
    let core: LawCore = match load_json(Path::new(&core_path), "LawCore") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_LAWCORE {e}");
            return 2;
        }
    };
    let evidence: CalibrationEvidence = match load_json(Path::new(&cal_path), "CalibrationEvidence")
    {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_CALIBRATION {e}");
            return 2;
        }
    };
    let (closed, defects) = close_roundtrip(&core, &evidence, max_iters);
    let doc = json!({
        "evidence": closed,
        "defects": defects,
    });
    if let Err(e) = write_json(json_out.as_deref(), &doc, "roundtrip") {
        eprintln!("E_IO {e}");
        return 2;
    }
    for d in &defects {
        eprintln!(
            "DEFECT {} [{}]: {}",
            d.kind.code(),
            d.eids.join(","),
            d.message
        );
    }
    println!(
        "roundtrip: certified={} defects={}",
        closed.certified_interp_keys().len(),
        defects.len()
    );
    if defects.is_empty() {
        0
    } else {
        1
    }
}

/// `lawslean lawcore import <act.xml> [--json-out <core.json>]`
pub fn run_import(args: &[String]) -> i32 {
    let mut path: Option<String> = None;
    let mut json_out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json-out" => {
                json_out = Some(PathBuf::from(
                    take_value(args, &mut i, "--json-out").unwrap_or_default(),
                ))
            }
            other if other.starts_with("--") => {
                eprintln!("E_ARGS unknown import option '{other}'");
                return 2;
            }
            other => {
                if path.is_some() {
                    eprintln!("E_ARGS unexpected positional argument '{other}'");
                    return 2;
                }
                path = Some(other.to_string());
                i += 1;
                continue;
            }
        }
        i += 1;
    }
    let Some(path) = path else {
        eprintln!("E_ARGS usage: lawslean lawcore import <act.xml> [--json-out <core.json>]");
        return 2;
    };
    let core = match import_file(Path::new(&path)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("E_IMPORT {e}");
            return 2;
        }
    };
    if let Err(e) = write_json(json_out.as_deref(), &core, "import") {
        eprintln!("E_IO {e}");
        return 2;
    }
    println!("import: norms={}", core.norms.len());
    0
}

/// `lawslean lawcore diff <old.json> <new.json> [--json-out <changes.json>]`
pub fn run_diff(args: &[String]) -> i32 {
    let mut paths: Vec<String> = Vec::new();
    let mut json_out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json-out" => {
                json_out = Some(PathBuf::from(
                    take_value(args, &mut i, "--json-out").unwrap_or_default(),
                ))
            }
            other if other.starts_with("--") => {
                eprintln!("E_ARGS unknown diff option '{other}'");
                return 2;
            }
            other => {
                paths.push(other.to_string());
                i += 1;
                continue;
            }
        }
        i += 1;
    }
    if paths.len() != 2 {
        eprintln!(
            "E_ARGS usage: lawslean lawcore diff <old.json> <new.json> [--json-out <changes.json>]"
        );
        return 2;
    }
    let old: LawCore = match load_json(Path::new(&paths[0]), "old LawCore") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_LAWCORE {e}");
            return 2;
        }
    };
    let new: LawCore = match load_json(Path::new(&paths[1]), "new LawCore") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_LAWCORE {e}");
            return 2;
        }
    };
    let changes = diff_cores(&old, &new);
    if let Err(e) = write_json(json_out.as_deref(), &changes, "diff") {
        eprintln!("E_IO {e}");
        return 2;
    }
    println!("diff: changes={}", changes.len());
    if changes.is_empty() {
        0
    } else {
        1
    }
}
