//! `lawslean lawcore audit` — L6 `AuditResult` entry point.
//!
//! Reads a LawCore JSON and a CalibrationEvidence JSON, runs the L4 audits
//! (D1–D5) and the L6 kernel sign-off, and emits a machine-readable
//! AuditResult JSON.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::audit_result::{audit_core, kernel_sign_off, AuditResult, CalibrationEvidence};
use crate::lawcore::LawCore;

pub struct LawCoreAuditOptions {
    pub core: PathBuf,
    pub calibration: PathBuf,
    pub json_out: Option<PathBuf>,
    pub pending_d5: Vec<String>,
}

fn load_json<T: serde::de::DeserializeOwned>(path: &Path, what: &str) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("cannot read {what} {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("invalid {what} JSON {}: {e}", path.display()))
}

pub fn run_lawcore_audit(opts: &LawCoreAuditOptions) -> i32 {
    let core: LawCore = match load_json(&opts.core, "LawCore") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_LAWCORE {e}");
            return 2;
        }
    };
    let evidence: CalibrationEvidence = match load_json(&opts.calibration, "CalibrationEvidence") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_CALIBRATION {e}");
            return 2;
        }
    };

    let result = audit_core(&core, &evidence, &opts.pending_d5);
    let sign_off = kernel_sign_off(&result);

    let doc = json!({
        "auditResult": result,
        "kernelSignOff": match &sign_off {
            Ok(()) => json!({"accepted": true}),
            Err(e) => json!({"accepted": false, "error": e}),
        },
    });

    if let Some(out) = &opts.json_out {
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = fs::create_dir_all(parent) {
                    eprintln!("E_IO cannot create {}: {e}", parent.display());
                    return 2;
                }
            }
        }
        let text = match serde_json::to_string_pretty(&doc) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("E_IO cannot serialize audit result: {e}");
                return 2;
            }
        };
        if let Err(e) = fs::write(out, text) {
            eprintln!("E_IO cannot write {}: {e}", out.display());
            return 2;
        }
    }

    println!(
        "lawcore_audit: status={} {}",
        result.label(),
        result_summary(&result)
    );
    if let Err(e) = &sign_off {
        eprintln!("E_KERNEL_SIGNOFF {e}");
        return 2;
    }
    result.exit_code()
}

fn result_summary(result: &AuditResult) -> String {
    match result {
        AuditResult::Rigorous {
            interpretations,
            proof_term,
            ..
        } => format!("interpretations={interpretations} proof_term={proof_term:?}"),
        AuditResult::Defective { defects } => {
            let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
            for d in defects {
                *counts.entry(d.kind.code()).or_insert(0) += 1;
            }
            let parts: Vec<String> = counts.iter().map(|(k, v)| format!("{k}={v}")).collect();
            format!("defects={} [{}]", defects.len(), parts.join(","))
        }
        AuditResult::Rejected { malformed } => format!("malformed={malformed:?}"),
    }
}
