# Standards mapping

Checked 28 December 2026. Using this kit does not make anyone certified, compliant or approved.
A certificate needs an audit by an accredited body. The mapping is our own reading by topic: check it against the standard itself.

| Standard | Current edition | What it is about |
|---|---|---|
| ISO 9001 (the certifiable one in the ISO 9000 family) | [2026, 6th edition, 16 Sep 2026](https://www.iso.org/standard/9001) | Quality management |
| ISO/IEC 27001 | [2022, 3rd edition, plus Amendment 1:2024](https://www.iso.org/standard/27001) | Information security management |
| ISO/IEC 27701 | [2025](https://www.iso.org/standard/27701) | Privacy information management |
| ISO/IEC 42001 | [2023](https://www.iso.org/standard/42001) | AI management |
| ISO 22301 | [2019, plus Amendment 1:2024](https://www.iso.org/standard/22301); a new edition is being drafted | Business continuity |
| ISO/IEC 25010 | [2023](https://iso.org/standard/78176.html) | A list of software quality topics, useful for req-quality |
| PCI DSS | 4.0.1, see `domains/payments.md` | Card data |
| WCAG | Pointer: w3.org/WAI | Accessible web and apps |
| OWASP (Web, API, LLM and Agentic Top 10, ASVS) | Pointer: see `policies/owasp.md` | Application, API, and AI security controls |

Many older guides still describe ISO 9001:2015. The [ISO technical committee](https://committee.iso.org/sites/tc176sc2/home/news/content-left-area/news-and-updates/news-2.html) lists 30 September 2029 as the transition deadline for organisations certified under the 2015 edition. Confirm your schedule with your certification body.

## Where the kit helps, and what is still missing
| Topic | In the kit | You still need |
|---|---|---|
| ISO 9001: customer requirements and review | Discovery, PRD, readiness review, confirmation | Real customer feedback and records |
| ISO 9001: risk and change | Risk skill, re-confirmation after any change | A named owner and regular reviews |
| ISO 9001: documented information | Files in Git with history | Retention and access rules |
| ISO 27001: risk assessment | Risk skill, worst outcomes listed | A security risk register and Statement of Applicability |
| ISO 27001: access and secrets | No keys in the repository, least permission | Key vault, access reviews, leaver process |
| ISO 27001: suppliers | API policy checks | Contracts and supplier reviews |
| ISO 27001: secure development | PR review skill and CI checks | Security testing, incident process |
| ISO 42001: AI risk and oversight | Person confirms, person approves risky actions, AI output labelled | AI impact assessment, monitoring |

## Regulators
Regulator topics live in the domain packs. For the UK's FCA see `domains/trading/README.md`.
