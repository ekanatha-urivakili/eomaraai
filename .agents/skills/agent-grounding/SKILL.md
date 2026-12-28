---
name: agent-grounding
description: Prevent AI hallucinations, speculation and unverified assumptions. Require reading actual files, checking official sources, verifying tool outputs and asking instead of guessing.
---
# Grounding: no hallucinations, no assumptions

Apply this skill whenever researching, writing requirements, designing, coding, debugging, or reviewing.

1. **Verify before asserting**:
   - Read the actual file before citing a line, symbol, function signature, config key, or behavior.
   - Verify package names, CLI flags, API endpoints, and library versions against the repository or official documentation—never invent them from memory.
   - Cite exact evidence: `path/to/file:line` for code, or official URL + date checked for external laws, policies, standards, and limits.
2. **Never guess a missing decision**:
   - If a requirement, edge case, business rule, or compliance constraint is missing or ambiguous, stop and use `req-clarify`.
   - Never silently invent defaults for money, legal, privacy, security, or scope decisions.
3. **Mark uncertainty explicitly**:
   - If an external fact cannot be verified right now, label it `UNVERIFIED` and state what needs to be checked.
   - Never let an `UNVERIFIED` claim support a `Must` requirement or a security/compliance decision.
4. **Honest execution reporting**:
   - Only report test passes, command outputs, or checks that you actually ran in the current session after your latest edit.
   - Never extrapolate or summarize unseen output as "all tests pass." State explicitly what was run and what was not checked.
5. **No speculative edits**:
   - Do not guess at a bug's cause or edit code "just in case." Gather evidence (logs, failing test, code trace) first.
