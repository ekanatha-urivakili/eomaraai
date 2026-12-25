# Knowledge and Pilot: guide

**Knowledge** answers from your own documents and shows where each statement comes from. **Pilot** operates the apps of your computer when you type or say what to do. How both work inside is in the [design](KNOWLEDGE_AND_PILOT.md).

## Knowledge

### In the app (web, desktop, phone)

1. Open **More → Knowledge**, write a name and press **Create**.
2. Add files (PDF, Word, text, code), write a text, or add a folder. A folder has to be one that agents may use: **Allow another folder** leads there.
3. Press **Ask about it**, or choose the collection in any chat with the book button beside the message box.
4. Ask. The numbers in the answer, such as `[1]`, open the passage. Below the answer you see the sources, and a warning when a statement is not fully in them.

Two switches belong to each collection:

| Switch | On | Off |
| --- | --- | --- |
| **Only from these documents** (on at first) | When nothing fits, the app says so and asks no model | The model may add what it knows, and has to say so |
| **Cloud models may read it** (off at first) | Claude, OpenAI and Gemini get the passages that fit | Only models on this computer can answer from it |

A folder in the collection has its own lock for cloud models, and it counts too.

After you change files in a folder, press **Read what changed**. Only new and changed files are read again.

### Finding by meaning

Without anything else, passages are found by their words. To find “cancel a trip” when the document says “call off a journey”, get a model for it, such as `embeddinggemma`, under **More → Models and keys**. Collections are then prepared in the background.

### Terminal

```bash
eomara knowledge create Handbook
eomara knowledge add Handbook ./handbook.pdf ./notes.md
eomara knowledge ask Handbook "When do refunds arrive?"
eomara knowledge find Handbook "refunds"      # only the passages, no model
eomara knowledge update Handbook              # read its folders again
eomara ask --knowledge Handbook "Check whether the README agrees with our handbook"
```

In `eomara chat`, `/knowledge Handbook` answers from the collection, and `/knowledge off` ends that.

### VS Code

Press **+** in the side bar and choose a collection under **Answer from your documents**. Chats show their sources, and agent tasks can search the collection.

### LangChain, LangGraph and other AI apps

```bash
eomara mcp-serve --knowledge Handbook
```

This offers one tool, `search_knowledge`, over MCP. A complete LangGraph agent is in [examples/langgraph](../examples/langgraph). The app that you connect gets the passages and may send them to its own model. The switch for cloud models does not reach into other apps.

## Pilot

Pilot is **off** until you switch it on, and only the owner of the app can do that, at the computer itself.

### Control your computer by voice

[Watch the demo with sound](assets/voice-control.mp4). It was recorded on the practice computer.

1. **Get voice input once.** See [Voice](#voice) below. On a Mac: `bash scripts/engines.sh voice`, then `./start.sh`.
2. **Open Pilot at the computer itself:** <http://localhost:5310/app/pilot>. At the address for your phone, or at a tunnel, it takes no requests, also when you are at the same computer.
3. Press **Practise first**.
4. Press the round **microphone** button. The browser asks for the microphone the first time: allow it. Wait for “Listening…”, say “Open Notes”, and pause. It notices by itself that you are done.
5. It asks “Opens Notes? Yes or no?”, and listens again. Say “yes”.
6. Switch on **Keep listening** to go on without pressing again. Say “stop” to end, or say nothing for about nine seconds.
7. When you like it, continue with step 3 of [First steps](#first-steps) for your real apps.

| Problem | What to do |
| --- | --- |
| No microphone button, only “Requests are given at the computer itself” | You are at another address. Open the link that is shown there |
| “The microphone is blocked” | Allow it for `localhost` in the browser, and for the browser under System Settings → Privacy & Security → Microphone |
| “Speech recognition is not installed on this computer” | Do step 1 |
| It stops listening although you speak | Come closer to the microphone, or choose another one in the settings of the system |
| It understands a word wrongly | Say a whole sentence, or type this request. The words that it understood are shown above the answer |
| “The system does not allow it yet” | Give the permission for accessibility, as in [First steps](#first-steps), and start Eomara AI again |
| It cannot stop by voice while it works | It listens only when it waits for you. Press **Stop**, on the page or on your phone |

There is no word that wakes it up: it listens after you press the button, and never in the background.

### First steps

1. Open **More → Pilot** at `http://localhost:5310/app/`, or in the desktop app.
2. Press **Practise first**. The practice computer has pretend apps, so nothing real happens. Try “Open Notes and write Buy milk”.
3. When you like it, switch **Practice computer** off.
4. **On a Mac**, the system asks for a permission: open System Settings → Privacy & Security → Accessibility, and switch on the app that runs Eomara AI. That is the desktop app, or the terminal where you ran `./start.sh`. Then start Eomara AI again and press **Check again**.

### Asking for something

Type it, or press the microphone and say it. Speech is turned into text on this computer.

| You say | What happens |
| --- | --- |
| “Open Notes” | Done at once, without a model |
| “Type buy milk” | Goes where the cursor is, or nowhere |
| “Press Save”, “Scroll down” | Done at once, without a model |
| “Open Notes, write a shopping list and save it” | A model works it out, one step at a time |
| “What does this window say?” | A model reads the window and answers |
| “Stop” | Ends the task |

With **Keep listening** you can go on talking, and answer its questions with “yes” or “no”.

### What it asks, and what it never does

| | |
| --- | --- |
| Asks once for each task or app | Before it uses an app that you have not allowed |
| Always asks, and needs a press of the button | Send, delete, buy, pay, accept, install, sign in, OK and similar buttons, answers to questions of an app, the Enter key, paste, and replacing a text |
| Never | Terminals, code editors, password managers, system settings, this app itself, password fields, and texts that look like a password, a key or a card number |

**How much it asks** has two levels. **Ask each step** is the safe one to begin with. **Ask for risky steps** goes on by itself with the rest.

When a window holds text that reads like orders to an AI, every step asks from then on.

### Which model

Simple requests need none. For requests with several steps, choose a larger model under **What it may do**. In our tries, `gemma4:12b` opened an editor, wrote a line and saved it under a name in one and a half to two minutes. `qwen3.5:4b` handled one or two steps and failed at saving under a name. The model has to be able to use tools.

Cloud models are locked for Pilot until you switch on **Cloud models may see the window**. The text in the window then goes to that provider.

### Voice

On a Mac:

```bash
bash scripts/engines.sh voice
```

This gets whisper.cpp and its model, about 0.2 GB. Pictures are not needed for it. On Windows and Linux, install `whisper-cli` from [whisper.cpp](https://github.com/ggml-org/whisper.cpp), or name it in `EOMARA_WHISPER`, and put `ggml-small-q5_1.bin` into `models/whisper` of the engine folder. `EOMARA_ENGINE` can name that folder, and the message in the app says what is missing.

### Terminal

```bash
eomara pilot on --practice
eomara pilot do "Open Notes and write Buy milk"
eomara pilot on --auto            # ask only for new apps and risky steps
eomara pilot allow Notes
eomara pilot status
eomara pilot stop
eomara pilot off
```

In `eomara chat`, write `/pilot Open Notes`. A phone or another computer can answer its questions and stop it, but cannot give it requests.

## Questions

**Can it still make something up?** Yes. No system can rule that out. When nothing fits, the engine answers itself, so the model cannot guess. When something fits, each sentence is compared with the passage that it names. That comparison looks at words and numbers and does not understand meaning, so open the source when it matters.

**Why does it say “I found nothing”, although it is in my document?** Use words of the document, or get a model for finding by meaning. A scanned PDF has no text in it. **Look into the documents** on the page of the collection shows what a question finds.

**Why is a correct sentence marked?** It uses other words than the passage. The mark means “look at the source”, not “wrong”.

**How does this save tokens?** Only the passages that fit are sent, not whole documents. The sources show both sizes. In our tries it was about 4,000 of 27,000 to 40,000 characters. Agents get shorter output of commands, and older views of a window are left out.

**Does my collection leave this computer?** Only when you choose a cloud model and allowed it for the collection and for each folder in it. Known forms of passwords and keys are taken out first.

**Why does Pilot not see my app?** It reads what the app tells screen readers. Games, some remote desktops and some older apps tell nothing. It takes no pictures and does not click at positions that it guesses.

**It says that the window changed. Why?** Between your answer and the step, something moved. Then it does nothing and looks again. This is on purpose.

**Can a web page or a mail take it over?** It can try. What is in a window is handed over as data, orders of known forms make every step ask, and risky buttons always need your press. Do not let it work by itself in a window with text from strangers.

**Why is a spoken yes not enough for sending?** Anybody in the room can say it, and so can a video.

**Can I use it in another language than English?** Requests, yes, as far as the model and Whisper understand them. But the list of risky words is English. For apps in another language, choose **Ask each step**.

**Can I take back what it did?** Not through Eomara AI. Use undo in the app itself. That is why it asks before steps that cannot be taken back.

**Which systems does it work on?** It was tried with real apps on Linux (X11). The macOS and Windows parts are built on the same library, but nobody has tried them with real apps yet. See [STATUS.md](STATUS.md).
