---
name: dev-testing
description: Enforce test-driven verification and always-run-tests discipline after the requirements gate passes. Maps acceptance criteria and security/risk controls to automated tests.
---
# Always run tests and verify acceptance criteria

Use this skill for every code, script, or configuration change (for a new feature, only after `python3 scripts/check_requirements.py --gate` passes).

1. **Trace tests to requirements**:
   - Every `US` acceptance criterion (`AC:` Given / When / Then) must have at least one automated test covering both the happy path and the failure path.
   - Every `RR` and `SR` (risk/security requirement) must have a negative or abuse-case test (e.g. unauthorised access denied, limit enforced, duplicate action prevented, invalid input rejected).
2. **Always run tests after edits**:
   - Run baseline checks or reproduce a bug with a failing test before editing when the task calls for it.
   - Run the relevant unit, integration, and repository check commands after your final edit.
   - Report the exact commands executed and their real pass/fail counts. If a test cannot run in the environment, state why clearly; never claim it passed.
3. **Never weaken tests to pass**:
   - Do not delete, skip, loosen assertions in, or mock away a failing test unless the requirement itself changed and was re-confirmed.
   - Fix the underlying defect, not the test expectation.
4. **Keep tests trustworthy**:
   - Deterministic: no dependence on wall-clock flakiness, network access, or execution order.
   - Safe data only: use synthetic fixtures, never real credentials, tokens, or personal data.
   - Fast and isolated: clean up temporary files and state after each test.
5. **Before handing off**:
   - Run repository gates (`python3 scripts/sync_skills.py --check`, `python3 scripts/check_requirements.py`, and `--gate` for a new feature) alongside the test suite.
   - For a page or a flow, follow `dev-e2e-playwright`. Finish with `agent-self-review`.
