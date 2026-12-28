# Logic and AI Requirements

## Functional & AI Rules
- [LR-1] Must: Compute the Chat home greeting from local device time of day (Morning 05:00-11:59, Afternoon 12:00-17:59, Evening 18:00-04:59) paired with the signed-in user's configured display name or generic greeting when blank (source: user request 2026-12-28, trace: BR-1, CR-4)
- [LR-2] Must: Persist pin state (`pinned` boolean) and optional accent/icon metadata for projects and chats so the slide-over drawer `Pinned` section and Project detail pin button stay synchronized across reloads and devices (source: user request 2026-12-28, trace: BR-2, BR-3)
- [LR-3] Must: Aggregate the `Code` tab overview from real daemon data—reporting the local host device name and online state alongside the user's recent agent tasks and team sessions ordered by most recent update (source: user request 2026-12-28, trace: BR-2, BR-3, IR-1)
- [LR-4] Must: Aggregate the `Artifacts` tab feed from the user's saved documents, carousels, diagrams, and generated media with deterministic title, artifact kind, preview excerpt or thumbnail reference, and timestamp ordered newest first (source: user request 2026-12-28, trace: BR-2, BR-3, IR-1)
- [LR-5] Must: Route all model-generated text, project instructions, and artifact previews through existing untrusted-content wrapping and safe Markdown/sandboxed rendering without executing raw HTML or model-supplied scripts (source: AGENTS.md and SECURITY.md, trace: BR-5, CR-2)

## Hand-off
- [LR-6] Must: Load the result in the engine from its kind and id, so that a client never sends its text (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-02, trace: BR-7, BR-8)
- [LR-7] Must: Take the goal of the new task only from the person, with an empty field at the start and no text of a model filled in (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-02, trace: BR-8)
- [LR-8] Must: Give the agent at most a quarter of the context of its model and never more than 16,000 characters of the result, and tell both the agent and the person when it was shortened (source: Q-13 and AGENTS.md, trace: BR-7)
- [LR-9] Must: Count as the origin of a result every folder and collection that it, or a result before it, came from: for an answer all earlier answers in the same branch of the chat, for a task its folder, its collection, the tasks that it went on from and what was handed to it, for a review its folder (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-02, trace: BR-8)
- [LR-10] Must: Hand on only a complete answer, a task that ended with an answer, and a review that ended, and refuse others with a reason (source: Q-12, trace: BR-7)
- [LR-11] Should: Offer the collections of the person in the form for agents of the web app (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 1.3, trace: BR-7)
