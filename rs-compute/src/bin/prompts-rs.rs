//! prompts-rs: prompts registry CLI (port of compute/pipeline/prompts.py).
//!
//! JSONL op protocol on stdin, one JSON result line per op on stdout.
//! Ops:
//!   {"op":"register","prompt_id":"..","version":"..","text":"..","sha256":".."}
//!   {"op":"get","prompt_id":"..","version":".."}
//!   {"op":"pin","prompt_id":".."}
//!   {"op":"versions","prompt_id":".."}
//!   {"op":"ids"}
//!   {"op":"verify_index","path":".."}
//! Result: {"ok":true,"result":..} or {"ok":false,"error":".."}.
//! Error strings match the Python originals byte-for-byte. For KeyError
//! paths (get/pin), Python str(exc) adds quotes; the differential driver
//! normalizes via exc.args[0], so the wire format carries the raw message.

use rs_compute::prompts::PromptRegistry;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

fn main() {
    let mut registry = PromptRegistry::new();
    let stdin = std::io::stdin();
    for line in BufReader::new(stdin.lock()).lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let op: Value = serde_json::from_str(&line).unwrap();
        let null = Value::Null;
        let out = match op.get("op").and_then(Value::as_str) {
            Some("register") => {
                let pid = op.get("prompt_id").unwrap_or(&null);
                let ver = op.get("version").unwrap_or(&null);
                let text = op.get("text").unwrap_or(&null);
                let sha = op.get("sha256").unwrap_or(&null);
                match registry.register(pid, ver, text, sha) {
                    Ok(p) => json!({"ok": true, "result": {
                        "prompt_id": p.prompt_id, "version": p.version,
                        "text": p.text, "sha256": p.sha256,
                    }}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("get") => {
                let pid = op.get("prompt_id").and_then(Value::as_str).unwrap_or("");
                let ver = op.get("version").and_then(Value::as_str).unwrap_or("");
                match registry.get(pid, ver) {
                    Ok(t) => json!({"ok": true, "result": t}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("pin") => {
                let pid = op.get("prompt_id").and_then(Value::as_str).unwrap_or("");
                match registry.pin(pid) {
                    Ok((v, s)) => json!({"ok": true, "result": [v, s]}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("versions") => {
                let pid = op.get("prompt_id").and_then(Value::as_str).unwrap_or("");
                json!({"ok": true, "result": registry.versions(pid)})
            }
            Some("ids") => json!({"ok": true, "result": registry.prompt_ids()}),
            Some("verify_index") => {
                let p = PathBuf::from(op.get("path").and_then(Value::as_str).unwrap_or(""));
                json!({"ok": true, "result": registry.verify_disk_index(&p)})
            }
            other => json!({"ok": false, "error": format!("unknown op {:?}", other)}),
        };
        println!("{}", out);
    }
}
