pub mod archive;
pub mod audit;
pub mod audit_result;
pub mod calibrate;
pub mod conflict;
pub mod corpus;
pub mod diff;
pub mod extract;
pub mod import;
pub mod jsonl;
pub mod kernel;
pub mod lawcore;
pub mod lawcore_cli;
pub mod ldsl;
pub mod lexicon;
pub mod lexlang;
pub mod model;
pub mod normalize;
pub mod phase_cli;
pub mod report;
pub mod roundtrip;
pub mod rules;
pub mod schema;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::archive::{cleanup_extracted, discover_inputs, extract_archive, locate_archive_tools};
use crate::audit::{audit_archive_files, AuditContext};
use crate::model::ToolInfo;
use crate::report::{build_report, summary_line, write_reports, ReportArgs};
use crate::rules::{evaluate_rules, load_rule_pack};

#[derive(Clone, Debug)]
pub struct VerifyOptions {
    pub input_dir: PathBuf,
    pub out_dir: PathBuf,
    pub seven_zip: Option<String>,
    pub work_dir: Option<PathBuf>,
    pub keep_work: bool,
    pub rules: Option<PathBuf>,
    pub lex: Option<PathBuf>,
    pub fail_on_candidates: bool,
    pub raw_command: String,
}

impl Default for VerifyOptions {
    fn default() -> Self {
        Self {
            input_dir: PathBuf::from("."),
            out_dir: PathBuf::from("reports"),
            seven_zip: None,
            work_dir: None,
            keep_work: false,
            rules: None,
            lex: None,
            fail_on_candidates: false,
            raw_command: String::new(),
        }
    }
}

pub fn rustc_version() -> String {
    Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| {
            let text = String::from_utf8_lossy(&output.stdout);
            let text = text.trim();
            text.strip_prefix("rustc ").unwrap_or(text).to_string()
        })
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn run_verify(opts: &VerifyOptions) -> i32 {
    let discovery = discover_inputs(&opts.input_dir);
    let mut blockers = discovery.blockers;
    let inputs_info = discovery.inputs.iter().map(|i| i.info.clone()).collect();

    let archive_tools = match locate_archive_tools(opts.seven_zip.as_deref()) {
        Ok(tools) => Some(tools),
        Err(e) => {
            blockers.push(e);
            None
        }
    };

    let rules_supplied = opts.rules.is_some() || opts.lex.is_some();
    let mut rule_conflicts = Vec::new();
    if let Some(path) = &opts.rules {
        match load_rule_pack(path).and_then(|pack| evaluate_rules(&pack)) {
            Ok(cs) => rule_conflicts = cs,
            Err(e) => blockers.push(format!("E_RULE_SCHEMA {e}")),
        }
    }
    if let Some(path) = &opts.lex {
        match lexlang::check_file(path) {
            Ok(res) => {
                if res.status == "INVALID" {
                    for d in &res.diagnostics {
                        blockers.push(format!("E_LEX [{} line {}] {}", d.stage, d.line, d.message));
                    }
                } else {
                    rule_conflicts.extend(res.to_rule_conflicts());
                }
            }
            Err(e) => blockers.push(format!("E_LEX {e}")),
        }
    }

    let work_dir = opts.work_dir.clone().unwrap_or_else(|| {
        env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("work")
            .join("extracted")
    });
    if let Err(e) = fs::create_dir_all(&work_dir) {
        blockers.push(format!(
            "E_WORK_DIR cannot create {}: {e}",
            work_dir.display()
        ));
    }

    let mut ctx = AuditContext::new();
    if let Some(tools) = &archive_tools {
        for input in &discovery.inputs {
            match extract_archive(tools, input, &work_dir, opts.keep_work) {
                Ok(extracted) => {
                    let res = audit_archive_files(
                        &input.category,
                        &input.path.display().to_string(),
                        &extracted.full_jsonl,
                        &extracted.split_jsonl,
                        &mut ctx,
                    );
                    if let Err(e) = res {
                        blockers.push(e);
                    }
                }
                Err(e) => blockers.push(e),
            }
            if !opts.keep_work {
                cleanup_extracted(&work_dir, &input.category);
            }
        }
    }

    let built = ctx.index.finish();
    let generated_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let rust_version = format!("rustc {}", rustc_version());
    let tool = ToolInfo {
        name: "LawsLean".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        rust_version,
        seven_zip: archive_tools
            .as_ref()
            .map(|tools| tools.description())
            .unwrap_or_else(|| "not found".to_string()),
        command: opts.raw_command.clone(),
        generated_at_unix,
    };
    let report = build_report(ReportArgs {
        tool,
        inputs: inputs_info,
        findings: ctx.findings,
        stats_by_archive: ctx.stats_by_archive,
        candidates: built.candidates,
        suppressed_candidates: built.suppressed_candidates,
        rule_conflicts,
        blockers,
        rules_supplied,
        fail_on_candidates: opts.fail_on_candidates,
    });
    let code = report.exit_code;
    match write_reports(&opts.out_dir, &report) {
        Ok(()) => {
            println!("{}", summary_line(&report));
            println!(
                "report.json : {}",
                opts.out_dir.join("report.json").display()
            );
            println!("report.md   : {}", opts.out_dir.join("report.md").display());
            println!(
                "findings.csv: {}",
                opts.out_dir.join("findings.csv").display()
            );
            println!(
                "candidates.csv: {}",
                opts.out_dir.join("candidates.csv").display()
            );
            println!(
                "suppressed_candidates.csv: {}",
                opts.out_dir.join("suppressed_candidates.csv").display()
            );
            if !report.blockers.is_empty() {
                for b in &report.blockers {
                    eprintln!("BLOCKER: {b}");
                }
            }
        }
        Err(e) => {
            eprintln!("E_REPORT failed to write reports: {e}");
            return 2;
        }
    }
    code
}

pub fn path_to_display(p: &Path) -> String {
    p.display().to_string()
}
