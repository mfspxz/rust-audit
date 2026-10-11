#!/usr/bin/env python3
"""Differential driver: compute/pipeline/flags.py via env-var matrix.

Usage: python3 flags_driver.py   (reads MATRIX from argv[1] JSON file)
Prints one JSON line per env combo: {"env": {...}, "result": {...}}.
"""
import json
import os
import sys

sys.path.insert(0, "/home/hatch/workspace/compute")
from pipeline import flags


def snap():
    return {"mode": flags.mode(), "killed": flags.killed(),
            "enabled": flags.enabled()}


def main():
    matrix = json.load(open(sys.argv[1]))
    for combo in matrix:
        # reset
        os.environ.pop("PIPELINE_MODE", None)
        os.environ.pop("PIPELINE_KILL", None)
        for k, v in combo.items():
            os.environ[k] = v
        print(json.dumps({"env": combo, "result": snap()}, ensure_ascii=False))


if __name__ == "__main__":
    main()
