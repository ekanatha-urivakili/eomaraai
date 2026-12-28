---
name: dev-code-reuse
description: Enforce code reusability, modularity, single source of truth and minimal maintainable changes after the requirements gate passes.
---
# Code reusability and maintainability

Use this skill when implementing features or refactoring (for product code, only after `python3 scripts/check_requirements.py --gate` passes).

1. **Search before writing**:
   - Search the codebase for existing utilities, validators, models, constants, and patterns before creating new ones.
   - Reuse and extend existing modules rather than duplicating logic across files.
2. **Single source of truth**:
   - Keep shared rules, schemas, limits, and error definitions in one canonical module.
   - Never copy-paste business, validation, or authorisation logic across endpoints or scripts.
3. **Small, cohesive, composable units**:
   - Each function or module should do one clear job with explicit inputs, outputs, and error handling.
   - Separate pure business logic from I/O (network, filesystem, CLI, database) so logic is easy to reuse and test.
4. **Avoid both duplication and premature abstraction**:
   - Extract a shared helper when logic is genuinely shared or represents a domain rule; do not invent speculative frameworks or unused extension points.
   - Follow the repository's existing conventions, types, and error-handling patterns.
5. **Traceability and cleanliness**:
   - Every piece of product code should trace to a confirmed requirement ID.
   - Remove dead code, unused imports, and temporary debug statements, then run the full test suite (`dev-testing`).
