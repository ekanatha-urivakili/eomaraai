#!/usr/bin/env python3
"""Before a shell command: keeps AI attribution out of commits and pull requests, leaves the confirmation of requirements
to a person, and asks before another Git identity is used.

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
# One command of a line that runs the confirmation script, by itself or through an interpreter or a wrapper.
CONFIRM = re.compile(
    r"\s*[({]*\s*(\w+=\S*\s+)*"
    r"((\S*/)?(env|exec|command|nohup|time|script|expect|xargs|uv|python[\d.]*|py|(ba|z|da)?sh)\s[^\n]*\bconfirm_requirements\b"
    r"|(\S*/)?confirm_requirements\.py\b)"
)
# Writes confirmation.json with a redirection, or with a command that writes files.
CONFIRMATION = re.compile(
    r">\|?\s*['\"]?[^\s'\";|&<>]*confirmation\.json"
    r"|(^|[\n;|&(])\s*(tee|cp|mv|ln|install|truncate|dd|sed\s[^\n;|&]*-i|perl\s[^\n;|&]*-\w*i|python[\d.]*\s+-c)\b[^\n;|&]*confirmation\.json",
    re.I,
)
# A here-document with a quoted end word is plain text, unless a shell on its first line runs it.
HEREDOC = re.compile(r"^([^\n]*)<<-?\s*(['\"])(\w+)\2([^\n]*)\n.*?^\s*\3\s*$", re.M | re.S)
SHELL = re.compile(r"(^|[\s;|&(/])(ba|z|da)?sh(\s|$)")


def without_text(command):
    return HEREDOC.sub(lambda m: m[0] if SHELL.search(f"{m[1]} {m[4]}") else f"{m[1]} {m[4]}", command)


def confirms(command):
    command = without_text(command)
    return any(CONFIRM.match(part) for part in re.split(r"[\n;|&]|(?<!\\)`|\$\(", command)) or CONFIRMATION.search(command)


def verdict(command):
    if confirms(command):
        return "deny", "Only a person confirms requirements. Ask them to run scripts/confirm_requirements.py in their own terminal (AGENTS.md)."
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
