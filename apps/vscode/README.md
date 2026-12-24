# EminentAI Local for VS Code

Works with the engine of EminentAI Local on this computer. Start that first with `./start.sh`, and create the first account in the browser.

- **Review My Changes** (Command Palette, or the button above Source Control): the findings appear beside the code and in the Problems list. Each has *Apply Suggested Fix*, *Ask a Follow-up* and *Dismiss*.
- **Open the Whole App in the Editor** (Command Palette, or the button above the chat): every page of the app, in the browser that VS Code has built in. Sign in there once. An older VS Code without that browser opens your own browser instead.
- **Chat** in the side bar: asks about the open file or the selection. Nothing of this chat is stored.

The first review of a folder asks if the engine may read it, and the first fix asks if it may change files there. The extension talks to `127.0.0.1` only. If you set `eminent.model` to a model of Anthropic, OpenAI or Google, the engine sends the code to that company.
