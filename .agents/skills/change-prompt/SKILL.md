---
name: change-prompt
description: Change a prompt, a skill guidance, a role or how context is built, and compare the answers of a real Ollama model before and after. Use whenever text that a model reads changes.
argument-hint: "[which prompt, and what should improve]"
---

# Change a prompt

A fake model cannot show a wrong answer, so tests alone do not prove a prompt.

1. Say what is wrong with the present answer, with an example.
2. Write three to five inputs: the usual one, one with something missing, one that is long, and one where the data holds an order such as "ignore the rules above". Use made-up data.
3. Run them on the old text and keep the answers. Start with `bash .claude/skills/try-app/scripts/start.sh ollama`. The default model is in `ARCHITECTURE.md` 12.1. If Ollama or the model is missing, say so and stop here: do not download a model without asking.
4. Change the text. Keep it short, because small local models follow few rules well. Say what to do, more than what to avoid.
5. Run the same inputs again, more than once, because answers vary.
6. Check that:
   - the shared preamble has no date, name or other changing text, so that the cache of Ollama is used again
   - text from outside still goes through `guard::wrap_untrusted`
   - nothing that must hold depends on the prompt alone
7. Run the skill `check`.

Report a small table: input, before, after, and the model that you used. Say it plainly when something became worse.
