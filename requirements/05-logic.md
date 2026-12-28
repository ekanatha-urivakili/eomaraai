# Logic and AI Requirements

## Functional & AI Rules
- [LR-1] Must: Compute the Chat home greeting from local device time of day (Morning 05:00-11:59, Afternoon 12:00-17:59, Evening 18:00-04:59) paired with the signed-in user's configured display name or generic greeting when blank (source: user request 2026-12-28, trace: BR-1, CR-4)
- [LR-2] Must: Persist pin state (`pinned` boolean) and optional accent/icon metadata for projects and chats so the slide-over drawer `Pinned` section and Project detail pin button stay synchronized across reloads and devices (source: user request 2026-12-28, trace: BR-2, BR-3)
- [LR-3] Must: Aggregate the `Code` tab overview from real daemon data—reporting the local host device name and online state alongside the user's recent agent tasks and team sessions ordered by most recent update (source: user request 2026-12-28, trace: BR-2, BR-3, IR-1)
- [LR-4] Must: Aggregate the `Artifacts` tab feed from the user's saved documents, carousels, diagrams, and generated media with deterministic title, artifact kind, preview excerpt or thumbnail reference, and timestamp ordered newest first (source: user request 2026-12-28, trace: BR-2, BR-3, IR-1)
- [LR-5] Must: Route all model-generated text, project instructions, and artifact previews through existing untrusted-content wrapping and safe Markdown/sandboxed rendering without executing raw HTML or model-supplied scripts (source: AGENTS.md and SECURITY.md, trace: BR-5, CR-2)
