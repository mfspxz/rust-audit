//! enrich-graphs-rs — enrich dev graphs + build master graph (Rust port of
//! bin/enrich-graphs.py).
//!
//! Idempotent: merges by id, never overwrites an existing node's status.
//! Also writes dashboard data files. Reads/writes under ~/workspace
//! (override HOME for fixtures/tests like the Python original).

use chrono::Utc;
use rust_audit_common::{dump_indent, py_repr, take_chars};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn home() -> String {
    env::var("HOME").unwrap_or_else(|_| ".".to_string())
}
fn ws() -> PathBuf {
    PathBuf::from(home()).join("workspace")
}
fn now_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%S%.6f+00:00").to_string()
}

fn graph_path(slug: &str) -> PathBuf {
    ws().join("goals").join(slug).join("hidden_files").join("dev-graph.json")
}

fn n(id: &str, label: &str, typ: &str, status: &str, evidence: &str, owner: &str) -> Value {
    let mut m = Map::new();
    m.insert("id".to_string(), Value::String(id.to_string()));
    m.insert("label".to_string(), Value::String(label.to_string()));
    m.insert("type".to_string(), Value::String(typ.to_string()));
    m.insert("status".to_string(), Value::String(status.to_string()));
    m.insert("owner".to_string(), Value::String(owner.to_string()));
    m.insert("evidence".to_string(), Value::String(evidence.to_string()));
    Value::Object(m)
}

fn e(frm: &str, to: &str, typ: &str) -> Value {
    let mut m = Map::new();
    m.insert("from".to_string(), Value::String(frm.to_string()));
    m.insert("to".to_string(), Value::String(to.to_string()));
    m.insert("type".to_string(), Value::String(typ.to_string()));
    Value::Object(m)
}

fn get_str<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn load(slug: &str) -> (Value, PathBuf) {
    let p = graph_path(slug);
    let content = fs::read_to_string(&p).unwrap_or_else(|er| {
        eprintln!("cannot read {}: {}", p.display(), er);
        std::process::exit(1);
    });
    let v: Value = serde_json::from_str(&content).unwrap_or_else(|er| {
        eprintln!("cannot parse {}: {}", p.display(), er);
        std::process::exit(1);
    });
    (v, p)
}

fn save(g: &mut Value, p: &Path, now: &str) {
    if let Some(obj) = g.as_object_mut() {
        obj.insert("last_updated".to_string(), Value::String(now.to_string()));
    }
    fs::write(p, dump_indent(g, 1)).unwrap_or_else(|er| {
        eprintln!("cannot write {}: {}", p.display(), er);
        std::process::exit(1);
    });
}

fn merge_nodes(g: &mut Value, new_nodes: Vec<Value>) {
    let nodes = g.get_mut("nodes").and_then(|v| v.as_array_mut()).unwrap();
    for nn in new_nodes {
        let id = get_str(&nn, "id").to_string();
        match nodes.iter_mut().find(|x| get_str(x, "id") == id) {
            Some(existing) => {
                let obj = existing.as_object_mut().unwrap();
                for k in ["label", "type", "owner", "evidence"] {
                    if let Some(v) = nn.get(k) {
                        obj.insert(k.to_string(), v.clone());
                    }
                }
            }
            None => nodes.push(nn),
        }
    }
}

fn merge_edges(g: &mut Value, new_edges: Vec<Value>) {
    let edges = g.get_mut("edges").and_then(|v| v.as_array_mut()).unwrap();
    let mut seen: HashSet<(String, String, String)> = edges
        .iter()
        .map(|x| {
            (
                x.get("from").map(|v| v.to_string()).unwrap_or_default(),
                x.get("to").map(|v| v.to_string()).unwrap_or_default(),
                x.get("type").map(|v| v.to_string()).unwrap_or_default(),
            )
        })
        .collect();
    for ne in new_edges {
        let key = (
            ne.get("from").map(|v| v.to_string()).unwrap_or_default(),
            ne.get("to").map(|v| v.to_string()).unwrap_or_default(),
            ne.get("type").map(|v| v.to_string()).unwrap_or_default(),
        );
        if seen.insert(key) {
            edges.push(ne);
        }
    }
}

/// Hardcoded enrichment plan: (slug, nodes, edges). Mirrors the Python
/// section-per-project layout exactly (same ids, labels, types, statuses,
/// evidence, owners, edge rels).
fn plan() -> Vec<(&'static str, Vec<Value>, Vec<Value>)> {
    vec![
        (
            "litebox-library-os-organelle-execution-substrate",
            vec![
                n("task-assess-userland", "Assess linux-userland: build, tests, 9P, /proc, PID virt", "task", "done", "PROVEN", "lucidota"),
                n("task-harden-host", "Build hardened organelle host (namespaces+seccomp+watchdog)", "task", "done", "PROVEN", "lucidota"),
                n("task-coop-test", "Cooperative guest run: echo hello, receipt, artifact hash", "task", "done", "PROVEN", "lucidota"),
                n("task-hostile-tests", "Hostile tests: mem, raw-syscall, socket, write, exhaustion", "task", "open", "UNKNOWN", "lucidota"),
                n("task-hostile-blocked", "BLOCKED: safety system refused int $0x80 probe compile", "risk", "open", "PROVEN", "lucidota"),
                n("task-threat-model", "Threat model: enforced/assumed/unmitigated", "deliverable", "done", "PROVEN", "lucidota"),
                n("task-telemetry-patch", "LiteBox shim telemetry patches (additive)", "task", "done", "PROVEN", "lucidota"),
                n("epic-integration", "Integrate host into exocortex execution path", "epic", "open", "UNKNOWN", "lucidota"),
            ],
            vec![
                e("task-assess-userland", "goal-root", "part_of"),
                e("task-harden-host", "goal-root", "part_of"),
                e("task-coop-test", "task-harden-host", "tests"),
                e("task-threat-model", "task-harden-host", "informs"),
                e("task-hostile-blocked", "task-hostile-tests", "mitigates"),
                e("epic-integration", "goal-root", "part_of"),
                e("task-harden-host", "epic-integration", "enables"),
            ],
        ),
        (
            "indy-reads-phone-assistant-as-a-real-personal-agent",
            vec![
                n("task-voice-demo", "Voice demo live on Vercel (voice.html)", "deliverable", "done", "PROVEN", "lucidota"),
                n("task-nvidia-brain", "NVIDIA brain live on ai-router (dual-router failover)", "task", "done", "PROVEN", "lucidota"),
                n("task-cf-migration", "Cloudflare migration: worker + KV assets + secret", "task", "in_progress", "PROVEN", "lucidota"),
                n("task-cf-route-blocked", "BLOCKED: workers.dev route not attaching (need dashboard/token)", "risk", "open", "PROVEN", "lucidota"),
                n("task-vercel-cleanup", "Vercel cleanup AFTER Cloudflare verified", "task", "open", "UNKNOWN", "lucidota"),
                n("task-wasm-shadow", "WASM shadow validation (not yet authoritative)", "task", "in_progress", "UNKNOWN", "lucidota"),
                n("task-phone-proof", "Real Android pass: barge-in, mic/TTS, viseme", "task", "open", "UNKNOWN", "lucidota"),
                n("task-pl-chain", "Full proof chain: receipt → verified result", "epic", "open", "UNKNOWN", "lucidota"),
            ],
            vec![
                e("task-voice-demo", "goal-root", "part_of"),
                e("task-nvidia-brain", "goal-root", "part_of"),
                e("task-cf-migration", "goal-root", "part_of"),
                e("task-cf-route-blocked", "task-cf-migration", "mitigates"),
                e("task-cf-migration", "task-vercel-cleanup", "enables"),
                e("task-phone-proof", "goal-root", "part_of"),
                e("task-pl-chain", "goal-root", "part_of"),
            ],
        ),
        (
            "cloudflare-artifacts-competition-agent-git-platform",
            vec![
                n("task-deep-dive", "Artifacts deep dive: API, pricing, limits", "research", "done", "PROVEN", "lucidota"),
                n("task-tech-risks", "Tech risks: events, queue, conflicts, builds", "research", "done", "PROVEN", "lucidota"),
                n("task-judging", "Judging research: competitor artifacts-os found", "research", "done", "PROVEN", "lucidota"),
                n("task-plan", "MERGEGOVERNOR plan written", "plan", "done", "PROVEN", "lucidota"),
                n("task-paid-gate", "$5/mo Workers Paid approved by Zack", "decision", "done", "PROVEN", "lucidota"),
                n("task-wreck-build", "Build wreck: protocol + governor + adapters", "epic", "in_progress", "PROVEN", "lucidota"),
                n("task-demo-video", "5-10 min demo video", "deliverable", "open", "UNKNOWN", "lucidota"),
                n("task-submit", "Submit by Oct 14", "milestone", "open", "UNKNOWN", "lucidota"),
            ],
            vec![
                e("task-deep-dive", "goal-root", "part_of"),
                e("task-tech-risks", "task-plan", "informs"),
                e("task-judging", "task-plan", "informs"),
                e("task-plan", "task-wreck-build", "enables"),
                e("task-wreck-build", "task-demo-video", "enables"),
                e("task-demo-video", "task-submit", "enables"),
            ],
        ),
        (
            "graph-hacks-2026-context-forge-falkordb-agent",
            vec![
                n("task-directive", "Build directive: tracks, acceptance test, constraints", "plan", "done", "PROVEN", "lucidota"),
                n("task-no-impl", "HARD RULE: no implementation before Oct 15", "decision", "done", "PROVEN", "lucidota"),
                n("task-ontology", "Ontology + Cypher design (pre-event allowed)", "design", "open", "UNKNOWN", "lucidota"),
                n("task-demo-script", "Demo script + benchmark (pre-event allowed)", "task", "open", "UNKNOWN", "lucidota"),
            ],
            vec![
                e("task-directive", "goal-root", "part_of"),
                e("task-no-impl", "goal-root", "part_of"),
            ],
        ),
        (
            "fail-fast-asymmetric-exocortex",
            vec![
                n("task-charter", "Master charter: 27 sections", "deliverable", "done", "PROVEN", "lucidota"),
                n("task-exchange-live", "Free Compute Exchange live (NVIDIA+OpenRouter)", "deliverable", "done", "PROVEN", "lucidota"),
                n("task-108-lanes", "108 free lanes: 2 safe, 50 conditional, 56 gated", "task", "in_progress", "PROVEN", "lucidota"),
                n("task-eventd", "eventd: tokio event bus live", "deliverable", "done", "PROVEN", "lucidota"),
                n("task-governor-est", "Governor verdict ESTABLISHED (19/19)", "milestone", "done", "PROVEN", "lucidota"),
                n("epic-integration-all", "Full integration: all subsystems one exocortex", "epic", "in_progress", "UNKNOWN", "lucidota"),
            ],
            vec![
                e("task-charter", "goal-root", "part_of"),
                e("task-exchange-live", "goal-root", "part_of"),
                e("task-108-lanes", "epic-integration-all", "enables"),
                e("task-eventd", "epic-integration-all", "enables"),
            ],
        ),
        (
            "thesis-defense-canon-pl-proven-indy-reads-slice",
            vec![
                n("task-work-order", "50-step work order, gates 0-7", "plan", "done", "PROVEN", "lucidota"),
                n("task-canon-min", "CANON minimum viable", "task", "open", "UNKNOWN", "lucidota"),
                n("task-slice", "One fully proven Indy_Reads vertical slice", "epic", "open", "UNKNOWN", "lucidota"),
            ],
            vec![e("task-work-order", "goal-root", "part_of")],
        ),
        (
            "stolen-ssd-recovery",
            vec![
                n("task-transcript-archive", "Claude transcript archive: 25 sessions indexed", "deliverable", "done", "PROVEN", "lucidota"),
                n("task-transcript-indexer", "Indexer script: specs/outcomes/files per session", "task", "done", "PROVEN", "lucidota"),
                n("task-former-work-map", "Former-work map: pivot outward from transcripts", "research", "in_progress", "PROVEN", "lucidota"),
                n("task-recovery-dossier", "Technical recovery dossier (Oct 6)", "deliverable", "done", "PROVEN", "lucidota"),
            ],
            vec![
                e("task-transcript-archive", "goal-root", "part_of"),
                e("task-transcript-indexer", "task-transcript-archive", "enables"),
                e("task-transcript-archive", "task-former-work-map", "enables"),
            ],
        ),
        (
            "bougie-apartment-fund",
            vec![
                n("task-pedicab", "Pedicab income (New West, licenses in hand)", "task", "in_progress", "UNKNOWN", "lucidota"),
                n("task-marketplace", "Marketplace listings prep", "task", "open", "UNKNOWN", "lucidota"),
                n("task-deal-watch", "Deal-watch: 10-cents-on-dollar mispricings", "task", "open", "UNKNOWN", "lucidota"),
            ],
            vec![e("task-pedicab", "goal-root", "part_of")],
        ),
        (
            "cutecity-operational-launch",
            vec![n("task-status", "Status review pending", "task", "open", "UNKNOWN", "lucidota")],
            vec![],
        ),
        (
            "cute-tentacle-cloud-city-autonomous-build",
            vec![n("task-status", "Status review pending", "task", "open", "UNKNOWN", "lucidota")],
            vec![],
        ),
    ]
}

fn master_edges() -> Vec<Value> {
    vec![
        e("litebox-library-os-organelle-execution-substrate", "fail-fast-asymmetric-exocortex", "enables"),
        e("cloudflare-artifacts-competition-agent-git-platform", "fail-fast-asymmetric-exocortex", "enables"),
        e("indy-reads-phone-assistant-as-a-real-personal-agent", "thesis-defense-canon-pl-proven-indy-reads-slice", "enables"),
        e("graph-hacks-2026-context-forge-falkordb-agent", "fail-fast-asymmetric-exocortex", "informs"),
        e("stolen-ssd-recovery", "fail-fast-asymmetric-exocortex", "informs"),
        e("bougie-apartment-fund", "fail-fast-asymmetric-exocortex", "informs"),
    ]
}

/// Python truthiness for JSON values (for `a or b` chains).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_i64().map(|i| i != 0).unwrap_or(true)
            && n.as_u64().map(|i| i != 0).unwrap_or(true)
            && n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(m) => !m.is_empty(),
    }
}

/// Python str() of a JSON value (for the ledger slim `claim` field).
fn str_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Null => "None".to_string(),
        other => py_repr(other),
    }
}

/// First truthy of the candidates, stringified (claim chain).
fn chain_str(vals: &[Option<&Value>]) -> String {
    for v in vals {
        if let Some(x) = v {
            if truthy(x) {
                return str_of(x);
            }
        }
    }
    "None".to_string()
}

/// First truthy of the candidates, raw (timestamp / evidence_grade chains).
fn chain_val<'a>(vals: &[Option<&'a Value>]) -> Option<&'a Value> {
    for v in vals {
        if let Some(x) = v {
            if truthy(x) {
                return Some(x);
            }
        }
    }
    None
}

fn main() {
    let now = now_iso();

    for (slug, nodes, edges) in plan() {
        let (mut g, p) = load(slug);
        merge_nodes(&mut g, nodes);
        merge_edges(&mut g, edges);
        save(&mut g, &p, &now);
    }

    // MASTER GRAPH
    let goals_dir = ws().join("goals");
    let mut graph_files: Vec<String> = Vec::new();
    if let Ok(rd) = fs::read_dir(&goals_dir) {
        for entry in rd.flatten() {
            let gp = entry.path().join("hidden_files").join("dev-graph.json");
            if gp.is_file() {
                graph_files.push(gp.to_string_lossy().into_owned());
            }
        }
    }
    graph_files.sort();

    let mut projects: Vec<Value> = Vec::new();
    for gf in &graph_files {
        let content = fs::read_to_string(gf).unwrap();
        let g: Value = serde_json::from_str(&content).unwrap();
        let goal_slug = gf
            .split("/goals/")
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or("")
            .to_string();
        let nodes = g.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let done = nodes.iter().filter(|x| get_str(x, "status") == "done").count();
        let prog = nodes.iter().filter(|x| get_str(x, "status") == "in_progress").count();
        let blocked = nodes.iter().filter(|x| get_str(x, "label").contains("BLOCKED")).count();
        let root = nodes
            .iter()
            .find(|x| get_str(x, "type") == "goal")
            .or(nodes.first());
        let title = root
            .map(|r| get_str(r, "label").to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| goal_slug.clone());
        let mut pm = Map::new();
        pm.insert("slug".to_string(), Value::String(goal_slug));
        pm.insert("title".to_string(), Value::String(title));
        pm.insert("nodes".to_string(), Value::Number((nodes.len() as i64).into()));
        pm.insert("done".to_string(), Value::Number((done as i64).into()));
        pm.insert("in_progress".to_string(), Value::Number((prog as i64).into()));
        pm.insert("blocked".to_string(), Value::Number((blocked as i64).into()));
        projects.push(Value::Object(pm));
    }

    let mut master = Map::new();
    master.insert("graph_id".to_string(), Value::String("master-exocortex".to_string()));
    master.insert("last_updated".to_string(), Value::String(now.clone()));
    master.insert("projects".to_string(), Value::Array(projects.clone()));
    master.insert("edges".to_string(), Value::Array(master_edges()));
    let master_v = Value::Object(master);
    // dashboard/data below is create_dir_all'd; dev-graph was not, so a
    // fresh HOME panicked here after enriching every graph (lane Q).
    fs::create_dir_all(ws().join("dev-graph")).unwrap();
    fs::write(ws().join("dev-graph").join("master.json"), dump_indent(&master_v, 1)).unwrap();

    // dashboard data: graphs.json
    let mut gprojects: Vec<Value> = Vec::new();
    for gf in &graph_files {
        let content = fs::read_to_string(gf).unwrap();
        let g: Value = serde_json::from_str(&content).unwrap();
        let goal_slug = gf
            .split("/goals/")
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or("")
            .to_string();
        let nodes = g.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let root = nodes
            .iter()
            .find(|x| get_str(x, "type") == "goal")
            .or(nodes.first());
        let title = root
            .map(|r| get_str(r, "label").to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| goal_slug.clone());
        let snodes: Vec<Value> = nodes
            .iter()
            .map(|x| {
                let mut m = Map::new();
                m.insert("id".to_string(), Value::String(get_str(x, "id").to_string()));
                m.insert("label".to_string(), Value::String(get_str(x, "label").to_string()));
                m.insert("type".to_string(), x.get("type").cloned().unwrap_or(Value::Null));
                m.insert("status".to_string(), x.get("status").cloned().unwrap_or(Value::Null));
                m.insert(
                    "evidence".to_string(),
                    Value::String(x.get("evidence").and_then(|v| v.as_str()).unwrap_or("UNKNOWN").to_string()),
                );
                Value::Object(m)
            })
            .collect();
        let sedges: Vec<Value> = g
            .get("edges")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|x| {
                let mut m = Map::new();
                m.insert("from".to_string(), x.get("from").cloned().unwrap_or(Value::Null));
                m.insert("to".to_string(), x.get("to").cloned().unwrap_or(Value::Null));
                m.insert(
                    "type".to_string(),
                    Value::String(x.get("type").and_then(|v| v.as_str()).unwrap_or("part_of").to_string()),
                );
                Value::Object(m)
            })
            .collect();
        let mut pm = Map::new();
        pm.insert("id".to_string(), Value::String(goal_slug));
        pm.insert("title".to_string(), Value::String(title));
        pm.insert("nodes".to_string(), Value::Array(snodes));
        pm.insert("edges".to_string(), Value::Array(sedges));
        gprojects.push(Value::Object(pm));
    }
    let mut graphs = Map::new();
    graphs.insert("projects".to_string(), Value::Array(gprojects));
    graphs.insert("master".to_string(), master_v.clone());

    // dashboard data: integrations.json (verbatim from the original)
    let integrations: Value = serde_json::from_str(
        r#"{"components": [
    {"id": "phone", "name": "Indy_Reads (phone)", "status": "in_progress",
     "description": "Voice control surface. Demo live; Cloudflare migration blocked on route."},
    {"id": "eventd", "name": "eventd + hooks", "status": "done",
     "description": "Tokio event bus. Agents wake on events, never timers."},
    {"id": "governor", "name": "Governor + court", "status": "done",
     "description": "Deterministic allocator. Verdict ESTABLISHED, 19/19 tests."},
    {"id": "exchange", "name": "Free Compute Exchange", "status": "done",
     "description": "Live. NVIDIA + OpenRouter verified. 108 lanes: 2 safe, 50 conditional, 56 gated."},
    {"id": "organelles", "name": "Organelles (LiteBox hosts)", "status": "in_progress",
     "description": "Hardened host built, cooperative runs proven. Hostile tests blocked."},
    {"id": "wreck", "name": "wreck (change governance)", "status": "in_progress",
     "description": "Deterministic merge authority. Artifacts competition entry, due Oct 14."},
    {"id": "pl", "name": "Proof Ledger", "status": "done",
     "description": "Rust hash-chained receipts. lucidota-receipt/1 envelope."},
    {"id": "canon", "name": "CANON", "status": "open",
     "description": "Authority: what is true, allowed, and why it changed."}
], "flows": [
    {"from": "phone", "to": "eventd", "label": "voice commands"},
    {"from": "eventd", "to": "governor", "label": "events"},
    {"from": "governor", "to": "exchange", "label": "task allocation"},
    {"from": "exchange", "to": "organelles", "label": "execution"},
    {"from": "organelles", "to": "pl", "label": "receipts"},
    {"from": "governor", "to": "wreck", "label": "code changes"},
    {"from": "wreck", "to": "pl", "label": "merge seals"},
    {"from": "pl", "to": "canon", "label": "truth updates"}
]}"#,
    )
    .unwrap();

    // dashboard data: ledger.json (recent entries)
    let mut led: Vec<Value> = Vec::new();
    let ledger_dir = PathBuf::from(home()).join("ledger");
    if let Ok(rd) = fs::read_dir(&ledger_dir) {
        let mut files: Vec<String> = rd
            .flatten()
            .map(|e| e.path().to_string_lossy().into_owned())
            .filter(|p| {
                let name = p.rsplit('/').next().unwrap_or("");
                name.starts_with("ledger-") && name.ends_with(".jsonl")
            })
            .collect();
        files.sort();
        let last3: Vec<String> = files.iter().rev().take(3).rev().cloned().collect();
        for fp in &last3 {
            if let Ok(content) = fs::read_to_string(fp) {
                let lines: Vec<&str> = content.lines().collect();
                let tail: Vec<&str> = lines.iter().rev().take(200).rev().cloned().collect();
                for line in tail {
                    if let Ok(o) = serde_json::from_str::<Value>(line) {
                        led.push(o);
                    }
                }
            }
        }
    }
    let led: Vec<Value> = led.into_iter().rev().take(300).rev().collect();
    let slim: Vec<Value> = led
        .iter()
        .map(|o| {
            let claim = chain_str(&[o.get("claim"), o.get("summary"), o.get("action")]);
            let mut m = Map::new();
            m.insert("seq".to_string(), o.get("seq").cloned().unwrap_or(Value::Null));
            m.insert(
                "timestamp".to_string(),
                chain_val(&[o.get("ts"), o.get("timestamp")])
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            m.insert("actor".to_string(), o.get("actor").cloned().unwrap_or(Value::Null));
            m.insert("claim".to_string(), Value::String(take_chars(&claim, 200)));
            m.insert(
                "evidence_grade".to_string(),
                Value::String(
                    chain_val(&[o.get("evidence_grade"), o.get("verdict")])
                        .map(str_of)
                        .unwrap_or_else(|| "UNKNOWN".to_string()),
                ),
            );
            Value::Object(m)
        })
        .collect();

    let data_dir = ws().join("dashboard").join("data");
    fs::create_dir_all(&data_dir).unwrap();
    fs::write(data_dir.join("graphs.json"), dump_indent(&Value::Object(graphs), 1)).unwrap();
    fs::write(data_dir.join("integrations.json"), dump_indent(&integrations, 1)).unwrap();
    fs::write(data_dir.join("ledger.json"), dump_indent(&Value::Array(slim), 1)).unwrap();

    println!(
        "graphs enriched; master: {} projects; dashboard data written",
        projects.len()
    );
    // re-read counts per project for the report lines (same loop as master)
    for gf in &graph_files {
        let content = fs::read_to_string(gf).unwrap();
        let g: Value = serde_json::from_str(&content).unwrap();
        let goal_slug = gf
            .split("/goals/")
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or("");
        let nodes = g.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let done = nodes.iter().filter(|x| get_str(x, "status") == "done").count();
        let prog = nodes.iter().filter(|x| get_str(x, "status") == "in_progress").count();
        let blocked = nodes.iter().filter(|x| get_str(x, "label").contains("BLOCKED")).count();
        println!(
            "  {:45} nodes={:3} done={:3} ip={} blocked={}",
            take_chars(goal_slug, 45),
            nodes.len(),
            done,
            prog,
            blocked
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_covers_ten_slugs() {
        let p = plan();
        assert_eq!(p.len(), 10);
        let total_nodes: usize = p.iter().map(|(_, n, _)| n.len()).sum();
        let total_edges: usize = p.iter().map(|(_, _, e)| e.len()).sum();
        assert_eq!(total_nodes, 8 + 8 + 8 + 4 + 6 + 3 + 4 + 3 + 1 + 1);
        assert_eq!(total_edges, 7 + 7 + 6 + 2 + 4 + 1 + 3 + 1 + 0 + 0);
    }

    #[test]
    fn node_key_order_matches_python() {
        let v = n("i", "l", "task", "open", "UNKNOWN", "lucidota");
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(|s| s.as_str()).collect();
        assert_eq!(keys, vec!["id", "label", "type", "status", "owner", "evidence"]);
    }

    #[test]
    fn merge_nodes_never_regresses_status() {
        let mut g = serde_json::json!({
            "nodes": [{"id": "a", "label": "old", "type": "task", "status": "done", "owner": "x", "evidence": "PROVEN"}],
            "edges": []
        });
        merge_nodes(&mut g, vec![n("a", "new", "task", "open", "UNKNOWN", "lucidota")]);
        let node = &g["nodes"][0];
        assert_eq!(node["status"], "done"); // status untouched
        assert_eq!(node["label"], "new"); // label enriched
        merge_nodes(&mut g, vec![n("b", "B", "task", "open", "UNKNOWN", "lucidota")]);
        assert_eq!(g["nodes"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn merge_edges_dedupes() {
        let mut g = serde_json::json!({"nodes": [], "edges": [{"from": "a", "to": "b", "type": "part_of"}]});
        merge_edges(&mut g, vec![e("a", "b", "part_of"), e("a", "b", "enables")]);
        assert_eq!(g["edges"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn claim_str_rules() {
        assert_eq!(chain_str(&[Some(&Value::String("x".into())), None]), "x");
        assert_eq!(chain_str(&[Some(&Value::Bool(true)), None]), "True");
        assert_eq!(chain_str(&[None, None]), "None");
        // falsy values fall through the `or` chain
        assert_eq!(
            chain_str(&[Some(&Value::String("".into())), Some(&Value::String("y".into()))]),
            "y"
        );
        assert_eq!(chain_val(&[Some(&Value::Bool(false)), None]), None);
    }
}
