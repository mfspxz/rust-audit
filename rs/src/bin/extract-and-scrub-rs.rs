//! extract-and-scrub-rs — save secrets to a locked vault file, then scrub them
//! (Rust port of bin/extract-and-scrub.py).
//!
//! Finds candidate secrets via contextual + prefix + entropy patterns,
//! appends {file, line, label, value} records to the vault (JSON list),
//! replaces each value in-place with [REDACTED:<label>], chmod 600 on the
//! vault. NEVER prints values, only counts and labels.
//!
//! Faithfulness: the Python `(?<![A-Za-z0-9_])` lookbehind is emulated as
//! `(?:^|[^A-Za-z0-9_])` with the token in capture group 1 (spans identical).

use regex::Regex;
use rust_audit_common::{decode_replace, dump_indent, shannon};
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

struct Finder {
    prefix: Regex,
    ctx: Regex,
    jsonctx: Regex,
    slug: Regex,
}

impl Finder {
    fn new() -> Self {
        Finder {
            prefix: Regex::new(
                r"(?:^|[^A-Za-z0-9_])(sk-[A-Za-z0-9_\-]{8,}|ghp_[A-Za-z0-9]{8,}|gho_[A-Za-z0-9]{8,}|ghu_[A-Za-z0-9]{8,}|xox[bpras]-[A-Za-z0-9\-]{8,}|AKIA[A-Z0-9]{16}|cfut_[A-Za-z0-9_\-]{8,}|cfat_[A-Za-z0-9_\-]{8,}|AIza[A-Za-z0-9_\-]{8,}|-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----)",
            )
            .unwrap(),
            ctx: Regex::new(
                r#"(?i)(root\s+password|password|passwd|api[_-]?key|apikey|secret|token|bearer)\s*[:=]\s*(?:`([^`]+)`|"([^"]+)"|'([^']+)'|([^\s,;}\]]+))"#,
            )
            .unwrap(),
            jsonctx: Regex::new(
                r#"(?i)"((?:[^"]*(?:password|passwd|secret|api[_-]?key|token|private[_-]?key)[^"]*))"\s*:\s*"([^"]{4,})""#,
            )
            .unwrap(),
            slug: Regex::new(r"[^a-z0-9]+").unwrap(),
        }
    }

    fn label_for(&self, kind: &str, ctx: &str) -> String {
        let lowered = ctx.to_lowercase();
        let slugged = self.slug.replace_all(&lowered, "-");
        let slugged = slugged.trim_matches('-');
        let short: String = slugged.chars().take(24).collect();
        if short.is_empty() {
            kind.to_string()
        } else {
            format!("{}:{}", kind, short)
        }
    }

    /// Yield (start, end, label, value) — deduped, longest-wins on overlap.
    fn find_secrets(&self, text: &str) -> Vec<(usize, usize, String, String)> {
        let mut out: Vec<(usize, usize, String, String)> = Vec::new();
        // group-1 spans need captures_iter (emulated lookbehind)
        for caps in self.prefix.captures_iter(text) {
            let m = caps.get(1).unwrap();
            out.push((m.start(), m.end(), "prefix-token".to_string(), m.as_str().to_string()));
        }
        for caps in self.ctx.captures_iter(text) {
            let ctx_name = caps.get(1).unwrap().as_str();
            let mut val: Option<(usize, usize, &str)> = None;
            for gi in [2, 3, 4, 5] {
                if let Some(g) = caps.get(gi) {
                    val = Some((g.start(), g.end(), g.as_str()));
                    break;
                }
            }
            let (vs, ve, v) = match val {
                Some(t) => t,
                None => continue,
            };
            let vl = v.to_lowercase();
            if v.is_empty() || ["null", "undefined", "true", "false"].contains(&vl.as_str()) {
                continue;
            }
            if v.chars().count() >= 4 {
                out.push((vs, ve, self.label_for("cred", ctx_name), v.to_string()));
            }
        }
        for caps in self.jsonctx.captures_iter(text) {
            let key = caps.get(1).unwrap().as_str();
            let g = caps.get(2).unwrap();
            out.push((
                g.start(),
                g.end(),
                self.label_for("json", key),
                g.as_str().to_string(),
            ));
        }
        // dedupe overlapping, keep longest: sort by (start, -len), stable
        out.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| (b.1 - b.0).cmp(&(a.1 - a.0)))
        });
        let mut ded: Vec<(usize, usize, String, String)> = Vec::new();
        for (s, e, l, v) in out {
            if let Some(last) = ded.last() {
                if s < last.1 {
                    continue;
                }
            }
            if l.starts_with("cred:") || l.starts_with("json:") {
                if v.chars().count() < 6 && shannon(&v) < 3.0 {
                    continue;
                }
            }
            ded.push((s, e, l, v));
        }
        ded
    }
}

fn basename(p: &str) -> String {
    Path::new(p)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string())
}

fn main() {
    let argv: Vec<String> = env::args().collect();
    let vault_path = argv.get(1).cloned().unwrap_or_default();
    let files: Vec<String> = argv[2..].to_vec();

    let mut vault: Vec<Value> = if Path::new(&vault_path).exists() {
        let content = fs::read_to_string(&vault_path).unwrap_or_else(|_| "[]".to_string());
        serde_json::from_str::<Value>(&content)
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let finder = Finder::new();
    let mut total = 0usize;
    let mut per_file: Vec<(String, Vec<String>)> = Vec::new();

    for fp in &files {
        let bytes = match fs::read(fp) {
            Ok(b) => b,
            Err(_) => continue, // Python would raise; files are caller-provided
        };
        let text = decode_replace(&bytes);
        let matches = finder.find_secrets(&text);
        if matches.is_empty() {
            continue;
        }
        // scrub from the end so offsets stay valid (stable sort, -start)
        let mut ordered = matches.clone();
        ordered.sort_by(|a, b| b.0.cmp(&a.0));
        let mut t = text;
        let mut labels: Vec<String> = Vec::new();
        for (s, e, label, value) in &ordered {
            let lineno = t[..*s].matches('\n').count() + 1;
            let mut rec = Map::new();
            rec.insert("file".to_string(), Value::String(basename(fp)));
            rec.insert("line".to_string(), Value::Number((lineno as i64).into()));
            rec.insert("label".to_string(), Value::String(label.clone()));
            rec.insert("value".to_string(), Value::String(value.clone()));
            vault.push(Value::Object(rec));
            t.replace_range(*s..*e, &format!("[REDACTED:{}]", label));
            labels.push(label.clone());
            total += 1;
        }
        fs::write(fp, t.as_bytes()).unwrap();
        per_file.push((basename(fp), labels));
    }

    let vault_val = Value::Array(vault);
    fs::write(&vault_path, dump_indent(&vault_val, 1)).unwrap();
    let mut perms = fs::metadata(&vault_path).unwrap().permissions();
    perms.set_mode(0o600);
    fs::set_permissions(&vault_path, perms).unwrap();

    println!(
        "vault: {} ({} records, mode 600)",
        vault_path,
        vault_val.as_array().unwrap().len()
    );
    println!("scrubbed {} values across {} files", total, per_file.len());
    for (fp, labels) in &per_file {
        let mut uniq: Vec<String> = labels.clone();
        uniq.sort();
        uniq.dedup();
        let shown: Vec<String> = uniq.into_iter().take(6).collect();
        println!("  {}: {} values [{}]", fp, labels.len(), shown.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finder() -> Finder {
        Finder::new()
    }

    #[test]
    fn prefix_token_found() {
        let m = finder().find_secrets("key = sk-abcdefgh12345678 done");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].2, "prefix-token");
        assert_eq!(m[0].3, "sk-abcdefgh12345678");
    }

    #[test]
    fn prefix_span_excludes_boundary() {
        // the emulated lookbehind must not leak the boundary char into the value
        let m = finder().find_secrets("key=sk-abcdefgh12345678");
        assert_eq!(m[0].3, "sk-abcdefgh12345678");
        assert_eq!(&"key=sk-abcdefgh12345678"[m[0].0..m[0].1], "sk-abcdefgh12345678");
    }

    #[test]
    fn pem_block_captured_whole() {
        let text = "-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY-----";
        let m = finder().find_secrets(text);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].3, text);
    }

    #[test]
    fn ctx_quoted_and_bare() {
        let m = finder().find_secrets("password = \"s3cr3t-value!\"");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].2, "cred:password");
        assert_eq!(m[0].3, "s3cr3t-value!");
        let m = finder().find_secrets("api_key: abcdef123456");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].2, "cred:api-key");
        assert_eq!(m[0].3, "abcdef123456");
    }

    #[test]
    fn ctx_backtick_and_single() {
        let m = finder().find_secrets("token: `backtick-secret-1`");
        assert_eq!(m[0].3, "backtick-secret-1");
        let m = finder().find_secrets("secret='single-quoted-2'");
        assert_eq!(m[0].3, "single-quoted-2");
    }

    #[test]
    fn ctx_skips_nullish() {
        assert!(finder().find_secrets("password = null").is_empty());
        assert!(finder().find_secrets("token: true").is_empty());
    }

    #[test]
    fn jsonctx_found() {
        let m = finder().find_secrets(r#"{"my_api_key": "supersecretvalue123"}"#);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].2, "json:my-api-key");
        assert_eq!(m[0].3, "supersecretvalue123");
    }

    #[test]
    fn label_slug_rules() {
        let f = finder();
        assert_eq!(f.label_for("cred", "Root Password"), "cred:root-password");
        assert_eq!(f.label_for("cred", "API_KEY"), "cred:api-key");
        assert_eq!(f.label_for("x", "!!!"), "x");
        // 24-char truncation
        assert_eq!(f.label_for("k", "a".repeat(30).as_str()).len(), "k:".len() + 24);
    }

    #[test]
    fn overlap_keeps_longest() {
        // password value that also contains a prefix token: longest wins
        let m = finder().find_secrets("password = \"sk-abcdefgh12345678\"");
        assert_eq!(m.len(), 1, "{:?}", m);
    }

    #[test]
    fn low_entropy_short_cred_skipped() {
        // len<6 and entropy<3.0 -> skipped
        assert!(finder().find_secrets("password = aaaa").is_empty());
    }
}
