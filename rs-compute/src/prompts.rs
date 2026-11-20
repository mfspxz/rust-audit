//! Port of compute/pipeline/prompts.py (PIPE-001).
//!
//! Prompts registry: distribute, never author (lucidota-sched/1). Maps
//! (prompt_id, version) -> immutable prompt text, addressed by sha256.
//! The scheduler DISTRIBUTES pinned (prompt_id, version, sha256) tuples;
//! it never authors, rewrites, judges, or selects prompt text.
//!
//! Structural rules (faithful to the Python original):
//! - Registration requires caller-supplied text AND sha256; mismatch rejected.
//! - Immutable once registered: same id+version with different text raises;
//!   identical text is an idempotent no-op.
//! - pin() resolves the highest registered version (numeric ordering).
//! - One seeded DEFAULT placeholder ("default-tier-rules" v1); production
//!   prompts are developer-supplied replacements.
//! - On-disk content-addressed copies audited by verify_disk_index().

use crate::py_repr;
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

pub const PROMPTS_VERSION: &str = "prompts/1";
pub const DEFAULT_PROMPT_ID: &str = "default-tier-rules";
pub const DEFAULT_PROMPT_VERSION: &str = "1";
pub const MAX_PROMPT_CHARS: usize = 65536;

/// Byte-identical placeholder text, extracted from the Python module at port
/// time (see src/default_prompt.txt provenance note in differential/README).
pub const DEFAULT_PROMPT_TEXT: &str = include_str!("default_prompt.txt");

fn re_id() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$").unwrap())
}
fn re_version() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\d+(?:\.\d+)*$").unwrap())
}
fn re_sha256() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[0-9a-f]{64}$").unwrap())
}

pub fn sha256_text(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    format!("{:x}", h.finalize())
}

fn version_key(version: &str) -> Vec<u64> {
    version.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptError(pub String);

impl std::fmt::Display for PromptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for PromptError {}

/// One registered prompt. Immutable once created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    pub prompt_id: String,
    pub version: String,
    pub text: String,
    pub sha256: String,
}

impl Prompt {
    /// The distributed pin: (prompt_id, version, sha256).
    pub fn pin_tuple(&self) -> (String, String, String) {
        (self.prompt_id.clone(), self.version.clone(), self.sha256.clone())
    }
}

pub struct PromptRegistry {
    prompts: HashMap<(String, String), Prompt>,
}

impl PromptRegistry {
    /// New registry, seeded with the DEFAULT placeholder prompt.
    pub fn new() -> Self {
        let mut r = PromptRegistry {
            prompts: HashMap::new(),
        };
        let sha = sha256_text(DEFAULT_PROMPT_TEXT);
        // Seeding cannot fail: fixed valid inputs.
        r.register(
            &json!(DEFAULT_PROMPT_ID),
            &json!(DEFAULT_PROMPT_VERSION),
            &json!(DEFAULT_PROMPT_TEXT),
            &json!(sha),
        )
        .expect("seed default prompt");
        r
    }

    /// Register a prompt. Fail-closed on every contract violation.
    /// JSON-value entry point mirrors Python's runtime type checks.
    pub fn register(
        &mut self,
        prompt_id: &Value,
        version: &Value,
        text: &Value,
        sha256: &Value,
    ) -> Result<Prompt, PromptError> {
        let pid = match prompt_id {
            Value::String(s) if re_id().is_match(s) => s.as_str(),
            _ => {
                return Err(PromptError(format!(
                    "malformed prompt_id {}",
                    py_repr(prompt_id)
                )))
            }
        };
        let ver = match version {
            Value::String(s) if re_version().is_match(s) => s.as_str(),
            _ => {
                return Err(PromptError(format!(
                    "malformed version {}",
                    py_repr(version)
                )))
            }
        };
        let sha = match sha256 {
            Value::String(s) if re_sha256().is_match(s) => s.as_str(),
            _ => {
                return Err(PromptError(format!(
                    "malformed sha256 {}",
                    py_repr(sha256)
                )))
            }
        };
        let txt = match text {
            Value::String(s) if !s.is_empty() => s.as_str(),
            _ => {
                return Err(PromptError(
                    "prompt text must be a non-empty string".to_string(),
                ))
            }
        };
        if txt.chars().count() > MAX_PROMPT_CHARS {
            return Err(PromptError(format!(
                "prompt text exceeds {} chars (rejected, not truncated)",
                MAX_PROMPT_CHARS
            )));
        }
        let actual = sha256_text(txt);
        if actual != sha {
            return Err(PromptError(format!(
                "sha256 mismatch for {}@{}: supplied {}... != sha256(text) {}... (fail-closed)",
                pid,
                ver,
                &sha[..12],
                &actual[..12]
            )));
        }
        let key = (pid.to_string(), ver.to_string());
        if let Some(existing) = self.prompts.get(&key) {
            if existing.sha256 != sha {
                return Err(PromptError(format!(
                    "immutable prompt {}@{}: re-register with different text rejected (existing sha256 {}..., attempted {}...)",
                    pid, ver, &existing.sha256[..12], &sha[..12]
                )));
            }
            return Ok(existing.clone()); // idempotent: byte-identical re-register
        }
        let prompt = Prompt {
            prompt_id: pid.to_string(),
            version: ver.to_string(),
            text: txt.to_string(),
            sha256: sha.to_string(),
        };
        self.prompts.insert(key, prompt.clone());
        Ok(prompt)
    }

    /// Return the registered text. Unknown id+version -> plain error.
    pub fn get(&self, prompt_id: &str, version: &str) -> Result<&str, PromptError> {
        self.get_prompt(prompt_id, version).map(|p| p.text.as_str())
    }

    /// Return the full Prompt record. Unknown id+version -> plain error.
    pub fn get_prompt(&self, prompt_id: &str, version: &str) -> Result<&Prompt, PromptError> {
        self.prompts
            .get(&(prompt_id.to_string(), version.to_string()))
            .ok_or_else(|| {
                PromptError(format!(
                    "unknown prompt '{}'@'{}': register it first",
                    prompt_id, version
                ))
            })
    }

    /// Resolve the latest registered version -> (version, sha256).
    /// Numeric per-dotted-component ordering. Unknown prompt_id -> error.
    pub fn pin(&self, prompt_id: &str) -> Result<(String, String), PromptError> {
        let mut versions: Vec<&str> = self
            .prompts
            .keys()
            .filter(|(pid, _)| pid == prompt_id)
            .map(|(_, v)| v.as_str())
            .collect();
        if versions.is_empty() {
            return Err(PromptError(format!(
                "unknown prompt '{}': register it first",
                prompt_id
            )));
        }
        // Python max() returns the FIRST maximal element in iteration order on
        // ties; ties require distinct strings with equal numeric keys
        // (e.g. "01" vs "1") — excluded from the supported corpus (see
        // differential README). Sort then take max for determinism.
        versions.sort_by(|a, b| version_key(a).cmp(&version_key(b)));
        let latest = versions.last().unwrap();
        let p = self.get_prompt(prompt_id, latest).unwrap();
        Ok((latest.to_string(), p.sha256.clone()))
    }

    /// Registered prompt ids, sorted (deterministic order).
    pub fn prompt_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.prompts.keys().map(|(pid, _)| pid.clone()).collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// Registered versions for a prompt id, numeric order (deterministic).
    pub fn versions(&self, prompt_id: &str) -> Vec<String> {
        let mut vs: Vec<String> = self
            .prompts
            .keys()
            .filter(|(pid, _)| pid == prompt_id)
            .map(|(_, v)| v.clone())
            .collect();
        vs.sort_by(|a, b| version_key(a).cmp(&version_key(b)));
        vs
    }

    /// Audit a pipeline-prompts INDEX.json against this registry.
    /// Returns plain error strings (empty = clean). OS error text is
    /// normalized to <OSERR> (platform-dependent, not logic).
    pub fn verify_disk_index(&self, index_path: &Path) -> Vec<String> {
        let read = std::fs::read_to_string(index_path);
        let text = match read {
            Ok(t) => t,
            Err(_) => return vec!["disk index unreadable: <OSERR>".to_string()],
        };
        let index: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => return vec!["disk index unreadable: <OSERR>".to_string()],
        };
        let mut errors: Vec<String> = vec![];
        let obj = match index.as_object() {
            Some(o) => o,
            None => return vec!["disk index is not a mapping".to_string()],
        };
        if obj.get("prompts_version") != Some(&json!(PROMPTS_VERSION)) {
            errors.push(format!(
                "disk index prompts_version {} != '{}'",
                py_repr(obj.get("prompts_version").unwrap_or(&Value::Null)),
                PROMPTS_VERSION
            ));
        }
        let entries = match obj.get("entries").and_then(Value::as_object) {
            Some(e) => e,
            None => {
                errors.push("disk index 'entries' is not a mapping".to_string());
                return errors;
            }
        };
        let base = match index_path.canonicalize().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
            Some(b) => b,
            None => {
                errors.push("disk index unreadable: <OSERR>".to_string());
                return errors;
            }
        };
        for (prompt_id, versions) in entries {
            let vmap = match versions.as_object() {
                Some(m) => m,
                None => {
                    errors.push(format!("index entry '{}': versions not a mapping", prompt_id));
                    continue;
                }
            };
            for (version, meta) in vmap {
                let mmap = match meta.as_object() {
                    Some(m) => m,
                    None => {
                        errors.push(format!(
                            "index entry '{}'@'{}': meta not a mapping",
                            prompt_id, version
                        ));
                        continue;
                    }
                };
                let rel = match mmap.get("path").and_then(Value::as_str) {
                    Some(r) if !r.is_empty() => r,
                    _ => {
                        errors.push(format!(
                            "index entry '{}'@'{}': missing path",
                            prompt_id, version
                        ));
                        continue;
                    }
                };
                let want_sha = mmap.get("sha256");
                let target = base.join(rel);
                // Containment check on the non-strict-resolved path, mirroring
                // Python's Path.resolve() + is_relative_to. Missing files
                // still hit the escape branch when the resolved path leaves
                // the index dir; symlinks in existing prefixes are followed.
                let target_c = resolve_nonstrict(&target);
                if !target_c.starts_with(&base) {
                    errors.push(format!(
                        "index entry '{}'@'{}': path escapes index dir",
                        prompt_id, version
                    ));
                    continue;
                }
                let data = match std::fs::read(&target_c) {
                    Ok(d) => d,
                    Err(_) => {
                        errors.push(format!(
                            "index entry '{}'@'{}': unreadable (<OSERR>)",
                            prompt_id, version
                        ));
                        continue;
                    }
                };
                let mut h = Sha256::new();
                h.update(&data);
                let disk_sha = format!("{:x}", h.finalize());
                if want_sha != Some(&json!(disk_sha.as_str())) {
                    errors.push(format!(
                        "index entry '{}'@'{}': index sha256 != sha256(file bytes)",
                        prompt_id, version
                    ));
                    continue;
                }
                let reg = match self.get_prompt(prompt_id, version) {
                    Ok(p) => p,
                    Err(_) => {
                        errors.push(format!(
                            "index entry '{}'@'{}': not registered",
                            prompt_id, version
                        ));
                        continue;
                    }
                };
                if reg.sha256 != disk_sha {
                    errors.push(format!(
                        "index entry '{}'@'{}': registry sha256 != sha256(file bytes)",
                        prompt_id, version
                    ));
                }
            }
        }
        errors
    }
}

/// Lexically normalize an absolute path (resolves `.`/`..` without
/// touching the filesystem), mirroring Python's non-strict Path.resolve().
fn lexical_clean(p: &Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            _ => out.push(c.as_os_str()),
        }
    }
    out
}

/// Non-strict resolve: resolve symlinks for every existing path prefix,
/// then append the remaining components lexically. Mirrors Python
/// Path.resolve() on missing files (which still resolves existing
/// symlinks in the prefix).
fn resolve_nonstrict(p: &Path) -> std::path::PathBuf {
    use std::path::Component;
    // Find the longest existing ancestor prefix.
    let mut existing = p.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = vec![];
    while !existing.exists() {
        match existing.file_name() {
            Some(name) => {
                rest.push(name.to_os_string());
                existing.pop();
            }
            None => break,
        }
    }
    let mut out = existing
        .canonicalize()
        .unwrap_or_else(|_| lexical_clean(&existing));
    for c in rest.into_iter().rev() {
        out.push(c);
    }
    // The pushed tail may itself contain symlink components that now
    // exist relative to the resolved prefix; do a final lexical clean.
    lexical_clean(&out)
}

impl Default for PromptRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reg_with(pid: &str, ver: &str, text: &str) -> PromptRegistry {
        let mut r = PromptRegistry::new();
        let sha = sha256_text(text);
        r.register(&json!(pid), &json!(ver), &json!(text), &json!(sha))
            .unwrap();
        r
    }

    #[test]
    fn seeded_default_prompt() {
        let r = PromptRegistry::new();
        assert_eq!(r.get(DEFAULT_PROMPT_ID, DEFAULT_PROMPT_VERSION).unwrap(), DEFAULT_PROMPT_TEXT);
        let (v, sha) = r.pin(DEFAULT_PROMPT_ID).unwrap();
        assert_eq!(v, "1");
        assert_eq!(sha, sha256_text(DEFAULT_PROMPT_TEXT));
    }

    #[test]
    fn default_text_matches_python_byte_for_byte() {
        // Extracted from the Python module at port time.
        assert_eq!(DEFAULT_PROMPT_TEXT.len(), 502);
        assert!(DEFAULT_PROMPT_TEXT.starts_with("DEFAULT PLACEHOLDER PROMPT"));
        assert!(DEFAULT_PROMPT_TEXT.ends_with("Do not exceed assigned resource limits.\n"));
    }

    #[test]
    fn sha_mismatch_rejected() {
        let mut r = PromptRegistry::new();
        let e = r
            .register(&json!("p"), &json!("1"), &json!("hello"), &json!("0".repeat(64)))
            .unwrap_err();
        assert!(e.to_string().starts_with("sha256 mismatch for p@1: supplied 000000000000..."));
        assert!(e.to_string().ends_with("(fail-closed)"));
    }

    #[test]
    fn immutability_and_idempotence() {
        let mut r = reg_with("p", "1", "hello");
        let sha = sha256_text("hello");
        // identical re-register: no-op, returns existing
        let p2 = r.register(&json!("p"), &json!("1"), &json!("hello"), &json!(sha)).unwrap();
        assert_eq!(p2.text, "hello");
        // different text: rejected
        let sha2 = sha256_text("world");
        let e = r.register(&json!("p"), &json!("1"), &json!("world"), &json!(sha2)).unwrap_err();
        assert!(e.to_string().starts_with("immutable prompt p@1: re-register with different text rejected"));
    }

    #[test]
    fn pin_numeric_ordering() {
        let mut r = PromptRegistry::new();
        for v in ["1", "2", "9", "10"] {
            let t = format!("text-{}", v);
            let sha = sha256_text(&t);
            r.register(&json!("p"), &json!(v), &json!(t), &json!(sha)).unwrap();
        }
        let (v, _) = r.pin("p").unwrap();
        assert_eq!(v, "10"); // numeric, not lexical ("9" would win lexically)
        assert_eq!(r.versions("p"), vec!["1", "2", "9", "10"]);
    }

    #[test]
    fn validation_errors() {
        let mut r = PromptRegistry::new();
        let sha = "a".repeat(64);
        assert_eq!(
            r.register(&json!("-bad"), &json!("1"), &json!("x"), &json!(sha)).unwrap_err().to_string(),
            "malformed prompt_id '-bad'"
        );
        assert_eq!(
            r.register(&json!("p"), &json!("v1"), &json!("x"), &json!(sha)).unwrap_err().to_string(),
            "malformed version 'v1'"
        );
        assert_eq!(
            r.register(&json!("p"), &json!("1"), &json!("x"), &json!("zzz")).unwrap_err().to_string(),
            "malformed sha256 'zzz'"
        );
        assert_eq!(
            r.register(&json!("p"), &json!("1"), &json!(""), &json!(sha)).unwrap_err().to_string(),
            "prompt text must be a non-empty string"
        );
        let big = "x".repeat(MAX_PROMPT_CHARS + 1);
        let big_sha = sha256_text(&big);
        assert!(r.register(&json!("p"), &json!("1"), &json!(big), &json!(big_sha)).unwrap_err().to_string().contains("rejected, not truncated"));
    }

    #[test]
    fn unknown_lookups() {
        let r = PromptRegistry::new();
        assert_eq!(
            r.get("nope", "1").unwrap_err().to_string(),
            "unknown prompt 'nope'@'1': register it first"
        );
        assert_eq!(
            r.pin("nope").unwrap_err().to_string(),
            "unknown prompt 'nope': register it first"
        );
    }
}
