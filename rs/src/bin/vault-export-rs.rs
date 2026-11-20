//! vault-export-rs — enrich vault records with service names, export normalized
//! (Rust port of bin/vault-export.py).
//!
//! Reads each record's {file, line}, pulls +-6 lines of context from the
//! (scrubbed) transcript, and infers: service, account, username, kind.
//! Output: [{service, account, username, kind, value, provenance}].
//! NEVER prints values.

use regex::Regex;
use rust_audit_common::{dump_indent, read_text_lines, take_chars};
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const SERVICES: &[&str] = &[
    "vultr", "reddit", "cloudflare", "github", "openai", "anthropic", "gemini", "google",
    "gmail", "nvidia", "openrouter", "mistral", "groq", "deepseek", "vercel", "workers", "d1",
    "r2", "kv", "ssh", "phantom", "luci", "lucidota", "coinbase", "stripe", "twilio", "discord",
    "telegram", "slack", "notion", "dropbox", "drive", "aws", "azure", "gcp", "docker", "xenforo",
    "perb", "bcfsa", "reca", "calgary", "alberta", "kaggle", "huggingface",
];

struct Exporter {
    svc_re: Regex,
    user_re: Regex,
    creds_re: Regex,
}

impl Exporter {
    fn new() -> Self {
        Exporter {
            svc_re: Regex::new(&format!(r"(?i)\b({})\b", SERVICES.join("|"))).unwrap(),
            user_re: Regex::new(
                r#"(?i)(?:user(?:name)?|login|account|email)\s*[:=]\s*["']?([^\s"',}]+)"#,
            )
            .unwrap(),
            creds_re: Regex::new(r"(?i)([a-z0-9_]+)_creds?\.(?:txt|json)").unwrap(),
        }
    }

    /// Returns (service, username, kind).
    fn infer(&self, block: &str, label: &str) -> (String, String, String) {
        let mut service = self
            .svc_re
            .captures(block)
            .map(|c| c[1].to_lowercase())
            .unwrap_or_else(|| "unknown".to_string());
        // credential-file paths are strong signals: vultr_creds.txt, reddit_sad_bid_creds.json
        // NOTE: Python applies this regex to the whole block (not just the filename).
        if let Some(m) = self.creds_re.captures(block) {
            service = m[1].to_lowercase();
        }
        let username = self
            .user_re
            .captures(block)
            .map(|c| c[1].to_string())
            .unwrap_or_default();
        let mut kind = match label.split_once(':') {
            Some((_, k)) => k.to_string(),
            None => label.to_string(),
        };
        if label.starts_with("prefix-token") {
            kind = "api-token".to_string();
        }
        (service, username, kind)
    }
}

fn main() {
    let argv: Vec<String> = env::args().collect();
    let (vault_p, tdir, out_p) = (
        argv.get(1).cloned().unwrap_or_default(),
        argv.get(2).cloned().unwrap_or_default(),
        argv.get(3).cloned().unwrap_or_default(),
    );

    let vault: Vec<Value> = serde_json::from_str::<Value>(
        &fs::read_to_string(&vault_p).unwrap_or_else(|_| "[]".to_string()),
    )
    .ok()
    .and_then(|v| v.as_array().cloned())
    .unwrap_or_default();

    let exporter = Exporter::new();
    let mut cache: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let lines_for = |fname: &str, cache: &mut std::collections::HashMap<String, Vec<String>>| {
        if !cache.contains_key(fname) {
            let p = Path::new(&tdir).join(fname);
            let lines = if p.exists() {
                read_text_lines(&p).unwrap_or_default()
            } else {
                Vec::new()
            };
            cache.insert(fname.to_string(), lines);
        }
        cache.get(fname).unwrap().clone()
    };

    let mut enriched: Vec<Value> = Vec::new();
    let mut stats: Vec<(String, usize)> = Vec::new(); // (service, count), first-seen order
    for r in &vault {
        let file = r.get("file").and_then(|v| v.as_str()).unwrap_or("");
        let line = r.get("line").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
        let label = r.get("label").and_then(|v| v.as_str()).unwrap_or("");
        let ls = lines_for(file, &mut cache);
        let i = line.saturating_sub(7);
        let j = ls.len().min(line + 6);
        let block: String = ls[i.min(ls.len())..j.min(ls.len())].concat();
        let (service, username, kind) = exporter.infer(&block, label);
        let account = take_chars(
            &file.replace("claude_code--", "").split("--").next().unwrap_or(""),
            16,
        );
        let mut rec = Map::new();
        rec.insert("service".to_string(), Value::String(service.clone()));
        rec.insert("account".to_string(), Value::String(account));
        rec.insert("username".to_string(), Value::String(username));
        rec.insert("kind".to_string(), Value::String(kind));
        rec.insert(
            "value".to_string(),
            r.get("value").cloned().unwrap_or(Value::Null),
        );
        rec.insert(
            "provenance".to_string(),
            Value::String(format!("{}:{}", file, line)),
        );
        enriched.push(Value::Object(rec));
        match stats.iter_mut().find(|(s, _)| *s == service) {
            Some(e) => e.1 += 1,
            None => stats.push((service, 1)),
        }
    }

    fs::write(&out_p, dump_indent(&Value::Array(enriched), 1)).unwrap();
    let mut perms = fs::metadata(&out_p).unwrap().permissions();
    perms.set_mode(0o600);
    fs::set_permissions(&out_p, perms).unwrap();

    println!(
        "enriched {} records -> {} (mode 600)",
        vault.len(),
        out_p
    );
    println!("service distribution:");
    let mut ordered = stats.clone();
    ordered.sort_by(|a, b| b.1.cmp(&a.1)); // stable: ties keep first-seen order
    for (s, n) in ordered.iter().take(15) {
        println!("  {}: {}", s, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exporter() -> Exporter {
        Exporter::new()
    }

    #[test]
    fn service_from_block() {
        let (svc, _, _) = exporter().infer("logged into vultr dashboard", "prefix-token");
        assert_eq!(svc, "vultr");
    }

    #[test]
    fn creds_filename_overrides() {
        let (svc, _, _) =
            exporter().infer("see reddit_sad_bid_creds.json for details", "cred:password");
        assert_eq!(svc, "reddit_sad_bid");
    }

    #[test]
    fn creds_txt_shape() {
        let (svc, _, _) = exporter().infer("vultr_creds.txt", "x");
        assert_eq!(svc, "vultr");
    }

    #[test]
    fn username_extracted() {
        let (_, user, _) = exporter().infer("username: alice123 logged in", "x");
        assert_eq!(user, "alice123");
        let (_, user, _) = exporter().infer("email=\"bob@example.com\", ok", "x");
        assert_eq!(user, "bob@example.com");
    }

    #[test]
    fn kind_rules() {
        let (_, _, kind) = exporter().infer("", "cred:root-password");
        assert_eq!(kind, "root-password");
        let (_, _, kind) = exporter().infer("", "prefix-token");
        assert_eq!(kind, "api-token");
        let (_, _, kind) = exporter().infer("", "json:my-api-key");
        assert_eq!(kind, "my-api-key");
        let (_, _, kind) = exporter().infer("", "bare");
        assert_eq!(kind, "bare");
    }

    #[test]
    fn unknown_service() {
        let (svc, _, _) = exporter().infer("nothing recognizable here", "x");
        assert_eq!(svc, "unknown");
    }

    #[test]
    fn word_boundary_on_service() {
        // "drive" inside "driver" must not match... \b handles it
        let (svc, _, _) = exporter().infer("the driver updated", "x");
        assert_eq!(svc, "unknown");
    }
}
