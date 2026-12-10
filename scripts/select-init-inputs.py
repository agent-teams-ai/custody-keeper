#!/usr/bin/env python3
"""Trusted-base selector for the additive init TEST lane, not product admission.

The workflow executes this file from its exact PR base. Its absence means FULL.
Only explicitly mapped documentation can skip the new lane. No truncation,
rename omission, unknown path or git error is a skip. Guardian gates are unchanged.
"""
import json
import re
import subprocess
import sys


def selection(base, head):
    if not all(re.fullmatch(r"[0-9a-f]{40}", revision) for revision in (base, head)):
        return {"run": True, "reason": "invalid_exact_revision"}
    try:
        raw = subprocess.check_output([
            "git", "diff", "--name-only", "--no-renames", "-z", f"{base}...{head}", "--",
        ])
        paths = raw.decode("utf-8").split("\0")
        if paths[-1] != "":
            return {"run": True, "reason": "incomplete_diff"}
        paths.pop()
    except (subprocess.CalledProcessError, UnicodeError):
        return {"run": True, "reason": "unavailable_complete_diff"}
    # Acceptance and instruction changes intentionally select FULL. Only prose
    # outside the owner contract and source/input maps has a safe no-effect map.
    documentation = {"README.md", "LICENSE"}
    affected = [path for path in paths if path not in documentation]
    return {"run": bool(affected), "reason": "affected_or_unmapped_input" if affected else "only_mapped_documentation",
            "base": base, "head": head, "changed_paths": paths, "affected_paths": affected}


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("expected exact base and head")
    print(json.dumps(selection(sys.argv[1], sys.argv[2]), sort_keys=True))
