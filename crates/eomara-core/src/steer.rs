//! How a person and an agent task stay together: the plan that the agent keeps up to date, questions to the person, words of the
//! person while it works, a limit for tokens, and what the engine recorded beside what the model says.
use crate::{
    app::S,
    err::{ApiError, R, bad},
    llm::{ToolDef, s},
    memory::secret_kind,
    tools::def,
};
use serde_json::{Value, json};

pub(crate) const STEPS: &str = "update_plan";
pub(crate) const QUESTION: &str = "ask_person";
pub(crate) const NOTE: &str = "remember";
/// A step that is no call of a tool: what the person wrote while the task went on.
pub(crate) const SAID: &str = "person_said";

/// How often one task may ask. A model that asks about everything is no help.
pub(crate) const QUESTIONS: i64 = 3;
/// The longest answer, reason or message of the person.
const WORDS: usize = 2000;

pub(crate) fn steps_def() -> ToolDef {
    def(
        STEPS,
        "Write or change your plan, which the person sees. Give all steps each time. Use it for work with three or more steps, and again when a step ends or the plan changes.",
        json!({ "steps": { "type": "array", "items": { "type": "object", "additionalProperties": false, "required": ["text", "state"],
            "properties": { "text": { "type": "string" }, "state": { "type": "string", "enum": STATES } } } } }),
        &["steps"],
    )
}
pub(crate) fn question_def() -> ToolDef {
    def(
        QUESTION,
        "Ask the person one short question, when the goal can mean different things and the files do not tell which. Give up to 4 possible answers in options if you can.",
        json!({ "question": { "type": "string" }, "options": { "type": "array", "items": { "type": "string" } } }),
        &["question"],
    )
}
pub(crate) fn note_def() -> ToolDef {
    def(
        NOTE,
        "Suggest one short fact about this project that later tasks need and that is hard to find in the files, such as how its tests are started. The person decides whether it is kept.",
        json!({ "text": { "type": "string" } }),
        &["text"],
    )
}

// ---- the plan ----
const STATES: [&str; 4] = ["todo", "doing", "done", "dropped"];
/// A plan as the model gave it, or why it is none.
pub(crate) fn plan(args: &Value) -> R<Value> {
    let l = args["steps"].as_array().map_or(&[][..], |l| l);
    if l.is_empty() || l.len() > 12 {
        return Err(bad("Give 1 to 12 steps."));
    }
    let mut out = vec![];
    for x in l {
        let text = crate::agents::clip_line(x["text"].as_str().unwrap_or(""));
        let state = x["state"].as_str().unwrap_or("todo");
        if text.is_empty() {
            return Err(bad("A step has no text."));
        }
        if !STATES.contains(&state) {
            return Err(bad("The state of a step is todo, doing, done or dropped."));
        }
        out.push(json!({ "text": text, "state": state }));
    }
    Ok(json!(out))
}
/// The steps that are neither done nor dropped.
pub(crate) fn open(plan: &Value) -> Vec<String> {
    plan.as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["state"] == "todo" || x["state"] == "doing")
        .map(|x| s(&x["text"]))
        .collect()
}
pub(crate) fn open_of(app: &S, run: &str) -> R<Vec<String>> {
    let p = app
        .db
        .text("SELECT COALESCE(plan,'[]') FROM runs WHERE id=?1", [run])?;
    Ok(open(
        &serde_json::from_str(&p.unwrap_or_default()).unwrap_or_default(),
    ))
}

// ---- words of the person ----
/// What a person wrote to a task. A key or password in it would go to the model and into the steps, so it is not sent.
pub(crate) fn words(text: &str) -> R<String> {
    let t = text.trim();
    if t.chars().count() > WORDS {
        return Err(bad(format!("Write at most {WORDS} characters.")));
    }
    if let Some(kind) = secret_kind(t) {
        return Err(bad(format!(
            "This seems to contain a {kind}, so it was not sent to the agent."
        )));
    }
    Ok(t.into())
}
/// The question of a call and its possible answers.
pub(crate) fn question(args: &Value) -> R<(String, Vec<String>)> {
    let q = args["question"].as_str().unwrap_or("").trim();
    if q.is_empty() || q.chars().count() > 600 {
        return Err(bad("The question must have 1 to 600 characters."));
    }
    let l = args["options"].as_array().into_iter().flatten();
    let mut options: Vec<String> = l
        .map(|o| crate::agents::clip_line(o.as_str().unwrap_or("")))
        .filter(|o| !o.is_empty())
        .collect();
    options.dedup();
    if options.len() > 4 {
        return Err(bad("Give at most 4 options."));
    }
    Ok((q.into(), options))
}

// ---- the limit for tokens ----
/// The limit that a request names. Less than one long prompt would be no task.
pub(crate) fn limit(v: &Value) -> R<Option<i64>> {
    if v.is_null() {
        return Ok(None);
    }
    match v.as_i64() {
        Some(n) if (5_000..=50_000_000).contains(&n) => Ok(Some(n)),
        _ => Err(bad(
            "The limit for tokens must be a number from 5,000 to 50,000,000.",
        )),
    }
}
#[derive(PartialEq, Debug)]
pub(crate) enum Left {
    Enough,
    /// One more answer fits, and probably no second one.
    One,
    Nothing,
}
/// An answer reads the whole conversation again, so the next one costs about as much as the one before.
pub(crate) fn left(limit: Option<i64>, used: i64, before: i64) -> Left {
    match limit {
        Some(l) if used >= l => Left::Nothing,
        Some(l) if before > 0 && used + 2 * before > l => Left::One,
        _ => Left::Enough,
    }
}
pub(crate) fn used(app: &S, run: &str) -> R<i64> {
    app.db.int(
        "SELECT COALESCE(SUM(input_tokens+output_tokens),0) FROM runs WHERE id=?1",
        [run],
    )
}
/// For agents that help a task, whose tokens count for it.
pub(crate) fn within_limit(app: &S, run: &str) -> R<()> {
    let over = app.db.int(
        "SELECT COUNT(*) FROM runs WHERE id=?1 AND token_limit IS NOT NULL AND input_tokens+output_tokens>=token_limit",
        [run],
    )?;
    if over == 0 {
        return Ok(());
    }
    Err(ApiError::new(
        409,
        "The limit for tokens of this task is used up.",
    ))
}

// ---- what happened ----
/// What the engine did in a run, in words. A model can say that it changed a file when it did not. This list cannot.
pub(crate) fn record(steps: &[Value], plan: &Value, writes: bool) -> Vec<String> {
    let ran = |x: &&Value| x["decision"] == "auto" || x["decision"] == "approved";
    let failed = |x: &Value| {
        x["result"]
            .as_str()
            .is_some_and(|r| r.starts_with("Error:"))
    };
    let mut out = vec![];
    let mut files: Vec<String> = vec![];
    let (mut commands, mut bad_ends) = (0, 0);
    let (mut commits, mut pushes, mut prs) = (0, 0, 0);
    for x in steps.iter().filter(ran) {
        match x["tool"].as_str().unwrap_or("") {
            "edit_file" | "write_file" if !failed(x) => {
                let p = s(&x["args"]["path"]);
                if !files.contains(&p) {
                    files.push(p);
                }
            }
            "run_command" => {
                commands += 1;
                let ok = x["result"]
                    .as_str()
                    .is_some_and(|r| r.lines().next() == Some("exit code: 0"));
                bad_ends += i32::from(!ok);
            }
            "git_commit" if !failed(x) => commits += 1,
            "git_push" if !failed(x) => pushes += 1,
            "github_open_pr" if !failed(x) => prs += 1,
            _ => {}
        }
    }
    let many = |n: i32, one: &str, more: &str| {
        if n == 1 {
            one.into()
        } else {
            format!("{n} {more}")
        }
    };
    if !files.is_empty() {
        let named = files.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
        let rest = files.len().saturating_sub(8);
        let rest = if rest > 0 {
            format!(" and {rest} more")
        } else {
            String::new()
        };
        out.push(format!("Changed {named}{rest}"));
    } else if writes {
        out.push("Changed no file".into());
    }
    if commits > 0 {
        out.push(format!("Made {}", many(commits, "one commit", "commits")));
    }
    if pushes > 0 {
        out.push("Pushed to GitHub".into());
    }
    if prs > 0 {
        out.push(format!(
            "Opened {}",
            many(prs, "a pull request", "pull requests")
        ));
    }
    if commands > 0 {
        let c: String = many(commands, "One command ran", "commands ran");
        out.push(match bad_ends {
            0 => c,
            n if n == commands => format!("{c} and did not succeed"),
            n => format!("{c}, {n} did not succeed"),
        });
    }
    let no = steps
        .iter()
        .filter(|x| x["decision"] == "rejected" && x["tool"] != QUESTION)
        .count() as i32;
    if no > 0 {
        out.push(format!("You refused {}", many(no, "one action", "actions")));
    }
    let open = open(plan).len() as i32;
    if open > 0 {
        out.push(format!(
            "The plan has {} open",
            many(open, "one step", "steps")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_plan_has_a_form() {
        let one = |t: &str, st: &str| json!({ "steps": [{ "text": t, "state": st }] });
        let p = plan(&one("Read a.txt\nand more", "doing")).unwrap();
        assert_eq!(p, json!([{ "text": "Read a.txt", "state": "doing" }]));
        assert_eq!(open(&p), ["Read a.txt"]);
        assert!(open(&plan(&one("x", "dropped")).unwrap()).is_empty());
        assert!(plan(&one("x", "later")).is_err());
        assert!(plan(&one(" ", "todo")).is_err());
        assert!(plan(&json!({ "steps": [] })).is_err());
        assert!(plan(&json!({ "steps": "all" })).is_err());
        let many: Vec<_> = (0..13)
            .map(|i| json!({ "text": i.to_string(), "state": "todo" }))
            .collect();
        assert!(plan(&json!({ "steps": many })).is_err());
    }
    #[test]
    fn a_question_has_few_answers() {
        let (q, o) =
            question(&json!({ "question": " Which? ", "options": ["a", "", "b"] })).unwrap();
        assert_eq!((q.as_str(), o.len()), ("Which?", 2));
        assert!(question(&json!({ "question": "" })).is_err());
        assert!(
            question(&json!({ "question": "x", "options": ["a", "b", "c", "d", "e"] })).is_err()
        );
    }
    #[test]
    fn words_with_a_key_stay_here() {
        assert_eq!(words(" use tabs ").unwrap(), "use tabs");
        assert!(words("take sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789").is_err());
        assert!(words("My password is hunter2").is_err());
        assert!(words("api_key=secret123").is_err());
        assert!(words(&"x".repeat(2001)).is_err());
    }
    #[test]
    fn the_last_answer_still_fits_into_the_limit() {
        assert_eq!(left(None, 9_999_999, 5000), Left::Enough);
        assert_eq!(left(Some(10_000), 0, 0), Left::Enough);
        assert_eq!(left(Some(10_000), 4000, 3000), Left::Enough);
        assert_eq!(left(Some(10_000), 5000, 3000), Left::One);
        assert_eq!(left(Some(10_000), 10_000, 3000), Left::Nothing);
        assert_eq!(limit(&Value::Null).unwrap(), None);
        assert_eq!(limit(&json!(5000)).unwrap(), Some(5000));
        for bad in [
            json!(0),
            json!(-1),
            json!(4999),
            json!("many"),
            json!(6000.5),
        ] {
            assert!(limit(&bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn the_record_comes_from_the_steps_and_not_from_the_answer() {
        let step = |tool: &str, decision: &str, result: &str| json!({ "tool": tool, "decision": decision, "result": result, "args": { "path": "a.txt" } });
        let all = [
            step("write_file", "rejected", "The person said no."),
            step("edit_file", "auto", "Error: The text is not in the file."),
            step("run_command", "approved", "exit code: 1\nno"),
        ];
        assert_eq!(
            record(&all, &Value::Null, true),
            [
                "Changed no file",
                "One command ran and did not succeed",
                "You refused one action"
            ]
        );
        let two = [
            step("edit_file", "auto", "Saved a.txt."),
            step("write_file", "approved", "Saved a.txt."),
        ];
        assert_eq!(
            record(&two, &json!([{ "text": "Test", "state": "todo" }]), true),
            ["Changed a.txt", "The plan has one step open"]
        );
        let repo = [
            step("git_commit", "approved", "Committed abc123."),
            step("git_push", "approved", "Error: rejected"),
            step("git_push", "approved", "Pushed."),
            step("github_open_pr", "approved", "Opened #1."),
        ];
        assert_eq!(
            record(&repo, &Value::Null, true),
            [
                "Changed no file",
                "Made one commit",
                "Pushed to GitHub",
                "Opened a pull request"
            ]
        );
        assert!(record(&[step("read_file", "auto", "x")], &Value::Null, false).is_empty());
    }
}
