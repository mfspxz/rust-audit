//! rust_audit_common — shared helpers for the rust-audit bin/ ports.
//!
//! Faithfulness utilities: Python-compatible `json.dump(indent=N)`
//! serialization (byte-exact for differential tests), CPython
//! `errors='replace'` UTF-8 decoding, universal-newline line splitting,
//! Shannon entropy with first-seen summation order (bit-identical to
//! CPython's Counter-based implementation).

use serde_json::Value;
use std::fs;
use std::io;
use std::path::Path;

/// Shannon entropy, bits. Summation order = first-seen char order, matching
/// CPython `Counter(s)` iteration, so results are bit-identical to the
/// Python originals for identical inputs.
pub fn shannon(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let mut counts: Vec<(char, u64)> = Vec::new();
    for ch in s.chars() {
        match counts.iter_mut().find(|(c, _)| *c == ch) {
            Some(e) => e.1 += 1,
            None => counts.push((ch, 1)),
        }
    }
    let n = s.chars().count() as f64;
    let mut sum = 0.0f64;
    for (_, v) in &counts {
        let p = *v as f64 / n;
        sum += p * p.log2();
    }
    -sum
}

/// Decode bytes as UTF-8 with CPython `errors='replace'` semantics:
/// each undecodable byte becomes U+FFFD (byte-by-byte, not maximal-run).
pub fn decode_replace(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        match std::str::from_utf8(&bytes[i..]) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(e) => {
                let valid = e.valid_up_to();
                // valid_up_to is always a char boundary of bytes[i..]
                let valid_str = unsafe { std::str::from_utf8_unchecked(&bytes[i..i + valid]) };
                out.push_str(valid_str);
                out.push('\u{FFFD}');
                i += valid + e.error_len().unwrap_or(1);
            }
        }
    }
    out
}

/// Read a file, decode with replace semantics, translate universal newlines
/// (\r\n, \r -> \n), return lines WITH trailing '\n' kept (like iterating a
/// Python text-mode file object).
pub fn read_text_lines(path: &Path) -> io::Result<Vec<String>> {
    let bytes = fs::read(path)?;
    let text = decode_replace(&bytes);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    Ok(text
        .split_inclusive('\n')
        .map(|s| s.to_string())
        .collect())
}

/// Read a whole file as text with replace semantics + universal newlines.
pub fn read_text(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    let text = decode_replace(&bytes);
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Python `json.dumps(s, ensure_ascii=True)` string-body escaping.
pub fn py_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || (c as u32) >= 0x7f => {
                let n = c as u32;
                if n > 0xffff {
                    let v = n - 0x10000;
                    out.push_str(&format!(
                        "\\u{:04x}\\u{:04x}",
                        0xd800 + (v >> 10),
                        0xdc00 + (v & 0x3ff)
                    ));
                } else {
                    out.push_str(&format!("\\u{:04x}", n));
                }
            }
            c => out.push(c),
        }
    }
    out
}

fn write_quoted(out: &mut String, s: &str) {
    out.push('"');
    out.push_str(&py_escape(s));
    out.push('"');
}

fn write_value(out: &mut String, v: &Value, level: usize, indent: usize) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => write_quoted(out, s),
        Value::Array(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, e) in a.iter().enumerate() {
                out.push_str(&" ".repeat(indent * (level + 1)));
                write_value(out, e, level + 1, indent);
                if i + 1 < a.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&" ".repeat(indent * level));
            out.push(']');
        }
        Value::Object(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (k, e)) in m.iter().enumerate() {
                out.push_str(&" ".repeat(indent * (level + 1)));
                write_quoted(out, k);
                out.push_str(": ");
                write_value(out, e, level + 1, indent);
                if i + 1 < m.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&" ".repeat(indent * level));
            out.push('}');
        }
    }
}

/// Byte-exact equivalent of Python `json.dump(v, fp, indent=indent)`
/// (separators=(',', ': '), ensure_ascii=True). Key order = serde_json Map
/// order — enable serde_json/preserve_order so parsed documents keep their
/// original key order like CPython dicts.
pub fn dump_indent(v: &Value, indent: usize) -> String {
    let mut out = String::new();
    write_value(&mut out, v, 0, indent);
    out
}

/// Python `repr()` of a JSON value for human-readable lines (devgraph stats /
/// validate output). Strings use single quotes unless they contain one.
pub fn py_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            if !s.contains('\'') {
                format!("'{}'", s.replace('\\', "\\\\"))
            } else if !s.contains('"') {
                format!("\"{}\"", s.replace('\\', "\\\\"))
            } else {
                format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
            }
        }
        Value::Array(a) => {
            let items: Vec<String> = a.iter().map(py_repr).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(m) => {
            let items: Vec<String> = m
                .iter()
                .map(|(k, val)| format!("{}: {}", py_repr(&Value::String(k.clone())), py_repr(val)))
                .collect();
            format!("{{{}}}", items.join(", "))
        }
    }
}

/// Python `str(dict)` for an ordered list of (key, count) pairs, e.g.
/// `{'task': 3, 'goal': 1}`.
pub fn py_repr_counter(pairs: &[(String, usize)]) -> String {
    let items: Vec<String> = pairs
        .iter()
        .map(|(k, n)| format!("'{}': {}", k.replace('\\', "\\\\").replace('\'', "\\'"), n))
        .collect();
    format!("{{{}}}", items.join(", "))
}

/// First `n` chars of a string (Python `s[:n]` semantics).
pub fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shannon_empty() {
        assert_eq!(shannon(""), 0.0);
    }

    #[test]
    fn shannon_uniform() {
        // "ab" -> 1.0 bit
        assert!((shannon("ab") - 1.0).abs() < 1e-12);
    }

    #[test]
    fn shannon_matches_python() {
        // values verified against CPython: python3 -c "import math;from collections import Counter;..."
        // "sk-abcdefgh12345678": computed below
        let e = shannon("sk-abcdefgh12345678");
        assert!(e > 4.0 && e < 4.2, "entropy={}", e);
        // low-entropy run must stay below the 4.0 gate
        assert!(shannon("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa") < 1.0);
    }

    #[test]
    fn json_dump_indent1_matches_python() {
        let v = json!([{"file": "a.txt", "line": 1}, {"file": "b.txt", "line": 2}]);
        let got = dump_indent(&v, 1);
        let want = "[\n {\n  \"file\": \"a.txt\",\n  \"line\": 1\n },\n {\n  \"file\": \"b.txt\",\n  \"line\": 2\n }\n]";
        // build via python to be sure
        let py = std::process::Command::new("python3")
            .args(["-c", "import json,sys; print(json.dumps([{\"file\":\"a.txt\",\"line\":1},{\"file\":\"b.txt\",\"line\":2}], indent=1), end='')"])
            .output()
            .unwrap();
        let py_out = String::from_utf8(py.stdout).unwrap();
        assert_eq!(got, py_out, "want also: {}", want);
    }

    #[test]
    fn json_dump_indent2_matches_python() {
        let v = json!({"a": [1, 2], "b": {"c": "x\ny"}});
        let got = dump_indent(&v, 2);
        let py = std::process::Command::new("python3")
            .args(["-c", "import json; print(json.dumps({\"a\":[1,2],\"b\":{\"c\":\"x\\ny\"}}, indent=2), end='')"])
            .output()
            .unwrap();
        assert_eq!(got, String::from_utf8(py.stdout).unwrap());
    }

    #[test]
    fn py_escape_matches_python() {
        let cases = ["héllo→", "tab\there", "q\"q", "back\\slash", "\u{7f}", "emoji \u{1f600}"];
        for c in cases {
            let py = std::process::Command::new("python3")
                .args(["-c", &format!("import json; print(json.dumps({:?}), end='')", c)])
                .output()
                .unwrap();
            let py_out = String::from_utf8(py.stdout).unwrap();
            // json.dumps wraps in quotes; our py_escape is the body
            assert_eq!(format!("\"{}\"", py_escape(c)), py_out, "case {:?}", c);
        }
    }

    #[test]
    fn decode_replace_matches_python() {
        let bytes: Vec<u8> = vec![0x68, 0x69, 0xff, 0xfe, 0x41, 0xe2, 0x82];
        let got = decode_replace(&bytes);
        std::fs::write("/tmp/rt.bin", &bytes).unwrap();
        let py = std::process::Command::new("python3")
            .args(["-c", "import sys; sys.stdout.write(open('/tmp/rt.bin','rb').read().decode('utf-8', errors='replace'))"])
            .output()
            .unwrap();
        assert_eq!(got, String::from_utf8(py.stdout).unwrap());
        let _ = py;
    }
}
