# Copilot instructions
Follow `AGENTS.md` in the repository root. The canonical skills are in `.agents/skills/`.

- Requirements gate: do not suggest architecture or product code until `python3 scripts/check_requirements.py --gate` passes.
- Grounding & guardrails: follow `agent-grounding` and `agent-guardrails`. Do not hallucinate APIs, symbols, or test results, and do not guess a business, legal, money, privacy, or safety decision (`req-clarify`).
- Security & OWASP: use `req-security` and `policies/owasp.md` alongside `req-risk` and `req-standards`.
- Engineering (after `--gate` passes): follow `dev-code-reuse`, `dev-bugfix`, and `dev-testing` (always run tests and report exact output).
- Code review: use `req-pr-review`. Flag first: secrets, OWASP/security flaws, harmful/duplicate actions, missing limits or HITL confirmation, broken API terms or laws, untested `AC:` lines, and unverified facts.
- Never run `scripts/confirm_requirements.py` or create/edit `requirements/confirmation.json`.
