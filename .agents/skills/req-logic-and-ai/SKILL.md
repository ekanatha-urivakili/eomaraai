---
name: req-logic-and-ai
description: Define what the product calculates, recommends or generates, how correctness is measured, and the rules for AI output. Use for business rules, scoring, search, recommendations and AI features.
---
# Logic and AI requirements
Output: `requirements/05-logic.md` with LR ids, each tracing to a BR.
For each rule, calculation, recommendation or AI feature state:
- The user decision or task it supports, its inputs, how fresh they must be, the output shown.
- How it is judged: measure, comparison with a simple alternative, pass mark, test set and size.
- Edge cases: missing, late, duplicate or conflicting data; time zones; rounding; currencies; languages.
- Explanation shown: inputs, their time, the rule or model version.
- What happens when it is unsure: say so or hand over to a person, never a confident guess.
For AI features also state:
- Facts and numbers come from given sources and are cited; nothing invented.
- Which decisions a person must make. Anything that affects money, health, work, housing, education or legal rights is reviewed by a person.
- How people are told they are dealing with AI, and what data goes to the model supplier.
- How attacks through untrusted text are contained, and how quality is watched after release.
