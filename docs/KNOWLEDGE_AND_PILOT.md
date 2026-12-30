# Knowledge and Pilot: design

Two features, one document. **Knowledge** answers from your own documents and shows where each statement comes from. **Pilot** operates the apps of this computer from a typed or spoken request, inside limits that the engine enforces.

How to use them is in the [guide](KNOWLEDGE_AND_PILOT_GUIDE.md). What is built and what was tried is in [STATUS.md](STATUS.md).

## 1. What was looked at, and what was chosen

### ChatGPT Skydive and NVIDIA NOCA

Both appeared in December 2026, so this is a snapshot of 25 December 2026.

| | Skydive (OpenAI) | NOCA (NVIDIA) | Pilot (this app) |
| --- | --- | --- | --- |
| What it is | A voice and text agent in the ChatGPT desktop app, for paid plans | An open toolkit for agents that operate a separate machine | A page, a command and an API of this app |
| Voice | Yes, always listening while it is on | None in the pages that were read | Yes: press to talk, or hands-free while a task runs. Speech is turned into text on this computer |
| How it sees | A live feed of the screen | Screenshots, or the accessibility tree | The accessibility tree. A picture of one window only when that is switched on and the window says nothing about itself |
| Who decides | Asks before some actions, such as sending or deleting | The runtime outside the model decides. Each approval covers one exact action | Rules in Rust decide. Each approval covers one exact action |
| Old view of the screen | Not described | Refused: a view has an id and ends after 30 seconds | Refused after 120 seconds, because local models are slow. In any case the engine looks again right before each action |
| Stop | Button, Escape twice, or the shortcut | A command | Button, “stop”, Escape twice on a Mac, `eomara pilot stop`, or any other signed-in device |
| Model | OpenAI only | Any with an OpenAI interface | Ollama by default. Claude, OpenAI and Gemini only after a switch of its own |

Three ideas come from there: views that expire and approvals for one exact action (NOCA), and that the person always wins over the agent (Skydive). Nothing was copied.

Sources: [Skydive](https://openai.com/index/meet-skydive/), [its help page](https://help.openai.com/en/articles/20001745-using-skydive-on-your-mac), [NOCA agent](https://docs.nvidia.com/noca/docs/how-it-works/agent), [NOCA computer controller](https://docs.nvidia.com/noca/docs/how-it-works/controllers/computer), [NOCA tasks](https://docs.nvidia.com/noca/docs/cua-task-management).

### LangChain and LangGraph

LangChain and LangGraph run on Python or JavaScript. This engine is one Rust program without a second runtime, and all five apps talk to it. Putting Python inside would add a service to install, update and secure on each Mac and PC, for steps that need a few hundred lines.

| Option | Decision | Reason |
| --- | --- | --- |
| LangGraph in a Python service | No | A second runtime and a second door to the documents |
| `rig`, `swiftide`, `langchain-rust` | No | Each brings its own model layer. This engine has one already, with the lane for local models, the cloud lock and the guards |
| The LangGraph **pattern** in Rust | Yes | Search, grade, rewrite, answer, check: a small state machine whose steps and limits are tested |
| LangGraph **from outside** | Yes | `eomara mcp-serve --knowledge NAME` offers the search as an MCP tool. [examples/langgraph](../examples/langgraph) uses it |
| [`text-splitter`](https://crates.io/crates/text-splitter) (MIT) | Yes | Cuts text at headings, paragraphs and sentences |
| [`xa11y`](https://crates.io/crates/xa11y) (MIT) | Yes | One interface to the accessibility trees of macOS, Windows and Linux, without `unsafe` in this code |
| `sqlite-vec` | No | Loading it needs `unsafe`, which the rules here forbid. Comparing 20,000 vectors in Rust is fast enough |
| LLMLingua and similar | No | They need Python and a second model, and cutting single words out of tool results can break them |

### “No hallucinations”

No system can promise that a model never makes something up, and this one does not. It does four things that can be tested:

1. It answers from passages that were found, and numbers them.
2. When nothing fits, the engine says so itself. The model is not asked, so it cannot guess.
3. After the answer, Rust compares each sentence with the passage that it cites, including its numbers.
4. What is not covered is marked for the reader.

The check compares words and numbers. It does not understand meaning: it can miss a wrong statement that uses the right words, and it can mark a correct one that uses other words.

## 2. High-level design

```mermaid
flowchart LR
  subgraph Clients
    W[Web app and PWA]
    D[Desktop app]
    C[Command line]
    V[VS Code]
    X[LangGraph or other MCP app]
  end
  subgraph Engine["eomarad (Rust)"]
    H[HTTP API and guards]
    K[knowledge.rs<br/>store, search]
    G[grounded.rs<br/>grade, rewrite, check]
    A[agents.rs<br/>runs, approvals, stop]
    P[pilot/<br/>rules, views, actions]
    T[compact.rs<br/>shorter tool results]
    L[llm.rs<br/>one lane for local models]
  end
  DB[(SQLite<br/>FTS5 and vectors)]
  O[Ollama]
  Cl[Claude, OpenAI, Gemini]
  OS[Accessibility interface<br/>of the system]
  W & D & C & V --> H
  X -->|MCP| C
  H --> G --> K --> DB
  H --> P --> OS
  P -->|steps, approvals| A
  A --> T
  A -->|search_knowledge| K
  G & A & P --> L
  L --> O
  L -.->|only when allowed| Cl
```

| Part | Does | Never does |
| --- | --- | --- |
| `knowledge.rs` | Stores collections, cuts texts into pieces, searches | Decide what is true |
| `grounded.rs` | Runs the steps of an answer, checks it | Change what the model wrote |
| `pilot/mod.rs` | Turns a wish of the model into one checked action | Let the model describe its own action to the person |
| `pilot/rules.rs` | Says no, ask, or go, from what the engine saw | Read what the model says about an action |
| `pilot/said.rs` | Finds the app or website that somebody means: “VS Code”, “argos dot co dot uk” | Open anything |
| `pilot/desk.rs` | Looks at windows and acts in them | Decide what is allowed |
| `pilot/live.rs` | Keeps what belongs to the task that runs now: new words, the pause, the frame, the picture | Decide anything, or store it |
| `pilot/practice.rs` | A pretend computer for trying out and for tests | Touch anything real |
| `ears.rs` | Keeps the speech model loaded, and ends it after five quiet minutes | Keep a recording |
| `compact.rs` | Shortens the output of commands for the model | Change what is stored for the person |

## 3. Low-level design: Knowledge

### Data

Migration 8 adds:

| Table or column | Holds |
| --- | --- |
| `knowledge` | A collection: owner, name, `strict`, `cloud_allowed` |
| `knowledge_sources` | One document: a file of Space, a text, or a file of a folder, with its hash |
| `knowledge_folders` | Which folders a collection has. It keeps them also while no document is left in one |
| `knowledge_pieces` | A piece: place, heading, text, vector and the model that made the vector |
| `knowledge_fts` | The search by words (FTS5), kept up to date by triggers |
| `conversations.knowledge_id` | The collection that a chat answers from |
| `messages.sources` | The passages and the result of the check, for that answer |
| `runs.knowledge_id`, `runs.saved_tokens` | The collection of a task, and what was not sent to the model |

Everything goes when its owner, file or folder permission goes. A folder whose time is over is left out of every search at once.

### Adding a document

```mermaid
sequenceDiagram
  autonumber
  actor P as Person
  participant U as App
  participant H as API
  participant K as knowledge.rs
  participant S as SQLite
  participant O as Ollama
  P->>U: Adds a file, a text or a folder
  U->>H: POST /api/knowledge/{id}/sources
  H->>K: Owner, size and secret files are checked
  K->>K: Text is read, then cut at headings and sentences
  K->>S: Pieces are stored in one transaction
  H-->>U: What was added, and what was left out and why
  K->>O: Vectors, in the background, if a model for them is there
  O-->>K: Numbers for 32 pieces at a time
  K->>S: Vectors are stored beside their pieces
  Note over K,O: Without such a model the search works by words
```

### Answering

```mermaid
sequenceDiagram
  autonumber
  actor P as Person
  participant C as chat.rs
  participant G as grounded.rs
  participant K as knowledge.rs
  participant M as Model
  P->>C: A question in a chat with a collection
  C->>C: Cloud model? Only if collection and folders allow it
  C->>G: Question and the last turns
  G->>K: Search by words and by meaning
  K-->>G: Best pieces, without near copies
  G->>G: Grade: do they hold the words that matter?
  alt weak, and not rewritten yet
    G->>M: Write the question so that it stands alone
    M-->>G: A better question
    G->>K: Search again, once
  end
  alt still nothing, and the collection is strict
    G-->>C: Fixed answer: nothing was found
  else something was found
    G-->>C: Numbered passages, marked as untrusted
    C->>M: Question, passages, and the rule to cite [n]
    M-->>C: Answer, shown while it is written
    C->>G: Check each sentence against its passage
    G-->>C: Supported, partly, or not
  end
  C-->>P: Answer, sources, and marks for what is not covered
```

### States of an answer

```mermaid
stateDiagram-v2
  [*] --> Search
  Search --> Grade
  Grade --> Rewrite: weak, first time
  Rewrite --> Search
  Grade --> Abstain: nothing, strict
  Grade --> Answer: found, or not strict
  Answer --> Check
  Check --> [*]
  Abstain --> [*]
```

There is at most one rewrite, so the longest path is five steps and one more call of the model.

## 4. Low-level design: Pilot

### What the model can ask for

| Tool | Does |
| --- | --- |
| `look` | Lists what can be used in the window in front, with numbers |
| `open_app` | Starts an app, or brings it to the front |
| `open_site` | Opens a public website in a browser, by its address |
| `press` | Presses a numbered element, once, twice, or with the right button |
| `drag` | Drags one numbered element onto another |
| `menu` | Chooses an entry from the menus of the app |
| `point` | Shows where an element is, and presses nothing |
| `type_text` | Writes into a numbered field |
| `press_key` | Presses keys of a short list, such as `enter` or `cmd+s` |
| `scroll` | Scrolls a numbered area |
| `press_at`, `type_here` | Only with a picture: press a place in it, and write where the cursor then is |

The last two exist only when the person allowed pictures and the model can read them. Otherwise an app that offers nothing to assistive technology cannot be operated, and Pilot says so.

### While a task runs

- **New words** wait in `live.rs` and are read before the next step. A step that the model asked for before it read them is not done. They count as words of the person, so an address in them opens without a question, but they never answer an open question.
- **The person has priority.** On a Mac the engine asks the system how long ago the mouse or keyboard was used, and leaves out what Pilot did itself. It waits, looks again, and goes on. Esc twice within 0.6 seconds stops the task. Both use safe functions of `objc2-core-graphics`, because `unsafe` is not allowed here.
- **A step that changed nothing** is refused once when the model asks for it again. Small models otherwise press “New note” until they are stopped.
- **The frame** is drawn by the desktop app, which asks `/api/pilot?brief=1&marks=1`. When nobody asks, the engine does not wait for it. The same answer has the words for the banner with the step, without secrets. The banner is taken away before a picture of a window.

### Pictures

A window that names no elements can be photographed when the person allowed that. The model gets the picture and answers with a place. The engine cannot know what is there, so it shows the picture with a cross, needs a press, and compares the window with the picture again before the click. After a step, it tells the model whether the picture changed.

### The rules, in the order in which they are applied

| Rule | Result |
| --- | --- |
| Pilot is off, the person is not the owner, or the request comes from another device | Refused. Another device of the owner can answer questions and stop |
| Password manager, by the name of the app | Never looked at or used. Started only when the whole request of the person is “open this app”. A model is refused |
| Terminal, code editor or system settings, by the name of the app | The same, unless the owner switched on Full Control at this computer. Then the first use asks, and so does each step that changes something there. A spoken yes does not count. A text with several lines is refused in a terminal |
| A terminal whose title names `eomara` | Refused, always, because `eomara chat` can answer the questions of Pilot |
| This app itself, by its name and the title of its window | Refused, always |
| An address of this computer or its network, with a port or a password | Refused, always |
| A password field, or a text that looks like a secret or a card number | Refused, always |
| Keys that lock, log out, quit or switch apps | Refused, always |
| The view is older than 120 seconds, or the element or window changed | Refused. The model has to look again |
| A website | Goes on when the person said this address. Asks when they said only its name, and a spoken yes counts. Every other address needs a press, because it could carry away what Pilot has read |
| An app that was not allowed before | Asks |
| A word such as send, delete, buy, pay, publish, accept or install in the name of the element or in what the app says about it; an answer to a question of the app; Enter, delete, paste and cut; a shortcut that is not on the list of harmless ones; Space on such an element; replacing a text; an element without a name | Asks, always, and a spoken yes does not count |
| The screen holds text that reads like orders to an agent | Asks for everything until the task ends |
| A place in a picture, and writing after it | Asks, always, and a spoken yes does not count |
| An entry of a menu, a double click, a right click, dragging | The same rules as a press, with the words of the entry or of both elements |
| Anything else | Asks, or goes on, as the person chose. A simple request, such as “press Save”, is its own answer |

### One task

```mermaid
sequenceDiagram
  autonumber
  actor P as Person
  participant U as Pilot page
  participant W as Whisper
  participant A as pilot/mod.rs
  participant R as pilot/rules.rs
  participant M as Model
  participant OS as Accessibility interface
  P->>U: Presses the microphone and says a request
  U->>W: Recording, on this computer
  W-->>U: Words, which the page shows
  U->>A: POST /api/pilot/tasks
  A->>A: Owner, this computer, switched on, one at a time
  opt a simple request, such as “open Notes”
    A->>A: Understood without a model
  end
  loop at most 25 steps
    A->>M: Goal, and the last view as untrusted text
    M-->>A: One action
    A->>R: The action, with the element that the engine saw
    alt forbidden or out of date
      R-->>A: Refused, with the reason for the model
    else has to be asked
      A-->>U: The action in words made by the engine
      U-->>P: Shown and read aloud
      P->>U: Yes or no
      U->>A: Answer for this very action
    end
    A->>OS: Look again: the same window, the same element?
    A->>OS: Act
    OS-->>A: The window afterwards, and what the step changed
  end
  opt the model says that it is done
    A->>M: These steps were really done. Is that all?
    M-->>A: The answer, or one more action
  end
  A-->>U: What was done
  U-->>P: Shown and read aloud
```

### Stopping

```mermaid
sequenceDiagram
  autonumber
  actor P as Person
  participant U as Any signed-in device
  participant A as agents.rs
  participant R as pilot/mod.rs
  P->>U: Stop button, or “stop”
  U->>A: POST /api/agent/runs/{id}/cancel
  A->>A: The task is cancelled, a waiting question is void
  A->>R: No further action starts
  A-->>U: Stopped, with the steps that were done
  Note over R: An action that already reached an app is not taken back
```

### Voice

“Yes” by voice is taken only for steps that no rule calls risky, because a video or another person in the room can say it too. Risky steps need a press, and the engine enforces that. “No” and “stop” always count.

Whisper gets a short text with typical requests beforehand, so that “type” is not heard as “tight”. Voice needs only the program and the model for speech, not the picture engine.

### What small models needed

Each of these came from a try with a real model and real apps:

| Seen | Built in |
| --- | --- |
| The model did not notice that a value had changed | Each new view begins with what the step changed |
| It said “saved” and had not saved | Before the end, the engine lists the steps that were really done and asks once more |
| It took the number of a button to write a text | The refusal names the numbers of the fields |
| “Type …” with the cursor nowhere went into another document | Such words go to the cursor or nowhere, and never into a password field |
| It pressed the same thing again and again | The same step more than four times ends the task |

### On each system

| System | Looks through | Presses through |
| --- | --- | --- |
| macOS | Accessibility interface, with a permission of the person | The same |
| Windows | UI Automation | The same |
| Linux with X11 | AT-SPI | A click in the middle of the element that was found, because GTK does not answer over AT-SPI while its own dialog is open |
| Linux with Wayland | AT-SPI | AT-SPI, as far as the desktop allows it |

## 5. Saving tokens

| Measure | Where |
| --- | --- |
| Passages in place of whole documents | `knowledge.rs`. Each answer shows both sizes |
| Simple requests to Pilot need no model | `pilot/mod.rs` |
| Command output without colours, progress lines and long runs of similar lines | `compact.rs`. The stored step stays whole |
| A list of elements in place of screenshots, and only the newest one. Where a picture is needed, only the newest picture | `pilot/mod.rs` |
| The system text stays the same, so caches of Ollama and Claude can be used | `prompt.rs`, as before |

## 6. Threats

| Threat | Answer |
| --- | --- |
| A document or a window gives orders to the model | It is marked as data. Orders of a known form are flagged, and in Pilot everything asks from then on |
| Pilot approves its own question | This app is always refused, by its name and by the title of its window |
| An address carries away what stood in a window | The engine compares it with the words of the person. When they did not say it, it is shown whole and needs a press |
| A model hides what it does | The words in the question come from the element that the engine found, not from the model |
| The screen changes between question and answer | The element is looked up again. When it differs, nothing happens |
| A picture holds orders or a false button | Text in a picture cannot be checked, so each step from a picture needs a press, with the place shown |
| Somebody else gives it words during a task | Words are taken only from the owner at this computer |
| Its own voice says “yes” | A yes that is heard while it speaks does not count |
| Something that was read ends up in its memory | Only words of the person are kept. No tool of the model writes there |
| Private documents go to a cloud | Two locks: collection and folder. Known forms of secrets are taken out before sending |
| Screen text goes to a cloud | A switch of its own, off by default |
| Another AI app reads a collection over MCP | It gets one tool that searches one collection, and no files. What it does with the passages is up to that app, and the guide says so |
| Another account reads a collection | Every query names the owner. Others get a 404 |
