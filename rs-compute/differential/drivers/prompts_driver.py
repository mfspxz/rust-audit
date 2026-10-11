#!/usr/bin/env python3
"""Differential driver: compute/pipeline/prompts.py via the same JSONL op
protocol as prompts-rs. OS-error text is normalized to <OSERR> (platform,
not logic).

Usage: python3 prompts_driver.py < ops.jsonl
"""
import json
import re
import sys

sys.path.insert(0, "/home/hatch/workspace/compute")
from pipeline import prompts

_OS1 = re.compile(r"^disk index unreadable: .*")
_OS2 = re.compile(r"unreadable \(.*\)")


def norm_errs(errs):
    out = []
    for e in errs:
        e = _OS1.sub("disk index unreadable: <OSERR>", e)
        e = _OS2.sub("unreadable (<OSERR>)", e)
        out.append(e)
    return out


def main():
    # Use the module-level default registry: it is seeded with the DEFAULT
    # placeholder exactly like the Rust bin's PromptRegistry::new().
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        op = json.loads(line)
        name = op.get("op")
        try:
            if name == "register":
                p = prompts.register(op.get("prompt_id"), op.get("version"),
                                     op.get("text"), op.get("sha256"))
                out = {"ok": True, "result": {
                    "prompt_id": p.prompt_id, "version": p.version,
                    "text": p.text, "sha256": p.sha256}}
            elif name == "get":
                out = {"ok": True, "result": prompts.get(op.get("prompt_id"),
                                                          op.get("version"))}
            elif name == "pin":
                v, s = prompts.pin(op.get("prompt_id"))
                out = {"ok": True, "result": [v, s]}
            elif name == "versions":
                out = {"ok": True, "result": prompts.versions(op.get("prompt_id"))}
            elif name == "ids":
                out = {"ok": True, "result": prompts.prompt_ids()}
            elif name == "verify_index":
                out = {"ok": True, "result": norm_errs(
                    prompts.verify_disk_index(op.get("path")))}
            else:
                out = {"ok": False, "error": "unknown op %r" % (name,)}
        except KeyError as e:
            out = {"ok": False, "error": e.args[0]}
        except (ValueError, TypeError) as e:
            out = {"ok": False, "error": str(e)}
        print(json.dumps(out, ensure_ascii=False))


if __name__ == "__main__":
    main()
