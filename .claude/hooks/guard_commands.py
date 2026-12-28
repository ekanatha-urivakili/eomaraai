#!/usr/bin/env python3
"""Before a shell command: keeps AI attribution out of commits and pull requests, and asks before another Git identity is used.

It reads the text of the command only. A message in a file (git commit -F) is not seen, so the rule in CLAUDE.md still counts.
"""
import json
import re
import sys

WRITES = re.compile(r"\bgit\b[^\n;|&]*\b(commit|tag|merge|notes)\b|\bgh\b[^\n;|&]*\b(pr|issue|release|api)\b")
CREDIT = re.compile(
    r"co-authored-by:[^\n]*(claude|anthropic|openai|chatgpt|copilot|gemini|cursor)"
    r"|(generated|built|made|written) (with|by) \[?claude",
    re.I,
)
IDENTITY = re.compile(
    r"\bgit\b[^\n;|&]*\bcommit\b[^\n;|&]*\s--author\b"
    r"|\bgit\b[^\n;|&]*\s-c\s+['\"]?user\.(name|email)="
    r"|\bgit\b[^\n;|&]*\bconfig\b[^\n;|&]*\buser\.(name|email)\s+[^\s;|&>)]"
    r"|\bGIT_(AUTHOR|COMMITTER)_(NAME|EMAIL)=",
    re.I,
)


def verdict(command):
    if WRITES.search(command) and CREDIT.search(command):
        return "deny", "The owner is the only author here. Remove the AI attribution from the message and try again (CLAUDE.md, Authorship)."
    if IDENTITY.search(command):
        return "ask", "This uses another Git identity. That is fine in a throw-away test repository, and never in this one."
    return None


if __name__ == "__main__":
    found = verdict(json.load(sys.stdin).get("tool_input", {}).get("command", ""))
    if found:
        decision, why = found
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "PreToolUse", "permissionDecision": decision, "permissionDecisionReason": why,
        }}))
