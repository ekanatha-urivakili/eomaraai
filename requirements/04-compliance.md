# Compliance & Standards Requirements

Checked 28 December 2026. Reference baselines: `policies/countries.md` and `policies/standards.md` (not legal advice).

## Country & Domain Status
| Region / Standard | Applicability to Eomara AI PWA Redesign | Status |
|---|---|---|
| Global self-hosted adult users | Local-only SQLite data on user's own computer; no central controller collecting personal data | Permitted |
| Children (US COPPA / UK Age Appropriate Design) | Not targeted at children; no child accounts | Out of scope |
| EU AI Act Article 50 (AI transparency, from 2 Aug 2026) | AI-generated replies and artifacts remain clearly labelled as AI output ([European Commission](https://digital-strategy.ec.europa.eu/en/faqs/transparency-obligations-under-article-50-ai-act), checked 2026-12-28) | Supported |
| WCAG 2.1 AA Accessibility ([w3.org/WAI](https://www.w3.org/WAI/standards-guidelines/wcag/), checked 2026-12-28) | Light and Dark themes, keyboard focus, touch targets, and screen-reader labels | Required |
| ISO/IEC 27001 / 27701 / 42001 / 25010 | Self-hosted open-source project; not seeking formal certification, adopting security, privacy, AI oversight, and quality practices | Aligned |
| PCI DSS / Payments | No billing, subscriptions, or payment processing | Not applicable |

## Compliance Requirements
- [CR-1] Must: Store all user profile, preference, pin, project, session, and artifact data exclusively on the user's local machine without third-party analytics or telemetry (source: open-questions.md Q-4 and policies/countries.md, trace: BR-3, BR-5)
- [CR-2] Must: Clearly label AI-generated responses, coding session outputs, and artifacts in the redesigned UI so users distinguish model output from engine-verified facts (source: EU AI Act Art. 50 guidance in policies/countries.md and SECURITY.md, trace: BR-1, BR-5)
- [CR-3] Must: Meet WCAG 2.1 AA contrast ratios (at least 4.5:1 for normal text and 3:1 for large text and interactive icons) in both Light and Dark themes, with full keyboard navigation and ARIA landmarks (source: policies/standards.md WCAG pointer, trace: BR-1, BR-2)
- [CR-4] Must: Exclude all commercial billing, payment collection, and hardcoded personal names from the UI, repository, and demo artifacts (source: open-questions.md Q-6 and AGENTS.md rule 6, trace: BR-1, BR-4)

## Hand-off
The status of each country above does not change: no new kind of personal data, no new receiver and no decision about people.

- [CR-5] Must: Keep results that are handed on and the record of it on the user's own machine, and send them only to a cloud model that the person chose for this task (source: SECURITY.md, trace: BR-8)
- [CR-6] Must: Show in the form and in the task that the handed-on text was made by AI, and which answer, task or review it came from (source: CR-2, trace: BR-7)

## Plans (Phases 2-4)
No new personal data category, external controller, or automated decision about people is introduced. All Plan records, step outputs, and triggers stay in local SQLite on the user's machine.

- [CR-7] Must: Keep all Plan definitions, step outputs, events, and trigger configurations exclusively in local SQLite and send step context to a cloud provider only when the person explicitly chose a cloud model and no source is cloud-locked (source: CR-1, SECURITY.md, trace: BR-9, BR-12)
- [CR-8] Must: Label model-proposed Plans and model-generated step outputs as AI-generated while presenting engine-verified state, actions, and diffs separately (source: CR-2, docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 9, trace: BR-9, BR-10)

## Pilot Particle Live Screen
No new personal data is collected or transmitted. Microphone audio remains local to the browser `AudioContext` and the user's local daemon transcription endpoint.

- [CR-9] Must: Keep all microphone audio analysis, particle rendering, and Pilot state handling strictly local in the browser and local daemon with zero third-party scripts, fonts, or telemetry (source: CR-1, SECURITY.md, trace: BR-13, BR-15)
- [CR-10] Must: Meet WCAG 2.1 AA contrast, keyboard navigation, screen-reader live-region announcements, and `prefers-reduced-motion` support across both Light and Dark themes on the live particle screen (source: CR-3, policies/standards.md WCAG pointer, trace: BR-13, BR-14)

## Pilot Full Control & Live Action Visibility
No new personal data is collected or transmitted off-device. All overlay labels and step feeds stay local and render untrusted app strings as plain text only.

- [CR-11] Must: Render all live action labels in the desktop HUD and web live feed as escaped plain text with WCAG 2.1 AA contrast and `prefers-reduced-motion` support, without transmitting screen or action metadata to any third party unless the owner explicitly opted into a cloud model for Pilot (source: CR-1, CR-3, SECURITY.md, trace: BR-16, BR-17)
