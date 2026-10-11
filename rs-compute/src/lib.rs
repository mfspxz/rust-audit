//! rs-compute: Rust ports of compute/ HIGH-score Python units.
//!
//! Each module is a faithful port of one Python module in
//! ~/workspace/compute/. Pure logic stays pure; error messages match the
//! Python originals byte-for-byte (differential tests prove it).

pub mod flags;
pub mod goaltypes;
pub mod gemini_rpm;
pub mod retry;
pub mod prompts;

/// Python `repr()` rendering for JSON values, used to reproduce Python
/// error messages exactly (e.g. `attempt: positive int required, got 'x'`).
pub fn py_repr(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => "None".to_string(),
        serde_json::Value::Bool(true) => "True".to_string(),
        serde_json::Value::Bool(false) => "False".to_string(),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else {
                // f64: mirror Python repr for the values that appear in error
                // messages (integral floats render "2.0").
                let f = n.as_f64().unwrap();
                if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 {
                    format!("{}.0", f as i64)
                } else {
                    format!("{}", f)
                }
            }
        }
        serde_json::Value::String(s) => format!("'{}'", s.replace('\'', "\\'")),
        serde_json::Value::Array(a) => {
            format!(
                "[{}]",
                a.iter().map(py_repr).collect::<Vec<_>>().join(", ")
            )
        }
        serde_json::Value::Object(o) => {
            format!(
                "{{{}}}",
                o.iter()
                    .map(|(k, v)| format!("'{}': {}", k, py_repr(v)))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    }
}

/// Python `round(x, ndigits)` semantics: round-half-to-EVEN on the binary
/// float value (matches CPython for the values in play).
pub fn py_round(x: f64, ndigits: u32) -> f64 {
    let m = 10f64.powi(ndigits as i32);
    let y = x * m;
    if !y.is_finite() {
        return x;
    }
    let f = y.floor();
    let d = y - f;
    let r = if d < 0.5 {
        f
    } else if d > 0.5 {
        f + 1.0
    } else if f % 2.0 == 0.0 {
        f
    } else {
        f + 1.0
    };
    // Preserve -0.0 like CPython: round(-0.0, 2) -> -0.0
    let out = r / m;
    if out == 0.0 && x.is_sign_negative() {
        -0.0
    } else {
        out
    }
}
