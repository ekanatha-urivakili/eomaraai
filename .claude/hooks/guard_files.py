#!/usr/bin/env python3
"""Before Edit and Write: refuses files that this project never changes by hand. Exit code 2 blocks, and stderr says why."""
import json
import re
import subprocess
import sys
from pathlib import Path


def git(folder, *args):
    try:
        done = subprocess.run(["git", "-C", str(folder), *args], capture_output=True, text=True, timeout=5)
    except (OSError, subprocess.TimeoutExpired):
        return None
    return done.stdout.strip() if done.returncode == 0 else None


def on_main(folder, path):
    return any(git(folder, "cat-file", "-e", f"{ref}:{path}") is not None for ref in ("origin/main", "main"))


def refusal(file_path):
    path = file_path.replace("\\", "/")
    if "/EminentAiAgent-New/" in path:
        return "EminentAiAgent-New is the earlier app with real chats. It is only for reading."
    if re.search(r"/docs/architecture/[^/]+\.html$", path):
        return "This page is generated. Edit docs/architecture/source, then run: node scripts/architecture.mjs"
    if re.search(r"(^|/)requirements/confirmation\.json$", path, re.I):  # the disk of a Mac ignores case
        return "Only a person confirms requirements via scripts/confirm_requirements.py. Never create or edit requirements/confirmation.json."
    schema = re.search(r"/(crates/eomara-core/data/schema_\d+\.sql)$", path)
    if schema and on_main(Path(file_path).parent, schema.group(1)):
        return "This migration is on main already, so databases have run it. Add the next schema_N.sql instead (skill add-migration)."
    return None


if __name__ == "__main__":
    why = refusal(json.load(sys.stdin).get("tool_input", {}).get("file_path", ""))
    if why:
        print(why, file=sys.stderr)
        sys.exit(2)
