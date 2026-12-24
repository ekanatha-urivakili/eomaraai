//! Tool servers that other apps on this computer use already. They are only suggestions: the files are read when the owner asks
//! for it, nothing is started or contacted, and no value of a secret leaves this module, only its name.
use crate::{err::R, guard::redact, host::Here, llm::s};
use axum::Json;
use serde_json::{Value, json};
use std::path::PathBuf;
use url::Url;

/// Where the apps keep their list, as each of them documents it.
fn places() -> Vec<(&'static str, PathBuf)> {
    let home = crate::app::home();
    let apps = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map_or_else(|| home.join("AppData/Roaming"), PathBuf::from)
    } else {
        home.join(".config")
    };
    vec![
        (
            "Claude Desktop",
            apps.join("Claude/claude_desktop_config.json"),
        ),
        ("Claude Code", home.join(".claude.json")),
        ("VS Code", apps.join("Code/User/mcp.json")),
        ("Cursor", home.join(".cursor/mcp.json")),
        ("Windsurf", home.join(".codeium/windsurf/mcp_config.json")),
        ("Gemini CLI", home.join(".gemini/settings.json")),
    ]
}
/// Says whether the name of an option or a variable speaks of a secret.
fn secret_name(n: &str) -> bool {
    let n = n.to_lowercase();
    ["key", "token", "secret", "password", "auth", "credential"]
        .iter()
        .any(|w| n.contains(w))
}
/// The words of a command with "…" for each secret, and whether there was one.
fn without_secrets(words: &[String]) -> (Vec<String>, bool) {
    let (mut out, mut hit, mut next) = (vec![], false, false);
    for w in words {
        let (name, value) = w.split_once('=').unwrap_or((w, ""));
        let clean = if std::mem::take(&mut next) && !w.starts_with('-') {
            "…".to_string()
        } else if !value.is_empty() && secret_name(name) {
            format!("{name}=…")
        } else if !redact(w).1.is_empty()
            || Url::parse(w).is_ok_and(|u| u.password().is_some() || u.query().is_some())
        {
            "…".to_string()
        } else {
            next = w.starts_with('-') && !w.contains('=') && secret_name(w);
            w.clone()
        };
        hit |= clean != *w;
        out.push(clean);
    }
    (out, hit)
}
fn names(v: &Value) -> Vec<String> {
    v.as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| k.clone())
        .collect()
}
/// One line that `mcp::split_words` takes apart again. None if a word has both kinds of quotes.
fn line(words: &[String]) -> Option<String> {
    let quoted = |w: &String| match (w.contains('"'), w.contains('\'')) {
        (true, true) => None,
        (true, false) => Some(format!("'{w}'")),
        (false, true) => Some(format!("\"{w}\"")),
        _ if w.is_empty() || w.contains(char::is_whitespace) => Some(format!("\"{w}\"")),
        _ => Some(w.clone()),
    };
    Some(
        words
            .iter()
            .map(quoted)
            .collect::<Option<Vec<_>>>()?
            .join(" "),
    )
}
fn from_config(app: &str, v: &Value) -> Vec<Value> {
    let list = v["mcpServers"].as_object().or(v["servers"].as_object());
    let mut out = vec![];
    for (name, c) in list.into_iter().flatten().take(100) {
        let web = ["url", "serverUrl", "httpUrl"]
            .iter()
            .find_map(|k| c[*k].as_str());
        if let Some(web) = web {
            let Ok(mut u) = Url::parse(web) else { continue };
            let hidden = u.query().is_some() || u.password().is_some() || !u.username().is_empty();
            u.set_query(None);
            let _ = u.set_password(None);
            let _ = u.set_username("");
            if crate::llm::check_base(u.as_str()).is_err() || !redact(u.path()).1.is_empty() {
                continue;
            }
            out.push(json!({ "app": app, "name": name, "transport": "streamable_http", "endpoint": u.as_str(), "secrets": names(&c["headers"]), "hidden": hidden }));
        } else if let Some(command) = c["command"].as_str().filter(|x| !x.is_empty()) {
            let words: Vec<String> = std::iter::once(command.to_string())
                .chain(c["args"].as_array().into_iter().flatten().map(s))
                .collect();
            let (words, hidden) = without_secrets(&words);
            let Some(line) = line(&words) else { continue };
            out.push(json!({ "app": app, "name": name, "transport": "stdio", "endpoint": line, "secrets": names(&c["env"]), "hidden": hidden }));
        }
    }
    out
}
/// Only for the owner at this computer, because it reads settings of other apps.
pub async fn found(_: Here) -> R<Json<Value>> {
    let (mut servers, mut looked) = (vec![], vec![]);
    for (app, file) in places() {
        if tokio::fs::metadata(&file)
            .await
            .map_or(true, |m| !m.is_file() || m.len() > 32 << 20)
        {
            continue;
        }
        let Ok(text) = tokio::fs::read(&file).await else {
            continue;
        };
        looked.push(app);
        if let Ok(v) = serde_json::from_slice::<Value>(&text) {
            servers.extend(from_config(app, &v));
        }
    }
    Ok(Json(json!({ "servers": servers, "apps": looked })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_suggestion_holds_no_secret() {
        let v = json!({ "mcpServers": {
            "files": { "command": "npx", "args": ["-y", "files@1.0.0", "/Users/me/My Papers"], "env": { "FILES_KEY": "value-one" } },
            "db": { "command": "db", "args": ["--api-key", "value-two", "--token=value-three", "postgres://u:value-four@h/d", "--port", "1"] },
            "web": { "url": "https://a.example/mcp?key=value-five", "headers": { "X-Key": "value-six" } },
            "inside": { "url": "http://192.168.1.4/mcp" },
            "empty": { "command": "" } } });
        let l = from_config("Cursor", &v);
        assert!(!json!(l).to_string().contains("value-"), "{l:?}");
        let get = |n: &str| l.iter().find(|x| x["name"] == n).unwrap();
        assert_eq!(l.len(), 3, "{l:?}");
        assert_eq!(
            crate::mcp::split_words(get("files")["endpoint"].as_str().unwrap()),
            ["npx", "-y", "files@1.0.0", "/Users/me/My Papers"]
        );
        assert_eq!(
            (&get("files")["secrets"], &get("files")["hidden"]),
            (&json!(["FILES_KEY"]), &json!(false))
        );
        assert_eq!(get("db")["endpoint"], "db --api-key … --token=… … --port 1");
        assert_eq!(
            (&get("web")["endpoint"], &get("web")["hidden"]),
            (&json!("https://a.example/mcp"), &json!(true))
        );
    }
}
