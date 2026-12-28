---
name: req-risk
description: Define safety, money, privacy, abuse and security requirements for any product. Use whenever it can spend, send, delete, publish, decide or hold personal data.
---
# Risk and safety requirements
Output: `requirements/05-risk.md` with RR ids.
1. List the worst realistic outcomes: money lost, data leaked, wrong decision about a person, message sent in error, data deleted, service abused, someone hurt.
2. For each, the requirement that limits or prevents it. An outcome with no limit is a blocker.
3. Cover:
   - Safe defaults: read-only, test mode or draft first. Live actions are off until someone turns them on.
   - Limits per action, per user and per day.
   - A person confirms anything that can't be undone, unless compliance has cleared it in writing.
   - Never do an action twice: say how an unknown result is checked before a retry.
   - A stop switch, tested, and what happens to work already under way.
   - Keys and tokens: encrypted, least permission, never in code, logs or prompts; how to revoke them.
   - Text from outside (web, email, uploads, users) can never trigger a sensitive action.
   - Audit trail: who or what asked, inputs, decision, result, time.
   - Undo, backup and recovery.
4. Add the domain pack's risks.
