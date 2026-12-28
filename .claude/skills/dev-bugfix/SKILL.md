---
name: dev-bugfix
description: Structured root-cause bug fixing and gap remediation workflow. Reproduce first with a failing test, isolate the root cause, check sibling call sites, and verify with tests.
---
# Root-cause bug fixing and gap remediation

Use this skill whenever fixing a bug, regression, security flaw, or specification gap.

1. **Reproduce first**:
   - Capture the exact failure (command, input, stack trace, or incorrect output).
   - Write a minimal failing automated test that reproduces the bug before changing production code.
2. **Isolate the root cause**:
   - Trace the defect to its actual cause using `agent-grounding`—no guesswork or symptom-masking patches.
   - Identify whether the root cause is an implementation bug, a missing edge-case guard, or a gap in `requirements/`.
3. **Check for the same bug pattern elsewhere**:
   - Search the codebase for sibling call sites, duplicated logic, or similar inputs that share the same flaw, and fix the whole class of bug (or extract a shared helper via `dev-code-reuse`).
4. **Close requirement and security gaps**:
   - If the bug exposed a missing requirement, limit, or OWASP control, record it in `requirements/` (remembering that changes to confirmed requirements need re-review and human re-confirmation).
   - Verify the fix introduces no new security, privacy, compliance, or breaking-change regressions.
5. **Verify end-to-end**:
   - Confirm the new regression test fails before the fix and passes after it.
   - Run the full relevant test suite and repository checks (`dev-testing`), and report exact results.
