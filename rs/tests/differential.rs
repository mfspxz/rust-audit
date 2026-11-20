//! Differential tests: Rust binaries vs the Python originals.
//!
//! Each test builds an identical fixture corpus, runs the Python original
//! and the Rust port, and asserts byte-identical stdout, exit codes, and
//! mutated files. For secret-scrub, it also asserts no secret VALUES ever
//! appear in output (only locations).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin_dir() -> PathBuf {
    PathBuf::from(env!("HOME")).join("workspace/bin")
}

fn run(cmd: &str, args: &[&str], cwd: &Path, extra_env: &[(&str, &str)]) -> (i32, String, String) {
    let mut c = Command::new(cmd);
    c.args(args).current_dir(cwd);
    for (k, v) in extra_env {
        c.env(k, v);
    }
    let o = c.output().expect("spawn failed");
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

fn git_init_add(dir: &Path) {
    run("git", &["init", "-q"], dir, &[]);
    run("git", &["add", "-A"], dir, &[]);
}

fn write(dir: &Path, name: &str, content: &[u8]) {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(p, content).unwrap();
}

// ---------------------------------------------------------------------------
// secret-scrub
// ---------------------------------------------------------------------------

const SCRUB_SECRETS: &[&str] = &[
    "sk-abcdefgh12345678ABCDEFGH",
    "ghp_abcdefgh1234567890abcdef",
    "xoxb-123456789012-abcdefghij",
    "AKIAIOSFODNN7EXAMPLE",
    "cfut_abcdefgh12345678",
    "cfat_abcdefgh12345678zzzz",
    "AIzaSyA-abcdefgh12345678901234",
    "MIIEow",
    "abcdefgh12345678ABCDEFGH12345678abcdefgh12", // entropy40
    "sk-zzzzzzzz12345678",
];

fn scrub_fixtures(dir: &Path) {
    let hex64 = "a".repeat(64);
    let notes = format!(
        "task-declared by the driver on 2026-10-08\n\
         this is sk-declared prose about the registry\n\
         real key below:\n\
         api_key = \"sk-abcdefgh12345678ABCDEFGH\"\n\
         github = \"ghp_abcdefgh1234567890abcdef\"\n\
         slack = \"xoxb-123456789012-abcdefghij\"\n\
         aws = \"AKIAIOSFODNN7EXAMPLE\"\n\
         cf1 = \"cfut_abcdefgh12345678\"\n\
         cf2 = \"cfat_abcdefgh12345678zzzz\"\n\
         googl = \"AIzaSyA-abcdefgh12345678901234\"\n\
         path: /home/hatch/workspace/burn/logs/queue-payload-2026-10-10.json\n\
         home: ~/workspace/some/deep/nested/dir/file.txt\n\
         run1: run-20261010T193500Z.123456-7890-ab12cd34\n\
         run2: run-20261010T193500Z-ab12cd34\n\
         run3: run-20261010T193500Z.123456-7890-ab12cd34-a12\n\
         triage: triage/wont-fix-j008-future-shapes-2026-10-10\n\
         # ----------------------------------------------------------------\n\
         chain1: \"_prev_hash\": \"{h}\"\n\
         chain2: \"prev_hash\": \"{h}\"\n\
         chain3: \"_record_hash\": \"{h}\"\n\
         chain4: \"entry_hash\": \"{h}\"\n\
         digest: {h}\n\
         long64: aB3xY9_qW.zZ0-+pL~/=v9xY8aB3qWzZ0pLxY9aB3qWzZ0pLxY9aB3qWzZ0pLxY9\n\
         entropy40: abcdefgh12345678ABCDEFGH12345678abcdefgh12\n\
         short32: abcdefgh12345678ABCDEFGH1234567890\n\
         lowentropy40: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\
         allowlisted sk-zzzzzzzz12345678 this line is allowlisted\n",
        h = hex64
    );
    write(dir, "notes.txt", notes.as_bytes());
    write(
        dir,
        "key.pem",
        b"-----BEGIN RSA PRIVATE KEY-----\nMIIEow\n-----END RSA PRIVATE KEY-----\n",
    );
    write(dir, ".venv/skipme.txt", b"sk-allowlisted-in-venv-1234567890abcdef\n");
    write(dir, "secret-scrub.py", b"sk-should-be-skipped-1234567890abcdef\n");
    write(dir, "sub/binary.dat", b"binary \xff\xfe sk-notreally-but-bytes \x80\x81\n");
    write(dir, "sub/clean.txt", b"clean file\nnothing here\n");
    write(dir, ".secrets-allowlist", b"sk-zzzzzzzz12345678\n");
}

#[test]
fn differential_secret_scrub_staged() {
    let tmp = tempfile::tempdir().unwrap();
    let py = tmp.path().join("py");
    let rs = tmp.path().join("rs");
    fs::create_dir_all(&py).unwrap();
    fs::create_dir_all(&rs).unwrap();
    scrub_fixtures(&py);
    scrub_fixtures(&rs);
    git_init_add(&py);
    git_init_add(&rs);

    let py_script = bin_dir().join("secret-scrub.py");
    let (py_code, py_out, _) = run(
        "python3",
        &[py_script.to_str().unwrap()],
        &py,
        &[],
    );
    let rs_bin = env!("CARGO_BIN_EXE_secret-scrub-rs");
    let (rs_code, rs_out, _) = run(rs_bin, &[], &rs, &[]);

    assert_eq!(py_code, rs_code, "exit codes differ");
    assert_eq!(py_out, rs_out, "stdout differs:\n--- py ---\n{}\n--- rs ---\n{}", py_out, rs_out);
    assert_eq!(py_code, 1, "expected BLOCKED exit 1");
    // NEVER print secret values, only locations
    for v in SCRUB_SECRETS {
        assert!(
            !rs_out.contains(v),
            "LEAK: secret value appears in output: {}",
            &v[..v.len().min(12)]
        );
    }
}

#[test]
fn differential_secret_scrub_args_and_clean() {
    let tmp = tempfile::tempdir().unwrap();
    let py = tmp.path().join("py");
    let rs = tmp.path().join("rs");
    fs::create_dir_all(&py).unwrap();
    fs::create_dir_all(&rs).unwrap();
    scrub_fixtures(&py);
    scrub_fixtures(&rs);

    let py_script = bin_dir().join("secret-scrub.py");
    let rs_bin = env!("CARGO_BIN_EXE_secret-scrub-rs");

    // explicit file args
    let (py_code, py_out, _) = run(
        "python3",
        &[py_script.to_str().unwrap(), "notes.txt", "sub/clean.txt"],
        &py,
        &[],
    );
    let (rs_code, rs_out, _) = run(rs_bin, &["notes.txt", "sub/clean.txt"], &rs, &[]);
    assert_eq!(py_code, rs_code);
    assert_eq!(py_out, rs_out);

    // clean file: exit 0, silent
    let (py_code, py_out, _) = run(
        "python3",
        &[py_script.to_str().unwrap(), "sub/clean.txt"],
        &py,
        &[],
    );
    let (rs_code, rs_out, _) = run(rs_bin, &["sub/clean.txt"], &rs, &[]);
    assert_eq!((py_code, rs_code), (0, 0));
    assert_eq!(py_out, rs_out);
    assert!(rs_out.is_empty());
}

// ---------------------------------------------------------------------------
// extract-and-scrub
// ---------------------------------------------------------------------------

fn xs_fixtures(dir: &Path) {
    write(
        dir,
        "transcript1.txt",
        b"claude_code--session1--2026-10-10 transcript\n\
          user: my vultr api key is vultr-api-token-abc123XYZ789\n\
          root password: `S3cur3-R00t-P@ss`\n\
          config: password = \"dbpassword1234\"\n\
          api_key: sk-abcdefgh12345678ABCDEFGH\n\
          nothing here\n\
          {\"service_password\": \"jsonsecretvalue99\"}\n\
          token: true\n\
          password = null\n\
          ghp_abcdefgh1234567890abcdef\n\
          -----BEGIN RSA PRIVATE KEY-----\n\
          MIIEowDATA\n\
          -----END RSA PRIVATE KEY-----\n\
          bearer abcdef123456\n\
          secret='single-quoted-secret-42'\n",
    );
    write(
        dir,
        "transcript2.txt",
        b"clean file, no secrets at all\njust prose about task-declared things\n",
    );
    write(
        dir,
        "transcript3.txt",
        b"overlap case: password = \"sk-abcdefgh12345678\"\n\
          xoxb-123456789012-abcdefghij and AKIAIOSFODNN7EXAMPLE\n\
          cfat_abcdefgh12345678zzzz cfut_abcdefgh12345678\n\
          AIzaSyA-abcdefgh12345678901234\n",
    );
}

#[test]
fn differential_extract_and_scrub() {
    let tmp = tempfile::tempdir().unwrap();
    let py = tmp.path().join("py");
    let rs = tmp.path().join("rs");
    fs::create_dir_all(&py).unwrap();
    fs::create_dir_all(&rs).unwrap();
    xs_fixtures(&py);
    xs_fixtures(&rs);

    let py_script = bin_dir().join("extract-and-scrub.py");
    let rs_bin = env!("CARGO_BIN_EXE_extract-and-scrub-rs");
    let args = [
        "vault.json",
        "transcript1.txt",
        "transcript2.txt",
        "transcript3.txt",
    ];
    let mut py_args = vec![py_script.to_str().unwrap()];
    py_args.extend(args.iter());
    let (py_code, py_out, _) = run("python3", &py_args, &py, &[]);
    let mut rs_args = vec![rs_bin];
    rs_args.extend(args.iter());
    let (rs_code, rs_out, _) = run(rs_args[0], &rs_args[1..], &rs, &[]);

    assert_eq!(py_code, rs_code);
    assert_eq!(py_out, rs_out, "stdout differs:\n--- py ---\n{}\n--- rs ---\n{}", py_out, rs_out);
    for f in ["transcript1.txt", "transcript2.txt", "transcript3.txt", "vault.json"] {
        let a = fs::read(py.join(f)).unwrap();
        let b = fs::read(rs.join(f)).unwrap();
        assert_eq!(a, b, "file {} differs", f);
    }
    // stdout carries labels only, never values
    for v in ["S3cur3-R00t-P@ss", "dbpassword1234", "jsonsecretvalue99", "MIIEowDATA"] {
        assert!(!rs_out.contains(v), "LEAK in stdout: {}", v);
    }
    // append path: run again on the existing vault
    write(&py, "t4.txt", b"newkey = \"ghp_newsecretvalue1234567890\"\n");
    write(&rs, "t4.txt", b"newkey = \"ghp_newsecretvalue1234567890\"\n");
    let (py_code, py_out, _) = run(
        "python3",
        &[py_script.to_str().unwrap(), "vault.json", "t4.txt"],
        &py,
        &[],
    );
    let (rs_code, rs_out, _) = run(rs_bin, &["vault.json", "t4.txt"], &rs, &[]);
    assert_eq!(py_code, rs_code);
    assert_eq!(py_out, rs_out);
    assert_eq!(
        fs::read(py.join("vault.json")).unwrap(),
        fs::read(rs.join("vault.json")).unwrap(),
        "appended vault differs"
    );
}

// ---------------------------------------------------------------------------
// vault-export
// ---------------------------------------------------------------------------

#[test]
fn differential_vault_export() {
    let tmp = tempfile::tempdir().unwrap();
    // reuse the extract-and-scrub fixture: vault + scrubbed transcripts
    let xs = tmp.path().join("xs");
    fs::create_dir_all(&xs).unwrap();
    xs_fixtures(&xs);
    // enrich context: add service/username context around the secret lines
    let t1 = fs::read_to_string(xs.join("transcript1.txt")).unwrap();
    let t1 = format!(
        "vultr_creds.txt reference\nusername: zack_ops\n{}\nemail=bob@example.com\n",
        t1
    );
    fs::write(xs.join("transcript1.txt"), &t1).unwrap();

    for side in ["py", "rs"] {
        let d = tmp.path().join(side);
        fs::create_dir_all(d.join("tdir")).unwrap();
        // identical inputs on both sides: vault + transcript dir
        for f in ["transcript1.txt", "transcript2.txt", "transcript3.txt"] {
            fs::copy(xs.join(f), d.join("tdir").join(f)).unwrap();
        }
        // vault with records pointing at those files (labels like the real tool emits)
        let vault = r#"[
 {
  "file": "transcript1.txt",
  "line": 4,
  "label": "cred:root-password",
  "value": "S3cur3-R00t-P@ss"
 },
 {
  "file": "transcript1.txt",
  "line": 6,
  "label": "prefix-token",
  "value": "sk-abcdefgh12345678ABCDEFGH"
 },
 {
  "file": "transcript1.txt",
  "line": 8,
  "label": "json:service-password",
  "value": "jsonsecretvalue99"
 },
 {
  "file": "transcript3.txt",
  "line": 2,
  "label": "prefix-token",
  "value": "xoxb-123456789012-abcdefghij"
 },
 {
  "file": "missing.txt",
  "line": 3,
  "label": "cred:api-key",
  "value": "zzz"
 }
]"#;
        fs::write(d.join("vault.json"), vault).unwrap();
    }

    let py = tmp.path().join("py");
    let rs = tmp.path().join("rs");
    let py_script = bin_dir().join("vault-export.py");
    let rs_bin = env!("CARGO_BIN_EXE_vault-export-rs");
    let (py_code, py_out, _) = run(
        "python3",
        &[
            py_script.to_str().unwrap(),
            "vault.json",
            "tdir",
            "out.json",
        ],
        &py,
        &[],
    );
    let (rs_code, rs_out, _) = run(
        rs_bin,
        &["vault.json", "tdir", "out.json"],
        &rs,
        &[],
    );
    assert_eq!(py_code, rs_code);
    assert_eq!(py_out, rs_out, "stdout differs:\n--- py ---\n{}\n--- rs ---\n{}", py_out, rs_out);
    assert_eq!(
        fs::read(py.join("out.json")).unwrap(),
        fs::read(rs.join("out.json")).unwrap(),
        "out.json differs"
    );
    for v in ["S3cur3-R00t-P@ss", "jsonsecretvalue99"] {
        assert!(!rs_out.contains(v), "LEAK in stdout: {}", v);
    }
}

// ---------------------------------------------------------------------------
// devgraph
// ---------------------------------------------------------------------------

fn dg_fixture(home: &Path) {
    let g = home.join("workspace/goals/test-slug/hidden_files");
    fs::create_dir_all(&g).unwrap();
    fs::write(
        g.join("dev-graph.json"),
        r#"{
  "graph_id": "test-slug-dev-graph",
  "nodes": [
    {
      "id": "goal-root",
      "label": "test slug",
      "type": "goal",
      "status": "open",
      "owner": "muse"
    }
  ],
  "edges": [],
  "last_updated": ""
}"#,
    )
    .unwrap();
}

fn norm_ts(s: &str) -> String {
    // normalize last_updated timestamps for comparison
    let re = regex::Regex::new(r#""last_updated": "[^"]*""#).unwrap();
    re.replace_all(s, r#""last_updated": "TS""#).into_owned()
}

#[test]
fn differential_devgraph() {
    let tmp = tempfile::tempdir().unwrap();
    let py_home = tmp.path().join("pyhome");
    let rs_home = tmp.path().join("rshome");
    dg_fixture(&py_home);
    dg_fixture(&rs_home);

    let py_script = bin_dir().join("devgraph.py");
    let py_script = py_script.to_str().unwrap().to_string();
    let rs_bin = env!("CARGO_BIN_EXE_devgraph-rs").to_string();

    // (args, expect same behavior)
    let seq: Vec<Vec<&str>> = vec![
        vec!["init", "new-slug", "--title", "New Slug"],
        vec!["init", "test-slug"],
        vec!["add-node", "test-slug", "task-1", "First task", "task"],
        vec!["add-node", "test-slug", "task-1", "First task", "task"],
        vec!["add-node", "test-slug", "task-2", "Second", "task", "--status", "in_progress", "--owner", "zack"],
        vec!["add-node", "test-slug", "bad-1", "Bad", "bogus-type"],
        vec!["add-edge", "test-slug", "task-1", "enables", "task-2"],
        vec!["add-edge", "test-slug", "task-1", "enables", "task-2"],
        vec!["add-edge", "test-slug", "task-1", "bogus-rel", "task-2"],
        vec!["add-edge", "test-slug", "task-1", "enables", "nope"],
        vec!["set-status", "test-slug", "task-1", "done"],
        vec!["set-status", "test-slug", "task-2", "open"],
        vec!["set-status", "test-slug", "nope", "done"],
        vec!["ready", "test-slug"],
        vec!["blocked", "test-slug"],
        vec!["stats", "test-slug"],
        vec!["validate", "test-slug"],
    ];
    for args in &seq {
        let mut py_args = vec![py_script.as_str()];
        py_args.extend(args.iter());
        let (py_code, py_out, py_err) =
            run("python3", &py_args, &py_home, &[("HOME", py_home.to_str().unwrap())]);
        let mut rs_args = vec![rs_bin.as_str()];
        rs_args.extend(args.iter());
        let (rs_code, rs_out, rs_err) =
            run(&rs_bin, &rs_args[1..], &rs_home, &[("HOME", rs_home.to_str().unwrap())]);
        assert_eq!(py_code, rs_code, "exit differs for {:?}", args);
        // normalize the temp HOME paths (fixtures live in different dirs by design)
        let py_out = py_out.replace(py_home.to_str().unwrap(), "HOME");
        let rs_out = rs_out.replace(rs_home.to_str().unwrap(), "HOME");
        assert_eq!(py_out, rs_out, "stdout differs for {:?}:\n--- py ---\n{}\n--- rs ---\n{}", args, py_out, rs_out);
        // stderr: assertion messages should match; argparse usage text differs by design
        if py_code == 1 {
            // CPython prints a full traceback; the assertion-relevant content
            // is its final line, which the Rust port emits verbatim.
            let py_last = py_err.lines().last().unwrap_or("").trim();
            assert_eq!(py_last, rs_err.trim(), "stderr differs for {:?}", args);
        }
    }
    // final graph files identical modulo timestamps
    for slug in ["test-slug", "new-slug"] {
        let rel = format!("workspace/goals/{}/hidden_files/dev-graph.json", slug);
        let a = norm_ts(&fs::read_to_string(py_home.join(&rel)).unwrap());
        let b = norm_ts(&fs::read_to_string(rs_home.join(&rel)).unwrap());
        assert_eq!(a, b, "graph {} differs", slug);
    }
}

#[test]
fn differential_devgraph_validate_invalid() {
    let tmp = tempfile::tempdir().unwrap();
    let py_home = tmp.path().join("pyhome");
    let rs_home = tmp.path().join("rshome");
    for h in [&py_home, &rs_home] {
        let g = h.join("workspace/goals/bad-slug/hidden_files");
        fs::create_dir_all(&g).unwrap();
        fs::write(
            g.join("dev-graph.json"),
            r#"{
  "graph_id": "bad-slug-dev-graph",
  "nodes": [{"id": "n1", "label": "x", "type": "bogus", "status": "weird", "owner": "muse"}],
  "edges": [{"from": "n1", "rel": "enables", "to": "ghost"}, {"from": "n1", "rel": "nope", "to": "n1"}],
  "last_updated": ""
}"#,
        )
        .unwrap();
    }
    let py_script = bin_dir().join("devgraph.py");
    let rs_bin = env!("CARGO_BIN_EXE_devgraph-rs").to_string();
    let (py_code, py_out, _) = run(
        "python3",
        &[py_script.to_str().unwrap(), "validate", "bad-slug"],
        &py_home,
        &[("HOME", py_home.to_str().unwrap())],
    );
    let (rs_code, rs_out, _) = run(
        &rs_bin,
        &["validate", "bad-slug"],
        &rs_home,
        &[("HOME", rs_home.to_str().unwrap())],
    );
    assert_eq!((py_code, rs_code), (1, 1));
    assert_eq!(py_out, rs_out, "validate output differs:\n--- py ---\n{}\n--- rs ---\n{}", py_out, rs_out);
}

// ---------------------------------------------------------------------------
// enrich-graphs
// ---------------------------------------------------------------------------

const EG_SLUGS: &[&str] = &[
    "litebox-library-os-organelle-execution-substrate",
    "indy-reads-phone-assistant-as-a-real-personal-agent",
    "cloudflare-artifacts-competition-agent-git-platform",
    "graph-hacks-2026-context-forge-falkordb-agent",
    "fail-fast-asymmetric-exocortex",
    "thesis-defense-canon-pl-proven-indy-reads-slice",
    "stolen-ssd-recovery",
    "bougie-apartment-fund",
    "cutecity-operational-launch",
    "cute-tentacle-cloud-city-autonomous-build",
];

fn eg_fixture(home: &Path) {
    for slug in EG_SLUGS {
        let g = home.join(format!("workspace/goals/{}/hidden_files", slug));
        fs::create_dir_all(&g).unwrap();
        // pre-existing node with an id the plan also merges: label gets
        // enriched, status must NOT regress (idempotency check)
        let graph = format!(
            r#"{{
  "graph_id": "{}-dev-graph",
  "nodes": [
    {{"id": "goal-root", "label": "{} root", "type": "goal", "status": "open", "owner": "muse"}},
    {{"id": "task-assess-userland", "label": "OLD LABEL", "type": "task", "status": "done", "owner": "x", "evidence": "OLD"}},
    {{"id": "extra-node", "label": "BLOCKED: something stuck", "type": "risk", "status": "in_progress", "owner": "muse"}}
  ],
  "edges": [
    {{"from": "extra-node", "to": "goal-root", "type": "part_of"}},
    {{"from": "extra-node", "to": "goal-root", "type": "custom-rel"}}
  ],
  "last_updated": ""
}}"#,
            slug, slug
        );
        fs::write(g.join("dev-graph.json"), graph).unwrap();
    }
    // one extra project NOT in the plan (master must include it)
    let g = home.join("workspace/goals/extra-project/hidden_files");
    fs::create_dir_all(&g).unwrap();
    fs::write(
        g.join("dev-graph.json"),
        r#"{
  "graph_id": "extra-project-dev-graph",
  "nodes": [{"id": "goal-root", "label": "Extra", "type": "goal", "status": "open", "owner": "muse"}],
  "edges": [],
  "last_updated": ""
}"#,
    )
    .unwrap();
    fs::create_dir_all(home.join("workspace/dev-graph")).unwrap();
    // ledger fixtures with edge cases
    let long_claim = "c".repeat(300);
    let ledger = format!(
        "{{\"seq\": 1, \"ts\": \"2026-10-10T00:00:00Z\", \"actor\": \"muse\", \"claim\": \"first claim\", \"evidence_grade\": \"PROVEN\"}}\n\
         {{\"seq\": 2, \"timestamp\": \"2026-10-10T01:00:00Z\", \"actor\": \"lane\", \"summary\": \"fallback summary\", \"verdict\": \"ESTABLISHED\"}}\n\
         {{\"seq\": 3, \"actor\": \"x\", \"action\": \"did a thing\"}}\n\
         {{\"seq\": 4, \"ts\": \"2026-10-10T03:00:00Z\", \"actor\": \"muse\", \"claim\": \"{}\"}}\n\
         not json at all\n\
         {{\"seq\": 5, \"ts\": \"\", \"actor\": \"muse\", \"claim\": \"\", \"summary\": \"empty claim falls through\"}}\n",
        long_claim
    );
    fs::create_dir_all(home.join("ledger")).unwrap();
    fs::write(home.join("ledger/ledger-0001.jsonl"), &ledger).unwrap();
    fs::write(home.join("ledger/ledger-0002.jsonl"), "{\"seq\": 6}\n").unwrap();
}

fn norm_now(s: &str) -> String {
    let re = regex::Regex::new(r#""last_updated": "[^"]*""#).unwrap();
    re.replace_all(s, r#""last_updated": "NOW""#).into_owned()
}

#[test]
fn differential_enrich_graphs() {
    let tmp = tempfile::tempdir().unwrap();
    let py_home = tmp.path().join("pyhome");
    let rs_home = tmp.path().join("rshome");
    eg_fixture(&py_home);
    eg_fixture(&rs_home);

    let py_script = bin_dir().join("enrich-graphs.py");
    let rs_bin = env!("CARGO_BIN_EXE_enrich-graphs-rs").to_string();
    let (py_code, py_out, py_err) = run(
        "python3",
        &[py_script.to_str().unwrap()],
        &py_home,
        &[("HOME", py_home.to_str().unwrap())],
    );
    let (rs_code, rs_out, rs_err) = run(
        &rs_bin,
        &[],
        &rs_home,
        &[("HOME", rs_home.to_str().unwrap())],
    );
    assert_eq!(py_code, rs_code, "exit differs: py_err={}", py_err);
    assert_eq!(py_out, rs_out, "stdout differs:\n--- py ---\n{}\n--- rs ---\n{}", py_out, rs_out);
    assert!(rs_err.is_empty(), "rs stderr: {}", rs_err);

    // idempotency: run both a second time, outputs must be stable
    let (py_code2, py_out2, _) = run(
        "python3",
        &[py_script.to_str().unwrap()],
        &py_home,
        &[("HOME", py_home.to_str().unwrap())],
    );
    let (rs_code2, rs_out2, _) = run(&rs_bin, &[], &rs_home, &[("HOME", rs_home.to_str().unwrap())]);
    assert_eq!((py_code2, rs_code2), (0, 0));
    assert_eq!(py_out2, rs_out2);

    // compare all written artifacts, normalized for timestamps
    let mut rels: Vec<String> = Vec::new();
    for slug in EG_SLUGS.iter().chain(["extra-project"].iter()) {
        rels.push(format!("workspace/goals/{}/hidden_files/dev-graph.json", slug));
    }
    rels.push("workspace/dev-graph/master.json".to_string());
    for f in ["graphs.json", "integrations.json", "ledger.json"] {
        rels.push(format!("workspace/dashboard/data/{}", f));
    }
    for rel in &rels {
        let a = norm_now(&fs::read_to_string(py_home.join(rel)).unwrap());
        let b = norm_now(&fs::read_to_string(rs_home.join(rel)).unwrap());
        assert_eq!(a, b, "artifact {} differs:\n--- py ---\n{}\n--- rs ---\n{}", rel, &a[..a.len().min(2000)], &b[..b.len().min(2000)]);
    }
}
