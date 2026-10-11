# compute/py inventory — rust-audit Phase 1 (2026-10-10)

202 .py files: HIGH=26 MED=28 LOW=24 TEST=124 (skipped: 3 probes ~2 lines each, no code)

HIGH = pure computation/logic. MED = thin platform edges. LOW = glue/orchestration. TEST = tests dirs/files, not converted directly.

| score | LOC | path | purpose |
|---|---|---|---|
| HIGH | 96 | `./adapters/gemini_rpm.py` | Deterministic Gemini rate limiter — 10 RPM hard ceiling. Measured 2026-10-08: 5 rapid sequ |
| HIGH | 137 | `./build_matrix.py` | Build the final agreement/disagreement matrix: my verdict vs Gemini's independent read, wi |
| HIGH | 83 | `./dogfood-inputs/track-c/contactnotes/contactnotes.py` | Tiny contact notes: record fictional contacts with context notes. Operator-authored determ |
| HIGH | 241 | `./envelope.py` | lucidota-receipt/1 envelope — Python glue port. This is NOT a second envelope. It is a byt |
| HIGH | 149 | `./errors.py` | Consistent input-file policy (RT-C14). Before this module, corrupt-input handling was arbi |
| HIGH | 104 | `./nvidia_rpm.py` | Deterministic NVIDIA rate limiter — 39 RPM hard ceiling. 39 requests/minute is a HARD MAXI |
| HIGH | 104 | `./operator-artifacts/track-g/album-curator/curator.py` | album-curator: build a diverse photo album manifest from a directory. Scans a directory fo |
| HIGH | 93 | `./operator-artifacts/track-g/audio-summarizer/summarizer.py` | audio-summarizer: extractive summaries of voice-memo transcripts. Reads a plain-text trans |
| HIGH | 125 | `./operator-artifacts/track-g/media-tagger/tagger.py` | media-tagger: tag photo files with sidecar JSON tags. Tags live in a sidecar file next to  |
| HIGH | 126 | `./operator-artifacts/track-g/podcast-clipper/clipper.py` | podcast-clipper: find highlight clips in a transcript. Reads a transcript (lines of "[MM:S |
| HIGH | 146 | `./operator-artifacts/track-k/collectors/collect_deps.py` | collect_deps.py — dependency inventory evidence collector (deterministic). Parses lockfile |
| HIGH | 187 | `./operator-artifacts/track-k/gate_runner.py` | gate_runner.py — deterministic release-gate evaluator (Phase 4). Reads a repo's evidence b |
| HIGH | 118 | `./pipeline/artifact_cache.py` | Content-addressed artifact cache for deterministic units. Adoption sprint 2026-10-10 (cf.  |
| HIGH | 967 | `./pipeline/code_snapshot.py` | pipeline.code_snapshot — import-time code-identity snapshot machinery. STDLIB ONLY. This m |
| HIGH | 40 | `./pipeline/flags.py` | PIPE-006 -- pipeline feature flags. Exact contract: SPEC/11-migration.md section 3. PIPELI |
| HIGH | 94 | `./pipeline/goaltypes.py` | PIPE-003 — goal-type registry (lucidota-sched/1). The registry maps goal type ids to their |
| HIGH | 539 | `./pipeline/partition.py` | PIPE-003 — Partition / Group ops + subdivision rule (lucidota-sched/1). Deterministic stru |
| HIGH | 334 | `./pipeline/prompts.py` | PIPE-001 -- Prompts registry: distribute, never author (lucidota-sched/1). The registry ma |
| HIGH | 250 | `./pipeline/retry.py` | PIPE-009 — fixed retry rules for the compute pipeline. Deterministic, per-class, tier-awar |
| HIGH | 1047 | `./pipeline/workorder.py` | PIPE-002 -- Work-order structural parser. Plain-text work order -> ``lucidota-sched/1#type |
| SKIP | 2 | `./probe_a.py` | no code (2-line stub) |
| SKIP | 2 | `./probe_c.py` | no code (2-line stub) |
| SKIP | 2 | `./probe_d.py` | no code (2-line stub) |
| HIGH | 97 | `./shadow_trial5_divcheck.py` | Trial-5 seeded divergence check: force ORDER_DIFF via harness injection. Takes a real tria |
| HIGH | 70 | `./shadow_trial5_divergence.py` | PIPE-010 Trial 5 seeded divergence check (outside acceptance windows). Hand-built fixture  |
| HIGH | 128 | `./warroom.py` | War-room prompt packer for Ultra calls (scarce-compute protocol, section 7). An Ultra call |
| MED | 154 | `./adapters/ai_router.py` | ai-router adapter — Zack's free failover router worker as a compute source. Declared lanes |
| MED | 252 | `./adapters/gemini.py` | Gemini adapter — Google hosted inference as a compute source. Direct REST against generati |
| MED | 535 | `./adapters/litebox.py` | LiteBox adapter — sandboxed organelle execution as a compute source. LiteBox is the execut |
| MED | 203 | `./adapters/nvidia.py` | NVIDIA adapter — the first compute source under the microscope. Provider-specific behavior |
| MED | 130 | `./boundary_tests_gen.py` | boundary test-case generator (math + router) |
| MED | 317 | `./budget.py` | Scarce-budget enforcer for the compute router. Enforces the NVIDIA scarce-compute budget ( |
| MED | 212 | `./contracts.py` | Universal compute-source contracts. Provider-neutral. No `if provider == ...` outside adap |
| MED | 467 | `./court.py` | Court — the constitutional DONE gate. "DONE" is not a statement a worker is permitted to m |
| MED | 360 | `./dispatch.py` | Dispatch supervision protocol — closes RT-C7 (CRITICAL). OperatorDispatch was an unsupervi |
| MED | 183 | `./gen_envelope_vectors.py` | Generate the shared envelope cross-implementation test-vector corpus. Source of truth for  |
| MED | 65 | `./generality_proof.py` | Generality proof: the compute protocol is provider-neutral. Routes task vectors through re |
| MED | 200 | `./governor.py` | Compute Governor — the enforcement layer. MUSE IS A WORKER. THE GOVERNOR OWNS ALLOCATION.  |
| MED | 447 | `./independent_verifier.py` | INDEPENDENT VERIFIER for the compute-governor claim (governor-deterministic-routing, class |
| MED | 719 | `./integrity.py` | File integrity for the compute trust layer — closes falsification RT-C1. Trust files (regi |
| MED | 267 | `./ledger.py` | Universal append-only execution ledger. This is the canonical execution stream for ALL com |
| MED | 287 | `./merge.py` | Test-gated merge for the compute factory (FACTORY-FIX-001). The integration bottleneck was |
| MED | 1067 | `./pipeline/allocate.py` | PIPE-004 -- Allocator: tiered Assign + Schedule + quota math. Minimal-pipeline allocator ( |
| MED | 1806 | `./pipeline/checks.py` | PIPE-007 — deterministic check ops (per-tier completion). Minimal-architecture check layer |
| MED | 558 | `./pipeline/driver_guards.py` | PIPE driver guards — tier checks + fixed retry loop + quota guards. Goals 4-5 of the drive |
| MED | 1084 | `./pipeline/falsification.py` | Tamper-evident falsification log (HIGH J-020 2026-10-10). The falsification log (~/workspa |
| MED | 153 | `./pipeline/receipt_export.py` | Export sealed run receipts to standard attestation formats. EXPORT ONLY. The canonical sea |
| MED | 254 | `./pipeline/rigor_policy.py` | Machine enforcement of rigor_policy.yaml (Zack's rigor contract). Sources: RIGOR-AUDIT.md  |
| MED | 1087 | `./pipeline/shadow.py` | PIPE-010 -- shadow wiring: plan builder + divergence comparator. SPEC: 11-migration.md sec |
| MED | 333 | `./pipeline/synthetic_dispatch.py` | PIPE-010 synthetic dispatch harness: deterministic completion for trials. Trial 4 proved t |
| MED | 175 | `./queue.py` | Production queue — the governor drains real work, not synthetic tasks. Each entry: task_id |
| MED | 297 | `./recovery.py` | Crash recovery for the compute stack — war-001-recovery. Closes the court's RECOVERY gate. |
| MED | 421 | `./registry.py` | Source registry + hard-constraint filtering (spec 16). Sources register with measured capa |
| MED | 1231 | `./router.py` | Deterministic compute router — policy engine, not a model. DECISION = F(task, source_regis |
| LOW | 176 | `./adapters/subprocess_adapter.py` | subprocess adapter — local shell/python execution as a compute source. Measured capabiliti |
| LOW | 249 | `./bench_router.py` | Differential benchmark: deterministic lexicographic router vs baselines. Workload: 200 syn |
| LOW | 1802 | `./burn.py` | Burn engine — sustained parallel dispatch just under measured ceilings. Lanes (hard ceilin |
| LOW | 177 | `./canon_court_e2e.py` | End-to-end: canon state -> court verdict (wave-4). Exercises the real wiring: `canon snaps |
| LOW | 93 | `./gemini_gate_review.py` | Gemini independent review pass for the 11 governor gates. Depenaudit H-2 (2026-10-09): OPT |
| LOW | 105 | `./operator-artifacts/track-g/ringtone-maker/ringtone.py` | ringtone-maker: trim audio files down to ringtone length. Takes an input audio file and pr |
| LOW | 152 | `./operator-artifacts/track-g/voice-memo-log/memolog.py` | voice-memo-log: a journal for voice memos. Log voice memos as timestamped text entries (tr |
| LOW | 154 | `./operator-artifacts/track-k/collectors/collect_build.py` | collect_build.py — build + test evidence collector (deterministic). Creates a git worktree |
| LOW | 139 | `./operator-artifacts/track-k/collectors/collect_license.py` | collect_license.py — license + provenance evidence collector (deterministic). Inventories  |
| LOW | 310 | `./operator-artifacts/track-k/collectors/collect_secrets.py` | collect_secrets.py — full-history secret scan evidence collector (deterministic). Scans a  |
| LOW | 142 | `./operator-artifacts/track-k/proof_gate.py` | proof_gate.py — adversarial proof battery for gate_runner.py (deterministic). Constructs s |
| LOW | 328 | `./organelles/adapter.py` | compute organelle surface adapter (Tier B). Thin unix-socket JSON-lines adapter between th |
| LOW | 54 | `./pipeline/__init__.py` | pipeline package init — import-time code-identity snapshot. This init runs before ANY pipe |
| LOW | 572 | `./pipeline/dispatch.py` | PIPE-011 -- enforced canary dispatch gate, kill handling, reconcile. Phase 2 of SPEC/11-mi |
| LOW | 3762 | `./pipeline/driver.py` | pipeline.driver — CLI driver for the batch-compile pipeline. Work order (~/workspace/batch |
| LOW | 458 | `./pipeline/driver_dispatch.py` | PIPE-005 dispatch engine for the pipeline driver. Goal 3 of ~/workspace/batch-compile/driv |
| LOW | 610 | `./pipeline/live_adapters.py` | Live provider adapters for ``python3 -m pipeline.driver --live``. Each class implements `` |
| LOW | 246 | `./pipeline/wave_reconcile.py` | Wave accounting reconciliation CLI (RIGOR R-4, R-10). Given a wave number, reads the defec |
| LOW | 929 | `./pipeline/worker.py` | PIPE-005 -- Worker runtime: tier-scoped envelopes (lucidota-sched/1). Builds the progressi |
| LOW | 108 | `./proof-c11.py` | Proof for track-e batch4-cycle11 (J-013 collusion tripwire + J-022 smuggling flags). Repla |
| LOW | 136 | `./shadow_trial4.py` | PIPE-010 Trial 4 driver: 3 STOPFILE-bounded shadow burn windows. Resume-capable: state liv |
| LOW | 107 | `./shadow_trial4_analyze.py` | PIPE-010 Trial 4 analysis: per-window acceptance on clean numbers. Reads plans + receipts, |
| LOW | 146 | `./shadow_trial5.py` | PIPE-010 Trial 5 driver: 3 STOPFILE-bounded SYNTHETIC shadow windows. Trial 4 measured not |
| LOW | 147 | `./shadow_trial5_analyze.py` | PIPE-010 Trial 4 analysis: per-window acceptance on clean numbers. Reads plans + receipts, |
| TEST | 287 | `./court_identity_tests.py` | Court + ledger-identity regression tests — RT-2026-10-08-COURT-EXEC (HIGH) and RT-2026-10- |
| TEST | 246 | `./dispatch_tests.py` | Dispatch supervision tests — RT-C7 acceptance. Isolated: DISPATCHES_PATH, QUEUE_PATH, and  |
| TEST | 312 | `./envelope_test.py` | Cross-language envelope equivalence: compute/envelope.py (Python) vs proof-ledger/rs/src/e |
| TEST | 191 | `./errors_tests.py` | Input-policy tests — RT-C14 regression suite. The policy: CORRUPT -> raise CorruptInput (f |
| TEST | 214 | `./governor_tests.py` | Governor test suite — section 38. The policy as executable proofs. Every test runs the rea |
| TEST | 117 | `./independent_verifier_tests.py` | Tests for independent_verifier.py — the harness must be trustworthy itself. Covers: gate-d |
| TEST | 324 | `./integrity_tests.py` | Integrity tests — falsification RT-C1 regression suite. Every test here exists because the |
| TEST | 199 | `./ledger_float_tests.py` | LEDGER-FLOAT-1 regression tests (2026-10-08). The envelope spec forbids floats absolutely  |
| TEST | 113 | `./mediums_tests.py` | Medium-findings regression tests — war-001-mediums. RT-C3 (honest provenance), RT-C13 (unk |
| TEST | 83 | `./operator-artifacts/track-g/album-curator/test_curator.py` | Tests for album-curator (curator.py). Run: python3 -m pytest test_curator.py -q |
| TEST | 81 | `./operator-artifacts/track-g/audio-summarizer/test_summarizer.py` | Tests for audio-summarizer (summarizer.py). Run: python3 -m pytest test_summarizer.py -q |
| TEST | 99 | `./operator-artifacts/track-g/media-tagger/test_tagger.py` | Tests for media-tagger (tagger.py). Run: python3 -m pytest test_tagger.py -q |
| TEST | 97 | `./operator-artifacts/track-g/podcast-clipper/test_clipper.py` | Tests for podcast-clipper (clipper.py). Run: python3 -m pytest test_clipper.py -q |
| TEST | 96 | `./operator-artifacts/track-g/ringtone-maker/test_ringtone.py` | Tests for ringtone-maker (ringtone.py). Run: python3 -m pytest test_ringtone.py -q |
| TEST | 92 | `./operator-artifacts/track-g/voice-memo-log/test_memolog.py` | Tests for voice-memo-log (memolog.py). Run: python3 -m pytest test_memolog.py -q |
| TEST | 96 | `./organelles/test_organelles.py` | Tier-B organelle validation tests for compute. Run: python3 test_organelles.py (pytest-com |
| TEST | 109 | `./pipeline/adopt_envelope_test.py` | Adoption sprint 2026-10-10: receipt envelope export (in-toto/SLSA). EXPORT ONLY -- the can |
| TEST | 184 | `./pipeline/adopt_phaseB_test.py` | Adoption sprint 2026-10-10, Phase B: driver.py wiring. B1: signature_scheme in the canonic |
| TEST | 101 | `./pipeline/adopt_severity_cache_test.py` | Adoption sprint 2026-10-10: check severities + artifact cache. Severity model: additive on |
| TEST | 93 | `./pipeline/adopt_unicode_test.py` | Adoption sprint 2026-10-10, unicode layer (checks.py only). DICP regrounding: _strip_defau |
| TEST | 580 | `./pipeline/allocate_test.py` | PIPE-004 acceptance tests: tiered Assign + Schedule + quota math. 0 provider calls. Simula |
| TEST | 437 | `./pipeline/checks_test.py` | PIPE-007 acceptance tests — deterministic check ops. Zero provider calls. |
| TEST | 266 | `./pipeline/demo_e2e_test.py` | PIPE §13 end-to-end acceptance demo. Synthetic plain-text work order -> parse_workorder -> |
| TEST | 319 | `./pipeline/dispatch_test.py` | PIPE-011 enforced canary tests. 0 provider calls. Covers: scope parsing, the plan-enforced |
| TEST | 193 | `./pipeline/driver_laneA_test.py` | Lane-A tests for pipeline.driver (Goals 1+2: CLI + dry-run). Run: cd ~/workspace/compute/p |
| TEST | 401 | `./pipeline/driver_laneB_test.py` | Lane B tests: driver_dispatch.py (Goal 3 of the driver work order). Zero provider calls: F |
| TEST | 413 | `./pipeline/driver_laneC_test.py` | Driver guards tests (Goals 4-5): tier checks, retry loop, quota guards. No provider calls. |
| TEST | 736 | `./pipeline/driver_test.py` | Driver tests (Goals 6-8): the full pipeline.driver suite. Run: cd ~/workspace/compute/pipe |
| TEST | 375 | `./pipeline/falsification_test.py` | Tests for pipeline/falsification.py (HIGH J-020 2026-10-10). The falsification log was for |
| TEST | 87 | `./pipeline/fold_separation_test.py` | Fold-file separation regression tests. Two writers shared one file (trial 5): the burn eng |
| TEST | 71 | `./pipeline/goaltypes_test.py` | PIPE-003 acceptance: goal-type registry. Run: cd ~/workspace/compute/pipeline && python3 - |
| TEST | 230 | `./pipeline/ledger_contract_test.py` | PIPE-008 — pipeline ledger contract pin (conformance test). Pins the contract between the  |
| TEST | 436 | `./pipeline/live_adapters_test.py` | Live adapter tests: GeminiDirectAdapter with an injected fake generator. Run: cd ~/workspa |
| TEST | 371 | `./pipeline/partition_test.py` | PIPE-003 acceptance: Partition / Group ops + subdivision rule. Run: cd ~/workspace/compute |
| TEST | 161 | `./pipeline/ph_cycle17_test.py` | Product-hardening batch 6, cycle 17: code-identity expansion. - MEDIUM code_version gaps ( |
| TEST | 173 | `./pipeline/ph_cycle18_test.py` | Product-hardening batch 6, cycle 18: citation resolution. - MEDIUM citation-resolution (wa |
| TEST | 80 | `./pipeline/ph_cycle19_test.py` |  |
| TEST | 174 | `./pipeline/ph_cycle1_test.py` | Product-hardening cycle 1: driver mode confusion + allocator input edges. PH-C1-001 [MED]: |
| TEST | 122 | `./pipeline/ph_cycle20_test.py` |  |
| TEST | 132 | `./pipeline/ph_cycle21_test.py` |  |
| TEST | 218 | `./pipeline/ph_cycle22_test.py` | Track E batch8-cycle22: ledger-anchored legacy pin (wave11 HIGH). The batch-6 witness pin  |
| TEST | 165 | `./pipeline/ph_cycle23_test.py` | Track E batch8-cycle23: git trust root + per-unit citation refs. - MEDIUM git trust-root m |
| TEST | 66 | `./pipeline/ph_cycle24_test.py` | Track E batch8-cycle24: unrecorded config alongside the code ref. - LOW wave11 code-ref en |
| TEST | 79 | `./pipeline/ph_cycle25_test.py` |  |
| TEST | 112 | `./pipeline/ph_cycle26_test.py` |  |
| TEST | 87 | `./pipeline/ph_cycle27_test.py` |  |
| TEST | 192 | `./pipeline/ph_cycle29_test.py` |  |
| TEST | 112 | `./pipeline/ph_cycle31_test.py` | Product-hardening batch 11, cycle 31: import-vs-seal TOCTOU. - MEDIUM wave14 code-ref bind |
| TEST | 123 | `./pipeline/ph_cycle32_test.py` | Product-hardening batch 11, cycle 32: ASCII leet folding. - MEDIUM wave14 ASCII leetspeak  |
| TEST | 81 | `./pipeline/ph_cycle33_test.py` | Product-hardening batch 11, cycle 33: two LOWs. - LOW wave14 U+180F evades Cf stripping: _ |
| TEST | 140 | `./pipeline/ph_cycle34_test.py` | Product-hardening batch 12, cycle 34: self-citation unsatisfiable (wave15 MEDIUM). The bat |
| TEST | 99 | `./pipeline/ph_cycle35_test.py` | Product-hardening batch 12, cycle 35: anchor applicability (wave15 LOW) + branch-ref top-l |
| TEST | 124 | `./pipeline/ph_cycle36_test.py` | Product-hardening batch 12, cycle 36: ledger-layer pin uniqueness (wave15 LOW). First-writ |
| TEST | 120 | `./pipeline/ph_cycle37_test.py` | ph_cycle37_test.py — import-snapshot placement (wave18 MEDIUM, batch15). History: the batc |
| TEST | 116 | `./pipeline/ph_cycle38_test.py` |  |
| TEST | 150 | `./pipeline/ph_cycle39_test.py` |  |
| TEST | 291 | `./pipeline/ph_cycle40_test.py` | PH cycle 40: run isolation (track-a cycle-9 HIGH). Concurrent --live drivers share ~/works |
| TEST | 193 | `./pipeline/ph_cycle41_test.py` | PH cycle 41: J-008 inversion + T3 code-artifact false positives. J-008: _t3_goal_keywords  |
| TEST | 66 | `./pipeline/ph_cycle42_test.py` | PH cycle 42: J-021 t1-coherence blind spot — honest labeling. t1-coherence verifies intern |
| TEST | 81 | `./pipeline/ph_cycle43_test.py` | ph_cycle43_test.py — snapshot entry-point independence (wave18 MEDIUM). The batch-13 snaps |
| TEST | 90 | `./pipeline/ph_cycle44_test.py` |  |
| TEST | 199 | `./pipeline/ph_cycle45_test.py` | PH cycle 45: atomic stale-claim takeover (wave19 HIGH) + claim-file type discipline (wave1 |
| TEST | 188 | `./pipeline/ph_cycle46_test.py` | PH cycle 46: J-008 strip rework (wave19 HIGH). The cycle-41 fix stripped only LEADING inst |
| TEST | 268 | `./pipeline/ph_cycle47_test.py` | PH cycle 47: T3 code/prose gaming defenses + J-021 label surfacing (wave19 MEDIUMs). T3 (c |
| TEST | 195 | `./pipeline/ph_cycle48_test.py` | ph_cycle48_test.py — wave20 sys.modules pre-seeding fix (batch17). The import-time snapsho |
| TEST | 186 | `./pipeline/ph_cycle49_test.py` | PH cycle 49: J-008 strip bypass closed again (wave21 HIGH). The batch-16 fix (anywhere-str |
| TEST | 302 | `./pipeline/ph_cycle4_test.py` | Product-hardening batch 5, cycle 13: kill machinery + allocator fairness. - HIGH J-001-res |
| TEST | 152 | `./pipeline/ph_cycle50_test.py` | PH cycle 50: T3 anti-echo requires ENGAGED identifiers (wave21 MEDIUM). The batch-16 anti- |
| TEST | 137 | `./pipeline/ph_cycle51_test.py` | PH cycle 51: J-008 over-strip guard (wave21 LOW). _t3_sentence_is_instruction tested bare  |
| TEST | 172 | `./pipeline/ph_cycle52_test.py` | ph_cycle52_test.py — wave22 c52 fixes (batch19). __wrapped__ chain fingerprinting (the out |
| TEST | 172 | `./pipeline/ph_cycle53_test.py` | ph_cycle53_test.py — wave22 c53 fixes (batch19). Exact-type container dispatch (dict/list  |
| TEST | 174 | `./pipeline/ph_cycle54_test.py` | ph_cycle54_test.py — wave22 c54 fixes (batch19). No depth cap (cycles detected by identity |
| TEST | 271 | `./pipeline/ph_cycle55_test.py` | PH cycle 55: J-008 strip v3 (wave23 HIGH). Four independent evasions of the batch-18 strip |
| TEST | 79 | `./pipeline/ph_cycle56_test.py` | PH cycle 56: identifier positions, not components (wave23 MEDIUM). _identifier_use_count c |
| TEST | 95 | `./pipeline/ph_cycle57_test.py` | PH cycle 57: noun-phrase subject guard (wave23 LOW). The cycle-51 declarative guard inspec |
| TEST | 156 | `./pipeline/ph_cycle58_test.py` | PH cycle 58: wave-24 function-surface fixes (HIGH x3). _canon_function now fingerprints th |
| TEST | 128 | `./pipeline/ph_cycle59_test.py` | PH cycle 59: wave-24 opaque/binding fixes (HIGH + MEDIUM x2). The both-sides-opaque rule n |
| TEST | 220 | `./pipeline/ph_cycle5_test.py` | Product-hardening batch 5, cycle 14: provenance + budget semantics. - MEDIUM wave7 torn-re |
| TEST | 99 | `./pipeline/ph_cycle60_test.py` | PH cycle 60: wave-24 tripwire seeding + drift-cap forensics. The mid-run tripwire point is |
| TEST | 223 | `./pipeline/ph_cycle6_test.py` | Product-hardening batch 5, cycle 15: check-layer hardening. - MEDIUM J-008-residual (wave6 |
| TEST | 238 | `./pipeline/pipeline_mode_test.py` | PIPE-006/PIPE-010 -- flag matrix for run_pipeline_cycle. 0 provider calls. off / unset / e |
| TEST | 240 | `./pipeline/prompts_test.py` | PIPE-001 tests: prompts registry (distribute, never author). Zero provider calls. Local-on |
| TEST | 349 | `./pipeline/redteam_cycle10_test.py` | Red-team cycle 10: C7C-001 regression depth, driver adapter matrix, adversarial quota stat |
| TEST | 297 | `./pipeline/redteam_cycle11_test.py` | Red-team cycle 11: deepseek pool exhaustion under concurrent live runs, falsification chai |
| TEST | 215 | `./pipeline/redteam_cycle12_test.py` | Red-team cycle 12: run-dir symlink farms, adversarial quota-log replay, hostile retry args |
| TEST | 412 | `./pipeline/redteam_cycle13_test.py` | Red-team cycle 13: driver artifact_ref non-regular-file read (C13-001), driver mode confus |
| TEST | 162 | `./pipeline/redteam_cycle14_test.py` | Red-team cycle 14: adversarial goal types, dev-rule prompt injection (held), T1 evidence_r |
| TEST | 262 | `./pipeline/redteam_cycle15_test.py` | Red-team cycle 15: _append_with_tail under load, shadow plan tampering between write and c |
| TEST | 417 | `./pipeline/redteam_cycle16_test.py` | Red-team cycle 16. C16-001 [HIGH]: dispatch_plan() hardcodes attempt_index=0 into every ru |
| TEST | 265 | `./pipeline/redteam_cycle17_test.py` | Red-team cycle 17. C17-001 [MED x3]: hostile JSON nesting (RecursionError) escapes at thre |
| TEST | 275 | `./pipeline/redteam_cycle18_test.py` | Red-team cycle 18. C18-001: quota pool exhaustion races at exactly the limit boundary -- 8 |
| TEST | 309 | `./pipeline/redteam_cycle19_test.py` | Red-team cycle 19: adversarial check-function seam, ENOSPC append, 10k-allocation shadow p |
| TEST | 276 | `./pipeline/redteam_cycle1_test.py` | Red-team cycle 1 vs ~/workspace/compute/pipeline/. New attacks (not repeating wave 5): par |
| TEST | 437 | `./pipeline/redteam_cycle20_test.py` | Red-team cycle 20: regression tests for Track J wave-1/2/3 HIGH defects. J-007 receipt rep |
| TEST | 292 | `./pipeline/redteam_cycle21_test.py` | Red-team cycle 21: regression tests for batch-3 cycle-9 fixes. - J-012: hostile intent tri |
| TEST | 253 | `./pipeline/redteam_cycle2_test.py` | Red-team cycle 2 vs ~/workspace/compute/pipeline/. New attacks (not repeating cycle 1 or w |
| TEST | 312 | `./pipeline/redteam_cycle3_test.py` | Red-team cycle 3 vs ~/workspace/compute/pipeline/. New attacks (not repeating cycles 1-2 o |
| TEST | 557 | `./pipeline/redteam_cycle4a_test.py` | Red-team cycle 4A vs ~/workspace/compute/pipeline/. Target: the driver --live adapter inje |
| TEST | 427 | `./pipeline/redteam_cycle4b_test.py` | Red-team cycle 4B vs ~/workspace/compute/pipeline/allocate.py. Crash-recovery paths of Quo |
| TEST | 462 | `./pipeline/redteam_cycle4c_test.py` | RED-TEAM CYCLE 4C -- append-only JSONL stores under crash/kill + concurrent writers, vs pi |
| TEST | 329 | `./pipeline/redteam_cycle5a_test.py` | Red-team cycle 5A vs ~/workspace/compute/pipeline/. Target: run-dir handling in driver.py  |
| TEST | 331 | `./pipeline/redteam_cycle5b_test.py` | RED-TEAM CYCLE 5B — governor receipt verification edges. Lane 5B vs compare_against_policy |
| TEST | 259 | `./pipeline/redteam_cycle5c_test.py` | RED-TEAM cycle 5 lane 5C — tier-2 bundle merge gates. Attacks vs check_t2_consistency (che |
| TEST | 520 | `./pipeline/redteam_cycle6b_test.py` | RED-TEAM CYCLE 6B -- deterministic grammar fuzz vs workorder.parse_workorder. Lane 6B of t |
| TEST | 428 | `./pipeline/redteam_cycle6c_test.py` | RED-TEAM cycle 6 lane 6C — hostile artifact content + retry termination. Attacks vs worker |
| TEST | 231 | `./pipeline/redteam_cycle7a_test.py` | Red-team cycle 7A: lane 6A — multi-process envelope writers, byzantine prev_hash, SIGKILL  |
| TEST | 122 | `./pipeline/redteam_cycle7b_test.py` | Red-team cycle 7B: run-dir isolation under concurrent runs. C7B-001 [MED] FIXED: make_run_ |
| TEST | 162 | `./pipeline/redteam_cycle7c_test.py` | Red-team cycle 7C: falsification-chain integrity (integrity.py). Read-only attacks: integr |
| TEST | 128 | `./pipeline/redteam_cycle8d_test.py` | Red-team cycle 8D: driver --live DeepSeek adapter hostile inputs. DS-1 [MED] FIXED: no pro |
| TEST | 199 | `./pipeline/redteam_cycle8e_test.py` | Red-team cycle 8E: quota coordinator crash with in-flight reservations + provider/pool wir |
| TEST | 314 | `./pipeline/redteam_cycle9_test.py` | Red-team cycle 9: receipt schema evolution/compat, allocator partition-boundary fuzz, shad |
| TEST | 485 | `./pipeline/redteam_wave5_test.py` | RED-TEAM WAVE 5 acceptance tests: adversarial battery vs the pipeline. 0 provider calls. F |
| TEST | 457 | `./pipeline/redteam_wo_battery_test.py` | Red-team 150-fixture malformed work-order battery. Every fixture must: (a) make parse_work |
| TEST | 294 | `./pipeline/retry_test.py` | PIPE-009 — fault-injection test for fixed retry rules. Fault injection: 200 synthetic task |
| TEST | 198 | `./pipeline/rigor_policy_test.py` | Tests for pipeline/rigor_policy.py + the falsification.append() gate. Zack's rigor contrac |
| TEST | 592 | `./pipeline/shadow_test.py` | PIPE-010 -- shadow wiring tests. 0 provider calls. Covers: plan builder (chained append, b |
| TEST | 255 | `./pipeline/synthetic_dispatch_test.py` | PIPE-010 synthetic dispatch harness tests. 0 provider calls. Covers: deterministic complet |
| TEST | 615 | `./pipeline/worker_test.py` | PIPE-005 tests: worker runtime -- tier-scoped envelopes. Fake adapters and a fake dispatch |
| TEST | 640 | `./pipeline/workorder_test.py` | PIPE-002 acceptance tests: work-order structural parser. Run: cd ~/workspace/compute/pipel |
| TEST | 540 | `./recovery_tests.py` | Recovery tests — war-001-recovery. Closes the court's RECOVERY gate for the compute stack. |
| TEST | 175 | `./registry_tests.py` | Registry tests — RT-C2: evidence-verified registration. A measured value is only as good a |
| TEST | 568 | `./strategies_tests.py` | Strategies test suite — RT-C6 (war_room is real) and RT-C8 (cross_check compares). All ada |
| TEST | 56 | `./test_gemini_gate_not_a_release_gate.py` | Depenaudit H-2: gemini_gate_review.py is opt-in red-team only and MUST NEVER gate a releas |
| TEST | 234 | `./threat_tests.py` | Threat-model attack tests — constitution adversary U. Each test EXECUTES an attack against |

## Conversions completed (converter B, 2026-10-10)

Crate: `~/workspace/rust-audit/rs-compute/` (package `rs-compute`, Rust 1.99).
Each binary speaks a JSONL op protocol; `differential/` holds Python drivers,
seeded corpora (incl. a 300-op seeded fuzz for the token bucket), 12
`verify_disk_index` fixture scenarios, and `run_differential.py`.
32 Rust unit tests green. **668 differential cases, ALL byte-identical.**
5 organelle manifests + execution companions, all validated against
`~/workspace/organelles/manifest-json-schema.json`.
Commits `rust-audit: compute/<name>` in the rust-audit repo (Rust code) and
the compute repo (DEPRECATED header on the .py; file still runs, 58 Python
tests pass, no call sites touched).

| # | Python original | Rust binary | unit | diff | commits |
|---|---|---|---|---|---|
| 1 | `pipeline/flags.py` (40) | `flags-rs` | 5 | 18 env combos | rust-audit 7465a12 / compute 426ba16 |
| 2 | `pipeline/goaltypes.py` (94) | `goaltypes-rs` | 6 | 20 ops | rust-audit a8f6f7d / compute 97554e3 |
| 3 | `adapters/gemini_rpm.py` (96) | `gemini-rpm-rs` | 5 | 326 ops (25 + 301 fuzz) | rust-audit b7be15d / compute c8bc3d5 |
| 4 | `pipeline/retry.py` (250) | `retry-rs` | 9 | 257 ops | rust-audit a2750ec / compute 94ceafa |
| 5 | `pipeline/prompts.py` (334) | `prompts-rs` | 7 | 47 ops | rust-audit 576629c / compute d3164d8 |

Notable fidelity findings: Python half-even `round()` reproduced in Rust;
`tier=True`/`tier=2.0` accepted by Python's loose tuple membership (mirrored);
`write_dead_letter`'s distinct error messages preserved; serde_json's float
parser proven not correctly rounded (1-ulp) — bins parse `now` with Rust std;
Python non-strict `Path.resolve()` + symlink-aware containment mirrored in
`verify_disk_index`.

## Remaining HIGH queue (value order)

`pipeline/workorder.py` (1047, structural parser — large, needs grammar work),
`pipeline/partition.py` (539), `pipeline/code_snapshot.py` (967),
`pipeline/artifact_cache.py` (118), `errors.py` (149), `nvidia_rpm.py` (104),
`build_matrix.py` (137), `warroom.py` (128), `operator-artifacts/track-k/*`
(gate_runner, proof_gate, collect_build, collect_deps, collect_license),
`operator-artifacts/track-g/*` (tagger, summarizer, ringtone, curator,
memolog, clipper), `dogfood-inputs/track-c/contactnotes/contactnotes.py`,
`envelope.py` — DO NOT PORT (Rust impl already canonical in proof-ledger).
