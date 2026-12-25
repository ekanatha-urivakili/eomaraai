//! `eomara design`, and saving an answer as Markdown or PDF.
use crate::{Api, Level, Res, safe, t, tui, with_effort};
use serde_json::json;
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

fn is_pdf(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}
/// The first heading, which names the document.
fn title(text: &str) -> &str {
    text.lines()
        .find_map(|l| l.strip_prefix("# "))
        .map_or("Document", str::trim)
}
/// Says before the work begins that a file cannot be written. It never replaces one that is there.
fn free(p: &Path) -> Res<()> {
    if p.symlink_metadata().is_ok() {
        return Err(format!(
            "{} is there already. Choose another name.",
            p.display()
        ));
    }
    match p.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(d) if !d.is_dir() => Err(format!("There is no folder {}.", d.display())),
        _ => Ok(()),
    }
}
/// Writes a text as Markdown, or as a PDF when the name ends with .pdf. Returns what to tell the person.
pub async fn save(api: &Api, text: &str, p: &Path) -> Res<String> {
    free(p)?;
    let (data, note) = if is_pdf(p) {
        let r = api
            .http
            .post(format!("{}/api/documents/pdf", api.base))
            .bearer_auth(&api.token)
            .json(&json!({ "title": title(text), "markdown": text, "pictures": [] }))
            .send()
            .await
            .map_err(|_| "The engine does not answer.")?;
        if !r.status().is_success() {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            return Err(v["error"]
                .as_str()
                .unwrap_or("The PDF could not be made.")
                .into());
        }
        let note = if ["```mermaid", "```drawio"].iter().any(|f| text.contains(f)) {
            " Its diagrams are text, because only the app can draw them: open the chat there and choose Save PDF to have them as pictures."
        } else {
            ""
        };
        let data = r.bytes().await.map_err(|e| e.to_string())?.to_vec();
        (data, note)
    } else {
        (format!("{}\n", text.trim_end()).into_bytes(), "")
    };
    // create_new: also when something put a file there meanwhile
    std::fs::File::create_new(p)
        .and_then(|mut f| f.write_all(&data))
        .map_err(|e| format!("Could not write {}: {e}", p.display()))?;
    Ok(format!("Written to {}.{note}", p.display()))
}

/// Writes an architecture document. It is a chat of the app, too, where its diagrams can be seen and changed.
pub async fn run(
    api: &Api,
    goal: &str,
    file: Option<PathBuf>,
    model: Option<String>,
    effort: Option<Level>,
) -> Res<()> {
    if let Some(p) = &file {
        free(p)?;
    }
    let name: String = goal.chars().take(60).collect();
    let c = api
        .post("/api/conversations", json!({ "title": name }))
        .await?;
    let id = t(&c["conversation"]["id"]).to_string();
    let g = api
        .post(
            &format!("/api/branches/{id}/generations"),
            with_effort(
                json!({ "content": format!("/design-doc {goal}"), "model": model }),
                effort,
            ),
        )
        .await?;
    let stop = CancellationToken::new();
    let on_key = stop.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            on_key.cancel();
        }
    });
    let mut text = String::new();
    let whole = tui::events(api, t(&g["id"]), &stop, &mut |name, v| match name {
        "snapshot" => text = t(&v["content"]).into(),
        "token" => text.push_str(t(&v["data"]["delta"])),
        "progress" => {
            if let Some(s) = tui::step(&v["data"]) {
                eprintln!("· {}", safe(&s));
            }
        }
        _ => {}
    })
    .await;
    // What was written before a problem is not thrown away.
    if !text.trim().is_empty() {
        let saved = match &file {
            Some(p) => match save(api, &text, p).await {
                Ok(m) => {
                    println!("{m}");
                    Ok(())
                }
                Err(e) => Err(e),
            },
            None => {
                println!("{}", safe(&text));
                Ok(())
            }
        };
        eprintln!(
            "Its diagrams: {}/app/c/{id}",
            api.base.replace("127.0.0.1", "localhost")
        );
        saved?;
    }
    if !whole? {
        return Err("Stopped before the document was complete.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_file_that_is_there_is_never_replaced() {
        let d = std::env::temp_dir().join(format!("eomara-save-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.md");
        assert!(free(&p).is_ok());
        std::fs::write(&p, "mine").unwrap();
        assert!(free(&p).unwrap_err().contains("is there already"));
        assert!(free(&d.join("no/a.md")).unwrap_err().contains("no folder"));
        assert!(is_pdf(Path::new("x.PDF")) && !is_pdf(&p));
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(title("text\n# Shop platform \n"), "Shop platform");
    }
}
