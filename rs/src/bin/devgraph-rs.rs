//! devgraph-rs — SOTA dev-graph toolkit (Rust port of bin/devgraph.py).
//!
//! Commands: init, add-node, add-edge, set-status, ready, blocked, stats,
//! validate. Graph lives at ~/workspace/goals/<slug>/hidden_files/dev-graph.json.
//!
//! Faithfulness: nodes/edges are kept as ordered JSON maps (unknown keys like
//! `evidence` survive round-trips); files are written with Python
//! `json.dump(indent=2)` byte-equivalence; assertion failures print
//! `AssertionError: <msg>` to stderr and exit 1 (CPython traceback
//! abbreviated); unknown commands exit 2 like argparse.

use chrono::Utc;
use rust_audit_common::{dump_indent, py_repr, py_repr_counter};
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::path::PathBuf;

const RELS: &[&str] = &[
    "part_of",
    "informs",
    "enables",
    "tests",
    "demos",
    "targets",
    "mitigates",
    "decides",
    "scheduled_for",
];
const TYPES: &[&str] = &[
    "goal", "track", "feature", "research", "design", "plan", "practice", "ktest", "benchmark",
    "query", "demo_beat", "schema_label", "decision", "risk", "deliverable", "milestone", "task",
    "epic",
];
const STATUSES: &[&str] = &["open", "in_progress", "done"];

fn home() -> String {
    env::var("HOME").unwrap_or_else(|_| ".".to_string())
}

fn graph_path(slug: &str) -> PathBuf {
    PathBuf::from(home())
        .join("workspace")
        .join("goals")
        .join(slug)
        .join("hidden_files")
        .join("dev-graph.json")
}

fn now_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%S%.6f+00:00").to_string()
}

fn load(slug: &str) -> Value {
    let content = fs::read_to_string(graph_path(slug)).unwrap_or_else(|e| {
        eprintln!("cannot read graph for {}: {}", slug, e);
        std::process::exit(1);
    });
    serde_json::from_str(&content).unwrap_or_else(|e| {
        eprintln!("cannot parse graph for {}: {}", slug, e);
        std::process::exit(1);
    })
}

fn save(slug: &str, d: &mut Value) {
    if let Some(obj) = d.as_object_mut() {
        obj.insert("last_updated".to_string(), Value::String(now_iso()));
    }
    fs::write(graph_path(slug), dump_indent(d, 2)).unwrap_or_else(|e| {
        eprintln!("cannot write graph for {}: {}", slug, e);
        std::process::exit(1);
    });
}

fn nodes(d: &Value) -> &[Value] {
    d.get("nodes").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[])
}

fn nodes_mut(d: &mut Value) -> &mut Vec<Value> {
    d.get_mut("nodes")
        .and_then(|v| v.as_array_mut())
        .expect("nodes is not an array")
}

fn edges(d: &Value) -> &[Value] {
    d.get("edges").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[])
}

fn edges_mut(d: &mut Value) -> &mut Vec<Value> {
    d.get_mut("edges")
        .and_then(|v| v.as_array_mut())
        .expect("edges is not an array")
}

fn get_str<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn assert_fail(msg: &str) -> ! {
    eprintln!("AssertionError: {}", msg);
    std::process::exit(1);
}

fn cmd_init(slug: &str, title: Option<&str>) {
    let p = graph_path(slug);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    if p.exists() {
        println!("exists: {}", p.display());
        return;
    }
    let mut root_node = Map::new();
    root_node.insert("id".to_string(), Value::String("goal-root".to_string()));
    root_node.insert(
        "label".to_string(),
        Value::String(title.unwrap_or(slug).to_string()),
    );
    root_node.insert("type".to_string(), Value::String("goal".to_string()));
    root_node.insert("status".to_string(), Value::String("open".to_string()));
    root_node.insert("owner".to_string(), Value::String("muse".to_string()));
    let mut d = Map::new();
    d.insert(
        "graph_id".to_string(),
        Value::String(format!("{}-dev-graph", slug)),
    );
    d.insert("nodes".to_string(), Value::Array(vec![Value::Object(root_node)]));
    d.insert("edges".to_string(), Value::Array(vec![]));
    d.insert("last_updated".to_string(), Value::String(String::new()));
    let mut v = Value::Object(d);
    save(slug, &mut v);
    println!("initialized {}", p.display());
}

fn cmd_add_node(slug: &str, nid: &str, label: &str, ntype: &str, owner: &str, status: &str) {
    if !TYPES.contains(&ntype) {
        assert_fail(&format!("unknown type {}", ntype));
    }
    if !STATUSES.contains(&status) {
        assert_fail(&format!("unknown status {}", status));
    }
    let mut d = load(slug);
    if nodes(&d).iter().any(|n| get_str(n, "id") == nid) {
        println!("node {} exists, skipping", nid);
        return;
    }
    let mut m = Map::new();
    m.insert("id".to_string(), Value::String(nid.to_string()));
    m.insert("label".to_string(), Value::String(label.to_string()));
    m.insert("type".to_string(), Value::String(ntype.to_string()));
    m.insert("status".to_string(), Value::String(status.to_string()));
    m.insert("owner".to_string(), Value::String(owner.to_string()));
    nodes_mut(&mut d).push(Value::Object(m));
    save(slug, &mut d);
    println!("added node {}", nid);
}

fn cmd_add_edge(slug: &str, frm: &str, rel: &str, to: &str) {
    if !RELS.contains(&rel) {
        assert_fail(&format!("unknown rel {} (closed vocabulary)", rel));
    }
    let mut d = load(slug);
    let ids: Vec<&str> = nodes(&d).iter().map(|n| get_str(n, "id")).collect();
    if !ids.contains(&frm) || !ids.contains(&to) {
        assert_fail("dangling edge");
    }
    if edges(&d).iter().any(|e| {
        get_str(e, "from") == frm && get_str(e, "rel") == rel && get_str(e, "to") == to
    }) {
        println!("edge exists, skipping");
        return;
    }
    let mut m = Map::new();
    m.insert("from".to_string(), Value::String(frm.to_string()));
    m.insert("rel".to_string(), Value::String(rel.to_string()));
    m.insert("to".to_string(), Value::String(to.to_string()));
    edges_mut(&mut d).push(Value::Object(m));
    save(slug, &mut d);
    println!("added edge {} -{}-> {}", frm, rel, to);
}

fn status_order(s: &str) -> usize {
    STATUSES.iter().position(|x| *x == s).unwrap_or(usize::MAX)
}

fn cmd_set_status(slug: &str, nid: &str, status: &str) {
    if !STATUSES.contains(&status) {
        assert_fail(&format!("unknown status {}", status));
    }
    let mut d = load(slug);
    let mut found = false;
    for n in nodes_mut(&mut d) {
        if get_str(n, "id") == nid {
            found = true;
            let old = get_str(n, "status").to_string();
            if status_order(status) < status_order(&old) {
                println!("REFUSED: backward transition {} -> {}", old, status);
                std::process::exit(1);
            }
            n.as_object_mut()
                .unwrap()
                .insert("status".to_string(), Value::String(status.to_string()));
            break;
        }
    }
    if !found {
        println!("unknown node {}", nid);
        std::process::exit(1);
    }
    save(slug, &mut d);
    println!("{} -> {}", nid, status);
}

fn pred_done(d: &Value, nid: &str) -> bool {
    let preds: Vec<&str> = edges(d)
        .iter()
        .filter(|e| get_str(e, "to") == nid && get_str(e, "rel") == "enables")
        .map(|e| get_str(e, "from"))
        .collect();
    preds
        .iter()
        .all(|p| nodes(d).iter().any(|n| get_str(n, "id") == *p && get_str(n, "status") == "done"))
}

fn cmd_ready(slug: &str) {
    let d = load(slug);
    let out: Vec<&Value> = nodes(&d)
        .iter()
        .filter(|n| {
            get_str(n, "status") == "open"
                && pred_done(&d, get_str(n, "id"))
                && !["goal", "milestone"].contains(&get_str(n, "type"))
        })
        .collect();
    for n in &out {
        println!("{} [{}] {}", get_str(n, "id"), get_str(n, "type"), get_str(n, "label"));
    }
    if out.is_empty() {
        println!("nothing ready");
    }
}

fn cmd_blocked(slug: &str) {
    let d = load(slug);
    let mut any = false;
    for n in nodes(&d) {
        let st = get_str(n, "status");
        if (st == "open" || st == "in_progress") && !pred_done(&d, get_str(n, "id")) {
            let preds: Vec<&str> = edges(&d)
                .iter()
                .filter(|e| {
                    get_str(e, "to") == get_str(n, "id")
                        && get_str(e, "rel") == "enables"
                        && !nodes(&d)
                            .iter()
                            .any(|x| get_str(x, "id") == get_str(e, "from") && get_str(x, "status") == "done")
                })
                .map(|e| get_str(e, "from"))
                .collect();
            println!(
                "{} [{}] waiting on: {}",
                get_str(n, "id"),
                st,
                preds.join(", ")
            );
            any = true;
        }
    }
    if !any {
        println!("nothing blocked");
    }
}

fn cmd_stats(slug: &str) {
    let d = load(slug);
    println!("nodes: {}, edges: {}", nodes(&d).len(), edges(&d).len());
    let mut by_type: Vec<(String, usize)> = Vec::new();
    for n in nodes(&d) {
        let t = get_str(n, "type").to_string();
        match by_type.iter_mut().find(|(k, _)| *k == t) {
            Some(e) => e.1 += 1,
            None => by_type.push((t, 1)),
        }
    }
    let mut by_status: Vec<(String, usize)> = Vec::new();
    for n in nodes(&d) {
        let t = get_str(n, "status").to_string();
        match by_status.iter_mut().find(|(k, _)| *k == t) {
            Some(e) => e.1 += 1,
            None => by_status.push((t, 1)),
        }
    }
    println!("by type: {}", py_repr_counter(&by_type));
    println!("by status: {}", py_repr_counter(&by_status));
}

fn cmd_validate(slug: &str) {
    let d = load(slug);
    let ids: Vec<&str> = nodes(&d).iter().map(|n| get_str(n, "id")).collect();
    let mut errs: Vec<String> = Vec::new();
    for e in edges(&d) {
        if !ids.contains(&get_str(e, "from")) || !ids.contains(&get_str(e, "to")) {
            errs.push(format!("dangling edge {}", py_repr(e)));
        }
        if !RELS.contains(&get_str(e, "rel")) {
            errs.push(format!("unknown rel {}", get_str(e, "rel")));
        }
    }
    for n in nodes(&d) {
        if !TYPES.contains(&get_str(n, "type")) {
            errs.push(format!("unknown type {} on {}", get_str(n, "type"), get_str(n, "id")));
        }
        if !STATUSES.contains(&get_str(n, "status")) {
            errs.push(format!("bad status {} on {}", get_str(n, "status"), get_str(n, "id")));
        }
    }
    if !errs.is_empty() {
        println!("{}", errs.join("\n"));
        std::process::exit(1);
    }
    println!("valid: {} nodes, {} edges", nodes(&d).len(), edges(&d).len());
}

fn usage() -> ! {
    eprintln!("usage: devgraph-rs [-h] [--title TITLE] [--owner OWNER] [--status STATUS] cmd args");
    eprintln!("devgraph-rs: error: argument cmd: invalid choice");
    std::process::exit(2);
}

fn main() {
    let argv: Vec<String> = env::args().skip(1).collect();
    let mut cmd: Option<String> = None;
    let mut args: Vec<String> = Vec::new();
    let mut title: Option<String> = None;
    let mut owner = "muse".to_string();
    let mut status = "open".to_string();
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        if a == "--title" || a == "--owner" || a == "--status" {
            if i + 1 >= argv.len() {
                usage();
            }
            match a.as_str() {
                "--title" => title = Some(argv[i + 1].clone()),
                "--owner" => owner = argv[i + 1].clone(),
                "--status" => status = argv[i + 1].clone(),
                _ => {}
            }
            i += 2;
        } else if let Some(v) = a.strip_prefix("--title=") {
            title = Some(v.to_string());
            i += 1;
        } else if let Some(v) = a.strip_prefix("--owner=") {
            owner = v.to_string();
            i += 1;
        } else if let Some(v) = a.strip_prefix("--status=") {
            status = v.to_string();
            i += 1;
        } else if a == "-h" || a == "--help" {
            println!("devgraph commands: init add-node add-edge set-status ready blocked stats validate");
            return;
        } else if a.starts_with('-') {
            usage();
        } else if cmd.is_none() {
            cmd = Some(a.clone());
            i += 1;
        } else {
            args.push(a.clone());
            i += 1;
        }
    }
    let get = |n: usize| -> &str {
        args.get(n).map(|s| s.as_str()).unwrap_or_else(|| {
            eprintln!("devgraph-rs: error: not enough arguments");
            std::process::exit(2);
        })
    };
    match cmd.as_deref() {
        Some("init") => cmd_init(get(0), title.as_deref()),
        Some("add-node") => cmd_add_node(get(0), get(1), get(2), get(3), &owner, &status),
        Some("add-edge") => cmd_add_edge(get(0), get(1), get(2), get(3)),
        Some("set-status") => cmd_set_status(get(0), get(1), get(2)),
        Some("ready") => cmd_ready(get(0)),
        Some("blocked") => cmd_blocked(get(0)),
        Some("stats") => cmd_stats(get(0)),
        Some("validate") => cmd_validate(get(0)),
        _ => usage(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocab_closed() {
        assert!(RELS.contains(&"enables"));
        assert!(!RELS.contains(&"bogus"));
        assert!(TYPES.contains(&"task"));
        assert_eq!(status_order("open"), 0);
        assert_eq!(status_order("done"), 2);
    }

    #[test]
    fn stats_counter_format() {
        let pairs = vec![("task".to_string(), 3), ("goal".to_string(), 1)];
        assert_eq!(py_repr_counter(&pairs), "{'task': 3, 'goal': 1}");
    }

    #[test]
    fn edge_repr_format() {
        let mut m = Map::new();
        m.insert("from".to_string(), Value::String("a".to_string()));
        m.insert("rel".to_string(), Value::String("enables".to_string()));
        m.insert("to".to_string(), Value::String("b".to_string()));
        assert_eq!(
            py_repr(&Value::Object(m)),
            "{'from': 'a', 'rel': 'enables', 'to': 'b'}"
        );
    }

    #[test]
    fn timestamp_shape() {
        let t = now_iso();
        assert!(t.ends_with("+00:00"), "{}", t);
        assert_eq!(t.len(), 32, "{}", t); // 2026-10-11T02:55:09.123456+00:00
    }
}
