//! How much work a model puts into an answer. A person picks one of five levels, and each model gets the nearest one it has.
//!
//! Some models have such a setting of their own. Others can only think or not, and the rest cannot even do that: for those the
//! app makes the levels itself, with thinking, a sentence in the request, and the number of steps an agent may take.
use crate::{
    app::S,
    err::{R, bad},
    http::Body,
};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}
use Effort::*;
pub const ALL: [Effort; 5] = [Low, Medium, High, Xhigh, Max];
/// The levels that the app makes itself.
pub const OWN: [Effort; 3] = [Low, Medium, High];

/// Who makes the levels of a model. The page says it, because "Low" of a small local model is not that of a large one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// The model has the setting.
    Model,
    /// The model can only think or not think.
    Thinking,
    /// The model has neither, so only the request and the steps of an agent differ.
    #[default]
    Guidance,
}

impl Effort {
    pub fn name(self) -> &'static str {
        match self {
            Low => "low",
            Medium => "medium",
            High => "high",
            Xhigh => "xhigh",
            Max => "max",
        }
    }
    pub fn read(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "extra" => Some(Xhigh),
            n => ALL.into_iter().find(|e| e.name() == n),
        }
    }
    /// The level below, for a provider that refuses this one.
    pub fn below(self) -> Option<Self> {
        ALL.into_iter().rfind(|e| *e < self)
    }
    /// The nearest level that a model has: the same, else the next lower one, else its lowest.
    pub fn nearest(self, has: &[Effort]) -> Option<Self> {
        has.iter()
            .copied()
            .filter(|e| *e <= self)
            .max()
            .or_else(|| has.iter().copied().min())
    }
    /// The steps that an agent may take, from those of its role.
    pub fn steps(self, budget: usize) -> usize {
        let n = match self {
            Low => budget.div_ceil(2),
            Medium => budget,
            High => budget * 3 / 2,
            Xhigh => budget * 2,
            Max => budget * 3,
        };
        n.clamp(budget.min(4), budget.max(MOST_STEPS))
    }
}
const MOST_STEPS: usize = 100;

/// What a model without a setting of its own is told.
pub fn guidance(e: Effort) -> &'static str {
    match e {
        Low => "Answer briefly and directly. Leave out what was not asked for.",
        Medium => "",
        High | Xhigh | Max => {
            "Be thorough. Consider the cases that are easy to miss, and check your answer before you write it."
        }
    }
}

/// A level from a request. Nothing, or an empty text, is the default of the model.
pub fn of(v: &Value) -> R<Option<Effort>> {
    match v.as_str() {
        None if v.is_null() => Ok(None),
        Some("" | "default") => Ok(None),
        t => t.and_then(Effort::read).map(Some).ok_or_else(|| {
            bad("The effort must be low, medium, high, extra or max.").code("bad_effort")
        }),
    }
}
/// The level for one job: what the request says, then the choice for this kind of work, then the general one.
/// An app that only knows how to switch thinking on and off keeps what it had.
pub fn chosen(app: &S, user: &str, b: &Body, work: Option<&str>) -> R<Option<Effort>> {
    if !b.0["effort"].is_null() {
        return of(&b.0["effort"]);
    }
    if !b.0["think"].is_null() {
        return Ok(None);
    }
    let p = &app.settings(user)["preferences"];
    let saved = |v: &Value| v.as_str().and_then(Effort::read);
    Ok(work
        .and_then(|w| saved(&p["work_efforts"][w]))
        .or_else(|| saved(&p["effort"])))
}

// ---- what models can do ----
/// The numbers at the start of a name part: `5.2-pro` is 5 and 2.
fn version(t: &str) -> Option<(u32, u32)> {
    let t = t.split('-').next()?;
    let mut n = t.split('.');
    let major = n.next()?.parse().ok()?;
    Some((major, n.next().and_then(|x| x.parse().ok()).unwrap_or(0)))
}
/// OpenAI does not list which models reason, so the name has to say it. One that is not known gets no setting, because a model
/// that does not reason refuses the whole request.
pub fn openai(id: &str) -> Vec<Effort> {
    if id.contains("chat") {
        return vec![];
    }
    let series = id
        .strip_prefix('o')
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    match id.strip_prefix("gpt-").and_then(version) {
        Some(v) if v >= (5, 2) => vec![Low, Medium, High, Xhigh],
        Some((5, _)) => vec![Low, Medium, High],
        None if series => vec![Low, Medium, High],
        _ => vec![],
    }
}
pub fn gemini(id: &str) -> Vec<Effort> {
    let Some(rest) = id.strip_prefix("gemini-") else {
        return vec![];
    };
    if version(rest).is_some_and(|v| v < (2, 5)) {
        return vec![];
    }
    let mut l = vec![Low, Medium, High];
    if ["4-neon", "4-hydrogen", "helium"]
        .iter()
        .any(|m| rest.starts_with(m))
    {
        l.push(Xhigh);
    }
    l
}
/// The levels of a Claude model, from the list of its provider, and the one it uses when nobody chooses.
pub fn claude(id: &str, capabilities: &Value) -> (Vec<Effort>, Option<Effort>) {
    let e = &capabilities["effort"];
    if e["supported"] != true {
        return (vec![], None);
    }
    let l: Vec<Effort> = ALL
        .into_iter()
        .filter(|x| e[x.name()]["supported"] == true)
        .collect();
    let medium = ["opus-5-6", "opus-5-5", "sonnet-5-6", "haiku-5-5"]
        .iter()
        .any(|m| id.contains(m));
    let default = if medium { Medium } else { High };
    let default = default.nearest(&l);
    (l, default)
}
/// The words for thinking that a local model knows. Most know only on and off.
pub fn ollama(show: &Value) -> Vec<Effort> {
    let mut l: Vec<Effort> = show["thinking"]["values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().and_then(Effort::read))
        .collect();
    l.sort_unstable();
    l.dedup();
    l
}
/// Tokens for the thoughts of an older Claude model, which takes a number and not a level.
pub fn budget(e: Effort) -> u32 {
    match e {
        Low => 0,
        Medium => 4096,
        High => 12_000,
        Xhigh | Max => 24_000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_model_gets_the_nearest_level_it_has() {
        assert_eq!(Max.nearest(&OWN), Some(High));
        assert_eq!(Xhigh.nearest(&[Low, High, Max]), Some(High));
        assert_eq!(Low.nearest(&[Medium, High]), Some(Medium));
        assert_eq!(High.nearest(&[]), None);
        assert_eq!((Max.below(), Low.below()), (Some(Xhigh), None));
    }
    #[test]
    fn levels_are_read_from_a_request() {
        assert_eq!(of(&json!("Extra")).unwrap(), Some(Xhigh));
        assert_eq!(of(&json!("xhigh")).unwrap(), Some(Xhigh));
        assert_eq!(of(&Value::Null).unwrap(), None);
        assert_eq!(of(&json!("")).unwrap(), None);
        assert!(of(&json!("huge")).is_err() && of(&json!(3)).is_err());
    }
    #[test]
    fn steps_grow_with_the_effort() {
        let l = ALL.map(|e| e.steps(20));
        assert_eq!(l, [10, 20, 30, 40, 60]);
        assert_eq!(Max.steps(50), 100);
        assert_eq!(Low.steps(1), 1);
        assert_eq!(Low.steps(6), 4);
    }
    #[test]
    fn names_say_what_a_cloud_model_can_do() {
        assert_eq!(openai("gpt-5.2-pro"), [Low, Medium, High, Xhigh]);
        assert_eq!(openai("gpt-6"), [Low, Medium, High, Xhigh]);
        assert_eq!(openai("gpt-5-mini"), OWN);
        assert_eq!(openai("o4-mini"), OWN);
        for none in ["gpt-4o", "gpt-4.1", "gpt-5-chat-latest", "omni", "llama-3"] {
            assert!(openai(none).is_empty(), "{none}");
        }
        assert_eq!(gemini("gemini-2.5-flash"), OWN);
        assert_eq!(gemini("gemini-flash-latest"), OWN);
        assert_eq!(gemini("gemini-4-neon").last(), Some(&Xhigh));
        assert!(gemini("gemini-2.0-flash").is_empty() && gemini("gemma-4").is_empty());
    }
    #[test]
    fn claude_says_itself_what_it_can_do() {
        let yes = json!({ "supported": true });
        let c = json!({ "effort": { "supported": true, "low": yes, "medium": yes, "high": yes, "xhigh": null, "max": yes } });
        assert_eq!(
            claude("claude-sonnet-5-6", &c),
            (vec![Low, Medium, High, Max], Some(Medium))
        );
        assert_eq!(claude("claude-opus-4-6", &c).1, Some(High));
        assert_eq!(claude("claude-haiku-4-5", &json!({})), (vec![], None));
    }
    #[test]
    fn a_local_model_may_have_words_for_it() {
        let words =
            json!({ "thinking": { "values": ["low", "medium", "high"], "default": "medium" } });
        assert_eq!(ollama(&words), OWN);
        assert!(ollama(&json!({ "thinking": { "values": [false, true] } })).is_empty());
    }
}
