//! `eomara mcp-serve`: other apps, such as an editor, can search, read and review one folder with this agent.
//! Nothing here changes a file, and the folder must be one that agents may use already.
use crate::{Api, Res, t};
use eomara_core::tools;
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

pub async fn run(api: &Api, folder: &PathBuf) -> Res<()> {
    let id = t(&api.folder(folder).await?["id"]).to_string();
    let mut input = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    while let Some(line) = input.next_line().await.map_err(|e| e.to_string())? {
        let reply = match serde_json::from_str::<Value>(&line) {
            Err(_) if line.trim().is_empty() => continue,
            Err(_) => {
                json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "This is not JSON." } })
            }
            Ok(m) if m.get("id").is_none() => continue, // a notification
            Ok(m) => match answer(api, folder, &id, &m).await {
                Ok(r) => json!({ "jsonrpc": "2.0", "id": m["id"], "result": r }),
                Err((code, e)) => {
                    json!({ "jsonrpc": "2.0", "id": m["id"], "error": { "code": code, "message": e } })
                }
            },
        };
        out.write_all(format!("{reply}\n").as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        out.flush().await.map_err(|e| e.to_string())?;
    }
    Ok(())
}
async fn answer(api: &Api, folder: &PathBuf, id: &str, m: &Value) -> Result<Value, (i32, String)> {
    match t(&m["method"]) {
        "initialize" => {
            let asked = t(&m["params"]["protocolVersion"]);
            let version = VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&VERSIONS[0]);
            Ok(
                json!({ "protocolVersion": version, "capabilities": { "tools": {} }, "serverInfo": { "name": "eomara", "version": env!("CARGO_PKG_VERSION") } }),
            )
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": list() })),
        "tools/call" => {
            let (name, args) = (t(&m["params"]["name"]), &m["params"]["arguments"]);
            if !list().iter().any(|x| x["name"] == name) {
                return Err((-32602, format!("There is no tool named {name}.")));
            }
            let done = if name == "review_changes" {
                review(api, id, args).await
            } else {
                read(api, folder, name, args).await
            };
            let (text, failed) = match done {
                Ok(x) => (x, false),
                Err(e) => (e, true),
            };
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
        }
        other => Err((-32601, format!("{other} is not supported."))),
    }
}
fn list() -> Vec<Value> {
    let mut l: Vec<Value> = tools::defs("read")
        .into_iter()
        .map(|d| json!({ "name": d.name, "description": d.description, "inputSchema": d.schema, "annotations": { "readOnlyHint": true } }))
        .collect();
    l.push(json!({ "name": "review_changes", "description": "Review the git changes of the folder with the model of Eomara AI, and list the problems with file and line. This can take minutes.",
        "inputSchema": { "type": "object", "properties": { "staged": { "type": "boolean" }, "base": { "type": "string", "description": "Compare with this branch" } } }, "annotations": { "readOnlyHint": true } }));
    l
}
/// The permission is asked for each time, so taking it back works at once.
async fn read(api: &Api, folder: &PathBuf, name: &str, args: &Value) -> Res<String> {
    let f = api.folder(folder).await?;
    if f["ended"] == true {
        return Err("The time for this folder is over. Allow it again in the app.".into());
    }
    let f = tools::Folder {
        id: t(&f["id"]).into(),
        root: t(&f["path"]).into(),
        writable: false,
        cloud: false,
        tree: None,
        repo: None,
        left: None,
    };
    tools::read_tool(&f, name, args).await.map_err(|e| e.msg)
}
async fn review(api: &Api, id: &str, a: &Value) -> Res<String> {
    let base = a["base"].as_str().filter(|b| !b.is_empty());
    let mode = if base.is_some() {
        "branch"
    } else if a["staged"] == true {
        "staged"
    } else {
        "working"
    };
    let r = api
        .post(
            "/api/reviews",
            json!({ "folder_id": id, "mode": mode, "base": base }),
        )
        .await?;
    let path = format!("/api/reviews/{}", t(&r["id"]));
    loop {
        let r = api.get(&path).await?;
        match t(&r["status"]) {
            "running" => tokio::time::sleep(Duration::from_millis(500)).await,
            "failed" => return Err(t(&r["error"]).into()),
            _ => {
                return Ok(
                    json!({ "summary": r["summary"], "findings": r["findings"] }).to_string(),
                );
            }
        }
    }
}
