---
paths:
  - "crates/eomara-core/src/{llm,models,effort,prompt,guard,meaning,chat,compact,catalog,grounded,web_context}.rs"
  - "crates/eomara-core/data/*.{json,txt}"
---

# Models and prompts

- Text from a model, file, page or tool enters a prompt only through `guard::wrap_untrusted`.
- Before text goes to a cloud, check that the person allowed it, and use `guard::redact` where that path already does.
- Only a model named `provider/model`, or an Ollama cloud model that the person chose, leaves the machine. A stored key alone changes nothing, and a failing local model never falls back to a cloud.
- Never send `num_ctx` to Ollama. Keep `PREAMBLE` free of dates, names and anything that changes between requests.
- Local work waits for `Llm::take_lane`. Do not take the lane twice in one task: that waits forever.
- When something does not fit, send the `context` event. Never cut silently.
- A model breaks a form sometimes. Parse its reply as untrusted input, try again once, then say what is missing.
- Skills and roles are data in `data/skills.json` and `data/roles.json`. `catalog.rs` only reads them.
- A changed prompt needs a try with a real Ollama model. Use the skill `change-prompt`.
