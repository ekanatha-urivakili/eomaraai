#!/usr/bin/env python3
"""After Edit and Write: formats a changed Rust file. A syntax error goes back to Claude, and a missing rustfmt changes nothing."""
import json
import os
import shutil
import subprocess
import sys

HOMEBREW = "/opt/homebrew/opt/rustup/bin"


def main():
    path = json.load(sys.stdin).get("tool_input", {}).get("file_path", "")
    if not path.endswith(".rs") or not os.path.isfile(path):
        return 0
    search = os.pathsep.join([HOMEBREW, os.path.expanduser("~/.cargo/bin"), os.environ.get("PATH", "")])
    rustfmt = shutil.which("rustfmt", path=search)
    if not rustfmt:
        return 0
    done = subprocess.run([rustfmt, "--edition", "2024", path], capture_output=True, text=True, env={**os.environ, "PATH": search})
    if done.returncode:
        print(done.stderr[:2000], file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
