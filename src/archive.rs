use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use crate::model::{InputInfo, STATUS_ORDER};

#[derive(Clone, Debug)]
pub struct DiscoveredInput {
    pub category: String,
    pub path: PathBuf,
    pub info: InputInfo,
}

#[derive(Clone, Debug)]
pub struct Discovery {
    pub inputs: Vec<DiscoveredInput>,
    pub blockers: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ExtractedArchive {
    pub full_jsonl: PathBuf,
    pub split_jsonl: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolKind {
    SevenZip,
    Bsdtar,
    Unzip,
    UnrarFree,
}

#[derive(Clone, Debug)]
struct Extractor {
    kind: ToolKind,
    path: String,
}

#[derive(Clone, Debug)]
pub struct ArchiveTools {
    zip: Extractor,
    rar: Extractor,
}

impl ArchiveTools {
    pub fn description(&self) -> String {
        format!(
            "{} [zip: {}; rar: {}]",
            tool_version_line(&self.zip),
            self.zip.path,
            self.rar.path
        )
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let out = hasher.finalize();
    let mut s = String::with_capacity(out.len() * 2);
    for b in out {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02X}");
    }
    Ok(s)
}

pub fn discover_inputs(input_dir: &Path) -> Discovery {
    let mut found: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut blockers = Vec::new();
    let rd = match fs::read_dir(input_dir) {
        Ok(rd) => rd,
        Err(e) => {
            blockers.push(format!(
                "E_INPUT cannot read input directory {}: {e}",
                input_dir.display()
            ));
            return Discovery {
                inputs: Vec::new(),
                blockers,
            };
        }
    };
    for entry in rd {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.to_ascii_lowercase().ends_with(".zip") {
            continue;
        }
        let Some(category) = STATUS_ORDER.iter().find(|cat| name.starts_with(**cat)) else {
            continue;
        };
        if let Some(prev) = found.insert((*category).to_string(), path.clone()) {
            blockers.push(format!(
                "E_INPUT duplicate archive for category '{category}': {} and {}",
                prev.display(),
                path.display()
            ));
        }
    }
    let mut inputs = Vec::new();
    for category in STATUS_ORDER {
        let Some(path) = found.get(category).cloned() else {
            blockers.push(format!(
                "E_INPUT missing archive for category '{category}' in {}",
                input_dir.display()
            ));
            continue;
        };
        match fs::metadata(&path) {
            Ok(meta) => {
                let sha = match sha256_file(&path) {
                    Ok(s) => s,
                    Err(e) => {
                        blockers.push(format!("E_INPUT cannot hash {}: {e}", path.display()));
                        continue;
                    }
                };
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let info = InputInfo {
                    category: category.to_string(),
                    path: path.display().to_string(),
                    bytes: meta.len(),
                    mtime_unix: mtime,
                    sha256: sha,
                };
                inputs.push(DiscoveredInput {
                    category: category.to_string(),
                    path,
                    info,
                });
            }
            Err(e) => blockers.push(format!("E_INPUT cannot stat {}: {e}", path.display())),
        }
    }
    Discovery { inputs, blockers }
}

fn tool_candidates(names: &[&str]) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            for name in names {
                candidates.push(dir.join(name));
            }
        }
    }
    #[cfg(not(windows))]
    for dir in ["/usr/bin", "/usr/local/bin", "/usr/sbin", "/usr/local/sbin"] {
        for name in names {
            candidates.push(PathBuf::from(dir).join(name));
        }
    }
    #[cfg(windows)]
    for fixed in [
        r"D:\Program Files\7-Zip\7z.exe",
        r"C:\Program Files\7-Zip\7z.exe",
        r"C:\Program Files (x86)\7-Zip\7z.exe",
        r"D:\Program Files (x86)\7-Zip\7z.exe",
    ] {
        candidates.push(PathBuf::from(fixed));
    }
    candidates
}

fn find_executable(names: &[&str]) -> Option<String> {
    tool_candidates(names)
        .into_iter()
        .find(|c| c.is_file())
        .map(|c| c.display().to_string())
}

fn is_bsdtar(path: &str) -> bool {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("bsdtar"))
        .unwrap_or(false)
}

fn seven_zip_supports_rar(path: &str) -> bool {
    let Ok(out) = Command::new(path).arg("i").output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    text.lines().any(|line| {
        line.split_whitespace()
            .any(|token| token == "rar" || token == "rar5")
    })
}

fn seven_zip_supports_zip(path: &str) -> bool {
    let Ok(out) = Command::new(path).arg("i").output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    text.lines()
        .any(|line| line.split_whitespace().any(|token| token == "zip"))
}

pub fn locate_archive_tools(explicit: Option<&str>) -> Result<ArchiveTools, String> {
    let explicit_path = explicit.map(str::to_string).or_else(|| {
        env::var("LAWSLEAN_7Z")
            .ok()
            .filter(|p| !p.trim().is_empty())
    });

    let Some(p) = explicit_path else {
        let zip = resolve_zip_extractor()?;
        let rar = resolve_rar_extractor()?;
        return Ok(ArchiveTools { zip, rar });
    };

    if !Path::new(&p).is_file() {
        return Err(format!("E_TOOL explicit archive tool path not found: {p}"));
    }

    let zip = if is_bsdtar(&p) {
        Extractor {
            kind: ToolKind::Bsdtar,
            path: p.clone(),
        }
    } else if is_unzip(&p) {
        Extractor {
            kind: ToolKind::Unzip,
            path: p.clone(),
        }
    } else if seven_zip_supports_zip(&p) {
        Extractor {
            kind: ToolKind::SevenZip,
            path: p.clone(),
        }
    } else {
        return Err(format!(
            "E_TOOL explicit archive tool '{p}' does not support ZIP extraction"
        ));
    };

    let rar = if zip.kind == ToolKind::Bsdtar
        || (zip.kind == ToolKind::SevenZip && seven_zip_supports_rar(&p))
    {
        zip.clone()
    } else if let Some(bsd) = find_executable(&["bsdtar"]) {
        Extractor {
            kind: ToolKind::Bsdtar,
            path: bsd,
        }
    } else if let Some(unrar) = find_executable(&["unrar", "unrar-free"]) {
        Extractor {
            kind: ToolKind::UnrarFree,
            path: unrar,
        }
    } else {
        return Err(format!(
            "E_TOOL explicit archive tool '{p}' has no RAR decoder; install bsdtar or 7-Zip with RAR support"
        ));
    };

    Ok(ArchiveTools { zip, rar })
}

fn is_unzip(path: &str) -> bool {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("unzip"))
        .unwrap_or(false)
}

fn resolve_zip_extractor() -> Result<Extractor, String> {
    if let Some(path) = find_executable(&["7zz", "7z", "7z.exe"]) {
        if seven_zip_supports_zip(&path) {
            return Ok(Extractor {
                kind: ToolKind::SevenZip,
                path,
            });
        }
    }
    if let Some(path) = find_executable(&["bsdtar"]) {
        return Ok(Extractor {
            kind: ToolKind::Bsdtar,
            path,
        });
    }
    if let Some(path) = find_executable(&["unzip"]) {
        return Ok(Extractor {
            kind: ToolKind::Unzip,
            path,
        });
    }
    Err(
        "E_TOOL no ZIP extraction tool found; install 7-Zip, bsdtar (libarchive), or unzip"
            .to_string(),
    )
}

fn resolve_rar_extractor() -> Result<Extractor, String> {
    if let Some(path) = find_executable(&["7zz", "7z", "7z.exe"]) {
        if seven_zip_supports_rar(&path) {
            return Ok(Extractor {
                kind: ToolKind::SevenZip,
                path,
            });
        }
    }
    if let Some(path) = find_executable(&["bsdtar"]) {
        return Ok(Extractor {
            kind: ToolKind::Bsdtar,
            path,
        });
    }
    if let Some(path) = find_executable(&["unrar", "unrar-free"]) {
        return Ok(Extractor {
            kind: ToolKind::UnrarFree,
            path,
        });
    }
    Err("E_TOOL no RAR extraction tool found; install bsdtar (libarchive) or 7-Zip with RAR support".to_string())
}

fn tool_version_line(tool: &Extractor) -> String {
    match tool.kind {
        ToolKind::SevenZip => {
            if let Ok(o) = Command::new(&tool.path).arg("i").output() {
                let text = String::from_utf8_lossy(&o.stdout);
                if let Some(line) = text.lines().find(|l| l.contains("7-Zip")) {
                    return line.trim().to_string();
                }
            }
            "7-Zip (version unknown)".to_string()
        }
        ToolKind::Bsdtar => {
            if let Ok(o) = Command::new(&tool.path).arg("--version").output() {
                let text = String::from_utf8_lossy(&o.stdout);
                if let Some(line) = text.lines().next() {
                    return line.trim().to_string();
                }
            }
            "bsdtar (version unknown)".to_string()
        }
        ToolKind::Unzip => "unzip".to_string(),
        ToolKind::UnrarFree => "unrar-free".to_string(),
    }
}

fn run_extractor(tool: &Extractor, archive: &Path, out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;
    let output = match tool.kind {
        ToolKind::SevenZip => {
            let out_arg = format!("-o{}", out_dir.display());
            Command::new(&tool.path)
                .arg("x")
                .arg("-y")
                .arg("-bd")
                .arg(&out_arg)
                .arg(archive)
                .output()
        }
        ToolKind::Bsdtar => Command::new(&tool.path)
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(out_dir)
            .output(),
        ToolKind::Unzip => Command::new(&tool.path)
            .arg("-o")
            .arg("-q")
            .arg(archive)
            .arg("-d")
            .arg(out_dir)
            .output(),
        ToolKind::UnrarFree => Command::new(&tool.path)
            .arg("x")
            .arg(archive)
            .arg(out_dir)
            .output(),
    }
    .map_err(|e| format!("E_TOOL failed to run {}: {e}", tool.path))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "E_ARCHIVE {} failed on {} (exit {:?}): {} {}",
            tool.path,
            archive.display(),
            output.status.code(),
            stderr.trim().chars().take(300).collect::<String>(),
            stdout.trim().chars().take(300).collect::<String>()
        ));
    }
    Ok(())
}

fn walk_files(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(root).map_err(|e| format!("read dir {}: {e}", root.display()))?;
    let mut entries: Vec<PathBuf> = Vec::new();
    for e in rd {
        let e = e.map_err(|e| format!("read dir entry in {}: {e}", root.display()))?;
        entries.push(e.path());
    }
    entries.sort();
    for p in entries {
        let meta = fs::symlink_metadata(&p).map_err(|e| format!("stat {}: {e}", p.display()))?;
        if meta.is_dir() {
            walk_files(&p, out)?;
        } else if meta.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

pub fn cleanup_extracted(work_dir: &Path, category: &str) {
    let dir = work_dir.join(category);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
}

pub fn extract_archive(
    tools: &ArchiveTools,
    input: &DiscoveredInput,
    work_dir: &Path,
    keep_work: bool,
) -> Result<ExtractedArchive, String> {
    let base = work_dir.join(&input.category);
    if base.exists() {
        fs::remove_dir_all(&base)
            .map_err(|e| format!("remove old work dir {}: {e}", base.display()))?;
    }
    let outer = base.join("outer");
    let inner = base.join("inner");
    let result = (|| -> Result<ExtractedArchive, String> {
        run_extractor(&tools.zip, &input.path, &outer)?;
        let mut outer_files = Vec::new();
        walk_files(&outer, &mut outer_files)?;
        let rars: Vec<PathBuf> = outer_files
            .into_iter()
            .filter(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("rar"))
                    .unwrap_or(false)
            })
            .collect();
        if rars.len() != 1 {
            return Err(format!(
                "E_ARCHIVE expected exactly one .rar inside {}, found {}",
                input.path.display(),
                rars.len()
            ));
        }
        run_extractor(&tools.rar, &rars[0], &inner)?;
        let mut inner_files = Vec::new();
        walk_files(&inner, &mut inner_files)?;
        let full: Vec<PathBuf> = inner_files
            .iter()
            .filter(|p| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.ends_with("_full_file.jsonl"))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        let split: Vec<PathBuf> = inner_files
            .iter()
            .filter(|p| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.ends_with("_split_paragraph.jsonl"))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        if full.len() != 1 || split.len() != 1 {
            return Err(format!(
                "E_ARCHIVE expected one full_file and one split_paragraph JSONL in {}, found full={} split={}",
                input.path.display(), full.len(), split.len()
            ));
        }
        Ok(ExtractedArchive {
            full_jsonl: full[0].clone(),
            split_jsonl: split[0].clone(),
        })
    })();
    if result.is_err() && !keep_work {
        cleanup_extracted(work_dir, &input.category);
    }
    result
}

/// Write a UTF-8 BOM followed by content, creating parent directories.
pub fn write_text_with_bom(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let mut f = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    f.write_all(&[0xEF, 0xBB, 0xBF])
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    f.write_all(content.as_bytes())
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_bsdtar_serves_both_formats() {
        let Some(bsdtar) = find_executable(&["bsdtar"]) else {
            return;
        };
        let tools = locate_archive_tools(Some(&bsdtar)).unwrap();
        assert_eq!(tools.zip.kind, ToolKind::Bsdtar);
        assert_eq!(tools.rar.kind, ToolKind::Bsdtar);
        assert_eq!(tools.zip.path, bsdtar);
    }

    #[test]
    fn explicit_missing_tool_is_reported() {
        let err = locate_archive_tools(Some("/definitely/not/a/real/7z-binary")).unwrap_err();
        assert!(err.contains("E_TOOL explicit archive tool path not found"));
    }

    #[test]
    fn explicit_7z_without_rar_falls_back_to_bsdtar_when_present() {
        let Some(seven) = find_executable(&["7zz", "7z", "7z.exe"]) else {
            return;
        };
        if seven_zip_supports_rar(&seven) || find_executable(&["bsdtar"]).is_none() {
            return;
        }
        let tools = locate_archive_tools(Some(&seven)).unwrap();
        assert_eq!(tools.zip.path, seven);
        assert_eq!(tools.rar.kind, ToolKind::Bsdtar);
    }

    #[test]
    fn default_lookup_finds_tool_pair_on_this_host() {
        if find_executable(&["7zz", "7z", "7z.exe", "bsdtar", "unzip"]).is_none() {
            return;
        }
        let tools = locate_archive_tools(None).unwrap();
        assert!(Path::new(&tools.zip.path).is_file());
        assert!(Path::new(&tools.rar.path).is_file());
    }
}
