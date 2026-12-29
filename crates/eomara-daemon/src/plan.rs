//! `eomara plan`: create, inspect, control, recover, and trigger multi-step Plans (Phases 2-4).
use crate::{Api, Res, t};
use clap::Subcommand;
use reqwest::Method;
use serde_json::{Value, json};

#[derive(Subcommand)]
pub enum PlanCmd {
    /// List your Plans
    List,
    /// Create a new Plan (optionally AI-proposed with --propose, or with steps JSON)
    Create {
        /// What the Plan should achieve
        goal: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        folder: Option<String>,
        #[arg(long)]
        knowledge: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, default_value = "ask")]
        mode: String,
        /// Let a model draft the steps (you still review and start it)
        #[arg(long)]
        propose: bool,
        /// JSON array of steps (e.g. '[{"n":1,"kind":"agent","role":"engineer","title":"..."}]')
        #[arg(long)]
        steps: Option<String>,
    },
    /// Show a Plan, its steps, and recent events
    Show { id: String },
    /// Start or resume a ready/paused Plan
    Start {
        id: String,
        /// Revision number you reviewed (defaults to current rev if omitted)
        #[arg(long)]
        rev: Option<i64>,
    },
    /// Pause a running Plan
    Pause { id: String },
    /// Stop a Plan and cancel its active steps
    Stop { id: String },
    /// Retry a stuck step from its kept state
    Again { id: String, step: i64 },
    /// Leave out a stuck or pending step
    Leave { id: String, step: i64 },
    /// Delete a closed Plan and its isolated copy
    Delete { id: String },
    /// List saved Plan triggers
    Triggers,
    /// Delete a Plan trigger
    DeleteTrigger { id: String },
}

pub async fn run(api: &Api, cmd: PlanCmd) -> Res<()> {
    match cmd {
        PlanCmd::List => {
            let v = api.call(Method::GET, "/api/missions", None).await?;
            let list = v["missions"].as_array().cloned().unwrap_or_default();
            if list.is_empty() {
                println!("No Plans yet.");
                return Ok(());
            }
            for m in list {
                let name = if t(&m["name"]).is_empty() {
                    t(&m["goal"])
                } else {
                    t(&m["name"])
                };
                println!(
                    "{}  [{}]  ({}/{})  {}",
                    t(&m["id"]),
                    t(&m["state"]),
                    m["done_steps"],
                    m["total_steps"],
                    name
                );
            }
        }
        PlanCmd::Create {
            goal,
            name,
            folder,
            knowledge,
            model,
            mode,
            propose,
            steps,
        } => {
            let parsed_steps: Option<Value> = match steps {
                Some(raw) => Some(serde_json::from_str(&raw).map_err(|e| e.to_string())?),
                None => None,
            };
            let body = json!({
                "goal": goal,
                "name": name.unwrap_or_default(),
                "folder_id": folder.unwrap_or_default(),
                "knowledge_id": knowledge.unwrap_or_default(),
                "model": model.unwrap_or_default(),
                "mode": mode,
                "propose": propose || parsed_steps.is_none(),
                "steps": parsed_steps,
            });
            let v = api.call(Method::POST, "/api/missions", Some(body)).await?;
            print_plan(&v);
        }
        PlanCmd::Show { id } => {
            let v = api
                .call(Method::GET, &format!("/api/missions/{id}"), None)
                .await?;
            print_plan(&v);
        }
        PlanCmd::Start { id, rev } => {
            let rev = match rev {
                Some(r) => r,
                None => {
                    let cur = api
                        .call(Method::GET, &format!("/api/missions/{id}"), None)
                        .await?;
                    cur["mission"]["rev"].as_i64().unwrap_or(1)
                }
            };
            let v = api
                .call(
                    Method::POST,
                    &format!("/api/missions/{id}/start"),
                    Some(json!({ "rev": rev })),
                )
                .await?;
            print_plan(&v);
        }
        PlanCmd::Pause { id } => {
            let v = api
                .call(
                    Method::POST,
                    &format!("/api/missions/{id}/pause"),
                    Some(json!({})),
                )
                .await?;
            print_plan(&v);
        }
        PlanCmd::Stop { id } => {
            let v = api
                .call(
                    Method::POST,
                    &format!("/api/missions/{id}/stop"),
                    Some(json!({})),
                )
                .await?;
            print_plan(&v);
        }
        PlanCmd::Again { id, step } => {
            let v = api
                .call(
                    Method::POST,
                    &format!("/api/missions/{id}/nodes/{step}/again"),
                    Some(json!({})),
                )
                .await?;
            print_plan(&v);
        }
        PlanCmd::Leave { id, step } => {
            let v = api
                .call(
                    Method::POST,
                    &format!("/api/missions/{id}/nodes/{step}/leave"),
                    Some(json!({})),
                )
                .await?;
            print_plan(&v);
        }
        PlanCmd::Delete { id } => {
            let _ = api
                .call(Method::DELETE, &format!("/api/missions/{id}"), None)
                .await?;
            println!("Deleted Plan {id}.");
        }
        PlanCmd::Triggers => {
            let v = api.call(Method::GET, "/api/mission-triggers", None).await?;
            let list = v["triggers"].as_array().cloned().unwrap_or_default();
            if list.is_empty() {
                println!("No Plan triggers yet.");
                return Ok(());
            }
            for tr in list {
                println!(
                    "{}  [{}]  ({})  {}",
                    t(&tr["id"]),
                    if tr["enabled"] == true { "on" } else { "off" },
                    t(&tr["source"]),
                    t(&tr["name"])
                );
            }
        }
        PlanCmd::DeleteTrigger { id } => {
            let _ = api
                .call(Method::DELETE, &format!("/api/mission-triggers/{id}"), None)
                .await?;
            println!("Deleted Plan trigger {id}.");
        }
    }
    Ok(())
}

fn print_plan(v: &Value) {
    let m = &v["mission"];
    println!(
        "Plan {} [{}] (rev {}): {}",
        t(&m["id"]),
        t(&m["state"]),
        m["rev"],
        if t(&m["name"]).is_empty() {
            t(&m["goal"])
        } else {
            t(&m["name"])
        }
    );
    if !t(&m["why"]).is_empty() {
        println!("  Note: {}", t(&m["why"]));
    }
    for n in v["nodes"].as_array().into_iter().flatten() {
        println!(
            "  {}. [{}] ({}) {}",
            n["n"],
            t(&n["state"]),
            t(&n["kind"]),
            t(&n["title"])
        );
        if !t(&n["why"]).is_empty() {
            println!("     {}", t(&n["why"]));
        }
    }
}
