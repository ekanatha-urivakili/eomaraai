//! `eomara team`: give a goal to several agents, watch them, answer what they ask, and take the result.
use crate::{Api, Level, Mode, Res, ask_yes, safe, t};
use clap::{Args, Subcommand};
use reqwest::Method;
use serde_json::{Value, json};
use std::{
    io::{IsTerminal, Write},
    path::{Path, PathBuf},
    time::Duration,
};

/// How the program ends, for scripts. 0 is finished, and 1 an error.
const PLAN_WAITS: i32 = 2;
const QUESTION_WAITS: i32 = 3;
const PAUSED: i32 = 4;

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct TeamArgs {
    #[command(subcommand)]
    cmd: Option<TeamCmd>,
    /// What the team should reach
    goal: Option<String>,
    #[command(flatten)]
    with: With,
}
#[derive(Args)]
struct With {
    #[arg(long, default_value = ".")]
    folder: PathBuf,
    /// A ready-made team. `eomara team kinds` lists them
    #[arg(long = "team")]
    kind: Option<String>,
    /// A file with your own tasks, one in each line: `test-writer: Write the tests (after 1, 2)`
    #[arg(long, conflicts_with = "kind")]
    tasks: Option<PathBuf>,
    #[arg(long)]
    model: Option<String>,
    #[arg(long, value_enum)]
    effort: Option<Level>,
    /// What agents may do without a question: `ask`, `edits` or `auto`
    #[arg(long, value_enum)]
    mode: Option<Mode>,
    /// How many tasks may work with a cloud model at once, 1 to 6
    #[arg(long)]
    at_once: Option<u32>,
    /// The team pauses after so many tokens
    #[arg(long)]
    limit: Option<u64>,
    /// The team pauses after this time, such as 90m or 2h
    #[arg(long, value_parser = minutes)]
    until: Option<u32>,
    /// The command of the tests, such as "npm test". Each result has to pass it
    #[arg(long)]
    check: Option<String>,
    /// No second agent reads the changes
    #[arg(long)]
    no_second_look: bool,
    /// You look at each task before it is put together with the others
    #[arg(long)]
    look: bool,
    /// Each task stays in its own files
    #[arg(long)]
    strict: bool,
    /// Show the tasks, and start nothing
    #[arg(long)]
    plan_only: bool,
    /// Start without a question. Questions of agents still wait for you
    #[arg(long)]
    yes: bool,
    /// Print the board as JSON at the end
    #[arg(long)]
    json: bool,
}
#[derive(Subcommand)]
enum TeamCmd {
    /// The ready-made teams
    Kinds,
    /// Whether this folder is ready for a team, and what is missing
    Ready {
        #[arg(long, default_value = ".")]
        folder: PathBuf,
    },
    /// Let the model make the plan again. Say what should be different
    Plan {
        text: Option<String>,
        #[arg(long)]
        id: Option<String>,
    },
    /// Write a note to the agent of a task. It reads it at its next step
    Tell {
        card: u64,
        text: String,
        #[arg(long)]
        id: Option<String>,
    },
    /// The teams of this folder, or all with --all
    List {
        #[arg(long)]
        all: bool,
    },
    /// The board. Without an id, the newest team of this folder
    Show {
        id: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Follow a team until it ends. Ctrl-C ends only the watching
    Watch { id: Option<String> },
    /// What happened, or with --card what one agent did
    Log {
        id: Option<String>,
        #[arg(long)]
        card: Option<u64>,
        /// Go on until the team or the task ends
        #[arg(short)]
        follow: bool,
    },
    /// Start a team, or go on with it
    Start { id: Option<String> },
    /// Tasks at work finish, and no new one begins
    Pause { id: Option<String> },
    /// End the work at once. The copies stay. With --card only one task
    Stop {
        id: Option<String>,
        #[arg(long)]
        card: Option<u64>,
    },
    /// One more task
    Add {
        task: String,
        #[arg(long)]
        role: Option<String>,
        /// The numbers of the tasks that come first, such as 1,2
        #[arg(long, value_delimiter = ',')]
        after: Vec<u64>,
        /// Put it under Later, for another round
        #[arg(long)]
        later: bool,
        #[arg(long)]
        id: Option<String>,
    },
    /// Try a task again that is stuck. With words, say what should be different
    Retry {
        card: u64,
        text: Option<String>,
        #[arg(long)]
        id: Option<String>,
    },
    /// Leave a task out
    Drop {
        card: u64,
        #[arg(long)]
        id: Option<String>,
    },
    /// Answer what waits for you, one after the other
    Approve {
        id: Option<String>,
        /// All teams and single tasks
        #[arg(long)]
        all: bool,
    },
    /// The next round, with the tasks under Later
    Next { id: Option<String> },
    /// Make a branch of the result, with one commit for each task. Your folder stays as it is
    Branch {
        id: Option<String>,
        /// The name of the branch
        #[arg(long)]
        name: Option<String>,
        /// Make it without a question
        #[arg(long)]
        yes: bool,
    },
    /// The changes of the result, or with --card of one task
    Diff {
        id: Option<String>,
        #[arg(long)]
        card: Option<u64>,
    },
    /// Review a change with several agents that only read. Without a base, what is not committed yet
    Review {
        /// What to compare with, such as main
        base: Option<String>,
        /// Review the result of this team instead
        #[arg(long, conflicts_with = "base")]
        id: Option<String>,
        /// Review the changes of a completed agent run instead
        #[arg(long, conflicts_with = "id")]
        run: Option<String>,
        #[arg(long, default_value = ".")]
        folder: PathBuf,
        #[arg(long, value_parser = ["quick", "recommended", "all"], default_value = "recommended")]
        preset: String,
        /// Only these passes, such as code,security. `eomara team passes` lists them
        #[arg(long, value_delimiter = ',')]
        pass: Vec<String>,
        #[arg(long)]
        model: Option<String>,
    },
    /// The passes of a review
    Passes,
    /// The report of the newest review of a team
    Report {
        id: Option<String>,
        #[arg(long)]
        json: bool,
        /// Run a pass again that failed
        #[arg(long)]
        retry: Option<String>,
        /// Make tasks of these findings, by their numbers in the report
        #[arg(long, value_delimiter = ',')]
        task: Vec<usize>,
    },
    /// Put the result into the folder. Nothing is committed
    Take { id: Option<String> },
    /// Delete the copies of a team. Its result can still be taken
    Clean {
        id: Option<String>,
        /// Copies that belong to nothing any more. It asks for each one
        #[arg(long, conflicts_with = "id")]
        left: bool,
    },
    /// Delete a team with its history
    Delete { id: String },
}
fn minutes(text: &str) -> Result<u32, String> {
    let t = text.trim();
    let (n, by) = match t.strip_suffix('h') {
        Some(n) => (n, 60),
        None => (t.strip_suffix('m').unwrap_or(t), 1),
    };
    n.parse::<u32>()
        .ok()
        .and_then(|n| n.checked_mul(by))
        .filter(|n| *n > 0)
        .ok_or_else(|| "write 90m or 2h".into())
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn out(text: &str) {
    println!("{}", safe(text));
}
fn note(text: &str) {
    eprintln!("{}", safe(text));
}
/// The team with this id or its beginning, or the newest one of this folder.
pub async fn find(api: &Api, id: Option<&str>) -> Res<String> {
    let v = api.get("/api/teams").await?;
    if let Some(id) = id {
        let l: Vec<&str> = list(&v["teams"])
            .map(|x| t(&x["id"]))
            .filter(|x| x.starts_with(id) || x.ends_with(id))
            .collect();
        return match l.as_slice() {
            [one] => Ok((*one).into()),
            [] => Err("There is no team with this id.".into()),
            _ => Err("This fits several teams. Write more of the id.".into()),
        };
    }
    let here = eomara_core::tools::real(".").map_err(|e| e.to_string())?;
    list(&v["teams"])
        .find(|x| here.starts_with(t(&x["folder"])))
        .map(|x| t(&x["id"]).to_string())
        .ok_or_else(|| "This folder has no team yet. Begin with: eomara team \"GOAL\"".into())
}
/// Short enough to type. The end differs, because ids begin with the time.
fn short(id: &str) -> &str {
    id.get(id.len().saturating_sub(8)..).unwrap_or(id)
}
fn numbers(v: &Value) -> String {
    list(v).map(Value::to_string).collect::<Vec<_>>().join(", ")
}
pub fn plan(v: &Value) -> String {
    let p = &v["places"];
    let how = match (p["local"] == true, p["cloud"] == true) {
        (true, false) => "one task at a time".into(),
        _ => format!("up to {} at once", p["of"]),
    };
    let model = list(&v["cards"]).next().map_or("", |c| t(&c["model"]));
    let mut o = format!("Plan for {} ({model}, {how})\n", t(&v["folder"]["name"]));
    let width = list(&v["cards"])
        .map(|c| t(&c["title"]).chars().count())
        .max()
        .unwrap_or(0)
        .min(60);
    for c in list(&v["cards"]) {
        let after = numbers(&c["needs"]);
        o.push_str(&format!(
            "  {:>2}  {:width$}  {}{}{}\n",
            c["n"].as_u64().unwrap_or(0),
            t(&c["title"]),
            t(&c["role"]),
            if after.is_empty() {
                String::new()
            } else {
                format!("   after {after}")
            },
            if c["column"] == "later" {
                "   later"
            } else {
                ""
            }
        ));
    }
    for p in list(&v["options"]["points"]) {
        o.push_str(&format!("  The goal is reached when: {}\n", t(p)));
    }
    for e in list(&v["events"]).filter(|e| e["kind"] == "plan" || e["kind"] == "chain") {
        o.push_str(&format!("  Note: {}\n", t(&e["text"])));
    }
    let may = match t(&v["options"]["mode"]) {
        "auto" => {
            "Agents change files and run commands in their copies without a question, without network."
        }
        "edits" => "Agents change files in their copies without a question. Commands ask you.",
        _ => "Agents ask you before each change and command.",
    };
    o.push_str(may);
    o.push_str(" Your folder stays as it is until you take the result.");
    o
}
fn board(v: &Value) -> String {
    let mut o = format!(
        "{}   {} of {} done   [{}]\n{}\n",
        t(&v["name"]),
        v["done"],
        v["all"],
        short(t(&v["id"])),
        t(&v["says"])
    );
    for (id, title) in [
        ("needs", "Needs you"),
        ("working", "Working"),
        ("todo", "To do"),
        ("done", "Done"),
        ("later", "Later"),
        ("left out", "Left out"),
    ] {
        let l: Vec<&Value> = list(&v["cards"]).filter(|c| c["column"] == id).collect();
        if l.is_empty() {
            continue;
        }
        o.push_str(&format!("\n{title}\n"));
        for c in l {
            o.push_str(&format!(
                "  {:>2}  {}   {}\n",
                c["n"].as_u64().unwrap_or(0),
                t(&c["title"]),
                t(&c["says"])
            ));
        }
    }
    let used = v["tokens"]["used"].as_i64().unwrap_or(0);
    if used > 0 {
        o.push_str(&match v["tokens"]["most"].as_i64() {
            Some(m) => format!("\n{used} of {m} tokens\n"),
            None => format!("\n{used} tokens\n"),
        });
    }
    o
}
pub fn event(e: &Value) -> String {
    let n = e["n"].as_u64().map_or(String::new(), |n| format!("{n}  "));
    format!(
        "{}  {n}{}",
        eomara_core::db::clock(t(&e["time"])),
        t(&e["text"])
    )
}

pub async fn run(api: &Api, data: &Path, a: TeamArgs) -> Res<()> {
    let path = |id: &str| format!("/api/teams/{id}");
    let Some(cmd) = a.cmd else {
        return begin(api, a.goal, a.with).await;
    };
    match cmd {
        TeamCmd::Kinds => {
            for k in list(&api.get("/api/teams/kinds").await?["kinds"]) {
                out(&format!(
                    "{:8} {}. {}",
                    t(&k["id"]),
                    t(&k["name"]),
                    t(&k["about"])
                ));
            }
        }
        TeamCmd::Ready { folder } => {
            let f = api.folder(&folder).await?;
            let v = api
                .get(&format!("/api/teams/ready?folder={}", t(&f["id"])))
                .await?;
            for x in list(&v["findings"]) {
                out(&format!(
                    "{} {}",
                    if x["stops"] == true { "✗" } else { "·" },
                    t(&x["text"])
                ));
            }
            if v["ready"] == true {
                out("✓ Ready");
            }
            if let Some(c) = v["tests"].as_str() {
                out(&format!("Tests of this project: --check \"{c}\""));
            }
            let git =
                list(&v["findings"]).any(|x| x["code"] == "no_git" || x["code"] == "no_commit");
            if git {
                for p in list(&v["files"]["some"]) {
                    out(&format!("    {}", t(p)));
                }
                let q = format!(
                    "Set up git here, with a first version of {} files? Files with secrets stay out.",
                    v["files"]["count"]
                );
                if std::io::stdin().is_terminal() && ask_yes(&q)? {
                    api.post("/api/teams/setup", json!({ "folder": f["id"] }))
                        .await?;
                    out("Git is set up. The folder is ready.");
                    return Ok(());
                }
            }
            if v["ready"] != true {
                std::process::exit(1);
            }
        }
        TeamCmd::Plan { text, id } => {
            let id = find(api, id.as_deref()).await?;
            api.post(
                &format!("{}/plan", path(&id)),
                json!({ "text": text.unwrap_or_default() }),
            )
            .await?;
            let v = planned(api, &id).await?;
            confirm(api, &id, &v, false, false).await?;
        }
        TeamCmd::Tell { card, text, id } => {
            let p = format!(
                "{}/cards/{card}/tell",
                path(&find(api, id.as_deref()).await?)
            );
            api.post(&p, json!({ "text": text })).await?;
            out("The agent reads it at its next step.");
        }
        TeamCmd::List { all } => {
            let here = eomara_core::tools::real(".").map_err(|e| e.to_string())?;
            let v = api.get("/api/teams").await?;
            for x in list(&v["teams"]).filter(|x| all || here.starts_with(t(&x["folder"]))) {
                out(&format!(
                    "{}  {:9} {} of {}  {}",
                    short(t(&x["id"])),
                    t(&x["state"]),
                    x["done"],
                    x["all"],
                    t(&x["name"])
                ));
            }
        }
        TeamCmd::Show { id, json } => {
            let v = api.get(&path(&find(api, id.as_deref()).await?)).await?;
            out(&if json { format!("{v:#}") } else { board(&v) });
        }
        TeamCmd::Watch { id } => watch(api, &find(api, id.as_deref()).await?, true).await?,
        TeamCmd::Log { id, card, follow } => {
            log(api, &find(api, id.as_deref()).await?, card, follow).await?
        }
        TeamCmd::Start { id } => {
            let id = find(api, id.as_deref()).await?;
            let v = api.post(&format!("{}/start", path(&id)), json!({})).await?;
            out(&format!(
                "{}\nFollow it with: eomara team watch {}",
                t(&v["says"]),
                short(&id)
            ));
        }
        TeamCmd::Pause { id } => say(&api
            .post(
                &format!("{}/pause", path(&find(api, id.as_deref()).await?)),
                json!({}),
            )
            .await?),
        TeamCmd::Stop { id, card } => {
            let p = path(&find(api, id.as_deref()).await?);
            let p = card.map_or(format!("{p}/stop"), |n| format!("{p}/cards/{n}/stop"));
            say(&api.post(&p, json!({})).await?);
        }
        TeamCmd::Add {
            task,
            role,
            after,
            later,
            id,
        } => {
            let p = format!("{}/cards", path(&find(api, id.as_deref()).await?));
            let v = api.post(&p, json!({ "title": task, "role": role.unwrap_or_default(), "needs": after, "later": later })).await?;
            out(&board(&v));
        }
        TeamCmd::Retry { card, text, id } => {
            let p = format!(
                "{}/cards/{card}/retry",
                path(&find(api, id.as_deref()).await?)
            );
            say(&api
                .post(
                    &p,
                    json!({ "keep": text.is_some(), "text": text.unwrap_or_default() }),
                )
                .await?);
        }
        TeamCmd::Drop { card, id } => {
            let p = format!(
                "{}/cards/{card}/drop",
                path(&find(api, id.as_deref()).await?)
            );
            say(&api.post(&p, json!({})).await?);
        }
        TeamCmd::Approve { id, all } => {
            let of = if all {
                None
            } else {
                Some(find(api, id.as_deref()).await?)
            };
            approve(api, of.as_deref()).await?;
        }
        TeamCmd::Next { id } => {
            let id = find(api, id.as_deref()).await?;
            let v = api.post(&format!("{}/next", path(&id)), json!({})).await?;
            confirm(api, &id, &v, false, false).await?;
        }
        TeamCmd::Branch { id, name, yes } => {
            branch(api, &find(api, id.as_deref()).await?, name, yes).await?;
        }
        TeamCmd::Diff { id, card } => {
            let p = path(&find(api, id.as_deref()).await?);
            let v = api
                .get(&format!(
                    "{p}/changes?card={}",
                    card.map_or(String::new(), |n| n.to_string())
                ))
                .await?;
            files(&v);
            out(t(&v["diff"]));
        }
        TeamCmd::Passes => {
            for p in list(&api.get("/api/teams/passes").await?["passes"]) {
                out(&format!(
                    "{:13} {}. {}",
                    t(&p["id"]),
                    t(&p["name"]),
                    t(&p["about"])
                ));
            }
        }
        TeamCmd::Review {
            base,
            id,
            run,
            folder,
            preset,
            pass,
            model,
        } => {
            let preset = if pass.is_empty() {
                preset
            } else {
                "custom".into()
            };
            let (team, batch) = match (id, run) {
                (Some(id), _) => {
                    let id = find(api, Some(&id)).await?;
                    let r = api
                        .post(
                            &format!("{}/reviews", path(&id)),
                            json!({ "preset": preset, "passes": pass }),
                        )
                        .await?;
                    (id, t(&r["id"]).to_string())
                }
                (None, Some(run_id)) => {
                    let v = api.post("/api/teams", json!({ "kind": "review", "run_id": run_id, "base": base, "preset": preset, "passes": pass, "options": { "model": model } })).await?;
                    (
                        t(&v["id"]).to_string(),
                        t(&v["reviews"][0]["id"]).to_string(),
                    )
                }
                (None, None) => {
                    let f = api.folder(&folder).await?;
                    let v = api.post("/api/teams", json!({ "kind": "review", "folder": f["id"], "base": base, "preset": preset, "passes": pass, "options": { "model": model } })).await?;
                    (
                        t(&v["id"]).to_string(),
                        t(&v["reviews"][0]["id"]).to_string(),
                    )
                }
            };
            follow_review(api, &team, &batch).await?;
        }
        TeamCmd::Report {
            id,
            json,
            retry,
            task,
        } => {
            let id = find(api, id.as_deref()).await?;
            let v = api.get(&path(&id)).await?;
            let batch = t(&v["reviews"][0]["id"]).to_string();
            if batch.is_empty() {
                return Err(
                    "This team has no review. Begin one with: eomara team review --id".into(),
                );
            }
            let at = format!("{}/reviews/{batch}", path(&id));
            if let Some(p) = retry {
                api.post(&format!("{at}/passes/{p}/retry"), json!({}))
                    .await?;
                return follow_review(api, &id, &batch).await;
            }
            let r = api.get(&at).await?;
            if task.is_empty() {
                out(&if json { format!("{r:#}") } else { report(&r) });
            }
            let l: Vec<&Value> = list(&r["found"])
                .filter(|f| f["same_as"].is_null())
                .collect();
            for n in task {
                let f = n
                    .checked_sub(1)
                    .and_then(|i| l.get(i))
                    .ok_or_else(|| format!("There is no finding {n}."))?;
                api.post(&format!("{at}/findings/{}/task", t(&f["id"])), json!({}))
                    .await?;
                out(&format!(
                    "Finding {n} is a task for the next round now. Begin it with: eomara team next {}",
                    short(&id)
                ));
            }
        }
        TeamCmd::Take { id } => take(api, &find(api, id.as_deref()).await?).await?,
        TeamCmd::Clean { left: true, .. } => clean_left(data)?,
        TeamCmd::Clean { id, .. } => {
            let id = find(api, id.as_deref()).await?;
            if ask_yes(
                "Delete the copies of this team? What an unfinished task has not finished is lost. The result stays.",
            )? {
                api.call(Method::DELETE, &format!("{}/copies", path(&id)), None)
                    .await?;
                out("The copies are deleted.");
            }
        }
        TeamCmd::Delete { id } => {
            let id = find(api, Some(&id)).await?;
            let v = api.get(&path(&id)).await?;
            let lost = if v["changed"] == true {
                " Its result was not taken, and is lost."
            } else {
                ""
            };
            if ask_yes(&format!(
                "Delete the team “{}” with its history?{lost}",
                safe(t(&v["name"]))
            ))? {
                api.call(Method::DELETE, &path(&id), None).await?;
                out("Deleted.");
            }
        }
    }
    Ok(())
}
fn say(v: &Value) {
    out(t(&v["says"]));
}
fn files(v: &Value) {
    let n = |v: &Value, sign: &str| {
        v.as_u64()
            .filter(|n| *n > 0)
            .map_or(String::new(), |n| format!(" {sign}{n}"))
    };
    for f in list(&v["files"]) {
        out(&format!(
            "  {:8} {}{}{}",
            t(&f["state"]),
            t(&f["path"]),
            n(&f["added"], "+"),
            n(&f["removed"], "−")
        ));
    }
}

async fn begin(api: &Api, goal: Option<String>, w: With) -> Res<()> {
    let tasks = match &w.tasks {
        Some(p) => std::fs::read_to_string(p)
            .map_err(|_| format!("{} cannot be read.", p.display()))?
            .lines()
            .map(str::to_string)
            .collect(),
        None => vec![],
    };
    let goal = goal
        .or_else(|| {
            tasks
                .iter()
                .map(|l| {
                    l.trim()
                        .trim_start_matches(['#', '-', '*', ' '])
                        .to_string()
                })
                .find(|l| !l.is_empty())
        })
        .ok_or("Say what the team should reach: eomara team \"GOAL\"")?;
    let f = api.folder(&w.folder).await?;
    let kind = match (&w.tasks, w.kind) {
        (Some(_), _) => Some("own".into()),
        (None, k) => k,
    };
    let mut o = json!({ "look": w.look, "strict": w.strict, "second": !w.no_second_look, "tests": w.check });
    for (k, v) in [
        ("model", w.model.map(Value::from)),
        ("effort", w.effort.map(|e| e.name().into())),
        ("mode", w.mode.map(|m| m.name().into())),
        ("at_once", w.at_once.map(Value::from)),
        ("tokens", w.limit.map(Value::from)),
        ("minutes", w.until.map(Value::from)),
    ] {
        if let Some(v) = v {
            o[k] = v;
        }
    }
    let v = api
        .post(
            "/api/teams",
            json!({ "folder": f["id"], "goal": goal, "kind": kind, "tasks": tasks, "options": o }),
        )
        .await?;
    let id = t(&v["id"]).to_string();
    let v = if v["state"] == "planning" {
        planned(api, &id).await?
    } else {
        v
    };
    if w.plan_only {
        out(&if w.json { format!("{v:#}") } else { plan(&v) });
        note(&format!(
            "Nothing was started. Start it with: eomara team start {}",
            short(&id)
        ));
        return Ok(());
    }
    confirm(api, &id, &v, w.yes, w.json).await
}
/// Waits until a model has made the plan.
async fn planned(api: &Api, id: &str) -> Res<Value> {
    note("A model looks at the project and makes the plan …");
    loop {
        let v = api.get(&format!("/api/teams/{id}")).await?;
        match t(&v["state"]) {
            "planning" => tokio::time::sleep(Duration::from_millis(700)).await,
            "failed" => {
                return Err(format!(
                    "{}\nTry again: eomara team plan   Or write a task yourself: eomara team add \"TASK\"",
                    t(&v["why"])
                ));
            }
            _ => return Ok(v),
        }
    }
}
/// Shows the tasks, asks, starts the team and follows it.
async fn confirm(api: &Api, id: &str, v: &Value, yes: bool, json_: bool) -> Res<()> {
    note(&plan(v));
    if !yes {
        if !std::io::stdin().is_terminal() {
            note(&format!(
                "The plan waits. Start it with: eomara team start {}",
                short(id)
            ));
            std::process::exit(PLAN_WAITS);
        }
        if !ask_yes("Start?")? {
            note(&format!(
                "Nothing was started. The plan stays: eomara team start {}",
                short(id)
            ));
            return Ok(());
        }
    }
    api.post(
        &format!("/api/teams/{id}/start"),
        json!({ "rev": v["rev"] }),
    )
    .await?;
    note(&format!(
        "Started. Ctrl-C ends only the watching. Come back with: eomara team watch {}",
        short(id)
    ));
    watch(api, id, !json_).await?;
    if json_ {
        out(&format!(
            "{:#}",
            api.get(&format!("/api/teams/{id}")).await?
        ));
    }
    Ok(())
}
/// Follows a team. Each thing that happens is one line.
async fn watch(api: &Api, id: &str, show: bool) -> Res<()> {
    let path = format!("/api/teams/{id}");
    let (mut seen, mut mark, mut asked) = (0, String::new(), String::new());
    loop {
        let v = api.get(&format!("{path}?since={mark}")).await?;
        if v.is_null() {
            tokio::time::sleep(Duration::from_millis(700)).await;
            continue;
        }
        mark = t(&v["mark"]).into();
        for e in list(&v["events"]) {
            let n = e["id"].as_u64().unwrap_or(0);
            if n > seen {
                seen = n;
                note(&event(e));
            }
        }
        match t(&v["state"]) {
            "finished" | "taken" => {
                if show {
                    result(api, id, &v).await?;
                }
                return Ok(());
            }
            "paused" => {
                note(&format!(
                    "{}\nGo on with: eomara team start {}",
                    t(&v["says"]),
                    short(id)
                ));
                std::process::exit(PAUSED);
            }
            "running" => {}
            "ready" => {
                note(&plan(&v));
                note(&format!("Start it with: eomara team start {}", short(id)));
                std::process::exit(PLAN_WAITS);
            }
            _ => {
                note(t(&v["says"]));
                return Ok(());
            }
        }
        let waits = v["needs_you"].as_u64().unwrap_or(0) > 0;
        let work = list(&v["cards"]).any(|c| c["column"] == "working");
        if waits {
            // The same question is offered once. A second terminal can answer it too.
            let now: String = list(&v["cards"])
                .filter(|c| c["column"] == "needs")
                .map(|c| format!("{}{}{}", c["n"], c["tries"], t(&c["asks"]["step_id"])))
                .collect();
            if std::io::stdin().is_terminal() {
                if now != asked {
                    asked = now;
                    approve(api, Some(id)).await?;
                }
            } else if !work {
                note(&format!(
                    "{}\nAnswer with: eomara team approve {}",
                    t(&v["says"]),
                    short(id)
                ));
                std::process::exit(QUESTION_WAITS);
            }
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}
async fn result(api: &Api, id: &str, v: &Value) -> Res<()> {
    let c = api.get(&format!("/api/teams/{id}/changes")).await?;
    out(&format!(
        "\n{}. {} of {} tasks are done.",
        t(&v["name"]),
        v["done"],
        v["all"]
    ));
    files(&c);
    for h in list(&v["held"]) {
        out(&format!("  {}", t(h)));
    }
    for _ in list(&v["reviews"])
        .take(1)
        .filter(|r| r["state"] == "running")
    {
        out(&format!(
            "The goal as a whole is still checked. See it later with: eomara team report {}",
            short(id)
        ));
    }
    if v["changed"] == true {
        out(&format!(
            "Look at it:  eomara team diff {0}\nTake it:     eomara team take {0}",
            short(id)
        ));
    } else if list(&c["files"]).next().is_none() {
        for c in list(&v["cards"]).filter(|c| c["state"] == "done") {
            out(&format!(
                "\n{}  {}\n{}",
                c["n"].as_u64().unwrap_or(0),
                t(&c["title"]),
                t(&c["note"])
            ));
        }
    }
    Ok(())
}
async fn follow_review(api: &Api, team: &str, batch: &str) -> Res<()> {
    note("Agents read the change. Ctrl-C ends only the watching.");
    let mut seen: Vec<String> = vec![];
    loop {
        let r = api
            .get(&format!("/api/teams/{team}/reviews/{batch}"))
            .await?;
        for p in list(&r["passes"]) {
            let line = format!("{:16} {}", t(&p["name"]), t(&p["state"]));
            if !["queued", "running"].contains(&t(&p["state"])) && !seen.contains(&line) {
                note(&line);
                seen.push(line);
            }
        }
        if r["state"] != "running" {
            out(&format!("\n{}", report(&r)));
            out(&format!(
                "Make a task of a finding: eomara team report {} --task 1",
                short(team)
            ));
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}
/// The beginning of an answer of a reviewer that was not in the right form. It is shown, but nothing is made of it.
pub fn unreadable(pass: &Value) -> Option<String> {
    let raw = t(&pass["coverage"]["raw"]).trim();
    (!raw.is_empty()).then(|| {
        format!(
            "{}: this answer was not in the right form:\n{}",
            t(&pass["name"]),
            raw.lines()
                .map(|l| format!("  | {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}
/// A report: first the goal, then what needs attention, then what was not looked at.
fn report(r: &Value) -> String {
    let mut o = format!("{}\n", t(&r["name"]));
    if r["stale"] == true {
        o.push_str("The result has changed since this review.\n");
    }
    for p in list(&r["passes"]) {
        for x in list(&p["points"]) {
            o.push_str(&format!("  {:8} {}\n", t(&x["state"]), t(&x["text"])));
            if x["state"] != "met" && !t(&x["why"]).is_empty() {
                o.push_str(&format!("           {} {}\n", t(&x["place"]), t(&x["why"])));
            }
        }
    }
    let l: Vec<&Value> = list(&r["found"])
        .filter(|f| f["same_as"].is_null())
        .collect();
    for (i, f) in l.iter().enumerate() {
        let side = if f["side"] == "old" {
            " (removed line)"
        } else {
            ""
        };
        o.push_str(&format!(
            "\n{}. {}: {}\n   {}:{}{}   {}\n   {}\n",
            i + 1,
            t(&f["severity"]),
            t(&f["title"]),
            t(&f["path"]),
            f["line"],
            side,
            t(&f["quote"]),
            t(&f["claim"])
        ));
        if !t(&f["remedy"]).is_empty() {
            o.push_str(&format!("   Repair: {}\n", t(&f["remedy"])));
        }
    }
    // A point that is not met is a finding too, so the report does not say that there is nothing.
    let open = list(&r["passes"]).any(|p| list(&p["points"]).any(|x| x["state"] != "met"));
    if l.is_empty() && !open {
        o.push_str("No findings.\n");
    }
    o.push('\n');
    for p in list(&r["passes"]) {
        let read = list(&p["coverage"]["read"]).count();
        o.push_str(&format!(
            "{:16} {:10} {}{}\n",
            t(&p["name"]),
            t(&p["state"]),
            if read > 0 {
                format!("{read} files read. ")
            } else {
                String::new()
            },
            t(&p["why"])
        ));
        for x in list(&p["facts"]) {
            o.push_str(&format!("                 {}\n", t(x)));
        }
    }
    for x in list(&r["passes"]).filter_map(unreadable) {
        o.push_str(&format!("\n{x}\n"));
    }
    o
}
async fn take(api: &Api, id: &str) -> Res<()> {
    let v = api.get(&format!("/api/teams/{id}/changes")).await?;
    if list(&v["files"]).next().is_none() {
        return Err("There is nothing to take.".into());
    }
    files(&v);
    if ask_yes("Put these changes into your folder? Nothing is committed.")? {
        let v = api
            .post(
                &format!("/api/teams/{id}/take"),
                json!({ "digest": v["digest"] }),
            )
            .await?;
        say(&v);
    }
    Ok(())
}
/// Shows the commits, asks, and makes them.
async fn branch(api: &Api, id: &str, name: Option<String>, yes: bool) -> Res<()> {
    let path = format!("/api/teams/{id}/branch");
    let v = api.get(&path).await?;
    let name = name.unwrap_or_else(|| t(&v["name"]).into());
    out(&format!("Branch {name}, by {}", t(&v["author"])));
    for c in list(&v["commits"]) {
        out(&format!(
            "  {}   ({} file{})",
            t(&c["message"]),
            c["files"],
            if c["files"] == 1 { "" } else { "s" }
        ));
    }
    note("It stays on this computer. No hooks run, and nothing is signed.");
    if !yes && !ask_yes("Make this branch?")? {
        return Ok(());
    }
    let v = api
        .post(&path, json!({ "name": name, "digest": v["digest"] }))
        .await?;
    out(&format!(
        "Made. Look at it with: git log -p {}",
        t(&v["branch"]["name"])
    ));
    Ok(())
}
async fn log(api: &Api, id: &str, card: Option<u64>, follow: bool) -> Res<()> {
    let (mut seen, mut run, mut ended) = (0, String::new(), false);
    loop {
        let v = api.get(&format!("/api/teams/{id}")).await?;
        let open = matches!(t(&v["state"]), "running" | "planning");
        match card {
            None => {
                for e in list(&v["events"]) {
                    let n = e["id"].as_u64().unwrap_or(0);
                    if n > seen {
                        seen = n;
                        out(&event(e));
                    }
                }
                ended = !open;
            }
            Some(n) => {
                let c = list(&v["cards"])
                    .find(|c| c["n"] == n)
                    .ok_or("There is no such task.")?;
                if c["run_id"] != run.as_str() {
                    (run, seen) = (t(&c["run_id"]).into(), 0);
                }
                if !run.is_empty() {
                    let r = api.get(&format!("/api/agent/runs/{run}")).await?;
                    for s in list(&r["steps"]) {
                        let n = s["seq"].as_u64().unwrap_or(0);
                        if n > seen && s["decision"] != "pending" {
                            seen = n;
                            out(&format!(
                                "{n:>3}  {}{}",
                                t(&s["says"]),
                                if s["decision"] == "auto" {
                                    String::new()
                                } else {
                                    format!("  [{}]", t(&s["decision"]))
                                }
                            ));
                        }
                    }
                    if ["done", "halted"].contains(&t(&r["state"])) {
                        let said = r["final_answer"]
                            .as_str()
                            .or(r["halt_reason"].as_str())
                            .unwrap_or("");
                        if !ended {
                            out(&format!("\n{said}"));
                        }
                        ended = true;
                    }
                }
                ended |= !open;
            }
        }
        if !follow || ended {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}
/// One key and Return. Return alone asks again, because a refusal by accident would send the agent another way.
fn choose(question: &str) -> Res<char> {
    loop {
        eprint!("{question} [y/n/s/q] ");
        let _ = std::io::stderr().flush();
        let mut l = String::new();
        if std::io::stdin()
            .read_line(&mut l)
            .map_err(|e| e.to_string())?
            == 0
        {
            return Ok('q');
        }
        if let Some(c) = l
            .trim()
            .to_lowercase()
            .chars()
            .next()
            .filter(|c| "ynsq".contains(*c))
        {
            return Ok(c);
        }
    }
}
async fn approve(api: &Api, team: Option<&str>) -> Res<()> {
    let v = api.get("/api/needs-you").await?;
    let l: Vec<&Value> = list(&v["items"])
        .filter(|x| team.is_none_or(|id| x["team"] == id))
        .collect();
    for x in list(&v["teams"]).filter(|x| team.is_none_or(|id| x["team"] == id)) {
        note(&format!(
            "{} is paused. {} Go on with: eomara team start {}",
            t(&x["team_name"]),
            t(&x["says"]),
            short(t(&x["team"]))
        ));
    }
    if l.is_empty() {
        note("Nothing waits for you.");
        return Ok(());
    }
    let whose = |x: &Value| match x["team"].as_str() {
        Some(_) => format!(
            "{}, task {}, {}",
            t(&x["team_name"]),
            x["card"],
            t(&x["title"])
        ),
        None => format!("One agent, {}", t(&x["title"])),
    };
    if !std::io::stdin().is_terminal() {
        for x in &l {
            out(&format!("{}: {}", whose(x), t(&x["says"])));
        }
        std::process::exit(QUESTION_WAITS);
    }
    for (i, x) in l.iter().enumerate() {
        note(&format!("\n{} of {}   {}", i + 1, l.len(), whose(x)));
        // Someone may have answered in another app. Then it goes on with the next one.
        let done = if x["asks"].is_null() {
            look_at(api, x).await
        } else {
            question(api, x).await
        };
        match done {
            Ok(true) => {}
            Ok(false) => return Ok(()),
            Err(e) => note(&e),
        }
    }
    Ok(())
}
/// A question of an agent. Returns whether to go on with the next one.
async fn question(api: &Api, x: &Value) -> Res<bool> {
    let path = format!("/api/agent/runs/{}", t(&x["run"]));
    let r = api.get(&path).await?;
    let p = &r["pending_approval"];
    if p.is_null() {
        note("This was answered already.");
        return Ok(true);
    }
    let what = p["diff"]
        .as_str()
        .map_or_else(|| format!("{:#}", p["args"]), str::to_string);
    note(&format!("{}. {}\n{what}", t(&x["says"]), t(&p["reason"])));
    let yes = match choose("Allow this once?")? {
        'y' => true,
        'n' => false,
        's' => return Ok(true),
        _ => return Ok(false),
    };
    api.post(
        &format!("{path}/approvals/{}", t(&p["step_id"])),
        json!({ "action_digest": p["action_digest"], "approved": yes }),
    )
    .await?;
    note(if yes { "Allowed." } else { "Refused." });
    Ok(true)
}
/// A finished task that the person has to look at. A stuck one is only named, because it needs more than a yes.
async fn look_at(api: &Api, x: &Value) -> Res<bool> {
    let (team, n) = (t(&x["team"]), &x["card"]);
    note(t(&x["says"]));
    let v = api.get(&format!("/api/teams/{team}")).await?;
    let c = list(&v["cards"])
        .find(|c| c["n"] == *n)
        .cloned()
        .unwrap_or_default();
    if c["state"] != "review" {
        note(&format!(
            "Try it again with: eomara team retry {n}   Leave it out with: eomara team drop {n}"
        ));
        return Ok(true);
    }
    let d = api
        .get(&format!("/api/teams/{team}/changes?card={n}"))
        .await?;
    note(t(&d["diff"]));
    let path = format!("/api/teams/{team}/cards/{n}");
    match choose("Is this change good?")? {
        'y' => {
            api.post(&format!("{path}/accept"), json!({ "digest": d["digest"] }))
                .await?;
            note("Accepted.");
        }
        'n' => {
            eprint!("What should be different? ");
            let _ = std::io::stderr().flush();
            let mut l = String::new();
            std::io::stdin()
                .read_line(&mut l)
                .map_err(|e| e.to_string())?;
            if l.trim().is_empty() {
                note("Nothing was sent. The task still waits.");
            } else {
                api.post(&format!("{path}/back"), json!({ "text": l.trim() }))
                    .await?;
                note("Sent back.");
            }
        }
        's' => {}
        _ => return Ok(false),
    }
    Ok(true)
}
/// Copies that nothing knows any more, one by one. There is no switch that answers for the person.
fn clean_left(data: &Path) -> Res<()> {
    let l = eomara_core::work::left_over(data);
    if l.is_empty() {
        out("No copies are left over.");
        return Ok(());
    }
    for x in &l {
        let mb = x.bytes.div_ceil(1_000_000);
        out(&format!(
            "{}   {mb} MB, {} days old",
            x.path.display(),
            x.age.as_secs() / 86_400
        ));
        if ask_yes("Delete it?")? {
            let gone = if x.path.is_dir() {
                std::fs::remove_dir_all(&x.path)
            } else {
                std::fs::remove_file(&x.path)
            };
            out(if gone.is_ok() {
                "Deleted."
            } else {
                "It could not be deleted. A program may still use it."
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    #[derive(Parser)]
    struct Try {
        #[command(flatten)]
        a: TeamArgs,
    }
    fn read(a: &[&str]) -> Option<TeamArgs> {
        Try::try_parse_from([&["team"], a].concat())
            .ok()
            .map(|t| t.a)
    }
    #[test]
    fn goals_and_commands_are_told_apart() {
        let a = read(&["Add a page", "--team", "bug", "--until", "2h", "--yes"]).unwrap();
        assert_eq!(
            (
                a.goal.as_deref(),
                a.with.kind.as_deref(),
                a.with.until,
                a.with.yes
            ),
            (Some("Add a page"), Some("bug"), Some(120), true)
        );
        assert!(matches!(
            read(&["list"]).unwrap().cmd,
            Some(TeamCmd::List { all: false })
        ));
        assert!(
            matches!(read(&["add", "X", "--after", "1,2"]).unwrap().cmd, Some(TeamCmd::Add { after, .. }) if after == [1, 2])
        );
        assert!(matches!(
            read(&["retry", "3", "use the other file"]).unwrap().cmd,
            Some(TeamCmd::Retry {
                card: 3,
                text: Some(_),
                ..
            })
        ));
        assert!(matches!(
            read(&["tell", "2", "Use small letters"]).unwrap().cmd,
            Some(TeamCmd::Tell { card: 2, .. })
        ));
        assert_eq!(
            read(&["g", "--check", "npm test"])
                .unwrap()
                .with
                .check
                .as_deref(),
            Some("npm test")
        );
        assert!(
            matches!(read(&["review", "main", "--pass", "code,tests"]).unwrap().cmd, Some(TeamCmd::Review { base: Some(_), pass, .. }) if pass.len() == 2)
        );
        assert!(
            matches!(read(&["review", "--run", "run-123"]).unwrap().cmd, Some(TeamCmd::Review { run: Some(r), .. }) if r == "run-123")
        );
        assert!(
            read(&["review", "--preset", "none"]).is_none()
                && read(&["report", "--task", "1,2"]).is_some()
        );
        assert!(read(&["g", "--until", "soon"]).is_none());
        assert!(read(&["g", "--until", "0m"]).is_none());
        // An answer for the person, or a copy that nothing names, has no switch.
        assert!(
            read(&["approve", "--yes"]).is_none() && read(&["clean", "--left", "--yes"]).is_none()
        );
    }
    #[test]
    fn a_report_shows_an_answer_that_was_not_in_the_right_form() {
        let pass = |raw: Value| json!({ "name": "Security", "state": "partial", "why": "Not read: a.txt", "coverage": { "read": [], "raw": raw } });
        let shown = report(
            &json!({ "name": "Shop", "found": [], "passes": [pass(json!("I think\nline 2 is wrong"))] }),
        );
        assert!(
            shown.contains("Security: this answer was not in the right form:\n  | I think\n  | line 2 is wrong\n"),
            "{shown}"
        );
        let shown = report(&json!({ "name": "Shop", "found": [], "passes": [pass(Value::Null)] }));
        assert!(!shown.contains("right form"), "{shown}");
    }
    #[test]
    fn a_plan_and_a_board_are_shown() {
        let v = json!({ "id": "0123456789", "name": "Shop", "folder": { "name": "shop" }, "done": 0, "all": 2, "says": "Good.", "places": { "local": true, "cloud": false, "of": 1 }, "options": { "mode": "edits" }, "events": [], "tokens": { "used": 5, "most": null },
            "cards": [{ "n": 1, "title": "Form", "role": "engineer", "needs": [], "column": "working", "says": "Reads a", "model": "m" }, { "n": 2, "title": "Tests", "role": "test-writer", "needs": [1], "column": "todo", "says": "After 1", "model": "m" }] });
        let p = plan(&v);
        assert!(
            p.contains("Plan for shop (m, one task at a time)")
                && p.contains("test-writer   after 1")
                && p.contains("Commands ask you"),
            "{p}"
        );
        let b = board(&v);
        assert!(
            b.contains("[23456789]")
                && b.contains("Working\n   1  Form   Reads a")
                && !b.contains("Needs you"),
            "{b}"
        );
    }
}
