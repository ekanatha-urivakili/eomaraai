---
name: req-security
description: Define OWASP-aligned security requirements and threat controls for web, API, data and AI/agent features. Use alongside req-risk before architecture or whenever adding auth, external inputs, APIs or AI tools.
---
# Security and OWASP requirements

Start from `policies/owasp.md` and `policies/standards.md`. Output: `SR` lines in `requirements/05-risk.md` (or `requirements/05-nfr.md` for measurable security targets), each tracing to a `BR`, `CR` or `RR`. The gate needs at least one.

1. **Map the attack surface**: entry points, user roles, trust boundaries, sensitive data stores, external APIs, and AI/tool actions.
2. **Cover OWASP Web & API risks**:
   - Access control: deny by default; server-side object-level and function-level authorisation on every endpoint and action.
   - Injection & validation: strict input validation, parameterised queries, safe output encoding, SSRF allow-lists for outbound calls.
   - Authentication & sessions: credential protection, brute-force limits, session expiry, revocation, and MFA for privileged or high-risk actions.
   - Data & secrets: encryption in transit and at rest, secret storage outside code/logs/prompts, key rotation, minimal data exposure in responses and errors.
   - Abuse & availability: rate limits, payload size caps, pagination/query bounds, and cost ceilings.
   - Supply chain: dependency pinning, vulnerability scanning, and no unvetted third-party scripts or packages.
3. **Cover OWASP LLM & Agentic risks (if AI is used)**:
   - Prompt injection: untrusted text (web, docs, uploads, user input, tool outputs) never overrides system rules or triggers privileged tools.
   - Excessive agency: least-privilege tool permissions, explicit allow-lists, and human approval for spend, send, delete, publish, or permission changes.
   - Improper output handling: validate and sanitise model output before running code, queries, commands, or rendering HTML.
   - Sensitive data disclosure: prevent cross-tenant leakage, training-data leakage, and PII/secret exposure in prompts or logs.
4. **Define security verification**: every `SR` must state how it will be tested (unit/integration abuse test, authz matrix test, or security scan).
5. State security outcomes and constraints, not vendor or library choices, until `--gate` passes.
