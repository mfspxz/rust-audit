//! goaltypes-rs: goal-type registry CLI (port of compute/pipeline/goaltypes.py).
//!
//! JSONL op protocol on stdin, one JSON result line per op on stdout.
//! Ops:
//!   {"op":"register","type_id":..,"subdivisible":..,"description":..}
//!   {"op":"get","type_id":".."}
//!   {"op":"types"}
//! Result: {"ok":true,"result":..} or {"ok":false,"error":".."}.
//! Error strings match the Python originals byte-for-byte. For get(),
//! Python raises KeyError whose str() adds quotes; the driver normalizes
//! via exc.args[0], so the wire format carries the raw message.

use rs_compute::goaltypes::GoalTypeRegistry;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};

fn goal_to_json(g: &rs_compute::goaltypes::GoalType) -> Value {
    json!({
        "type_id": g.type_id,
        "subdivisible": g.subdivisible,
        "description": g.description,
    })
}

fn main() {
    let mut registry = GoalTypeRegistry::new();
    let stdin = std::io::stdin();
    for line in BufReader::new(stdin.lock()).lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let op: Value = serde_json::from_str(&line).unwrap();
        let out = match op.get("op").and_then(Value::as_str) {
            Some("register") => {
                let tid = op.get("type_id").unwrap_or(&Value::Null);
                let sub = op.get("subdivisible").unwrap_or(&Value::Null);
                let desc = op.get("description").unwrap_or(&Value::Null);
                match registry.register_value(tid, sub, desc) {
                    Ok(g) => json!({"ok": true, "result": goal_to_json(&g)}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("get") => {
                let tid = op.get("type_id").and_then(Value::as_str).unwrap_or("");
                match registry.get(tid) {
                    Ok(g) => json!({"ok": true, "result": goal_to_json(g)}),
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Some("types") => {
                let ts: Vec<Value> = registry.types().iter().map(|g| goal_to_json(g)).collect();
                json!({"ok": true, "result": ts})
            }
            other => json!({"ok": false, "error": format!("unknown op {:?}", other)}),
        };
        println!("{}", out);
    }
}
