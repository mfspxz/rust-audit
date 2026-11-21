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
    // CPython's builtin sum() uses Neumaier compensated summation; replicate
    // it so results are bit-identical to the Python originals.
    let mut sum = 0.0f64;
    let mut c = 0.0f64;
    for (_, v) in &counts {
        let p = *v as f64 / n;
        let x = p * p.log2();
        let t = sum + x;
        if sum.abs() >= x.abs() {
            c += (sum - t) + x;
        } else {
            c += (x - t) + sum;
        }
        sum = t;
    }
    -(sum + c)
}

/// Decode bytes as UTF-8 with CPython `errors='replace'` semantics.
/// Manual decoder mirroring CPython's unicode_decode_utf8 replace behavior
/// (probed 2026-10-10):
/// - unexpected continuation byte / invalid start byte -> one U+FFFD, advance 1
/// - broken continuation (e2 82 58) -> one U+FFFD, consume start + valid
///   continuations (2 bytes), continue at the bad byte
/// - truncated tail (e2 82 at end) -> one U+FFFD, consume the rest
/// - complete but invalid sequence (surrogate ed a0 80) -> U+FFFD per byte
pub fn decode_replace(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    let n = bytes.len();
    while i < n {
        let b = bytes[i];
        if b < 0x80 {
            out.push(b as char);
            i += 1;
        } else if b < 0xC0 {
            out.push('\u{FFFD}'); // stray continuation
            i += 1;
        } else if b < 0xC2 || b >= 0xF5 {
            out.push('\u{FFFD}'); // invalid start: C0, C1, F5..FF
            i += 1;
        } else {
            let need = if b < 0xE0 { 2 } else if b < 0xF0 { 3 } else { 4 };
            let mut j = i + 1;
            while j - i < need && j < n && (0x80..0xC0).contains(&bytes[j]) {
                j += 1;
            }
            if j - i < need {
                // incomplete sequence
                out.push('\u{FFFD}');
                i = if j == n { n } else { j };
            } else {
                // complete sequence: validate the code point
                let cp: u32 = match need {
                    2 => ((b as u32 & 0x1F) << 6) | (bytes[i + 1] as u32 & 0x3F),
                    3 => {
                        ((b as u32 & 0x0F) << 12)
                            | ((bytes[i + 1] as u32 & 0x3F) << 6)
                            | (bytes[i + 2] as u32 & 0x3F)
                    }
                    _ => {
                        ((b as u32 & 0x07) << 18)
                            | ((bytes[i + 1] as u32 & 0x3F) << 12)
                            | ((bytes[i + 2] as u32 & 0x3F) << 6)
                            | (bytes[i + 3] as u32 & 0x3F)
                    }
                };
                let min = match need {
                    2 => 0x80,
                    3 => 0x800,
                    _ => 0x10000,
                };
                let valid =
                    cp >= min && cp <= 0x10FFFF && !(0xD800..0xE000).contains(&cp);
                if valid {
                    out.push(char::from_u32(cp).unwrap());
                    i = j;
                } else {
                    out.push('\u{FFFD}');
                    i += 1; // reprocess the rest byte-by-byte
                }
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
        for s in [
            "sk-abcdefgh12345678",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "task-declared",
            "run-20261010T193500Z.123456-7890-ab12cd34",
            "xY9_~qW./=zZ0-+pL",
        ] {
            let py = std::process::Command::new("python3")
                .args([
                    "-c",
                    "import math,sys; from collections import Counter\n\
                     s=sys.argv[1]; c=Counter(s); n=len(s)\n\
                     print(repr(-sum((v/n)*math.log2(v/n) for v in c.values())))",
                    s,
                ])
                .output()
                .unwrap();
            let py_e: f64 = String::from_utf8(py.stdout)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let got = shannon(s);
            assert!(
                got == py_e,
                "shannon({:?}): rust={} python={}",
                s,
                got,
                py_e
            );
        }
        assert!(shannon("sk-abcdefgh12345678") > 4.0); // above the gate
        assert!(shannon("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa") < 4.0); // below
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
        let cases = [
            "héllo→",
            "tab\there",
            "q\"q",
            "back\\slash",
            "\u{7f}",
            "emoji \u{1f600}",
            "line\nbreak",
        ];
        for c in cases {
            let py = std::process::Command::new("python3")
                .args([
                    "-c",
                    "import json,sys; print(json.dumps(sys.argv[1]), end='')",
                    c,
                ])
                .output()
                .unwrap();
            let py_out = String::from_utf8(py.stdout).unwrap();
            assert_eq!(format!("\"{}\"", py_escape(c)), py_out, "case {:?}", c);
        }
    }

    #[test]
    fn decode_replace_matches_python() {
        let cases: Vec<Vec<u8>> = vec![
            vec![0x68, 0x69, 0xff, 0xfe, 0x41, 0xe2, 0x82],
            vec![0xe2],
            vec![0xe2, 0x82, 0x58],
            vec![0xed, 0xa0, 0x80],
            vec![0xc0, 0xaf],
            vec![0xff],
            vec![0x41, 0xe2, 0x82, 0x58, 0x42],
            vec![0xf0, 0x9f, 0x58],
            vec![0xe2, 0x82, 0xac],
            b"plain ascii".to_vec(),
            "héllo".as_bytes().to_vec(),
        ];
        for (i, bytes) in cases.iter().enumerate() {
            let got = decode_replace(bytes);
            let p = format!("/tmp/rt-{}.bin", i);
            std::fs::write(&p, bytes).unwrap();
            let py = std::process::Command::new("python3")
                .args([
                    "-c",
                    "import sys; sys.stdout.write(open(sys.argv[1],'rb').read().decode('utf-8', errors='replace'))",
                    &p,
                ])
                .output()
                .unwrap();
            assert_eq!(
                got,
                String::from_utf8(py.stdout).unwrap(),
                "case {}: {:02x?}",
                i,
                bytes
            );
        }
    }
}
