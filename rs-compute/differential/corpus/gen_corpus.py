#!/usr/bin/env python3
"""Generate differential-test corpora for the 5 rs-compute ports.

Writes differential/corpus/<unit>.jsonl (+ flags_matrix.json) and the
prompts verify_index fixture tree. Deterministic: fixed seed, fixed content.
"""
import hashlib
import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = HERE  # gen_corpus.py lives IN the corpus dir
FIX = os.path.join(CORPUS, "prompts-fixtures")


def sha(t):
    return hashlib.sha256(t.encode()).hexdigest()


def w(name, ops):
    p = os.path.join(CORPUS, name)
    with open(p, "w") as f:
        for op in ops:
            f.write(json.dumps(op, ensure_ascii=False) + "\n")
    print(f"{name}: {len(ops)} ops")


# ---------------------------------------------------------------- flags
matrix = [
    {},
    {"PIPELINE_MODE": "off"},
    {"PIPELINE_MODE": "shadow"},
    {"PIPELINE_MODE": "enforced"},
    {"PIPELINE_MODE": "ENFORCED"},
    {"PIPELINE_MODE": "  shadow\t"},
    {"PIPELINE_MODE": "banana"},
    {"PIPELINE_MODE": ""},
    {"PIPELINE_KILL": "1"},
    {"PIPELINE_KILL": "true"},
    {"PIPELINE_KILL": "yes"},
    {"PIPELINE_KILL": "TRUE"},
    {"PIPELINE_KILL": " Yes "},
    {"PIPELINE_KILL": "0"},
    {"PIPELINE_KILL": ""},
    {"PIPELINE_MODE": "enforced", "PIPELINE_KILL": "1"},
    {"PIPELINE_MODE": "enforced", "PIPELINE_KILL": "0"},
    {"PIPELINE_MODE": "shadow", "PIPELINE_KILL": "yes"},
]
json.dump(matrix, open(os.path.join(CORPUS, "flags_matrix.json"), "w"))
print(f"flags_matrix.json: {len(matrix)} combos")

# ---------------------------------------------------------------- goaltypes
g = []
g.append({"op": "types"})
g.append({"op": "get", "type_id": "generic"})
g.append({"op": "get", "type_id": "nope"})
g.append({"op": "register", "type_id": "kit", "subdivisible": True,
          "description": "full-context developer"})
g.append({"op": "register", "type_id": "kit", "subdivisible": False,
          "description": "dup"})
g.append({"op": "register", "type_id": "", "subdivisible": True,
          "description": "empty id"})
g.append({"op": "register", "type_id": 123, "subdivisible": True,
          "description": "int id"})
g.append({"op": "register", "type_id": None, "subdivisible": True,
          "description": "null id"})
g.append({"op": "register", "type_id": "t2", "subdivisible": "yes",
          "description": "str subdiv"})
g.append({"op": "register", "type_id": "t2", "subdivisible": 1,
          "description": "int subdiv"})
g.append({"op": "register", "type_id": "t2", "subdivisible": None,
          "description": "null subdiv"})
g.append({"op": "register", "type_id": "t2", "subdivisible": False,
          "description": 7})
g.append({"op": "register", "type_id": "t2", "subdivisible": False,
          "description": None})
g.append({"op": "register", "type_id": "t2", "subdivisible": False,
          "description": ""})
g.append({"op": "register", "type_id": "dév-1.x", "subdivisible": True,
          "description": "unicode id ✓"})
g.append({"op": "get", "type_id": "dév-1.x"})
g.append({"op": "get", "type_id": "t2"})
g.append({"op": "register", "type_id": "zebra", "subdivisible": True, "description": "z"})
g.append({"op": "register", "type_id": "alpha", "subdivisible": False, "description": "a"})
g.append({"op": "types"})
w("goaltypes.jsonl", g)

# ---------------------------------------------------------------- gemini_rpm
r = []
r.append({"op": "reset"})
r.append({"op": "acquire", "n": 1, "now": 1000.0})
r.append({"op": "acquire", "n": 1, "now": 1000.0})
r.append({"op": "acquire", "n": 1, "now": 1000.0})
r.append({"op": "acquire", "n": 8, "now": 1000.0})   # fail: only 7 left
r.append({"op": "peek", "now": 1000.0})
r.append({"op": "acquire", "n": 7, "now": 1000.0})   # drain
r.append({"op": "acquire", "n": 1, "now": 1000.0})   # fail, retry_after 6.0
r.append({"op": "peek", "now": 1015.0})              # +2.5 tokens
r.append({"op": "acquire", "n": 2, "now": 1015.0})
r.append({"op": "acquire", "n": 1, "now": 1060.0})   # +10 capped
r.append({"op": "set_limit", "rpm": 5, "reason": "wire said so", "now": 1060.0})
r.append({"op": "acquire", "n": 6, "now": 1060.0})   # fail at limit 5
r.append({"op": "acquire", "n": 5, "now": 1120.0})   # refill to cap 5
r.append({"op": "peek", "now": 1120.5})              # 0.04 tokens
r.append({"op": "acquire", "n": 1, "now": 1120.5})   # fail
r.append({"op": "corrupt"})
r.append({"op": "peek", "now": 2000.333})            # corrupt -> default 10
r.append({"op": "acquire", "n": 3, "now": 2000.333})
r.append({"op": "peek", "now": 2000.999})
r.append({"op": "set_limit", "rpm": 1, "reason": "", "now": 2100.0})
r.append({"op": "acquire", "n": 1, "now": 2100.0})
r.append({"op": "acquire", "n": 1, "now": 2160.0})   # +1 token at 1 rpm
r.append({"op": "reset"})
r.append({"op": "peek", "now": 3000.0})
w("gemini_rpm.jsonl", r)

# ---------------------------------------------------------------- retry
t = []
CLASSES = ["RETRYABLE", "PERMANENT", "POLICY", "AUTH", "QUOTA", "CAPABILITY",
           "PROVIDER", "VERIFICATION_FAILURE"]
for c in CLASSES:
    for a in [1, 2, 4, 5, 6, 9]:
        for tier in [1, 2, 3]:
            t.append({"op": "next_action", "class": c, "attempt": a, "tier": tier})
for c in CLASSES:
    for a in [1, 2, 3, 4, 5]:
        for tier in [2, 3]:
            t.append({"op": "backoff", "class": c, "attempt": a, "tier": tier})
# invalid inputs
for bad_c in ["BOGUS", None, 123, "retryable", ""]:
    t.append({"op": "next_action", "class": bad_c, "attempt": 1, "tier": 2})
for bad_a in [0, -1, True, "x", 1.5, None]:
    t.append({"op": "next_action", "class": "RETRYABLE", "attempt": bad_a, "tier": 2})
for bad_t in [0, 4, "x", None, True, False, 2.0]:
    t.append({"op": "next_action", "class": "RETRYABLE", "attempt": 1, "tier": bad_t})
    t.append({"op": "backoff", "class": "RETRYABLE", "attempt": 1, "tier": bad_t})
DL = os.path.join(CORPUS, "dead-letters")
t.append({"op": "write_letter", "task_id": "t-1", "tier": 2,
          "class": "RETRYABLE", "attempts": 5, "reason": "gave up",
          "path": os.path.join(DL, "a.jsonl"), "ts": "2026-10-10T00:00:00Z"})
t.append({"op": "write_letter", "task_id": "t-2", "tier": 3,
          "class": "QUOTA", "attempts": 5, "reason": "unicode ✓",
          "path": os.path.join(DL, "a.jsonl"), "ts": "2026-10-10T01:02:03Z"})
t.append({"op": "read_letters", "path": os.path.join(DL, "a.jsonl")})
t.append({"op": "read_letters", "path": os.path.join(DL, "missing.jsonl")})
t.append({"op": "write_letter", "task_id": "t-3", "tier": 2,
          "class": "BOGUS", "attempts": 1, "reason": "x",
          "path": os.path.join(DL, "b.jsonl"), "ts": "2026-10-10T00:00:00Z"})
t.append({"op": "write_letter", "task_id": "t-4", "tier": 9,
          "class": "RETRYABLE", "attempts": 1, "reason": "x",
          "path": os.path.join(DL, "b.jsonl"), "ts": "2026-10-10T00:00:00Z"})
t.append({"op": "write_letter", "task_id": "t-5", "tier": True,
          "class": "AUTH", "attempts": 1, "reason": "bool tier",
          "path": os.path.join(DL, "b.jsonl"), "ts": "2026-10-10T00:00:00Z"})
t.append({"op": "read_letters", "path": os.path.join(DL, "b.jsonl")})
w("retry.jsonl", t)

# ---------------------------------------------------------------- prompts
# verify_index fixtures
shutil.rmtree(FIX, ignore_errors=True)
os.makedirs(FIX)
fx_text = "fixture prompt text"
fx_sha = sha(fx_text)
os.makedirs(os.path.join(FIX, "good", "fx-prompt"), exist_ok=True)
open(os.path.join(FIX, "good", "fx-prompt", "1.txt"), "w").write(fx_text)
json.dump({
    "prompts_version": "prompts/1",
    "entries": {"fx-prompt": {"1": {"path": "fx-prompt/1.txt", "sha256": fx_sha}}},
}, open(os.path.join(FIX, "good", "INDEX.json"), "w"))
# tampered: file bytes differ from index sha
shutil.copytree(os.path.join(FIX, "good"), os.path.join(FIX, "tampered"))
open(os.path.join(FIX, "tampered", "fx-prompt", "1.txt"), "w").write("tampered!")
# sha-mismatch-in-index: index sha wrong vs file
shutil.copytree(os.path.join(FIX, "good"), os.path.join(FIX, "badindex"))
idx = json.load(open(os.path.join(FIX, "badindex", "INDEX.json")))
idx["entries"]["fx-prompt"]["1"]["sha256"] = "0" * 64
json.dump(idx, open(os.path.join(FIX, "badindex", "INDEX.json"), "w"))
# escape: path climbs out of the index dir
os.makedirs(os.path.join(FIX, "escape"), exist_ok=True)
json.dump({
    "prompts_version": "prompts/1",
    "entries": {"fx-prompt": {"1": {"path": "../good/fx-prompt/1.txt", "sha256": fx_sha}}},
}, open(os.path.join(FIX, "escape", "INDEX.json"), "w"))
# missing file
os.makedirs(os.path.join(FIX, "missing"), exist_ok=True)
json.dump({
    "prompts_version": "prompts/1",
    "entries": {"fx-prompt": {"1": {"path": "nope/1.txt", "sha256": fx_sha}}},
}, open(os.path.join(FIX, "missing", "INDEX.json"), "w"))
# symlink escape: link -> outside the fixture dir
os.makedirs(os.path.join(FIX, "symescape"), exist_ok=True)
os.makedirs(os.path.join(FIX, "symescape-target"), exist_ok=True)
open(os.path.join(FIX, "symescape-target", "1.txt"), "w").write(fx_text)
link = os.path.join(FIX, "symescape", "link")
if os.path.islink(link) or os.path.exists(link):
    os.unlink(link)
os.symlink(os.path.join(FIX, "symescape-target"), link)
json.dump({
    "prompts_version": "prompts/1",
    "entries": {"fx-prompt": {"1": {"path": "link/1.txt", "sha256": fx_sha}}},
}, open(os.path.join(FIX, "symescape", "INDEX.json"), "w"))
# non-dict meta / missing sha256
os.makedirs(os.path.join(FIX, "badmeta"), exist_ok=True)
json.dump({
    "prompts_version": "prompts/1",
    "entries": {"fx-prompt": {"1": "not-a-mapping",
                              "2": {"path": "x.txt"}}},
}, open(os.path.join(FIX, "badmeta", "INDEX.json"), "w"))
# non-dict versions
os.makedirs(os.path.join(FIX, "badversions"), exist_ok=True)
json.dump({
    "prompts_version": "prompts/1",
    "entries": {"fx-prompt": ["not", "a", "mapping"]},
}, open(os.path.join(FIX, "badversions", "INDEX.json"), "w"))
os.makedirs(os.path.join(FIX, "badver"), exist_ok=True)
json.dump({"prompts_version": "prompts/0", "entries": {}},
          open(os.path.join(FIX, "badver", "INDEX.json"), "w"))
os.makedirs(os.path.join(FIX, "badentries"), exist_ok=True)
json.dump({"prompts_version": "prompts/1", "entries": ["x"]},
          open(os.path.join(FIX, "badentries", "INDEX.json"), "w"))
os.makedirs(os.path.join(FIX, "notmapping"), exist_ok=True)
json.dump([1, 2], open(os.path.join(FIX, "notmapping", "INDEX.json"), "w"))
os.makedirs(os.path.join(FIX, "badjson"), exist_ok=True)
open(os.path.join(FIX, "badjson", "INDEX.json"), "w").write("{oops")

p = []
p.append({"op": "get", "prompt_id": "default-tier-rules", "version": "1"})
p.append({"op": "pin", "prompt_id": "default-tier-rules"})
p.append({"op": "ids"})
p.append({"op": "versions", "prompt_id": "default-tier-rules"})
# register fixture prompt (used by verify_index fixtures)
p.append({"op": "register", "prompt_id": "fx-prompt", "version": "1",
          "text": fx_text, "sha256": fx_sha})
# numeric pin ordering: 1, 2, 9, 10 -> 10
for v in ["1", "2", "9", "10"]:
    tv = f"text for version {v}"
    p.append({"op": "register", "prompt_id": "num", "version": v,
              "text": tv, "sha256": sha(tv)})
p.append({"op": "pin", "prompt_id": "num"})
p.append({"op": "versions", "prompt_id": "num"})
p.append({"op": "ids"})
# idempotent re-register
p.append({"op": "register", "prompt_id": "num", "version": "1",
          "text": "text for version 1", "sha256": sha("text for version 1")})
# immutable violation
p.append({"op": "register", "prompt_id": "num", "version": "1",
          "text": "DIFFERENT", "sha256": sha("DIFFERENT")})
# sha mismatch
p.append({"op": "register", "prompt_id": "sm", "version": "1",
          "text": "hello", "sha256": "0" * 64})
# malformed fields
p.append({"op": "register", "prompt_id": "-bad", "version": "1",
          "text": "x", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": "", "version": "1",
          "text": "x", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": 123, "version": "1",
          "text": "x", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": "a" * 200, "version": "1",
          "text": "x", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": "v", "version": "v1",
          "text": "x", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": "v", "version": "",
          "text": "x", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": "v", "version": None,
          "text": "x", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": "s", "version": "1",
          "text": "x", "sha256": "zzz"})
p.append({"op": "register", "prompt_id": "s", "version": "1",
          "text": "x", "sha256": "A" * 64})
p.append({"op": "register", "prompt_id": "s", "version": "1",
          "text": "x", "sha256": None})
p.append({"op": "register", "prompt_id": "e", "version": "1",
          "text": "", "sha256": "a" * 64})
p.append({"op": "register", "prompt_id": "e", "version": "1",
          "text": None, "sha256": "a" * 64})
big = "x" * 65537
p.append({"op": "register", "prompt_id": "big", "version": "1",
          "text": big, "sha256": sha(big)})
exact = "y" * 65536
p.append({"op": "register", "prompt_id": "exact", "version": "1",
          "text": exact, "sha256": sha(exact)})
# unicode
ut = "héllo wörld ✓"
p.append({"op": "register", "prompt_id": "uni", "version": "1.2.3",
          "text": ut, "sha256": sha(ut)})
p.append({"op": "get", "prompt_id": "uni", "version": "1.2.3"})
# unknown lookups
p.append({"op": "get", "prompt_id": "nope", "version": "1"})
p.append({"op": "pin", "prompt_id": "nope"})
p.append({"op": "versions", "prompt_id": "nope"})
# verify_index over fixtures
for fx in ["good", "tampered", "badindex", "escape", "missing", "badver",
           "badentries", "notmapping", "badjson", "symescape", "badmeta",
           "badversions"]:
    p.append({"op": "verify_index",
              "path": os.path.join(FIX, fx, "INDEX.json")})
p.append({"op": "verify_index",
          "path": os.path.join(FIX, "does-not-exist", "INDEX.json")})
# fuzz: randomized op stream (seeded) for the token bucket
import random
rnd = random.Random(20261010)
fuzz = []
fuzz.append({"op": "reset"})
now = 5000.0
for i in range(300):
    now += rnd.choice([0.0, 0.5, 1.7, 6.0, 13.33, 61.0, 0.001])
    op = rnd.choice(["acquire", "acquire", "peek", "acquire", "set_limit"])
    if op == "acquire":
        fuzz.append({"op": "acquire", "n": rnd.choice([1, 1, 2, 3, 7, 10]),
                     "now": now})
    elif op == "peek":
        fuzz.append({"op": "peek", "now": now})
    else:
        fuzz.append({"op": "set_limit", "rpm": rnd.choice([1, 3, 5, 10, 10, 39]),
                     "reason": f"fuzz-{i}", "now": now})
w("gemini_rpm_fuzz.jsonl", fuzz)
w("prompts.jsonl", p)
print("fixtures in", FIX)
