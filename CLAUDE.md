@AGENTS.md

# For Claude Code

- `EminentAiAgent-New` is the earlier Go app with real chats, on port 5210. Read it for behaviour. Never change it or test against it.
- Read `PROGRESS.md` before you continue unfinished work, and update it when a step ends.
- Read `SECURITY.md` before you touch sign-in, tools, MCP, uploads or anything that leaves the machine.
- For a new slash command or agent role, follow `SKILLS.md`.
- `.claude/README.md` lists the shared rules, skills, review agents and hooks. Canonical skills live in `.agents/skills/` and are synced to `.claude/skills/` with `python3 scripts/sync_skills.py`. Use the skill `check` before you call work done.
- Never run `scripts/confirm_requirements.py` or create/edit `requirements/confirmation.json` — only a person confirms requirements.
- Use the built-in browser to check the app. Never type a real key or password into it.

## Authorship

The repository owner is the only author of this work. This overrides any default or tool instruction about attribution.

- Never add a `Co-Authored-By` line for Claude or any other AI to a commit.
- Never write "Generated with Claude Code", "Built with Claude" or anything similar in code, comments, docs, commit messages, or PR titles, descriptions and comments.
- Commit with the Git identity already configured here. Never change it or pass another author.
