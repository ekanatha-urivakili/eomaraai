//! Plan validation in Rust and optional AI-proposed Plan generation (LR-12, LR-18, SR-13, SR-16).
use crate::{
    app::S,
    catalog::ROLES,
    db::now,
    err::{R, bad},
    guard::{clip, wrap_untrusted},
    llm::{Msg, Req, s},
    teams::rules::circles,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub const MAX_STEPS: usize = 12;
pub const MAX_FIXES: i64 = 2;
pub const ALLOWED_KINDS: [&str; 3] = ["passages", "agent", "review"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StepSpec {
    pub n: usize,
    pub kind: String,
    #[serde(default)]
    pub role: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub needs: Vec<usize>,
}

/// Validates a Plan's mode and steps deterministically in Rust before saving or starting.
pub fn validate(steps: &[StepSpec], mode: &str) -> R<Vec<StepSpec>> {
    if !matches!(mode, "ask" | "edits" | "plan" | "auto") {
        if mode == "turbo" {
            return Err(bad("Turbo mode is not available in a Plan."));
        }
        return Err(bad("The mode must be ask, edits, plan or auto."));
    }
    if steps.is_empty() {
        return Err(bad("A Plan needs at least one step."));
    }
    if steps.len() > MAX_STEPS {
        return Err(bad(format!("A Plan can have at most {MAX_STEPS} steps.")));
    }
    let mut seen_n = HashSet::new();
    let mut index_by_n = HashMap::new();
    let mut out = Vec::with_capacity(steps.len());

    for (idx, raw) in steps.iter().enumerate() {
        let n = if raw.n == 0 { idx + 1 } else { raw.n };
        if !seen_n.insert(n) {
            return Err(bad(format!("Step number {n} is used more than once.")));
        }
        index_by_n.insert(n, idx);
        let kind = raw.kind.trim().to_lowercase();
        if !ALLOWED_KINDS.contains(&kind.as_str()) {
            return Err(bad(format!(
                "Step {n} has an unknown kind “{kind}”. Use passages, agent or review."
            )));
        }
        let title = raw.title.trim().to_string();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(bad(format!(
                "Step {n} needs a title of 1 to 200 characters."
            )));
        }
        let detail = raw.detail.trim().to_string();
        if detail.chars().count() > 8000 {
            return Err(bad(format!(
                "Step {n} detail must be at most 8000 characters."
            )));
        }
        let role = if kind == "agent" {
            let r = if raw.role.trim().is_empty() {
                "engineer"
            } else {
                raw.role.trim()
            };
            if !ROLES.iter().any(|x| x.id == r) {
                return Err(bad(format!("Step {n} names an unknown agent role “{r}”.")));
            }
            r.to_string()
        } else {
            String::new()
        };
        let effort = match raw
            .effort
            .as_deref()
            .map(str::trim)
            .filter(|e| !e.is_empty())
        {
            Some(e) => {
                crate::effort::Effort::read(e)
                    .ok_or_else(|| bad(format!("Step {n} has an unknown effort “{e}”.")))?;
                Some(e.to_string())
            }
            None => None,
        };
        out.push(StepSpec {
            n,
            kind,
            role,
            title,
            detail,
            model: raw.model.trim().to_string(),
            effort,
            needs: raw.needs.clone(),
        });
    }

    let mut graph: Vec<Vec<usize>> = Vec::with_capacity(out.len());
    for step in &mut out {
        let mut mapped = Vec::with_capacity(step.needs.len());
        let mut dedup = HashSet::new();
        for &need_n in &step.needs {
            let Some(&dep_idx) = index_by_n.get(&need_n) else {
                return Err(bad(format!(
                    "Step {} waits for missing step {need_n}.",
                    step.n
                )));
            };
            if dedup.insert(need_n) {
                mapped.push(dep_idx);
            }
        }
        step.needs = step
            .needs
            .iter()
            .copied()
            .filter(|n| dedup.remove(n))
            .collect();
        graph.push(mapped);
    }
    let bad_edges = circles(&graph);
    if !bad_edges.is_empty() {
        return Err(bad("Steps cannot wait for each other in a circle."));
    }
    Ok(out)
}

/// Parses a JSON array of steps from a request body or model response.
pub fn parse_steps(v: &Value) -> R<Vec<StepSpec>> {
    let arr = v
        .as_array()
        .ok_or_else(|| bad("Steps must be a list of step objects."))?;
    let mut out = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let n = item["n"].as_u64().map_or(i + 1, |x| x as usize);
        let needs = item["needs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_u64().map(|u| u as usize))
            .collect();
        out.push(StepSpec {
            n,
            kind: s(&item["kind"]),
            role: s(&item["role"]),
            title: s(&item["title"]),
            detail: s(&item["detail"]),
            model: s(&item["model"]),
            effort: item["effort"]
                .as_str()
                .filter(|e| !e.is_empty())
                .map(str::to_string),
            needs,
        });
    }
    Ok(out)
}

fn schema() -> Value {
    let role_ids: Vec<&str> = ROLES.iter().map(|r| r.id.as_str()).collect();
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["steps"],
        "properties": {
            "steps": {
                "type": "array",
                "minItems": 1,
                "maxItems": MAX_STEPS,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["n", "kind", "role", "title", "detail", "needs"],
                    "properties": {
                        "n": { "type": "integer", "minimum": 1, "maximum": MAX_STEPS },
                        "kind": { "type": "string", "enum": ALLOWED_KINDS },
                        "role": { "type": "string", "enum": role_ids },
                        "title": { "type": "string" },
                        "detail": { "type": "string" },
                        "needs": { "type": "array", "items": { "type": "integer" } }
                    }
                }
            }
        }
    })
}

const PROMPT: &str = "You draft a short, acyclic multi-step Plan for Eomara AI. Return JSON with a `steps` array (1 to 12 steps). Each step has `n` (1..N), `kind` (`passages` to search a Knowledge collection, `agent` to run a coding/research agent role, or `review` to review code changes in the isolated copy), `role` (an agent role id, ignored unless kind is agent), `title` (short imperative), `detail` (clear instructions or search query), and `needs` (array of earlier step `n` numbers it depends on). Use only `passages` when a collection is available and `review` only after an `agent` step in a folder. Never invent tools or circular dependencies.";

/// Lets a model propose a Plan (at most 2 attempts), validates it in Rust, and stores it in `ready` or `failed`.
/// Never starts the Plan automatically (LR-18).
pub async fn propose(
    app: &S,
    user: &str,
    mission_id: &str,
    goal: &str,
    mode: &str,
    (has_folder, has_knowledge): (bool, bool),
    chosen_model: Option<&str>,
) -> R<()> {
    let chosen = chosen_model
        .filter(|m| !m.is_empty())
        .map(str::to_string)
        .or_else(|| crate::models::for_work(app, user, "code"));
    let model = match app.llm.pick(chosen.as_deref()).await {
        Ok(m) => m,
        Err(e) => {
            fail_planning(app, mission_id, &e.msg)?;
            return Err(e);
        }
    };
    let context = format!(
        "Goal:\n{}\n\nAvailable resources: folder={has_folder}, knowledge_collection={has_knowledge}.",
        wrap_untrusted("goal", &clip(goal, 4000))
    );
    let mut last_err = String::from("The model did not produce a valid Plan.");
    for attempt in 1..=2 {
        let _lane = if !crate::llm::is_cloud(&model.name) {
            Some(app.llm.take_lane().await)
        } else {
            None
        };
        let prompt = if attempt == 1 {
            context.clone()
        } else {
            format!(
                "{context}\n\nYour previous draft was rejected: {last_err}\nFix it and return valid JSON."
            )
        };
        let req = Req {
            model: model.name.clone(),
            system: PROMPT.into(),
            messages: vec![Msg::user(prompt)],
            schema: Some(schema()),
            max_tokens: Some(if model.provider.is_some() { 4096 } else { 1500 }),
            ..Default::default()
        };
        match app.llm.run(&req, &mut |_| {}).await {
            Ok(ans) => {
                if let Some(v) = crate::review::json_in(&ans.text) {
                    match parse_steps(&v["steps"]).and_then(|s| validate(&s, mode)) {
                        Ok(valid) => {
                            super::replace_steps(app, mission_id, &valid)?;
                            app.db.exec(
                                "UPDATE missions SET state='ready', why='', why_code='', rev=rev+1, updated_at=?2 WHERE id=?1",
                                (mission_id, now()),
                            )?;
                            super::event(
                                app,
                                mission_id,
                                None,
                                "planned",
                                "AI proposed a Plan. Review and edit it before starting.",
                            );
                            return Ok(());
                        }
                        Err(e) => last_err = e.msg,
                    }
                } else {
                    last_err = "The model answer was not valid JSON.".into();
                }
            }
            Err(e) => last_err = e.msg,
        }
    }
    fail_planning(app, mission_id, &last_err)?;
    Ok(())
}

fn fail_planning(app: &S, mission_id: &str, why: &str) -> R<()> {
    app.db.exec(
        "UPDATE missions SET state='failed', why=?2, why_code='plan_failed', updated_at=?3 WHERE id=?1",
        (mission_id, why, now()),
    )?;
    super::event(app, mission_id, None, "failed", why);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(n: usize, kind: &str, needs: &[usize]) -> StepSpec {
        StepSpec {
            n,
            kind: kind.into(),
            role: if kind == "agent" {
                "engineer".into()
            } else {
                String::new()
            },
            title: format!("Step {n}"),
            detail: "Do work".into(),
            model: String::new(),
            effort: None,
            needs: needs.to_vec(),
        }
    }

    #[test]
    fn validates_good_plan_and_rejects_cycles_turbo_and_overflow() {
        let ok = validate(
            &[
                step(1, "passages", &[]),
                step(2, "agent", &[1]),
                step(3, "review", &[2]),
            ],
            "auto",
        );
        assert!(ok.is_ok());
        assert!(validate(&[step(1, "agent", &[])], "turbo").is_err());
        assert!(validate(&[step(1, "agent", &[2]), step(2, "agent", &[1])], "ask").is_err());
        assert!(validate(&[step(1, "agent", &[1])], "ask").is_err());
        assert!(validate(&[step(1, "pilot", &[])], "ask").is_err());
        let too_many: Vec<StepSpec> = (1..=13).map(|n| step(n, "agent", &[])).collect();
        assert!(validate(&too_many, "ask").is_err());
    }
}
