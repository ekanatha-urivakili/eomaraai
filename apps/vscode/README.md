# Eomara AI for VS Code

Works with the engine of Eomara AI on this computer. Open the Eomara AI app first, or run `./start.sh`, and create the first account there.

- **Agent** in the side bar: choose *Agent, asks first*, *accepts edits* or *plans first*, and describe a task. A change that waits opens as a diff, and you approve or reject it. The next task goes on from the last one until you press *New*. `@` names a file.
- **Chat** in the same place: asks about the open file or the selection. Nothing of this chat is stored.
- **Choose the Model**: an Ollama model on this computer, or a model of Claude, OpenAI or Gemini if you stored a key in the app.
- **Review My Changes** (Command Palette, or the button above Source Control): the findings appear beside the code and in the Problems list. Each has *Apply Suggested Fix*, *Ask a Follow-up* and *Dismiss*.
- **Open the Whole App in the Editor** (Command Palette, or the button above the chat): every page of the app, in the browser that VS Code has built in. Sign in there once. An older VS Code without that browser opens your own browser instead.

The extension asks before the engine may read a folder, and again before it may change files there. It talks to `127.0.0.1` only. With a model of Anthropic, OpenAI or Google, the engine sends the code to that company, and only for folders where you allowed cloud models in the app.
