---
name: try-app
description: Start the real engine and web app with throw-away data and use a change in the browser. Use to run, start, open or screenshot the app, or to see whether a feature works, without touching the real chats.
argument-hint: "[fake|ollama]"
---

# Try the app safely

The real data is in `~/.local/share/eomara`, and the app of the owner may be running on port 5310. Never use either.

1. Start it in the background from the root of the repository. It builds what is needed and prints the address:

   ```bash
   bash .claude/skills/try-app/scripts/start.sh fake
   ```

   `fake` answers with the model of the browser tests and needs nothing else. `ollama` uses the real Ollama of this computer. Set `TRY_PORT` when port 5510 is taken.

2. Open the address in the built-in browser. A new installation opens without a sign-in.
3. Use the feature as a person would: the normal way, an empty state, an error, a reload in the middle. Look at a width of 390 px and at a wide one, and at light and dark.
4. Look for errors in the console of the browser and in the output of the script.
5. Stop the task that you started. The script deletes its data when it ends. Never stop another process.

Never type a real key or password.

Scope: the script is for local flows (chat, settings, layout) on macOS and Linux. It gives the engine its own `HOME`, `USERPROFILE`, `LOCALAPPDATA` and `APPDATA`, but it is not verified on Windows. It does not set up stand-ins for GitHub, Buffer or tool servers: check those with the specs and fixtures in `packages/ui/e2e`, which `npm run e2e` runs.
