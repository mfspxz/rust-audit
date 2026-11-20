# RUST AUDIT — "everything that can possibly be rust shall be rust"

Standing order (Zack, 2026-10-10 ~19:01 PDT). Coordinator: rust-audit subagent.
Scope: ~/workspace non-Rust code (Python, JS/TS, shell). Glue-only stays. Platform-mandated stays.

## Method
1. Mechanical inventory: 7,786 files with LOC (`/tmp/rust-audit-loc.csv`, `/tmp/rust-audit-files.txt`).
2. Convertibility score per unit: HIGH = pure computation/logic; MED = mixed with thin platform edges;
   LOW = glue-only or platform-mandated (browser JS, Workers, thin CLI wrappers).
3. Conversion protocol per unit: Rust implementation → tests green → behavior-equivalence
   check (differential test vs original) → one commit (`rust-audit: <unit>`) →
   original marked DEPRECATED (archive-don't-delete, never deleted, still runs) →
   organelle manifest per ORGANELLE-MIGRATION-STANDARD.md.
4. Never break working systems. Never touch secrets. No destructive git ops.

## Exclusions (not his code / not convertible)
| Unit | Files | LOC | Reason |
|---|---|---|---|
| security-landscape | ~4,100 | ~880K | upstream git clones (ffuf, nuclei, jadx…) — not his code |
| remote-repos | 1,798 | — | cloned repos (diogenes, mneme…) — not his code |
| cutecity-worker/js | 15 | 38,121 | Cloudflare Worker — platform-mandated JS |
| exchange worker.js | — | — | Cloudflare Worker — platform-mandated JS |
| indy-reads web/ JS | 19 | 3,136 | browser JS — platform-mandated |
| .local, skills, mcp-servers | ~60 | ~5K | glue-only adapters |
| falkordb-*, .scratch, venvs, target/ | — | — | scratch/vendored — excluded |

## Inventory (his code, scored)

| Unit | Lang | Files | LOC | Score | Notes |
|---|---|---|---|---|---|
| proof-ledger/projection.py | py | 1 | 380 | HIGH | **CONVERTED 2026-10-10**: Rust port existed (`pl project`, rs/src/projection.rs); differential test byte-identical; .py DEPRECATED, commit 97ebaff |
| bin/secret-scrub.py | py→rs | 1 | ~300 | HIGH | pre-commit gate, pure regex+entropy scan — **CONVERTED 2026-10-10** (converter A: 52/52 tests, differential byte-identical, commits in rust-audit/rs/) |
| bin/extract-and-scrub.py | py→rs | 1 | 103 | HIGH | pure scan/redact — **CONVERTED 2026-10-10** (converter A: 52/52 tests, differential byte-identical, commits in rust-audit/rs/) |
| bin/vault-export.py | py→rs | 1 | 72 | HIGH | pure JSON transform — **CONVERTED 2026-10-10** (converter A: 52/52 tests, differential byte-identical, commits in rust-audit/rs/) |
| bin/devgraph.py | py→rs | 1 | 173 | HIGH | JSON graph ops CLI — **CONVERTED 2026-10-10** (converter A: 52/52 tests, differential byte-identical, commits in rust-audit/rs/) |
| bin/enrich-graphs.py | py→rs | 1 | 261 | HIGH | JSON graph ops — **CONVERTED 2026-10-10** (converter A: 52/52 tests, differential byte-identical, commits in rust-audit/rs/) |
| bin/keyman.py | py | 1 | 186 | MED | Cloudflare API edges — queue after HIGHs |
| bin/github-api-push.py | py | 1 | 77 | MED | HTTP glue (ureq-able) — queue after HIGHs |
| bin/vault-to-keepassxc.py | py | 1 | 98 | MED | subprocess-driven — queue after HIGHs |
| compute/py | py | 202 | 58,897 | MIX | **TRIAGED+5 CONVERTED 2026-10-10** (converter B): scored HIGH=26/MED=28/LOW=24/TEST=124 → compute-inventory.md; top-5 HIGH → rust-audit/rs-compute/ (flags, goaltypes, gemini_rpm, retry, prompts); 32 unit tests + 668 differential cases byte-identical; .py DEPRECATED; organelle manifests valid |
| dogfood (track-a/b apps) | py | 1,690 | 501,146 | LOW/MED | generated product apps, experimental — bulk convert NOT value-ordered; convert individually if a product ships |
| longtail/py | py | 90 | 26,291 | MIX | client projects — score per project before touching |
| kaggle-qwen/py | py | 58 | 16,381 | MED | launch/controller scripts — thin edges |
| cutecity-git/py | py | 62 | 13,771 | MED | git automation glue — score per file |
| verifier-mission/py | py | 41 | 13,670 | ? | check what this is |
| panopticon/py | py | 70 | 10,265 | ? | check what this is |
| bike-app/drain-gps.py etc | py | 6 | 506 | HIGH | GPS math — small, queue |
| chat-ingest/py | py | 35 | 4,224 | MED | ingest glue |
| ts-spaces/js | js | 30 | 21,779 | LOW | research-space web JS — browser-ish, stays |
| indy-reads/py | py | 8 | 1,034 | MED | check usage |
| full-send/py | py | 6 | 623 | MED | driver orchestration — subprocess-heavy, stays py for now |
| tentacle-corp/sh, .local/sh, bin/sh | sh | ~30 | ~2.5K | LOW | glue scripts — stay |
| ~/ledger/ledger.py | py | 1 | 72 | HIGH | OUT OF SCOPE dir (~/ledger) but the backbone — flagged for parent decision |

## Conversions completed
2. **bin/ × 5 → rust-audit/rs/** (2026-10-10, converter A): secret-scrub-rs, extract-and-scrub-rs, vault-export-rs, devgraph-rs, enrich-graphs-rs. 52/52 tests green (45 unit + 7 differential); differential corpora byte-identical incl. secret-scrub edge cases; .py files DEPRECATED (commit 909c659 in bin repo); organelle manifests schema-valid (tier-A commit e2e3a10). Cutover NOT executed — 8 pre-commit hooks still run Python; parent decision pending.
1. **proof-ledger/projection.py → `pl project`** (2026-10-10): Rust port pre-existed with
   integration tests (5/5 green); differential test on synthetic ledger (claim, assertion,
   verification, orphan-stub, late-claim-merge, unknown-kind) → byte-identical output.
   Python marked DEPRECATED (header), still runs. Commit `97ebaff` (selective staging;
   rust-nightly.log + ledger.jsonl left uncommitted). Note: `cargo test --lib` currently
   fails to compile on pre-existing organelle.rs test errors (uncommitted tree changes by
   another worker — not touched); integration target `--test projection` green 5/5.

## Remaining queue (value order)
1. bin/ HIGH scripts — DONE (converter A)
2. compute/py triage + top-5 HIGH — DONE (converter B); remaining HIGH queue: pipeline/workorder.py, partition.py, code_snapshot.py, artifact_cache.py, errors.py, nvidia_rpm.py, build_matrix.py, warroom.py
3. bike-app GPS math
4. bin/ MED scripts (keyman, github-api-push, vault-to-keepassxc)
5. longtail / cutecity-git / panopticon / verifier-mission per-file scoring
6. ~/ledger/ledger.py — needs parent call (outside ~/workspace)
7. dogfood apps — only if a product ships
