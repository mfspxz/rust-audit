#!/usr/bin/env python3
"""Differential driver: compute/adapters/gemini_rpm.py via the same JSONL op
protocol as gemini-rpm-rs. STATE_PATH is redirected to a temp dir supplied
via argv[1]; _now is patched per-op for determinism.

Usage: python3 gemini_rpm_driver.py <statedir> < ops.jsonl
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, "/home/hatch/workspace/compute")
from adapters import gemini_rpm

statedir = Path(sys.argv[1])
gemini_rpm.STATE_PATH = statedir / "state.json"

_NOW = [0.0]
gemini_rpm._now = lambda: _NOW[0]  # noqa: E731


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        op = json.loads(line)
        _NOW[0] = op.get("now", 0.0)
        name = op.get("op")
        try:
            if name == "acquire":
                ok, view = gemini_rpm.acquire(op.get("n", 1), now=op.get("now"))
                out = {"ok": True, "result": [ok, view]}
            elif name == "peek":
                out = {"ok": True, "result": gemini_rpm.peek(now=op.get("now"))}
            elif name == "set_limit":
                view = gemini_rpm.set_rpm_limit(op.get("rpm", 10),
                                               op.get("reason", ""))
                out = {"ok": True, "result": view}
            elif name == "reset":
                gemini_rpm.reset_for_tests()
                out = {"ok": True, "result": {"reset": True}}
            elif name == "corrupt":
                gemini_rpm.STATE_PATH.write_text("{not json")
                out = {"ok": True, "result": {"corrupted": True}}
            else:
                out = {"ok": False, "error": "unknown op %r" % (name,)}
        except Exception as e:  # noqa: BLE001
            out = {"ok": False, "error": "%s: %s" % (type(e).__name__, e)}
        print(json.dumps(out, ensure_ascii=False))


if __name__ == "__main__":
    main()
