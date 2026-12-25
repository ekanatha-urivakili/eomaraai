//! Long architecture documents: high-level and low-level design, data model, interfaces, operations, phases and risks.
//!
//! A small local model loses the thread in one long answer and stops early. So it first makes a short plan, and then writes one
//! part at a time with that plan at hand. A cloud model writes the whole document in one answer.
use crate::{
    app::S,
    err::R,
    guard::wrap_untrusted,
    llm::{Delta, Msg, Req, s},
    meaning::Near,
    prompt::{self, Fit, Turn},
};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub const ID: &str = "design-doc";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Overview,
    High,
    Low,
    Data,
    Interfaces,
    Operations,
    Phases,
    Risks,
}
use Part::*;
const ALL: [Part; 8] = [
    Overview, High, Low, Data, Interfaces, Operations, Phases, Risks,
];
impl Part {
    fn title(self) -> &'static str {
        match self {
            Overview => "Overview and requirements",
            High => "High-level design (HLD)",
            Low => "Low-level design (LLD)",
            Data => "Data model",
            Interfaces => "APIs and events",
            Operations => "Security, scaling and operations",
            Phases => "Implementation phases",
            Risks => "Decisions and risks",
        }
    }
    fn task(self) -> &'static str {
        match self {
            Overview => {
                "Say in one paragraph what the system does and for whom. Then a list of functional requirements, a table of non-functional requirements with a target number for each (columns Quality, Target, Why), and a list of the assumptions you make."
            }
            High => {
                "Begin with one Mermaid diagram: a code block that starts with ```mermaid and then flowchart TB, with a subgraph for each layer (clients, edge, services, data, outside systems) and 8 to 16 boxes, every one connected. Then describe step by step how the main request travels through these parts, and say how the parts talk to each other and why."
            }
            Low => {
                "For each of the flows, draw a Mermaid sequenceDiagram with autonumber and explain its steps by number, with what happens when a step fails."
            }
            Data => {
                "Begin with one Mermaid diagram: a code block that starts with ```mermaid and then erDiagram, with 5 to 9 tables, their most important columns, and their relations. Then a table with columns Table, Purpose, Store, Keys and indexes. Then say how data is split, cached and kept consistent."
            }
            Interfaces => {
                "Give a table of the main endpoints with columns Method, Path, Purpose, Errors. Then one complete example request and response as JSON. Then a table of the events with columns Event, Sent by, Read by, Content. Say how repeated requests, versions and limits are handled."
            }
            Operations => {
                "Write one ### heading each for: sign-in and permissions, protection of data, scaling with numbers, caching, what happens when a part fails, monitoring with the most important alerts, and deployment. Be concrete for this system."
            }
            Phases => {
                "For each phase: its goal, the work in detail as a numbered list, what is delivered, how it is tested, and when it is done."
            }
            Risks => {
                "Give a table of the main decisions with columns Decision, Other option, Why, Cost. Then a table of the main risks with columns Risk, Likelihood, Effect, Answer to it. Then the open questions for the owner of the product."
            }
        }
    }
}

static MAKE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(create|make|write|design|draft|prepare|generate|produce|build|give|provide|need|want|architect)\b").expect("pattern")
});
static TOPIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(architectures?|architectural|hlds?|llds?|(high|low)[- ]level\s+designs?|(system|technical|solution|software)\s+design|design\s+doc(ument)?)\b").expect("pattern")
});
static DEPTH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\b(hlds?|llds?|(high|low)[- ]level|phase\s?-?wise|phases?|documents?|docs?|documentation|markdown|pdf|in[- ]depth|detailed|in\s+detail|implementation\s+(plan|details?)|end[- ]to[- ]end)\b|\.md\b)").expect("pattern")
});
/// Work on a document that exists already, or a question about one.
static OTHER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(^\s*(what|how|why|which|who|when|where|is|are|does|do|did|explain|compare|save|export|convert|download|print|open|show|preview|fix|change|update|add|remove|shorten|translate|summari[sz]e|review)\b|\b(summary|review|translation)\s+of\b)").expect("pattern")
});

/// The parts to write, when a message asks for such a document. Plain rules, no model.
pub fn wanted(text: &str) -> Option<Vec<Part>> {
    let t = text.trim();
    let start = &t[..t.floor_char_boundary(2000)];
    let command = crate::catalog::skill_of(t).is_some_and(|k| k.id == ID);
    if !command {
        let asks = MAKE.is_match(start) && TOPIC.is_match(start) && DEPTH.is_match(start);
        if t.starts_with('/') || !asks || OTHER.is_match(start) {
            return None;
        }
    }
    Some(parts(start))
}
static RE_HIGH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(hlds?|high[- ]level)\b").expect("pattern"));
static RE_LOW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(llds?|low[- ]level)\b").expect("pattern"));
static RE_SEQ: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(sequence\s+diagrams?)\b").expect("pattern"));
static RE_DATA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(data\s+models?|er\s+diagrams?|database\s+(design|schema)|schemas?)\b")
        .expect("pattern")
});
static RE_IFACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(apis?|endpoints?|events?)\b").expect("pattern"));
static RE_OPS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(security|scaling|scalability|deployment|operations|monitoring)\b")
        .expect("pattern")
});
static RE_PHASES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(phases?|phase\s?-?wise|roadmap|implementation\s+(plan|details?))\b")
        .expect("pattern")
});
static RE_RISKS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(risks?|trade-?offs?|decisions?)\b").expect("pattern"));
fn parts(text: &str) -> Vec<Part> {
    let mut out = vec![];
    if RE_HIGH.is_match(text) {
        out.push(High);
    }
    if RE_LOW.is_match(text) {
        out.extend([Low, Data, Interfaces]);
    } else if RE_SEQ.is_match(text) {
        out.push(Low);
    }
    if RE_DATA.is_match(text) {
        out.push(Data);
    }
    if RE_IFACE.is_match(text) {
        out.push(Interfaces);
    }
    if RE_OPS.is_match(text) {
        out.push(Operations);
    }
    if RE_PHASES.is_match(text) {
        out.push(Phases);
    }
    if RE_RISKS.is_match(text) {
        out.push(Risks);
    }
    // One extra word such as "secure API" does not narrow a request for a whole architecture.
    let narrow = out.contains(&High) || out.contains(&Low) || out.contains(&Phases);
    ALL.into_iter()
        .filter(|p| !narrow || *p == Overview || out.contains(p))
        .collect()
}

const DRAW: &str = "Mermaid rules: use short ids of letters only, put a label with special characters in double quotes, write [(Name)] for storage, {{Name}} for queues and [Name] for everything else, and use no colors, styles or comments.";
const TALK: &str = "Mermaid rules: first one line for each participant, such as: participant A as Order API. Use only 3 to 7 participants that take part, short ids of letters only, the plain name without brackets, and these ids in every message. Close every alt, opt and loop with end. Use no colors, styles or comments.";
/// For a model that writes the whole document in one answer.
pub fn outline(parts: &[Part]) -> String {
    let mut out = String::from(
        "Write a complete architecture document in Markdown, and nothing before or after it. Start with one # title. Then these parts, each with a ## heading and a number, in depth and concrete for this system:\n",
    );
    for (i, p) in parts.iter().enumerate() {
        out.push_str(&format!("{}. {}: {}\n", i + 1, p.title(), p.task()));
    }
    out.push_str(&format!("{DRAW} Every sequenceDiagram has autonumber as its second line. The page draws the diagrams and saves the document as Markdown or PDF, so never say that you cannot make files."));
    out
}

pub enum Out<'a> {
    Text(&'a str),
    /// What is being written, and how far it is.
    At(Value),
    Fit(&'a Fit),
}
pub struct Job<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub turns: &'a [Turn],
    pub near: &'a Near,
    /// What is remembered about the person.
    pub extra: &'a str,
    pub parts: &'a [Part],
    pub context: usize,
}

struct Plan {
    title: String,
    summary: String,
    components: Vec<[String; 3]>,
    /// The place of each component in `LAYERS`.
    layers: Vec<usize>,
    flows: Vec<(String, String)>,
    phases: Vec<(String, String, i64)>,
}
const PLAN: &str = "First make the plan for an architecture document about what the user asks for. Do not write the document yet. Give: title, of at most eight words; summary, two sentences with the most important choices; the 7 to 12 components of the system by layer, each with its purpose in at most ten words and one concrete technology: clients, what a person uses, such as a web app or a mobile app; edge, such as a gateway or a load balancer; services, the 3 to 5 programs that do the work; data, such as databases, caches, search and queues; outside, services of other companies, such as payment; flows, the 3 most important flows through the system, each with a name of two to five words, such as Place an order, and one sentence; phases, 3 to 5 implementation phases in order, each with a name, a goal of one sentence and the number of weeks.";
const USER: &str = "User";
const LAYERS: [(&str, &str); 5] = [
    ("clients", "Clients"),
    ("edge", "Edge"),
    ("services", "Services"),
    ("data", "Data"),
    ("outside", "Outside systems"),
];
static QUEUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(queues?|brokers?|kafka|rabbitmq|nats|pulsar|sqs|event bus|message bus)\b")
        .expect("pattern")
});
/// A name of a phase with a number of its own, `Phase 1: Base`, or with its weeks behind it. Both are written by the document.
static PHASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^phase\s+\d+\s*[:.–-]\s*|\s*[(,:-]?\s*\b(weeks? count|duration|weeks)\s*:\s*\d.*$|\s*\(\d+ weeks?\)$").expect("pattern")
});
static KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s(primary|pk|foreign|fk)\b").expect("pattern"));
/// `participant A as [Name]`: brackets belong to flowcharts, and would be drawn as text.
static BOXED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^(\s*(?:participant|actor)\s+\S+\s+as\s+)[\[({]+"?(.*?)"?[\])}]+\s*$"#)
        .expect("pattern")
});
/// `1. ` before the text of a message, which autonumber shows a second time.
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(\s*[^:]*?--?(?:>>?|x|\))[^:]*:\s*)(?:(?:step\s+)?\d+\s*[.):]\s+)")
        .expect("pattern")
});
/// Extracts the outermost JSON object from text that may be wrapped in a markdown fence.
fn json_object(text: &str) -> &str {
    text.find('{')
        .zip(text.rfind('}'))
        .filter(|(a, b)| a < b)
        .map_or(text.trim(), |(a, b)| &text[a..=b])
}
const MAP: &str = "Here is the plan for an architecture. List 8 to 16 connections between its components, in the order in which the most important request travels. It begins at User and goes through a client and the edge to the services, and from them to the data and the outside systems. Every component has at least one connection. The label says in at most four words what goes over the connection.";
const TABLES: &str = "Here is the plan for an architecture. Give its data model: 5 to 7 tables with singular names, each with 3 to 6 of its most important columns, and the relations between the tables. Write each column as name, type and key, for example: id uuid primary, or: customer_id uuid foreign, or: total decimal. Every table has at least one relation. In a relation of kind one to many, from is the one, and to is the many. The label is a verb. In the relations, write the names of the tables exactly as before.";
const KINDS: [(&str, &str); 3] = [
    ("one to many", "||--o{"),
    ("one to one", "||--||"),
    ("many to many", "}o--o{"),
];
fn tables_schema() -> Value {
    let text = json!({ "type": "string" });
    let kinds: Vec<&str> = KINDS.iter().map(|k| k.0).collect();
    json!({ "type": "object", "properties": {
        "tables": { "type": "array", "minItems": 5, "maxItems": 8, "items": { "type": "object", "properties": { "name": text, "columns": { "type": "array", "minItems": 3, "maxItems": 7, "items": text } }, "required": ["name", "columns"] } },
        "relations": { "type": "array", "minItems": 4, "maxItems": 12, "items": { "type": "object", "properties": { "from": text, "to": text, "kind": { "type": "string", "enum": kinds }, "label": text }, "required": ["from", "to", "kind", "label"] } },
    }, "required": ["tables", "relations"] })
}
/// A name that Mermaid can read: `Order Item` becomes `Order_Item`.
fn word(v: &Value) -> String {
    let said = s(v);
    let first = said.split('(').next().unwrap_or_default().trim();
    let mut out = String::new();
    for c in first.chars().take(40) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_end_matches('_');
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("n{out}");
    }
    out.into()
}
/// The data model as a diagram, or nothing when the answer has too few tables or relations.
fn data_model(answer: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json_object(answer)).ok()?;
    let mut names: Vec<String> = vec![];
    // Each column that ends in `_id`, with the number of its table.
    let mut pointers: Vec<(usize, String)> = vec![];
    let mut boxes = String::new();
    for t in v["tables"].as_array().into_iter().flatten() {
        let name = word(&t["name"]).to_uppercase();
        if name.is_empty() || names.contains(&name) || names.len() == 12 {
            continue;
        }
        let mut seen: Vec<String> = vec![];
        let mut rows = String::new();
        for c in t["columns"].as_array().into_iter().flatten() {
            // `customer_id uuid foreign`: short, because a small model reaches its length limit with an object for each column.
            let said = s(c).replace([',', ':'], " ");
            let mut parts = said.split_whitespace();
            let mut next = || word(&json!(parts.next().unwrap_or_default())).to_lowercase();
            let (col, mut kind) = (next(), next());
            if col.is_empty() || seen.contains(&col) || seen.len() == 10 {
                continue;
            }
            if ["", "primary", "foreign", "pk", "fk"].contains(&kind.as_str()) {
                kind = "text".into();
            }
            let key = match KEY.find(&said).map(|m| m.as_str().trim().to_lowercase()) {
                Some(k) if k.starts_with('p') => " PK",
                Some(_) => " FK",
                None => "",
            };
            rows.push_str(&format!("    {} {col}{key}\n", kind));
            if let Some(to) = col.strip_suffix("_id") {
                pointers.push((names.len(), to.to_string()));
            }
            seen.push(col);
        }
        if !rows.is_empty() {
            boxes.push_str(&format!("  {name} {{\n{rows}  }}\n"));
            names.push(name);
        }
    }
    // `Order Items` in a relation is the table `ORDER_ITEM`.
    let plain = |n: &str| letters(n).trim_end_matches('s').to_string();
    let find = |n: &str| names.iter().position(|x| plain(x) == plain(n));
    let mut lines = String::new();
    let mut known: Vec<(usize, usize)> = vec![];
    let mut join = |a: usize, b: usize, sign: &str, label: &str| {
        if !known.contains(&(a, b)) && !known.contains(&(b, a)) && known.len() < 20 {
            lines.push_str(&format!(
                "  {} {sign} {} : \"{label}\"\n",
                names[a], names[b]
            ));
            known.push((a, b));
        }
    };
    for r in v["relations"].as_array().into_iter().flatten() {
        if let (Some(a), Some(b)) = (find(&word(&r["from"])), find(&word(&r["to"]))) {
            let kind = s(&r["kind"]);
            let sign = KINDS
                .iter()
                .find(|k| k.0 == kind)
                .map_or(KINDS[0].1, |k| k.1);
            join(a, b, sign, &line(&r["label"], 24).replace('"', "'"));
        }
    }
    // A small model forgets relations that its own columns show.
    for (b, to) in &pointers {
        if let Some(a) = find(to).filter(|a| a != b && *b < names.len()) {
            join(a, *b, KINDS[0].1, "has");
        }
    }
    if names.len() < 2 || known.is_empty() {
        return None;
    }
    Some(format!("\n```mermaid\nerDiagram\n{lines}{boxes}```\n"))
}
fn schema() -> Value {
    // The least number is part of the grammar, because a small model likes to stop early.
    let row = |least: usize, keys: &[&str]| {
        let props: serde_json::Map<String, Value> = keys
            .iter()
            .map(|k| {
                let kind = if *k == "weeks" { "integer" } else { "string" };
                (k.to_string(), json!({ "type": kind }))
            })
            .collect();
        json!({ "type": "array", "minItems": least, "items": { "type": "object", "properties": props, "required": keys } })
    };
    let part = |least| row(least, &["name", "purpose", "technology"]);
    json!({ "type": "object", "properties": {
        "title": { "type": "string" }, "summary": { "type": "string" },
        "clients": part(1), "edge": part(0), "services": part(2), "data": part(1), "outside": part(0), "flows": row(2, &["name", "about"]), "phases": row(3, &["name", "goal", "weeks"]),
    }, "required": ["title", "summary", "clients", "edge", "services", "data", "outside", "flows", "phases"] })
}
/// One line, short, and without anything that breaks a table or a diagram.
fn line(v: &Value, most: usize) -> String {
    let t = s(v).replace(['|', '`', '#', '*', '<', '>'], " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > most {
        format!("{}…", t.chars().take(most).collect::<String>().trim_end())
    } else {
        t
    }
}
impl Plan {
    fn read(text: &str, question: &str) -> Self {
        // Some models put the JSON into a code block.
        let inner = text
            .find('{')
            .zip(text.rfind('}'))
            .filter(|(a, b)| a < b)
            .map_or("", |(a, b)| &text[a..=b]);
        let v: Value = serde_json::from_str(inner).unwrap_or_default();
        let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
        let named = |x: &Value| !line(&x["name"], 60).is_empty();
        let mut p = Plan {
            title: line(&v["title"], 90),
            summary: line(&v["summary"], 500),
            components: vec![],
            layers: vec![],
            flows: list("flows")
                .iter()
                .filter(|x| named(x))
                .take(3)
                .map(|f| (line(&f["name"], 60), line(&f["about"], 200)))
                .collect(),
            phases: list("phases")
                .iter()
                .filter(|x| named(x))
                .take(5)
                .enumerate()
                .map(|(i, f)| {
                    let raw = line(&f["name"], 60);
                    let clean = PHASE.replace_all(&raw, "").trim().to_string();
                    let name = if clean.is_empty() {
                        format!("Phase {}", i + 1)
                    } else {
                        clean
                    };
                    (
                        name,
                        line(&f["goal"], 200),
                        f["weeks"].as_i64().unwrap_or(3).clamp(1, 52),
                    )
                })
                .collect(),
        };
        for (at, (id, _)) in LAYERS.iter().enumerate() {
            for c in list(id).iter().filter(|x| named(x)).take(6) {
                let name = line(&c["name"], 60);
                let twice = |c: &[String; 3]| letters(&c[0]) == letters(&name);
                if !p.components.iter().any(twice) {
                    p.components
                        .push([name, line(&c["purpose"], 120), line(&c["technology"], 60)]);
                    p.layers.push(at);
                }
            }
        }
        if p.title.is_empty() {
            let asked = question.trim_start_matches("/design-doc").trim();
            p.title = format!("Architecture: {}", line(&json!(asked), 60));
        }
        if p.flows.is_empty() {
            p.flows = vec![(
                "The main request".into(),
                "The most important thing a user does, from start to end".into(),
            )];
        }
        if p.phases.is_empty() {
            p.phases = [
                ("Foundation", "The base and the first working path"),
                ("Core features", "Everything the first users need"),
                ("Hardening", "Security, scale and recovery"),
                ("Launch", "Release, monitoring and handover"),
            ]
            .map(|(n, g)| (n.into(), g.into(), 3))
            .to_vec();
        }
        p
    }
    fn text(&self) -> String {
        let mut out = format!("Title: {}\n{}\nComponents:\n", self.title, self.summary);
        for ([name, what, how], at) in self.components.iter().zip(&self.layers) {
            out.push_str(&format!("- {name} ({}, {how}): {what}\n", LAYERS[*at].0));
        }
        out.push_str("Flows:\n");
        for (n, a) in &self.flows {
            out.push_str(&format!("- {n}: {a}\n"));
        }
        out.push_str("Phases:\n");
        for (i, (n, g, w)) in self.phases.iter().enumerate() {
            out.push_str(&format!("{}. {n} ({w} weeks): {g}\n", i + 1));
        }
        out
    }
    /// The connections of a diagram that `overview` made, with names in place of ids.
    fn links_in_words(&self, diagram: &str) -> String {
        let name = |id: &str| match id.trim().trim_start_matches('c').parse::<usize>() {
            Ok(i) if i > 0 => self.components.get(i - 1).map_or("", |c| c[0].as_str()),
            _ => USER,
        };
        let mut out = String::new();
        for l in diagram.lines() {
            if let Some((a, b)) = l.split_once(" -->") {
                let (label, b) = b
                    .strip_prefix("|\"")
                    .and_then(|r| r.split_once("\"|"))
                    .unwrap_or(("", b));
                let colon = if label.is_empty() { "" } else { ": " };
                out.push_str(&format!("- {} to {}{colon}{label}\n", name(a), name(b)));
            }
        }
        out
    }
    fn component_table(&self) -> String {
        if self.components.is_empty() {
            return String::new();
        }
        let mut out = String::from("\n| Component | Purpose | Technology |\n|---|---|---|\n");
        for [name, what, how] in &self.components {
            out.push_str(&format!("| {name} | {what} | {how} |\n"));
        }
        out
    }
    /// What the model has to say about the overview: names from a fixed list, so that nothing in the diagram can be loose.
    fn map_schema(&self) -> Value {
        let names: Vec<&str> = self.components.iter().map(|c| c[0].as_str()).collect();
        let mut from = names.clone();
        from.push(USER);
        let text = |list: &[&str]| json!({ "type": "string", "enum": list });
        json!({ "type": "object", "properties": {
            "links": { "type": "array", "items": { "type": "object", "properties": { "from": text(&from), "to": text(&names), "label": { "type": "string" } }, "required": ["from", "to", "label"] } },
        }, "required": ["links"] })
    }
    /// The overview as a diagram, or nothing when the answer connects too few of the components.
    fn overview(&self, answer: &str) -> Option<String> {
        let v: Value = serde_json::from_str(json_object(answer)).ok()?;
        let find = |x: &Value| {
            let n = letters(&s(x));
            if n == letters(USER) {
                return Some(0);
            }
            let at = self.components.iter().position(|c| letters(&c[0]) == n)?;
            Some(at + 1)
        };
        let mut links: Vec<(usize, usize, String)> = vec![];
        for l in v["links"].as_array().into_iter().flatten() {
            let (Some(a), Some(b)) = (find(&l["from"]), find(&l["to"])) else {
                continue;
            };
            let known = links
                .iter()
                .any(|x| (x.0, x.1) == (a, b) || (x.0, x.1) == (b, a));
            if a != b && b != 0 && !known && links.len() < 24 {
                links.push((a, b, line(&l["label"], 28).replace('"', "'")));
            }
        }
        let joined = (1..=self.components.len())
            .filter(|i| links.iter().any(|l| l.0 == *i || l.1 == *i))
            .count();
        if joined < 3 || joined * 3 < self.components.len() * 2 {
            return None;
        }
        // A person uses the clients, whatever the answer says.
        for i in (1..=self.components.len()).filter(|i| self.layers[i - 1] == 0) {
            if !links.iter().any(|l| l.0 == 0 && l.1 == i) {
                links.insert(0, (0, i, String::new()));
            }
        }
        let mut out = String::from("\n```mermaid\nflowchart TB\n");
        if links.iter().any(|l| l.0 == 0) {
            out.push_str("  c0([\"User\"])\n");
        }
        for (at, (id, title)) in LAYERS.iter().enumerate() {
            let inside: Vec<usize> = (1..=self.components.len())
                .filter(|i| self.layers[i - 1] == at)
                .collect();
            if inside.is_empty() {
                continue;
            }
            out.push_str(&format!("  subgraph {id} [\"{title}\"]\n"));
            for i in inside {
                let [name, _, how] = &self.components[i - 1];
                let label = name.replace('"', "'");
                // A service that uses a queue is not one.
                let queue = QUEUE.is_match(name) || (*id == "data" && QUEUE.is_match(how));
                out.push_str(&match (queue, *id) {
                    (true, _) => format!("    c{i}{{{{\"{label}\"}}}}\n"),
                    (_, "data") => format!("    c{i}[(\"{label}\")]\n"),
                    _ => format!("    c{i}[\"{label}\"]\n"),
                });
            }
            out.push_str("  end\n");
        }
        for (a, b, label) in &links {
            if label.is_empty() {
                out.push_str(&format!("  c{a} --> c{b}\n"));
            } else {
                out.push_str(&format!("  c{a} -->|\"{label}\"| c{b}\n"));
            }
        }
        out.push_str("```\n");
        Some(out)
    }
    /// The schedule, with real dates from the next Monday on.
    fn schedule(&self, today: chrono::NaiveDate) -> String {
        use chrono::Datelike;
        let ahead = 7 - i64::from(today.weekday().num_days_from_monday());
        let mut day = today + chrono::Duration::days(ahead);
        let mut table = String::from("\n| Phase | Goal | Weeks |\n|---|---|---|\n");
        let step = match self.phases.iter().map(|p| p.2).sum::<i64>() {
            0..=8 => "1week",
            9..=20 => "2week",
            _ => "1month",
        };
        let mut chart = format!(
            "\n```mermaid\ngantt\n  title Schedule\n  dateFormat YYYY-MM-DD\n  axisFormat %d %b\n  tickInterval {step}\n  section Phases\n"
        );
        for (i, (name, goal, weeks)) in self.phases.iter().enumerate() {
            table.push_str(&format!("| {}. {name} | {goal} | {weeks} |\n", i + 1));
            let plain = name.replace([':', ';', ','], " ");
            chart.push_str(&format!("  {plain} :p{}, {day}, {}d\n", i + 1, weeks * 7));
            day += chrono::Duration::weeks(*weeks);
        }
        format!("{table}{chart}```\n")
    }
}

/// Writes the document with a local model, one part after another.
pub async fn write(app: &S, job: Job<'_>, out: &mut (dyn FnMut(Out) + Send)) -> R<i64> {
    let room = (job.context * 10 / 23).clamp(900, 3000);
    let question = job.turns.last().map_or("", |t| t.content.as_str());
    // The number of steps is known only roughly before there is a plan.
    let guess = job.parts.len() + 1 + if job.parts.contains(&Phases) { 3 } else { 0 };
    out(Out::At(
        json!({ "stage": "writing", "label": "Plan", "at": 1, "of": guess }),
    ));
    let mut spent = 0;
    let plan = {
        let _lane = app.llm.take_lane().await;
        let (turns, fit) = prompt::fit(
            job.system,
            job.turns,
            Some(PLAN),
            job.extra,
            job.context.saturating_sub(room),
            job.near,
        );
        out(Out::Fit(&fit));
        let req = Req {
            model: job.model.into(),
            system: job.system.into(),
            messages: messages(turns),
            schema: Some(schema()),
            max_tokens: Some(room as u32),
            ..Default::default()
        };
        let r = app.llm.run(&req, &mut |_| {}).await?;
        spent += r.output_tokens;
        Plan::read(&r.text, question)
    };
    let mut steps: Vec<(Part, usize)> = vec![];
    for p in job.parts {
        let n = match p {
            Low => plan.flows.len(),
            Phases => plan.phases.len(),
            _ => 1,
        };
        steps.extend((0..n).map(|i| (*p, i)));
    }
    let known = wrap_untrusted("your plan", &plan.text());
    out(Out::Text(&format!("# {}\n", plan.title)));
    if !plan.summary.is_empty() {
        out(Out::Text(&format!("\n{}\n", plan.summary)));
    }
    let mut number = 0;
    for (at, (part, i)) in steps.iter().enumerate() {
        if *i == 0 {
            number += 1;
            out(Out::Text(&format!("\n## {number}. {}\n", part.title())));
        }
        let (label, own, mut task) = match part {
            Low => {
                let (name, about) = &plan.flows[*i];
                let own = format!("{number}.{} {name}", i + 1);
                let task = format!(
                    "Write only about the flow \"{name}\": {about}. Begin with one Mermaid diagram: a code block that starts with ```mermaid, then sequenceDiagram, then autonumber, with 4 to 7 participants and 8 to 16 messages, and with alt and else for the case that goes wrong. Then explain the steps by their numbers. Then say what happens when a step fails or comes twice, and which class or module does what."
                );
                (own.clone(), Some(own), task)
            }
            Phases => {
                let (name, goal, weeks) = &plan.phases[*i];
                let own = format!("Phase {}: {name}", i + 1);
                let task = format!(
                    "Write only about phase {} of the plan, \"{name}\", of {weeks} weeks: {goal}. Give the work in detail as a numbered list of 6 to 10 concrete tasks, each with what is built and how. Then what is delivered, how it is tested, when it is done, and what can go wrong.",
                    i + 1
                );
                (own.clone(), Some(own), task)
            }
            p => (p.title().to_string(), None, p.task().to_string()),
        };
        if *part == Phases && *i == 0 {
            out(Out::Text(&plan.schedule(chrono::Local::now().date_naive())));
        }
        out(Out::Text("\n"));
        if let Some(h) = &own {
            out(Out::Text(&format!("### {h}\n\n")));
        }
        out(Out::At(
            json!({ "stage": "writing", "label": label, "at": at + 2, "of": steps.len() + 1 }),
        ));
        // Between two parts, somebody who waits for a short answer gets a turn.
        let _lane = app.llm.take_lane().await;
        // The model says what is connected, and Rust draws it. Without a usable answer, the model draws it itself.
        let ask = match part {
            High if plan.components.len() > 2 => Some((MAP, plan.map_schema())),
            Data => Some((TABLES, tables_schema())),
            _ => None,
        };
        let mut drawn = false;
        if let Some((what, schema)) = ask {
            let req = Req {
                model: job.model.into(),
                system: job.system.into(),
                messages: messages(vec![Turn {
                    role: "user",
                    content: format!("{what}\n{known}"),
                    files: vec![],
                }]),
                schema: Some(schema),
                max_tokens: Some(room as u32),
                ..Default::default()
            };
            match app.llm.run(&req, &mut |_| {}).await {
                Ok(r) => {
                    spent += r.output_tokens;
                    let made = if *part == High {
                        plan.overview(&r.text).map(|d| {
                            (plan.links_in_words(&d), d, "Describe step by step how the main request travels through these parts, and say how the parts talk to each other and why.")
                        })
                    } else {
                        data_model(&r.text).map(|d| {
                            (d.clone(), d, "Give a table with columns Table, Purpose, Store, Keys and indexes, with exactly the tables of the diagram. Then say how data is split, cached and kept consistent.")
                        })
                    };
                    if let Some((shown, d, rest)) = made {
                        out(Out::Text(&d));
                        // It was made from the answer of a model, so it goes back marked as such.
                        task = format!(
                            "The diagram for this part is in the document already, so do not draw or repeat it. It shows:\n{}\n{rest}",
                            wrap_untrusted("your diagram", &shown)
                        );
                        drawn = true;
                    }
                }
                Err(e) => {
                    tracing::warn!("diagram step failed, letting model draw it: {e:?}");
                }
            }
        }
        let rules = match part {
            Low => TALK,
            High | Data if !drawn => DRAW,
            _ => "Draw no diagram.",
        };
        let others: Vec<&str> = job
            .parts
            .iter()
            .filter(|p| *p != part)
            .map(|p| p.title())
            .collect();
        let others = others.join(", ");
        let guidance = format!(
            "You are writing an architecture document in Markdown, one part at a time, after this plan:\n{known}\nNow write only the part \"{label}\". {task} Use the components of the plan by their names. {rules} Start with the content itself: no title, no remark about the task. These have parts of their own, so leave them out: {others}. Use ### for headings."
        );
        let budget = job.context.saturating_sub(room);
        let (turns, fit) = prompt::fit(
            job.system,
            job.turns,
            Some(&guidance),
            job.extra,
            budget,
            job.near,
        );
        if fit.dropped_messages > 0 || fit.shortened_messages > 0 || !fit.unread_files.is_empty() {
            out(Out::Fit(&fit));
        }
        let req = Req {
            model: job.model.into(),
            system: job.system.into(),
            messages: messages(turns),
            max_tokens: Some(room as u32),
            ..Default::default()
        };
        let mut tidy = Tidy::part(&label);
        let r = app
            .llm
            .run(&req, &mut |d| {
                if let Delta::Text(t) = d {
                    let ready = tidy.push(t);
                    if !ready.is_empty() {
                        out(Out::Text(&ready));
                    }
                }
            })
            .await?;
        spent += r.output_tokens;
        let cut = matches!(r.stop.as_str(), "length" | "max_tokens");
        out(Out::Text(&tidy.end(cut)));
        if cut {
            out(Out::Text(
                "\n*This part reached the length limit of the model. Ask for more about it to go on.*\n",
            ));
        }
        if *part == High {
            out(Out::Text(&plan.component_table()));
        }
    }
    Ok(spent)
}
fn messages(turns: Vec<Turn>) -> Vec<Msg> {
    turns
        .into_iter()
        .map(|t| Msg {
            role: t.role,
            content: t.content,
            ..Default::default()
        })
        .collect()
}

/// Corrects, line by line, what models get wrong in such a document: diagrams without numbers, blocks that are never closed, a
/// code block around everything, and headings of the wrong level.
#[derive(Default)]
pub struct Tidy {
    held: String,
    /// The kind of the open code block.
    fence: Option<String>,
    fence_len: usize,
    wrap_len: usize,
    sequence: bool,
    /// The heading that was written already, when this is one part of a document.
    part: Option<String>,
    /// `3.1` when that heading has a number.
    number: String,
    started: bool,
}
fn letters(t: &str) -> String {
    t.chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect()
}
impl Tidy {
    pub fn whole() -> Self {
        Self::default()
    }
    fn part(heading: &str) -> Self {
        Self {
            part: Some(letters(heading)),
            number: heading
                .split(' ')
                .next()
                .filter(|n| n.starts_with(|c: char| c.is_ascii_digit()))
                .unwrap_or_default()
                .into(),
            ..Default::default()
        }
    }
    pub fn push(&mut self, t: &str) -> String {
        self.held.push_str(t);
        let mut out = String::new();
        while let Some(n) = self.held.find('\n') {
            let line: String = self.held.drain(..=n).collect();
            out.push_str(&self.line(line.trim_end_matches(['\n', '\r'])));
        }
        out
    }
    /// The last line, and the end of a block that is still open. `cut`: the model was stopped, so half a line of a diagram goes.
    pub fn end(&mut self, cut: bool) -> String {
        let rest = std::mem::take(&mut self.held);
        let mut out = String::new();
        if !rest.is_empty() && !(cut && self.fence.is_some()) {
            out = self.line(&rest);
        }
        if self.fence.take().is_some() {
            let close = "`".repeat(self.fence_len.max(3));
            self.fence_len = 0;
            out.push_str(&format!("{close}\n"));
        }
        out
    }
    fn line(&mut self, l: &str) -> String {
        let t = l.trim();
        let ticks = t.chars().take_while(|c| *c == '`').count();
        if ticks >= 3 {
            let kind = t[ticks..].trim().to_lowercase();
            if self.fence.is_some() {
                if kind.is_empty() && ticks >= self.fence_len {
                    self.fence = None;
                    self.fence_len = 0;
                    self.sequence = false;
                    return format!("{}\n", "`".repeat(ticks));
                }
                return format!("{l}\n");
            }
            if ["markdown", "md"].contains(&kind.as_str()) && self.wrap_len == 0 {
                self.wrap_len = ticks;
                return String::new();
            }
            if kind.is_empty() && self.wrap_len > 0 && ticks >= self.wrap_len {
                self.wrap_len = 0;
                return String::new();
            }
            self.fence = Some(kind);
            self.fence_len = ticks;
            self.started = true;
            return format!("{t}\n");
        }
        if let Some(kind) = &self.fence {
            if kind != "mermaid" {
                return format!("{l}\n");
            }
            if t == "sequenceDiagram" {
                self.sequence = true;
                return "sequenceDiagram\n  autonumber\n".into();
            }
            if self.sequence && t.starts_with("autonumber") {
                return String::new();
            }
            if self.sequence {
                return format!("{}\n", BOXED.replace(&NUMBERED.replace(l, "$1"), "$1$2"));
            }
            return format!("{l}\n");
        }
        if let Some(part) = &self.part {
            if !self.started && t.is_empty() {
                return String::new();
            }
            if t.starts_with('#') {
                let level = t.chars().take_while(|c| *c == '#').count();
                let text = t.trim_start_matches('#').trim();
                let own = letters(text);
                let same = !own.is_empty() && (part.contains(&own) || own.contains(part.as_str()))
                    || !self.number.is_empty() && text.split(' ').next() == Some(&self.number);
                if !self.started && same {
                    return String::new();
                }
                self.started = true;
                return format!("{} {text}\n", "#".repeat(level.clamp(3, 6)));
            }
        }
        self.started = true;
        format!("{l}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_overview_is_drawn_from_checked_connections() {
        let part = |n: &str, how: &str| json!({ "name": n, "purpose": "x", "technology": how });
        let p = Plan::read(
            &json!({ "title": "Shop", "clients": [part("Web App", "React")], "services": [part("Order \"API\"", "Rust, Kafka")], "data": [part("Orders DB", "PostgreSQL"), part("Events", "Kafka"), part("orders db", "twice")] }).to_string(),
            "",
        );
        let answer = json!({
            "links": [
                { "from": "Web App", "to": "Order \"API\"", "label": "POST | orders" },
                { "from": "Order \"API\"", "to": "orders db", "label": "SQL" }, { "from": "Orders DB", "to": "Order \"API\"", "label": "rows" },
                { "from": "Order \"API\"", "to": "Events", "label": "order made" }, { "from": "Nobody", "to": "Events", "label": "x" },
            ]
        });
        let d = p.overview(&format!("```json\n{answer}\n```")).unwrap();
        for has in [
            "  c0([\"User\"])\n",
            "  subgraph clients [\"Clients\"]\n    c1[\"Web App\"]\n  end\n",
            "    c2[\"Order 'API'\"]\n",
            "    c3[(\"Orders DB\")]\n    c4{{\"Events\"}}\n",
            "  c0 --> c1\n  c1 -->|\"POST orders\"| c2\n  c2 -->|\"SQL\"| c3\n  c2 -->|\"order made\"| c4\n```\n",
        ] {
            assert!(d.contains(has), "{has} is missing in\n{d}");
        }
        assert!(
            p.links_in_words(&d)
                .starts_with("- User to Web App\n- Web App to Order \"API\": POST orders\n")
        );
        // Too few connections, or no JSON: the model has to draw.
        assert!(p.overview("{\"links\":[]}").is_none());
        assert!(p.overview("sorry").is_none());
    }
    #[test]
    fn the_data_model_is_drawn_from_checked_tables() {
        let col = |n: &str, t: &str, k: &str| json!(format!("{n} {t} {k}"));
        let answer = json!({
            "tables": [
                { "name": "User", "columns": [col("id", "UUID", "primary"), col("E-Mail:", "varchar(255),", ""), col("id", "int", "")] },
                { "name": "Order Item", "columns": [col("id", "uuid", "primary"), col("user_id", "", "foreign")] },
                { "name": "Empty", "columns": [] },
                { "name": "Payment", "columns": ["id uuid primary", "order_item_id uuid foreign", "payment_id uuid", "shop_id uuid foreign"] },
            ],
            "relations": [
                { "from": "users", "to": "OrderItem", "kind": "one to many", "label": "buys \"it\"" },
                { "from": "Order Item", "to": "User", "kind": "one to one", "label": "again" },
                { "from": "User", "to": "Nothing", "kind": "one to one", "label": "x" },
            ]
        });
        assert_eq!(
            data_model(&format!("```json\n{answer}\n```")).unwrap(),
            "\n```mermaid\nerDiagram\n  USER ||--o{ ORDER_ITEM : \"buys 'it'\"\n  ORDER_ITEM ||--o{ PAYMENT : \"has\"\n  USER {\n    uuid id PK\n    varchar e_mail\n  }\n  ORDER_ITEM {\n    uuid id PK\n    text user_id FK\n  }\n  PAYMENT {\n    uuid id PK\n    uuid order_item_id FK\n    uuid payment_id\n    uuid shop_id FK\n  }\n```\n"
        );
        assert!(data_model("{}").is_none());
        assert!(data_model("sorry").is_none());
    }
    #[test]
    fn a_numbered_heading_is_not_written_twice() {
        let mut t = Tidy::part("3.1 Place an order");
        assert_eq!(
            t.push("### 3.1 Order flow in detail\n\nText.\n### 3.1 Later\n"),
            "Text.\n### 3.1 Later\n"
        );
    }
    #[test]
    fn a_phase_has_one_number() {
        for (said, name) in [
            ("Phase 1: Foundation Week count: 6 weeks", "Foundation"),
            ("Phase 2 - Core (4 weeks)", "Core"),
            ("Scale Weeks count: 10 weeks", "Scale"),
            ("Two weeks: hardening", "Two weeks: hardening"),
            ("Phase 1: (3 weeks)", "Phase 1"),
            ("Launch", "Launch"),
        ] {
            let said = json!({ "phases": [{ "name": said, "goal": "x", "weeks": 2 }] });
            assert_eq!(Plan::read(&said.to_string(), "").phases[0].0, name);
        }
    }
    #[test]
    fn messages_are_not_numbered_twice() {
        let mut t = Tidy::whole();
        let out = t.push("```mermaid\nsequenceDiagram\n  A->>B: 1. Buy 2. things\n  B-->>A: 2) ok\n  A->>B: Step 3: Pay\n  A->>B: 3 items\n  Note over A: 4. stays\n  participant C as [Order API]\n  participant D as Billing (new)\n```\n");
        assert!(
            out.contains(
                "A->>B: Buy 2. things\n  B-->>A: ok\n  A->>B: Pay\n  A->>B: 3 items\n  Note over A: 4. stays\n  participant C as Order API\n  participant D as Billing (new)\n"
            ),
            "{out}"
        );
    }
    #[test]
    fn only_a_request_for_a_document_gets_one() {
        let all =
            wanted("Create a detailed architecture document for a hotel booking app").unwrap();
        assert_eq!(all, ALL);
        let shop = wanted("create architecture for an e-commerce platform with HLDs, LLDs in sequence diagrams with mermaid numbering, phasewise implementation details in depth and save it in .md").unwrap();
        assert_eq!(shop, [Overview, High, Low, Data, Interfaces, Phases]);
        assert_eq!(
            wanted("Write an HLD for a chat app").unwrap(),
            [Overview, High]
        );
        assert_eq!(wanted("/design-doc a parking app").unwrap(), ALL);
        for x in [
            "Design the architecture of a chat app",
            "What is an HLD?",
            "Explain the low-level design of this service in detail",
            "save the architecture document as pdf",
            "Write a review of the architecture document",
            "I love the architecture in Rome",
            "/architecture a detailed shop",
            "Create a document about dogs",
            "",
        ] {
            assert_eq!(wanted(x), None, "{x}");
        }
        wanted(&"ä".repeat(3000));
    }
    fn tidy(mut t: Tidy, text: &str) -> String {
        let mut out = String::new();
        for c in text.chars() {
            out.push_str(&t.push(&c.to_string()));
        }
        out + &t.end(false)
    }
    #[test]
    fn sequence_diagrams_are_numbered_once() {
        for x in [
            "```mermaid\nsequenceDiagram\n  A->>B: hi\n```\n",
            "```mermaid\nsequenceDiagram\n    autonumber\n  A->>B: hi\n```\n",
            "```mermaid\nsequenceDiagram\n  A->>B: hi",
        ] {
            assert_eq!(
                tidy(Tidy::whole(), x),
                "```mermaid\nsequenceDiagram\n  autonumber\n  A->>B: hi\n```\n"
            );
        }
    }
    #[test]
    fn a_part_keeps_its_place_in_the_document() {
        let text = "\n## Data model\n\n# Tables\ntext\n```bash\n# a comment\n```\n##### Deep";
        assert_eq!(
            tidy(Tidy::part("Data model"), text),
            "### Tables\ntext\n```bash\n# a comment\n```\n##### Deep\n"
        );
        let wrapped = "```markdown\nHello\n```json\n{}\n```\nBye\n```\n";
        assert_eq!(
            tidy(Tidy::part("X"), wrapped),
            "Hello\n```json\n{}\n```\nBye\n"
        );
        let four = "````mermaid\nsequenceDiagram\n  A->>B: hi\n````\n";
        assert_eq!(
            tidy(Tidy::whole(), four),
            "````mermaid\nsequenceDiagram\n  autonumber\n  A->>B: hi\n````\n"
        );
    }
    #[test]
    fn half_a_line_of_a_diagram_is_left_out() {
        let mut t = Tidy::part("x");
        let mut out = t.push("```mermaid\nflowchart TB\n  a --> b\n  b --");
        out.push_str(&t.end(true));
        assert_eq!(out, "```mermaid\nflowchart TB\n  a --> b\n```\n");
    }
    #[test]
    fn a_broken_plan_still_gives_a_document() {
        let p = Plan::read("sorry, no", "/design-doc a parking app");
        assert_eq!(p.title, "Architecture: a parking app");
        assert_eq!((p.flows.len(), p.phases.len()), (1, 4));
        let text = r#"```json
{"title":"Shop | X","summary":"S","services":[{"name":"API","purpose":"serves","technology":"Rust"}],"flows":[{"name":"Pay","about":"a"}],"phases":[{"name":"One: base","goal":"g","weeks":2},{"name":"Two","goal":"h","weeks":900}]}
```"#;
        let p = Plan::read(text, "");
        assert_eq!(p.title, "Shop X");
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(); // a Thursday
        let plan = p.schedule(day);
        assert!(
            plan.contains("  One  base :p1, 2026-12-28, 14d\n  Two :p2, 2027-01-11, 364d"),
            "{plan}"
        );
        assert!(p.component_table().contains("| API | serves | Rust |"));
    }
}
