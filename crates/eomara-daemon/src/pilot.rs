//! `eomara pilot`: say in the terminal what to do in the apps of this computer.
use crate::{Api, Res, ask_yes, safe, t};
use clap::Subcommand;
use reqwest::Method;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Subcommand)]
pub enum PilotCmd {
    /// Show whether it is on, and what it may do
    Status,
    /// Let it use the apps of this computer
    On {
        /// Only a pretend computer, to try it out
        #[arg(long)]
        practice: bool,
        /// Ask only before a new app and before steps that cannot be taken back
        #[arg(long)]
        auto: bool,
    },
    Off,
    /// Do not ask again before it uses this app. Steps that cannot be taken back still ask
    Allow {
        app: String,
    },
    /// Do something, such as "Open Notes and write a shopping list"
    Do {
        goal: String,
        #[arg(long)]
        model: Option<String>,
    },
    /// End what it is doing now
    Stop,
}
pub async fn run(api: &Api, cmd: PilotCmd) -> Res<()> {
    let state = |v: Value| {
        let p = &v["pilot"];
        println!(
            "Pilot is {}{}. It asks {}.",
            if p["on"] == true { "on" } else { "off" },
            if p["practice"] == true {
                ", for the practice computer"
            } else {
                ""
            },
            if p["mode"] == "auto" {
                "before new apps and steps that cannot be taken back"
            } else {
                "before each step"
            }
        );
        let apps: Vec<&str> = p["apps"].as_array().into_iter().flatten().map(t).collect();
        if !apps.is_empty() {
            println!("{}", safe(&format!("Allowed apps: {}", apps.join(", "))));
        }
        if p["on"] == true && p["ready"] == false {
            println!("{}", safe(t(&p["why"])));
        }
    };
    let put = |b: Value| api.call(Method::PUT, "/api/pilot", Some(b));
    match cmd {
        PilotCmd::Status => state(api.get("/api/pilot").await?),
        PilotCmd::On { practice, auto } => state(
            put(json!({ "on": true, "practice": practice, "mode": if auto { "auto" } else { "ask" } }))
                .await?,
        ),
        PilotCmd::Off => state(api.call(Method::DELETE, "/api/pilot", None).await?),
        PilotCmd::Allow { app } => {
            let v = api.get("/api/pilot").await?;
            let mut apps = v["pilot"]["apps"].as_array().cloned().unwrap_or_default();
            apps.push(json!(app));
            state(put(json!({ "apps": apps })).await?);
        }
        PilotCmd::Stop => {
            api.post("/api/pilot/tasks", json!({ "goal": "stop" })).await?;
            println!("Stopped.");
        }
        PilotCmd::Do { goal, model } => {
            let r = api
                .post("/api/pilot/tasks", json!({ "goal": goal, "model": model }))
                .await?;
            if r["stopped"] == true {
                println!("Stopped.");
                return Ok(());
            }
            follow(api, &format!("/api/agent/runs/{}", t(&r["id"]))).await?;
        }
    }
    Ok(())
}
async fn follow(api: &Api, path: &str) -> Res<()> {
    let (stop_tx, mut stop_rx) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = stop_tx.send(true);
        }
    });
    let mut shown = 0;
    loop {
        if *stop_rx.borrow() {
            let _ = api.post(&format!("{path}/cancel"), json!({})).await;
            return Err("Stopped.".into());
        }
        let r = tokio::select! {
            biased;
            _ = stop_rx.changed() => {
                let _ = api.post(&format!("{path}/cancel"), json!({})).await;
                return Err("Stopped.".into());
            }
            r = api.get(path) => r?,
        };
        for x in r["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .skip(shown)
            .take_while(|x| x["decision"] != "pending")
        {
            shown += 1;
            eprintln!(
                "{}",
                safe(&format!("· {} [{}]", t(&x["says"]), t(&x["decision"])))
            );
        }
        match t(&r["state"]) {
            "done" => {
                println!("{}", safe(t(&r["final_answer"])));
                return Ok(());
            }
            "halted" => return Err(t(&r["halt_reason"]).into()),
            "awaiting_approval" => {
                let p = &r["pending_approval"];
                eprintln!(
                    "\n{}",
                    safe(&format!("{}? {}", t(&p["says"]), t(&p["reason"])))
                );
                let yes = tokio::select! {
                    biased;
                    _ = stop_rx.changed() => {
                        let _ = api.post(&format!("{path}/cancel"), json!({})).await;
                        return Err("Stopped.".into());
                    }
                    r = tokio::task::spawn_blocking(|| ask_yes("Allow this once?")) => {
                        r.map_err(|e| e.to_string())??
                    }
                };
                api.post(
                    &format!("{path}/approvals/{}", t(&p["step_id"])),
                    json!({ "action_digest": p["action_digest"], "approved": yes }),
                )
                .await?;
            }
            _ => {}
        }
        tokio::select! {
            biased;
            _ = stop_rx.changed() => {
                let _ = api.post(&format!("{path}/cancel"), json!({})).await;
                return Err("Stopped.".into());
            }
            () = tokio::time::sleep(Duration::from_millis(250)) => {}
        }
    }
}
