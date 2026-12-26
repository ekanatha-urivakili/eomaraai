# Architecture: a team of agents in Eomara AI

**Status:** proposed. This is the product and runtime design. The [Gemini implementation companion](../GEMINI_MULTI_AGENT_ARCHITECTURE.md) uses the same board, scheduler, API and approval rules.
**Scope:** a Teams module in `crates/eomara-core`, additive migrations, and one daemon-backed experience for web, PWA, desktop, CLI, TUI and VS Code.
**Goal:** give one goal, get a plan with several tasks, let agents work on them side by side like a small Scrum or Kanban team, and take the result into your folder when you are happy with it. You can also review an existing agent run, team result or selected Git changes without starting implementation work.

| Section | For whom |
|---|---|
| [1 Summary](#1-summary) | Everyone |
| [2 What exists, and what was tried](#2-what-exists-and-what-was-tried) | Everyone |
| [3 Requirements](#3-requirements) and [4 Decisions](#4-decisions) | Owner, architect |
| [5 High-level design](#5-high-level-design) and [6 Low-level design](#6-low-level-design) | Engineer |
| [7 Data](#7-data), [8 API](#8-api), [9 Security](#9-security) | Engineer, reviewer |
| [10 What people see](#10-what-people-see) | Designer, engineer |
| [11 Side effects](#11-side-effects-on-the-existing-system), [12 Tests](#12-tests), [13 Plan](#13-implementation-plan) | Engineer |
| [14 Risks and open questions](#14-risks-and-open-questions), [15 Architecture review](#15-architecture-review) | Owner, delivery team |

## 1. Summary

You write what you want. An agent looks at the folder and proposes a **board** of small tasks. You change what you like and press **Start**. The engine gives each task to an agent with a fitting role, in a git copy of its own. It checks every result, puts the good ones together in one **team copy**, and shows you the whole. Your folder stays as it was until you press **Take into my folder**.

### A Scrum team, translated

| In a company | Here | Made by |
|---|---|---|
| Product Owner | **You.** You set the goal, change the plan and accept the result | Person |
| Sprint planning | The proposed plan. Nothing starts before you agree | Role `architect`, checked by the engine |
| Backlog and Kanban board | The board: To do, Working, Needs you, Done. Tasks for another day are under **Later** | Engine |
| Team members | The existing roles, such as `engineer`, `test-writer`, `doc-writer` | Models |
| Work in progress limit | How many tasks run at once. Chosen by the engine from the model and the computer | Engine |
| Scrum Master | **Plain Rust code, not a model.** It hands out tasks, watches limits and names what is stuck | Engine |
| Definition of done | A few points for each task, the test command of the project, and a second agent that reads the change | Engine, role `code-reviewer` |
| Daily stand-up | "Where things stand": one paragraph from the database, without a model | Engine |
| Sprint, or Kanban | Your choice: new tasks **start right away** (Kanban), or **wait for the next round** (Scrum). A round can have a limit in time or tokens | You |
| Sprint review | One page with all changes, checks and notes, and the button to take them | You |
| Talking to each other | You write to an agent while it works. Agents leave each other short notes through the engine | You, engine |

These words help to understand the design. **The app itself does not use them.** A person who never heard of Scrum has to be able to use it, so the screens say "plan", "task", "needs you" and "done".

### Three things to know first

1. **On one local model, a team is not faster. It is more orderly.** This Mac runs one local model at a time. A measurement showed that two agents that take turns need more than three times as long as two that work one after the other (section 2.2). So with a local model, the team works on one task at a time. You still gain the plan, the clean copies, the checks, and a queue that goes on without you.
2. **With a cloud model, tasks really run side by side**, three at first. Each agent reads the project for itself, so a team uses more tokens than one agent. A limit is part of the design from the start.
3. **Many tasks are better with one agent.** When the plan has one task, or each task waits for the one before, the app says so and offers to run it as a normal task.

### Review a team’s execution

The report can include a **Session activity** pass. The engine supplies bounded, redacted audit records for the selected session and reports queue time, approvals, cancellations, retries, blocked dependencies and review coverage. This lets the owner inspect workflow handoffs and recurring delays alongside the code findings. Activity review reads only events the owner can already access. It cites event IDs and timestamps instead of source lines. The owner decides what belongs in the next round.

## 2. What exists, and what was tried

### 2.1 Parts that the team builds on

Much of what a team needs is there. The new part is the board and the code that moves cards on it.

| Part | Where | Use in a team |
|---|---|---|
| Runs of agents with 13 roles, steps, and up to 4 at once | `agents.rs` (`launch`, `drive`, `steps`), `data/roles.json` | A card is done by a normal run |
| Approvals bound to a digest of the exact action | `agents.rs` (`ask_person`, `approve`) | Used as they are |
| Modes `ask`, `edits`, `plan`, `auto`, `turbo` | `agents.rs` (`act`) | A team has one mode for all its cards |
| A git worktree for one run, beside the data folder | `work.rs` (`separate`, `bring`, `discard`) | One for each card, and one for the team |
| Going on from an earlier run in the same copy | `agents.rs` (`before`, `parent_id`) | Corrections, and going on after a restart |
| Helpers that only read, up to 3 at once | `agents.rs` (`ask_agents`, `help`) | Planning and checking |
| Plan, work, check inside one run | `agents.rs` (`first_plan`, `check_work`) | The check of a card |
| One lane for local models | `llm.rs` (`take_lane`) | Stays, and gets a companion (LLD-8) |
| Outline of a project | `symbols.rs` (`repo_map`) | Input for the plan |
| Marks for text from outside | `guard.rs` (`wrap_untrusted`), `runs.tainted` | Notes from one card to the next |
| Folder permission, read again before each call, with an end | `tools.rs` (`folder`, `again`), `access.rs` | Same rule for every card |

What is missing today: tasks do not know each other, nothing orders them, each result has to be taken over by hand, two results that touch the same file cannot be joined, tokens of agents are not counted, and a restart ends everything without a way to go on together.

### 2.2 What was measured and tried for this document

All of it was tried in throwaway folders on this Mac (16 GB, 10 cores), on 25 December 2026. No data of the app was touched. The times are of one computer, so phase 0 repeats what decides something on the other systems.

**Two local agents that take turns.** `qwen3.5:4b` in Ollama, context 4096, two conversations with about 2,500 tokens each, four turns each, answers of at most 40 tokens. Twice, with the same result:

| Order | Total | Of that, reading the prompt |
|---|---|---|
| One after the other (AAAABBBB) | 12.1 s and 12.1 s | 10.1 s and 10.2 s |
| Taking turns (ABABABAB) | 40.3 s and 39.5 s | 38.2 s and 37.7 s |

The reason: Ollama keeps the last prompt ready. When the same agent goes on, only the new words are read (0.4 s for a turn). When another one comes between, everything is read again (about 5 s). Real agents write longer answers, so the factor will be smaller there, but the loss for each change stays. **The engine takes the lane for each single turn today, so several local tasks have this loss already now** (section 11.2).

**Joining copies without commits.** With git 2.54, in the environment that `tools::git` uses:

| Case | Result |
|---|---|
| Two copies change different lines of one file, both are taken into a third copy with `git apply --3way --index` | Works |
| A later copy starts from the state of the third one (`git write-tree`, then `git read-tree -u --reset`) | Works. Its own diff starts empty |
| Two copies change the same line | Marked as a conflict (`UU`). `git read-tree -u --reset` to the state before restores everything |
| **`git apply --3way --check` for that same conflict** | **Says that all is well.** The check cannot be used. The engine has to apply, look for unmerged files, and roll back |
| Unsaved and new files of the main folder as the start, through a separate index file | Works. The folder and its index stay the same |
| Six `git worktree add` at the same moment | All six are made |
| Number of commits before and after all this | The same |
| 3,000 ignored files, such as `node_modules`, copied with `cp -c -R` on APFS | 0.4 s |

**Changing between two local models.** `qwen3.5:4b` and `qwen3.5:9b`, which do not fit into 16 GB together, so one is unloaded before the other is loaded. Five changes, with the files already read once:

| To | Time for a change |
|---|---|
| `qwen3.5:4b` | 2.6 to 3.6 s |
| `qwen3.5:9b` | 5.6 and 6.5 s |

That is little next to a task of several minutes. Grouping tasks by model (LLD-2) is worth it only because it costs nothing.

**Ports in the sandbox.** A command without network cannot open a port at all, not even on this computer (`Operation not permitted`). So on a Mac, only commands that asked for the network can fight over one (LLD-15).

**Keeping the states of a team.** A tree that no copy has in its index any more is **deleted by `git gc`** (tried with `--prune=now`; git waits two weeks by itself). A team can live longer than that. With a private name for each state, `refs/eomara/…`, it stays. Such a name shows up in no list of branches and no history, and `git push --all` does not send it.

**A crash.** A program that the engine started goes on when the engine is killed hard. Tried with a parent that got `SIGKILL`. So a test can still hold its port after a restart (LLD-15).

**Secrets that were committed.** `git worktree add` puts every committed file into the copy, also a committed `.env`. When such a file is simply removed there, the patch deletes it from the project too (tried with `id_rsa`, which `work::NOT` does not name). With `git update-index --skip-worktree` it does not.

**A branch with one commit for each task, made only from kept states** (`git commit-tree`, one after the other): works. The folder and its branch stay as they are, and each commit holds just the change of its task.

### 2.3 What other tools do, and what follows from it

| Source | What it shows | Taken over here |
|---|---|---|
| [Claude Code: agents](https://code.claude.com/docs/en/agents) | Several ways side by side: helpers, a view of all sessions, teams, workflows. More sessions use more tokens | One way only. A person should not have to choose between five |
| [Claude Code: agent teams](https://code.claude.com/docs/en/agent-teams) | A lead with a shared task list, tasks that wait for others, messages between agents. They suggest 3 to 5 members. Known limits: state of tasks lags behind, members stop after errors, no separate copies, so files must be divided by hand | Task list and dependencies yes. The engine persists assignments and reconciles interrupted operations. Each writer gets a copy |
| [Claude Code: worktrees](https://code.claude.com/docs/en/worktrees) | A copy for each session, a list of ignored files to bring along, clean-up at the end. Joining is left to the person | Copies and prepared files yes. The engine does the joining |
| [dev.to: ten instances in parallel](https://dev.to/bredmond1019/multi-agent-orchestration-running-10-claude-instances-in-parallel-part-3-29da) | A planner that writes no code, a queue in Redis, a lock for each file, tests before joining, limits for processor and memory. The author reports about $70 a day | Planner, checks and limits yes. Redis no: SQLite and one process are enough. Copies in place of locks |
| [YouTube, ExamPro: Run Multiple AI Agents in Parallel with Claude Code](https://www.youtube.com/watch?v=47NuftQkCLE), read as a transcript from the owner | Five research agents started at once by a coordinator. Most of the 25 minutes go into **not seeing what they do**: no output, no idea whether one is stuck, no way to steer. Then the result file is empty, because an answer had another form than expected, and nobody was told | Live view of each task, a warning when one is quiet, a log to follow (LLD-19). An answer in the wrong form is kept and shown, never lost (LLD-20). Findings name their place and quote it |
| [Reddit: 5 to 6 agents in parallel](https://www.reddit.com/r/ClaudeCode/comments/1ru3i4q/how_i_run_56_claude_code_agents_in_parallel/), read as a text from the owner | A clear area for each agent, a rule not to repair errors in files of others, no shared test browser, a record of every action, worktrees for risky work. Comments: name what belongs to others, tell when two change the same file but do not stop them, give each copy its own port, beware of locks that stay after a crash | Areas and forbidden areas in each task (LLD-3), a hint in place of a stop (LLD-3), locks that die with the engine (LLD-15), tests before the first task, so that old errors are known (LLD-2) |
| YouTube, Simplilearn: How to use multiple agents in Claude Code, read as a transcript from the owner | A small task manager, made by a UI builder, a reviewer, a documentation writer and a tester. **It is one chat that plays the roles one after the other**, so the reviewer reads what it wrote itself, and nothing runs side by side. The prompts are good: plan only, then approve. The reviewer points out and does not rewrite. Only the necessary repairs, no new features or libraries. The tester names what can go wrong and changes no code. At the end, everything is checked once more as a whole | Each reader starts fresh and has not seen how the change was made. Corrections stay small (LLD-5). Each task says what happens when something goes wrong (LLD-1). The goal as a whole is checked at the end (LLD-20). Usual tasks such as documentation are added with a click (10.3) |

## 3. Requirements

| # | Requirement | Design | Phase |
|---|---|---|---|
| F1 | From a goal to a proposed plan with at most three choices | LLD-1, 10.2 | 2, 3 |
| F2 | Change, add, remove and reorder tasks before and during the work | LLD-2 | 1, 3 |
| F3 | Tasks run side by side where model and computer allow it | LLD-2, LLD-8 | 1 |
| F4 | A task waits for those it needs, and starts from their result | LLD-3 | 1 |
| F5 | Each task has its own copy. The folder of the person never changes by itself | LLD-3, LLD-10 | 1 |
| F6 | Results are checked before they count as done | LLD-5 | 2 |
| F7 | Results are joined, and conflicts are found and handled | LLD-6, LLD-7 | 1 |
| F8 | One look tells what happens and what waits for me | 10.3, LLD-14 | 3 |
| F9 | Answer questions from every app and from the phone | LLD-4 | 1, 3, 4 |
| F10 | Pause, stop, and go on after a restart without lost work | LLD-9 | 1 |
| F11 | A limit for tokens and time | LLD-11 | 1 |
| F12 | The same board in web, PWA, desktop, command line, terminal app and VS Code | HLD-6 | 1, 3, 4 |
| F13 | Things that exist only once, such as ports and the test browser, are used by one task at a time | LLD-15 | 2 |
| F14 | Copies that nobody needs any more are found, and are deleted only after a question | LLD-10 | 0, 1 |
| F15 | Ready-made teams, some of them without a plan by a model | LLD-1, 10.2 | 1, 2, 3 |
| F16 | Each task says point by point when it is done, and each point is checked | LLD-5 | 2 |
| F17 | Work goes on without a break, or in rounds. Tasks can wait under Later | LLD-17 | 1, 3 |
| F18 | Write to an agent while it works. Agents leave each other short notes | LLD-18 | 2, 3 |
| F19 | See live what an agent does, and notice when one is quiet | LLD-19 | 1, 3 |
| F20 | One place for everything that waits for me, over all teams and single tasks | 10.3 | 3, 4 |
| F21 | Specialists look at the whole, and findings can become tasks | LLD-20 | 2, 3 |
| F22 | The result as a branch with one commit for each task, when I ask for it | LLD-10 | 5 |
| F23 | The tests run before the first task, so that old errors are known | LLD-2 | 2 |
| F24 | Tasks can be kept strictly to their paths | LLD-3, LLD-6 | 2 |
| F25 | Review an existing run, team, or change set with independent specialists and one evidence report | LLD-20, LLD-21 | 2, 3, 4 |
| F26 | Corrections stay small: only what was named, nothing new | LLD-5 | 2 |
| F27 | At the end, the goal as a whole is checked, not only each task | LLD-20 | 2 |

| Quality | Target |
|---|---|
| First use | From the empty page to a running team without reading a guide, with 3 inputs at most |
| Interruptions | At most one notification in 5 minutes for a team, unless nothing else can go on |
| Load | Reading a board with 12 tasks takes under 10 ms in the engine, and 0 rows are read when nothing changed |
| Small models | The plan works with a context of 4096 tokens |
| Safety | A team can do nothing that a single agent cannot do today |
| No new parts | No Redis, no Docker, no new crate, no new npm package |
| Accessibility | Everything works with the keyboard and a screen reader. Dragging is never the only way |

**Not planned:** agents that hold conversations or wait for each other's answers, a model as the lead, teams inside teams, several computers, several people on one board, teams for Pilot, and commits or pull requests without a question.

## 4. Decisions

| # | Decision | Other ways | Why |
|---|---|---|---|
| D1 | **The coordinator is Rust code.** Models only plan, work and check | A model as the lead, as in Claude Code | Costs no tokens, fits into 4096 tokens, never forgets a task, and can be tested without a model |
| D2 | **A card is done by a normal run** with a `card_id` | A second kind of agent | Approvals, undo, sandbox, marks for outside text and audit are there and tested |
| D3 | **Each card that writes has its own git copy.** Accepted cards are joined in a team copy | One folder with a lock for each file | A lock does not help when a test runs over half-finished files of somebody else |
| D4 | **No commits by itself.** States are kept as git trees, each with a private name `refs/eomara/…`. Commits are made only when you press **Make a branch** (LLD-10) | A commit for each card on its branch | `SECURITY.md` promises that each commit waits for the person, and the test `no_mode_commits_by_itself` guards that. Trees need no exception, and the names keep them safe from `git gc` (2.2) |
| D5 | **Local: one card at a time, to its end. Cloud: 3 at first, 6 at most** | The same number for both | The measurement in 2.2 |
| D6 | **Agents leave short notes, and hold no conversations.** The engine carries them, counts them, and refuses them from a task that read text from outside | Free mailboxes. No notes at all | One sentence such as "the route is now /api/items" saves a conflict. Conversations cost tokens and can go round in circles. A note never waits for an answer, so nothing can block |
| D7 | **You accept the plan, and you take the result.** Between these two, good results are joined by themselves, but only in the team copy | A yes for every card | Otherwise the person is the slowest part, and a chain of 5 tasks stops 5 times. "Let me look at each task" is an option |
| D8 | **Clients ask with a number, `since=41`. In the web app, one stream for the open board tells when to ask** (LLD-19) | Only asking. A stream that carries the whole board, with a stored list to replay | Asking alone is up to 1.5 s late and cannot show what is being written. A stream with everything needs a second truth beside the database. This one says only "there is 42", so after a break nothing has to be replayed. A browser has about 6 connections for http/1.1, so it is one stream and not one for each task |
| D9 | **The page belongs to Agents.** No sixth tab | A new main entry | The bar on a phone is full with five. A team is several agents |
| D10 | **A command takes a lock, not a card.** Only for things that exist once on this computer | A lock for the whole card. No lock, and hope | A card thinks for minutes and tests for seconds. With a lock for the card, others would wait for nothing |
| D11 | **Paths are soft borders at first, strict when you want it** | Always strict | Plans are never perfect, and most overlaps join well. Strict needs a second look at the real files anyway, because a command can write anywhere in the copy |
| D12 | **Ready-made teams define tasks and review profiles** | A table of members with names | An agent exists for one task and knows nothing afterwards. What counts is which task waits for which. Role, model and effort are chosen for each task |

### 4.1 Decisions from the earlier Gemini draft

There was a second draft for this feature. This table names each idea in it and what became of it, so that nothing is lost by silence.

| Idea | Here | Why, or what is different |
|---|---|---|
| Ready-made teams (Duo, Scrum squad, bug, security) | **Yes**, LLD-1 | In the Duo of the draft, the test writer starts from the last commit and never sees the new code. Here it starts from the result of the first task |
| Points that say when a task is done | **Yes**, LLD-5 | The reader answers for each point |
| Scrum or Kanban, backlog | **Yes**, LLD-17 | As one choice in plain words, and "Later" |
| Messages between agents | **Yes, smaller**, LLD-18 | 3 notes of 1,000 characters in place of 10 of 4,000, none from a task with text from outside |
| Messages from you to an agent | **Yes**, LLD-18 | |
| Live stream | **Yes, smaller**, LLD-19 | Tells what is new. The database stays the only truth |
| One list of everything that needs you | **Yes**, 10.3 | Also with single tasks |
| Strict areas for files | **Yes, as an option**, LLD-3, LLD-6 | Also checks what commands wrote, which the draft left open. No new crate for patterns |
| Reviewers for security, database, operations | **Yes**, LLD-20 | Once for the whole, not for each task |
| Model and effort for each task | **Yes**, 10.3 | |
| Order of joining: needed first, then small | **Yes**, LLD-2 | Only matters when several are finished at once |
| Result as commits on a branch | **Yes**, LLD-10 | Only by your click |
| Locks, grouping by model, times, `approve`, left-over copies | **Yes**, LLD-2, 10, 13, 15, 16 | |
| Limit for tokens, pause after three failures | **Yes**, LLD-11 | Always set for cloud models. The draft calls it mandatory and starts at "unlimited" |
| Trying again when Windows holds a file | **Yes**, 11.3 | |
| Split view in the terminal, status bar in VS Code | **Yes**, 10.5, 10.6 | |
| `--preset`, `--plan-only` | **Yes**, 10.5 | Called `--team` and `--plan-only` |
| A lead that is a model | No | D1. The plan is made by a model, moving the cards is not |
| Three local agents at once | No | Measured: more than three times slower (2.2) |
| You start the joining | No | Tasks that need others would stop at each one. D7, with "Let me look at each task" for who wants it |
| Priorities P0 to P3, story points | No | The order of the board is the priority. Points by a model would be invented numbers. Time and tokens are measured |
| Up to 10 at once | No, 6 | Nobody can follow ten, and providers begin to refuse |
| Own page "Teams", five columns, three steps to start | No | D9, 10.1. Fewer places to look and fewer steps |

## 5. High-level design

### HLD-1 Who is involved

```mermaid
flowchart LR
  person(["You"])
  subgraph clients["Apps, all with the same board"]
    web["Web app and PWA"]
    desk["Desktop app"]
    cli["Command line and terminal app"]
    code["VS Code"]
  end
  subgraph engine["eomarad on this computer"]
    api["HTTP API"]
    teams["Teams (new)"]
    agents["Agents"]
  end
  db[("SQLite")]
  folder["Your folder"]
  copies["Copies: team and tasks"]
  local["Ollama"]
  cloud["Claude, OpenAI, Gemini"]
  person --> clients
  clients --> api
  api --> teams
  teams --> agents
  teams --> db
  agents --> db
  agents --> copies
  teams --> copies
  copies -->|"only when you press Take"| folder
  agents --> local
  agents -->|"only a chosen cloud model"| cloud
```

### HLD-2 Parts in the engine

New parts are marked. Everything else exists.

```mermaid
flowchart TB
  routes["server.rs: routes /api/teams (new)"]
  subgraph t["teams/ (new)"]
    mod["mod.rs: API, views, rights"]
    planner["plan.rs: propose and check a plan"]
    rules["rules.rs: which card moves next, no I/O"]
    driver["drive.rs: does the moves"]
    join["join.rs: copies, joining, roll back"]
    check["check.rs: test command and reader"]
    shared["shared.rs: ports, test browser, Docker"]
  end
  runs["agents.rs: launch, drive, act"]
  work["work.rs: worktrees, diff, bring"]
  tools["tools.rs: git, sandbox, commands"]
  llm["llm.rs: models and lane"]
  db["db.rs: schema_13 to 15 (new)"]
  routes --> mod
  mod --> planner
  mod --> driver
  driver --> rules
  driver --> runs
  driver --> join
  driver --> check
  planner --> runs
  check --> tools
  check --> shared
  runs --> shared
  check --> runs
  join --> work
  join --> tools
  runs --> llm
  runs --> tools
  mod --> db
  driver --> db
```

| Part | Job | Why it is apart |
|---|---|---|
| `rules.rs` | `next(&Board, &Limits) -> Vec<Move>`. No database, no clock, no model | The heart of the team can be tested with hundreds of made-up boards in milliseconds |
| `drive.rs` | One task of tokio for each active team. Wakes up when a run ends, an answer comes or a person changes something, and does the moves | The only place that changes the state of a card, so there are no races |
| `join.rs` | Makes copies, takes snapshots, joins, rolls back | All git of teams in one file |
| `plan.rs` | Asks for a plan and checks it | Knows how to split the work for small models |
| `check.rs` | Runs the test command and asks the reader | Can be left out for tasks that only read |
| `shared.rs` | Locks for things that exist once, in memory (LLD-15) | Used by agents and by checks. Can be tested without git and without a model |

### HLD-3 Copies, and how work flows through them

```mermaid
flowchart LR
  folder["Your folder<br/>never written by the team"]
  start["Start state<br/>git tree"]
  team["Team copy<br/>accepted work"]
  c1["Copy of task 1"]
  c2["Copy of task 2"]
  c3["Copy of task 3<br/>needs task 1"]
  folder -->|"1 snapshot"| start
  start -->|"2 make"| team
  team -->|"3 start from here"| c1
  team -->|"3 start from here"| c2
  c1 -->|"4 checked, then joined"| team
  team -->|"5 start from here, with task 1"| c3
  c2 -->|"6 joined"| team
  c3 -->|"7 joined"| team
  team -->|"8 you press Take into my folder"| folder
```

A **snapshot** is a tree of git, made by `git add` and `git write-tree`. It is no commit, is on no branch, and shows up in no history. Files that may hold secrets stay out, by the same list that `work.rs` has today (`NOT`).

### HLD-4 The life of a card

```mermaid
stateDiagram-v2
  [*] --> proposed: plan is made
  proposed --> todo: you press Start
  proposed --> later: not in this round
  later --> todo: next round, or you move it
  todo --> working: free place, needed tasks done
  working --> asking: a step needs your yes
  asking --> working: yes or no
  working --> checking: the agent is finished
  checking --> working: something to correct, 2 times at most
  checking --> review: you wanted to look, or a rule asks for it
  checking --> done: checks passed and joined
  review --> done: you accept, and it is joined
  review --> todo: you send it back with a remark
  working --> stuck: error, limit, or you stopped it
  checking --> stuck: still wrong, or a conflict
  stuck --> todo: try again
  stuck --> dropped: leave it out
  todo --> dropped: leave it out
  done --> [*]
  dropped --> [*]
```

The person sees only four columns:

| Column | States | In words |
|---|---|---|
| **To do** | `todo`, and `later` in a closed line below | Waits for a free place or for another task. The card says for which |
| **Working** | `working`, `checking` | An agent works on it, or checks it |
| **Needs you** | `asking`, `review`, `stuck` | Nothing happens here until you do something. The card has the button for it |
| **Done** | `done`, `dropped` | In the team copy, or left out |

### HLD-5 The life of a team

```mermaid
stateDiagram-v2
  [*] --> planning
  planning --> ready: plan is there
  planning --> failed: no usable plan
  failed --> planning: try again
  failed --> ready: write the tasks yourself
  ready --> running: Start
  running --> paused: Pause, limit, restart, or folder time over
  paused --> running: Go on
  running --> finished: no card is open
  finished --> running: a task is added
  finished --> taken: Take into my folder
  taken --> running: next round, from your folder as it is then
  paused --> stopped: Stop
  running --> stopped: Stop
  stopped --> taken: Take what is done
  taken --> [*]
  stopped --> [*]: Delete
```

### HLD-6 The same board in every app

| App | How it shows the board | New code | Notes |
|---|---|---|---|
| **Web app** | Page `/app/agents/team`, four columns | `features/team/*`, `state/team.ts` | The full version. Everything can be done here |
| **PWA on a phone** | One column at a time, with "Needs you" first | The same page, other layout | Folders are allowed at the Mac, as today. Everything else works |
| **Desktop app** | The page of the web app, and a line in the menu bar: "Team: 2 working, 1 needs you" | A few lines in `src-tauri/src/main.rs` | The menu opens the board. It never answers a question |
| **Command line** | `eomara team "goal"`, then a live list | `team.rs` in `eomara-daemon` | Suits scripts: `--json`, clear exit codes |
| **Terminal app** | `/team GOAL`, and Tab changes between chat and board | `tui.rs` | |
| **VS Code** | A list "Team" in the side bar, with differences in the editor | `apps/vscode/src/team.ts` | Uses the diff view of VS Code |

No client holds a rule of its own. A client that is closed changes nothing: the team goes on in the engine.

### HLD-7 End-to-end team workflow

```mermaid
sequenceDiagram
  autonumber
  actor U as Owner
  participant C as Any client
  participant T as Rust coordinator
  participant W as Worker pool
  participant R as Review service
  U->>C: Choose build or review existing changes
  C->>T: Submit goal or source and show the plan
  U->>T: Approve plan via client
  alt Build
    T->>W: Dispatch ready tasks within effective capacity
    W-->>T: Return candidate changes
    T->>T: Verify and integrate in managed copies
  else Review only
    T->>T: Pin the approved source and baseline
  end
  T->>R: Run independent specialist passes on the pinned result
  R-->>C: Present evidence, coverage and action required
  U->>T: Accept, request a follow-up or take build result
```

## 6. Low-level design

The steps in each diagram are numbered. Text and tests refer to them, for example "LLD-6, step 9".

### LLD-1 From a goal to a plan

```mermaid
sequenceDiagram
  autonumber
  actor P as You
  participant W as Any app
  participant T as teams/mod.rs
  participant J as teams/join.rs
  participant L as teams/plan.rs
  participant A as agents.rs (help)
  participant M as Model
  participant D as SQLite
  P->>W: Choose the folder
  W->>T: GET /api/teams/ready?folder=…
  T->>J: Git? Top folder? A commit? Unsaved files? Test command?
  J-->>T: Findings
  T-->>W: Each finding with the button that solves it
  P->>W: Write the goal, press Make a plan
  W->>T: POST /api/teams
  T->>T: Same checks as for a run: folder, cloud lock, model with tools
  T->>D: Save the team, state planning
  T-->>W: 202 with the team
  T->>L: Propose
  L->>A: Role architect looks at the folder, 8 steps at most
  A->>M: Goal, outline of the project, tools that only read
  M-->>A: Notes with paths
  alt model with a large context
    L->>M: All tasks in one answer, by a JSON schema
    M-->>L: Tasks
  else context of 4096 tokens
    L->>M: Only the titles and roles, by a JSON schema
    M-->>L: Titles
    loop each title
      L->>M: Description, paths, needed tasks, points for done
      M-->>L: One task
    end
  end
  L->>L: Check the plan by rules
  L->>D: Save the cards, state ready
  W->>T: GET /api/teams/{id}?since=…
  T-->>W: The plan
  W-->>P: Tasks to read, change and start
```

**The rules for a plan** (step 21, in Rust, never only in the prompt):

| Rule | When it is broken |
|---|---|
| 1 to 12 tasks | The rest is joined into the last one, and the page says so |
| Role exists, and may write only when the folder allows it | Changed to the nearest role |
| Needed tasks exist, and there is no circle | The connection that closes the circle is removed |
| Paths are inside the folder and hold no secrets (`tools::resolve`, `is_secret`) | The path is removed |
| Two tasks have overlapping paths | Warn before starting. In strict mode, conflicting declared lanes wait. Always verify the actual diff |
| Each task has a title of up to 80 characters and a description of up to 2,000 | Shortened, and said |
| Each task has 1 to 5 points that say when it is done, each up to 200 characters | Without any, the title becomes the only point |
| Each task that writes says what happens **when something goes wrong**: empty, wrong, twice, not there. The schema has a field of its own for it | Asked for once more. After that the reader looks for such cases (LLD-5) |
| The goal has 1 to 5 points of its own, kept in `options` | Without any, the goal in your words is the only point |

If only one task is left, or if all of them form a single chain, the page says: "One agent does this better", with the button **Run as one task**.

If the model gives no usable plan twice, the state is `failed`, and the page offers **Try again** and **Write the tasks myself**, where each line becomes a task. The second one needs no model at all.

**Ready-made teams.** Not every goal needs a plan by a model. A ready-made team is a list of tasks with a gap for the goal, in `data/teams.json` beside `roles.json`. It goes through the same rules as a plan, and can be changed before the start like any other.

| Team | Tasks | Plan by a model | Good for |
|---|---|---|---|
| **Pair** | 1 `engineer` does it. 2 `test-writer` tests it, after 1 | No | One change that should have tests |
| **Fix a bug** | 1 `debugger` finds the cause and only reads. 2 `engineer` repairs it, after 1. 3 `test-writer` writes a test that fails without the repair, after 2 | No | An error message or a symptom |
| **Review only** | Independent review passes on one selected snapshot. Ends with a report (LLD-20) | No | Review existing work or prepare for release |
| **Feature** | 3 to 6 tasks, by the steps above | Yes | Something with several parts |
| **My own tasks** | Each line is a task | No | When you know what you want |

- **The first choice is Pair for a local model and Feature for a cloud model.** Small models plan badly, and a first try should succeed. The choice is remembered.
- A team that is one chain, such as Pair, is not faster than one agent. What it gives is a second one that looks at the work with fresh eyes. The page says it in these words, and does not offer "Run as one task" for a team that you chose yourself.

### LLD-2 Start, and who works next

```mermaid
sequenceDiagram
  autonumber
  actor P as You
  participant W as Any app
  participant T as teams/mod.rs
  participant V as teams/drive.rs
  participant R as teams/rules.rs
  participant J as teams/join.rs
  participant C as teams/check.rs
  participant A as agents.rs
  participant D as SQLite
  P->>W: Change tasks, press Start
  W->>T: POST /api/teams/{id}/start with revision and request key
  T->>D: Is this still the revision?
  alt it was changed in another window
    T-->>W: 409, look at the plan again
  else same
    T->>D: State running
    T->>V: Wake up
    T-->>W: The board
  end
  V->>D: Journal snapshot and worktree creation
  V->>J: Snapshot of the folder, make the team copy
  J->>D: Path, branch and start state
  opt the owner has approved the command and baseline snapshot
    V->>C: Run it once, before anybody changed anything
    C-->>V: Passed, or the errors that were there before
    opt it fails
      V->>D: Paused: the tests fail already
      V-->>P: Repair first, go on without tests, or another command
    end
  end
  loop until no card is open, or the team is paused
    V->>D: Read the board
    V->>R: next(board, limits)
    R-->>V: Moves, such as start 1, start 3
    loop each start
      V->>D: Compare and claim card, reserve capacity and record attempt
      V->>J: Make a copy from the pinned team tree
      V->>A: Launch the claimed attempt
    end
    V->>V: Wait for a wake-up: run ended, answer, change by a person
  end
  V->>D: State finished
  V->>D: One notification
```

**Why the tests run before the first task:** when they fail already, every task would be sent back for errors that it did not make, and would "repair" files that are not its own. It also shows at once when something is missing in the copy, such as `node_modules`. It costs no tokens. **Repair first** adds a task that all others wait for.

**How `next` chooses.** The first rule that fits wins:

1. The team is not `running`: no move.
2. A limit of time or tokens is reached: pause.
3. The folder is no longer allowed: pause, with the reason.
4. A card is `checking` and has a result: join it, correct it or call it stuck. When several are ready to be joined, first those that others wait for, then the one with the smallest change.
5. A place is free: start the first card in `todo`, in the order of the board, whose required tasks are `done` and whose paths are eligible under the overlap policy. For the local place, a card for the model that is loaded goes first (see below).
6. No card can start, none is at work, and some wait: the team stays `running` and says what it waits for.
7. The active round has no open or blocked requirements: finish that round. Later stays available for future rounds.

**How many places there are:**

| Model of the card | Places | Why |
|---|---|---|
| Local (Ollama) | 1, shared by all teams | Section 2.2 |
| Cloud | 3. Can be set from 1 to 6. Counted for each provider, over all teams of a person | Provider limits, cost, and what a person can follow |
| Both in one team | 1 local and the cloud places beside it | They do not disturb each other |

A card that waits for you gives its place back, so that others can go on. Because of that, no more cards are open than places plus 2. Otherwise twelve half-finished tasks could wait for answers.

**Local tasks with different models.** Most teams use one local model, and then this does nothing. When the person chose a model for some tasks or for a kind of work (`models::for_work`), the order changes a little:

- Among the local cards that could start now, the first one for the loaded model is taken. `drive.rs` asks Ollama (`Llm::loaded`, **exists**) and hands the names to `next` as part of the limits, so `rules.rs` still talks to nobody.
- A card is passed over **twice at most**. Then it is its turn, whatever is loaded. Needed tasks always come first.
- The board shows the order that will really happen, so a card that jumps ahead surprises nobody. When the person moves a card by hand, the order of the board counts from then on, without grouping.
- The reader of LLD-5 uses the model of the card, unless the person chose another one for reviews. Otherwise each local card would cost two changes of the model.

The gain is 3 to 6 seconds for each change that is avoided (section 2.2). So it is a small rule inside `next`, and not a queue of its own. Cloud cards are not touched by it.

**Two starts at the same moment.** This can go wrong today, also for single tasks. `launch` counts the runs at its beginning (`app.runs.of(user) >= 4`) and registers the new one much later. In between it waits for the model and for git, so two starts can both see three runs. The place is therefore **taken when it is counted**, in one step, and given back when the start fails. Cards are claimed as in LLD-22.

**Secrets that belong to the project.** The tools refuse to read files such as `.env` (`tools::is_secret`, **exists**), but a command could read a committed one in its copy. The ready check names them: "2 files with secrets are part of this project". At first they are taken out of the copies, in the way that was tried in 2.2. "Leave them in" is there for tests that need them. This is care and no wall, because a command can still find them in the history of git.

### LLD-3 One card at work

```mermaid
sequenceDiagram
  autonumber
  participant V as teams/drive.rs
  participant J as teams/join.rs
  participant A as agents.rs
  participant F as Copy of the card
  participant M as Model
  participant D as SQLite
  V->>J: Copy for the card
  J->>F: git worktree add, then read-tree to the state of the team copy
  J->>F: Bring ignored folders along, if they were chosen
  J-->>V: Path, branch, start state
  V->>A: launch(card, place)
  Note over V,A: The place comes from the engine. A request from outside cannot name one
  A->>D: Save the run with card_id
  A->>M: Role, goal of the team in one sentence, this task, its paths, notes of needed tasks
  loop steps of the run
    M-->>A: Tool call
    alt it changes a file
      A->>A: Does this path belong to another card at work?
      opt it does
        A-->>M: Refused: task 4 works there. Say in your answer what it should change
      end
    end
    A->>F: Do it, by the rules of the mode
    F-->>A: Result
    A->>D: Step, tokens, new revision
    A->>M: Result as untrusted data
  end
  M-->>A: Answer
  A->>D: Run done
  A->>V: Card finished
```

**What an agent is told about the others.** Small models get lost in long texts, so this part is short, 800 tokens at most for a local model:

- The goal of the team, in one sentence
- Its own task, with the paths that belong to it
- One note for each task that it needs: what was done and which files changed. The list of files comes from git, not from the model. The text is the first 1,500 characters of the final answer, as untrusted data
- The paths that belong to other open tasks, as a list of what to leave alone
- Notes that were left for this task (LLD-18)
- Three rules: "Other agents work on other tasks. Do only yours. When a test fails in a file that you did not change, do not repair it: name it in your answer."

**Paths are soft borders.** An agent may leave its paths as long as no other card at work has them. Plans are never perfect, and a hard border would stop good work. What a command writes cannot be seen before, so the real list of files is made from git at the end and shown.

**Strict, when you want it.** The option "Keep each task to its own files" refuses a change outside the paths of the task. Paths are files or whole folders, compared by their parts after `tools::real`, so no library for patterns is needed. `write_file` and `edit_file` are refused before they write. A command can still write anywhere in its copy, so the list from git is compared as well, and a card with other files goes to `review` (LLD-6).

**Two tasks change the same file.** The engine knows the files that each open card really changed. When two have one in common, both cards say so: "Task 2 changes `server.ts` too". Nothing is stopped, because most of these changes join without trouble. When one does not, LLD-7 handles it, and you were not surprised.

### LLD-4 A question, answered from any app

```mermaid
sequenceDiagram
  autonumber
  participant A as agents.rs
  participant V as teams/drive.rs
  participant D as SQLite
  participant W as Web app
  participant H as Phone or VS Code
  actor P as You
  A->>D: Step waits, with its digest
  A->>V: Card asks, its place is free
  V->>D: Card asking, new revision
  V->>V: Another card can start
  par every open app
    W->>D: GET /api/teams/{id}?since=41
    D-->>W: Revision 42, one card needs you
  and
    H->>D: The same question
    D-->>H: The same answer
  end
  H-->>P: Exact action, with the change it makes
  P->>H: Allow once
  H->>A: POST /api/agent/runs/{run}/approvals/{step} with the digest
  alt already answered elsewhere
    A-->>H: 409, this was answered already
  else still open
    A->>V: Wants its place again
    V-->>A: Place, as soon as one is free
    A->>A: Read the folder permission again, then do the step
    A->>D: New revision
  end
  W->>D: GET /api/teams/{id}?since=42
  D-->>W: The question is gone
```

The route for approvals **exists** and stays the only one. Two changes:

- A question of a single task ends after 30 minutes today, and the run stops. For a card this would mean that a team is dead after lunch. **A card waits 24 hours.** After that, or after a restart, the card is `stuck` with **Go on**, which continues in the same copy (LLD-9).
- The board shows all questions of a team in one list. Each one is still answered alone, because each yes belongs to one exact action.

**Answering with the keyboard.** `y` allows once and `n` refuses, in the web app, the terminal app and `eomara team approve` (10.5). A key is pressed faster than a button is clicked, so these rules hold in the web app:

| Rule | Why |
|---|---|
| Only for the question that the person opened, and only while the focus is in it. A new question never opens by itself or takes the focus | A `y` that was meant for a text must never allow anything |
| Only with the setting **Single keys** (`prefs.single_keys`, **exists**, off at first). The buttons always work with Tab and Return, and show the key when it is on | A screen reader or speech control may send single letters |
| After a question appears, or changes, its keys sleep for half a second. A key that is held down counts once | Two quick presses must not allow the next action unseen |
| The digest of the action on the screen is sent, as with the button | A changed action gets `409` and is shown again |

`n` alone means "new chat" everywhere else (`shell/keys.ts`). The question handles its keys first and marks them as used, and `listenForKeys` already leaves such keys alone.

### LLD-5 Checking and correcting

```mermaid
sequenceDiagram
  autonumber
  participant V as teams/drive.rs
  participant C as teams/check.rs
  participant S as tools.rs (sandbox)
  participant A as agents.rs
  participant M as Model
  participant D as SQLite
  V->>C: Card is finished
  C->>C: Files that really changed, from git
  alt nothing changed and the role writes
    C-->>V: Stuck: the agent changed nothing
  else changed
    opt the owner has approved the command and baseline snapshot
      C->>S: Run it in the copy, no network, own temporary folder
      S-->>C: Exit code and output
    end
    opt the exit code is 0 or there is no command
      C->>A: Role code-reviewer reads the change
      A->>M: Task, its points, changed files
      M-->>A: For each point: met, not met or unclear, with the place
    end
    alt all is well
      C->>D: Checks and their results
      C-->>V: Passed
    else something is wrong, fewer than 2 corrections so far
      C-->>V: Correct it
      V->>A: launch with parent, same copy, with the output as untrusted data
    else still wrong
      C-->>V: Stuck, with the last lines of the output
    end
  end
```

The test command is part of the plan. The engine suggests one from files that it finds (`package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`), and the person confirms or changes it. No agent can change it.

Before step 4, the command takes the locks for the shared things it needs (LLD-15). The tests in the team copy (LLD-6, step 9) do the same.

**The points of a task** decide together with the test command:

- Passed: the command ends with 0, and every point is `met`.
- `not met`: a correction, with the place that the reader named.
- `unclear`: the card goes to `review`, and shows which point. A model that is not sure must not pass for a yes.
- The reader answers by a JSON schema. An answer in another form is asked for once more. After that, its text is shown in `review` as it is (LLD-20).
- Errors that were there before the first task are left out of the comparison and named.

**A correction stays small.** Models like to rewrite and to add. So both sides are held to the task:

- The reader only reads. It names the place, the problem and the smallest repair. It may also name up to three cases that the change does not handle, such as an empty field. These count as points.
- The correction gets only what was named, with this rule: "Repair only these points. No new features, no new libraries, and leave everything else as it is."
- The engine looks as well. It compares the copy before and after the correction. When files changed that neither the task nor a finding named, the card says so. New packages always wait for you (LLD-6).
- Ideas that go further are no correction. They stand in the report, and you can make a task of them.

| System | How the command runs |
|---|---|
| macOS | In the sandbox, without a question. The person agreed to this command at the start |
| Windows, Linux | There is no sandbox. The command would run code that agents wrote, with all rights of the person. **So each check asks**, with the list of files that changed |

### LLD-6 Joining a result

```mermaid
sequenceDiagram
  autonumber
  participant V as teams/drive.rs
  participant J as teams/join.rs
  participant K as Copy of the card
  participant T as Team copy
  participant C as teams/check.rs
  participant D as SQLite
  V->>J: Join card 3
  J->>J: Take the lock of this team, one join at a time
  J->>K: git add without secrets, diff against the start state
  K-->>J: Patch
  J->>T: git write-tree
  T-->>J: State before
  J->>T: git apply --3way --index
  J->>T: git diff --name-only --diff-filter=U
  alt no unmerged files
    J->>C: Test command in the team copy
    alt passed
      C-->>J: Good
      J->>D: Card done, state of the team copy, note for later cards
      J-->>V: Joined
    else failed
      C-->>J: Output
      J->>T: git read-tree -u --reset to the state before
      J-->>V: Stuck: works alone, but not together with the others
    end
  else unmerged files, or the patch does not fit
    J->>T: git read-tree -u --reset to the state before
    J-->>V: Conflict in these files
  end
  J->>J: Give the lock back
```

**Why step 8 is there:** `git apply --3way --check` reports success for a patch that then ends in a conflict (section 2.2). Only applying it and looking for unmerged files gives a true answer. The state from step 6 makes that safe.

**Why the tests run again** in step 9: two changes can be right alone and wrong together, for example when one renames a function that the other one calls.

**When a card is not joined by itself**, but waits in `review` with the reason on the card:

| Reason | Text on the card |
|---|---|
| "Let me look at each task" is switched on | Look at the change |
| The run read text from outside (`tainted`) | It read a web page or another source from outside |
| It changed files that start programs or name packages (`starts_programs`, `names_packages`) | It changed `package.json` |
| There is no test command, and the reader was not sure | Nothing could check this |
| A point is `unclear` | Nobody could confirm: "shows an error for a wrong password" |
| Tasks are kept to their files, and it changed others | It also changed `server.ts`, which is not part of this task |

### LLD-7 A conflict

```mermaid
sequenceDiagram
  autonumber
  participant V as teams/drive.rs
  participant J as teams/join.rs
  participant A as agents.rs
  participant D as SQLite
  actor P as You
  J-->>V: Conflict in shared.rs
  alt first conflict of this card
    V->>D: Card back to todo, with its patch kept
    V->>J: New copy from the team copy as it is now
    V->>A: launch: do this task again here. This was your change
    Note over V,A: The old patch and the names of the files, as untrusted data
    A-->>V: Finished
    V->>V: Check and join as usual (LLD-5, LLD-6)
  else again
    V->>D: Card stuck, one notification
    P->>V: Choose
    alt Try again
      V->>D: Card todo
    else Keep the version of this task
      V->>J: Take its files whole, then test
    else Leave it out
      V->>D: Card dropped, cards that need it are named
    end
  end
```

The agent never sees conflict marks (`<<<<<<<`). Small models handle them badly. Doing a small task again on the new state is simpler and is checked like any other result.

### LLD-8 The place at the local model

```mermaid
sequenceDiagram
  autonumber
  participant V as teams/drive.rs
  participant A as Card A
  participant B as Card B
  participant S as Local place (new)
  participant N as Lane (exists)
  participant O as Ollama
  participant H as Chat
  V->>S: Place for card A
  S-->>A: Granted
  loop steps of A
    A->>N: take_lane
    N->>O: One turn, only new words are read
    O-->>A: Reply
    A->>N: Give back
  end
  H->>N: take_lane, a person chats in between
  N->>O: The chat goes first in the queue as today
  O-->>H: Reply
  A->>S: Waits for a person, gives the place back
  V->>S: Place for card B
  S-->>B: Granted
  B->>N: Its turns, one after the other
  Note over A: The answer comes
  A->>S: Wants the place again
  B->>S: Finished or waiting, gives it back
  S-->>A: Granted
```

There are two locks with different jobs:

| Lock | Held for | Protects |
|---|---|---|
| **Lane** (exists) | One turn of a model | Memory: one local job at a time, for chats, pictures and agents |
| **Local place** (new) | A card, from its start until it ends or waits for a person | Speed: the prompt of this card stays ready in Ollama |

The order is always place first, then lane. The lane is never held while waiting for a place, so they cannot block each other. A chat is never blocked by the place. It only waits for the current turn, as today.

### LLD-9 Pause, stop, and going on after a restart

```mermaid
sequenceDiagram
  autonumber
  actor P as You
  participant T as teams/mod.rs
  participant V as teams/drive.rs
  participant A as agents.rs
  participant D as SQLite
  participant E as Engine start
  alt Pause
    P->>T: Pause
    T->>D: Team paused
    T->>V: No new cards. Running cards finish their task
  else Stop
    P->>T: Stop
    T->>D: Team stopped
    T->>A: Cancel all runs of the team
    A->>A: End the programs they started
    A->>D: Cards todo, copies stay
  else The engine ends, or the Mac restarts
    E->>D: Open runs are halted, as today
    E->>D: Teams that ran are paused: the engine was restarted
    E->>D: Cards at work go to todo and keep run and copy
    Note over E,D: Nothing starts by itself
  end
  P->>T: Go on
  T->>T: Folder still allowed? Copies still there?
  T->>D: Team running
  T->>V: Wake up
  V->>A: launch with parent, in the same copy
  A->>D: Knows its goal and what it did so far
```

Going on is always a decision of the person. An engine that starts work by itself after a restart could spend money while nobody looks.

**One task can be stopped alone.** The card becomes `stuck` with "You stopped it", keeps its copy, and the others go on. From there it can go on with a remark, start again or be left out.

### LLD-10 Taking the result, and cleaning up

```mermaid
sequenceDiagram
  autonumber
  actor P as You
  participant W as Any app
  participant T as teams/mod.rs
  participant B as work.rs (bring)
  participant C as Team copy
  participant F as Your folder
  participant D as SQLite
  W->>T: GET the result
  T->>C: Diff between start state and now
  T-->>W: Changes, checks, candidate digest and destination fingerprint
  P->>W: Take into my folder
  W->>T: POST /api/teams/{id}/bring with revision and preview digest
  T->>D: Journal accepted candidate and destination fingerprint
  T->>B: Take repository lock and revalidate the preview
  B->>F: Check current fingerprint and patch applicability
  alt Preview is current and patch fits
    B->>F: git apply
    T->>D: Taken, audit
    T-->>W: Done. Nothing is committed
    W-->>P: Look at the changes, commit, or open a pull request
  else Stale preview or conflicting files
    T-->>W: 409 with a recovery reason
    W-->>P: Review current changes and request a fresh preview
  end
  P->>W: Delete the copies
  W->>T: DELETE /api/teams/{id}/copies
  T->>C: Remove worktrees and their branches
```

Reuse plain patch applicability checks from `work.rs` for Take. LLD-22 defines the additional fingerprint, locking and reconciliation rules. If recovery cannot prove whether the patch landed, show the current diff and require reconciliation before a retry.

Copies remain available until the owner confirms removal. Show eligible copies and their sizes on the board and the Data page. Preserve report evidence when a retained copy is still referenced, or show the impact and request confirmation.

**Make a branch.** For a pull request, one lump of changes is hard to read. After a round, **Make a branch** offers a branch such as `eomara/login-page` with **one commit for each task**, in the order in which they were joined:

- You see the name of the branch and all messages, can change them, and confirm. Only then the commits are made. So the promise stays true that every commit waits for you.
- They are made from the kept states (`git commit-tree`), with your name from `work::identity` (**exists**). Your folder, its branch and its index are not touched. Tried in 2.2.
- When the team started with unsaved changes of yours, these become a first commit of their own, "Changes from before", and the page says so.
- No hooks run and nothing is signed, because git does neither here. The page says that too.
- The branch stays on this computer. Sending it and opening a pull request is the job of `github-engineer`, with its questions, or yours.

**Copies that were left over.** A copy can lose its board: an account was deleted, the engine was ended while it made the copy, or a copy could not be removed because a program held a file open. `eomara doctor` finds them:

```text
ok  Git              is installed
--  Copies           3 are left over, up to 1.2 GB. Look at them: eomara team clean --left
```

- **Left over** is a folder beside the data folder (`…-worktrees`) that no row in `runs`, `teams` or `cards` names, and that is older than one hour. Exclude every copy referenced by a durable operation record, including operations still in progress. Files `*.patch` of an ended `bring` count too.
- The line has `--` and not `!!`. Left-over copies are no fault, and `!!` makes the command end with an error, which scripts look at.
- `eomara doctor` still changes nothing. It opens the database only to read, as its check of the database does today, and it looks only for tables that are there.
- **`eomara team clean --left`** shows each copy with its project, its age and the number of files that are changed in it, and asks for each one. A copy with changes is named as such: "7 files are changed here and are in no other place". There is no `--yes` for this. Without a terminal it only lists.
- Both work on the disk and not through the API. A copy without a row belongs to no account any more, so no account should see it in the app. Who can read the data folder may.
- The other way round, a row whose folder is gone, needs no cleaning. The card says "The copy is gone", and **Try again** makes a new one.

### LLD-11 Limits and a busy provider

```mermaid
sequenceDiagram
  autonumber
  participant A as Attempt
  participant Q as Admission
  participant D as SQLite
  participant L as Llm adapter
  participant C as Provider
  A->>Q: Request one physical send
  Q->>D: Check policy and reserve input and maximum output
  alt Permission or budget unavailable
    Q-->>A: Pause with actionable reason
  else Admitted
    Q->>L: Send guarded request with frozen model
    L->>C: One request
    C-->>L: Result, usage or provider error
    L->>D: Settle measured usage or mark usage uncertain
    L-->>A: Result or retry eligibility
  end
```

Reserve budget atomically across planners, helpers, normal work, reviews and physical retries. Count at least the conservative input estimate and configured output allowance, including provider-specific accounting where available. Recheck folder access, identity, cloud consent, remaining deadline and model selection immediately before every outbound send. Missing usage or ambiguous cancellation keeps the reservation charged conservatively and may pause the board. Explain estimates and the provider-reported totals separately. A token allowance limits engine admission and does not guarantee a provider invoice.

Use one retry owner. A busy provider response schedules bounded backoff and releases its request slot. Permanent capability, authentication and policy failures surface directly. Suspend claims after three consecutive instances of a shared configuration failure. Show usage at 80 percent and keep cost estimates distinct from token counts.

The first numbers:

- For a cloud model a limit is always set, at first **600,000 tokens for each task**. This is an estimate, and phase 0 measures real tasks before it is final.
- A provider that stays busy (429, 5xx) after two more tries costs the team one place for 10 minutes. The card goes back to `todo` and keeps its copy.
- `llm.rs` waits up to 30 seconds between two tries (**exists**). You may take a permission back in that time, so it is read again before the second one too.

### LLD-12 VS Code

```mermaid
sequenceDiagram
  autonumber
  actor P as You
  participant X as Extension (team.ts)
  participant E as VS Code
  participant T as teams/mod.rs
  P->>X: Command "Give a Team a Goal"
  X->>E: Which folder is open? Save all files
  X->>T: GET /api/teams/ready
  opt something is missing
    X-->>P: Message with the button that solves it
  end
  X->>T: POST /api/teams
  loop while the list is visible, 1.5 s, otherwise 10 s
    X->>T: GET /api/teams/{id}?since=…
    T-->>X: 204, or the new board
    X->>E: Update the list "Team" and the number on the icon
  end
  P->>X: Click on a task that needs you
  X->>T: GET the question
  X->>T: Fetch approved before and after from pinned snapshot
  X->>E: Open read-only virtual diff
  P->>X: Allow or Refuse
  X->>T: POST the answer with the digest
  P->>X: Take into my folder
  X->>X: Recheck dirty destination buffers
  X->>T: POST bring with fresh preview digest
  E-->>P: The changes appear in Source Control
```

The extension host talks to `127.0.0.1` with `cli.token`, as today. Local file roots and Workspace Trust are required for writes. Keep the token in the extension host and handle browser profile mismatch when opening a board link.

### LLD-13 Command line, also without a person

```mermaid
sequenceDiagram
  autonumber
  actor P as You or a script
  participant C as eomara team
  participant T as teams/mod.rs
  P->>C: eomara team "goal"
  C->>T: GET /api/teams/ready, POST /api/teams
  T-->>C: The plan
  C-->>P: List of tasks
  alt a person sits at the terminal
    C-->>P: Start? y, n, or e to edit
    P->>C: y
    C->>T: POST start
  else no terminal and --yes
    C->>T: POST start
  else no terminal
    C-->>P: Exit 2: the plan waits. eomara team start ID
  end
  loop until the team ends
    C->>T: GET /api/teams/{id}?since=…
    T-->>C: Changes
    C-->>P: One line for each change
    opt a question
      alt a person sits at the terminal
        C-->>P: Action and diff, allow once?
        P->>C: y or n
        C->>T: POST the answer
      else no terminal
        C-->>P: Exit 3: a question waits. The team goes on where it can
      end
    end
  end
  C-->>P: Result, and the command that takes it
```

`--yes` accepts the **plan**. It never answers the question of an agent. That is the rule of `ask_yes` today: nobody at the terminal means no.

**`eomara team approve [ID]`** answers what waits, without watching the team. It is made for a second terminal, or for coming back after an hour. For each question it reads the run (`GET /api/agent/runs/{id}`, **exists**), shows the exact action with its change, and sends the answer with the digest, by the same route as every other app.

- `y` allows once, `n` refuses, `s` goes on to the next one and leaves it open, `q` ends. Return alone does nothing. Elsewhere it means no, but a refusal here would send the agent another way by accident.
- Cards in `review` come after the questions, with their change: `y` accepts, `n` asks for a remark and sends it back. Stuck cards are only named.
- When it was answered elsewhere in the meantime (`409`), it says so and goes on.
- **Without a terminal it answers nothing.** It lists what waits and ends with 3, or with 0 when nothing waits. There is no `--yes`.
- `--all` goes through all teams and single tasks, like the list in the web app (10.3).

### LLD-14 Phone, and one message in place of ten

```mermaid
sequenceDiagram
  autonumber
  participant V as teams/drive.rs
  participant N as Notifications
  participant S as PWA (alerts.ts, sw.ts)
  actor P as You, on the phone
  V->>N: Card 2 needs you
  N->>N: Is there an unread note of this team?
  alt yes
    N->>N: Replace it: 2 tasks need you
  else no, and the last one is over 5 minutes old
    N->>N: New: a task needs you
  else no, and it is newer
    N->>N: Keep it until the 5 minutes are over
  end
  S->>N: Look every 15 seconds while the app is open
  N-->>S: One note
  S-->>P: Banner: "Login page: 2 tasks need you"
  P->>S: Tap
  S->>S: Open /app/agents/team/{id}
  S-->>P: The column "Needs you"
```

There are three reasons for a note: something needs you, the team is finished, the team is paused. A card that is done gives no note. The banner has the title only, as today. Notes that reach a phone whose app is closed belong to `MOBILE_APP_ARCHITECTURE.md`, phase 3, and work for teams then without a change here.

### LLD-15 Things that exist only once

Each card has its own files, but all share one computer. Two tests that open the same port disturb each other in any number of copies.

```mermaid
sequenceDiagram
  autonumber
  participant A as Card 2 (agents.rs)
  participant C as Check of card 3 (check.rs)
  participant S as teams/shared.rs
  participant X as tools.rs (run_command)
  participant V as teams/drive.rs
  A->>S: This command needs the test browser and ports
  S-->>A: Both granted
  A->>X: Run it, the time limit starts now
  C->>S: This command needs ports
  S->>V: Card 3 waits for ports, task 2 uses them
  V->>V: New revision, the card says so
  alt the command ends, or its time is over
    X->>X: End everything that it started
    X-->>A: Result
    A->>S: Give both back
  else the person stops card 2
    X->>X: End everything that it started
    A->>S: Give both back
  end
  S-->>C: Granted
  C->>X: Run it, the time limit starts now
```

| Thing | A command needs it when |
|---|---|
| **Ports** | It asked for the network. On a Mac no other command can open a port (section 2.2). On Windows and Linux there is no such fence, so there it is also the test command, when the person says so |
| **Test browser**, always together with ports | `playwright`, `cypress`, `puppeteer` or `webdriver` is in the command, or it is the test command and the project has a `playwright.config.*` or `cypress.config.*` |
| **Docker** | The program is `docker`, `docker-compose` or `podman` |
| **Something of your own**, such as "test database" | The person wrote it under Options. Then the test command needs it |

**Rules:**

- The list is a **guess from names**. `npm test` can start a browser without saying so. A guess too many costs a short wait. A guess too few shows up as a failed test, as it would without this part, and Options has the switch "Only one test at a time" for that.
- A command gets **all its things at once or none**, and nobody who came later passes with one of the same things. So two commands can never wait for each other.
- The order is always the same: first the answer of the person, then the shared things, then the place for a command (11.3). Shared things are never held while a model thinks or a person is asked. A local card keeps its place at the model while it waits here, because its prompt would have to be read again.
- Waiting does not count against the time limit of the command. The longest wait behind one command is 10 minutes, the most that `run_command` allows.
- Waiting is no question to the person. The card stays under **Working** and says "Waits for the test browser. Task 2 uses it". If the other task belongs to another account, it says only "Another task uses it".
- The locks are in memory and count for all teams of this engine. After a crash, a test can still run (2.2). So the number of its process and the time of its start are noted while it runs. If both still fit at the next start, the board says: "A test from before the restart is still running", with **End it**, and its lock stays taken until then. The time is compared because numbers are used again.
- Commands of single tasks take no locks, so nothing changes for them. A server that you started yourself is not known either.
- Pilot is not in the list. It allows one request at a time already, and teams do not use it.

### LLD-16 Times, for who wants to look closer

`trace.rs` **exists**. It sends times to an OpenTelemetry collector, and only when `EOMARA_OTLP_URL` is set. A team adds the parts that are new, marked with `+`:

```text
+ run_card                    role, model, try, how it ended
  + wait_for_place            local or cloud
    invoke_agent engineer     exists
      chat qwen3.5:4b         exists, with tokens
    + wait_for_person
    + wait_for_shared         which thing
      execute_tool …          exists
  + check_card
    + run_tests               passed or not
      invoke_agent code-…     exists
  + join_card                 joined, conflict, or broke the others
```

- **One trace for each try of a card, not one for the team.** A span is sent when it ends. A team can live for days and through a restart, and its span would be lost each time. Each trace carries the random ids of team and card, so a collector can put them together.
- `launch` starts a new task of tokio, and the parent of a span does not go along by itself (`PARENT` is a `task_local`). `launch` has to take it over, otherwise each run begins a trace of its own.
- The promise at the top of `trace.rs` stays: no prompts, answers, arguments, paths or error texts. So also no goal, no title of a task, no name of a file, and for a thing of your own only "own". Random ids and fixed words such as "conflict" are added to that sentence.
- Nobody needs a collector to see what held a team up. The page at the end tells it from the database (phase 5).

### LLD-17 Without a break, or in rounds

```mermaid
sequenceDiagram
  autonumber
  actor P as You
  participant T as teams/mod.rs
  participant V as teams/drive.rs
  participant J as teams/join.rs
  participant D as SQLite
  P->>T: Put tasks 5 and 6 under Later, press Start
  T->>D: Round 1 with tasks 1 to 4
  P->>T: Add task 7 during the work
  alt new tasks start right away
    T->>D: Task 7 is todo
    T->>V: Wake up
  else they wait for the next round
    T->>D: Task 7 is later
  end
  V->>D: No task of this round is open: finished
  V-->>P: One note: round 1 is finished, 3 tasks wait under Later
  P->>T: Next round with tasks 5 and 7
  alt the result was taken
    T->>J: New snapshot of the folder, team copy starts from it
  else not taken yet
    T->>J: Go on from the team copy as it is
  end
  T->>D: Round 2, limits begin again
  T->>V: Wake up
```

One option, in plain words: **New tasks: [start right away] [wait for the next round]**. The first is Kanban, the second is Scrum, and the page uses neither word.

- A limit in time or tokens counts for one round. At the limit the team is paused, as in LLD-11, and open tasks can be put under Later with one button.
- A task that needs another one comes along with it into a round. The page says so.
- Findings (LLD-20) and "Ask for a change" at the end make tasks under Later, or right away, by the same option.
- "Where things stand" and "What held us up" (phase 5) are shown for each round.

### LLD-18 Notes: from you, and between agents

```mermaid
sequenceDiagram
  autonumber
  actor P as You
  participant T as teams/mod.rs
  participant A as Card 1 (agents.rs)
  participant V as teams/drive.rs
  participant B as Card 2 (agents.rs)
  participant D as SQLite
  P->>T: To task 2: use the existing date picker
  T->>D: Note from you
  T->>B: Put into the run
  B->>B: Before the next turn: read it as words of the person
  A->>V: tell_team(task 2, "The route is GET /api/items")
  V->>V: How many, how long, was there text from outside?
  alt task 1 read text from outside, or has used its 3 notes
    V-->>A: Refused: write it in your answer
  else task 2 is done or left out
    V-->>A: Refused: task 2 is done. Say in your answer what it should change
  else task 2 has not begun
    V->>D: Kept, goes along at its start
    V-->>A: It will read this
  else task 2 is at work
    V->>D: Note
    V->>B: Put into the run
    B->>B: Before the next turn: read it as untrusted data
    V-->>A: It will read this
  end
```

| | Note from you | Note from an agent |
|---|---|---|
| Counts as | Your words, like the goal | Untrusted data, through `guard::wrap_untrusted` |
| Length, number | 2,000 characters, no limit | 1,000 characters, 3 for each task |
| Can it answer a question of an agent, or allow something? | No. Only the buttons can | No |
| Waits for a reply? | No | No. So two agents can never wait for each other |

- **A task that read text from outside cannot send notes.** Otherwise a web page could reach every agent of the team through one of them. The short note at the end of a task (LLD-3) stays, with its mark.
- The tool `tell_team` is offered only when more than one task can be at work. With one local place, a finished task passes its note on anyway, and every tool takes room in a small context.
- Notes are read between two turns, never in the middle of one. The place for that is an inbox beside `Ctl.waiting`. A note that was not read before a restart is still in the database.
- All notes are shown on the cards and under "What happened". Nothing is said between agents that you cannot read.

### LLD-19 Seeing what an agent does

```mermaid
sequenceDiagram
  autonumber
  participant M as Model
  participant A as agents.rs
  participant L as Live state (memory)
  participant T as teams/mod.rs
  participant W as Web app, board is visible
  participant D as SQLite
  W->>T: GET /api/teams/{id}/live?card=2 (one stream)
  T-->>W: rev 41
  M-->>A: Text, piece by piece
  A->>L: Writes, 1,240 characters so far
  L-->>W: pulse for each card, once a second at most
  L-->>W: The words themselves, only for the open card 2
  A->>D: Step done, revision 42
  D-->>T: Commit
  T-->>W: rev 42
  W->>T: GET /api/teams/{id}?since=41
  T-->>W: The new board
  opt nothing was heard for 3 minutes
    L-->>W: Quiet since 14:02
    W-->>W: The card offers Look, Write to it, Stop this task
  end
  opt the stream breaks, or the page is hidden
    W->>W: Close it, ask every 1.5 s, or 10 s when hidden
  end
```

- The pieces of text **arrive already**. `agents.rs` throws them away today (`app.llm.run(&req, &mut |_| {})`). The output of a command is read while it runs, but handed on only at its end (`run_command`), and that stays so.
- What a pulse says: "Reads the task", "Writes, 1,240 characters", "Runs npm test, 14 s", "Waits for the model", "Waits for the test browser", with the tokens so far. **Quiet** means that a model gave no word for 3 minutes. A command is never called quiet, because it has a time limit of its own. While a small Mac reads a long prompt, the card says "Reads".
- The stream uses a `watch` notification pattern with authenticated fetch, including the profile guard the app sends on API requests. Close it on logout, profile change or revocation. It has no list to replay. After a break, the first `rev` tells whether anything was missed.
- One stream for each visible page, so that chats keep their connections. A test opens the board beside three chats.
- Live words are output of a model: shown as plain text, never as HTML, and kept nowhere.
- VS Code and the command line go on asking with `since`. For them **`eomara team log [ID] [--card N] [-f]`** prints one line for each step, with time, task and words, also for a team that is long finished. It reads the steps that are saved anyway.

### LLD-20 Review an existing session or change set

**Review changes** opens from a completed standalone run, a published team result, or the repository change picker. The team creation screen also offers **Review only**. Show the baseline, target, source session, model and planned review passes before Start. A standalone run without retained output can be reviewed by selecting a Git revision or current on-disk changes, with that source labeled explicitly. A running team may expose its last published revision as an advanced option. A review remains attached to that revision.

A review batch owns the source ID, baseline and target snapshot IDs, coverage manifest, policy version, selected model configuration and pass attempts. Implementation teams use the same machinery for task review and final integration review. Each specialist sees the approved diff, applicable acceptance criteria and bounded snapshot context. Passes start with fresh context and write only their reports. Local passes queue one at a time. Eligible cloud passes overlap independently.

```mermaid
sequenceDiagram
  autonumber
  actor P as Product owner
  participant C as Client
  participant T as Teams API
  participant S as Snapshot store
  participant Q as Scheduler
  participant R as Review workers
  P->>C: Review changes from an existing run or team
  C->>T: Resolve source and preview review passes
  T->>S: Resolve owned baseline and target, build bounded manifest
  T-->>C: Source, revisions, coverage, model and review choices
  P->>C: Confirm review plan
  C->>T: Start with expected revision and idempotency key
  T->>Q: Persist batch and independent review attempts
  par Code and architecture
    Q->>R: Read the pinned revision with assigned profiles
    R-->>Q: Findings and coverage
  and Quality and specialist passes
    Q->>R: Read the same revision with assigned profiles
    R-->>Q: Findings and coverage
  end
  Q->>S: Verify evidence against pinned files
  Q-->>C: Report with pass outcomes and an actionable incomplete state
  P->>C: Inspect findings and optionally create a follow-up task
```

| Review pass | What it covers | Evidence or role |
|---|---|---|
| Product and acceptance | Scope, user journeys, acceptance criteria | Read-only assessment. Human owner accepts the result |
| Architecture and compatibility | Boundaries, API contracts, provider and client compatibility | `architect`, read-only |
| Code and maintainability | Correctness, error handling, race conditions, maintainability | `code-reviewer` |
| Test and quality | Regression coverage, edge cases and required checks | Read-only profile and recorded test results |
| Defensive security and privacy | Access control, ownership, data flows, secret exposure, safe defaults | `security-auditor` with defensive read-only policy. Findings focus on remediation |
| Data and migrations | User scoping, schema constraints, query cost, upgrades | SQL profile adapted to SQLite |
| Performance and resource use | Latency, memory, disk, concurrency and usage | Read-only profile and available measurements |
| UX and accessibility | Setup, recovery, keyboard, screen reader, mobile and editor workflows | Read-only profile with browser or human evidence where available |
| Operations and release | Monitoring, recovery, rollback, installers and platforms | `devops-reviewer` and available build evidence |
| Documentation | Instructions, terminology, examples and API documentation | Read-only documentation profile |
| Dependencies and licensing | Manifest and lockfile changes, supplied metadata and open questions | Read-only dependency profile |
| Session activity | Queue time, review coverage, retries and approval handoffs | Owner-scoped audit events, redacted metrics and event IDs |

**Quick** selects code and test coverage. **Recommended** adds passes from deterministic path and change cues and explains each choice. **All** requests every automated pass. The owner can change selection subject to required project checks. Rust applies capabilities independently of role prompts. Review profiles allow bounded repository reads. Shell execution, writes, arbitrary external tools and outbound posts are disabled. An implementation team can link a separately observed test run.

**The goal as a whole.** Each task can be right while the goal is missed. So when a team has more than one task that writes, the pass "Product and acceptance" always runs at the end, with local models too. It gets the points of the goal (LLD-1) and the joined result, and answers for each one: met, not met or unclear, with the place. The result page shows these points first.

### LLD-21 Validate, publish and act on a review

```mermaid
sequenceDiagram
  autonumber
  participant R as Review worker
  participant V as Evidence validator
  participant D as SQLite
  participant G as Result gate
  actor P as Product owner
  R->>V: Structured result for batch and attempt
  alt Valid envelope
    V->>V: Check side, path, revision, range and evidence
    V->>D: Store findings, coverage and verification outcome
  else Truncated, malformed or empty
    V->>R: Request one bounded repair when eligible
    V->>D: Record incomplete outcome if repair fails
  end
  G->>D: Compare required checks and report target with current result
  alt Stale revision or missing required evidence
    G-->>P: Refresh review, retry pass or request permitted exception
  else Required evidence available
    G-->>P: Show report and exact revision for human decision
    P->>G: Accept result or create a linked task
  end
```

- Persist queued, running, clear, findings, partial, failed, skipped and canceled pass outcomes, plus stale report status when the target changes. Clear requires a valid result with explicit coverage. A missing response and an uninspected file stay visible. Retrying a pass creates an attempt on the same pinned revision. Reviewing newer work creates a new batch.
- Findings record pass and attempt, category, severity, confidence, claim, remediation, target identity and an optional side-aware path, range and quote. Verify quotes against the applicable snapshot. Record renames, deletions, binaries, omitted files and truncation in the manifest. Verified evidence confirms the cited text. The conclusion remains a review judgment. Preserve bounded malformed output as untrusted plain text.
- Group findings only when revision, location, category and issue identity agree. Keep provenance and conflicting judgments. Show scope, coverage, unavailable checks and timing. Findings become tasks only through an explicit user action.
- Required deterministic checks must pass on the exact candidate. Required review passes must produce usable results. Show unresolved findings against the project policy before acceptance. A permitted exception records the owner, reason and revision. Folder access, provider policy and exact-action approval always apply.
- Persist review batches, pass attempts and report artifacts under the owning team and user. Reuse relevant parsing from `review.rs` and preserve its standalone review, apply, post and SARIF entry points. Its changed-line validation covers only part of a whole-snapshot review.

### LLD-22 Claim, integrate, and reconcile an attempt

```mermaid
sequenceDiagram
  autonumber
  participant Q as Scheduler
  participant D as SQLite
  participant G as Git snapshot store
  participant A as Agent runner
  participant V as Candidate verifier
  Q->>D: Compare revision, reserve capacity, record attempt and Git intent
  Q->>G: Make isolated copy from pinned baseline
  Q->>A: Launch with attempt ID and frozen permissions
  A-->>Q: Result plus immutable diff identity
  Q->>G: Apply into a disposable integration candidate
  Q->>V: Verify actual conflicts and run approved candidate checks
  alt Candidate passes and expected team head still matches
    Q->>D: Compare attempt generation and publish candidate head
  else Conflict, stale head or failure
    Q->>D: Keep prior head and record recovery reason
  end
  Note over D,G: On restart reconcile journal and refs before allowing a manual resume
```

The coordinator allocates the attempt and run ID before awaits. Compare the owning team, expected board revision, card state, attempt generation and expected parent snapshot when claiming or publishing. Reservations are shared with standalone launchers for the same host resources and released on failure, cancellation and completion. Board WIP, open attempts, provider requests, local model turns and subprocess quotas are separate counters. Waiting for approval can release dispatch capacity while still counting toward the open-attempt cap. The lane is held only for the local turn.

Serialize integration against the canonical Git common directory and journal filesystem operations. Use byte-safe Git I/O or explicitly reject unsupported paths with a recovery action. Verify real unmerged entries after applying the patch. Test a disposable candidate and reject unexplained test mutations. Link check authorization to the candidate, approved argv and capabilities. Compare the destination fingerprint against the Take preview under the daemon repository lock, and detect external changes conservatively. Preserve prior tree, candidate and operation state for repair. Worktree setup and teardown require idempotent operation records, including Windows sharing violations. Boot reconciles the journal, pauses the board and invalidates in-memory approvals. Resume starts a new generation and never replays an approved side effect.

In Continuous mode, only ready work is pulled within the WIP limit. In Rounds mode, the approved goal and membership are revisioned, and Later stays outside current-round completion. A dropped or failed prerequisite leaves dependents explicitly blocked. Scope changes use a fresh revision. Preserve previous round goals, membership, outcomes and acceptance as history. Scrum and Kanban supply workflow patterns. The owner retains product decisions and this first release has one owner per board. [Scrum Guide](https://scrumguides.org/scrum-guide.html) · [Kanban Guide for Scrum Teams](https://www.scrum.org/resources/online-kanban-guide-scrum-teams)

## 7. Data

### 7.1 Tables

Append new entries to `MIGRATIONS`. Current migrations end at 12, so the numbers below are the next free ones today. Take the next free ones when they are built:

| Step | Phase | What |
|---|---|---|
| `schema_13.sql` | 0 | Counts the tokens of all runs |
| `schema_14.sql` | 1 | Boards, rounds, attempts, the journal of git operations, request keys |
| `schema_15.sql` | 2 | Reviews, their passes and findings |

Every read and write goes through `teams.user_id`. References inside a team are composite keys with `team_id`, so SQLite itself refuses a card, note, attempt or finding that points into another team.

```mermaid
erDiagram
  users ||--o{ teams : has
  folders |o--o{ teams : "is used by"
  teams ||--o{ cards : has
  cards ||--o{ card_needs : waits
  cards |o--o{ runs : "is done by"
  teams ||--o{ team_events : tells
  cards ||--o{ card_notes : gets
  teams ||--o{ team_rounds : "is worked in"
  cards ||--o{ card_attempts : "is tried in"
  teams ||--o{ team_operations : "keeps a journal"
  users ||--o{ request_keys : sends
  teams ||--o{ review_batches : "is reviewed in"
  review_batches ||--o{ review_pass_attempts : has
  review_pass_attempts ||--o{ review_findings : finds
  cards |o--o{ review_findings : "comes from"
  teams {
    text id PK
    text user_id FK
    text folder_id FK
    text kind
    text repo
    text name
    text goal
    text state
    text why
    text options
    int rev
    text start_tree
    text team_tree
    text worktree
    int tokens_used
    int tokens_most
    int round
    text base
    text ends_at
    text taken_at
  }
  cards {
    text id PK
    text team_id FK
    int position
    text title
    text detail
    text role
    text paths
    text state
    text why
    text run_id
    int tries
    text worktree
    text start_tree
    text checks
    text points
    text joined_tree
    int round
    text note
    int tainted
  }
  card_notes {
    int id PK
    text team_id FK
    text to_card FK
    text from_card
    text text
    text read_at
  }
  card_needs {
    text team_id FK
    text card_id FK
    text needs_id FK
  }
  team_events {
    int id PK
    text team_id FK
    text card_id
    text kind
    text text
    text time
  }
  team_rounds {
    text team_id PK
    int round PK
    text goal
    text state
    text outcomes
  }
  card_attempts {
    text id PK
    text team_id FK
    text card_id FK
    int n
    text run_id
    text state
    text place
    text parent_tree
    text result_tree
  }
  team_operations {
    int id PK
    text team_id FK
    text attempt_id FK
    text kind
    text state
    text before_tree
    text after_tree
  }
  request_keys {
    text user_id PK
    text key PK
    text body_digest
    text answer
  }
  review_batches {
    text id PK
    text team_id FK
    text source
    text base_tree
    text target_tree
    text state
    text coverage
    text stale_at
  }
  review_pass_attempts {
    text id PK
    text batch_id FK
    text pass
    int n
    text run_id
    text state
  }
  review_findings {
    text id PK
    text batch_id FK
    text attempt_id FK
    text severity
    text path
    text quote
    int verified
    text card_id FK
  }
  runs {
    text id PK
    text card_id
    int input_tokens
    int output_tokens
  }
```

```sql
-- schema_13.sql
ALTER TABLE runs ADD COLUMN input_tokens INTEGER NOT NULL DEFAULT 0;
ALTER TABLE runs ADD COLUMN output_tokens INTEGER NOT NULL DEFAULT 0;
```

```sql
-- schema_14.sql
CREATE TABLE teams(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL, folder TEXT NOT NULL, repo TEXT NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN ('pair','bug','review','feature','own')), name TEXT NOT NULL, goal TEXT NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('planning','failed','ready','running','paused','finished','stopped','taken')),
  why TEXT, options TEXT NOT NULL DEFAULT '{}', rev INTEGER NOT NULL DEFAULT 1,
  base TEXT, start_tree TEXT, team_tree TEXT, worktree TEXT, branch TEXT, round INTEGER NOT NULL DEFAULT 1,
  tokens_used INTEGER NOT NULL DEFAULT 0, tokens_most INTEGER, ends_at TEXT, taken_at TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE INDEX teams_user ON teams(user_id, updated_at DESC);
-- One team at a time works on a repository, also through two folders of it. A review only reads.
CREATE UNIQUE INDEX teams_one ON teams(repo) WHERE kind <> 'review' AND state IN ('planning','running','paused');
CREATE TABLE cards(id TEXT PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, title TEXT NOT NULL, detail TEXT NOT NULL DEFAULT '', role TEXT NOT NULL, model TEXT, effort TEXT,
  paths TEXT NOT NULL DEFAULT '[]', points TEXT NOT NULL DEFAULT '[]', round INTEGER,
  state TEXT NOT NULL CHECK(state IN ('proposed','later','todo','working','asking','checking','review','stuck','done','dropped')),
  why TEXT, run_id TEXT, tries INTEGER NOT NULL DEFAULT 0, worktree TEXT, branch TEXT, start_tree TEXT, joined_tree TEXT,
  checks TEXT NOT NULL DEFAULT '[]', note TEXT, tainted INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, UNIQUE(team_id, id));
CREATE INDEX cards_team ON cards(team_id, position);
CREATE TABLE card_needs(team_id TEXT NOT NULL, card_id TEXT NOT NULL, needs_id TEXT NOT NULL CHECK(needs_id <> card_id),
  PRIMARY KEY(card_id, needs_id),
  FOREIGN KEY(team_id, card_id) REFERENCES cards(team_id, id) ON DELETE CASCADE,
  FOREIGN KEY(team_id, needs_id) REFERENCES cards(team_id, id) ON DELETE CASCADE);
CREATE TABLE team_events(id INTEGER PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
  card_id TEXT, kind TEXT NOT NULL, text TEXT NOT NULL, time TEXT NOT NULL);
CREATE INDEX team_events_team ON team_events(team_id, id);
-- from_card is NULL for a note of the person.
CREATE TABLE card_notes(id INTEGER PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
  to_card TEXT NOT NULL, from_card TEXT, text TEXT NOT NULL, read_at TEXT, time TEXT NOT NULL,
  FOREIGN KEY(team_id, to_card) REFERENCES cards(team_id, id) ON DELETE CASCADE,
  FOREIGN KEY(team_id, from_card) REFERENCES cards(team_id, id) ON DELETE CASCADE);
CREATE INDEX card_notes_to ON card_notes(to_card, id);
-- outcomes: which cards were in the round, and how each one ended.
CREATE TABLE team_rounds(team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE, round INTEGER NOT NULL,
  goal TEXT NOT NULL, state TEXT NOT NULL CHECK(state IN ('open','finished','stopped')), start_tree TEXT, team_tree TEXT,
  tokens_used INTEGER NOT NULL DEFAULT 0, tokens_most INTEGER, outcomes TEXT NOT NULL DEFAULT '[]',
  started_at TEXT NOT NULL, ended_at TEXT, taken_at TEXT, PRIMARY KEY(team_id, round));
CREATE TABLE card_attempts(id TEXT PRIMARY KEY, team_id TEXT NOT NULL, card_id TEXT NOT NULL, n INTEGER NOT NULL, run_id TEXT,
  state TEXT NOT NULL CHECK(state IN ('claimed','running','waiting','done','failed','canceled','lost')), why TEXT,
  place TEXT NOT NULL, tokens_reserved INTEGER NOT NULL DEFAULT 0, parent_tree TEXT, result_tree TEXT,
  created_at TEXT NOT NULL, ended_at TEXT, UNIQUE(team_id, id), UNIQUE(card_id, n),
  FOREIGN KEY(team_id, card_id) REFERENCES cards(team_id, id) ON DELETE CASCADE);
-- Two starts cannot both claim a card.
CREATE UNIQUE INDEX card_attempts_open ON card_attempts(card_id) WHERE state IN ('claimed','running','waiting');
-- Written before git is touched, and closed after it. detail holds paths and digests.
CREATE TABLE team_operations(id INTEGER PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE, attempt_id TEXT,
  kind TEXT NOT NULL CHECK(kind IN ('snapshot','copy','join','take','branch','remove')),
  state TEXT NOT NULL CHECK(state IN ('planned','done','failed','unclear')), before_tree TEXT, after_tree TEXT,
  detail TEXT NOT NULL DEFAULT '{}', created_at TEXT NOT NULL, ended_at TEXT,
  FOREIGN KEY(team_id, attempt_id) REFERENCES card_attempts(team_id, id) ON DELETE CASCADE);
CREATE INDEX team_operations_open ON team_operations(team_id, id) WHERE state IN ('planned','unclear');
CREATE TABLE request_keys(user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, key TEXT NOT NULL, route TEXT NOT NULL,
  body_digest TEXT NOT NULL, status INTEGER, answer TEXT, created_at TEXT NOT NULL, PRIMARY KEY(user_id, key));
ALTER TABLE runs ADD COLUMN card_id TEXT;
CREATE INDEX runs_card ON runs(card_id);
```

```sql
-- schema_15.sql
CREATE TABLE review_batches(id TEXT PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
  source TEXT NOT NULL, base_tree TEXT NOT NULL, target_tree TEXT NOT NULL,
  preset TEXT NOT NULL CHECK(preset IN ('quick','recommended','all','custom')), policy INTEGER NOT NULL, model TEXT NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('queued','running','finished','canceled')), coverage TEXT NOT NULL DEFAULT '{}',
  stale_at TEXT, created_at TEXT NOT NULL, ended_at TEXT, UNIQUE(team_id, id));
CREATE INDEX review_batches_team ON review_batches(team_id, created_at DESC);
-- raw keeps an answer that had the wrong form.
CREATE TABLE review_pass_attempts(id TEXT PRIMARY KEY, team_id TEXT NOT NULL, batch_id TEXT NOT NULL, pass TEXT NOT NULL,
  n INTEGER NOT NULL, required INTEGER NOT NULL DEFAULT 0, run_id TEXT,
  state TEXT NOT NULL CHECK(state IN ('queued','running','clear','findings','partial','failed','skipped','canceled')),
  why TEXT, coverage TEXT NOT NULL DEFAULT '{}', raw TEXT, created_at TEXT NOT NULL, ended_at TEXT,
  UNIQUE(batch_id, pass, n), UNIQUE(team_id, batch_id, id),
  FOREIGN KEY(team_id, batch_id) REFERENCES review_batches(team_id, id) ON DELETE CASCADE);
CREATE UNIQUE INDEX review_pass_open ON review_pass_attempts(batch_id, pass) WHERE state IN ('queued','running');
-- card_id is the task that a person made of the finding.
CREATE TABLE review_findings(id TEXT PRIMARY KEY, team_id TEXT NOT NULL, batch_id TEXT NOT NULL, attempt_id TEXT NOT NULL,
  category TEXT NOT NULL, severity TEXT NOT NULL, confidence TEXT, claim TEXT NOT NULL, remedy TEXT,
  side TEXT CHECK(side IN ('old','new')), path TEXT, line INTEGER, end_line INTEGER, quote TEXT,
  verified INTEGER NOT NULL DEFAULT 0, same_as TEXT, card_id TEXT, created_at TEXT NOT NULL,
  FOREIGN KEY(team_id, batch_id, attempt_id) REFERENCES review_pass_attempts(team_id, batch_id, id) ON DELETE CASCADE,
  FOREIGN KEY(team_id, card_id) REFERENCES cards(team_id, id));
CREATE INDEX review_findings_batch ON review_findings(batch_id);
```

- `rev` goes up in the same transaction as each change of a team or its cards. Clients ask with it (D8), and Start refuses an old one.
- `folder` keeps the path when the permission is removed, so that copies can still be deleted.
- `repo` is the common directory of git, as a real path. Two folders of one repository, or two people with the same one, therefore cannot start two teams on it. The second one gets `409 team_there`, without a word about whose team it is.
- `card_attempts` has one row for each try. `cards.run_id` and `cards.tries` show the newest one. An answer of an older try finds its row closed and changes nothing (LLD-22).
- `team_operations` is the journal. After a restart, each row that is `planned` is compared with git and becomes `done`, `failed` or `unclear`. `unclear` waits for the person.
- `teams` holds the counters of the round at work. When it ends, they go into `team_rounds` together with its goal and outcomes, and begin again.
- `request_keys` gives the same answer to a request that is sent twice. The same key with another body is a `409`. Rows are deleted after 7 days.
- `stale_at` of a review is set in the transaction that publishes a newer result. Its text stays readable.
- `severity` has the values of `review.rs` (**exists**). `same_as` names the finding that says the same, so both sources stay visible.
- `options` holds the kind of team, mode, places, test command, "look at each task", "keep to its own files", "new tasks wait for the next round", web, effort and the folders to bring along.
- `base` is the commit at the start, `joined_tree` the team copy right after this card was joined. Both are needed only for **Make a branch**.
- Each state in use has a private name, `refs/eomara/<team>/<state>`, because `git gc` deletes trees without one (2.2). The names go away with the copies. `git push --mirror` is the one push that sends every name, also these, and the guide says so. When a state still cannot be found, the card is made new from the team copy, and the page says so.

### 7.2 Size

A board of 12 cards is about 20 rows. The steps of the runs are the large part, as today. Reading a board never reads steps.

## 8. API

All routes require an authenticated session. A team of another owner is a 404. Every mutation uses an expected board revision or exact step/action digest, as applicable. Retriable actions such as create, start, retry, apply and finding-to-task also use an owner-scoped idempotency key bound to the request body. A stale response includes a reason and directs clients to reload. Protect team-managed runs from direct public continuation, staging, committing, take and discard routes. Retain authorized read and existing exact-action approval.

Review-only creation uses `POST /api/teams` with a typed owned source and baseline/target selection. Use `POST /api/teams/{id}/reviews` for review batches, `GET /api/teams/{id}/reviews/{batch}` for the report, scoped `POST` actions for pass retry and finding-to-task, and a bounded read-only snapshot diff endpoint for exact before/after content. Batch creation is revision-bound and returns the pinned target. Pass retry preserves this target.

| Review action | Request and response |
|---|---|
| Start a review-only team | `POST /api/teams` with `kind: "review"`, `source: {kind, id, baseline, target}`, `preset`, optional `profiles` and `model`. Returns an editable plan and `rev`. The existing Start route confirms it |
| Review a team result | `POST /api/teams/{id}/reviews` with `rev`, `target_snapshot`, `preset` and optional `profiles`. Returns `202` with `batch_id`, `target_snapshot` and `rev` |
| Read report or evidence | `GET /api/teams/{id}/reviews/{batch}` returns `target_snapshot`, `stale`, `coverage`, pass states and findings. `GET /api/teams/{id}/reviews/{batch}/diff` returns a bounded read-only preview for the pinned source |
| Retry one pass | `POST /api/teams/{id}/reviews/{batch}/passes/{pass}/retry` with `rev`. Returns `202` and a new attempt ID, or `409` if the pass is still active |
| Create a follow-up | `POST /api/teams/{id}/reviews/{batch}/findings/{finding}/task` with `rev`, editable title and intended round. Returns `201` with card ID and the immutable evidence link |

Validate source kind, access and scope in the daemon. Use `400` for invalid selectors, `404` for unknown or foreign objects, `403` for policy denial and `409` for stale revision, missing retained snapshot or changed request under the same idempotency key.

| Route | What it does | Errors |
|---|---|---|
| `GET /api/teams/ready?folder=` | What is missing before a team can start, each with the action that solves it | |
| `GET /api/teams` | All teams, with counts for each column | |
| `GET /api/teams/kinds` | The ready-made teams, the same for every app | |
| `POST /api/teams` | Goal, folder, kind, options. Starts planning, or fills in the ready-made tasks. With `tasks` in place of both | `403 cloud_locked`, `409 team_there` |
| `GET /api/teams/{id}?since=REV` | The board. `204` when nothing changed. Clients must check the status before parsing JSON | |
| `GET /api/teams/{id}/live?card=` | Stream: new revision, and what each agent does (LLD-19) | |
| `GET /api/needs-you` | Everything that waits for the person: questions, results to look at and stuck tasks of all teams, and questions of single tasks | |
| `PATCH /api/teams/{id}` | Name, limits, options. During the work only name and limits | `409 changed` |
| `POST /api/teams/{id}/start` | `{ "rev": 7 }`. Also "Go on" | `409 changed`, `403 expired` |
| `POST /api/teams/{id}/pause`, `/stop` | LLD-9 | |
| `POST /api/teams/{id}/next` | Next round, with the cards for it (LLD-17) | `409` while it runs |
| `POST /api/teams/{id}/cards` | A new task, also during the work | `400 too_many` |
| `PATCH /api/teams/{id}/cards/{card}` | Title, text, points, role, model, effort, paths, needs, position, Later. Only in `proposed`, `later` and `todo` | `409 working` |
| `POST /api/teams/{id}/cards/{card}/accept` | Takes the exact change that was shown, by its digest | `409 stale_change` |
| `POST /api/teams/{id}/cards/{card}/back` | Sends it back with a remark | |
| `POST /api/teams/{id}/cards/{card}/retry`, `/drop`, `/stop` | For stuck tasks, and to stop one that works | |
| `POST /api/teams/{id}/cards/{card}/note` | Writes to the agent (LLD-18) | `409` when the task is done |
| `POST /api/teams/{id}/bring` | LLD-10 | `409` with the files |
| `POST /api/teams/{id}/branch` | Name and messages, as they were shown. Makes the commits (LLD-10) | `409` when the branch exists |
| `DELETE /api/teams/{id}/copies`, `DELETE /api/teams/{id}` | Removes copies, or everything | `409` while it runs |
| `POST /api/agent/runs/{id}/approvals/{step}` | **Exists.** Answers a question | `409 stale_approval` |
| `GET /api/changes?run=` | **Exists.** The change of one card | |

`eomara team approve` and the keys `y` and `n` need no new route. Left-over copies have none on purpose (LLD-10).

Example of a board, shortened:

```json
{
  "id": "0199…", "rev": 42, "name": "Login page", "state": "running",
  "says": "2 tasks are being worked on. 1 needs you: “Add the tests” wants to run npm test.",
  "places": { "used": 2, "of": 3 },
  "tokens": { "used": 412000, "most": 3000000 },
  "cards": [
    { "id": "…", "n": 3, "title": "Add the tests", "role": "test-writer", "column": "needs_you", "state": "asking",
      "needs": [1], "run_id": "…", "says": "Wants to run npm test", "changed": 2, "checks": [] }
  ]
}
```

`says` is written by the engine from the state, never by a model. Every client shows the same sentence. This is the "daily stand-up".

## 9. Security

A team can do nothing that a single agent cannot do today. These rules are enforced in Rust:

| Rule | Where |
|---|---|
| Folder permission and its expiry are checked at tool execution. Revalidate folder and cloud consent before each physical provider send | Existing `act` checks plus LLD-11 admission |
| Approval belongs to one exact action. No "allow all" for a team | `ask_person` (exists) |
| No commit, push or pull request without a question. The team makes commits only after you confirmed **Make a branch**, and never pushes | D4, LLD-10, `repo.rs` (exists) |
| The path of a copy comes only from the engine. A request with `worktree` or `card_id` is refused | `launch` gets an inner argument that no request can fill |
| Notes between cards are untrusted data, shortened, and carry the mark `tainted` on | `rules.rs`, `guard.rs` |
| A tainted card is never joined without a person | LLD-6 |
| Test command: only a person sets it. Program and arguments, no shell | `check.rs`, `tools::run_command` |
| Files with secrets are in no snapshot, no prompt and no report, and are not brought along. Those that were **committed** come into a copy by git, are named before the start, and are taken out unless you want them (LLD-2) | `work.rs`, `tools::is_secret`, snapshot and evidence policy |
| Tasks never run by themselves after a restart | LLD-9 |
| From a phone: board, answers, pause and taking the result. Not: allowing a folder | Same as today |
| Teams are audited: start, pause, join, take, delete | `App::audit` |
| `y` and `n` answer only the question that is open, with the digest of what was shown. Without a terminal, nothing is answered | LLD-4, LLD-13 |
| A left-over copy is deleted only after a question for that one copy. Never by itself, and never by `eomara doctor` | LLD-10 |
| Traces hold no goal, title, path or text | LLD-16, `trace.rs` |
| Notes between agents: untrusted, short, counted, never from a task with text from outside, never an answer to a question | LLD-18 |
| Commits only from **Make a branch**, after the name and the messages were shown | LLD-10 |
| The mode `turbo` is not offered for a team. It would let several agents change package files unseen | `teams/mod.rs` |
| Live words of a model are shown as plain text and are not saved | LLD-19 |
| With "Keep each task to its own files", the real list from git is compared, not only the calls of tools | LLD-3, LLD-6 |
| A lock never tells one account what another one does | LLD-15 |

**Changes in `SECURITY.md`** that belong to the phase that builds them:

- A row "Team of agents" in the table of boundaries.
- **ASI07 changes. The owner allowed it on 25 December 2026** (question 6). The sentence is changed in step 2.6, together with the code, because until then the old one is true. Today: "Agents do not talk to each other". New: "Only in a team, and only through the engine: a short note when a task is done, and up to three notes of 1,000 characters for each task. All count as untrusted. A task that read text from outside can send none. No note can allow an action."
- ASI08 "Cascading failures" gets the limits of LLD-11 and the two corrections at most.
- Known limits: several copies share the folder of git. Worktrees share Git metadata and provide workspace separation. Where the existing command sandbox cannot enforce isolation, commands require explicit approval and a platform-specific capability check.

## 10. What people see

### 10.1 Rules for the design

1. **Three inputs at most** before something useful happens: folder, goal, button. Everything else has a first choice that fits.
2. **Every problem comes with the button that solves it.** Never only an explanation.
3. **The app decides what it can know**: number of places, roles, order, test command. It shows the decision, and it can be changed under Options.
4. **No jargon.** Not: worktree, WIP, sprint, merge, taint, orchestrator. Instead: copy, at once, limit, put together, read from outside.
5. **"Needs you" is the most important place.** Everything else can wait.
6. **Honest about speed and cost**, before the start and not after.
7. **Nothing is lost by a wrong click.** Stop keeps the copies. The folder changes only by "Take".

### 10.2 The first use

The page Agents gets a switch at the top: **One agent | Team**. The first visit to Team:

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ Agents                                              [One agent | Team ]  │
│                                                                          │
│ Give a team a goal                                                       │
│ Several agents split the work, check each other, and show you one result.│
│ Your folder stays as it is until you take it.                            │
│                                                                          │
│ Folder   [ my-shop                    ▾]  ✓ Ready                        │
│                                                                          │
│ ┌──────────────────────────────────────────────────────────────────────┐ │
│ │ Add a login page with tests and a section in the README              │ │
│ └──────────────────────────────────────────────────────────────────────┘ │
│ Team:  (•) Pair   ( ) Fix a bug   ( ) Review only   ( ) Feature     ( ) …│
│        One agent does it, a second one writes the tests.                 │
│                                                                          │
│ ▸ Options   qwen3.5:4b on this Mac, one task at a time                   │
│                                                     [ Show the tasks ]   │
└──────────────────────────────────────────────────────────────────────────┘
```

**When the folder is not ready**, one line appears in place of "Ready", with its button:

| Finding | Line | Button |
|---|---|---|
| No folder is allowed yet | Choose the folder of a project first | Add a folder |
| Read only | Agents may only read here | Allow changes |
| The time is over | The time for this folder is over | Allow for 8 hours |
| No git | A team needs git, so that each agent gets a copy | Set up git here (shows which files it takes) |
| Not the top folder | The project begins one folder higher, in `my-shop` | Allow that folder |
| No commit yet | Git has no first version yet | Save the first version |
| Unsaved changes | You have 3 changes that are not committed | Include them (chosen) or Leave them out |
| Cloud model, folder is locked | This folder stays on this computer | Use a local model, or Allow cloud models |
| Not enough space | The copies need about 2 GB, and 1 GB is free | Show large copies |

For **Review only**, use the short flow below. Keep source and revision visible on the report, including when a newer board revision exists.

```text
Review changes
Source      Team session: Checkout update
Scope       Accepted changes · baseline a13c → result e72d
Passes      Quick | Recommended | All     [Customize]
Runs on     This Mac · 1 pass at a time
Permissions Read project files and review evidence
                                            [Start review]

Review report · result e72d
Needs attention 2       Completed passes 6       Incomplete 1
[Code] [Tests] [Architecture] [All passes]
Finding     Data migration has no rollback check
Evidence    schema_15.sql, line 14 · verified in e72d
Actions     Open evidence   Retry incomplete pass   Create task
```

**Options** are closed. Inside: model, effort, how much agents ask, at once, limit for tokens and time, test command, folders to bring along such as `node_modules`, "Only one test at a time", things that only one test may use, "Let me look at each task", "Keep each task to its own files", new tasks start right away or wait for the next round, web pages.

The line below the teams changes with the choice, so nobody has to guess what a name means. For **Feature** the button says **Make a plan**. When the project has a file `.worktreeinclude`, its entries are suggested as folders to bring along, but never files with secrets.

**How much agents ask.** The first choice depends on what the computer can fence in:

| Where | First choice | What it means |
|---|---|---|
| Mac | **Auto** | Changes and commands run without a question, in the copies and in the sandbox, without network. Your folder is not touched |
| Windows, Linux, or a Mac without the sandbox | **Accept edits** | Changes run without a question. Commands ask, because nothing fences them in |
| Review only, on every system | **Read only** | Reads, and writes a report |

The engine makes this choice from `tools::sandboxed`, so every client shows the same one. The page says in one line what the mode permits before Start, and it can be changed there. **Auto still asks** for network, git commands, files that name packages or start programs, and for every change and command once a task has read text from outside. These are the rules of `act` (**exists**). Turbo is not offered here.

### 10.3 The plan, then the board

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ ‹ Login page                                                             │
│ This is the plan. Change what you like, then start.                      │
│                                                                          │
│  1  Add the form and its page        Software Engineer        ⋮          │
│  2  Check the password on the server Software Engineer        ⋮          │
│  3  Write the tests                  Test Writer   after 1, 2 ⋮          │
│  4  Describe it in the README        Documentation after 1    ⋮          │
│  + Add a task                                                            │
│                                                                          │
│ When is a task done?  [ npm test                  ]  found in the project│
│ On this Mac the tasks run one after the other. A cloud model could do    │
│ 1 and 2 at once, and would send files of this folder to its company.     │
│                                                                          │
│                              [ Run as one task ]   [ Start 4 tasks ]     │
└──────────────────────────────────────────────────────────────────────────┘
```

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ ‹ Login page     ● 1 of 4 done                       [Pause]  [ ⋮ ]      │
│ “Write the tests” needs you. “README” is being worked on.                │
│                                                                          │
│ NEEDS YOU  1         WORKING  1          TO DO  1         DONE  1        │
│ ┌─────────────────┐  ┌────────────────┐  ┌─────────────┐  ┌────────────┐ │
│ │ 3 Write the     │  │ 4 README       │  │ 2 Check the │  │ 1 Form ✓   │ │
│ │   tests         │  │ Documentation  │  │   password  │  │ 3 files    │ │
│ │ Wants to change │  │ Reads src/…    │  │ Next        │  │ Tests ✓    │ │
│ │ package.json    │  │ Step 6         │  │             │  │ Read ✓     │ │
│ │ [Look at it]    │  │                │  │             │  │            │ │
│ └─────────────────┘  └────────────────┘  └─────────────┘  └────────────┘ │
│                                                                          │
│ ▸ What happened      ▸ 412,000 of 3,000,000 tokens                       │
└──────────────────────────────────────────────────────────────────────────┘
```

- "Needs you" is on the left, because reading starts there. When it is empty, it becomes a thin line: "Nothing needs you."
- **Later** is a closed line under To do: "Later, 3 tasks". It opens with a click.
- In the plan, the menu of a task has **Who does it**: role, model and effort. First comes "as the team", which is right for most.
- **+ Add a task** offers the usual ones, ready to use: **Write tests**, **Describe it in the documentation**, **Look at the security**, **Clean up the code**, and an empty one. They come after the tasks that write. So nobody has to know the roles.
- A click on a card opens it at the side:

```text
┌─ 4  Describe it in the README ───────────────────── [Stop this task] [×] ─┐
│ Documentation Writer · qwen3.5:4b · 6 of 20 steps · 18,400 tokens         │
│ ● Writes, 1,240 characters                                                │
│                                                                           │
│ Done when                                                                 │
│  ✓ The README has a section "Login"            README.md, line 41         │
│  ○ The environment variables are listed                                   │
│ Leave alone: src/login.tsx (task 2)                                       │
│                                                                           │
│ [What it does] [Changes 1] [Notes 1]                                      │
│  14:02  Reads src/login.tsx                                               │
│  14:03  Reads README.md                                                   │
│  14:03  ▸ "## Login  The page /login asks for…"                           │
│                                                                           │
│ [ Write to it…                                              ] [ Send ]    │
└───────────────────────────────────────────────────────────────────────────┘
```

- The steps in words **exist** (`says` in `agents.rs`). The line with ● is live (LLD-19). When an agent is quiet for 3 minutes, it says since when.
- Cards can be dragged, and each has a menu with **Move up**, **Move down**, **Put under Later**, **Leave out**. The menu works with the keyboard and a screen reader.
- Moves of cards are read out once ("Task 1 is done"), and not each step. With reduced motion there is no animation.
- With **Single keys** on, `y` and `n` answer the open question (LLD-4). The buttons then read **Allow once (Y)** and **Refuse (N)**. After an answer, the next question is offered with a button and does not open by itself.

**Everything that needs you, in one place.** The tab **Agents** has a number, as **More** has one for unread notes. Above the tasks stands one list over all teams and single tasks, with the oldest first:

```text
Needs you  3
 Login page      3 Write the tests      wants to change package.json   [Look at it]
 Invoices        1 Discount             finished, look at the change   [Look at it]
 One agent       Rename the module      wants to run npm test          [Look at it]
```

Nothing opens by itself and no window jumps in front of the work. The same list is behind `eomara team approve --all`, the status bar of VS Code and the line in the menu bar of the desktop app.

**At the end:**

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ ‹ Login page     ✓ Finished                                              │
│ 4 tasks are done. 9 files changed. npm test passes with all of them.     │
│                                                                          │
│ What you asked for                                                       │
│  ✓ A login page                               src/login.tsx, line 12     │
│  ✓ A wrong password shows an error            src/server.ts, line 40     │
│  ? A section in the README                    unclear      [Look at it]  │
│                                                                          │
│ [All changes] [By task]                                                  │
│  src/login.tsx    new     +84                                            │
│  src/server.ts    changed +31 −4                                         │
│  …                                                                       │
│                                                                          │
│ [Next round, 2 tasks] [Make a branch] [Report 1] [ Take into my folder ] │
│ Nothing is committed. You can still look at everything there.            │
└──────────────────────────────────────────────────────────────────────────┘
```

### 10.4 Phone

```text
┌───────────────────────────┐
│ ‹ Login page        Pause │
│ 1 of 4 done               │
│ [Needs you 1][Work 1][…]  │
│ ┌───────────────────────┐ │
│ │ 3 Write the tests     │ │
│ │ Wants to change       │ │
│ │ package.json          │ │
│ │ + "vitest": "^3.0.0"  │ │
│ │ [Refuse]  [Allow once]│ │
│ └───────────────────────┘ │
│ Nothing else needs you.   │
│                           │
│  Chats Create Agents …    │
└───────────────────────────┘
```

The page opens at "Needs you" when something is there, otherwise at "Working". Buttons are at least 44 points high. The Mac has to be awake: with the setting "awake" the engine keeps it so as long as a team runs.

### 10.5 Command line and terminal app

```text
$ eomara team "Add a login page with tests"
Plan for my-shop (qwen3.5:4b, one task at a time)
  1  Add the form and its page          engineer
  2  Check the password on the server   engineer
  3  Write the tests                    test-writer   after 1, 2
Done when: npm test
Start? [y/N/e to edit]
```

| Command | What it does |
|---|---|
| `eomara team "GOAL"` | Plan, start and watch. Ctrl-C ends only the watching, and says so |
| `--team pair`, `bug`, `review`, `feature` | A ready-made team. `eomara team kinds` lists them |
| `eomara team review [SOURCE]` | Short form of `--team review`. Reviews a run, a result of a team or a Git revision, and writes only a report. Without a source, the changes in this folder. `--passes quick`, `recommended` or `all` |
| `eomara team report [ID]` | Shows the report again, with its revision and what could not be checked |
| `--plan-only` | Shows the tasks and starts nothing |
| `eomara team log [ID] [--card N] [-f]` | What each agent did, one line for each step. `-f` goes on |
| `eomara team tell N "TEXT"`, `stop --card N` | Writes to the agent of task N, or stops only this task |
| `eomara team next [ID]`, `branch [ID]` | Next round. A branch with one commit for each task, after a question |
| `eomara team list`, `show [ID]`, `watch [ID]` | Look. Without an id, the newest team of this folder |
| `eomara team start`, `pause`, `stop [ID]` | LLD-9 |
| `eomara team add "TASK" --role R --after 1,2` | One more task |
| `eomara team take [ID]` | Takes the result into the folder |
| `eomara team approve [ID]` | Answers what waits, one after the other: `y`, `n`, `s` for later, `q` to end |
| `eomara team clean [ID]` | Deletes copies, after a question |
| `eomara team clean --left` | Shows copies that belong to no board any more, and asks for each one |
| `--tasks FILE` | Each line is a task. No plan by a model |
| `--at-once N`, `--limit TOKENS`, `--until 2h`, `--model`, `--effort`, `--mode`, `--check "npm test"` | Options. Without `--mode`, the first choice of 10.2 |
| `--json`, `--yes` | For scripts. Exit code: 0 finished, 1 error, 2 the plan waits, 3 a question waits, 4 paused by a limit |

```text
$ eomara team approve
Login page: 2 questions, 1 change to look at

1 of 3   Task 3, Write the tests (test-writer)
Wants to change package.json. It names packages that are installed.
  + "vitest": "^3.0.0"
Allow this once? [y/n/s/q] y
Allowed.
```

In `eomara chat`: `/team GOAL` and `/team` for the board. Tab changes between chat and board, arrows choose a task, Return opens it, `y` and `n` answer. From 100 columns on, the tasks are on the left and the steps of the chosen one on the right. Below that, one of the two.

### 10.6 VS Code

```text
EOMARA AI
▾ CHAT
▾ TEAM   Login page, 1 of 4 done
  ▾ Needs you (1)
      ⚠ Write the tests          package.json
  ▾ Working (1)
      ↻ README                   step 6
  ▸ To do (1)
  ▸ Done (1)
  [Pause]  [Open the board]
```

Commands: **Give a Team a Goal**, **Take the Result of the Team**, **Open the Board**. The number on the icon is what needs you. The status bar says "Team: 2 working, 1 needs you", and a click offers the questions as a list. The plan is changed on the page of the web app inside the editor (`eomara.app` **exists**), so there is no second editor for plans.

### 10.7 When something goes wrong

| What happened | What the card says | Buttons |
|---|---|---|
| Tests fail after two corrections | The tests still fail: "expected 200, got 401" | Look, Try again, Say what to do, Leave out |
| Conflict again after a second try | Another task changed the same lines in `server.ts` | Try again, Keep this version, Leave out |
| Works alone, not with the others | The tests pass alone, but not together with task 2 | Look, Try again |
| All steps used | It needed more steps than it had | Go on with more steps, Split the task |
| Same thing asked three times | It got stuck in a loop | Try again, Another model |
| Provider busy | Claude is busy. It tries again at 14:20 | Use another model |
| Key missing or wrong | The key for Claude was refused. The team is paused | Open the keys |
| Ollama is not there | The local model does not answer. The team is paused | Try again, How to start it |
| The time of the folder is over | The team is paused | Allow for 8 hours |
| The engine was restarted | The team is paused. Nothing is lost | Go on |
| A needed task was left out | Task 3 needs task 1, which was left out | Start it anyway, Leave it out too |
| Tests fail before the start | `npm test` fails already, before the team did anything | Repair it first, Go on without tests, Another command |
| An agent is quiet | Quiet since 14:02 | Look, Write to it, Stop this task |
| An answer had the wrong form | The report could not be read into a list. This is its text | Try again, Go on with this |

### 10.8 The guide

One page in the guide of the app with three pictures: goal, board, result. A hint appears on the page Agents after a goal that has several parts ("This looks like several tasks. Try a team"), once, and never again after it was closed.

## 11. Side effects on the existing system

### 11.1 What changes for existing parts

| Part | Effect | What to do |
|---|---|---|
| `agents.rs`, limit of 4 | Today review and Pilot registrations affect the coding-agent launch count, while their own entry points enforce different policies | Keep the existing standalone admission policy. Give teams a bounded pool and share atomic host reservations across launchers. Review and Pilot each retain their own entry-point policies |
| `agents.rs`, end of a question after 30 minutes | A task would die while the owner is away | The time becomes an argument: 30 minutes for a single run, as today, and 24 hours for a card. It is used for the wait and for `expires_at`, so that every client shows the right time. After that the action is shown as expired. **Go on** asks again, with a fresh preview (LLD-4) |
| `agents.rs`, `list` | Loads 50 runs with all steps, every 3 seconds. Cards would push out the tasks of the person | Only runs without a `card_id`. The board has its own light query |
| `agents.rs`, `drive` | A note for each run that ends | Not for cards. The team tells it (LLD-14) |
| `agents.rs`, `launch` | Takes its place from the request | An inner argument with place, start state and card. The route never fills it |
| `work.rs`, `bring` and `discard` | Work with one run | Reuse byte-safe patch primitives. The team join stages and tests a private candidate. The existing user-facing bring updates the user folder |
| `app.rs`, start | Halts all open runs | Also pauses teams and moves cards to `todo` (LLD-9) |
| `updates.rs`, `busy` | Looks only at running runs. Between two cards none runs, and an update could start | Also ask whether a team is `running` |
| `serve.rs`, end | Cancels runs | First pause the teams, otherwise the coordinator starts the next card while the engine ends |
| `awake.rs` | Held for each run | Reuse the existing opt-in keep-awake setting |
| `data.rs`, export | Lists its tables by hand | Add all tables of `schema_14.sql` and `schema_15.sql` but `request_keys` |
| `data.rs`, `account_delete` | **Exists already:** deletes only rows. Copies on the disk stay | Remove the copies first. This also helps single tasks |
| `agents.rs`, `folder_delete` | **Exists already:** without the permission, a copy can no longer be deleted (`discard` asks for the folder) | Deleting a copy needs no permission for the folder, only the owner of the copy |
| `prefs.rs`, `report` | Counts runs, not their tokens | Show the new counts |
| `alerts.ts`, `PLACES` | Knows `agent_run`, `review`, `jobs` | Add `team` |
| `app.ts`, `routeOf` | `/app/agents` has no second part | Add `team` and an id |
| VS Code, CLI, terminal app | Older clients do not know teams | They go on as before. No route changes its answer |
| `shell/keys.ts` | `n` alone opens a new chat | The open question takes its keys first (LLD-4). Nothing changes elsewhere |
| `doctor.rs` | Does not look at copies | One more line (LLD-10). It also finds copies that single tasks left behind |
| `trace.rs`, `launch` | A run begins its own trace | It takes the parent over when there is one. Single tasks look as before |
| `agents.rs`, `steps` | Throws the pieces of text away, and hears nothing during a run | Hands them to the live state, and looks into an inbox before each turn. Single tasks can get both later |
| `shell/Navigation.tsx` | Only **More** has a number | **Agents** gets one too |
| Connections of the browser | Each chat that writes holds one of about 6 | One more for a visible board, closed when the page is hidden |
| `data/teams.json` | New | Read like `roles.json`, and checked by a test: every role exists, no circle |
| Names of git in the project | New: `refs/eomara/…` | Go away with the copies. `eomara doctor` counts those that were left over |
| Fake model of the API tests | One queue of answers for all | With several runs at once the order is by chance. It needs answers by the text of the request |

### 11.2 A finding that also concerns single tasks

The measurement in 2.2 applies to today's app: several local tasks "side by side" take turns at every step and lose time with each change. The local place of LLD-8 can serve single tasks too: a second local task then says "Starts after the first one". This changes how the app behaves today, so it is a decision for the owner (question 3 in section 14).

### 11.3 Effects on the computer

| Effect | Size | What to do |
|---|---|---|
| Space | A copy holds all tracked files. Ignored folders come on top | Clone with `cp -c` on APFS and `--reflink=auto` on Linux, which takes almost no space at first. Check free space before the start. Show the size |
| Dependencies are missing in a copy | Git leaves out `node_modules`, `target`, `.venv`. Tests then fail for the wrong reason | Offer to bring these folders along. Never files with secrets |
| Processor | 3 agents that run tests at once can slow the computer | At most 2 commands of teams at once, 1 below 8 cores. The time limit of a command starts when it runs, not while it waits |
| Temporary files | All commands get the same `TMPDIR` today. Two tests that write the same file there disturb each other | Each copy gets a folder of its own as `TMPDIR` |
| Ports, test browser, Docker | Two tests want the same one | Locks for commands (LLD-15) |
| Branches | Each copy has a branch, `eomara/…` | Deleted with the copy, as today |
| Windows holds files of a program that just ended | A copy cannot be removed | Three tries, after 1, 2 and 4 seconds. Then it is left over, and `eomara doctor` names it |
| Submodules and large files (LFS) | A worktree does not fill them | The first version says that it does not support them, and offers a single task |

## 12. Tests

Rule of the project: every fix has a test that fails without it, and no test calls a real cloud or needs a key.

### 12.1 Unit tests, beside the code

| File | What is tested |
|---|---|
| `teams/rules.rs` | Order, eligible dependencies, overlapping paths, capacity, cycle rejection, pause and fairness. **For 500 made-up boards:** admission never exceeds capacity, prerequisites precede dependents, and boards either finish or expose an explicit blocked state |
| `teams/plan.rs` | Each rule of LLD-1, plans with nonsense, too many tasks, paths outside, two attempts, one chain becomes "one task" |
| `teams/join.rs` | The table of section 2.2, with real git: different lines, same line, **the check that says yes to a conflict**, roll back, new and deleted files, binary files, names with spaces and other letters, secrets left out, no new commit |
| `teams/check.rs` | Exit codes, corrections, no command, nothing changed, time limit |
| `teams/shared.rs` | Which command needs what, all or none, nobody passes, given back after an end, an error and a stop. **1,000 made-up orders of 6 commands:** never two with the same thing, and all of them end |
| `doctor.rs` | A copy without a row is found. One with a row, a young one, and one in a database without `teams` are not. Nothing on the disk changes |
| `trace.rs` | A run in a card belongs to its trace. A goal, title and path with a marked word are in no span |

### 12.2 API tests, `crates/eomara-core/tests/teams.rs`

A new file, because `api.rs` has 8,690 lines. The fake model gets answers by the text of the request.

| Test | Proves |
|---|---|
| `a_goal_becomes_a_board_and_a_result` | The whole way, and the folder is untouched until it is taken |
| `a_team_makes_no_commit` | D4, in every mode |
| `two_tasks_change_one_file_and_both_stay` | LLD-6 |
| `a_conflict_is_done_again_and_then_asks` | LLD-7 |
| `a_result_that_breaks_the_others_is_rolled_back` | LLD-6, tests in the team copy |
| `a_local_team_keeps_the_model_for_one_task` | LLD-8: the fake model sees AAAABBBB and not ABABABAB |
| `a_chat_is_answered_while_a_team_works` | The lane stays free between turns |
| `a_question_frees_the_place` | LLD-4 |
| `a_question_of_a_card_waits_24_hours` | LLD-4: with a clock of the test. A single run still ends after 30 minutes, and an expired yes does nothing |
| `a_yes_from_another_app_counts_once` | LLD-4, second answer gets 409 |
| `an_old_plan_does_not_start` | LLD-2, revision |
| `after_a_restart_nothing_starts_by_itself` | LLD-9, with the same database opened twice |
| `the_limit_stops_before_the_next_turn` | LLD-11 |
| `a_busy_provider_takes_a_place_away` | LLD-11 |
| `a_team_leaves_room_for_the_person` | Team claims respect shared host capacity and retain admission headroom for standalone work |
| `a_note_from_outside_marks_the_next_task` | `tainted` goes on, and joining waits for a person |
| `a_request_cannot_name_a_place` | `worktree` and `card_id` in a request are refused |
| `the_end_of_a_folder_permission_pauses_the_team` | Rights |
| `a_team_of_somebody_else_is_not_there` | 404 for each route |
| `an_update_waits_for_a_team` | `updates::busy` |
| `an_account_takes_its_copies_along` | Clean-up |
| `two_tests_with_a_browser_wait_for_each_other` | LLD-15, and the card says what it waits for |
| `a_stopped_task_gives_the_browser_back` | LLD-15 |
| `waiting_does_not_use_up_the_time_of_a_command` | LLD-15 |
| `a_wait_does_not_name_the_task_of_somebody_else` | LLD-15, two accounts |
| `tasks_for_the_loaded_model_go_first_but_not_forever` | LLD-2 |
| `the_second_of_a_pair_sees_the_work_of_the_first` | LLD-1, F4. The mistake of the second draft |
| `tests_that_fail_before_the_start_pause_the_team` | LLD-2 |
| `an_unclear_point_waits_for_a_person` | LLD-5 |
| `a_command_cannot_leave_the_files_of_its_task_unseen` | LLD-3: strict, and the file is written by a command |
| `a_new_task_waits_for_the_next_round` | LLD-17, both choices |
| `a_round_after_taking_starts_from_the_folder` | LLD-17 |
| `a_note_of_the_person_reaches_a_task_at_work` | LLD-18 |
| `a_task_with_text_from_outside_sends_no_notes` | LLD-18 |
| `a_note_allows_nothing` | LLD-18: "yes, do it" from another agent leaves the question open |
| `auto_is_the_first_choice_only_with_a_sandbox` | 10.2: Auto with a sandbox, Accept edits without, Read only for a review. A command with network still asks in Auto |
| `the_stream_tells_the_revision_after_a_break` | LLD-19 |
| `an_answer_in_the_wrong_form_is_not_lost` | LLD-20, for plan, reader and report |
| `a_finding_starts_nothing` | LLD-20 |
| `specialists_share_one_revision` | Existing session review fans out with a single immutable baseline and target. Unavailable and skipped coverage is visible |
| `stale_review_cannot_clear_a_new_result` | Report and gate are revision-bound and evidence supports deleted files by old-side reference |
| `two_starts_claim_one_attempt` | Concurrent claims, canceled reservations and stale callback generations |
| `crash_after_candidate_ref_before_publish` | Git/SQLite reconciliation leaves the accepted head safe and requires explicit resume |
| `managed_run_rejects_legacy_mutations` | Public continuation, bring, discard, stage and commit cannot bypass Teams |
| `revoked_cloud_access_blocks_retry` | Revalidate after backoff and deny outbound send |
| `parallel_requests_cannot_overspend_budget` | Physical requests consume atomic reservations. Incomplete usage leaves uncertainty visible |
| `a_branch_has_one_commit_for_each_task` | LLD-10, and none before the person confirms |
| `states_live_through_git_gc` | 2.2, with `--prune=now` |
| `two_starts_at_once_take_one_place` | LLD-2, for single tasks. Should fail today |
| `committed_secrets_are_named_and_taken_out` | LLD-2, and the patch does not delete them from the project |
| `a_correction_names_files_nobody_asked_for` | LLD-5 |
| `the_goal_is_checked_on_the_joined_result` | LLD-20, F27 |
| `a_test_that_outlived_a_crash_keeps_its_lock` | LLD-15 |
| `nothing_points_into_another_team` | 7.1: a need, note, attempt or finding with a card of another team is refused by the database |

### 12.3 In the browser, `packages/ui/e2e/team.spec.ts`

On phone and desktop size, as all others: first use from the empty page, each line of "not ready" with its button, change the plan, answer a question, result, take it, texts for errors, everything with the keyboard only, no sideways scrolling, four themes.

The board is open beside three chats that write, and all of them go on. A quiet agent is shown.

For the keys: `y` and `n` do nothing when Single keys is off, while a text is written, and in the first half second. Held down, `y` allows one action and not two. `n` outside a question still opens a new chat.

### 12.4 Other clients and systems

| What | How |
|---|---|
| VS Code | `npm test` in a real VS Code: list, number, diff, answer |
| Command line | Commands without a terminal, exit codes, `--json`. `team approve` without a terminal answers nothing, and `team clean --left` deletes nothing |
| Terminal app | Drawing the board at 80 and 200 columns |
| Windows | `cargo test` in `installers.yml`, which runs already. Long paths and open files when a copy is removed |
| Real local model | `qwen3.5:4b` and a larger one, on three made-up projects: is the plan usable, how often do corrections help? By hand, as the project rules ask for prompts |
| Real cloud model | Only the owner can do this, with a key and a small limit |

Run the existing checks in a throwaway environment. Browser, daemon, extension host and packaged app must each point at that test environment.

```bash
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
export EOMARA_DATA="$(mktemp -d)"
export EOMARA_PORT=15310
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
(cd packages/ui && npm ci --ignore-scripts && npm test && npm run build && npm run e2e)
(cd apps/vscode && npm test)
```

### 12.5 Is it any good?

A team that works technically can still be useless. Before phase 3 begins, ten small goals on three made-up projects are run three times: as one task with "Plan, work, check", as a Pair, and as a team with a plan. Notes between agents are measured with and without. If they do not lower the number of conflicts or corrections, the owner is asked whether `tell_team` stays.

| Number | Go on when |
|---|---|
| Goals reached (tests pass) | The team is not worse than one task |
| Time with a cloud model | Clearly shorter where two or more tasks do not need each other |
| Tokens | At most 2.5 times those of one task |
| Questions to the person | At most 1 for each task on a Mac |
| Plans used without a change | At least 6 of 10 with a large model. For the small one, the number is only noted |

If these are not reached, the board stays as a queue for tasks that the person writes, and the plan by a model is left out. That is useful too.

## 13. Implementation plan

Each phase is a branch and a pull request of its own, can be used by itself, and leaves the app working. Size compares the phases with each other: S, M, L.

### Phase 0: decisions and numbers (S)

| # | Step | Done when |
|---|---|---|
| 0.1 | Joining without commits, and the cost of taking turns | Repeat the recorded experiments (2.2) with disposable fixtures on the supported systems |
| 0.2 | Record the release defaults and the decisions of the owner | **Done**, section 14 |
| 0.3 | Count the tokens of runs (`schema_13.sql`), show them under Usage | Numbers for ten real tasks. Sets the first limit of LLD-11 |
| 0.4 | Repair on the way: copies stay after deleting an account or a folder | A test for each |
| 0.5 | `eomara doctor` names left-over copies, their place and size (`doctor.rs`) | Also useful without teams |
| 0.6 | Single local tasks run one after the other: the local place of LLD-8, first for normal runs (`agents.rs`, `llm.rs`) | Two local tasks started together: the second waits and says so, a chat still gets in between, and cloud tasks are not held up. A test for each |
| 0.7 | Repair on the way: the place for a run is taken when it is counted (LLD-2) | `two_starts_at_once_take_one_place` |

### Phase 1: the board in the engine and on the command line (L)

| # | Step | Files |
|---|---|---|
| 1.1 | Append board, rounds, attempts, journal and request-key migrations. Add snapshot and revision contracts | `db.rs`, `data/schema_14.sql`, `teams/mod.rs`, `server.rs` |
| 1.2 | `next`, with its 500 boards, the loaded model first, Later and rounds, order of joining | `teams/rules.rs` |
| 1.3 | Copies, snapshots with private names, joining, roll back, tries on Windows | `teams/join.rs`, `work.rs` |
| 1.4 | Private launch arguments, atomic capacity, 24 hours for the question of a card, managed-run route guards and coalesced notifications | `agents.rs`, `work.rs` |
| 1.5 | Coordinator, places, pause, stop, restart, limits | `teams/drive.rs`, `app.rs`, `serve.rs`, `updates.rs`, `awake.rs` |
| 1.6 | `eomara team --tasks FILE`, `--team pair` and `bug`, list, watch, log, approve, next, take, clean, clean --left | `eomara-daemon/src/team.rs` |
| 1.7 | Export, audit, `SECURITY.md` | `data.rs` |
| 1.8 | Times for cards, places, waiting for a person, joining | `trace.rs`, `teams/drive.rs`, `agents.rs` |

**Done when** a written list of tasks runs to its result on the command line, all tests of 12.2 without planning and checking pass, also on Windows, and a real `qwen3.5:4b` finished one board.

### Phase 2: plan, check, correct, talk (L)

| # | Step | Files |
|---|---|---|
| 2.1 | Deliver a static review-only preset with CLI and browser visibility, then bounded model planning and acceptance criteria | `teams/plan.rs`, `teams/check.rs` |
| 2.2 | Tests before the first task, test command, reader that answers each point, two small corrections, tests in the team copy, the goal as a whole | `teams/check.rs` |
| 2.3 | Notes at the end of a task, borders for paths, soft and strict, hint for the same file | `agents.rs`, `teams/rules.rs` |
| 2.4 | Ready check, git setup, ignored folders, own `TMPDIR`, limit for commands | `teams/join.rs`, `tools.rs` |
| 2.5 | Locks for shared things, their times | `teams/shared.rs`, `agents.rs`, `teams/check.rs` |
| 2.6 | Notes from the person, `tell_team`, the new sentence for ASI07 in `SECURITY.md` | `agents.rs`, `teams/drive.rs` |
| 2.7 | Review-only sessions, snapshot evidence, presets, report and pass retry | `data/schema_15.sql`, `teams/check.rs`, `review.rs`, `data/teams.json`, CLI and minimal browser view |
| 2.8 | The comparison of 12.5 | Result in this document |

**Done when** `eomara team "GOAL"` works from goal to result and `eomara team review` opens the same revision-bound report as a minimal browser view. Deliver static review profiles and the existing-session review path before model planning and optional notes. Gate a build result on exact candidate evidence. Record the quality comparison in 12.5.

### Phase 3: web app, PWA and desktop (L)

| # | Step | Files |
|---|---|---|
| 3.1 | Switch, first use, ready-made teams, ready lines | `features/team/Start.tsx`, `Agents.tsx` |
| 3.2 | Plan to change | `features/team/Plan.tsx` |
| 3.3 | Board with Later and rounds, card at the side with points and notes, result, report | `features/team/Board.tsx`, `Card.tsx`, `Result.tsx`, `state/team.ts` |
| 3.4 | Phone layout, keyboard with `y` and `n`, screen reader, themes | `styles.css`, `features/team/Card.tsx`, `shell/keys.ts` |
| 3.5 | One note for a team, its place | `teams/drive.rs`, `alerts.ts`, `app.ts` |
| 3.6 | Use the shared UI in the packaged desktop shell. Add opt-in tray status and an opaque deep link after parity | `apps/desktop/src-tauri/src/main.rs` |
| 3.7 | Live view, warning for a quiet agent | `teams/mod.rs`, `agents.rs`, `state/team.ts` |
| 3.8 | Number on Agents and one list of what needs you | `Navigation.tsx`, `Agents.tsx`, `teams/mod.rs` |
| 3.9 | Guide, browser tests | `guideData.ts`, `e2e/team.spec.ts` |

**Done when** somebody who has not seen it before gets from the empty page to a result without help. Watch one person, and repair what made them stop.

### Phase 4: VS Code and terminal app (M)

| # | Step | Files |
|---|---|---|
| 4.1 | List, number, status bar, commands, diff, answers | `apps/vscode/src/team.ts`, `package.json` |
| 4.2 | `/team` and the board | `tui.rs` |

### Phase 5: finishing (S)

| # | Step |
|---|---|
| 5.1 | **Make a branch** with one commit for each task. A pull request from it, through the role `github-engineer` and its questions |
| 5.2 | "What held us up" at the end: waiting time, corrections, conflicts, from the database |
| 5.3 | Diagrams for `docs/architecture/source/05-agents.txt`, `parts.txt`, README, GIF, `docs/STATUS.md` |

**Later, not planned:** teams that start at a planned time, other providers for each role by rules, several folders in one team, a port of its own for each copy (`PORT`) for projects that read it, so that their tests need no lock.

### Order, and how to go back

```mermaid
flowchart LR
  p0["0 Decisions and numbers"] --> p1["1 Engine and command line"]
  p1 --> p2["2 Plan and check"]
  p2 --> gate{"Better than one agent?"}
  gate -->|yes| p3["3 Web, PWA, desktop"]
  gate -->|no| q["Keep the queue, leave out the plan"]
  p3 --> p4["4 VS Code, terminal app"]
  p3 --> p5["5 Finishing"]
```

- Until phase 3 is finished, new teams require `EOMARA_TEAMS=1`. Turning it off blocks new claims and permits authenticated access to existing results, stop, export and cleanup.
- Retain additive migrations. Verify the supported rollback binary against a migrated copy before release. A feature toggle is the first rollback path.
- Switching teams off leaves boards and copies in place, and the results can still be taken with git.

### What was built differently

| Planned | Built | Why |
|---|---|---|
| Tables for attempts, operations and request keys | None of them. `runs.card_id` names the task of each try, and the state of a task says what was cut off | Every step of the coordinator can be done again: a copy that is half made is made again, and a join begins by putting the team copy back. The journal would hold the same facts twice |
| The next version of a board by `since=REV` | By `since=MARK`, a digest of the whole board | Steps of agents change the board without a new revision, so none can be missed. `rev` still guards changes of the plan |
| `EOMARA_TEAMS=1` until phase 3 | No switch | All phases come out in one release |
| Going on through `parent` | The same copy, with a list of what was changed and the last answer | The parent chain repeats the first task with each round, and small models lose their way in it |
| Tables for tries of a review pass and for its findings, apart from the team | A review belongs to a team, also when it looks at a folder: that is a team of the kind `review` without tasks. A new try is a new row of the pass | One list, one address and one way to stop for everything |
| Findings that name a wrong line are marked | The words of the line count and the number does not. A finding without the exact words of a new line is dropped, and the report counts it | Models count lines badly but copy text well |
| Free ports and a folder for temporary files for each copy, a search for tests left over after a crash, a check of the space on the disk | Not built | Shared things are locked in memory, and commands without network cannot open a port. The rest waits until somebody needs it |
| A copy of the team until the result is taken | It goes when the round has ended | Git keeps the state under `refs/eomara/`, so the result can be taken without it |
| A stream of events for the board | The page asks about once a second while a team works, every 5 seconds when it rests, and every 10 when nobody looks. The mark makes the answer short when nothing changed. What a model writes is in memory (`live.rs`) | A lost connection needs no code of its own, a phone that wakes up is right at once, and one request replaces a stream for each open page |
| "Needs you" shows tasks and questions | It also shows a paused team with a cause, such as a missing key | Otherwise a team stands still and nobody knows |
| A question in VS Code as two sides of a file | The question opens as one text with + and -, as the engine wrote it. A finished task and the result open with both sides of each file | The question is answered for exactly the text that was shown |
| Sending a task back with a key in the terminal | `n` begins the command `/team back N` in the chat | It needs words, and the chat has the place for them |
| The order of tasks as the model says it | A task that names a file which another task makes begins after that one, also when the model forgot it | With `qwen3.5:9b`, tests were written beside the file that they test, and could only fail |
| An agent that repeats itself needs the person | Only when it changed nothing, or when no second agent reads changes. Else what it made is checked like any other change | Small models often do the work and then try it again and again |
| **Make a branch** and "What held us up" in every app | In the web app, the desktop window and on the command line. In VS Code and the terminal app the result is only taken | Both open the web app or the command line with one step, and the words of commits need room |
| The hint "This looks like several tasks" on the page of one agent | Not built. The switch One agent and Team is above the form | A guess from the words was wrong too often to help |

## 14. Risks and open questions

| Risk | How likely | What limits it |
|---|---|---|
| Small local models make poor plans | High | Rules in Rust, tasks written by hand, the comparison of 12.5 |
| The person expects a local team to be fast | High | Said before the start, on the page of the plan |
| Cost of cloud models | Medium | Limit from the start, three failures pause, tokens are shown |
| Too many questions | Medium | Auto in the sandbox on a Mac. On Windows and Linux it stays a weakness until there is a sandbox |
| Changes that fit together as text but not in meaning | Medium | Tests in the team copy, one look at the whole at the end |
| Space on the disk | Medium | Clones, a check before the start, clean-up |
| The engine does not see that a test needs a port or a browser | Medium | The switch "Only one test at a time", two corrections, then the card asks (LLD-15) |
| Too many choices for a feature that should be simple | Medium | Every option has a first choice and is closed. Watch one person (phase 3) and take away what nobody touched |
| Notes between agents bring more noise than use | Medium | Three for each task, measured in 12.5. If they do not help, the owner decides again |
| Phase 2 became larger through notes and the report | High | 2.6 and 2.7 can move behind phase 3. The comparison in 2.8 then runs without notes, and they are measured when they are built |
| `git` before 2.32 or so acts differently with `--3way` and `--index` | Low | `eomara doctor` and the ready check look at the version. The lowest one is found in phase 1 by trying |

**Questions for the owner.** All six are decided, and this document follows the answers.

| # | Question | Decision |
|---|---|---|
| 1 | Should good results be joined in the team copy without a click for each? | **Decided on 25 December 2026: yes.** You still look at the whole, and your folder changes only by your click |
| 2 | Should a team begin with Auto on a Mac? | **Decided on 25 December 2026: yes.** Windows and Linux begin with Accept edits, reviews with Read only |
| 3 | Should single local tasks also run one after the other, because taking turns is slower? | **Decided on 25 December 2026: yes.** It is a small change of its own before this feature |
| 4 | How many cloud tasks at once at first? | **Decided on 25 December 2026: 3** |
| 5 | Is a plan by a model required for the first version, or are written tasks enough? | **Decided on 25 December 2026:** written tasks first (phase 1), the plan by a model second (phase 2) |
| 6 | May agents of a team leave each other short notes? This changes the sentence under ASI07 in `SECURITY.md` | **Decided on 25 December 2026: yes**, in the narrow form of LLD-18 |


## 15. Architecture review

| Discipline | Release finding | Exit evidence |
|---|---|---|
| Product and delivery | **P0.** An existing session needs a direct review action and a revision-bound result. Corporate roles describe responsibilities within a single owner’s daemon. | Run Review changes from a completed session, inspect All passes, and send one finding to Later |
| Architecture and concurrency | **P0.** Existing launch admission can race across awaits. Board limits alone cannot enforce host or provider capacity. | Two clients race Start, two boards contend with standalone launches, and stale generations cannot publish |
| Defensive security and privacy | **P0.** Roles can inherit tools. Generic run routes and provider retries need their own enforcement. | Denied tool calls, cross-owner 404s, grant revocation before retry, secret manifest and preview digest tests |
| Data, Git and recovery | **P0.** Git and SQLite commit independently. A three-way dry run can miss conflicts. | Interrupt each journal stage, test same-file overlaps, reconcile refs and preserve user edits on stale Take |
| QA and evidence | **P0.** Green results require usable evidence from the reviewed candidate. | Exercise binary and deleted-file coverage, malformed findings, stale reports and ambiguous check outcomes |
| Performance and cost | **P1.** Review fan-out increases context, disk and rate-limit pressure. | Record effective concurrency, request counts, reservations, queue time, disk use and local model responsiveness |
| UX and accessibility | **P1.** Users need to see what will run, where data goes, what is blocked and which action resolves it. | Finish setup and review by keyboard, at mobile width and on real desktop and editor clients |
| Operations and release | **P1.** Hiding a client, quitting the host and disconnecting are distinct events. | Browser reconnect, in-flight logout, packaged restart, Windows cleanup, safe flag rollback and report export |

### Cross-client acceptance

| Surface | Entry and review experience | Verify |
|---|---|---|
| Web | **Agents → Team** and **Review changes** on session detail. Use `/app/agents/team/:id`, with Board and Review report tabs. Serve exact snapshot diffs. | Two clients race approval; stale result returns a refresh action. Test keyboard, screen reader, 320 px, zoom and focus restoration. Announce actionable changes only |
| PWA | Open the same board and report on the connected host. Show last connection and read-only offline status. | Cache the app shell only. No private API caching or queued mutations. Reauthenticate and refresh revision on foreground, reconnect and account change |
| Desktop | Use the same React UI in Tauri. Tray actions open an opaque board link. Hiding can leave the engine running when the tray is enabled. Quitting requires recovery on restart. | Exercise packaged WKWebView and WebView2 with temporary data, then test stop, close, quit, reopen and profile switching |
| CLI and TUI | `eomara team review`, `report`, `watch` and `/team` use the same daemon. Print model destination, revision, pass status and recovery actions. | Ctrl-C detaches the watcher by default. Explicit Stop cancels. `--yes` accepts the plan only. Use JSON or NDJSON on stdout, diagnostics on stderr, and sanitize control characters |
| VS Code | Use `apps/vscode/src/engine.ts` from the extension host, Workspace Trust for writes, and a managed read-only diff. Offer Save, use on-disk files, or cancel when buffers are dirty. | Test local and multi-root selection, stale digest, profile mismatch on browser deep link and dirty destination buffers. Keep the CLI bearer in the extension host |

The figures in section 2.2 were measured for this document, on one Mac. The videos and the Reddit post were read as texts from the owner. They show how others work, and promise nothing for Eomara.
