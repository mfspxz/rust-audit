#!/usr/bin/env python3
"""Differential driver: compute/pipeline/goaltypes.py via the same JSONL op protocol as goaltypes-rs.

Usage: python3 goaltypes_driver.py < ops.jsonl
"""
import json
import sys

sys.path.insert(0, "/home/hatch/workspace/compute")
from pipeline import goaltypes


def goal_to_json(g):
    return {"type_id": g.type_id, "subdivisible": g.subdivisible,
            "description": g.description}


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        op = json.loads(line)
        name = op.get("op")
        try:
            if name == "register":
                g = goaltypes.register_type(op.get("type_id"),
                                            op.get("subdivisible"),
                                            op.get("description"))
                out = {"ok": True, "result": goal_to_json(g)}
            elif name == "get":
                g = goaltypes.get(op.get("type_id"))
                out = {"ok": True, "result": goal_to_json(g)}
            elif name == "types":
                out = {"ok": True, "result": [goal_to_json(g) for g in goaltypes.types()]}
            else:
                out = {"ok": False, "error": "unknown op %r" % (name,)}
        except KeyError as e:
            out = {"ok": False, "error": e.args[0]}
        except (ValueError, TypeError) as e:
            out = {"ok": False, "error": str(e)}
        print(json.dumps(out, ensure_ascii=False))


if __name__ == "__main__":
    main()
