//! Port of compute/adapters/gemini_rpm.py.
//!
//! Deterministic Gemini rate limiter — 10 RPM hard ceiling. Token bucket:
//! capacity 10, refill 10/minute, persisted to disk so it survives across
//! processes. Cross-process safe via an exclusive file lock (fs2, mirroring
//! the Python fcntl.flock).
//!
//! Measured 2026-10-08: 5 rapid sequential calls to gemini-3.8-flash (2s
//! spacing) -> 4x HTTP 200, 5th -> HTTP 503. The nominal free-tier 15 RPM is
//! NOT what the wire demonstrated, so the ceiling is conservatively 10.
//! If the endpoint reports a lower limit, obey the lower limit.

use crate::py_round;
use fs2::FileExt;
use serde_json::{json, Value};
use std::fs::OpenOptions;
use std::io::Read;
use std::path::Path;

pub const DEFAULT_RPM: i64 = 10;

#[derive(Debug)]
pub struct RpmError(pub String);

impl std::fmt::Display for RpmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for RpmError {}

/// Load state, tolerating missing/corrupt files (defaults like Python).
fn load(path: &Path, now: f64) -> Value {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| default_state(now)),
        Err(_) => default_state(now),
    }
}

fn default_state(now: f64) -> Value {
    json!({"tokens": DEFAULT_RPM as f64, "last_refill": now, "rpm_limit": DEFAULT_RPM})
}

fn get_f64(state: &Value, key: &str, dflt: f64) -> f64 {
    state.get(key).and_then(Value::as_f64).unwrap_or(dflt)
}

fn get_i64(state: &Value, key: &str, dflt: i64) -> i64 {
    state
        .get(key)
        .and_then(|v| v.as_i64().or_else(|| v.as_u64().map(|u| u as i64)))
        .unwrap_or(dflt)
}

/// Refill the bucket as of `now` (mutates state in place, like Python).
fn refill(state: &mut Value, now: f64) {
    let rpm = get_i64(state, "rpm_limit", DEFAULT_RPM) as f64;
    let last = get_f64(state, "last_refill", now);
    let elapsed_min = ((now - last) / 60.0).max(0.0);
    let tokens = get_f64(state, "tokens", rpm);
    state["tokens"] = json!((rpm).min(tokens + elapsed_min * rpm));
    state["last_refill"] = json!(now);
}

fn state_view(state: &Value, now: f64) -> Value {
    let rpm = get_i64(state, "rpm_limit", DEFAULT_RPM);
    let tokens = get_f64(state, "tokens", rpm as f64);
    let wait_s = if tokens >= 1.0 {
        0.0
    } else {
        (1.0 - tokens) / (rpm as f64 / 60.0)
    };
    json!({
        "rpm_limit": rpm,
        "tokens_available": py_round(tokens, 2),
        "retry_after_s": py_round(wait_s, 2),
        "observed_at": now,
    })
}

fn save(state: &Value, path: &Path) -> Result<(), RpmError> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string(state).unwrap())
        .map_err(|e| RpmError(format!("state write failed: {}", e)))?;
    std::fs::rename(&tmp, path).map_err(|e| RpmError(format!("state rename failed: {}", e)))?;
    Ok(())
}

/// Take n tokens if available. Returns (acquired, view).
/// Mirrors Python: opens state file (creating it), takes an exclusive lock,
/// refills, and SAVES the refilled state in both the success and failure paths.
pub fn acquire(path: &Path, n: f64, now: f64) -> Result<(bool, Value), RpmError> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| RpmError(format!("state open failed: {}", e)))?;
    file.lock_exclusive()
        .map_err(|e| RpmError(format!("lock failed: {}", e)))?;
    let mut text = String::new();
    (&file)
        .read_to_string(&mut text)
        .map_err(|e| RpmError(format!("state read failed: {}", e)))?;
    let mut state: Value =
        serde_json::from_str(&text).unwrap_or_else(|_| default_state(now));
    if text.trim().is_empty() {
        state = default_state(now);
    }
    refill(&mut state, now);
    let tokens = get_f64(&state, "tokens", 0.0);
    let ok = tokens >= n;
    if ok {
        state["tokens"] = json!(tokens - n);
    }
    save(&state, path)?;
    let view = state_view(&state, now);
    file.unlock().ok();
    Ok((ok, view))
}

/// Current view without taking tokens and without saving (like Python peek).
pub fn peek(path: &Path, now: f64) -> Value {
    let state = load(path, now);
    let mut s = state;
    refill(&mut s, now);
    state_view(&s, now)
}

/// Lower (or raise) the RPM ceiling. Returns the fresh peek view.
/// Mirrors Python: no lock, limit_reason/limit_set_at recorded, save, peek.
pub fn set_rpm_limit(path: &Path, rpm: i64, reason: &str, now: f64) -> Result<Value, RpmError> {
    let mut state = load(path, now);
    let limit = rpm.max(1);
    let tokens = get_f64(&state, "tokens", limit as f64);
    state["rpm_limit"] = json!(limit);
    state["tokens"] = json!(tokens.min(limit as f64));
    state["limit_reason"] = json!(reason);
    state["limit_set_at"] = json!(now);
    save(&state, path)?;
    Ok(peek(path, now))
}

/// Remove the state file (test seam, mirrors reset_for_tests).
pub fn reset(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    static CTR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    fn tmp_state() -> PathBuf {
        let n = CTR.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("rpm-test-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(&d).unwrap();
        d.join("state.json")
    }

    #[test]
    fn fresh_bucket_acquires_up_to_capacity() {
        let p = tmp_state();
        reset(&p);
        let (ok, view) = acquire(&p, 10.0, 1000.0).unwrap();
        assert!(ok);
        assert_eq!(view["tokens_available"], json!(0.0));
        let (ok2, view2) = acquire(&p, 1.0, 1000.0).unwrap();
        assert!(!ok2);
        // wait: (1-0)/(10/60) = 6.0
        assert_eq!(view2["retry_after_s"], json!(6.0));
        reset(&p);
    }

    #[test]
    fn refill_over_time() {
        let p = tmp_state();
        reset(&p);
        acquire(&p, 10.0, 1000.0).unwrap();
        // 30s later: 5 tokens refilled
        let (ok, view) = acquire(&p, 5.0, 1030.0).unwrap();
        assert!(ok);
        assert_eq!(view["tokens_available"], json!(0.0));
        reset(&p);
    }

    #[test]
    fn set_limit_caps_tokens() {
        let p = tmp_state();
        reset(&p);
        let view = set_rpm_limit(&p, 5, "wire said so", 2000.0).unwrap();
        assert_eq!(view["rpm_limit"], json!(5));
        assert_eq!(view["tokens_available"], json!(5.0));
        reset(&p);
    }

    #[test]
    fn peek_does_not_consume() {
        let p = tmp_state();
        reset(&p);
        let v1 = peek(&p, 3000.0);
        let v2 = peek(&p, 3000.0);
        assert_eq!(v1["tokens_available"], v2["tokens_available"]);
        assert_eq!(v1["tokens_available"], json!(10.0));
        reset(&p);
    }

    #[test]
    fn corrupt_state_resets_to_default() {
        let p = tmp_state();
        std::fs::write(&p, "{not json").unwrap();
        let v = peek(&p, 4000.0);
        assert_eq!(v["tokens_available"], json!(10.0));
        reset(&p);
    }
}
