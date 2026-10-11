//! Port of compute/pipeline/retry.py (PIPE-009).
//!
//! Fixed retry rules for the compute pipeline. Deterministic, per-class,
//! tier-aware retry policy. No timers, no heuristics, no provider calls:
//! given a classified failure, an attempt number, and a tier, the outcome
//! is a pure function.
//!
//! Failure vocabulary (closed) maps 1:1 onto the worker.js failure taxonomy
//! ("distinct failures are never collapsed into 'failed'").
//!
//! Tier rule: a TIER-1 (kit) failure -> blocked, ALWAYS. Never silently
//! re-run the full-context developer.

use crate::py_repr;
use serde_json::{json, Value};
use std::path::Path;

pub const FAILURE_CLASSES: &[&str] = &[
    "RETRYABLE",
    "PERMANENT",
    "POLICY",
    "AUTH",
    "QUOTA",
    "CAPABILITY",
    "PROVIDER",
    "VERIFICATION_FAILURE",
];

/// Pipeline short name -> worker.js taxonomy name (1:1, never collapsed).
pub fn worker_taxonomy(class: &str) -> Option<&'static str> {
    match class {
        "RETRYABLE" => Some("RETRYABLE_FAILURE"),
        "PERMANENT" => Some("PERMANENT_FAILURE"),
        "POLICY" => Some("POLICY_FAILURE"),
        "AUTH" => Some("AUTH_FAILURE"),
        "QUOTA" => Some("QUOTA_FAILURE"),
        "CAPABILITY" => Some("CAPABILITY_FAILURE"),
        "PROVIDER" => Some("PROVIDER_FAILURE"),
        "VERIFICATION_FAILURE" => Some("VERIFICATION_FAILURE"),
        _ => None,
    }
}

pub const ACTIONS: &[&str] = &["retry_at_tail", "dead_letter", "blocked", "failed"];

pub const TERMINAL_STATES: &[&str] = &[
    "done",
    "failed",
    "blocked",
    "dead_letter",
    "explicitly_unresolved",
];

pub const MAX_ATTEMPTS: i64 = 5;

struct ClassPolicy {
    retryable: bool,
    backoff: [u64; 4],
    exhausted: &'static str,
    immediate: Option<&'static str>,
}

fn policy(class: &str) -> Option<ClassPolicy> {
    match class {
        "RETRYABLE" => Some(ClassPolicy {
            retryable: true,
            backoff: [30, 60, 120, 240],
            exhausted: "dead_letter",
            immediate: None,
        }),
        "QUOTA" => Some(ClassPolicy {
            retryable: true,
            backoff: [300, 900, 1800, 3600],
            exhausted: "dead_letter",
            immediate: None,
        }),
        "PROVIDER" => Some(ClassPolicy {
            retryable: true,
            backoff: [60, 180, 600, 1800],
            exhausted: "dead_letter",
            immediate: None,
        }),
        "VERIFICATION_FAILURE" => Some(ClassPolicy {
            retryable: true,
            backoff: [0, 0, 0, 0],
            exhausted: "dead_letter",
            immediate: None,
        }),
        "PERMANENT" => Some(ClassPolicy {
            retryable: false,
            backoff: [0, 0, 0, 0],
            exhausted: "failed",
            immediate: Some("failed"),
        }),
        "CAPABILITY" => Some(ClassPolicy {
            retryable: false,
            backoff: [0, 0, 0, 0],
            exhausted: "dead_letter",
            immediate: Some("dead_letter"),
        }),
        "POLICY" => Some(ClassPolicy {
            retryable: false,
            backoff: [0, 0, 0, 0],
            exhausted: "blocked",
            immediate: Some("blocked"),
        }),
        "AUTH" => Some(ClassPolicy {
            retryable: false,
            backoff: [0, 0, 0, 0],
            exhausted: "blocked",
            immediate: Some("blocked"),
        }),
        _ => None,
    }
}

fn classes_repr() -> String {
    format!(
        "({})",
        FAILURE_CLASSES
            .iter()
            .map(|c| format!("'{}'", c))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryError(pub String);

impl std::fmt::Display for RetryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for RetryError {}

fn check_class(class: &Value) -> Result<&str, RetryError> {
    match class {
        Value::String(s) if FAILURE_CLASSES.contains(&s.as_str()) => Ok(s.as_str()),
        _ => Err(RetryError(format!(
            "failure_class {} not in closed vocabulary {} — fail closed; the driver maps this to explicitly_unresolved",
            py_repr(class),
            classes_repr()
        ))),
    }
}

fn check_attempt(attempt: &Value) -> Result<i64, RetryError> {
    match attempt {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                if i >= 1 {
                    return Ok(i);
                }
            } else if let Some(u) = n.as_u64() {
                if u >= 1 {
                    return Ok(u as i64);
                }
            }
            Err(RetryError(format!(
                "attempt: positive int required, got {}",
                py_repr(attempt)
            )))
        }
        _ => Err(RetryError(format!(
            "attempt: positive int required, got {}",
            py_repr(attempt)
        ))),
    }
}

fn check_tier(tier: &Value, for_write: bool) -> Result<i64, RetryError> {
    // Python: `tier not in TIERS` where TIERS=(1,2,3) — LOOSE membership via
    // ==. bool is NOT excluded (True == 1 accepted); integral floats (2.0)
    // are accepted too (2.0 == 2). Unlike `attempt`, which is strictly int.
    let t: Option<i64> = match tier {
        Value::Bool(true) => Some(1),
        Value::Bool(false) => None,
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                (i == 1 || i == 2 || i == 3).then_some(i)
            } else if let Some(u) = n.as_u64() {
                (u == 1 || u == 2 || u == 3).then_some(u as i64)
            } else if let Some(f) = n.as_f64() {
                if f.is_finite() && f.fract() == 0.0 && (1.0..=3.0).contains(&f) {
                    Some(f as i64)
                } else {
                    None
                }
            } else {
                None
            }
        }
        _ => None,
    };
    match t {
        Some(i) => Ok(i),
        None => {
            let msg = format!("tier{} {} not in (1, 2, 3)", if for_write { "" } else { ":" }, py_repr(tier));
            Err(RetryError(if for_write {
                msg
            } else {
                format!("{} (no fourth tier)", msg)
            }))
        }
    }
}

fn check_class_write(class: &Value) -> Result<&str, RetryError> {
    // write_dead_letter's message differs from _check_args': no
    // "closed vocabulary" phrasing.
    match class {
        Value::String(s) if FAILURE_CLASSES.contains(&s.as_str()) => Ok(s.as_str()),
        _ => Err(RetryError(format!(
            "failure_class {} not in {}",
            py_repr(class),
            classes_repr()
        ))),
    }
}

/// Decide what happens after attempt `attempt` failed. Pure function:
/// no clock, no IO, no providers. attempt is the 1-based number of the
/// attempt that JUST FAILED.
///
/// Rules:
///   - tier 1 failure -> "blocked" always
///   - non-retryable classes -> their immediate terminal action on the FIRST failure
///   - retryable classes -> "retry_at_tail" while attempt < MAX_ATTEMPTS,
///     the class's exhausted action at MAX_ATTEMPTS.
pub fn next_action(
    failure_class: &Value,
    attempt: &Value,
    tier: &Value,
) -> Result<&'static str, RetryError> {
    let class = check_class(failure_class)?;
    let attempt = check_attempt(attempt)?;
    let tier = check_tier(tier, false)?;
    if tier == 1 {
        return Ok("blocked");
    }
    let p = policy(class).unwrap();
    if !p.retryable {
        return Ok(p.immediate.unwrap());
    }
    if attempt < MAX_ATTEMPTS {
        return Ok("retry_at_tail");
    }
    Ok(p.exhausted)
}

/// Deterministic backoff (seconds) before the retry of `attempt`.
/// attempt is the failed attempt number (1..MAX_ATTEMPTS-1); the delay
/// precedes attempt+1. Tier-1 and non-retryable classes have no retry, so
/// their backoff is 0 by definition. Pure function.
pub fn backoff_for(
    failure_class: &Value,
    attempt: &Value,
    tier: &Value,
) -> Result<u64, RetryError> {
    let class = check_class(failure_class)?;
    let attempt = check_attempt(attempt)?;
    let tier = check_tier(tier, false)?;
    if tier == 1 || attempt >= MAX_ATTEMPTS {
        return Ok(0);
    }
    Ok(policy(class).unwrap().backoff[(attempt - 1) as usize])
}

/// Append one canonical JSON line to the dead-letter file.
/// Returns the record as written. `ts` is injectable for deterministic
/// tests; empty -> current UTC "YYYY-MM-DDTHH:MM:SSZ".
pub fn write_dead_letter(
    task_id: &str,
    tier: &Value,
    failure_class: &Value,
    attempts: &Value,
    reason: &str,
    path: &Path,
    ts: &str,
) -> Result<Value, RetryError> {
    let class = check_class_write(failure_class)?.to_string();
    let _tier_i = check_tier(tier, true)?;
    // attempts and tier are written verbatim (Python does no validation or
    // coercion on attempts; tier=True accepted as 1 and written as true;
    // tier=2.0 accepted and written as 2.0).
    let ts = if ts.is_empty() {
        utc_now_iso()
    } else {
        ts.to_string()
    };
    let record = json!({
        "task_id": task_id,
        "tier": tier.clone(),
        "failure_class": class,
        "worker_taxonomy": worker_taxonomy(&class).unwrap(),
        "attempts": attempts.clone(),
        "max_attempts": MAX_ATTEMPTS,
        "terminal": "dead_letter",
        "reason": reason,
        "ts": ts,
    });
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| RetryError(format!("dead-letter open failed: {}", e)))?;
    // Canonical form: sorted keys, compact separators (matches Python
    // json.dumps(sort_keys=True, separators=(",", ":"))).
    let mut map: serde_json::Map<String, Value> =
        serde_json::from_value(record.clone()).unwrap();
    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.sort();
    let mut ordered = serde_json::Map::new();
    for k in keys {
        ordered.insert(k.clone(), map.remove(&k).unwrap());
    }
    writeln!(f, "{}", Value::Object(ordered))
        .map_err(|e| RetryError(format!("dead-letter write failed: {}", e)))?;
    Ok(record)
}

fn utc_now_iso() -> String {
    // Seconds since epoch -> civil date, no external crates.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, mo, d, h, mi, s) = civil_from_secs(secs);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, mo, d, h, mi, s)
}

fn civil_from_secs(secs: u64) -> (i64, u64, u64, u64, u64, u64) {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    // Howard Hinnant's civil_from_days
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Strict read of a dead-letter file (invalid line -> raise).
pub fn read_dead_letters(path: &Path) -> Result<Vec<Value>, RetryError> {
    if !path.exists() {
        return Ok(vec![]);
    }
    let text =
        std::fs::read_to_string(path).map_err(|e| RetryError(format!("read failed: {}", e)))?;
    let mut letters = vec![];
    for (ln, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(t)
            .map_err(|e| RetryError(format!("dead letters line {}: invalid JSON: {}", ln + 1, e)))?;
        if !v.is_object() {
            return Err(RetryError(format!(
                "dead letters line {}: object required",
                ln + 1
            )));
        }
        letters.push(v);
    }
    Ok(letters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(s: &str) -> Value {
        json!(s)
    }

    #[test]
    fn tier1_always_blocked() {
        for c in FAILURE_CLASSES {
            assert_eq!(
                next_action(&v(c), &json!(1), &json!(1)).unwrap(),
                "blocked"
            );
        }
    }

    #[test]
    fn retryable_table() {
        assert_eq!(next_action(&v("RETRYABLE"), &json!(1), &json!(2)).unwrap(), "retry_at_tail");
        assert_eq!(next_action(&v("RETRYABLE"), &json!(4), &json!(3)).unwrap(), "retry_at_tail");
        assert_eq!(next_action(&v("RETRYABLE"), &json!(5), &json!(2)).unwrap(), "dead_letter");
        // attempt > MAX_ATTEMPTS: Python returns exhausted too (attempt < 5 false)
        assert_eq!(next_action(&v("QUOTA"), &json!(9), &json!(2)).unwrap(), "dead_letter");
    }

    #[test]
    fn non_retryable_immediate() {
        assert_eq!(next_action(&v("PERMANENT"), &json!(1), &json!(2)).unwrap(), "failed");
        assert_eq!(next_action(&v("CAPABILITY"), &json!(1), &json!(3)).unwrap(), "dead_letter");
        assert_eq!(next_action(&v("POLICY"), &json!(1), &json!(2)).unwrap(), "blocked");
        assert_eq!(next_action(&v("AUTH"), &json!(3), &json!(2)).unwrap(), "blocked");
    }

    #[test]
    fn backoff_values() {
        assert_eq!(backoff_for(&v("RETRYABLE"), &json!(1), &json!(3)).unwrap(), 30);
        assert_eq!(backoff_for(&v("RETRYABLE"), &json!(4), &json!(3)).unwrap(), 240);
        assert_eq!(backoff_for(&v("QUOTA"), &json!(2), &json!(3)).unwrap(), 900);
        assert_eq!(backoff_for(&v("PROVIDER"), &json!(3), &json!(2)).unwrap(), 600);
        assert_eq!(backoff_for(&v("VERIFICATION_FAILURE"), &json!(1), &json!(2)).unwrap(), 0);
        assert_eq!(backoff_for(&v("RETRYABLE"), &json!(5), &json!(2)).unwrap(), 0);
        assert_eq!(backoff_for(&v("RETRYABLE"), &json!(1), &json!(1)).unwrap(), 0);
        assert_eq!(backoff_for(&v("PERMANENT"), &json!(1), &json!(2)).unwrap(), 0);
    }

    #[test]
    fn arg_validation_matches_python() {
        let e = next_action(&json!("BOGUS"), &json!(1), &json!(2)).unwrap_err();
        assert!(e.to_string().starts_with("failure_class 'BOGUS' not in closed vocabulary ("));
        assert!(e.to_string().contains("fail closed; the driver maps this to explicitly_unresolved"));

        let e = next_action(&v("RETRYABLE"), &json!(0), &json!(2)).unwrap_err();
        assert_eq!(e.to_string(), "attempt: positive int required, got 0");
        let e = next_action(&v("RETRYABLE"), &json!(true), &json!(2)).unwrap_err();
        assert_eq!(e.to_string(), "attempt: positive int required, got True");
        let e = next_action(&v("RETRYABLE"), &json!("x"), &json!(2)).unwrap_err();
        assert_eq!(e.to_string(), "attempt: positive int required, got 'x'");

        let e = next_action(&v("RETRYABLE"), &json!(1), &json!(4)).unwrap_err();
        assert_eq!(e.to_string(), "tier: 4 not in (1, 2, 3) (no fourth tier)");
        let e = next_action(&v("RETRYABLE"), &json!(1), &json!("x")).unwrap_err();
        assert_eq!(e.to_string(), "tier: 'x' not in (1, 2, 3) (no fourth tier)");
    }

    #[test]
    fn dead_letter_roundtrip() {
        let dir = std::env::temp_dir().join(format!("dl-test-a-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("dead-letter.jsonl");
        let _ = std::fs::remove_file(&p);
        let rec = write_dead_letter("t1", &json!(2), &v("RETRYABLE"), &json!(5),
            "gave up", &p, "2026-10-10T00:00:00Z").unwrap();
        assert_eq!(rec["terminal"], json!("dead_letter"));
        assert_eq!(rec["worker_taxonomy"], json!("RETRYABLE_FAILURE"));
        let letters = read_dead_letters(&p).unwrap();
        assert_eq!(letters.len(), 1);
        assert_eq!(letters[0]["task_id"], json!("t1"));
        // canonical line: sorted keys, compact
        let line = std::fs::read_to_string(&p).unwrap();
        assert!(line.starts_with("{\"attempts\":5,"));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn write_dead_letter_error_messages_differ_from_check_args() {
        let dir = std::env::temp_dir().join(format!("dl-test-c-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("dl.jsonl");
        // write_dead_letter class message: no "closed vocabulary" phrasing
        let e = write_dead_letter("t", &json!(2), &json!("BOGUS"), &json!(1), "r", &p, "ts")
            .unwrap_err();
        assert_eq!(
            e.to_string(),
            "failure_class 'BOGUS' not in ('RETRYABLE', 'PERMANENT', 'POLICY', 'AUTH', 'QUOTA', 'CAPABILITY', 'PROVIDER', 'VERIFICATION_FAILURE')"
        );
        // write_dead_letter tier message: no "(no fourth tier)" suffix
        let e = write_dead_letter("t", &json!(9), &v("RETRYABLE"), &json!(1), "r", &p, "ts")
            .unwrap_err();
        assert_eq!(e.to_string(), "tier 9 not in (1, 2, 3)");
        // tier=True accepted as tier 1 (Python: True == 1 in tuple membership)
        let rec = write_dead_letter("t", &json!(true), &v("RETRYABLE"), &json!(1), "r", &p, "ts")
            .unwrap();
        assert_eq!(rec["tier"], json!(true));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn tier_true_is_tier_one_in_next_action() {
        assert_eq!(
            next_action(&v("RETRYABLE"), &json!(1), &json!(true)).unwrap(),
            "blocked"
        );
        let e = next_action(&v("RETRYABLE"), &json!(1), &json!(false)).unwrap_err();
        assert_eq!(e.to_string(), "tier: False not in (1, 2, 3) (no fourth tier)");
    }

    #[test]
    fn read_dead_letters_strict() {
        let dir = std::env::temp_dir().join(format!("dl-test-b-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("dl.jsonl");
        let _ = std::fs::remove_file(&p);
        assert_eq!(read_dead_letters(&p).unwrap().len(), 0); // missing -> []
        std::fs::write(&p, "{\"a\":1}\n[1,2]\n").unwrap();
        let e = read_dead_letters(&p).unwrap_err();
        assert_eq!(e.to_string(), "dead letters line 2: object required");
        std::fs::write(&p, "{\"a\":1}\n{bad}\n").unwrap();
        let e = read_dead_letters(&p).unwrap_err();
        assert!(e.to_string().starts_with("dead letters line 2: invalid JSON: "));
        let _ = std::fs::remove_file(&p);
    }
}
