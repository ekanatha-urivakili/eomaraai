//! The skills ("/review", "/explain", …) and the agent roles. Both are data files, so they can be read and changed as text.
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Skills {
    pub grounded: String,
    pub skills: Vec<Skill>,
}
#[derive(Deserialize, Serialize, Clone)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub hint: String,
    pub input: String,
    #[serde(default, skip_serializing)]
    pub open: bool,
    #[serde(default, skip_serializing)]
    pub guidance: String,
}
#[derive(Deserialize, Clone)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub kind: String,
    pub step_budget: usize,
}

pub static SKILLS: LazyLock<Skills> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/skills.json")).expect("skills.json")
});
pub static ROLES: LazyLock<Vec<Role>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/roles.json")).expect("roles.json"));

/// Suggested tool servers. Nothing here is started or contacted before the owner adds it.
pub static CONNECTORS: LazyLock<serde_json::Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/connectors.json")).expect("connectors.json")
});

static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(```|\b(func\s+\w+|fn\s+\w+\s*[(<]|package\s+\w+;|import\s+\(|def\s+\w+\s*\(|class\s+\w+\s*[:({]|select\s.+\sfrom\s|panicked at|panic:|stack\s*trace|traceback|\w+(Error|Exception):|dockerfile|golang|typescript|python|kubernetes)|\w\.(go|ts|tsx|py|sql|ya?ml|json|sh|rs|cs)\b)").expect("pattern")
});
static DESIGN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(hld|lld|(high|low)[- ]level\s+design|system\s+design|(software|system|cloud|solution)s?\s+architecture|architecture\s+(of|for)|sequence\s+diagram|er\s+diagram|threat\s+model|scalability|latency\s+budget|microservices?|monolith)\b").expect("pattern")
});
/// A short hint about the form of the answer, for a message that names no skill. Plain rules, no model.
pub fn hint(text: &str, picture: bool) -> Option<&'static str> {
    let start = &text[..text.floor_char_boundary(4096)];
    if picture {
        Some(
            "You can see the picture, but a chat reply cannot change it. Only if the user asks for a changed picture, answer in one sentence that they can attach the photo and type /generate-image followed by the change. Otherwise answer the question and do not mention this.",
        )
    } else if CODE.is_match(start) {
        Some(
            "Where the answer has code, make it complete and idiomatic, with errors and edge cases handled.",
        )
    } else if DESIGN.is_match(start) {
        Some(
            "Structure the answer with clear trade-offs and what can fail, and add a short Mermaid diagram where it helps.",
        )
    } else {
        None
    }
}

/// The skill that a message names with its first word, as in "/explain".
pub fn skill_of(text: &str) -> Option<&'static Skill> {
    let id = text.split_whitespace().next()?.strip_prefix('/')?;
    SKILLS
        .skills
        .iter()
        .find(|s| s.id.trim_start_matches('/').eq_ignore_ascii_case(id))
}
pub fn guidance(s: &Skill) -> String {
    if s.open {
        s.guidance.clone()
    } else {
        format!("{} {}", s.guidance, SKILLS.grounded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hints_follow_the_words_of_a_message() {
        let code = "Where the answer has code";
        for x in [
            "why does main.rs not build?",
            "```\nx\n```",
            "TypeError: x is undefined",
            "def add(a, b): fix it",
        ] {
            assert!(hint(x, false).is_some_and(|h| h.starts_with(code)), "{x}");
        }
        assert!(
            hint("Compare a monolith with microservices", false)
                .is_some_and(|h| h.contains("trade-offs"))
        );
        for x in [
            "Write a poem about the class of 1999",
            "What is the capital of France?",
            "I love the architecture in Rome",
            "",
        ] {
            assert_eq!(hint(x, false), None, "{x}");
        }
        assert!(hint("What is this?", true).is_some_and(|h| h.contains("/generate-image")));
        hint(&"ä".repeat(5000), false); // cut inside a character
    }
    #[test]
    fn suggested_servers_are_complete() {
        let mut ids = std::collections::HashSet::new();
        for c in CONNECTORS.as_array().unwrap() {
            assert!(ids.insert(c["id"].as_str().unwrap()), "twice: {c}");
            assert!(c["category"].is_string(), "{c}");
            // A new server asks. Only the owner makes that less.
            assert!(
                ["ask", "read_only"].contains(&c["policy"].as_str().unwrap()),
                "{c}"
            );
            assert!(!c["id"].as_str().unwrap().is_empty() && c["description"].is_string());
            let e = c["endpoint"].as_str().unwrap_or("");
            match c["transport"].as_str().unwrap() {
                "streamable_http" => {
                    let here = e.starts_with("http://127.0.0.1:");
                    assert!(e.starts_with("https://") || here, "{c}");
                    assert!(c["docs"].as_str().unwrap().starts_with("https://"), "{c}");
                    let how = c["access"].as_str().unwrap();
                    assert!(
                        ["sign_in", "own_app", "token", "none"].contains(&how),
                        "{c}"
                    );
                    // What the owner has to bring is said before the person starts.
                    assert!(
                        !["own_app", "token"].contains(&how) || c["needs"].is_string(),
                        "{c}"
                    );
                    if let Some(r) = c["reading"].as_str() {
                        assert!(r.starts_with(e.trim_end_matches('/')), "{c}");
                    }
                }
                "stdio" => assert!(
                    !e.contains("://")
                        && (!e.contains("npx") || e.rsplit('@').next().unwrap().contains('.')),
                    "a fixed version: {c}"
                ),
                other => assert_eq!(other, "builtin"),
            }
        }
    }
}
