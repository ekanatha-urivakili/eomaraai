# Architecture: one goal across all engines of Eomara AI

| | |
|---|---|
| **Status** | **Phases 1–4 are built and merged on `main`** (PRs #61, #66, #68, #69: Phase 1 hand-off in `handoff.rs`; Phases 2–4 Plans, crash-safe restart recovery, and event triggers in `missions/`, `packages/ui/src/features/Plans.tsx`, and `eomara plan`; real-daemon LLD-04 crash-kill tests in `crates/eomara-daemon/tests/plans_crash_recovery.rs`). [ARCHITECTURE.md](../ARCHITECTURE.md) describes what is built |
| **Reviewed** | 28 December 2026, against version 1.2.0 and the branch `feat/pwa-redesign` (`209e0b8`). The findings are in [section 11](#11-architecture-review) |
| **Scope** | Work that needs more than one engine: Knowledge, agents, code review, teams and Pilot |
| **What is built** | [ARCHITECTURE.md](../ARCHITECTURE.md) describes it. When this document and the code differ, the code is right |
| **Companion documents** | [Team design](MULTI_AGENT_ARCHITECTURE.md), [Knowledge and Pilot](KNOWLEDGE_AND_PILOT.md), [STATUS.md](STATUS.md), [SECURITY.md](../SECURITY.md) |

**Words used here.** A *mission* is one goal with several steps in different engines. A *step* is one node of its plan. A *hand-off* gives the result of one engine to another. The other words are those of [ARCHITECTURE.md 1.2](../ARCHITECTURE.md#12-words-used-here). *Mission* is a word for this document. The name that people see is still open ([Q5](#12-decisions-of-the-owner)).

## Contents

1. [Summary and verdict](#1-summary-and-verdict)
2. [What exists, and what is missing](#2-what-exists-and-what-is-missing)
3. [Decisions](#3-decisions)
4. [High-level design](#4-high-level-design)
5. [Low-level design](#5-low-level-design)
6. [Data, API and modules](#6-data-api-and-modules)
7. [Phases](#7-phases)
8. [Risks](#8-risks)
9. [Security](#9-security)
10. [Tests and measurements](#10-tests-and-measurements)
11. [Architecture review](#11-architecture-review)
12. [Decisions of the owner](#12-decisions-of-the-owner)
13. [The list for G2](#13-the-list-for-g2)

---

## 1. Summary and verdict

### 1.1 Should this be built now?

**Original recommendation, 28 December 2026: build phase 1.** The review advised waiting for evidence of demand before building the later phases. The owner approved phase 1 (Q1), then approved phases 2–4 on 29 December ([Q-14](../requirements/open-questions.md#plans-phases-2-3-and-4)). The reasons for the original recommendation were:

1. **Most of the parts exist.** Agents, teams, Knowledge, code review, tool servers, Pilot and planned tasks work today. `teams/` already has a deterministic scheduler, a plan with dependencies, limits, checks, corrections and a safe pause after a restart.
2. **One agent run already covers much of the example that started this design.** A run can search a collection, use tool servers, work in its own copy, and be planned and checked. Section 1.3 shows it.
3. **There is no sign of demand yet.** On 28 December 2026 the repository had 0 stars, 0 forks and 0 issues (read with `gh repo view`). It was created on 24 December 2026, so this says only that it is new. It is no judgement about the product.
4. **Small local models limit the value.** One local model works at a time. Two local agents that took turns needed 40.3 s in place of 12.1 s ([measured, team design 2.2](MULTI_AGENT_ARCHITECTURE.md#22-what-was-measured-and-tried-for-this-document)). In the tests so far, the 4B model handled small changes, and one or two steps of Pilot ([known limits](STATUS.md#known-limits)).
5. **It is a large part to maintain.** `teams/` is the closest comparison. It has about 7,300 lines of Rust with its tests, without the web app and the command line.

### 1.2 Gates

**G0 is always required.** Phase 1 needs only G0, because the owner left out G2 for it. Phase 2 and later need G0 and at least two of G1 to G4.

| Gate | Signal | What counts as evidence | On 28 December 2026 |
|---|---|---|---|
| **G0: requirements** | Requirements for this feature, confirmed by a person | `requirements/` describes missions, and `python3 scripts/check_requirements.py --gate` passes | **Met for phase 1.** Missions have none |
| **G1: use** | 50 stars, or 5 people outside the project who file real issues | GitHub | Not met |
| **G2: real pain between engines** | A person moves results between engines by hand, again and again | Issues, or [the list](#13-the-list-for-g2) that the owner keeps for two weeks | List started, no entry yet. It counts for phase 2 |
| **G3: capable models** | Regular work with cloud models, or with 32 GB of memory or more | Issues, or the owner’s own use | No record |
| **G4: long work** | Lost work after a restart is a common complaint | Issues | No record |

- **The requirements check compares files, not features.** After the confirmation for phase 1, a branch with missions would pass too. Write requirements for missions before phase 2.
- The app sends no usage data, by design. So G2 to G4 cannot be measured from outside. They need issues or notes of the owner.

### 1.3 What works today without a mission

The example: *search the handbook for the sign-in rules, add the missing endpoint, review the change, and open a pull request.*

| Step | Today | What is left to the person |
|---|---|---|
| Find the rules | A run with `knowledge_id` gets the tool `search_knowledge` | Choose the collection in the form for agents |
| Write the endpoint | The same run, as `engineer`, with `isolated: true` | Answer the questions. After the first passage from a collection, every change and every command asks |
| Check it | `workflow: true` plans before the work and checks once after it | Read the check |
| Open the pull request | A run of `github-engineer` with `parent`, which goes on in the same copy | Approve the commit, the push and the pull request, one by one |

Each part is tested alone. This chain as a whole was **not tried**.

---

## 2. What exists, and what is missing

| Part | Today | Missing |
|---|---|---|
| **Where work begins** | Four tabs: Chat, Projects, Code and Artifacts. The composer in Code opens the form for agents with the role `engineer`. The composer in Artifacts opens a chat. Teams, reviews, Knowledge and Pilot have pages of their own | One place for a goal that needs several of them |
| **Hand-off** | “Continue with an agent” gives an answer, a task or a review to an agent (phase 1). Links fill in the next form: `agentPreset`, `reviewPreset` and `/pilot` in a chat | Results of teams, and more than one result at once |
| **Plan with dependencies** | `cards` and `card_needs`, only for coding in one repository | Steps of different kinds |
| **Scheduler** | `teams/rules.rs`: `next`, `may_start` and `circles`. They have no database, no clock, and nothing that only a team has | A second user of these functions |
| **Permissions** | Two places decide: `act` in `agents.rs` for all runs, also those of teams and the tools of tool servers, and `pilot/rules.rs` for Pilot | Rules for what may go from one step to the next |
| **After a restart** | Runs are halted. Running teams pause, and nothing is lost. Teams that were planning fail. Reviews fail | Going on with single runs |
| **Checking** | One check with `workflow`. In teams, tests and a second agent, with up to 2 corrections | The same for steps outside a team |
| **Start without a person** | `schedules.rs`: days and a time, while the engine runs. No cron expressions | Start after an event |
| **Projects** | A project can name a folder and a repository (`schema_20.sql`). Runs do not read that | Folder and instructions of a project as the frame of a mission |

### 2.1 Ways to close the gap

| Way | Good | Bad | Verdict |
|---|---|---|---|
| **A. Hand-off by a button.** The person sends a result on to another engine | Small. No planner, no scheduler. Uses all rules that exist | The person starts each step | **Phase 1** |
| **B. More kinds of cards in a team** | Reuses the board | A team needs a repository, and only one team can be open for each. Its table checks fix the kinds and states. A mission without a repository does not fit | No |
| **C. Missions with tables of their own**, which reuse the functions of teams | Fits steps without a repository | A second board to maintain | **Phase 2**, after the gates |
| **D. An agent outside the engine**, over MCP, such as [examples/langgraph](../examples/langgraph/README.md) | Exists for search in a collection. No new code in the engine | `eomara mcp-serve` offers reading, search and review. It cannot start runs | For experiments |

---

## 3. Decisions

| # | Decision | Why |
|---|---|---|
| D1 | **Rust decides, models propose.** A model can write a plan. Rules in Rust check it, order it, limit it and start its steps | The same as D1 of the [team design](MULTI_AGENT_ARCHITECTURE.md#4-decisions) |
| D2 | **A step is a normal run or review.** There is no second kind of agent | Approval, undo, sandbox, marks and audit exist and are tested |
| D3 | **The mission never takes the turn or the lane.** The engines do that themselves | Both permits exist once. If a mission held the turn and started a local run, that run would wait for the turn for ever |
| D4 | **Every action is approved where it happens**, in `act`. The mission decides only whether a step may *start* | A second gate for actions would ask twice, or differ from the first |
| D5 | **A result carries two marks:** text from outside (`tainted`), and where it came from (`sources`) | The first protects actions. The second keeps the text of a locked folder away from a cloud model |
| D6 | **Pilot is not a step.** A mission can end with a link that opens Pilot | Pilot takes requests only at this computer. It trusts the words of its request as words of the owner. See [section 9](#9-security) |
| D7 | **Tool servers are not a step.** An agent uses them inside its run | Rules, questions of servers and model requests are bound to a run (`RunContext`) |
| D8 | **After a restart nothing goes on by itself**, not even steps that only read | [SECURITY.md](../SECURITY.md) promises this for teams |
| D9 | **Clients ask with `since=MARK`.** There is no new stream | Teams were planned with a stream, and [asking was built](MULTI_AGENT_ARCHITECTURE.md#what-was-built-differently). Agent runs have no stream either |
| D10 | **The person chooses the engine.** A guess by a model is an experiment, and never starts anything | The team feature dropped its hint “This looks like several tasks”, because a guess from the words was wrong too often |
| D11 | **A plan is accepted once. That accepts the plan, and no action in it** | One approval covers one exact action |

The rules in [AGENTS.md](../AGENTS.md) stay in force. For this design these matter most: no lock on the database across an `.await`, a new migration for each change of the schema, `404` for rows of others, no `num_ctx`, nothing cut silently, and paths through `tools::real`.

---

## 4. High-level design

### HLD-01: Parts

New parts have a dashed border. The addresses that exist today stay as they are.

```mermaid
flowchart TB
  subgraph Clients
    WEB["Web app, PWA, desktop"]
    VS["VS Code"]
    CLI["Command line and terminal app"]
  end

  subgraph Engine["eomarad"]
    GUARD["Request guard<br/>server.rs, auth.rs"]
    CLOCK["Clock<br/>schedules.rs"]

    subgraph Mission["missions/ (new)"]
      PLAN["Plan<br/>check and limits"]
      DRIVE["Drive<br/>starts steps, records results"]
      HAND["Hand-off<br/>marks, locks, size"]
    end

    RULES["teams/rules.rs<br/>next, may_start, circles"]

    subgraph Engines["Engines (exist)"]
      KNOW["knowledge.rs<br/>passages"]
      AGENT["agents.rs<br/>runs, approvals, tool servers"]
      REV["review.rs"]
      TEAM["teams/"]
    end
    PILOT["pilot/"]
    LLM["llm.rs<br/>turn and lane"]
  end

  DB[("SQLite")]
  OL["Ollama"]
  CLOUD["Claude, OpenAI, Gemini"]

  WEB & VS & CLI -->|"HTTP"| GUARD
  GUARD --> PLAN
  GUARD -->|"approvals, as today"| AGENT
  CLOCK -.->|"phase 4"| DRIVE
  PLAN --> DRIVE
  DRIVE --> RULES
  DRIVE --> HAND
  HAND --> KNOW & AGENT & REV
  DRIVE -.->|"offers, does not start"| TEAM & PILOT
  AGENT & REV & TEAM & PILOT --> LLM
  LLM --> OL & CLOUD
  PLAN & DRIVE --> DB

  classDef new stroke-dasharray: 5 5
  class PLAN,DRIVE,HAND new
```

### HLD-02: A mission from start to end (phase 2)

```mermaid
sequenceDiagram
  autonumber
  actor U as Person
  participant C as Client
  participant M as missions/
  participant E as Engine of the step
  participant D as SQLite

  U->>C: Goal, folder, collection, model, limit
  C->>M: POST /api/missions
  M->>M: Check the steps, or let a model propose them
  M->>D: Store the mission, state ready
  M-->>C: 201 with the plan
  U->>C: Look at the plan, change it, press Start
  C->>M: POST /api/missions/{id}/start with rev
  loop While a step can start and the limits allow it
    M->>M: Choose the next step with rules in Rust
    M->>M: Check marks, locks and size of the hand-off
    M->>E: Start the step
    opt The step wants to act
      E-->>C: Shown in Needs you, with the exact action
      U->>E: Yes or no, at the address of the run
    end
    E-->>M: Result, tokens, marks
    M->>D: Store the result of the step
  end
  M->>D: State finished, with the record of the engine
  C->>M: GET /api/missions/{id} with since=MARK
  M-->>C: What was done, and the changes to take
  U->>C: Take the changes
```

### HLD-03: States

The states have the names of teams, so clients can reuse what they have.

```mermaid
stateDiagram-v2
  [*] --> planning: a model writes the steps
  [*] --> ready: the person wrote the steps
  planning --> ready: the plan is valid
  planning --> failed: no valid plan, or a restart
  failed --> planning: again
  ready --> running: the person starts it
  ready --> stopped: the person stops it
  running --> paused: the person, a limit, a step that needs the person, or a restart
  paused --> running: the person goes on
  running --> finished: every step is done or left out
  running --> stopped: the person stops it
  paused --> stopped: the person stops it
  finished --> [*]
  stopped --> [*]
```

- A question of one step does not pause the mission. Other steps can go on.
- A simple question never becomes a mission. It stays a chat.

---

## 5. Low-level design

### LLD-01: Choosing the engine

Phase 1 has no router. A command such as `/pilot` works as today, and buttons offer the next engine. The router below is an **experiment** for the time after the hand-off is in use (Q3). It is built only if the measurement in [section 10](#10-tests-and-measurements) supports it.

```mermaid
sequenceDiagram
  autonumber
  actor U as Person
  participant C as Client
  participant R as route.rs
  participant D as SQLite
  participant L as llm.rs

  U->>C: Writes a goal and presses Suggest
  C->>R: POST /api/route with the words
  R->>D: Read what is switched on for this person
  alt The words begin with a command
    R-->>C: The engine of the command, without a model
  else No command
    R->>L: One answer in a fixed form, through the lane
    L-->>R: One name of the list, or unsure
    R->>R: Refuse names that are unknown or switched off
    R-->>C: A suggestion, or none
  end
  C-->>U: Shows the suggestion as a button
  U->>C: Presses it, or goes on with the chat
```

- **No number for confidence.** A model that rates itself gives a number that nobody has checked. The model can say `unsure`, and a set of labelled examples says how good it is.
- **It costs more than its own answer.** A local model reads another prompt, so the next answer of the chat may have to read its prompt again. How long that takes for a router was not measured.
- It runs only when the person asks for it, never for each message.
- It can suggest Pilot only as a link, with the words of the person and nothing else.

### LLD-02: Hand-off

This is the core of phase 1, and every later phase uses it.

```mermaid
sequenceDiagram
  autonumber
  actor U as Person
  participant C as Client
  participant H as hand-off
  participant D as SQLite
  participant G as guard.rs
  participant A as agents.rs

  U->>C: Presses Continue with an agent below a result
  C-->>U: The form, with a card for the result and an empty goal
  U->>C: Writes the goal, chooses folder, model and mode
  C->>A: POST /api/agent/runs with goal and from (kind, id)
  A->>H: Load the result
  H->>D: Read it for this person, else 404
  H->>D: Read the locks of its sources now
  alt A source is locked and the model is in a cloud
    H-->>C: 403 cloud_locked, with the name of the source
  else Allowed
    H->>H: Take known secrets out for a cloud model
    H->>H: Shorten to the room of the model, and note it
    H->>G: wrap_untrusted
    G-->>H: Marked text
    H-->>A: Marked text, and tainted
    A->>D: Store the run, tainted from the start
    A-->>C: 202
  end
```

**Rules**

| Rule | Reason |
|---|---|
| The client sends the *id* of a result, never its text | The engine then knows where it came from, and can set the marks. The field `files` of a run takes text from the client. It is fenced, but the run does not become tainted |
| The goal is always written by the person | Text of a model must not become an order |
| A hand-off taints the run that gets it | Its text comes from a model, documents or a diff. Every change and command then asks |
| `sources` lists the folders and collections that the text came from. Locks are read live, and a source that is gone counts as locked | A summary of a locked folder is still content of that folder. `check_cloud` looks only at the folder of the new run |
| A result of Pilot cannot be handed on | `launch_for` refuses it today, because the screen has its own lock for cloud models |
| Size: at most a quarter of the context of the model, and never more than 16,000 characters. Several results share it | The local models here often have a context of 4,096 tokens, and 16,000 characters would fill it. A fixed small number would cut an answer that a larger model can read |
| A shortened result says so, to the model and to the person | `guard::clip` marks it in the text. The run also stores it, so that the page can show it |

**Phase 2 adds steps that follow each other in one repository.** They work in one copy, made by `work::separate`. Before each step that writes, the engine keeps the state of the copy as a git tree, as `teams/join.rs` does. A correction or a new try starts from there.

| Kind of step | Started by | What has to change first |
|---|---|---|
| `passages` | `knowledge::open` and `knowledge::search`. No chat model is needed | Nothing |
| `agent` | `agents::launch_for` | `Managed` gives a run its copy, its marks and more text. Today only a team can fill it |
| `review` | `review::start` | It is an HTTP handler, and reads the changes of the folder. It needs a function that takes two states of a copy |

- A pull request is an `agent` step with the role `github-engineer`. The commit, the push and the pull request each wait for the person.
- A **team** is not a step. It starts from the folder and not from a copy, takes the only place for its repository, and ends when the person takes its result. A mission can offer to start one.
- A **chat** is not a step. It belongs to a conversation. The summary at the end is the record of the engine.

### LLD-03: When a step may start

```mermaid
sequenceDiagram
  autonumber
  participant V as drive
  participant D as SQLite
  participant E as Engine of the step
  actor U as Person

  V->>D: Read mission, step, results before it
  V->>D: Read folder, collection and model now
  alt A permission or a lock is against it
    V->>D: Step stuck, with the reason
  else No tokens or no time left
    V->>D: Mission paused, with the reason
  else It may start
    V->>D: Step working
    V->>E: Start, with the marks and what is left of the limit
    opt The engine wants a yes for an action
      E-->>U: The exact action, made by the engine
      alt Yes, with the digest of that action
        U->>E: POST approval
        E->>D: Read the permissions again, then act
      else No, with a reason
        U->>E: POST approval
        E->>E: The agent hears the reason and goes on
      else Nobody answers in time
        E->>D: The run is halted
        V->>D: Step stuck, shown in Needs you
      end
    end
    E-->>V: Result and marks
    V->>D: Store result, tokens and marks
  end
```

- The address for an answer exists: `POST /api/agent/runs/{id}/approvals/{step}` with `approved`, `action_digest` and `text`. A mission needs no second one.
- A run gives the turn back while it waits. That exists too.
- **Time for an answer:** 30 minutes for a run, 24 hours for a run of a team (`agents::patience`). A step of a mission needs the longer time. Otherwise a question at night ends the run before the morning.
- **Limit for tokens:** each step gets a share of what is left before it starts, so that steps side by side cannot spend it twice. The smallest limit of a run is 5,000 tokens. With less left, the mission pauses.

### LLD-04: After a restart

This follows `teams::after_a_restart`. It belongs into `App::build`, after the runs and teams, and not into `serve.rs`. There the tests reach it too.

```mermaid
sequenceDiagram
  autonumber
  participant B as App build
  participant D as SQLite
  actor U as Person
  participant V as drive
  participant W as Copy of the project

  B->>D: Runs that were open become halted (exists)
  B->>D: Missions in planning become failed
  B->>D: Missions in running become paused, reason restart
  loop Each step that was working or waited for an answer
    B->>D: Look for a run or review with this step
    alt It is done
      B->>D: Take over its result, step done
    else It was cut off, or never started
      B->>D: Step stuck, reason restart
    end
  end
  Note over B: No git and no model here. The start stays short.
  U->>V: Looks at the step, then presses Again or Leave out
  opt Again, for a step that writes
    V->>W: Put the copy back to the state before the step
  end
  V->>D: Step todo, mission running
```

- **A waiting question does not survive a restart.** The answer goes through a channel in memory, and `App::build` clears `runs.pending`. So steps that waited for an answer have to be handled too, not only those at work.
- **The run names its step**, with a new column `runs.node_id`, as `runs.card_id` names a task. If the engine stops between starting a run and storing its id, the step still finds it.
- **An action may have happened.** An approved action is stored before it runs, so a step of a run with `approved` and no result may have been carried out. An action that needed no question is stored only after it ran. **A mission needs both stored before**, so that the person can see what was cut off.
- A dirty copy is normal after a crash. Being clean is no test. The kept tree is the state to go back to.
- A command can go on after the engine was killed hard ([tried, team design 2.2](MULTI_AGENT_ARCHITECTURE.md#22-what-was-measured-and-tried-for-this-document)). It can still write into the copy. This is a known limit.

### LLD-05: Local and cloud models

```mermaid
sequenceDiagram
  autonumber
  participant V as drive
  participant R1 as Run of step 1, local
  participant R3 as Run of step 3, cloud
  participant L as llm.rs
  participant O as Ollama
  participant P as Cloud provider

  V->>V: Ready are 1 (local), 2 (local), 3 (cloud)
  par Cloud
    V->>R3: Start
    R3->>P: Answers, without turn or lane
    P-->>R3: Done
  and Local, one step at a time
    V->>R1: Start
    R1->>L: Takes the turn
    loop Each answer
      R1->>L: Takes the lane, then gives it back
      L->>O: One answer. A chat can go in between
    end
    R1->>L: Gives the turn back, also while it waits for the person
    R1-->>V: Done
    V->>V: Starts step 2 only now
  end
```

- The mission starts one local step at a time and never touches a permit itself (D3).
- Cloud steps: 3 at once at first and 6 at most, as in teams. `limits` in `teams/drive.rs` counts the open runs of a person. Missions and teams have to share that count.
- A person can have 4 runs at once beside those of teams (`Runs::take`). A run of a mission must not take one of these places without saying so.
- `review.rs` takes only the lane, not the turn. A review beside a local run makes Ollama read both prompts again and again. In a mission they follow each other.

### LLD-06: Start after an event (phase 4)

```mermaid
sequenceDiagram
  autonumber
  participant S as Clock, every 30 seconds
  participant T as Trigger
  participant D as SQLite
  participant V as drive
  actor U as Person

  S->>T: Look at the sources that are switched on
  T->>D: New since last time? Pause over? Tokens of the day left?
  alt No
    T->>D: Note why it did not start
  else Yes
    T->>D: Keep the mark of this event first
    T->>D: Mission from the plan that the person saved
    T->>V: Start
    V->>V: Steps that only read
    opt A step wants to change something
      V-->>U: Needs you, and a notification
    end
  end
```

| Source | Possible today? | What it needs |
|---|---|---|
| Day and time | Yes, for one agent | A plan in place of one role |
| New commit in a folder | No | Compare the refs with those of last time. The engine puts no hook into a repository |
| New pull request | No | Ask GitHub again and again while the connection is valid. The engine listens only on this computer and at home, so GitHub cannot call it |
| Changed file | No | A new dependency or repeated reading. Changes that the engine made itself must not count, or it starts itself for ever |
| Mail | **Left out** | The mailbox in the app holds only mail that the app itself wrote |

- **The plan is saved and accepted by the person.** No model plans while nobody is there.
- The day is kept before the start, so that a crash cannot repeat a task. `schedules.rs` does that already.
- Text that an event brings, such as the title of a pull request, is untrusted. That mission is tainted from the start.
- **Quiet hours:** they are stored in the engine, but only the web app obeys them. A trigger needs a check in Rust.
- **Notifications:** the app has no push service. A banner appears while a page of the app is open.
- A limit of tokens for a day does not exist yet. There is one for a run and one for a team.

---

## 6. Data, API and modules

### 6.1 Tables

Phase 1 has **no table of its own**. The hand-off is the first step of the run in `run_steps`. `schema_21.sql` adds the column `runs.origin`, because a folder can be taken out of a collection, and a collection can be deleted, after an answer used them.

Phase 2 adds the next migration, `schema_22.sql` or later. Released migrations are never changed.

```mermaid
erDiagram
  users ||--o{ missions : owns
  missions ||--o{ mission_nodes : has
  mission_nodes ||--o{ mission_needs : "waits for"
  missions ||--o{ mission_events : "history of"
  mission_nodes ||--o{ runs : "tried by"
  mission_nodes ||--o{ reviews : "tried by"
  users ||--o{ mission_triggers : "sets (phase 4)"
  mission_triggers ||--o{ missions : starts
```

| Table | Columns | Note |
|---|---|---|
| `missions` | `id`, `user_id`, `name`, `goal`, `state`, `why`, `why_code`, `options`, `rev`, `folder`, `worktree`, `branch`, `base`, `tokens_used`, `tokens_most`, `ends_at`, `created_at`, `updated_at` | Names as in `teams`. `rev` stops two windows from overwriting each other |
| `mission_nodes` | `id`, `mission_id`, `n`, `kind`, `role`, `title`, `detail`, `model`, `effort`, `state`, `why`, `why_code`, `fixes`, `tainted`, `sources`, `output`, `cut`, `start_tree`, `result_tree`, `created_at`, `updated_at` | `kind` is `passages`, `agent` or `review`. Unique by mission and `n` |
| `mission_needs` | `mission_id`, `node_id`, `needs_id` | Two foreign keys over `(mission_id, id)`, as in `card_needs`, so that no step can wait for one of another mission |
| `mission_events` | `id`, `mission_id`, `node_id`, `kind`, `text`, `time` | History for the person. It is not a log to replay |
| `mission_triggers` (phase 4) | `id`, `user_id`, `source`, `options`, `plan`, `last_mark`, `pause_seconds`, `tokens_day`, `enabled`, `last_error` | `plan` is what the person accepted |
| `runs`, `reviews` | New column `node_id` | Lists filter by it, as they do by `card_id` |

**Places that have to know the new tables.** Forgetting one is a bug that no compiler finds:

- `db::copies_in_use` lists the tables with a `worktree`. Without `missions` there, `eomara doctor` calls a copy in use left over, and `eomara team clean --left` offers to delete it.
- `work::remove_all`, `teams::needs_you`, the list in `agents.rs` and `code_overview` in `data.rs` all leave out runs of teams.
- The export of an account, and deleting an account with its copies on the disk.

### 6.2 Addresses

| Address | Phase | Task |
|---|---|---|
| `POST /api/agent/runs` with `from` | 1 | A run that begins with a result. `from` is `{ "kind": "message", "id": "…" }`, or the kind `run` or `review` |
| `POST /api/route` | After 1, experiment | A suggestion. It starts nothing |
| `POST /api/missions`, `GET /api/missions` | 2 | New, and the list |
| `GET /api/missions/{id}?since=MARK` | 2 | The mission with its steps, or `204` when nothing changed |
| `PATCH /api/missions/{id}` with `rev` | 2 | Change the plan before the start |
| `POST /api/missions/{id}/start`, `/pause`, `/stop` | 2 | As for teams. `start` names the `rev` that the person saw |
| `POST /api/missions/{id}/nodes/{n}/again`, `/leave` | 2 | Try a step again, or leave it out |
| `DELETE /api/missions/{id}` | 2 | Only when it is not open. Removes its copy |
| `/api/mission-triggers` | 4 | List, save, switch, delete |

**These addresses stay, and missions use them:** the approvals and `say` of a run, `POST /api/agent/runs/{id}/bring` to take the changes of a copy, `/api/needs-you`, and `/api/code/overview`, where missions become one more kind of session.

### 6.3 Modules

```text
crates/eomara-core/src/
  handoff.rs        phase 1, built: load a result, locks, marks, size
  route.rs          after phase 1, experiment
  missions/         phase 2
    mod.rs          routes, view, state after a restart
    plan.rs         check of a plan: kinds, roles, circles, at most 12 steps
    drive.rs        start steps, take results, limits
  teams/rules.rs    used by both. It moves to a shared place when missions need it
  schedules.rs      phase 4: more sources
```

There is no `policy.rs` (D4), no second scheduler, and no adapter for Pilot or tool servers (D6, D7).

---

## 7. Phases

Phases 2–4 shipped through PR #66 under the confirmed Plans requirements (US-12–US-19). The owner approved implementation before the adoption signals in section 1.2 were met. The comparison in section 10 still applies when evaluating the feature in use.

Sizes are S, M and L, as in the team design. They compare the phases with each other and are no promise of days.

### Phase 0: product first (S)

| Step | State on 28 December 2026 |
|---|---|
| A README with one or two main uses and a short video | Videos and GIFs exist for each app. The README still presents chat, agents, review and studio with equal weight |
| The first start on a clean Mac and a clean Windows computer, by a person | Not recorded. GitHub tries the installers without a person |
| Show it to people outside, and collect what they say | Not recorded. No issues yet |
| Watch for two weeks where the owner moves results by hand | Started on 28 December 2026, in [section 13](#13-the-list-for-g2). It counts for phase 2 |

Phase 1 does not wait for this phase. Phase 2 does.

### Phase 1: hand-off (S to M), built

1. A field for a collection in the form for agents in the web app. The engine takes `knowledge_id` already.
2. `handoff.rs`, and `from` in `POST /api/agent/runs`.
3. “Continue with an agent” below an answer, a finished run and a review. In the web app. The command line has `eomara ask --from-task` and `--from-review`. VS Code does not have it: its chats are not stored, so the engine cannot load an answer by its id, and a text from the client would have no known origin.

The router is not part of this phase (Q3).

**State:** the tests of section 10 for phase 1 pass. The example of 1.3 was not tried as a whole. **To go back:** remove the button. The data stays readable.

### Phase 2: missions (L)

1. Move the shared rules and limits out of `teams/`, with the tests of teams unchanged.
2. Tables, plan written by the person, `passages` and `agent` steps, one copy, limits, pause and state after a restart.
3. `review` steps, and up to 2 corrections, as in teams.
4. A page in Code, made from the parts of the board. The command line after that.
5. A plan by a model. Last, because a written plan already shows whether missions help.

**Done when** the comparison in section 10 shows a gain over one run with `workflow`. If it does not, stop here.

### Phase 3: going on after a restart (M)

The safe pause is in phase 2, because nothing may ship without it. This phase adds “Again” from a kept tree and the record of actions that were cut off.

**Done when** a test ends the engine at each point of LLD-04, and no action happens twice.

### Phase 4: start after an event (M)

Commits and pull requests first. Changed files only if somebody needs them.

**Done when** made-up events and a made-up clock show that no mission can start itself again and again.

Each phase also updates `ARCHITECTURE.md`, `SECURITY.md`, `docs/STATUS.md` and the guide in the app.

---

## 8. Risks

| Risk | Weight | What limits it |
|---|---|---|
| A small model makes a poor plan | High | Plans by hand first. At most 12 steps. `circles` refuses loops. Two tries, then the person writes the plan |
| Text of a locked folder reaches a cloud model through a result | High | `sources` and live locks (LLD-02) |
| An order hidden in a document reaches an agent through a result | High | Marks, no goal from a model, and every change asks |
| An action happens twice after a crash | High | Nothing goes on by itself (D8), and the person sees what was cut off |
| Too many questions | High | This is the price of the marks. A mission that reads a collection first asks for every change and command after that. The plan does not take these questions away (D11). Measure it in phase 1 |
| A mission waits for ever at the local model | High | D3, and a test with a local model for each kind of step |
| The work is more than one person can maintain | High | The gates, the shared rules, and the stop after phase 2 |
| Teams break when their rules are shared | Medium | Their tests stay as they are |
| Copies fill the disk | Medium | One copy for each mission. `eomara doctor` knows them |
| People do not see the difference between an agent, a team and a mission | Medium | Phase 1 adds no new word. Phase 2 needs a name and one sentence that explains it (Q5) |

---

## 9. Security

A mission can do nothing that a single run cannot do. [SECURITY.md](../SECURITY.md) has the boundaries of today. This table has what a mission adds, by the [OWASP list for agents](https://genai.owasp.org/2025-12-09/owasp-top-10-for-agentic-applications-the-benchmark-for-agentic-security-in-the-age-of-autonomous-ai/) that `SECURITY.md` uses.

| Threat | Rule in Rust |
|---|---|
| ASI01, a result gives orders to the next step | `wrap_untrusted`, and the next step is tainted from the start. The goal comes from the plan that the person accepted |
| ASI02, a step uses tools that it does not need | The role of the step decides its tools. Turbo is not offered, as for teams |
| ASI03, a permission is taken back while a mission waits | Folder, collection, model and tool rules are read again before each start and each action |
| ASI03, a request names a step or a copy of its own | `node_id` and the copy come only from the engine, through an argument that no request can fill |
| ASI05, a command runs because the plan was accepted | Accepting a plan allows no action |
| ASI06, a result stays as knowledge for later | A result is no memory and no note. It belongs to its mission and goes with it |
| ASI07, steps pass on text from outside | **This changes a rule.** In a team, the answer of a task that read text from outside is not given to the next task. A hand-off does that, marked, to a run that then asks for everything. The owner allowed it on 28 December 2026 for a hand-off that a person starts (Q2). `SECURITY.md` changes in the pull request that builds it, because until then the old rule is true |
| ASI08, steps start more steps | A step cannot add steps or start a mission. At most 12 steps, 2 corrections, one limit for tokens and one for time |
| ASI09, the person trusts a summary | The record comes from the engine. Text of a model is labelled |
| ASI10, it goes on after Stop | Stop ends all runs and reviews of the mission |
| Reading of other accounts | Every query filters by `user_id`, also for the source of a hand-off. Otherwise `404` |

**Why Pilot is not a step.** Three rules of Pilot would break:

1. It takes requests only at this computer (`Here`). A mission can be started from a phone.
2. A website opens without a question when the *request* names its address (`rules::site`). If a model wrote the request, a hidden order in a document could name an address, and nobody would be asked.
3. What it saw has its own lock for cloud models. A result would carry it past that lock.

A link that opens Pilot carries only words that the person wrote.

**Privacy and law.** A mission keeps its data on this computer and adds no service. Country rules, labels for AI output and accessibility belong to its requirements (G0). They were not checked for this document.

---

## 10. Tests and measurements

| Phase | Test |
|---|---|
| 1 | A result of another account is a `404`. A locked folder, a locked collection and a deleted source stop a cloud model. A lock that is set after the result was made counts too |
| 1 | A run with a hand-off is tainted before its first answer, and an edit asks in every mode |
| 1 | Marks for the end of untrusted text inside a result cannot close the block. A long result is shortened, and both sides are told |
| 2 | Hundreds of made-up plans: no loop, no start before its time, never two local steps |
| 2 | A mission with only local steps ends. This finds a wait for the turn |
| 2 | `copies_in_use` names the copy of a mission. The lists leave out its runs |
| 2 | In the browser, on a phone and a desktop: plan, start, question, no with a reason, take the changes |
| 3 | The engine ends at each point of LLD-04 and starts on the same database. No action happens twice |
| 4 | The same event twice, a change made by the engine itself, a clock that jumps, no tokens left for the day |

The local suite covers GitHub pull request polling against a fake GitHub server, backwards clock jumps for schedules, recovery from persisted states before and after child launch (`crates/eomara-core/tests/api/missions.rs`), and hard-killing and restarting a real `eomarad` daemon at the LLD-04 interruption points—planning, waiting for approval, and mid-write with a dirty copy (`crates/eomara-daemon/tests/plans_crash_recovery.rs`).

API tests use fake model servers, and a prompt is also tried with a real Ollama model. Requirement ids are added here when G0 is met.

**To be measured, because no number exists:**

| Question | How | Decides |
|---|---|---|
| Does a suggestion help? | At least 100 labelled goals, with `qwen3.5:4b` and `gemma4:12b`, against “always chat”. The owner sets the goal *before* the first run | The router |
| What does a suggestion cost? | Time of the next answer in the chat, with and without it | The router |
| How many questions does a hand-off cause? | Count them for ten real tasks | Phase 2 |
| Is a mission better than one run with `workflow`? | The same ten tasks, both ways: right or wrong, time, tokens, questions | Whether phase 2 goes on |

---

## 11. Architecture review

Done on 28 December 2026 by reading the code. No engine was started for it, and no design was tried. The column *Now* says what changed in this document.

**High** means that the design would have failed or broken a boundary. **Medium** means wrong or missing. **Low** means unclear.

| # | Kind | Weight | Finding in the earlier text | Now |
|---|---|---|---|---|
| R1 | Concurrency | High | The scheduler took the turn and then started a local run. The run takes the same single turn itself, so both would wait for ever | D3, LLD-05 |
| R2 | Security | High | Only `tainted` went along with a result. A result from a locked folder or collection could reach a cloud model | D5, LLD-02 |
| R3 | Security | High | Pilot was a step. That breaks its rules for place, words and screen | D6, section 9 |
| R4 | Security | High | A step that read a collection was drawn with `taint=false`. `search_knowledge` taints a run | LLD-02, 1.3 |
| R5 | Reliability | High | Missions that waited for a person were left out of the recovery. Their question is lost with a restart | LLD-04 |
| R6 | Security | High | Some missions went on by themselves after a restart. `SECURITY.md` promises the opposite for teams | D8 |
| R7 | Process | High | The requirements gate was not named, and it passed at that time for another feature | G0 |
| R8 | Product | High | The router was phase 1. The team feature had dropped a similar guess, because it was wrong too often | D10, LLD-01 |
| R9 | Security | Medium | One plan approval was meant to replace later questions | D11, section 8 |
| R10 | Security | Medium | Teams do not pass on an answer with text from outside. The design did, without saying that it changes a rule | Section 9, Q2 |
| R11 | Design | Medium | A new scheduler, a new check for circles and a new policy gate, although the engine has them | 2.1, D4, 6.3 |
| R12 | Design | Medium | Tool servers were a step without a run. Their rules and questions are bound to a run | D7 |
| R13 | Data | Medium | `on_fail` edges led back to an earlier step in a plan that must have no circles | Corrections are a counter of the step |
| R14 | Data | Medium | `worktree_ref` was unknown to `copies_in_use`, so a copy in use would be called left over | 6.1 |
| R15 | Data | Medium | `mission_edges` had no key to keep missions apart. `child_ref_id` could lose a run in a crash | `mission_needs`, `node_id` |
| R16 | Reliability | Medium | The recovery wanted a clean copy. After a crash a copy is usually dirty | Kept trees, LLD-04 |
| R17 | API | Medium | A second address for approvals, with other fields, and a stream with replay that no agent or team has | D9, 6.2 |
| R18 | Performance | Medium | 16 KiB for each result, about as much as the whole context of a local model with 4,096 tokens | LLD-02 |
| R19 | Facts | Medium | Mail as a trigger, push notifications, and quiet hours in the engine. None of these exists | LLD-06 |
| R20 | Facts | Medium | “Interrupted planning teams fail” left out that running teams pause and lose nothing. “A single check” in teams is up to 2 corrections. Hand-off was called only manual | Section 2 |
| R21 | Facts | Medium | A review of a copy and an agent-ready function for it do not exist. `review::start` reads the folder | LLD-02 |
| R22 | Planning | Medium | Phase 0 closed phase 1, and 1.2 closed only phase 2. Weeks were given without a basis. The safe pause came one phase after the feature that needs it | 1.2, section 7 |
| R23 | Planning | Medium | Three of the four gates could not be observed, because the app sends no usage data | 1.2 |
| R24 | Product | Low | No stars after four days was read as a verdict about the product | 1.1 |
| R25 | Currency | Low | The four tabs, the Code and Artifacts pages, links from projects to folders, and `schema_20.sql` were missing | Sections 2 and 6 |
| R26 | Style | Low | Facts of other documents were repeated here and could drift | Links |

---

## 12. Decisions of the owner

On 28 December 2026 the owner accepted the recommendations. This is no confirmation of requirements. The requirements of phase 1 are in [requirements/](../requirements/06-prd.md), from BR-7 and US-8 on. A person confirmed them on 28 December 2026.

| # | Question | Decision |
|---|---|---|
| Q1 | Does phase 1 come before more people use the app, only because the owner needs it? | **Yes, now.** First the answer was to wait for the list in section 13. The owner changed it on the same day |
| Q2 | May a result with text from outside go to another agent, marked, when that agent then asks for every change? | **Yes, for hand-offs and multi-step Plans** (decided 29 December 2026; `SECURITY.md` updated). The rule for teams stays as it is |
| Q3 | Is the router measured at all? | **Later**, after the hand-off is used |
| Q4 | Is a mission worth its own page, or is a team with better hand-off enough? | **Later**, with the numbers of section 10 |
| Q5 | What do people call it? The [rules for the design](MULTI_AGENT_ARCHITECTURE.md#101-rules-for-the-design) forbid words such as orchestrator and worktree | **Plan** (decided 29 December 2026) |

---

## 13. The list for G2

**From 28 December 2026 to 10 January 2027.** Add a line each time you copy the result of one engine into another by hand, also after the hand-off is built. This repository is public: write the kind of work, and no names, no content and no paths.

| Date | From | To | What was moved | What it cost, such as minutes or a mistake |
|---|---|---|---|---|
| | | | | |

*From* and *To* are one of: chat, Knowledge, agent, review, team, Pilot.

**On 11 January 2027:**

| The list shows | Then |
|---|---|
| 5 moves or more, on at least 3 days | G2 is met, which is one of the two signals that phase 2 needs |
| Fewer | Phase 2 stays deferred |
| Nothing, because the app was hardly used | The list says nothing. Go on for two more weeks |

The numbers 5 and 3 are a proposal and were not measured. Change them before the list ends, not after it.
