//! `eomara pilot`: say in the terminal what to do in the apps of this computer.
use crate::{Api, Res, ask_yes, safe, t};
use clap::{Subcommand, ValueEnum};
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
    /// Switch it off, and end what it is doing
    Off,
    /// Change a setting, such as `set opening ask`
    Set {
        what: Setting,
        /// opening: free or ask. steps: ask or risky. cloud and practice: on or off
        to: String,
    },
    /// Do not ask again before it uses this app. Steps that cannot be taken back still ask
    Allow { app: String },
    /// Do something, such as "Open Notes and write a shopping list"
    Do {
        goal: String,
        #[arg(long)]
        model: Option<String>,
    },
    /// End what it is doing now
    Stop,
}
#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Setting {
    /// Apps and websites that you name: `free` opens them without a question, `ask` asks first
    Opening,
    /// Steps inside apps: `ask` for each one, or only for `risky` ones
    Steps,
    /// Whether cloud models may see what is in a window
    Cloud,
    /// A pretend computer to try it out
    Practice,
}
/// A switch or a setting. The command line and `/pilot` in the chat understand the same words.
#[derive(Debug, PartialEq)]
pub enum Switch {
    Show,
    Off,
    Stop,
    Put(Value),
}
fn on(practice: bool, auto: bool) -> Switch {
    let mut b = json!({ "on": true, "practice": practice });
    // Without the word, it stays as it was chosen before.
    if auto {
        b["mode"] = json!("auto");
    }
    Switch::Put(b)
}
fn set(what: Setting, to: &str) -> Res<Switch> {
    let on_off = || match to {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("Write on or off.".to_string()),
    };
    Ok(Switch::Put(match (what, to) {
        (Setting::Opening, "ask" | "free") => json!({ "opening": to }),
        (Setting::Opening, _) => {
            return Err("Write free, to open without a question, or ask.".into());
        }
        (Setting::Steps, "ask") => json!({ "mode": "ask" }),
        (Setting::Steps, "risky") => json!({ "mode": "auto" }),
        (Setting::Steps, _) => {
            return Err("Write ask, for each step, or risky, for risky ones only.".into());
        }
        (Setting::Cloud, _) => json!({ "cloud": on_off()? }),
        (Setting::Practice, _) => json!({ "practice": on_off()? }),
    }))
}
/// Reads what stands after `/pilot`. Nothing comes back when it is something to do, such as “open Notes”.
pub fn switch(words: &str) -> Option<Res<Switch>> {
    let low = words.to_lowercase();
    let w: Vec<&str> = low.split_whitespace().collect();
    Some(match w[..] {
        [] | ["status"] => Ok(Switch::Show),
        ["on"] => Ok(on(false, false)),
        ["on", "practice"] | ["practice"] => Ok(on(true, false)),
        ["off"] => Ok(Switch::Off),
        ["stop"] => Ok(Switch::Stop),
        ["set", what, to] if Setting::from_str(what, true).is_ok() => {
            set(Setting::from_str(what, true).ok()?, to)
        }
        ["set"] | ["set", _] => Err("Write it like this: /pilot set opening ask".into()),
        _ => return None,
    })
}
/// Does it, and says how things are now.
pub async fn turn(api: &Api, s: Switch) -> Res<String> {
    let v = match s {
        Switch::Show => api.get("/api/pilot").await?,
        Switch::Off => api.call(Method::DELETE, "/api/pilot", None).await?,
        Switch::Put(b) => api.call(Method::PUT, "/api/pilot", Some(b)).await?,
        Switch::Stop => {
            api.post("/api/pilot/tasks", json!({ "goal": "stop" }))
                .await?;
            return Ok("Stopped.".into());
        }
    };
    Ok(state(&v["pilot"]))
}
fn state(p: &Value) -> String {
    let mut l = vec![
        format!(
            "Pilot is {}{}.",
            if p["on"] == true { "on" } else { "off" },
            if p["on"] == true && p["practice"] == true {
                ", for the practice computer"
            } else {
                ""
            }
        ),
        format!(
            "Apps and websites that you name: {}.",
            if p["opening"] == "ask" {
                "it asks before it opens them"
            } else {
                "it opens them without asking"
            }
        ),
        format!(
            "Steps inside apps: it asks {}.",
            if p["mode"] == "auto" {
                "before new apps and steps that cannot be taken back"
            } else {
                "before each step"
            }
        ),
    ];
    if p["cloud"] == true {
        l.push("Cloud models may see what is in a window.".into());
    }
    let apps: Vec<&str> = p["apps"].as_array().into_iter().flatten().map(t).collect();
    if !apps.is_empty() {
        l.push(format!("Allowed apps: {}", apps.join(", ")));
    }
    if p["on"] == true && p["ready"] == false {
        l.push(t(&p["why"]).into());
        l.push("Opening apps and websites works without it.".into());
    }
    safe(&l.join("\n"))
}
pub async fn run(api: &Api, cmd: PilotCmd) -> Res<()> {
    let s = match cmd {
        PilotCmd::Status => Switch::Show,
        PilotCmd::On { practice, auto } => on(practice, auto),
        PilotCmd::Off => Switch::Off,
        PilotCmd::Set { what, to } => set(what, &to.to_lowercase())?,
        PilotCmd::Stop => Switch::Stop,
        PilotCmd::Allow { app } => {
            let v = api.get("/api/pilot").await?;
            let mut apps = v["pilot"]["apps"].as_array().cloned().unwrap_or_default();
            apps.push(json!(app));
            Switch::Put(json!({ "apps": apps }))
        }
        PilotCmd::Do { goal, model } => {
            let r = api
                .post("/api/pilot/tasks", json!({ "goal": goal, "model": model }))
                .await?;
            if r["stopped"] == true {
                println!("Stopped.");
                return Ok(());
            }
            return follow(api, &format!("/api/agent/runs/{}", t(&r["id"]))).await;
        }
    };
    println!("{}", turn(api, s).await?);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_words_after_pilot_are_a_switch_or_something_to_do() {
        let put = |w: &str| match switch(w) {
            Some(Ok(Switch::Put(b))) => b,
            other => panic!("{w}: {other:?}"),
        };
        assert_eq!(switch(""), Some(Ok(Switch::Show)));
        assert_eq!(switch(" Status "), Some(Ok(Switch::Show)));
        assert_eq!(switch("off"), Some(Ok(Switch::Off)));
        assert_eq!(switch("stop"), Some(Ok(Switch::Stop)));
        assert_eq!(put("on"), json!({ "on": true, "practice": false }));
        assert_eq!(put("on practice"), json!({ "on": true, "practice": true }));
        assert_eq!(put("set opening ask"), json!({ "opening": "ask" }));
        assert_eq!(put("set opening free"), json!({ "opening": "free" }));
        assert_eq!(put("set steps risky"), json!({ "mode": "auto" }));
        assert_eq!(put("set cloud off"), json!({ "cloud": false }));
        for wrong in ["set opening maybe", "set cloud yes", "set", "set opening"] {
            assert!(matches!(switch(wrong), Some(Err(_))), "{wrong}");
        }
        // Everything else is a request, also when it begins with such a word.
        for goal in [
            "open Notes",
            "on the calendar, add lunch",
            "set a timer",
            "stop the music",
            "set volume low",
        ] {
            assert_eq!(switch(goal), None, "{goal}");
        }
    }
    #[test]
    fn the_state_says_what_asks() {
        let p = |opening: &str| {
            state(
                &json!({ "on": true, "ready": true, "mode": "ask", "opening": opening, "apps": ["Notes"] }),
            )
        };
        assert!(
            state(&json!({ "on": false, "practice": true })).starts_with("Pilot is off."),
            "what is off has no computer"
        );
        assert!(p("free").contains("opens them without asking"));
        assert!(p("ask").contains("asks before it opens them"));
        assert!(p("ask").contains("before each step") && p("ask").contains("Notes"));
    }
}
