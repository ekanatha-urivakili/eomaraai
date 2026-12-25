# Pilot next to Skydive: what is missing, and a plan

As of 25 December 2026. Skydive is described from [its documentation](https://learn.chatgpt.com/docs/features/skydive). It was not tried. **Phases 1 to 6 are built.** Phase 0, working inside real Mac apps, was tried in TextEdit, Firefox and Safari, and what failed is repaired. Some of it still has to be tried again. The table below shows Pilot before phase 1, and is kept as the reason for the plan. What was tried and how is in [STATUS.md](STATUS.md).

## Comparison

| Skydive | Pilot today | Gap | Phase |
| --- | --- | --- | --- |
| Works across apps by voice or typing | Yes. Working **inside** real Mac apps was never tried before phase 0 | Try it | 0 |
| A button in the sidebar | Under **More → Pilot** | Yes | 1 |
| Its own settings page | Choices are on the page of Pilot | Yes | 1 |
| Shortcut that opens it from any app, and can be changed | The desktop app has one that shows the whole window | Yes | 2 |
| Small window beside your work | Only the full page | Yes | 2 |
| Type more while it works, or say something else to steer it | It has to finish or be stopped | Yes | 2 |
| Your mouse or keyboard takes over, and it goes on when you pause | It notices a changed window and does nothing. It does not pause | Yes | 2 |
| Esc twice stops it | Stop button, “stop” when it listens, `eomara pilot stop`, a phone | Yes | 2 |
| Custom instructions | None for Pilot | Yes | 3 |
| Memory, with a reset | Goes on from the last request for ten minutes | Yes | 3 |
| Model speed and mouse speed | Choice of a model | Yes, as a choice of pace | 3 |
| Works in complex apps: spreadsheets, design, calendars | Press, write, keys, scroll. No double click, right click or drag | Yes | 3 |
| Listens all the time while it is on | Press to talk, or **Keep listening** between tasks | Partly | 4 |
| Starts to act while you still talk | Starts after you pause | Partly | 4 |
| Shows text, notes and drawings on the screen | Names each step on its page | Yes | 5 |
| Sees live video of the screen | Reads names and texts, takes no pictures | On purpose | 6 |

**Where Pilot is ahead:** speech is turned into text on this computer, and local models work without a subscription. Limits are enforced outside the model. It has a practice computer, runs on Linux, can be used from a terminal, and a phone can stop it. Skydive needs a Pro or Business Premium plan and is not offered in the UK, the EEA and Switzerland at its launch.

**What will not be equal:** speed. Skydive answers in real time from large servers. On this Mac (M2 Pro, 16 GB), `gemma4:12b` needed 44 seconds for four steps. Simple requests are done at once, because they need no model. The plan makes more requests simple, and does not promise live video.

## Settings

The same settings everywhere. The engine keeps and enforces them, so the three apps cannot differ.

| Setting | Choices | At first |
| --- | --- | --- |
| Pilot | On, off | Off |
| Use | My real apps, practice computer | You choose when you switch it on |
| **Opening apps and websites** | **Without asking, ask first** | **Without asking** |
| Working inside apps | Ask each step, ask for risky steps | Ask each step |
| Cloud models may see the window | On, off | Off |
| Wait while I use the computer | On, off | On |
| Pace | Slow, normal, fast | Normal |
| Show on the screen what it uses | On, off | On |
| Pictures of windows | Off, for local models, also for cloud models | Off |
| Instructions, and notes that it remembers | Your own words | Empty |
| Shortcut of the small window (desktop app) | Any | Ctrl+Alt+P |

**Opening is separate from working inside.** Before phase 1, “Open VS Code” did not ask and “Open Word” did, because Pilot could go on to use Word. Now both open as you chose. The question whether Pilot may use an app comes when it wants to do something in it.

**Without asking** covers what you name yourself. These rules stay with either choice:

- Sending, deleting, buying and the like need a press.
- An address that only a model chose needs a press.
- A model cannot open editors, terminals, password managers or settings.
- When a window holds text that reads like orders to an AI, every step asks.

## On and off in each app

| | Web app | Command line | Desktop app |
| --- | --- | --- | --- |
| On, off | A switch in the sidebar and under **Settings → Pilot** | `eomara pilot on`, `off`, and `/pilot on`, `/pilot off` in `eomara chat` | The same as the web app, and **Turn off Pilot** in the menu bar |
| Opening | **Settings → Pilot** | `eomara pilot set opening ask` or `free`, and the same after `/pilot` | The same as the web app |
| Stop now | A bar on every page while it works | `eomara pilot stop`, Ctrl-C | Menu bar, or Esc twice on a Mac |
| Talk from any app | No: a website gets no keys outside its window | No | Shortcut and small window |
| Drawings on the screen | No: a website cannot draw over other apps | No | Yes |

Switching **on** stays at the computer itself and needs the owner to be signed in. The menu bar opens the page for that. Switching **off** and stopping work from everywhere.

## Phases

Each phase is one pull request with tests, and is useful without the next one. Size **S** is less than the last pull request (apps and websites by name), **M** is about the same, and **L** is two or three times as much.

### 0. Try it inside real Mac apps (S, with you): done

You allow the terminal or the desktop app under **Privacy & Security → Accessibility**. Then: write a note, move between tabs, search on a website. What fails there is repaired first, because everything below builds on it.

- Prepared: the page of Pilot has **Open the settings of the Mac**, which leads to the right list. The text says what to do when the switch is on and it still does not work: macOS knows the app by its exact version, so an update needs the permission again
- Found on the first day, on macOS 27: with accessibility allowed, Pilot still could not look, and blamed accessibility. From macOS 26 on the names in windows also need the permission to record the screen. The text and the button now name the one that is missing
- Use the desktop app for it, not the terminal. A permission for the terminal holds for every program in it
- Works in TextEdit: reading the window, “Type buy milk”, “Save it”, and an entry of a menu
- Failed in Firefox, and is repaired: Firefox says yes when it is asked to choose a tab, and stays where it is, so tabs are clicked with the mouse now. “Go to the tab Wikipedia” needs no model any more. A press without an effect is not called done
- Failed with a small model, and is repaired: it said that a refused step had worked, so the engine names the refused steps first. It opened an invented address for “search this website”, so it has to look at the window first
- Second round, in Safari: tabs work. A search on Wikipedia did not, because the text was written without the cursor in the field, and because the next page was not waited for. Both are repaired, and the search then opened the article by one request
- `gemma4:12b` found and pressed the button in the picture of a real window once. Then it failed: the picture is a part of the screen, and the window of another app lay there. That app was in the picture, and the click was refused or missed. Repaired: the window comes to the front first, and a picture with another app in front is thrown away
- With a real mouse and a real keyboard, in Safari: Pilot waited while the mouse moved and did nothing on the page, and Esc twice ended the task. Right after a yes it does not wait, because the yes itself uses the mouse
- The picture with that repair, with another window laid over it before each step: the right button was pressed twice out of two
- For whoever tries it: Pilot opens browsers by their name, so a second copy of a browser with an empty profile does not keep it away from the windows of the owner. Say no to every step that opens something, and use a browser without private tabs

### 1. Switches and settings everywhere (M): built

- Engine: the setting `opening` (`free` or `ask`), and opening separate from using (`pilot/mod.rs`)
- Web: **Settings → Pilot**, Pilot in the sidebar with its state, a stop bar on every page
- Command line: `eomara pilot set`, `/pilot on|off|stop`
- Desktop: **Open Pilot**, **Stop**, **Turn off Pilot** in the menu bar. It uses the key file of the command line, as the extension for VS Code does, and has nothing that switches Pilot on
- Tests: both choices in all three apps, and each rule above with “without asking”

### 2. Talk from anywhere, and steer (L): built

- A second shortcut opens a small window on top of other apps, with microphone, text field, current step and Stop
- New words during a task change it before the next step. They count as words of the person and never answer an open question
- Pause when you use the mouse or keyboard, and go on when you stop. Esc twice stops
- **Found out:** `objc2-core-graphics` has safe functions that say how long ago the mouse and keyboard were used, and whether Esc is down. Without the permission for accessibility nothing was tried with real input. Windows and Linux have neither yet

### 3. Know your way of working (M): built

- Custom instructions. They can make Pilot stricter, never looser
- Memory: only what you ask it to keep, shown as a list, with delete and reset. Nothing that was read in a window
- Pace: slow, normal, fast. A pause before each step to follow along
- Double click, right click, drag and menus, with the same rules as a press

### 4. Faster listening (L): built

- The speech model stays loaded, in place of a new start for each sentence
- It listens while it works, so “stop” and changes are heard at once. It has to tell your voice from its own
- Clear requests start at the end of the phrase
- `eomara pilot listen` for the terminal

### 5. Show it on the screen (M, desktop app only): built

- A frame around the element before it is pressed, and a short text beside it
- “Show me where” points without pressing

### 6. Pictures of the screen (L, a decision of its own): built, and off at first

For apps that tell screen readers nothing. Off at first, needs the permission for screen recording, and local models only until you allow more. It ends the promise “takes no pictures of the screen” for people who switch it on, and a click at a guessed place cannot be checked as a named button can. Better decided after phases 0 to 3, when it is known which of your apps need it.

## Order

Planned: 0, 1, 2, 3, then 4 and 5, and 6 only if something is still missing. Built: 1, and then 2 to 6 together, as the owner asked. Then most of 0.
