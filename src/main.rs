use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use lawslean::corpus::{run_corpus_parse, CorpusOptions};
use lawslean::lawcore_cli::{run_lawcore_audit, LawCoreAuditOptions};
use lawslean::phase_cli::{run_calibrate, run_diff, run_dsl, run_import, run_roundtrip};
use lawslean::{run_verify, VerifyOptions};

fn usage() -> &'static str {
    "LawsLean 1.1.0 - formalization-first legal corpus rigor and norm-conflict verifier\n\nUSAGE:\n  lawslean verify [OPTIONS]\n  lawslean kernel parse [OPTIONS]\n  lawslean lawcore audit --core <lawcore.json> --calibration <calibration.json> [OPTIONS]\n  lawslean lex check <spec.lex> [--json-out <result.json>]\n  lawslean --help | --version\n\nVERIFY OPTIONS:\n  --input <dir>           Directory containing the six category ZIP archives (default: .)\n  --out <dir>             Output directory for report.json/report.md/findings.csv/candidates.csv/suppressed_candidates.csv (default: reports)\n  --seven-zip <path>      Preferred archive tool (7z/7zz/bsdtar; or set LAWSLEAN_7Z)\n  --work-dir <dir>        Directory for temporary extraction (default: work/extracted)\n  --keep-work             Keep extracted temporary directories\n  --rules <file>          Optional formal rule pack JSON for verified conflict checking\n  --lex <spec.lex>        Optional LexLean formal specification; kernel-checked conflicts join the verified axis\n  --fail-on candidates    Exit 1 when candidate conflicts exist even without hard errors\n\nKERNEL PARSE OPTIONS:\n  --input <dir>           Directory containing the six category ZIP archives (default: .)\n  --seven-zip <path>      Preferred archive tool (7z/7zz/bsdtar; or set LAWSLEAN_7Z)\n  --work-dir <dir>        Directory for temporary extraction (default: work/corpus)\n  --keep-work             Keep extracted temporary directories\n  --json-out <file>       Write full kernel parse result JSON\n  --max-samples <n>       Maximum conflict samples written to JSON (default: 200)\n\nLAWCORE AUDIT OPTIONS:\n  --core <file>           LawCore IR JSON (norms with sourceRef, priority, defeats, interpRef)\n  --calibration <file>    CalibrationEvidence JSON (interpretations, roundtrip certs, quorum)\n  --json-out <file>       Write full AuditResult JSON\n  --pending-d5 <eid>      Repeatable: mark an unconverged calibration eId as D5\n"
}

fn take_value(args: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    *i += 1;
    if *i >= args.len() {
        return Err(format!("missing value for {flag}"));
    }
    Ok(args[*i].clone())
}

fn parse_kernel_parse(args: &[String]) -> Result<CorpusOptions, String> {
    let mut opts = CorpusOptions {
        input_dir: None,
        archive_tool: None,
        work_dir: None,
        keep_work: false,
        json_out: None,
        max_samples: 200,
    };
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => opts.input_dir = Some(PathBuf::from(take_value(args, &mut i, "--input")?)),
            "--seven-zip" => opts.archive_tool = Some(take_value(args, &mut i, "--seven-zip")?),
            "--work-dir" => {
                opts.work_dir = Some(PathBuf::from(take_value(args, &mut i, "--work-dir")?))
            }
            "--keep-work" => opts.keep_work = true,
            "--json-out" => {
                opts.json_out = Some(PathBuf::from(take_value(args, &mut i, "--json-out")?))
            }
            "--max-samples" => {
                let raw = take_value(args, &mut i, "--max-samples")?;
                opts.max_samples = raw
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --max-samples value '{raw}'"))?;
            }
            other => return Err(format!("unknown kernel parse option '{other}'")),
        }
        i += 1;
    }
    Ok(opts)
}

fn parse_lawcore_audit(args: &[String]) -> Result<LawCoreAuditOptions, String> {
    let mut core: Option<PathBuf> = None;
    let mut calibration: Option<PathBuf> = None;
    let mut json_out: Option<PathBuf> = None;
    let mut pending_d5: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--core" => core = Some(PathBuf::from(take_value(args, &mut i, "--core")?)),
            "--calibration" => {
                calibration = Some(PathBuf::from(take_value(args, &mut i, "--calibration")?))
            }
            "--json-out" => json_out = Some(PathBuf::from(take_value(args, &mut i, "--json-out")?)),
            "--pending-d5" => pending_d5.push(take_value(args, &mut i, "--pending-d5")?),
            other => return Err(format!("unknown lawcore audit option '{other}'")),
        }
        i += 1;
    }
    let core = core.ok_or_else(|| "missing required --core <lawcore.json>".to_string())?;
    let calibration = calibration
        .ok_or_else(|| "missing required --calibration <calibration.json>".to_string())?;
    Ok(LawCoreAuditOptions {
        core,
        calibration,
        json_out,
        pending_d5,
    })
}

fn parse_verify(args: &[String], raw_command: String) -> Result<VerifyOptions, String> {
    let mut opts = VerifyOptions {
        raw_command,
        ..Default::default()
    };
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => opts.input_dir = PathBuf::from(take_value(args, &mut i, "--input")?),
            "--out" => opts.out_dir = PathBuf::from(take_value(args, &mut i, "--out")?),
            "--seven-zip" => opts.seven_zip = Some(take_value(args, &mut i, "--seven-zip")?),
            "--work-dir" => {
                opts.work_dir = Some(PathBuf::from(take_value(args, &mut i, "--work-dir")?))
            }
            "--keep-work" => opts.keep_work = true,
            "--rules" => opts.rules = Some(PathBuf::from(take_value(args, &mut i, "--rules")?)),
            "--lex" => opts.lex = Some(PathBuf::from(take_value(args, &mut i, "--lex")?)),
            "--fail-on" => {
                let v = take_value(args, &mut i, "--fail-on")?;
                if v != "candidates" {
                    return Err(format!(
                        "unsupported --fail-on value '{v}' (only 'candidates' is supported)"
                    ));
                }
                opts.fail_on_candidates = true;
            }
            other => return Err(format!("unknown verify option '{other}'")),
        }
        i += 1;
    }
    Ok(opts)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print!("{}", usage());
        return ExitCode::from(if args.is_empty() { 2 } else { 0 });
    }
    if args[0] == "--version" {
        println!("LawsLean {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let raw_command = format!("lawslean {}", args.join(" "));
    match args[0].as_str() {
        "verify" => match parse_verify(&args[1..], raw_command) {
            Ok(opts) => {
                let code = run_verify(&opts);
                ExitCode::from(code as u8)
            }
            Err(e) => {
                eprintln!("E_ARGS {e}\n\n{}", usage());
                ExitCode::from(2)
            }
        },
        "lex" => {
            let code = lawslean::lexlang::run_lex_cli(&args[1..]);
            ExitCode::from(code as u8)
        }
        "kernel" => {
            if args.len() < 2 || args[1] != "parse" {
                eprintln!("E_ARGS expected 'kernel parse'\n\n{}", usage());
                return ExitCode::from(2);
            }
            match parse_kernel_parse(&args[2..]) {
                Ok(opts) => match run_corpus_parse(&opts) {
                    Ok(summary) => {
                        println!("{}", summary.summary_line());
                        for b in &summary.blockers {
                            eprintln!("BLOCKER: {b}");
                        }
                        ExitCode::from(if summary.blockers.is_empty() { 0 } else { 2 })
                    }
                    Err(e) => {
                        eprintln!("E_KERNEL_PARSE {e}");
                        ExitCode::from(2)
                    }
                },
                Err(e) => {
                    eprintln!("E_ARGS {e}\n\n{}", usage());
                    ExitCode::from(2)
                }
            }
        }
        "lawcore" => {
            let sub = args.get(1).map(|s| s.as_str()).unwrap_or("");
            let rest = if args.len() > 2 {
                &args[2..]
            } else {
                &args[..0]
            };
            match sub {
                "audit" => match parse_lawcore_audit(rest) {
                    Ok(opts) => {
                        let code = run_lawcore_audit(&opts);
                        ExitCode::from(code as u8)
                    }
                    Err(e) => {
                        eprintln!("E_ARGS {e}\n\n{}", usage());
                        ExitCode::from(2)
                    }
                },
                "dsl" => ExitCode::from(run_dsl(rest) as u8),
                "calibrate" => ExitCode::from(run_calibrate(rest) as u8),
                "roundtrip" => ExitCode::from(run_roundtrip(rest) as u8),
                "import" => ExitCode::from(run_import(rest) as u8),
                "diff" => ExitCode::from(run_diff(rest) as u8),
                other => {
                    eprintln!(
                        "E_ARGS unknown lawcore subcommand '{other}' (expected audit|dsl|calibrate|roundtrip|import|diff)\n\n{}",
                        usage()
                    );
                    ExitCode::from(2)
                }
            }
        }
        other => {
            eprintln!("E_ARGS unknown command '{other}'\n\n{}", usage());
            ExitCode::from(2)
        }
    }
}
