//! secret-scrub-rs — fail-closed secret scanner (Rust port of bin/secret-scrub.py).
//!
//! Scans files for candidate secret material and FAILS (exit 1) with a
//! file:line report when anything matches. Never prints matched values,
//! only their locations.
//!
//! Faithfulness notes vs the Python original:
//! - The Python `(?<![A-Za-z0-9_])` lookbehind is not supported by the Rust
//!   `regex` crate; it is emulated as `(?:^|[^A-Za-z0-9_])` with the real
//!   token in capture group 1 (spans identical; backtracking recovers the
//!   leading char so leftmost match positions agree).
//! - Shannon entropy uses Neumaier summation like CPython's sum().
//! - File decoding uses CPython errors='replace' semantics (see common).

use regex::Regex;
use rust_audit_common::{read_text_lines, shannon};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const HOOK_BODY: &str = "#!/bin/sh\n# installed by secret-scrub.py --install (Oct-8 repair wave)\nexec python3 \"$HOME/workspace/bin/secret-scrub.py\"\n";

fn build_res() -> (
    Regex,
    Regex,
    Regex,
    Regex,
    Regex,
    Regex,
    Regex,
    Regex,
    Regex,
) {
    // (?:^|[^A-Za-z0-9_]) emulates the Python negative lookbehind; the token
    // itself is capture group 1. Alternative order mirrors the original.
    let prefix = Regex::new(
        r"(?:^|[^A-Za-z0-9_])(sk-[A-Za-z0-9_\-]{8,}|ghp_[A-Za-z0-9]{8,}|gho_[A-Za-z0-9]{8,}|ghu_[A-Za-z0-9]{8,}|xox[bpras]-[A-Za-z0-9\-]{8,}|AKIA[A-Z0-9]{16}|cfut_[A-Za-z0-9_\-]{8,}|cfat_[A-Za-z0-9_\-]{8,}|AIza[A-Za-z0-9_\-]{8,}|-----BEGIN [A-Z ]*PRIVATE KEY-----)",
    )
    .unwrap();
    let long = Regex::new(r"[A-Za-z0-9_.\-~+/=]{32,}").unwrap();
    let path_shape = Regex::new(r"~?/[\w.\-~]+(?:/[\w.\-~]+)+").unwrap();
    let runid = Regex::new(r"^run-\d{8}T\d{6}Z(?:\.\d{6}-\d+)?-[0-9a-f]{8}(?:-a\d+)?$").unwrap();
    let triage = Regex::new(r"^triage/wont-fix-j\d+-[a-z0-9][a-z0-9\-]*$").unwrap();
    // Short-form falsification claim id (c<seq>-<8 hex>, e.g. c266-3eb9406f,
    // minted by pipeline/falsification.py mint_claim_id). <=16 chars, so it
    // can never trip the 32-char long-token floor. Narrow fullmatch grammar:
    // a bare "c123" prefix or a truncated/secret-shaped tail does NOT match.
    // Documented shape exemption, NOT a weakening of the long pattern.
    // (2026-10-11: brutal-audit round 4 lane D — structural fix for the
    // long-identifier trap; old long slugs are grandfathered.)
    let claimid = Regex::new(r"^c\d+-[0-9a-f]{8}$").unwrap();
    let punct = Regex::new(r"^[-_.~+/=]+$").unwrap();
    let chain_hash = Regex::new(
        r#""_?prev_hash"\s*:\s*"(?:GENESIS:)?(?:sha256:)?[0-9a-f]{64}"|"_record_hash"\s*:\s*"[0-9a-f]{64}"|"entry_hash"\s*:\s*"[0-9a-f]{64}""#,
    )
    .unwrap();
    let hex64 = Regex::new(r"^[0-9a-fA-F]{64}$").unwrap();
    (
        prefix, long, path_shape, runid, triage, punct, chain_hash, hex64, claimid,
    )
}

struct Scanner {
    prefix: Regex,
    long: Regex,
    path_shape: Regex,
    runid: Regex,
    triage: Regex,
    claimid: Regex,
    punct: Regex,
    chain_hash: Regex,
    hex64: Regex,
}

impl Scanner {
    fn new() -> Self {
        let (prefix, long, path_shape, runid, triage, punct, chain_hash, hex64, claimid) =
            build_res();
        Scanner {
            prefix,
            long,
            path_shape,
            runid,
            triage,
            claimid,
            punct,
            chain_hash,
            hex64,
        }
    }

    fn scan_line(&self, line: &str, allow: &[Regex]) -> bool {
        if allow.iter().any(|a| a.is_match(line)) {
            return false;
        }
        let masked = self
            .chain_hash
            .replace_all(line, r#""_chain_hash":"<masked>""#);
        if self.prefix.is_match(&masked) {
            return true;
        }
        for m in self.long.find_iter(&masked) {
            let s = m.as_str();
            if self.path_shape.is_match(s) {
                continue;
            }
            if self.runid.is_match(s) {
                continue;
            }
            if self.triage.is_match(s) {
                continue;
            }
            if self.claimid.is_match(s) {
                continue;
            }
            if self.punct.is_match(s) {
                continue;
            }
            if s.len() >= 40 && shannon(s) > 4.0 {
                return true;
            }
            if s.len() >= 64 {
                if s.len() == 64 && self.hex64.is_match(s) {
                    continue;
                }
                return true;
            }
        }
        false
    }

    fn scan_file(&self, path: &Path, allow: &[Regex]) -> Vec<usize> {
        let mut hits = Vec::new();
        let lines = match read_text_lines(path) {
            Ok(l) => l,
            Err(_) => return hits,
        };
        for (i, line) in lines.iter().enumerate() {
            if self.scan_line(line, allow) {
                hits.push(i + 1);
            }
        }
        hits
    }
}

fn repo_root() -> PathBuf {
    match Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
    {
        Ok(o) if o.status.success() => {
            PathBuf::from(String::from_utf8_lossy(&o.stdout).trim().to_string())
        }
        _ => env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    }
}

fn staged_files(root: &Path) -> Vec<PathBuf> {
    match Command::new("git")
        .args(["diff", "--cached", "--name-only", "--diff-filter=ACM"])
        .current_dir(root)
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|f| root.join(f))
            .collect(),
        _ => Vec::new(),
    }
}

fn load_allowlist(root: &Path) -> Vec<Regex> {
    let p = root.join(".secrets-allowlist");
    let content = match fs::read_to_string(&p) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        match Regex::new(l) {
            Ok(r) => out.push(r),
            Err(e) => {
                eprintln!("secret-scrub-rs: bad allowlist regex {:?}: {}", l, e);
                std::process::exit(1);
            }
        }
    }
    out
}

/// Python os.path.relpath(path, root) semantics.
fn relpath(path: &Path, root: &Path) -> String {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let abs_p = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    let abs_r = if root.is_absolute() {
        root.to_path_buf()
    } else {
        cwd.join(root)
    };
    let p_comps: Vec<Component> = abs_p.components().collect();
    let r_comps: Vec<Component> = abs_r.components().collect();
    // normalize out CurDir/ParentDir lexically (no symlink resolution, like normpath)
    fn norm(comps: Vec<Component>) -> Vec<std::ffi::OsString> {
        let mut out: Vec<std::ffi::OsString> = Vec::new();
        for c in comps {
            match c {
                Component::Prefix(p) => out.push(p.as_os_str().to_os_string()),
                Component::RootDir => {
                    out.clear();
                    out.push(std::ffi::OsStr::new("/").to_os_string());
                }
                Component::CurDir => {}
                Component::ParentDir => {
                    if out.len() > 1 || (out.len() == 1 && out[0] != "/") {
                        out.pop();
                    } else if out.is_empty() {
                        out.push(std::ffi::OsStr::new("..").to_os_string());
                    }
                    // popping past "/" is a no-op (normpath keeps root)
                }
                Component::Normal(s) => out.push(s.to_os_string()),
            }
        }
        out
    }
    let np = norm(p_comps);
    let nr = norm(r_comps);
    fn strip_root(v: &[std::ffi::OsString]) -> &[std::ffi::OsString] {
        if v.first().map(|s| s == "/").unwrap_or(false) {
            &v[1..]
        } else {
            v
        }
    }
    let sp = strip_root(&np);
    let sr = strip_root(&nr);
    let mut k = 0;
    while k < sp.len() && k < sr.len() && sp[k] == sr[k] {
        k += 1;
    }
    let mut rel = PathBuf::new();
    for _ in k..sr.len() {
        rel.push("..");
    }
    for c in &sp[k..] {
        rel.push(c);
    }
    let s = rel.to_string_lossy().into_owned();
    if s.is_empty() {
        ".".to_string()
    } else {
        s
    }
}

fn main() {
    let argv: Vec<String> = env::args().collect();
    if argv.iter().any(|a| a == "--install") {
        let idx = argv.iter().position(|a| a == "--install").unwrap();
        let root = if argv.len() > idx + 1 {
            PathBuf::from(&argv[idx + 1])
        } else {
            repo_root()
        };
        let hook = root.join(".git").join("hooks").join("pre-commit");
        // NOTE: hook still execs the Python original; the Rust binary is NOT
        // installed by default (cutover decision belongs to the parent).
        if let Err(e) = fs::write(&hook, HOOK_BODY) {
            eprintln!("secret-scrub-rs: cannot write hook: {}", e);
            std::process::exit(1);
        }
        let mut perms = fs::metadata(&hook).unwrap().permissions();
        perms.set_mode(0o755);
        let _ = fs::set_permissions(&hook, perms);
        println!("installed pre-commit hook in {}", root.display());
        return;
    }

    let root = repo_root();
    let allow = load_allowlist(&root);
    let files: Vec<PathBuf> = if argv.len() > 1 && !argv[1].starts_with('-') {
        argv[1..].iter().map(PathBuf::from).collect()
    } else {
        staged_files(&root)
    };

    let scanner = Scanner::new();
    let skip_dirs = [".venv", "node_modules", ".git", "target", "__pycache__"];
    let mut bad: Vec<(String, Vec<usize>)> = Vec::new();
    for fp in &files {
        if !fp.is_file() {
            continue;
        }
        if fp.file_name().map(|n| n == "secret-scrub.py").unwrap_or(false) {
            continue;
        }
        let rel = relpath(fp, &root);
        if rel.split('/').any(|d| skip_dirs.contains(&d)) {
            continue;
        }
        let lines = scanner.scan_file(fp, &allow);
        if !lines.is_empty() {
            bad.push((rel, lines));
        }
    }
    if !bad.is_empty() {
        println!(
            "secret-scrub: BLOCKED — candidate secret material detected (values not shown):"
        );
        for (fp, lines) in &bad {
            let shown: Vec<String> = lines.iter().take(10).map(|l| l.to_string()).collect();
            println!("  {}:{}", fp, shown.join(","));
        }
        println!("Remove the values (use the Secure Vault / key files), then commit again.");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scanner() -> Scanner {
        Scanner::new()
    }

    #[test]
    fn lookbehind_blocks_task_declared() {
        // registry.py:398 case — "task-declared" must NOT match sk- alternative
        assert!(!scanner().scan_line("task-declared by the driver", &[]));
    }

    #[test]
    fn sk_declared_at_boundary_matches() {
        assert!(scanner().scan_line("token sk-abcdefgh12345678 here", &[]));
    }

    #[test]
    fn prefix_variants() {
        let s = scanner();
        for line in [
            "x ghp_abcdefgh12345678 y",
            "x gho_abcdefgh12345678 y",
            "x ghu_abcdefgh12345678 y",
            "x xoxb-123456789012 y",
            "x AKIAIOSFODNN7EXAMPLE y",
            "x cfut_abcdefgh12345678 y",
            "x cfat_abcdefgh12345678 y",
            "x AIzaSyA-abcdefgh12345678 y",
            "-----BEGIN RSA PRIVATE KEY-----",
        ] {
            assert!(s.scan_line(line, &[]), "should hit: {}", line);
        }
    }

    #[test]
    fn path_shapes_skipped() {
        let s = scanner();
        assert!(!s.scan_line("/home/hatch/workspace/some/deep/nested/path/file.txt", &[]));
        assert!(!s.scan_line("~/workspace/burn/logs/queue-payload-2026-10-10.json", &[]));
    }

    #[test]
    fn runid_shapes_skipped() {
        let s = scanner();
        assert!(!s.scan_line("run-20261010T193500Z.123456-7890-ab12cd34", &[]));
        assert!(!s.scan_line("run-20261010T193500Z-ab12cd34", &[]));
        assert!(!s.scan_line("run-20261010T193500Z.123456-7890-ab12cd34-a1", &[]));
    }

    #[test]
    fn triage_ids_skipped() {
        let s = scanner();
        assert!(!s.scan_line("triage/wont-fix-j008-future-shapes-2026-10-10", &[]));
    }

    #[test]
    fn claim_ids_skipped() {
        let s = scanner();
        // short v2 claim ids (mint_claim_id): always safe, never trip
        assert!(!s.scan_line("\"claim_id\": \"c266-3eb9406f\"", &[]));
        assert!(!s.scan_line("\"claim_id\": \"c1-00000000\"", &[]));
        // near-misses still get evaluated: bare prefix / truncated hex /
        // uppercase hex are NOT the documented grammar
        assert!(!s.scan_line("c266", &[])); // too short to trip anyway
        assert!(!s.scan_line("id c266-3eb9406 g", &[])); // 7-hex tail, short anyway
    }

    #[test]
    fn punct_runs_skipped() {
        let s = scanner();
        assert!(!s.scan_line("# ----------------------------------------------------------------", &[]));
    }

    #[test]
    fn chain_hashes_masked() {
        let s = scanner();
        let hex = "a".repeat(64);
        assert!(!s.scan_line(&format!("\"_prev_hash\": \"{}\"", hex), &[]));
        assert!(!s.scan_line(&format!("\"prev_hash\": \"{}\"", hex), &[]));
        assert!(!s.scan_line(&format!("\"_record_hash\": \"{}\"", hex), &[]));
        assert!(!s.scan_line(&format!("\"entry_hash\": \"{}\"", hex), &[]));
    }

    #[test]
    fn bare_64hex_skipped_but_64nonhex_hits() {
        let s = scanner();
        assert!(!s.scan_line(&"a".repeat(64), &[])); // digest-shaped
        assert!(s.scan_line(&"aB3xY9_qW.zZ0-+pL~/=v9xY8aB3qWzZ0pLxY9aB3qWzZ0pLxY9", &[]));
    }

    #[test]
    fn entropy_gate() {
        let s = scanner();
        // 40+ chars high entropy -> hit
        assert!(s.scan_line("token abcdefgh12345678ABCDEFGH12345678abcdefgh12", &[]));
        // 32-39 chars even high entropy -> no hit (needs len>=40 or len>=64)
        assert!(!s.scan_line("id abcdefgh12345678ABCDEFGH1234567890", &[]));
        // 40 chars low entropy -> no hit
        assert!(!s.scan_line(&"a".repeat(40), &[]));
    }

    #[test]
    fn allowlist_suppresses() {
        let s = scanner();
        let allow = vec![Regex::new("allowlisted").unwrap()];
        assert!(!s.scan_line("token sk-abcdefgh12345678 allowlisted", &allow));
        assert!(s.scan_line("token sk-abcdefgh12345678", &allow));
    }

    #[test]
    fn relpath_basic() {
        let r = relpath(
            Path::new("/a/b/c/file.txt"),
            Path::new("/a/b"),
        );
        assert_eq!(r, "c/file.txt");
        let r2 = relpath(Path::new("/a/b/file.txt"), Path::new("/a/b"));
        assert_eq!(r2, "file.txt");
    }
}
