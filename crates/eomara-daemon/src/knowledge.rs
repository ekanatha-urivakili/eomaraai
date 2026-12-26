//! `eomara knowledge`: collections of documents that answers can come from.
use crate::{Api, Res, safe, t, tui};
use clap::Subcommand;
use reqwest::Method;
use serde_json::{Value, json};
use std::{io::Write, path::PathBuf, time::Duration};
use tokio_util::sync::CancellationToken;

#[derive(Subcommand)]
pub enum KnowledgeCmd {
    List,
    Create {
        name: String,
        /// The model may add what it knows. Without it, answers come only from the documents
        #[arg(long)]
        open: bool,
        /// Cloud models (Claude, OpenAI, Gemini) may read what fits a question
        #[arg(long)]
        cloud: bool,
    },
    /// Add files, or a folder that agents may use. A folder is read again with `update`
    Add {
        name: String,
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// Read the folders of a collection again
    Update {
        name: String,
    },
    /// Show the passages that fit a question, without a model
    Find {
        name: String,
        question: String,
    },
    /// Answer a question from a collection, with its sources
    Ask {
        name: String,
        question: String,
        #[arg(long)]
        model: Option<String>,
    },
    /// Delete a collection. The files themselves stay
    Remove {
        name: String,
    },
}

/// The collection with this name.
pub async fn named(api: &Api, name: &str) -> Res<Value> {
    let v = api.get("/api/knowledge").await?;
    let all = v["knowledge"].as_array().cloned().unwrap_or_default();
    let names: Vec<&str> = all.iter().map(|k| t(&k["name"])).collect();
    let known = if names.is_empty() {
        "Make one with: eomara knowledge create NAME".to_string()
    } else {
        format!("There is: {}.", names.join(", "))
    };
    all.iter()
        .find(|k| t(&k["name"]).to_lowercase() == name.trim().to_lowercase() || t(&k["id"]) == name)
        .cloned()
        .ok_or_else(|| format!("There is no collection named {name}. {known}"))
}
fn count(k: &Value) -> String {
    let n = k["documents"].as_i64().unwrap_or(0);
    format!("{n} document{}", if n == 1 { "" } else { "s" })
}
pub async fn run(api: &Api, cmd: KnowledgeCmd) -> Res<()> {
    match cmd {
        KnowledgeCmd::List => {
            let v = api.get("/api/knowledge").await?;
            let all = v["knowledge"].as_array().cloned().unwrap_or_default();
            for k in &all {
                println!(
                    "{}  [{}{}{}]",
                    safe(t(&k["name"])),
                    count(k),
                    if k["strict"] == true {
                        ", only from the documents"
                    } else {
                        ""
                    },
                    if k["cloud_allowed"] == true {
                        ", cloud models allowed"
                    } else {
                        ""
                    }
                );
            }
            if all.is_empty() {
                println!("Nothing yet. Make one with: eomara knowledge create NAME");
            }
        }
        KnowledgeCmd::Create { name, open, cloud } => {
            api.post(
                "/api/knowledge",
                json!({ "name": name, "strict": !open, "cloud_allowed": cloud }),
            )
            .await?;
            println!(
                "Made. Add documents with: eomara knowledge add '{}' FILE",
                safe(&name)
            );
        }
        KnowledgeCmd::Add { name, paths } => {
            let k = named(api, &name).await?;
            let to = format!("/api/knowledge/{}/sources", t(&k["id"]));
            let mut last = None;
            for p in paths {
                if p.is_dir() {
                    let f = api.folder(&p).await?;
                    api.post(&to, json!({ "folder_id": f["id"] })).await?;
                    last = Some(wait(api, t(&k["id"])).await?);
                    continue;
                }
                if eomara_core::tools::is_secret(&p)
                    || eomara_core::tools::real(&p)
                        .is_ok_and(|real| eomara_core::tools::is_secret(&real))
                {
                    return Err(format!(
                        "Skipped {}: files that may hold secrets are not added to Knowledge.",
                        p.display()
                    ));
                }
                let meta = std::fs::metadata(&p)
                    .map_err(|e| format!("Could not read {}: {e}", p.display()))?;
                if meta.len() > eomara_core::docs::MAX_FILE as u64 {
                    return Err(format!(
                        "Skipped {}: file exceeds the {} MB limit.",
                        p.display(),
                        eomara_core::docs::MAX_FILE / (1024 * 1024)
                    ));
                }
                let file = p.file_name().unwrap_or_default().to_string_lossy();
                let bytes = std::fs::read(&p)
                    .map_err(|e| format!("Could not read {}: {e}", p.display()))?;
                let f = api
                    .post(
                        "/api/files",
                        json!({ "name": file, "data": eomara_core::docs::as_base64(&bytes) }),
                    )
                    .await?;
                api.post(&to, json!({ "file_id": f["id"] })).await?;
                println!("Added {}.", safe(&file));
                last = None;
            }
            let summary = match last {
                Some(v) => v,
                None => wait(api, t(&k["id"])).await?,
            };
            println!("{}", count(&summary));
        }
        KnowledgeCmd::Update { name } => {
            let k = named(api, &name).await?;
            api.post(&format!("/api/knowledge/{}/update", t(&k["id"])), json!({}))
                .await?;
            println!("{}", count(&wait(api, t(&k["id"])).await?));
        }
        KnowledgeCmd::Find { name, question } => {
            let k = named(api, &name).await?;
            println!("{}", passages(&find(api, &k, &question).await?));
        }
        KnowledgeCmd::Ask {
            name,
            question,
            model,
        } => {
            let k = named(api, &name).await?;
            let g = api
                .post(
                    "/api/chat/generations",
                    json!({ "messages": [{ "role": "user", "content": question }], "knowledge_id": k["id"], "model": model }),
                )
                .await?;
            let (mut from, mut said) = (Value::Null, 0);
            tui::events(
                api,
                t(&g["id"]),
                &CancellationToken::new(),
                &mut |name, v| {
                    let new = match name {
                        "token" => t(&v["data"]["delta"]),
                        // All of it so far, when a part of the answer was there already.
                        "snapshot" => {
                            from = v["sources"].clone();
                            t(&v["content"]).get(said..).unwrap_or("")
                        }
                        "sources" => {
                            from = v["data"].clone();
                            ""
                        }
                        _ => "",
                    };
                    said += new.len();
                    print!("{}", safe(new));
                    let _ = std::io::stdout().flush();
                },
            )
            .await?;
            println!("{}", sources(&from));
        }
        KnowledgeCmd::Remove { name } => {
            let k = named(api, &name).await?;
            api.call(
                Method::DELETE,
                &format!("/api/knowledge/{}", t(&k["id"])),
                None,
            )
            .await?;
            println!("Deleted. The files themselves are untouched.");
        }
    }
    Ok(())
}
/// Waits until the documents are read, and says what was left out.
async fn wait(api: &Api, id: &str) -> Res<Value> {
    let mut before = String::new();
    loop {
        let v = api.get(&format!("/api/knowledge/{id}")).await?;
        let k = &v["knowledge"];
        // The meaning is worked out afterwards. Until then, answers find by words.
        if k["job"].is_null() || k["job"]["stage"] != "reading" {
            if !before.is_empty() {
                eprintln!();
            }
            for x in k["left_out"].as_array().into_iter().flatten() {
                eprintln!(
                    "{}",
                    safe(&format!("Left out: {}: {}", t(&x["name"]), t(&x["why"])))
                );
            }
            return Ok(k.clone());
        }
        let now = format!("Reading {} of {}", k["job"]["done"], k["job"]["total"]);
        if now != before {
            eprint!("\r{now:<40}");
            before = now;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}
pub async fn find(api: &Api, k: &Value, question: &str) -> Res<Value> {
    api.post(
        &format!("/api/knowledge/{}/search", t(&k["id"])),
        json!({ "query": question, "limit": 6 }),
    )
    .await
}
fn label(p: &Value) -> String {
    [&p["name"], &p["place"], &p["heading"]]
        .into_iter()
        .map(t)
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}
pub fn passages(v: &Value) -> String {
    let l: Vec<String> = v["passages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| safe(&format!("[{}] {}\n{}", p["n"], label(p), t(&p["text"]))))
        .collect();
    if l.is_empty() {
        "Nothing fits.".into()
    } else {
        l.join("\n\n")
    }
}
/// What stands below an answer: where it comes from, and what is not in there.
pub fn sources(s: &Value) -> String {
    let all = || s["passages"].as_array().into_iter().flatten();
    let any = all().any(|p| p["used"] == true);
    let mut out = String::new();
    for p in all().filter(|p| !any || p["used"] == true) {
        out += &format!("\n[{}] {}", p["n"], label(p));
    }
    for x in s["check"]["open"].as_array().into_iter().flatten() {
        out += &format!(
            "\n! Not fully in the sources: “{}” {}",
            t(&x["text"]),
            t(&x["why"])
        );
    }
    if out.is_empty() {
        out
    } else {
        format!("\n{}", safe(&out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sources_are_named_with_what_is_not_in_them() {
        let s = json!({ "passages": [{ "n": 1, "name": "a.md", "place": "line 4", "heading": "", "used": true }, { "n": 2, "name": "b.md", "used": false }],
            "check": { "open": [{ "text": "It costs 99.", "why": "99 is not in the passage it names." }] } });
        let out = sources(&s);
        assert!(out.contains("[1] a.md, line 4") && !out.contains("b.md"));
        assert!(out.contains("! Not fully in the sources: “It costs 99.”"));
        assert_eq!(sources(&Value::Null), "");
        assert_eq!(passages(&json!({ "passages": [] })), "Nothing fits.");
    }
}
