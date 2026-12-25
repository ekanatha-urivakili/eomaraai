//! Diagrams that were changed in the draw.io editor of the chat. They are kept as a draw.io file inside the message.
use crate::{
    docs::unescape,
    err::{ApiError, R, bad},
};
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

pub const MOST: usize = 500_000;

/// The code blocks of a text: where the block starts and ends, and its content.
fn blocks(text: &str) -> Vec<(usize, usize, String)> {
    let (mut out, mut open, mut at) = (vec![], None::<(usize, usize)>, 0);
    for line in text.split_inclusive('\n') {
        let end = at + line.len();
        if line.trim_start().starts_with("```") {
            open = match open {
                Some((from, body)) => {
                    out.push((from, at + line.trim_end().len(), text[body..at].to_string()));
                    None
                }
                None => Some((at, end)),
            };
        }
        at = end;
    }
    out
}
/// Puts a changed diagram in place of the old one. `before` is the text of the old one.
pub fn replace(content: &str, before: &str, after: &str) -> R<String> {
    let after = after.trim();
    if !after.starts_with("<mxfile") || !after.contains("<mxGraphModel") || after.contains("```") {
        return Err(bad("This is not a draw.io diagram."));
    }
    if after.len() > MOST {
        return Err(bad("The diagram is too large to save."));
    }
    let same = |a: &str| a.replace("\r\n", "\n").trim() == before.replace("\r\n", "\n").trim();
    let (from, to, _) = blocks(content)
        .into_iter()
        .find(|b| !b.2.trim().is_empty() && same(&b.2))
        .ok_or_else(|| {
            ApiError::new(
                409,
                "The diagram was changed on another page. Reload the chat.",
            )
            .code("stale_diagram")
        })?;
    Ok(format!(
        "{}```drawio\n{after}\n```{}",
        &content[..from],
        &content[to..]
    ))
}

static CELL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<(mxCell|UserObject|object)\b([^>]*)>").expect("pattern"));
static ATTR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"([\w-]+)="([^"]*)""#).expect("pattern"));
static HTML_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)</?[a-zA-Z][a-zA-Z0-9]*\b[^>]*>").expect("pattern"));

/// A draw.io file is long, and says little to a model. It reads the boxes and arrows as Mermaid instead.
pub fn for_model(text: &str) -> String {
    if !text.contains("<mxfile") && !text.contains("<mxGraphModel") {
        return text.to_string();
    }
    let (mut out, mut last) = (String::new(), 0);
    for (from, to, body) in blocks(text) {
        let b = body.trim_start();
        if b.starts_with("<mxfile") || b.starts_with("<mxGraphModel") {
            out.push_str(&text[last..from]);
            out.push_str(&match short(b) {
                Some(m) => format!("```mermaid\n{m}```"),
                None => "[a draw.io diagram]".into(),
            });
            last = to;
        }
    }
    out.push_str(&text[last..]);
    out
}
fn short(xml: &str) -> Option<String> {
    let mut names: HashMap<String, String> = HashMap::new();
    let (mut boxes, mut arrows) = (String::new(), vec![]);
    let mut around: Option<(String, String)> = None; // the label and id of an object belong to the cell inside it
    for c in CELL.captures_iter(xml) {
        let a: HashMap<&str, &str> = ATTR
            .captures_iter(&c[2])
            .filter_map(|m| Some((m.get(1)?.as_str(), m.get(2)?.as_str())))
            .collect();
        let get = |k: &str| a.get(k).copied().unwrap_or("").to_string();
        if &c[1] != "mxCell" {
            if !c[2].trim_end().ends_with('/') {
                around = Some((get("id"), get("label")));
            }
            continue;
        }
        let (id, value) = around.take().unwrap_or_else(|| (get("id"), get("value")));
        let html = unescape(&value)
            .replace("<br", " <br")
            .replace("<div", " <div");
        let label = HTML_TAG.replace_all(&html, "");
        let label = unescape(&label).replace(['"', '|', '\n'], " ");
        let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
        if get("vertex") == "1" {
            if label.is_empty() {
                continue;
            }
            let short = format!("n{}", names.len() + 1);
            boxes.push_str(&format!("  {short}[\"{label}\"]\n"));
            names.insert(id, short);
        } else if get("edge") == "1" {
            arrows.push((get("source"), get("target"), label));
        }
    }
    if names.is_empty() {
        return None;
    }
    let mut out = format!("flowchart TB\n{boxes}");
    for (a, b, label) in arrows {
        if let (Some(a), Some(b)) = (names.get(&a), names.get(&b)) {
            let label = if label.is_empty() {
                String::new()
            } else {
                format!("|\"{label}\"|")
            };
            out.push_str(&format!("  {a} -->{label} {b}\n"));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const FILE: &str = r#"<mxfile host="x"><diagram name="Page-1"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" value="Web &lt;b&gt;app&lt;/b&gt;" vertex="1" parent="1"/><UserObject label="API" id="b"><mxCell vertex="1" parent="1"/></UserObject><mxCell id="e" value="HTTPS" edge="1" source="a" target="b" parent="1"/></root></mxGraphModel></diagram></mxfile>"#;
    #[test]
    fn a_changed_diagram_takes_the_place_of_the_old_one() {
        let old = "Here:\n\n```mermaid\nflowchart TB\n  a --> b\n```\n\nand\n```js\n1\n```\n";
        let new = replace(old, "flowchart TB\n  a --> b", FILE).unwrap();
        assert_eq!(
            new,
            format!("Here:\n\n```drawio\n{FILE}\n```\n\nand\n```js\n1\n```\n")
        );
        assert!(replace(&new, FILE, FILE).is_ok());
        assert_eq!(
            replace(old, "something else", FILE).unwrap_err().status,
            409
        );
        assert!(replace(old, "1", "<script>").is_err());
        assert!(replace(old, "", FILE).is_err());
    }
    #[test]
    fn a_model_reads_boxes_and_arrows() {
        let text = format!("See\n```drawio\n{FILE}\n```\nok");
        assert_eq!(
            for_model(&text),
            "See\n```mermaid\nflowchart TB\n  n1[\"Web app\"]\n  n2[\"API\"]\n  n1 -->|\"HTTPS\"| n2\n```\nok"
        );
        assert_eq!(
            for_model("```drawio\n<mxfile>packed</mxfile>\n```"),
            "[a draw.io diagram]"
        );
        let with_lt = r#"```drawio
<mxfile><diagram><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><UserObject id="u" label="empty"/><mxCell id="a" value="Latency &lt; 50ms" vertex="1" parent="1"/></root></mxGraphModel></diagram></mxfile>
```"#;
        assert_eq!(
            for_model(with_lt),
            "```mermaid\nflowchart TB\n  n1[\"Latency < 50ms\"]\n```"
        );
        assert_eq!(for_model("plain ```x```"), "plain ```x```");
    }
}
