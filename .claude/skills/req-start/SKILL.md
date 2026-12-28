---
name: req-start
description: Start here for any new product, app, service or feature that needs requirements. Picks the next step, loads the right domain pack, and holds the gate before architecture.
---
# Requirements workflow

Do not propose architecture, pick technology, design schemas or write product code until
`python3 scripts/check_requirements.py --gate` passes. If asked earlier, say what is missing and offer the next step.

First, ask what the product is and which field it is in. If `domains/` has a pack for that field, read it before step 1.
If not, and the field is regulated or handles money, health, children or safety, use req-domain-pack to make one.

| Step | Skill | Writes in requirements/ |
|---|---|---|
| 0 | req-clarify | open-questions.md |
| 1 | req-discovery | 01-discovery.md |
| 2 | req-market-research | 02-market.md |
| 3 | req-business | 03-brd.md |
| 4 | req-compliance, req-standards, req-integrations | 04-compliance.md, 04-integrations.md |
| 5 | req-logic-and-ai, req-risk, req-security, req-quality | 05-logic.md, 05-risk.md, 05-nfr.md |
| 6 | req-product | 06-prd.md |
| 7 | req-review | 07-readiness-review.md |
| 8 | req-confirm | a person writes confirmation.json with the script |

Always active across every step: `agent-grounding` (no hallucinations or assumptions) and `agent-guardrails` (HITL checkpoints and prompt-injection defense).
After `--gate` passes, use `dev-code-reuse`, `dev-bugfix`, `dev-testing`, and `req-pr-review`.

Read the files that exist, then run the first step that is missing or has a blocking question.
Step 4 can send you back: a law or API term can remove a feature. Update the earlier file when it does.
Match the depth to the product. For a small internal tool a file may be a few lines, but never skip one: say why it is short.

## Rules for every file
- Requirement line: `- [ID] Must|Should|Could|Wont: statement (source: ..., trace: ID)`. A long line may continue on indented lines.
- ID prefixes: BR business, CR compliance, IR integration, LR logic and AI, RR risk, SR security, NF quality, US user story.
- A user story has indented `AC:` lines (Given / When / Then).
- `trace:` names the requirement it serves. BR lines have no trace.
- One testable statement per line, with a number where one applies.
- External facts carry a link and the date checked, or `UNVERIFIED`.

Run `python3 scripts/check_requirements.py` after each step.
