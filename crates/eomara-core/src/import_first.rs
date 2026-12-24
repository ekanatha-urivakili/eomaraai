//! Brings chats over from the first EminentAiAgent. Its database (SQLite) is only read.
//!
//! That app copied all earlier messages into every new branch. Equal messages after the same parent become one message
//! here, and different ones become alternatives.
use crate::{
    app::S,
    auth::User,
    data::{keep_picture, sniff, store_file},
    db::new_id,
    err::{R, bad},
    guard::clip,
    http::Body,
};
use axum::{Json, extract::State};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use regex::Regex;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::LazyLock,
};

static PICTURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"/api/generated-images/([A-Za-z0-9._-]{1,200})").expect("pattern")
});
const MOST_FILE: u64 = 20 << 20;

struct Old {
    id: String,
    parent: String,
    role: i64,
    content: String,
    model: Option<String>,
    tokens: Option<i64>,
    ms: Option<i64>,
    at: String,
    attached: Vec<String>,
}
struct Chat {
    id: String,
    title: String,
    at: String,
    /// The oldest branch first, because it is the source of the copies.
    branches: Vec<Vec<Old>>,
}
#[derive(Debug, PartialEq)]
struct Node {
    parent: Option<usize>,
    role: &'static str,
    content: String,
    model: Option<String>,
    tokens: Option<i64>,
    ms: Option<i64>,
    at: String,
    attached: Vec<String>,
}

/// That app wrote times in UTC without saying so.
fn when(t: &str) -> String {
    let t = t.trim();
    DateTime::parse_from_rfc3339(t)
        .map(|d| d.to_utc())
        .or_else(|_| {
            NaiveDateTime::parse_from_str(&t.replace('T', " "), "%Y-%m-%d %H:%M:%S%.f")
                .map(|d| d.and_utc())
        })
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}
/// The messages as one tree with parents first, the place where the chat stands, and how many were left out.
fn build(c: &Chat) -> (Vec<Node>, Option<usize>, usize) {
    let (mut nodes, mut skipped): (Vec<Node>, usize) = (vec![], 0);
    let mut known: HashMap<(Option<usize>, &str, String), usize> = HashMap::new();
    let mut by_old: HashMap<String, usize> = HashMap::new();
    let mut head: Option<(String, usize)> = None;
    for b in &c.branches {
        let mut last = None;
        for m in b {
            let role = match m.role {
                1 => "user",
                2 => "assistant",
                _ => "",
            };
            let content = m.content.replace('\0', "");
            if role.is_empty() || (content.trim().is_empty() && m.attached.is_empty()) {
                skipped += 1;
                continue;
            }
            // another answer to the same question
            let parent = by_old
                .get(&m.parent.to_lowercase())
                .copied()
                .filter(|_| role == "assistant")
                .or(last);
            let key = (parent, role, content.clone());
            let i = *known.entry(key).or_insert_with(|| {
                nodes.push(Node {
                    parent,
                    role,
                    content,
                    model: m.model.clone().filter(|x| !x.is_empty()),
                    tokens: m.tokens,
                    ms: m.ms,
                    at: m.at.clone(),
                    attached: vec![],
                });
                nodes.len() - 1
            });
            nodes[i].attached.extend(m.attached.iter().cloned());
            by_old.insert(m.id.to_lowercase(), i);
            last = Some(i);
            if head.as_ref().is_none_or(|(at, _)| m.at >= *at) {
                head = Some((m.at.clone(), i));
            }
        }
    }
    (nodes, head.map(|h| h.1), skipped)
}

fn open(path: &Path) -> R<Connection> {
    let no = |_| bad("This is not a database of the first EminentAiAgent, or it cannot be read.");
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(no)?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    let n: i64 = db.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('Conversations','Branches','Messages','MessageAttachments')", [], |r| r.get(0)).map_err(no)?;
    if n == 4 {
        Ok(db)
    } else {
        Err(bad(
            "This is not a database of the first EminentAiAgent, or it cannot be read.",
        ))
    }
}
fn read(path: &Path) -> R<Vec<Chat>> {
    let mut db = open(path)?;
    let db = db.transaction()?; // one moment in time, also when that app runs
    let mut attached: HashMap<String, Vec<String>> = HashMap::new();
    for r in db
        .prepare("SELECT MessageId, Id FROM MessageAttachments ORDER BY CreatedAt, rowid")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
    {
        let (m, id) = r?;
        attached.entry(m).or_default().push(id);
    }
    let mut out = vec![];
    let mut chats =
        db.prepare("SELECT Id, Title, CreatedAt FROM Conversations ORDER BY CreatedAt, rowid")?;
    let mut branches =
        db.prepare("SELECT Id FROM Branches WHERE ConversationId=?1 ORDER BY CreatedAt, rowid")?;
    let mut messages = db.prepare("SELECT Id, ifnull(ParentMessageId,''), Role, Content, Model, TokensOut, LatencyMs, CreatedAt FROM Messages WHERE BranchId=?1 ORDER BY CreatedAt, rowid")?;
    let list = chats
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, title, at) in list {
        let ids = branches
            .query_map([&id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut all = vec![];
        for b in ids {
            all.push(
                messages
                    .query_map([b], |r| {
                        let id: String = r.get(0)?;
                        Ok(Old {
                            attached: attached.get(&id).cloned().unwrap_or_default(),
                            id,
                            parent: r.get(1)?,
                            role: r.get(2)?,
                            content: r.get(3)?,
                            model: r.get(4)?,
                            tokens: r.get(5)?,
                            ms: r.get(6)?,
                            at: when(&r.get::<_, String>(7)?),
                        })
                    })?
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
        out.push(Chat {
            id,
            title,
            at: when(&at),
            branches: all,
        });
    }
    Ok(out)
}
/// The name and the bytes of an attachment. They are read one at a time, because they can be large.
fn attachment(path: &Path, id: &str) -> R<(String, Vec<u8>)> {
    let (name, data): (String, String) = open(path)?.query_row(
        "SELECT Name, DataBase64 FROM MessageAttachments WHERE Id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let data = data.split_once(";base64,").map_or(data.as_str(), |x| x.1);
    let data = STANDARD
        .decode(data.trim())
        .map_err(|_| bad("damaged"))
        .and_then(|d| {
            if d.is_empty() {
                Err(bad("damaged"))
            } else {
                Ok(d)
            }
        })?;
    Ok((clean_name(&name), data))
}
/// A name that cannot break the Markdown or the prompt that it is written into.
fn clean_name(name: &str) -> String {
    let n: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() && !"[]()<>".contains(*c))
        .take(120)
        .collect();
    match n.trim() {
        "" | "." | ".." => "file".into(),
        n => n.into(),
    }
}
/// The same chat gets the same id for the same person, so a second import finds it.
fn id_for(user: &str, old: &str) -> String {
    let h = Sha256::digest(format!("first-app\n{user}\n{}", old.to_lowercase()));
    let mut b = [0; 16];
    b.copy_from_slice(&h[..16]);
    uuid::Builder::from_custom_bytes(b).into_uuid().to_string()
}
fn old_picture(folder: Option<&Path>, name: &str) -> Option<Vec<u8>> {
    let p = folder?.join(name); // the pattern allows no slash
    let m = std::fs::symlink_metadata(&p).ok()?;
    if !m.is_file() || m.len() > MOST_FILE {
        return None;
    }
    std::fs::read(p)
        .ok()
        .filter(|d| sniff(d).is_some_and(|k| k.starts_with("image/")))
}

pub async fn chats(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.admin()?; // it names a file of this computer
    u.recent(&app)?;
    let apply = b.0["apply"] == true;
    let path = PathBuf::from(b.str("database"));
    let images = Some(b.str("images"))
        .filter(|x| !x.is_empty())
        .map(PathBuf::from);
    if !path.is_file() {
        return Err(bad("There is no such database file."));
    }
    if images.as_ref().is_some_and(|i| !i.is_dir()) {
        return Err(bad("There is no such folder with pictures."));
    }
    let p = path.clone();
    let list = tokio::task::spawn_blocking(move || read(&p)).await??;
    let mut n = json!({ "applied": apply, "chats": 0, "messages": 0, "pictures": 0, "documents": 0, "already_there": 0, "empty": 0, "skipped_messages": 0, "missing_pictures": 0 });
    let mut problems: Vec<String> = vec![];
    let add = |n: &mut Value, k: &str, by: usize| {
        n[k] = json!(n[k].as_u64().unwrap_or(0) + by as u64);
    };
    let mut moved: HashMap<String, Option<String>> = HashMap::new();
    for c in list {
        let id = id_for(&u.id, &c.id);
        if app
            .db
            .int("SELECT COUNT(*) FROM conversations WHERE id=?1", [&id])?
            > 0
        {
            add(&mut n, "already_there", 1);
            continue;
        }
        let (mut nodes, head, skipped) = build(&c);
        add(&mut n, "skipped_messages", skipped);
        if nodes.is_empty() {
            add(&mut n, "empty", 1);
            continue;
        }
        let mut files: Vec<Vec<Value>> = vec![vec![]; nodes.len()];
        for (node, files) in nodes.iter_mut().zip(&mut files) {
            for name in PICTURE
                .captures_iter(&node.content)
                .map(|m| m[1].to_string())
                .collect::<Vec<_>>()
            {
                if moved.contains_key(&name) {
                    continue;
                }
                let found = old_picture(images.as_deref(), &name);
                add(
                    &mut n,
                    if found.is_some() {
                        "pictures"
                    } else {
                        "missing_pictures"
                    },
                    1,
                );
                let url = match found {
                    Some(d) if apply => Some(keep_picture(&app, &u.id, &d)?),
                    _ => None,
                };
                moved.insert(name, url);
            }
            node.content = PICTURE
                .replace_all(&node.content, |m: &regex::Captures| {
                    match moved.get(&m[1]) {
                        Some(Some(url)) => url.clone(),
                        _ => m[0].to_string(),
                    }
                })
                .into_owned();
            for a in std::mem::take(&mut node.attached) {
                let (p, a) = (path.clone(), a);
                let (name, data) =
                    match tokio::task::spawn_blocking(move || attachment(&p, &a)).await? {
                        Ok(x) => x,
                        Err(_) => {
                            problems.push(format!("An attachment of “{}” is damaged.", c.title));
                            continue;
                        }
                    };
                if sniff(&data).is_some_and(|k| k.starts_with("image/")) {
                    add(&mut n, "pictures", 1);
                    if apply {
                        let url = keep_picture(&app, &u.id, &data)?;
                        node.content.push_str(&format!("\n\n![{name}]({url})"));
                    }
                } else if !apply {
                    add(&mut n, "documents", 1);
                } else {
                    match store_file(&app, &u.id, &name, "attachment", None, data).await {
                        Ok((f, _)) => {
                            add(&mut n, "documents", 1);
                            files.push(json!({ "id": f["id"], "name": f["name"], "media_type": f["media_type"], "bytes": f["bytes"] }));
                        }
                        Err(e) => problems.push(format!("{name} was left out: {}", e.msg)),
                    }
                }
            }
        }
        add(&mut n, "chats", 1);
        add(&mut n, "messages", nodes.len());
        if !apply {
            continue;
        }
        let title = c.title.split_whitespace().collect::<Vec<_>>().join(" ");
        let title = if title.is_empty() {
            "Imported chat".into()
        } else {
            clip(&title, 200)
        };
        let ids: Vec<String> = nodes.iter().map(|_| new_id()).collect();
        let newest = nodes.iter().map(|x| x.at.as_str()).max().unwrap_or(&c.at);
        app.db.tx(|t| {
            t.execute("INSERT INTO conversations(id,user_id,title,leaf,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6)", (&id, &u.id, &title, head.map(|h| &ids[h]), &c.at, newest.max(c.at.as_str())))?;
            for (i, m) in nodes.iter().enumerate() {
                t.execute("INSERT INTO messages(id,conversation_id,parent_id,role,content,model,output_tokens,total_ms,files,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                    rusqlite::params![ids[i], id, m.parent.map(|p| &ids[p]), m.role, m.content, m.model, m.tokens, m.ms, json!(files[i]).to_string(), m.at])?;
            }
            Ok(())
        })?;
    }
    problems.truncate(50);
    n["problems"] = json!(problems);
    if apply {
        app.audit(
            &u.id,
            "import.first_app",
            None,
            None,
            Some(&format!("{} chats", n["chats"])),
        );
    }
    Ok(Json(n))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn m(id: &str, parent: &str, role: i64, minute: u32, text: &str) -> Old {
        Old {
            id: id.into(),
            parent: parent.into(),
            role,
            content: text.into(),
            model: None,
            tokens: None,
            ms: None,
            at: when(&format!("2026-05-01 10:{minute:02}:00")),
            attached: vec![],
        }
    }
    #[test]
    fn copied_branches_become_one_tree() {
        let c = Chat {
            id: "c".into(),
            title: String::new(),
            at: when("2026-05-01 10:00:00"),
            branches: vec![
                vec![
                    m("s", "", 0, 0, "You are helpful"),
                    m("u1", "", 1, 1, "Question"),
                    m("a1", "u1", 2, 2, "First answer"),
                    m("a2", "U1", 2, 5, "Second answer"),
                    m("u2", "", 1, 6, "Thanks"),
                    m("a3", "u2", 2, 7, " "),
                ],
                vec![
                    m("x1", "", 1, 1, "Question"),
                    m("x2", "u1", 2, 2, "First answer"),
                    m("x3", "", 1, 10, "Another way"),
                    m("x4", "x3", 2, 11, "Newest"),
                ],
            ],
        };
        let (n, head, skipped) = build(&c);
        let parents: Vec<(&str, &str)> = n
            .iter()
            .map(|x| {
                (
                    x.content.as_str(),
                    x.parent.map_or("", |p| n[p].content.as_str()),
                )
            })
            .collect();
        assert_eq!(
            parents,
            [
                ("Question", ""),
                ("First answer", "Question"),
                ("Second answer", "Question"),
                ("Thanks", "Second answer"),
                ("Another way", "First answer"),
                ("Newest", "Another way")
            ]
        );
        assert_eq!((n[head.unwrap()].content.as_str(), skipped), ("Newest", 2));
    }
    #[test]
    fn times_and_names_are_cleaned() {
        for t in [
            "2026-05-01 10:00:00",
            "2026-05-01 10:00:00.1234567",
            "2026-05-01T10:00:00Z",
            "2026-05-01T12:00:00+02:00",
        ] {
            assert!(when(t).starts_with("2026-05-01T10:00:00."), "{t}");
        }
        for (a, b) in [
            ("../../etc/passwd", "passwd"),
            ("C:\\a\\b.png", "b.png"),
            ("a\nb.pdf", "ab.pdf"),
            ("", "file"),
            ("..", "file"),
        ] {
            assert_eq!(clean_name(a), b);
        }
    }
}
