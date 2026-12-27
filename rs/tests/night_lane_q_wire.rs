//! Night lane Q wire, registry row 167: enrich-graphs-rs production
//! binary over a temp HOME fixture (10 plan slugs + ledger tail).
//! Enrichment merges by id without regressing status, master +
//! dashboard artifacts are written (dev-graph dir created, not
//! assumed), a second run is idempotent, and a missing graph file
//! is a loud exit-1 denial. Real ~/workspace and ~/ledger untouched.
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SLUGS: &[&str] = &[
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

fn fixture(tag: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("enrich-laneq-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    for slug in SLUGS {
        let dir = home.join("workspace/goals").join(slug).join("hidden_files");
        fs::create_dir_all(&dir).unwrap();
        // pre-existing node the plan also carries, status done: merge
        // must enrich label/evidence but never regress status.
        fs::write(
            dir.join("dev-graph.json"),
            "{\"nodes\":[{\"id\":\"goal-root\",\"label\":\"Goal\",\"type\":\"goal\",\"status\":\"done\",\"owner\":\"zack\",\"evidence\":\"PROVEN\"},{\"id\":\"task-assess-userland\",\"label\":\"old\",\"type\":\"task\",\"status\":\"done\",\"owner\":\"x\",\"evidence\":\"UNKNOWN\"}],\"edges\":[]}",
        )
        .unwrap();
    }
    let ledger = home.join("ledger");
    fs::create_dir_all(&ledger).unwrap();
    fs::write(
        ledger.join("ledger-0001.jsonl"),
        "{\"ts\":\"2026-12-27T00:00:00Z\",\"actor\":\"lane-q\",\"claim\":\"wire\"}\n",
    )
    .unwrap();
    home
}

fn run(home: &PathBuf) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_enrich-graphs-rs"))
        .env("HOME", home)
        .output()
        .unwrap()
}

#[test]
fn row167_wire_sequence() {
    let home = fixture("seq");
    let o = run(&home);
    assert!(
        o.status.success(),
        "enrich failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    let stdout = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(stdout.contains("master: 10 projects"), "{stdout}");

    let ws = home.join("workspace");
    for f in [
        "dev-graph/master.json",
        "dashboard/data/graphs.json",
        "dashboard/data/integrations.json",
        "dashboard/data/ledger.json",
    ] {
        assert!(ws.join(f).exists(), "missing {f}");
    }
    let master = fs::read_to_string(ws.join("dev-graph/master.json")).unwrap();
    assert!(master.contains("master-exocortex"), "{master}");

    let g = fs::read_to_string(
        ws.join("goals").join(SLUGS[0]).join("hidden_files/dev-graph.json"),
    )
    .unwrap();
    assert!(g.contains("task-hostile-tests"), "plan nodes merged: {g}");
    // status never regressed for the pre-existing done node
    let assess = g.split("task-assess-userland").nth(1).unwrap();
    assert!(assess[..assess.len().min(300)].contains("\"done\""), "{assess}");

    // idempotent: second run, node count stable
    let count1 = g.matches("\"id\":").count();
    let o = run(&home);
    assert!(o.status.success());
    let g2 = fs::read_to_string(
        ws.join("goals").join(SLUGS[0]).join("hidden_files/dev-graph.json"),
    )
    .unwrap();
    assert_eq!(g2.matches("\"id\":").count(), count1, "second run duplicated nodes");

    // denial: a missing plan graph is exit 1 naming the path
    let home2 = fixture("missing");
    fs::remove_file(
        home2.join("workspace/goals").join(SLUGS[3]).join("hidden_files/dev-graph.json"),
    )
    .unwrap();
    let o = run(&home2);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains(SLUGS[3]),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&home2);
}
