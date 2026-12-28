---
name: req-review
description: Review all requirements for gaps, conflicts, traceability and unverified facts before confirmation, and record PASS or FAIL.
---
# Readiness review
1. Run `python3 scripts/check_requirements.py` and fix every line it prints.
2. Check by reading: files that conflict; every Must is testable; every BR has a story or a stated reason;
   every feature has a status per country and per supplier; every worst-case loss has a bound;
   no `UNVERIFIED` fact holds up a Must; no technology or design has slipped in.
3. Write `requirements/07-readiness-review.md`: findings with file and ID, then one verdict on its own line,
   `GATE: PASS` or `GATE: FAIL`. Any script error or blocking question means FAIL.
4. After a PASS, use req-confirm. Architecture starts only when the `--gate` check passes.
