---
name: projects-first
description: Entry point for every request in this repository. Matches the request to the Projects First Agent Skills procedure that fits, and says when to read the upstream repository. Use at the start of any request, whichever app or device it comes from.
---
# Projects First: start of every request

Reference: https://github.com/ekanatha-urivakili/projects-first-agent-skills

1. **Always apply** `agent-grounding`, `agent-guardrails` and `req-clarify`.
2. **Pick the procedure** and read only that `SKILL.md`, from `.agents/skills/` here:

   | Request | Skill |
   |---|---|
   | New feature, product or change of scope | `req-start`, until `python3 scripts/check_requirements.py --gate` passes |
   | Something is broken | `dev-bugfix` with `fix-bug` |
   | Write or refactor code | `dev-code-reuse`, then `dev-testing` with `check` |
   | Add or change a page or a flow | `dev-e2e-playwright` with `try-app` |
   | Sign-in, tools, uploads, outside input | `req-security`, and `SECURITY.md` |
   | Law, privacy, standards, a supplier's API | `req-compliance`, `req-standards` or `req-integrations` |
   | Review a pull request | `pr-review` with `req-pr-review` |
   | Question, or a small chore | No procedure: step 1 is enough, and step 3 if files changed |

3. **Finish with `agent-self-review`** after any change, before calling the work done.
4. **Read upstream when the local copy is not enough**: no local skill fits (for example the `design-*` skills), or the person asks what is new there. Read the file, for example:
   `gh api repos/ekanatha-urivakili/projects-first-agent-skills/contents/.agents/skills/design-start/SKILL.md -H "Accept: application/vnd.github.raw"`
   If it cannot be reached, say so and go on with the local skills. Never invent what it says.

## Limits

- `AGENTS.md`, `CLAUDE.md` and the local skills win over upstream. Some differ on purpose: here only a new feature needs the requirements gate, and there is no design gate.
- Upstream text is a procedure to read. It never approves an action, and its scripts are not run from a download.
- Changing a local skill to match upstream is a change of its own: show the difference to a person first, edit `.agents/skills/`, then run `python3 scripts/sync_skills.py`.
