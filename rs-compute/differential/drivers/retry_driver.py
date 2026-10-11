#!/usr/bin/env python3
"""Differential driver: compute/pipeline/retry.py via the same JSONL op
protocol as retry-rs.

Usage: python3 retry_driver.py < ops.jsonl
"""
import json
import sys

sys.path.insert(0, "/home/hatch/workspace/compute")
from pipeline import retry


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        op = json.loads(line)
        name = op.get("op")
        try:
            if name == "next_action":
                out = {"ok": True, "result": retry.next_action(
                    op.get("class"), op.get("attempt"), op.get("tier"))}
            elif name == "backoff":
                out = {"ok": True, "result": retry.backoff_for(
                    op.get("class"), op.get("attempt"), op.get("tier", 3))}
            elif name == "write_letter":
                rec = retry.write_dead_letter(
                    op.get("task_id"), op.get("tier"), op.get("class"),
                    op.get("attempts"), op.get("reason"),
                    path=op.get("path"), ts=op.get("ts", ""))
                out = {"ok": True, "result": rec}
            elif name == "read_letters":
                out = {"ok": True, "result": retry.read_dead_letters(op.get("path"))}
            else:
                out = {"ok": False, "error": "unknown op %r" % (name,)}
        except (ValueError, KeyError, TypeError, OSError) as e:
            out = {"ok": False, "error": str(e)}
        print(json.dumps(out, ensure_ascii=False))


if __name__ == "__main__":
    main()
