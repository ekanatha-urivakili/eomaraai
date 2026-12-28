# Eomara AI for VS Code

Works with the engine of Eomara AI on this computer. Open the Eomara AI app first, or run `./start.sh`, and create the first account there.

- **Agent** in the side bar: choose *Ask first*, *Accept edits*, *Plan*, *Auto* or *Turbo* in the dropdown below the message box, and describe a task. A change that waits opens as a diff, and you approve or reject it. With a no you can say what it should do instead. When the agent has a question, you choose an answer, write your own, or let it decide, and a number on the icon says that it waits. Below its answer stands what the engine recorded: changed files, commands and refused actions. The next task goes on from the last one until you press *New chat*. `@` names a file.
- **Chat** in the same dropdown: asks about the open file or the selection. Nothing of this chat is stored.
- **Documents:** *More*, *Write an architecture document*, or `/design-doc` in the chat. Below a long answer, one button opens it as a Markdown file with its preview, and another saves it as PDF. Whether the preview draws Mermaid depends on your VS Code and its extensions. The whole app always draws it.
- **Memory:** `/remember` keeps a fact. The chat uses what the app remembers about you, as the app does. Switch it off in the app under All tools, Memory.
- **`+`** below the message box: upload files or images, mention a file of the project, send the open file along or not, and *Plan, work, check* for a large task: one agent plans it, one does it, and one checks the changes.
- **Knowledge:** in the same menu, *Answer from your documents* chooses a collection that you made in the app. The answer then has its sources below, with a warning when a statement is not in them, and an agent task can search the collection.
- **Effort** in the dropdown beside the model, or *Choose the Effort* in the Command Palette: how thorough the model is. It shows the levels that the model has. Without a choice, the setting of the app counts.
- **Copy and Delete** below each message. A deleted message is gone for good. What an agent did stays in its history in the app, and its changes stay in your files.
- **Model** in the dropdown beside the mode, or *Choose the Model* in the Command Palette: an Ollama model on this computer, or a model of Claude, OpenAI or Gemini if you stored a key in the app.
- **Review My Changes** (Command Palette, or the button above Source Control): the findings appear beside the code and in the Problems list. Each has *Apply Suggested Fix*, *Ask a Follow-up* and *Dismiss*.
- **Give a Team a Goal** (Command Palette, or *Team* in the side bar): several agents split the goal, check each other and show one result. The list says what each task does, the number and the status bar say what needs you, and a click on a task opens its question or its files before and after. *Take the Result of the Team* puts it into the folder, without a commit. The plan is changed on the board in the app, which one button opens.
- **Open the Whole App in the Editor** (Command Palette, or *More* above the chat): every page of the app, in the browser that VS Code has built in. Sign in there once. An older VS Code without that browser opens your own browser instead.
- **Dictation** works in the app in your browser. VS Code does not let a side bar use the microphone.

The extension asks before the engine may read a folder, and again before it may change files there. It talks to `127.0.0.1` only. With a model of Anthropic, OpenAI or Google, the engine sends the code to that company, and only for folders where you allowed cloud models in the app.
