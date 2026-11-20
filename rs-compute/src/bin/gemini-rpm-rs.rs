//! gemini-rpm-rs: deterministic Gemini rate limiter CLI
//! (port of compute/adapters/gemini_rpm.py).
//!
//! Usage: gemini-rpm-rs --state <path>
//! JSONL op protocol on stdin, one JSON result line per op on stdout.
//! Ops:
//!   {"op":"acquire","n":1,"now":1234.5}
//!   {"op":"peek","now":1234.5}
//!   {"op":"set_limit","rpm":5,"reason":"..","now":1234.5}
//!   {"op":"reset"}
//! Result: {"ok":true,"result":..} or {"ok":false,"error":".."}.
//! "now" is injectable for deterministic differential testing, mirroring
//! the Python `now` parameter.

use rs_compute::gemini_rpm;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::OnceLock;

fn now_re() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| {
        regex::Regex::new(r#""now"\s*:\s*(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)"#).unwrap()
    })
}

/// Extract the raw `now` literal and parse with Rust std (correctly
/// rounded). serde_json's float parser is NOT correctly rounded on some
/// 17-digit decimals (proven 2026-10-10: "7273.0009999999975" -> 1 ulp low
/// vs Python and Rust std), which would poison differential inputs.
fn extract_now(line: &str) -> f64 {
    now_re()
        .captures(line)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .unwrap_or(0.0)
}

fn main() {
    let mut state: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--state" {
            state = args.next().map(PathBuf::from);
        }
    }
    let state = state.expect("--state <path> required");
    let stdin = std::io::stdin();
    for line in BufReader::new(stdin.lock()).lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let op: Value = serde_json::from_str(&line).unwrap();
        let now = extract_now(&line);
        let out = match op.get("op").and_then(Value::as_str) {
            Some("acquire") => {
                let n = op.get("n").and_then(Value::as_f64).unwrap_or(1.0);
                match gemini_rpm::acquire(&state, n, now) {
                    Ok((ok, view)) => json!({"ok": true, "result": [ok, view]}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("peek") => json!({"ok": true, "result": gemini_rpm::peek(&state, now)}),
            Some("set_limit") => {
                let rpm = op
                    .get("rpm")
                    .and_then(Value::as_i64)
                    .or_else(|| op.get("rpm").and_then(Value::as_u64).map(|u| u as i64))
                    .unwrap_or(10);
                let reason = op.get("reason").and_then(Value::as_str).unwrap_or("");
                match gemini_rpm::set_rpm_limit(&state, rpm, reason, now) {
                    Ok(view) => json!({"ok": true, "result": view}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("reset") => {
                gemini_rpm::reset(&state);
                json!({"ok": true, "result": {"reset": true}})
            }
            // Test seam (mirrors the Python driver's corrupt op): write
            // garbage so the next load falls back to defaults.
            Some("corrupt") => {
                if std::fs::write(&state, "{not json").is_ok() {
                    json!({"ok": true, "result": {"corrupted": true}})
                } else {
                    json!({"ok": false, "error": "corrupt write failed"})
                }
            }
            other => json!({"ok": false, "error": format!("unknown op {:?}", other)}),
        };
        println!("{}", out);
    }
}
