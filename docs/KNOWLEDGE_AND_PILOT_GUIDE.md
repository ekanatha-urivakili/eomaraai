# Knowledge and Pilot: guide

**Knowledge** answers from your own documents and shows where each statement comes from. **Pilot** operates the apps of your computer when you type or say what to do. How both work inside is in the [design](KNOWLEDGE_AND_PILOT.md).

## Knowledge

### In the app (web, desktop, phone)

1. Open **All tools → Knowledge**, write a name and press **Create**.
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

Without anything else, passages are found by their words. To find “cancel a trip” when the document says “call off a journey”, get a model for it, such as `embeddinggemma`, under **All tools → Models and keys**. Collections are then prepared in the background.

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
6. Switch on **Keep listening** to go on without pressing again. It hears you while it works too: say “stop” to end the task, or “in blue, please” to change it. “Stop listening” ends the listening.
7. When you like it, continue with step 3 of [First steps](#first-steps) for your real apps.

| Problem | What to do |
| --- | --- |
| No microphone button, only “Requests are given at the computer itself” | You are at another address. Open the link that is shown there |
| “The microphone is blocked” | Allow it for `localhost` in the browser, and for the browser under System Settings → Privacy & Security → Microphone |
| “Speech recognition is not installed on this computer” | Do step 1 |
| It stops listening although you speak | Come closer to the microphone, or choose another one in the settings of the system |
| “… is on this computer, but not on the practice computer” | The practice computer has only pretend apps. Press **Try it on my real apps** |
| It opened the browser, but cannot work in it | The page of Pilot is in the same browser, and Pilot never uses that. Give your requests in the desktop app or in another browser |
| It understands a word wrongly | Say a whole sentence, or type this request. The words that it understood are shown above the answer |
| “The system does not allow it yet” | Opening apps and websites works all the same. For the rest, give the permission for accessibility, as in [First steps](#first-steps), and start Eomara AI again |
| It cannot stop by voice while it works | Switch on **Keep listening**. Or press **Stop**, on the page or on your phone, or Esc twice on a Mac |
| It hears its own voice | Use headphones, or a lower volume. It leaves out what sounds like its own words, and never takes a “yes” while it speaks |

There is no word that wakes it up: it listens after you press the button or switch on **Keep listening**, and only as long as its page, live screen or small window is open.

### First steps

1. Open **Pilot** in the sidebar at `http://localhost:5310/app/`, or in the desktop app. On a narrow window it is under **All tools** in the menu.
2. Press **Practise first**. The practice computer has pretend apps, so nothing real happens. Try “Open Notes and write Buy milk”.
3. When you like it, switch **Practice computer** off.
4. **On a Mac**, the system wants your permission, and from macOS 26 on two of them: open System Settings → Privacy & Security, and switch on the app that runs Eomara AI under **Accessibility** and under **Screen & System Audio Recording**. Without the second, macOS hides the names in windows. Pilot still takes no pictures unless you switch that on. That is the desktop app, or the terminal where you ran `./start.sh`. **Open the settings of the Mac** on the page of Pilot leads to the one that is missing. Then start Eomara AI again and press **Check again**. After an update of the desktop app, take it out of those lists and add it again, because macOS knows it by its exact version.

### Asking for something

Type it, or press the microphone and say it. Speech is turned into text on this computer.

| You say | What happens |
| --- | --- |
| “Open Notes” | Done at once, without a model |
| “Open VS Code”, “Open settings” | Opens it for you, and does nothing in it |
| “Open example.org in Chrome” | Opens the website at once. Without a browser it takes your usual one |
| “Search Google for red kettles” | Opens the results in your browser |
| “Type buy milk” | Goes where the cursor is, or nowhere |
| “Press Save”, “Go to the tab Wikipedia”, “Scroll down” | Done at once, without a model |
| “Open Notes, write a shopping list and save it” | A model works it out, one step at a time |
| “What does this window say?” | A model reads the window and answers |
| “Show me where Save is” | Points at it with a frame, and presses nothing |
| “Save my note with the menu of the app” | A model chooses from the menus. Double click, right click and drag work too |
| “Remember that I like short notes” | Keeps this for later requests |
| “Stop” | Ends the task |

With **Keep listening** you can go on talking, and answer its questions with “yes” or “no”.

### While it works

- **Say more, or type it** and press **Say it**: “no, make it about coffee”. The change counts before the next step. It never answers an open question: that takes “yes”, “no” or the button.
- **Use your mouse or keyboard**, and Pilot waits until you have not touched them for a moment. Then it looks again and goes on. Right after you say yes to a step, it does that step at once. (On a Mac. Switch it off under **Wait while I use the computer**.)
- **Press Esc twice** to stop it, in any app. (On a Mac.)
- **Watch it:** the desktop app draws a red frame around what it is about to use, with a few words beside it. Under **Pace**, **Slow** leaves you time to follow.

### The live screen

Press **Open Live screen** on the Pilot page, or open `http://localhost:5310/app/pilot/live`. A field of particles fills the window. Its shape and colour, and the words below it, say what Pilot does: idle, listening, thinking, working, speaking, or waiting for you. The microphone, **Keep listening**, **Type** and **Stop** are at the bottom, and a question keeps **Yes** and **No** in view. **Controls** leads back to the page with all settings. If you hide the live screen or the small window, it releases the microphone. Start listening again when you return. With reduced motion there is a still picture in place of the particles. On a phone you can answer questions and stop Pilot there, but not give it a request.

### The small window

The desktop app opens a small Pilot window on top of your other apps with **Ctrl+Alt+P**, or from its menu bar with **Small Pilot window**. Change the shortcut under **Settings → App**. It looks like the live screen, in small. In a browser, the same page is `http://localhost:5310/app/pilot/small`. A browser cannot take keys outside its window, or draw over other apps, so the shortcut and the frame need the desktop app.

### How you like it

Under **Settings → Voice & Pilot**:

- **Instructions for every request**, such as “Write in British English”.
- **What it remembers**: up to 30 short notes. Only your own words get there, never what Pilot read in a window. Delete one, or all.

Neither can switch off a question or a rule. Passwords, keys and card numbers are refused. When you allowed cloud models for Pilot, both go to the model that you choose.

### Apps that say nothing about themselves

Some apps, such as games and drawing programs, tell screen readers nothing. For them you can allow **Pictures of windows**. It is off at first.

| Choice | What happens |
| --- | --- |
| **Off** | Pilot takes no pictures, and says that it cannot use the app |
| **For models on this computer** | It takes a picture of this one window, only when the window says nothing about itself |
| **Also for cloud models** | The picture may go to the cloud model that you chose, if you also allowed cloud models to see the window |

The model has to be able to read pictures, such as `gemma4:12b`. It only guesses where a button is. So **every** step from a picture shows you the picture with a cross on the place, and needs a press of the button. Pictures are not saved. A picture can show anything in the window, also a password that the window shows openly. On a Mac, the system asks for one more permission: **Screen Recording**.

### Switching it on and off

| Where | How |
| --- | --- |
| Web app and desktop app | The switch beside **Pilot** in the sidebar, or **Settings → Voice & Pilot** |
| Any page, while it works | **Stop Pilot** in the bar on top. **Answer** leads to its question |
| Menu bar of the desktop app | **Open Pilot**, **Small Pilot window**, **Stop Pilot**, **Turn off Pilot** |
| Terminal | `eomara pilot on`, `off`, `stop`. In `eomara chat`: `/pilot on`, `/pilot off`, `/pilot stop` |

It is switched on only at the computer itself. Switching it off and stopping it work from every device where you are signed in as the owner.

### What it asks, and what it never does

| | |
| --- | --- |
| Opens without asking, or asks first, as you choose | Apps and websites that you name, such as “open Word” |
| Asks once for each task or app | Before it uses an app that you have not allowed |
| Always asks, and needs a press of the button | Every step that a model guesses from a picture. Send, delete, buy, pay, accept, install, sign in, OK and similar buttons, answers to questions of an app, the Enter key, paste, and replacing a text |
| Only opens, when you ask for just that | Password managers. Also terminals, code editors and system settings, unless you switch on **Full Control mode** |
| With **Full Control mode** | Works in terminals, code editors and system settings, and needs a press for each step that changes something there |
| Never | Working in password managers, this app itself, password fields, addresses of your own network, and texts that look like a password, a key or a card number |

**Opening apps and websites** is **Without asking** at first. With **Ask first**, a spoken “yes” is enough. Opening is not using: nothing in the app is looked at until you ask for something in it, and then Pilot asks whether it may use the app.

**Steps inside apps** has two levels. **Ask each step** is the safe one to begin with. **Ask for risky steps** goes on by itself with the rest.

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
eomara pilot set opening ask      # ask before apps and websites open. free: without asking
eomara pilot set steps risky      # the same as --auto. ask: each step
eomara pilot allow Notes
eomara pilot tell "in blue, please"   # while it works, from another terminal
eomara pilot listen               # talk to it, until Ctrl-C
eomara pilot instructions "Write in British English."
eomara pilot remember "I like short notes"
eomara pilot forget 1             # or all
eomara pilot set pace slow        # slow, normal, fast
eomara pilot set pause off        # do not wait while I use the mouse
eomara pilot set show off         # no frame in the desktop app
eomara pilot set pictures local   # off, local, cloud
eomara pilot status
eomara pilot stop
eomara pilot off
```

`eomara pilot listen` needs voice input as above. On a Mac, the terminal asks for the microphone the first time. On Linux, install `alsa-utils`.

In `eomara chat`, write `/pilot Open Notes`, `/pilot tell in blue, please`, or `/pilot` alone to see how it is set. A phone or another computer can answer its questions and stop it, but cannot give it requests.

## Questions

**Can it still make something up?** Yes. No system can rule that out. When nothing fits, the engine answers itself, so the model cannot guess. When something fits, each sentence is compared with the passage that it names. That comparison looks at words and numbers and does not understand meaning, so open the source when it matters.

**Why does it say “I found nothing”, although it is in my document?** Use words of the document, or get a model for finding by meaning. Scanned pages are read when a model that sees is installed, such as `qwen3.5:4b`, and the file is added by itself. A folder leaves them out and says so. **Look into the documents** on the page of the collection shows what a question finds.

**Why is a correct sentence marked?** It uses other words than the passage. The mark means “look at the source”, not “wrong”.

**How does this save tokens?** Only the passages that fit are sent, not whole documents. The sources show both sizes. In our tries it was about 4,000 of 27,000 to 40,000 characters. Agents get shorter output of commands, and older views of a window are left out.

**Does my collection leave this computer?** Only when you choose a cloud model and allowed it for the collection and for each folder in it. Known forms of passwords and keys are taken out first.

**Why does Pilot not see my app?** It reads what the app tells screen readers. Games, some remote desktops and some older apps tell nothing. For those, allow [pictures of windows](#apps-that-say-nothing-about-themselves). Without that, it takes no pictures and does not click at positions that it guesses.

**It says that the window changed. Why?** Between your answer and the step, something moved. Then it does nothing and looks again. This is on purpose.

**Can a web page or a mail take it over?** It can try. What is in a window is handed over as data, orders of known forms make every step ask, and risky buttons always need your press. Do not let it work by itself in a window with text from strangers.

**Why is a spoken yes not enough for sending?** Anybody in the room can say it, and so can a video.

**Can I use it in another language than English?** Requests, yes, as far as the model and Whisper understand them. But the list of risky words is English. For apps in another language, choose **Ask each step**.

**Can I take back what it did?** Not through Eomara AI. Use undo in the app itself. That is why it asks before steps that cannot be taken back.

**Do I need the command line or the desktop app?** No. The page in the browser, `eomara pilot do` and the desktop app give the same requests to the same engine. The desktop app is the better place when Pilot should work in your browser.

**Which systems does it work on?** It was tried with real apps on Linux (X11). On macOS, opening real apps and websites was tried, but not yet pressing and writing in them. Windows has not been tried with real apps. See [STATUS.md](STATUS.md).
