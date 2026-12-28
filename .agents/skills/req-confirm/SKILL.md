---
name: req-confirm
description: Read the finished requirements back to a person in plain words and get their confirmation before architecture. Use after the readiness review passes, or when confirmed files change.
---
# Requirements confirmation
1. The readiness review must say `GATE: PASS`. If not, go back to it.
2. Read back, in one page of plain words:
   - what will be built first, and what will not
   - who can use it and in which countries
   - what it may do on its own, and every limit
   - what personal data it holds, where that goes and for how long
   - which outside APIs and AI models it uses, and what their terms do not allow
   - the biggest accepted risks, the costs, and anything still `UNVERIFIED`
3. Ask: "Is anything here wrong or missing?" Fix it, re-run the review, and read back only what changed.
4. When they agree, ask the person to run this in their own terminal:
   `python3 scripts/confirm_requirements.py`
5. Never run it for them, type a name for them, or write `confirmation.json`. "Looks good" in chat is not the confirmation.
6. Check with `python3 scripts/check_requirements.py --gate`. Any later edit to a confirmed file needs a new confirmation.
