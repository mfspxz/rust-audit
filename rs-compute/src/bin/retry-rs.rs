//! retry-rs: fixed retry rules CLI (port of compute/pipeline/retry.py).
//!
//! JSONL op protocol on stdin, one JSON result line per op on stdout.
//! Ops:
//!   {"op":"next_action","class":"RETRYABLE","attempt":1,"tier":2}
//!   {"op":"backoff","class":"RETRYABLE","attempt":1,"tier":3}
//!   {"op":"write_letter","task_id":"..","tier":2,"class":"..","attempts":5,
//!    "reason":"..","path":"..","ts":"2026-10-10T00:00:00Z"}
//!   {"op":"read_letters","path":".."}
//! Result: {"ok":true,"result":..} or {"ok":false,"error":".."}.
//! Error strings match the Python originals byte-for-byte.

use rs_compute::retry;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

fn main() {
    let stdin = std::io::stdin();
    for line in BufReader::new(stdin.lock()).lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let op: Value = serde_json::from_str(&line).unwrap();
        let null = Value::Null;
        let class = op.get("class").unwrap_or(&null);
        let attempt = op.get("attempt").unwrap_or(&null);
        let tier = op.get("tier").unwrap_or(&null);
        let out = match op.get("op").and_then(Value::as_str) {
            Some("next_action") => match retry::next_action(class, attempt, tier) {
                Ok(a) => json!({"ok": true, "result": a}),
                Err(e) => json!({"ok": false, "error": e.to_string()}),
            },
            Some("backoff") => match retry::backoff_for(class, attempt, tier) {
                Ok(b) => json!({"ok": true, "result": b}),
                Err(e) => json!({"ok": false, "error": e.to_string()}),
            },
            Some("write_letter") => {
                let task_id = op.get("task_id").and_then(Value::as_str).unwrap_or("");
                let attempts = op.get("attempts").unwrap_or(&null);
                let reason = op.get("reason").and_then(Value::as_str).unwrap_or("");
                let path = PathBuf::from(op.get("path").and_then(Value::as_str).unwrap_or(""));
                let ts = op.get("ts").and_then(Value::as_str).unwrap_or("");
                match retry::write_dead_letter(task_id, tier, class, attempts, reason, &path, ts) {
                    Ok(rec) => json!({"ok": true, "result": rec}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("read_letters") => {
                let path = PathBuf::from(op.get("path").and_then(Value::as_str).unwrap_or(""));
                match retry::read_dead_letters(&path) {
                    Ok(ls) => json!({"ok": true, "result": ls}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            other => json!({"ok": false, "error": format!("unknown op {:?}", other)}),
        };
        println!("{}", out);
    }
}
