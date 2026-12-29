# Copilot instructions
Follow `AGENTS.md` in the repository root. The canonical skills are in `.agents/skills/`.

- Start every request with the `projects-first` skill. Reference: https://github.com/ekanatha-urivakili/projects-first-agent-skills
- Requirements gate: for a new feature, do not suggest architecture or product code until `python3 scripts/check_requirements.py --gate` passes. Bug fixes and chores do not need the gate.
- Grounding & guardrails: follow `agent-grounding` and `agent-guardrails`. Do not hallucinate APIs, symbols, or test results, and do not guess a business, legal, money, privacy, or safety decision (`req-clarify`).
- Security & OWASP: use `req-security` and `policies/owasp.md` alongside `req-risk` and `req-standards`.
- Engineering (for a new feature, after `--gate` passes): follow `dev-code-reuse`, `dev-bugfix`, and `dev-testing` (always run tests and report exact output).
- Before calling work finished, follow `agent-self-review`. For a page or a flow, follow `dev-e2e-playwright`.
- Code review: use `req-pr-review`. Flag first: secrets, OWASP/security flaws, harmful/duplicate actions, missing limits or HITL confirmation, broken API terms or laws, untested `AC:` lines, and unverified facts.
- Never run `scripts/confirm_requirements.py` or create/edit `requirements/confirmation.json`.
