//! Splits a goal into tasks with a model. First an agent looks at the folder, then the model writes the tasks in a fixed form.
//! What comes out goes through the same rules as tasks that a person wrote, and nothing starts before the person says so.
use super::{Team, plan, put_plan, team, tell, touched};
use crate::{
    agents::{check_cloud, help, spent},
    app::S,
    db::now,
    err::{R, bad},
    guard::{clip, wrap_untrusted},
    llm::{Msg, Req, is_cloud, s},
    tools,
};
use serde_json::{Value, json};

const PROMPT: &str = "You split a goal into tasks for several agents. Each one works in its own copy of the project, at the same time as the others, and the results are put together afterwards.\nRules:\n- 2 to 6 tasks. Fewer is better. Never add something that the goal does not ask for.\n- Each task is one piece of work with a result of its own, and says everything that its agent has to know, because the agent sees only its own task.\n- Tasks that change the same file get in each other's way. Give each task its own files in `paths`.\n- `needs` holds the numbers of tasks that must be done first. Use it only when a task cannot begin without the result of another one.\n- No tasks for planning, for reading only, for putting results together, or for commits. That happens by itself.\n- `points`: 1 to 3 short sentences that are true when the task is done, and that someone can check in the code.\n- `trouble`: what the code must do when something goes wrong, such as an empty value, a wrong value, something that comes twice or is not there. Write \"none\" when nothing can.\n- `goal_points`: 1 to 5 short sentences that are true when the whole goal is reached.";

fn schema() -> Value {
    let text = json!({ "type": "string" });
    let list = json!({ "type": "array", "items": text });
    let roles = [
        "engineer",
        "test-writer",
        "refactorer",
        "doc-writer",
        "debugger",
    ];
    json!({ "type": "object", "additionalProperties": false, "required": ["goal_points", "tasks"], "properties": { "goal_points": list, "tasks": { "type": "array", "minItems": 1, "maxItems": 8, "items": {
        "type": "object", "additionalProperties": false, "required": ["title", "role", "detail", "paths", "needs", "points", "trouble"],
        "properties": { "title": text, "role": { "type": "string", "enum": roles }, "detail": text, "paths": list, "needs": { "type": "array", "items": { "type": "integer" } }, "points": list, "trouble": text } } } } })
}
/// The tasks that a model wrote, and the points of the goal.
fn drafts(v: &Value) -> (Vec<plan::Draft>, Vec<String>) {
    let words = |v: &Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .map(|x| s(x).trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    };
    let l = v["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let mut detail = s(&t["detail"]).trim().to_string();
            let trouble = s(&t["trouble"]);
            let trouble = trouble.trim();
            if !trouble.is_empty()
                && !["none", "none.", "n/a", "nothing"].contains(&trouble.to_lowercase().as_str())
            {
                detail.push_str(&format!("\n\nWhen something goes wrong: {trouble}"));
            }
            plan::Draft {
                title: s(&t["title"]),
                detail,
                role: s(&t["role"]),
                paths: words(&t["paths"]),
                points: words(&t["points"]),
                needs: t["needs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|n| n.as_u64().map(|n| n as usize))
                    .collect(),
                ..Default::default()
            }
        })
        .collect();
    let points = words(&v["goal_points"])
        .into_iter()
        .take(5)
        .map(|p| clip(&p, 200))
        .collect();
    (l, points)
}
async fn write(app: &S, t: &Team, remark: &str) -> R<()> {
    let f = tools::folder(app, &t.user_id, &t.folder)?;
    let model = if t.options.model.is_empty() {
        crate::models::for_work(app, &t.user_id, "agent")
            .filter(|m| check_cloud(Some(&f), m).is_ok())
            .unwrap_or_else(|| t.options.usual.clone())
    } else {
        t.options.model.clone()
    };
    check_cloud(Some(&f), &model)?;
    let _turn = if is_cloud(&model) {
        None
    } else {
        Some(app.llm.take_turn().await)
    };
    let role = plan::role("architect").ok_or_else(|| bad("There is no architect."))?;
    let look = format!(
        "Someone wants this:\n{}\n\nLook at the folder. Which files matter for it, what is there already, and what has to be made or changed, with the paths? Do not do it, and do not write code.",
        clip(&t.goal, 4000)
    );
    let effort = crate::effort::of(&json!(t.options.effort))?;
    // Without it a plan is still possible, only a worse one.
    let seen = help(app, &t.id, &t.user_id, &f, &model, role, &look, effort, 400).await;
    let info = app.llm.pick(Some(&model)).await?;
    let files = tools::git(&f.root, &["ls-files", "-z"])
        .await
        .unwrap_or_default();
    let files: Vec<&str> = files
        .split('\0')
        .filter(|p| !p.is_empty() && !tools::is_secret(std::path::Path::new(p)))
        .collect();
    let mut ask = format!("The goal:\n{}\n", t.goal);
    if !remark.is_empty() {
        ask.push_str(&format!(
            "\nThe person says about the last plan:\n{remark}\n"
        ));
    }
    if let Ok(seen) = &seen {
        ask.push_str(&format!(
            "\nAnother agent looked at the project:\n{}\n",
            wrap_untrusted("what it saw", &clip(seen, 5000))
        ));
    }
    ask.push_str(&format!(
        "\nThe files of the project:\n{}",
        wrap_untrusted("files", &clip(&files.join("\n"), 5000))
    ));
    let req = Req {
        model: model.clone(),
        system: PROMPT.into(),
        messages: vec![Msg::user(ask)],
        schema: Some(schema()),
        effort,
        max_tokens: Some(if info.provider.is_none() {
            4000
        } else {
            16_000
        }),
        ..Default::default()
    };
    for _ in 0..2 {
        let a = {
            let _lane = if info.provider.is_none() {
                Some(app.llm.take_lane().await)
            } else {
                None
            };
            app.llm.run(&req, &mut |_| {}).await?
        };
        spent(app, &t.id, &a);
        let Some(v) = crate::review::json_in(&a.text) else {
            continue;
        };
        let (l, points) = drafts(&v);
        let (mut l, mut said) = plan::tidy(l, &f.root);
        said.extend(plan::ordered(&mut l, &f.root));
        if l.is_empty() {
            continue;
        }
        let n = app.db.exec(
            "UPDATE teams SET state='ready', why=NULL, why_code=NULL, options=json_set(options,'$.points',json(?2)), updated_at=?3 WHERE id=?1 AND state='planning'",
            (&t.id, json!(points).to_string(), now()),
        )?;
        if n == 0 {
            return Ok(()); // the person stopped it at the last moment
        }
        put_plan(app, &t.id, t.round, &l)?;
        for x in &said {
            tell(app, &t.id, None, "plan", x);
        }
        if plan::one_chain(&l) {
            tell(
                app,
                &t.id,
                None,
                "chain",
                "These tasks wait for each other, so one agent does this better.",
            );
        }
        for (i, a) in l.iter().enumerate() {
            for (j, b) in l.iter().enumerate().skip(i + 1) {
                if super::rules::overlap(&a.paths, &b.paths) && !b.needs.contains(&(i + 1)) {
                    tell(
                        app,
                        &t.id,
                        None,
                        "plan",
                        &format!(
                            "Tasks {} and {} name the same files, so they may get in each other's way.",
                            i + 1,
                            j + 1
                        ),
                    );
                }
            }
        }
        return touched(app, &t.id);
    }
    Err(
        bad("The model gave no plan that could be used. Try again, or write the tasks yourself.")
            .code("no_plan"),
    )
}
/// Makes the plan beside the request. The team is in the state `planning` meanwhile.
pub fn begin(app: &S, id: &str, remark: String) {
    let (app, id) = (app.clone(), id.to_string());
    let live = app.teams.of(&id);
    let halt = live.halting();
    tokio::spawn(async move {
        let _awake = crate::awake::hold(&app);
        let Ok(t) = team(&app, &id) else { return };
        let span = app
            .llm
            .trace
            .begin("plan team", &[("eomara.operation", "plan a team")]);
        let r = tokio::select! { biased; () = halt.cancelled() => Err(bad("You stopped it.").code("stopped")), r = write(&app, &t, &remark) => r };
        span.end(r.is_ok());
        if let Err(e) = r {
            let _ = app.db.exec("UPDATE teams SET state='failed', why=?2, why_code=?3, rev=rev+1, updated_at=?4 WHERE id=?1 AND state='planning'", (&id, &e.msg, e.code.unwrap_or("no_plan"), now()));
            tell(&app, &id, None, "failed", &e.msg);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_plan_of_a_model_becomes_drafts() {
        let v = json!({ "goal_points": ["A form is there", " "], "tasks": [
            { "title": "Form", "role": "engineer", "detail": "Make it", "paths": ["form.html", ""], "needs": [], "points": ["It has a button"], "trouble": "An empty name shows a message" },
            { "title": "Tests", "role": "test-writer", "detail": "Test it", "paths": [], "needs": [1, -2], "points": [], "trouble": "None" }] });
        let (l, p) = drafts(&v);
        assert_eq!((l.len(), p), (2, vec!["A form is there".to_string()]));
        assert_eq!(
            l[0].detail,
            "Make it\n\nWhen something goes wrong: An empty name shows a message"
        );
        assert_eq!(
            (l[0].paths.len(), &l[1].needs, l[1].detail.as_str()),
            (1, &vec![1], "Test it")
        );
    }
}
