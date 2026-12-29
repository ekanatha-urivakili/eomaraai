---
name: agent-self-review
description: Always review your own work before calling it finished, and fix every major, high and medium issue found. Use at the end of every task, in every phase, before showing work to a person, committing or opening a pull request.
---
# Self-review and fix

Do this for every change to requirements, design, code, tests, configuration or documents. The work is not finished until a review round finds nothing Major, High or Medium.

1. **See the whole change**: read the request again, then `git status`, `git diff` and every new file in full. Review what is there, not what you remember writing.
2. **Run the checks** for the change first (`check`, `dev-testing`). A failing check is a finding.
3. **Review it as if someone else wrote it**. Try to break it, with the list for its kind:
   - Code, scripts and configuration: the checks in `req-pr-review`, step 3.
   - Requirements: `req-review`.
   - Screens: use the change in the browser (`try-app`) and open the new screenshots (`dev-e2e-playwright`). A passing test can still show a broken page.
   - Everything: does it do all that was asked, and nothing that was not? Do the documents, names and counts still match?
4. **Give each finding a severity**:

   | Severity | Meaning | Action |
   |---|---|---|
   | Major | Harm to people, money or data; a secret leaked; law broken; the main task doesn't work | Fix now |
   | High | A security hole, wrong result, lost work, broken existing behaviour, or a Must with no working test | Fix now |
   | Medium | Fails in a realistic edge case, misleads someone, contradicts another file, or leaves a risky part untested | Fix now |
   | Low | Works, but could be clearer or tidier | List it; fix only if small and safe |

5. **Prove it before fixing it**: give `file:line` and an input or state that goes wrong. Drop a finding you can't show (`agent-grounding`).
6. **Fix every Major, High and Medium** at its cause. For wrong behaviour, write the failing test first (`dev-bugfix`).
7. **Review again**: run the checks and look at the fixes, which can add new problems. Repeat until a round is clean. If the third round still finds something Major, High or Medium, stop and show a person: the approach may be wrong.
8. **When you can't fix it**: a fix that needs a decision about scope, money, law, privacy, sign-in or a confirmed requirement goes to a person (`req-clarify`, `agent-guardrails`). Say the work is not finished. Never lower a severity, weaken a test or leave a finding out to finish sooner.
9. **Older problems outside this change**: report them. Fix them only if this change makes them worse or a person asks.
10. **Report** briefly: rounds done, what was found and fixed by severity, what is still open and why, Low items left, and what was not checked.

A self-review doesn't replace a person's review. It never approves, confirms or merges anything.
