#!/usr/bin/env python3
"""Run differential tests: Python original vs Rust port, same inputs.

For each unit: run the Python driver and the Rust binary on the same corpus,
compare parsed-JSON outputs line by line, report mismatches.
Exit 0 iff all units match on every op.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.join(HERE, "corpus")
DRIVERS = os.path.join(HERE, "drivers")
BIN = os.path.join(HERE, "..", "target", "debug")
COMPUTE = "/home/hatch/workspace/compute"

UNITS = ["goaltypes", "gemini_rpm", "gemini_rpm_fuzz", "retry", "prompts"]
RPM_UNITS = {"gemini_rpm", "gemini_rpm_fuzz"}


def run(cmd, stdin_data=None, env=None):
    e = dict(os.environ)
    if env:
        e.update(env)
    p = subprocess.run(cmd, input=stdin_data, capture_output=True, text=True,
                       env=e, timeout=120)
    if p.returncode != 0:
        raise RuntimeError(f"{cmd} failed rc={p.returncode}\n{p.stderr[:2000]}")
    return p.stdout


def norm_lines(text):
    return [json.loads(l) for l in text.splitlines() if l.strip()]


def compare(unit, py_out, rs_out):
    py, rs = norm_lines(py_out), norm_lines(rs_out)
    mism = []
    if len(py) != len(rs):
        return [f"line count differs: python={len(py)} rust={len(rs)}"]
    for i, (a, b) in enumerate(zip(py, rs)):
        if a != b:
            mism.append((i, a, b))
    return mism


def main():
    os.makedirs(CORPUS, exist_ok=True)
    failures = 0
    total_ops = 0
    for unit in UNITS:
        corpus = os.path.join(CORPUS, unit + ".jsonl")
        ops = open(corpus, encoding="utf-8").read()
        n_ops = sum(1 for _ in ops.splitlines() if _.strip())
        total_ops += n_ops
        if unit in RPM_UNITS:
            py_state = tempfile.mkdtemp(prefix="py-rpm-")
            rs_state = tempfile.mkdtemp(prefix="rs-rpm-")
            py_out = run([sys.executable,
                          os.path.join(DRIVERS, "gemini_rpm_driver.py"),
                          py_state], stdin_data=ops)
            rs_out = run([os.path.join(BIN, "gemini-rpm-rs"), "--state",
                          os.path.join(rs_state, "state.json")], stdin_data=ops)
            shutil.rmtree(py_state, ignore_errors=True)
            shutil.rmtree(rs_state, ignore_errors=True)
        elif unit == "retry":
            dl = os.path.join(CORPUS, "dead-letters")
            shutil.rmtree(dl, ignore_errors=True)
            os.makedirs(dl)
            # drivers share the same dead-letter dir? NO — isolate per side
            # by rewriting the corpus paths. Simpler: run python first on a
            # copy, then rust on another copy.
            py_dl = tempfile.mkdtemp(prefix="py-dl-")
            rs_dl = tempfile.mkdtemp(prefix="rs-dl-")
            py_ops = ops.replace(dl, py_dl)
            rs_ops = ops.replace(dl, rs_dl)
            py_out = run([sys.executable, os.path.join(DRIVERS, "retry_driver.py")],
                         stdin_data=py_ops)
            rs_out = run([os.path.join(BIN, "retry-rs")], stdin_data=rs_ops)
            # normalize the temp dir out of results (paths never appear in
            # results, but belt-and-braces)
            py_out = py_out.replace(py_dl, "<DL>")
            rs_out = rs_out.replace(rs_dl, "<DL>")
            shutil.rmtree(py_dl, ignore_errors=True)
            shutil.rmtree(rs_dl, ignore_errors=True)
        else:
            py_out = run([sys.executable,
                          os.path.join(DRIVERS, unit + "_driver.py")],
                         stdin_data=ops)
            rs_out = run([os.path.join(BIN, unit + "-rs")], stdin_data=ops)
        mism = compare(unit, py_out, rs_out)
        if mism:
            failures += 1
            print(f"[{unit}] {n_ops} ops, {len(mism)} MISMATCHES")
            for i, a, b in mism[:5]:
                print(f"  op#{i}:")
                print(f"    python: {json.dumps(a, ensure_ascii=False)[:300]}")
                print(f"    rust:   {json.dumps(b, ensure_ascii=False)[:300]}")
        else:
            print(f"[{unit}] {n_ops} ops — all match")

    # flags: env-matrix differential
    matrix = json.load(open(os.path.join(CORPUS, "flags_matrix.json")))
    py_out = run([sys.executable, os.path.join(DRIVERS, "flags_driver.py"),
                  os.path.join(CORPUS, "flags_matrix.json")])
    rs_lines = []
    for combo in matrix:
        env = {"PIPELINE_MODE": "", "PIPELINE_KILL": ""}
        env.update(combo)
        out = run([os.path.join(BIN, "flags-rs")], env=env)
        rs_lines.append(json.dumps({"env": combo,
                                    "result": json.loads(out)}))
    mism = compare("flags", py_out, "\n".join(rs_lines))
    if mism:
        failures += 1
        print(f"[flags] {len(matrix)} combos, {len(mism)} MISMATCHES")
        for i, a, b in mism[:5]:
            print(f"  combo#{i}: python={a} rust={b}")
    else:
        print(f"[flags] {len(matrix)} combos — all match")
        total_ops += len(matrix)

    print(f"\nTOTAL: {total_ops} differential cases, "
          f"{'ALL MATCH' if failures == 0 else str(failures) + ' UNITS MISMATCHED'}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
