#!/usr/bin/env python3
"""On every prompt: reminds Claude to start from the Projects First skills.

The text is fixed and local. Nothing is downloaded, so a prompt never waits for the network or takes in unreviewed instructions.
"""
import json

REMINDER = (
    "Projects First applies to this request (https://github.com/ekanatha-urivakili/projects-first-agent-skills). "
    "Follow agent-grounding, agent-guardrails and req-clarify, and use the skill `projects-first` to pick the procedure that fits. "
    "After a change, finish with agent-self-review. "
    "Read upstream only when no local skill fits. AGENTS.md and the local skills win where they differ."
)

if __name__ == "__main__":
    print(json.dumps({"hookSpecificOutput": {"hookEventName": "UserPromptSubmit", "additionalContext": REMINDER}}))
