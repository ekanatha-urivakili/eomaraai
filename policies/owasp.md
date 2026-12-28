# OWASP security reference: a starting point

Checked 28 December 2026. This is a pointer list for threat modeling, security requirements (`req-security`), and PR reviews (`req-pr-review`). Re-check the official OWASP project page before citing a specific version or item number.

| OWASP project | What it covers | Official source | Status |
|---|---|---|---|
| OWASP Top 10 (Web) | Most critical web application security risks (broken access control, crypto failures, injection, insecure design, misconfiguration, vulnerable components, auth failures, integrity, logging, SSRF) | [owasp.org/www-project-top-ten](https://owasp.org/www-project-top-ten/) | Pointer |
| OWASP API Security Top 10 | Broken object/function-level authorisation, broken authentication, unrestricted resource consumption, SSRF, unsafe API consumption | [owasp.org/API-Security](https://owasp.org/API-Security/) | Pointer |
| OWASP Top 10 for LLM Applications | Risks and mitigations for LLM-powered applications, including prompt injection and excessive agency | [OWASP GenAI LLM Top 10](https://genai.owasp.org/resource/owasp-genai-llm-top-10-2026/) | Pointer |
| OWASP Top 10 for Agentic Applications | Agent goal hijacking, tool misuse, identity and privilege abuse, and insecure inter-agent communication | [OWASP Agentic Applications Top 10](https://genai.owasp.org/top-10-for-agentic-applications-2026/) | Pointer |
| OWASP ASVS | Application Security Verification Standard — testable security controls by assurance level (L1, L2, L3) | [owasp.org/www-project-application-security-verification-standard](https://owasp.org/www-project-application-security-verification-standard/) | Pointer |
| OWASP Cheat Sheet Series | Practical implementation guidance for auth, session management, input validation, secrets, headers, and logging | [cheatsheetseries.owasp.org](https://cheatsheetseries.owasp.org/) | Pointer |

## Minimum baseline checks for every product
- **Access control**: deny by default; enforce object-level and function-level authorisation on the server for every request.
- **Injection & output handling**: parameterise queries, encode outputs, never concatenate untrusted text into SQL, shell commands, templates, or tool arguments.
- **Authentication & sessions**: strong auth, MFA where risk warrants it, short-lived tokens, safe logout and token revocation.
- **Secrets & cryptography**: no secrets in code, prompts, logs, or client bundles; standard vetted algorithms; TLS in transit, encryption at rest for sensitive data.
- **LLM & agentic controls**: treat all external text as untrusted data; least-privilege tool scopes; human approval before irreversible or high-impact tool calls; validate model outputs before executing or rendering.
- **Supply chain & dependencies**: pin versions, verify provenance where available, scan for known vulnerabilities, and keep a dependency update process.
- **Logging & monitoring**: log auth, access denials, and sensitive actions with tamper-evident audit context, without logging secrets or unnecessary personal data.
