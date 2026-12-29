//! The parts of the API that keep and list things: chats, projects, files, pictures, settings, notes and logs.
use crate::{
    app::S,
    auth::User,
    chat,
    db::{new_id, now, rows},
    docs,
    err::{R, bad, gone},
    http::Body,
    keys::{sha, token},
    llm::s,
    look, reader,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::HashMap;

pub type Q = Query<HashMap<String, String>>;
type J = R<Json<Value>>;
fn ok() -> Json<Value> {
    Json(json!({ "ok": true }))
}
fn made(v: Value) -> Response {
    (StatusCode::CREATED, Json(v)).into_response()
}
fn num(q: &Q, k: &str, d: i64, most: i64) -> i64 {
    q.get(k)
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
        .clamp(0, most)
}
pub fn named(v: &str, most: usize, what: &str) -> R<String> {
    let v = v.trim();
    if v.is_empty() || v.chars().count() > most {
        return Err(bad(format!("{what} must have 1 to {most} characters.")));
    }
    Ok(v.to_string())
}

// ---- chats ----
pub async fn convs(State(app): State<S>, u: User, q: Q) -> J {
    let archived = q.get("archived").is_some_and(|v| v == "true" || v == "1");
    let mut list = app.db.rows("SELECT id,user_id,title,archived AS \"archived!b\",id AS active_branch_id,project_id AS \"project_id!o\",knowledge_id AS \"knowledge_id!o\",created_at,updated_at,pinned_at FROM conversations
        WHERE user_id=?1 AND archived=?2 ORDER BY pinned_at IS NULL, pinned_at DESC, updated_at DESC LIMIT ?3 OFFSET ?4", (&u.id, archived, num(&q, "limit", 200, 500), num(&q, "offset", 0, 1 << 40)))?;
    for c in &mut list {
        c["generating"] = json!(app.gens.of_conv(&s(&c["id"])).is_some());
    }
    Ok(Json(json!({ "conversations": list })))
}
fn own_project(app: &S, user: &str, id: &str) -> R<()> {
    if app.db.int(
        "SELECT COUNT(*) FROM projects WHERE id=?1 AND user_id=?2",
        (id, user),
    )? == 1
    {
        Ok(())
    } else {
        Err(gone("project"))
    }
}
/// The collection that a request names, if it belongs to this person.
fn own_collection(app: &S, user: &str, b: &Body) -> R<Option<String>> {
    match b.0["knowledge_id"].as_str().filter(|k| !k.is_empty()) {
        Some(k) => Ok(Some(crate::knowledge::open(app, user, k, None)?.id)),
        None => Ok(None),
    }
}
pub async fn conv_new(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let title = if b.str("title").trim().is_empty() {
        "New chat".into()
    } else {
        named(&b.str("title"), 140, "The title")?
    };
    let project = b.0["project_id"].as_str().filter(|p| !p.is_empty());
    if let Some(p) = project {
        own_project(&app, &u.id, p)?;
    }
    let known = own_collection(&app, &u.id, &b)?;
    let id = new_id();
    app.db.exec("INSERT INTO conversations(id,user_id,project_id,title,created_at,updated_at,knowledge_id) VALUES(?1,?2,?3,?4,?5,?5,?6)", (&id, &u.id, project, title, now(), known))?;
    Ok(made(
        json!({ "conversation": chat::conv(&app, &u.id, &id)? }),
    ))
}
pub async fn conv_get(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    Ok(Json(
        json!({ "conversation": chat::conv(&app, &u.id, &id)? }),
    ))
}
pub async fn conv_patch(State(app): State<S>, u: User, Path(id): Path<String>, b: Body) -> J {
    chat::conv(&app, &u.id, &id)?;
    if b.has("title") {
        app.db.exec(
            "UPDATE conversations SET title=?2 WHERE id=?1",
            (&id, named(&b.str("title"), 140, "The title")?),
        )?;
    }
    if let Some(p) = b.0["pinned"].as_bool() {
        app.db.exec(
            "UPDATE conversations SET pinned_at=?2 WHERE id=?1",
            (&id, p.then(now)),
        )?;
    }
    if let Some(a) = b.0["archived"].as_bool() {
        app.db
            .exec("UPDATE conversations SET archived=?2 WHERE id=?1", (&id, a))?;
    }
    if b.has("knowledge_id") {
        app.db.exec(
            "UPDATE conversations SET knowledge_id=?2 WHERE id=?1",
            (&id, own_collection(&app, &u.id, &b)?),
        )?;
    }
    if b.has("project_id") {
        let p = b.0["project_id"].as_str().filter(|p| !p.is_empty());
        if let Some(p) = p {
            own_project(&app, &u.id, p)?;
        }
        app.db.exec(
            "UPDATE conversations SET project_id=?2 WHERE id=?1",
            (&id, p),
        )?;
    }
    Ok(Json(
        json!({ "conversation": chat::conv(&app, &u.id, &id)? }),
    ))
}
/// Uploaded pictures belong to messages. Those that no message names any more go away with the chats.
fn sweep_uploads(app: &S, user: &str) -> R<()> {
    app.db.exec("DELETE FROM uploads WHERE user_id=?1 AND created_at<?2 AND NOT EXISTS(SELECT 1 FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE c.user_id=?1 AND m.content LIKE '%/api/uploads/'||uploads.id||'%') AND NOT EXISTS(SELECT 1 FROM shares s JOIN conversations c ON c.id=s.conversation_id WHERE c.user_id=?1 AND s.messages LIKE '%/uploads/'||uploads.id||'%')", (user, crate::db::after(-3600)))?;
    Ok(())
}
pub async fn conv_delete(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    chat::conv(&app, &u.id, &id)?;
    app.gens.cancel_conv(&id);
    app.db
        .exec("DELETE FROM conversations WHERE id=?1", [&id])?;
    sweep_uploads(&app, &u.id)?;
    Ok(ok())
}
pub async fn conv_clear(State(app): State<S>, u: User) -> J {
    for c in app
        .db
        .rows("SELECT id FROM conversations WHERE user_id=?1", [&u.id])?
    {
        app.gens.cancel_conv(&s(&c["id"]));
    }
    let n = app
        .db
        .exec("DELETE FROM conversations WHERE user_id=?1", [&u.id])?;
    sweep_uploads(&app, &u.id)?;
    app.audit(&u.id, "chats.delete_all", None, None, None);
    Ok(Json(json!({ "deleted": n })))
}
pub async fn search(State(app): State<S>, u: User, q: Q) -> J {
    let words: Vec<String> = q
        .get("q")
        .map(|t| {
            t.split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .take(12)
                .map(|w| format!("\"{w}\"*"))
                .collect()
        })
        .unwrap_or_default();
    if words.is_empty() {
        return Ok(Json(json!({ "results": [] })));
    }
    let list = app.db.rows("SELECT m.id,m.conversation_id,snippet(messages_fts,0,'','','…',40) AS content,m.role,m.status,m.created_at FROM messages_fts f JOIN messages m ON m.rowid=f.rowid JOIN conversations c ON c.id=m.conversation_id
        WHERE messages_fts MATCH ?1 AND c.user_id=?2 ORDER BY rank LIMIT 50", (words.join(" "), &u.id))?;
    Ok(Json(json!({ "results": list })))
}

// ---- sharing: a frozen copy behind an address that cannot be guessed ----
/// Every chat of the person that has a link. The links themselves are kept nowhere.
pub async fn shares(State(app): State<S>, u: User) -> J {
    let l = app.db.rows("SELECT s.conversation_id AS id,c.title,s.created_at FROM shares s JOIN conversations c ON c.id=s.conversation_id WHERE c.user_id=?1 ORDER BY s.created_at DESC", [&u.id])?;
    Ok(Json(json!({ "shares": l })))
}
pub async fn share_get(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    chat::conv(&app, &u.id, &id)?;
    let at = app.db.text(
        "SELECT created_at FROM shares WHERE conversation_id=?1",
        [&id],
    )?;
    Ok(Json(json!({ "shared": at.is_some(), "created_at": at })))
}
pub async fn share_new(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Response> {
    let c = chat::conv(&app, &u.id, &id)?;
    let t = chat::thread(&app, &id)?;
    let list: Vec<Value> = t["messages"].as_array().into_iter().flatten().filter(|m| m["status"] != "failed").map(|m| {
        let mut v = json!({ "role": m["role"], "content": m["content"], "created_at": m["created_at"] });
        let files: Vec<Value> = m["files"].as_array().into_iter().flatten().map(|f| f["name"].clone()).collect();
        if !files.is_empty() { v["files"] = json!(files); }
        v
    }).collect();
    if list.is_empty() {
        return Err(bad("There is nothing to share yet."));
    }
    let link = token();
    let text = json!(list)
        .to_string()
        .replace("/api/uploads/", &format!("/api/shared/{link}/uploads/"));
    app.db.exec("INSERT OR REPLACE INTO shares(conversation_id,token_hash,title,messages,created_at) VALUES(?1,?2,?3,?4,?5)", (&id, sha(&link), s(&c["title"]), text, now()))?;
    app.audit(&u.id, "chat.share", None, None, None);
    Ok(made(
        json!({ "path": format!("/app/shared#{link}"), "shared": true }),
    ))
}
pub async fn share_end(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    chat::conv(&app, &u.id, &id)?;
    app.db
        .exec("DELETE FROM shares WHERE conversation_id=?1", [&id])?;
    Ok(ok())
}
pub async fn shared(State(app): State<S>, Path(t): Path<String>) -> J {
    Ok(Json(app.db.row("SELECT title,created_at,messages AS \"messages!j\" FROM shares WHERE token_hash=?1", [sha(t)])?.ok_or_else(|| gone("chat"))?))
}
pub async fn shared_upload(
    State(app): State<S>,
    Path((t, id)): Path<(String, String)>,
) -> R<Response> {
    let row = app.db.row("SELECT s.messages,c.user_id FROM shares s JOIN conversations c ON c.id=s.conversation_id WHERE s.token_hash=?1", [sha(t)])?.ok_or_else(|| gone("picture"))?;
    if id.len() != 36 || !s(&row["messages"]).contains(&format!("/uploads/{id}")) {
        return Err(gone("picture"));
    }
    picture(&app, &s(&row["user_id"]), &id)
}

// ---- pictures ----
pub fn sniff(d: &[u8]) -> Option<&'static str> {
    Some(match d {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "video/webm",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "video/mp4",
        _ => return None,
    })
}
pub fn keep_picture(app: &S, user: &str, data: &[u8]) -> R<String> {
    let media = sniff(data).ok_or_else(|| {
        bad("This is not a picture that can be kept (PNG, JPEG, GIF, WebP, MP4 or WebM).")
    })?;
    if data.len() > docs::MAX_FILE {
        return Err(bad("A picture can have at most 20 MB."));
    }
    let id = uuid::Uuid::new_v4().to_string();
    app.db.exec("INSERT INTO uploads(id,user_id,media_type,bytes,data,created_at) VALUES(?1,?2,?3,?4,?5,?6)", (&id, user, media, data.len() as i64, data, now()))?;
    Ok(format!("/api/uploads/{id}"))
}
pub async fn upload(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let raw = b.str("data");
    let data = STANDARD
        .decode(
            raw.split_once("base64,")
                .map_or(raw.as_str(), |x| x.1)
                .trim(),
        )
        .map_err(|_| bad("The picture is not valid."))?;
    Ok(made(json!({ "url": keep_picture(&app, &u.id, &data)? })))
}
fn picture(app: &S, user: &str, id: &str) -> R<Response> {
    let got = app.db.lock().query_row(
        "SELECT media_type,data FROM uploads WHERE id=?1 AND user_id=?2",
        (id, user),
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
    );
    match got {
        Ok((media, data)) => Ok((
            [
                (header::CONTENT_TYPE, media),
                (header::CACHE_CONTROL, "private, max-age=3600".into()),
            ],
            data,
        )
            .into_response()),
        Err(rusqlite::Error::QueryReturnedNoRows) => Err(gone("picture")),
        Err(e) => Err(e.into()),
    }
}
pub async fn upload_get(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Response> {
    picture(&app, &u.id, &id)
}
/// Takes a picture from a public web address into the chat.
pub async fn image_import(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let (data, _) = crate::fetch::get(
        &b.str("url"),
        docs::MAX_FILE,
        &crate::prefs::blocked_sites(&app, &u.id),
    )
    .await?;
    if !sniff(&data).is_some_and(|m| m.starts_with("image/")) {
        return Err(bad("There is no picture at this address."));
    }
    Ok(made(json!({ "url": keep_picture(&app, &u.id, &data)? })))
}

// ---- files ----
const FILE: &str =
    "SELECT id,name,kind,media_type,bytes,project_id AS \"project_id!o\",created_at FROM files";
pub async fn files(State(app): State<S>, u: User, q: Q) -> J {
    let g = |k: &str| q.get(k).cloned().filter(|v| !v.is_empty());
    let like = g("q").map(|t| format!("%{}%", t.replace(['%', '_'], " ")));
    Ok(Json(
        json!({ "files": app.db.rows(&format!("{FILE} WHERE user_id=?1 AND (?2 IS NULL OR kind=?2) AND (?3 IS NULL OR project_id=?3) AND (?4 IS NULL OR name LIKE ?4) ORDER BY created_at DESC LIMIT 500"), (&u.id, g("kind"), g("project_id"), like))? }),
    ))
}
pub async fn store_file(
    app: &S,
    user: &str,
    name: &str,
    kind: &str,
    project: Option<&str>,
    data: Vec<u8>,
) -> R<(Value, bool)> {
    let d = docs::read(name, data.clone()).await?;
    let id = new_id();
    app.db.exec("INSERT INTO files(id,user_id,project_id,name,kind,media_type,bytes,text,data,created_at,unread) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        rusqlite::params![id, user, project, name, kind, d.media, data.len() as i64, d.text, data, now(), json!(d.unread).to_string()])?;
    Ok((
        app.db
            .row(&format!("{FILE} WHERE id=?1"), [&id])?
            .unwrap_or_default(),
        d.cut,
    ))
}
pub fn file_of(b: &Body) -> R<(String, Vec<u8>)> {
    let name = named(
        b.str("name").rsplit(['/', '\\']).next().unwrap_or(""),
        200,
        "The file name",
    )?;
    let raw = b.str("data");
    let data = STANDARD
        .decode(
            raw.split_once("base64,")
                .map_or(raw.as_str(), |x| x.1)
                .trim(),
        )
        .map_err(|_| bad("The file is not valid."))?;
    Ok((name, data))
}
pub async fn file_new(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let (name, data) = file_of(&b)?;
    if b.0["temporary"] == true {
        let bytes = data.len();
        let mut d = docs::read(&name, data.clone()).await?;
        // Nothing of a temporary chat is kept, so its pictures are read now and not with the question.
        let chat = app.llm.pick(b.0["model"].as_str()).await.ok();
        let eyes = reader::eyes(&app, chat.as_ref()).await;
        if !d.unread.is_empty() {
            match &eyes {
                Some(eyes) => {
                    let data = std::sync::Arc::new(data.clone());
                    reader::complete(
                        &app,
                        eyes,
                        data,
                        &mut d.text,
                        &mut d.unread,
                        &mut |_| Ok(()),
                    )
                    .await?;
                }
                None if d.only_text().is_err() => return Err(bad(reader::NO_EYES)),
                None => {}
            }
        }
        let look = look::of(&app, data, eyes.as_ref())
            .await
            .map(|l| l.markdown());
        return Ok(
            Json(json!({ "name": name, "bytes": bytes, "text": d.text, "truncated": d.cut, "unread": d.unread, "look": look.unwrap_or_default() }))
                .into_response(),
        );
    }
    let kind = b.0["kind"].as_str().unwrap_or("attachment");
    if !["attachment", "generated", "cv", "space"].contains(&kind) {
        return Err(bad("Unknown kind of file."));
    }
    let project = b.0["project_id"].as_str().filter(|p| !p.is_empty());
    if let Some(p) = project {
        own_project(&app, &u.id, p)?;
    }
    let (mut f, cut) = store_file(&app, &u.id, &name, kind, project, data).await?;
    f["truncated"] = json!(cut);
    Ok(made(f))
}
pub async fn file_get(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Response> {
    let got = app.db.lock().query_row(
        "SELECT name,media_type,data FROM files WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        },
    );
    let (name, media, data) = match got {
        Err(rusqlite::Error::QueryReturnedNoRows) => return Err(gone("file")),
        x => x?,
    };
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._- ".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let how = if media == "application/pdf" {
        "inline"
    } else {
        "attachment"
    };
    let media = if media.starts_with("text/") {
        "text/plain; charset=utf-8".into()
    } else {
        media
    };
    Ok((
        [
            (header::CONTENT_TYPE, media),
            (
                header::CONTENT_DISPOSITION,
                format!("{how}; filename=\"{safe}\""),
            ),
            (header::CACHE_CONTROL, "private, no-store".into()),
        ],
        data,
    )
        .into_response())
}
pub async fn file_delete(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    if app
        .db
        .exec("DELETE FROM files WHERE id=?1 AND user_id=?2", (id, &u.id))?
        == 0
    {
        return Err(gone("file"));
    }
    Ok(ok())
}

// ---- projects ----
const PROJECT: &str = "SELECT p.id,p.name,p.description,p.instructions,p.color,p.icon,p.repo_url,p.folder_id AS \"folder_id!o\",f.name AS \"folder_name!o\",f.path AS \"folder_path!o\",p.pinned_at,p.created_at,p.updated_at,(SELECT COUNT(*) FROM conversations WHERE project_id=p.id) AS conversation_count,(SELECT COUNT(*) FROM files WHERE project_id=p.id) AS file_count FROM projects p LEFT JOIN folders f ON f.id=p.folder_id AND f.user_id=p.user_id";
pub async fn projects(State(app): State<S>, u: User) -> J {
    Ok(Json(
        json!({ "projects": app.db.rows(&format!("{PROJECT} WHERE p.user_id=?1 ORDER BY p.pinned_at IS NULL, p.pinned_at DESC, p.updated_at DESC"), [&u.id])? }),
    ))
}
fn project(app: &S, user: &str, id: &str) -> R<Value> {
    app.db
        .row(
            &format!("{PROJECT} WHERE p.id=?1 AND p.user_id=?2"),
            (id, user),
        )?
        .ok_or_else(|| gone("project"))
}
/// The folder that a request links to a project, or none. Only one that this person allowed.
fn linked_folder(app: &S, user: &str, b: &Body) -> R<Option<String>> {
    let id = match &b.0["folder_id"] {
        Value::Null => return Ok(None),
        Value::String(id) if id.is_empty() => return Ok(None),
        Value::String(id) => id,
        _ => return Err(bad("The folder is not valid.")),
    };
    if app.db.int(
        "SELECT COUNT(*) FROM folders WHERE id=?1 AND user_id=?2",
        (id, user),
    )? == 0
    {
        return Err(gone("folder"));
    }
    Ok(Some(id.clone()))
}
fn at_most(b: &Body, k: &str, n: usize) -> R<String> {
    let v = b.str(k);
    if v.chars().count() > n {
        Err(bad(format!("The {k} can have at most {n} characters.")))
    } else {
        Ok(v.trim().into())
    }
}
pub async fn project_new(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let id = new_id();
    let folder = linked_folder(&app, &u.id, &b)?;
    let pinned_at = b.0["pinned"].as_bool().unwrap_or(false).then(now);
    app.db.exec(
        "INSERT INTO projects(id,user_id,name,description,instructions,color,icon,repo_url,folder_id,pinned_at,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)",
        (
            &id,
            &u.id,
            named(&b.str("name"), 80, "The project name")?,
            at_most(&b, "description", 500)?,
            at_most(&b, "instructions", 8000)?,
            at_most(&b, "color", 20)?,
            at_most(&b, "icon", 32)?,
            at_most(&b, "repo_url", 300)?,
            folder,
            pinned_at,
            now(),
        ),
    )?;
    Ok(made(json!({ "project": project(&app, &u.id, &id)? })))
}
pub async fn project_get(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    Ok(Json(json!({ "project": project(&app, &u.id, &id)? })))
}
pub async fn project_patch(State(app): State<S>, u: User, Path(id): Path<String>, b: Body) -> J {
    project(&app, &u.id, &id)?;
    let name = if b.has("name") {
        Some(named(&b.str("name"), 80, "The project name")?)
    } else {
        None
    };
    let opt = |k: &str, n| -> R<Option<String>> {
        if b.has(k) {
            Ok(Some(at_most(&b, k, n)?))
        } else {
            Ok(None)
        }
    };
    // Everything is checked before the one statement that writes, so a refused request changes nothing.
    let folder = linked_folder(&app, &u.id, &b)?;
    let pinned = b.0["pinned"].as_bool();
    // A pin is no change of the project, and saving a pinned one again keeps its place among the others.
    let changed =
        b.0.as_object()
            .is_some_and(|fields| fields.keys().any(|k| k != "pinned"));
    app.db.exec(
        "UPDATE projects SET name=COALESCE(?3,name),description=COALESCE(?4,description),instructions=COALESCE(?5,instructions),color=COALESCE(?6,color),icon=COALESCE(?7,icon),repo_url=COALESCE(?8,repo_url),
            folder_id=CASE WHEN ?9 THEN ?10 ELSE folder_id END,
            pinned_at=CASE WHEN ?11 IS NULL THEN pinned_at WHEN ?11 THEN COALESCE(pinned_at,?13) END,
            updated_at=CASE WHEN ?12 THEN ?13 ELSE updated_at END WHERE id=?1 AND user_id=?2",
        rusqlite::params![
            id,
            u.id,
            name,
            opt("description", 500)?,
            opt("instructions", 8000)?,
            opt("color", 20)?,
            opt("icon", 32)?,
            opt("repo_url", 300)?,
            b.has("folder_id"),
            folder,
            pinned,
            changed,
            now(),
        ],
    )?;
    Ok(Json(json!({ "project": project(&app, &u.id, &id)? })))
}
pub async fn project_delete(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    project(&app, &u.id, &id)?;
    app.db.exec("DELETE FROM projects WHERE id=?1", [&id])?;
    Ok(ok())
}

// ---- PWA Code & Artifacts overviews ----
fn host_device_name() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        for key in ["HOSTNAME", "COMPUTERNAME"] {
            if let Ok(v) = std::env::var(key) {
                let v = v.trim();
                if !v.is_empty() {
                    return v.to_string();
                }
            }
        }
        if let Ok(out) = std::process::Command::new("hostname").output()
            && out.status.success()
        {
            let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !v.is_empty() {
                return v;
            }
        }
        "This computer".into()
    })
}

pub async fn code_overview(State(app): State<S>, u: User) -> J {
    // A folder whose time is over is of no use for a new session.
    let folders = app.db.rows(
        "SELECT id,name,path,access,repo AS \"repo!o\",created_at FROM folders WHERE user_id=?1 AND (expires_at IS NULL OR expires_at>?2) ORDER BY created_at DESC LIMIT 50",
        (&u.id, now()),
    )?;
    // As in the list of agents: what Pilot was asked for is no coding session, and the runs of a team or Plan belong to them.
    let runs = app.db.rows(
        "SELECT id,agent,model,folder,goal,state,branch AS \"branch!o\",created_at,updated_at FROM runs WHERE user_id=?1 AND agent<>?2 AND card_id IS NULL AND node_id IS NULL ORDER BY updated_at DESC LIMIT 20",
        (&u.id, crate::pilot::ID),
    )?;
    let teams = app.db.rows(
        "SELECT id,name,goal,folder,kind,state,created_at,updated_at FROM teams WHERE user_id=?1 ORDER BY updated_at DESC LIMIT 10",
        [&u.id],
    )?;
    let plans = app.db.rows(
        "SELECT id,name,goal,folder,state,created_at,updated_at FROM missions WHERE user_id=?1 ORDER BY updated_at DESC LIMIT 10",
        [&u.id],
    )?;
    let mut sessions: Vec<Value> = Vec::with_capacity(runs.len() + teams.len() + plans.len());
    for r in runs {
        let folder = s(&r["folder"]);
        let state = s(&r["state"]);
        let branch = s(&r["branch"]);
        let subtitle = if !branch.is_empty() {
            format!("{branch} · {state}")
        } else if !folder.is_empty() {
            format!("{folder} · {state}")
        } else {
            state.clone()
        };
        sessions.push(json!({
            "id": r["id"],
            "kind": "agent",
            "title": r["goal"],
            "subtitle": subtitle,
            "state": state,
            "folder": folder,
            "agent": r["agent"],
            "updated_at": r["updated_at"],
        }));
    }
    for t in teams {
        let folder = s(&t["folder"]);
        let state = s(&t["state"]);
        let title = if !s(&t["name"]).is_empty() {
            t["name"].clone()
        } else {
            t["goal"].clone()
        };
        let subtitle = if !folder.is_empty() {
            format!("Team · {folder} · {state}")
        } else {
            format!("Team · {state}")
        };
        sessions.push(json!({
            "id": t["id"],
            "kind": "team",
            "title": title,
            "subtitle": subtitle,
            "state": state,
            "folder": folder,
            "updated_at": t["updated_at"],
        }));
    }
    for p in plans {
        let folder = s(&p["folder"]);
        let state = s(&p["state"]);
        let title = if !s(&p["name"]).is_empty() {
            p["name"].clone()
        } else {
            p["goal"].clone()
        };
        let subtitle = if !folder.is_empty() {
            format!("Plan · {folder} · {state}")
        } else {
            format!("Plan · {state}")
        };
        sessions.push(json!({
            "id": p["id"],
            "kind": "plan",
            "title": title,
            "subtitle": subtitle,
            "state": state,
            "folder": folder,
            "updated_at": p["updated_at"],
        }));
    }
    sessions.sort_by(|a, b| s(&b["updated_at"]).cmp(&s(&a["updated_at"])));
    sessions.truncate(30);
    Ok(Json(json!({
        "device": {
            "name": host_device_name(),
            "os": std::env::consts::OS,
            "online": true,
            "version": env!("CARGO_PKG_VERSION"),
        },
        "folders": folders,
        "sessions": sessions,
    })))
}

/// The beginning of a text on one line, without the marks of headings and code.
fn plain_excerpt(raw: &str, most: usize) -> String {
    let line = raw
        .lines()
        .map(|l| l.trim().trim_start_matches('#').trim())
        .filter(|l| !l.is_empty() && !l.starts_with("```"))
        .collect::<Vec<_>>()
        .join(" ");
    match line.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}
/// The most artifacts in one reply, and of each kind.
const ARTIFACTS: usize = 50;
/// What replies made: a document, a diagram, or pictures and videos. The words find the messages through the search
/// index, so that not every message has to be read.
const MADE: [(&str, &str, &str); 3] = [
    ("doc", "Doc", "m.intent='design-doc'"),
    (
        "diagram",
        "Diagram",
        "COALESCE(m.intent,'')<>'design-doc' AND instr(m.content,'```mermaid')>0 AND m.rowid IN (SELECT rowid FROM messages_fts WHERE messages_fts MATCH 'mermaid')",
    ),
    (
        "media",
        "Media",
        "instr(m.content,'](/api/uploads/')>0 AND m.rowid IN (SELECT rowid FROM messages_fts WHERE messages_fts MATCH '\"api uploads\"')",
    ),
];

/// What the person and the models made here, newest first: `kind` keeps one kind, and `q` searches titles and texts.
pub async fn artifacts(State(app): State<S>, u: User, q: Q) -> J {
    let given = |k: &str| q.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
    let kind = given("kind");
    if kind.is_some_and(|k| !["doc", "diagram", "media", "deck", "file"].contains(&k)) {
        return Err(bad("Unknown kind of artifact."));
    }
    let words = given("q");
    if words.is_some_and(|w| w.chars().count() > 100) {
        return Err(bad("A search can have at most 100 characters."));
    }
    let like = words.map(|w| {
        let w = w
            .replace('\\', r"\\")
            .replace('%', r"\%")
            .replace('_', r"\_");
        format!("%{w}%")
    });
    let wanted = |k: &str| kind.is_none_or(|only| only == k);
    let mut items: Vec<Value> = Vec::new();
    for (kind, label, which) in MADE {
        if !wanted(kind) {
            continue;
        }
        let found = app.db.rows(
            &format!(r"SELECT m.id,m.conversation_id,c.title,substr(m.content,1,2000) AS text,CASE WHEN ?4 THEN m.content END AS media,m.created_at
                FROM conversations c JOIN messages m ON m.conversation_id=c.id
                WHERE c.user_id=?1 AND m.role='assistant' AND {which} AND (?2 IS NULL OR c.title LIKE ?2 ESCAPE '\' OR m.content LIKE ?2 ESCAPE '\')
                ORDER BY m.created_at DESC LIMIT ?3"),
            (&u.id, &like, ARTIFACTS as i64, kind == "media"),
        )?;
        for m in found {
            let mut item = json!({
                "id": m["id"], "kind": kind, "label": label, "title": m["title"], "ai": true,
                "conversation_id": m["conversation_id"], "updated_at": m["created_at"],
            });
            if kind == "media" {
                let text = s(&m["media"]);
                let Some(first) = chat::IMAGE.captures(&text) else {
                    continue; // an address in the words, and no picture
                };
                item["preview"] = json!(plain_excerpt(&first[1], 240));
                item["url"] = json!(format!("/api/uploads/{}", &first[2]));
                item["video"] = json!(first[3].contains("type=video"));
            } else {
                item["preview"] = json!(plain_excerpt(&s(&m["text"]), 240));
            }
            items.push(item);
        }
    }
    if wanted("deck") {
        let decks = app.db.rows(
            r#"SELECT id,title,format,substr(caption,1,2000) AS caption,substr(raw_text,1,2000) AS raw_text,slides AS "slides!j",updated_at FROM studio_carousels
                WHERE user_id=?1 AND (?2 IS NULL OR title LIKE ?2 ESCAPE '\' OR caption LIKE ?2 ESCAPE '\' OR raw_text LIKE ?2 ESCAPE '\' OR slides LIKE ?2 ESCAPE '\')
                ORDER BY updated_at DESC LIMIT ?3"#,
            (&u.id, &like, ARTIFACTS as i64),
        )?;
        for c in decks {
            let first = &c["slides"][0];
            let text = [
                s(&c["caption"]),
                s(&c["raw_text"]),
                format!("{} {}", s(&first["title"]), s(&first["body"])),
            ]
            .into_iter()
            .find(|t| !t.trim().is_empty())
            .unwrap_or_default();
            items.push(json!({
                "id": c["id"], "kind": "deck", "label": "Deck", "title": c["title"], "ai": false,
                "preview": plain_excerpt(&text, 240), "format": c["format"],
                "slide_count": c["slides"].as_array().map_or(0, Vec::len), "updated_at": c["updated_at"],
            }));
        }
    }
    if wanted("file") {
        let files = app.db.rows(
            r"SELECT id,name,kind,media_type,bytes,substr(text,1,2000) AS text,created_at FROM files
                WHERE user_id=?1 AND kind IN ('generated','space') AND (?2 IS NULL OR name LIKE ?2 ESCAPE '\' OR text LIKE ?2 ESCAPE '\')
                ORDER BY created_at DESC LIMIT ?3",
            (&u.id, &like, ARTIFACTS as i64),
        )?;
        for f in files {
            items.push(json!({
                "id": f["id"], "kind": "file", "label": "File", "title": f["name"], "ai": f["kind"] == "generated",
                "preview": plain_excerpt(&s(&f["text"]), 240), "media_type": f["media_type"], "bytes": f["bytes"],
                "url": format!("/api/files/{}", s(&f["id"])), "updated_at": f["created_at"],
            }));
        }
    }
    items.sort_by(|a, b| s(&b["updated_at"]).cmp(&s(&a["updated_at"])));
    items.truncate(ARTIFACTS);
    let templates = app.db.int(
        "SELECT COUNT(*) FROM studio_templates WHERE user_id=?1",
        [&u.id],
    )?;
    Ok(Json(
        json!({ "artifacts": items, "templates_count": templates }),
    ))
}

// ---- settings and provider keys ----
pub async fn settings(State(app): State<S>, u: User) -> J {
    Ok(Json(json!({ "settings": app.settings(&u.id) })))
}
pub async fn settings_put(State(app): State<S>, u: User, b: Body) -> J {
    let given =
        b.0.get("settings")
            .filter(|v| v.is_object())
            .unwrap_or(&b.0)
            .clone();
    let mut all = app.settings(&u.id);
    for (k, v) in given.as_object().into_iter().flatten() {
        if !crate::prefs::PARTS.contains(&k.as_str()) {
            return Err(bad(format!("Unknown setting: {k}")));
        }
        let v = &crate::prefs::checked(k, v)?;
        match (all.get_mut(k), v) {
            (Some(Value::Object(old)), Value::Object(new)) => {
                for (a, b) in new {
                    old.insert(a.clone(), b.clone());
                }
            }
            _ => all[k] = v.clone(),
        }
    }
    let text = all.to_string();
    if text.len() > 64 << 10 {
        return Err(bad("The settings are too long."));
    }
    app.db
        .exec("UPDATE users SET settings=?2 WHERE id=?1", (&u.id, text))?;
    Ok(Json(json!({ "settings": all })))
}
pub async fn providers(State(app): State<S>, u: User) -> J {
    u.admin()?;
    Ok(Json(
        json!({ "providers": app.llm.providers(), "ollama": { "url": app.llm.ollama, "up": app.llm.up().await } }),
    ))
}
pub async fn provider_put(State(app): State<S>, u: User, Path(p): Path<String>, b: Body) -> J {
    u.admin()?;
    u.recent(&app)?;
    app.llm
        .set_provider(&p, b.0["key"].as_str(), b.0["base_url"].as_str())?;
    app.audit(&u.id, "provider.change", None, None, Some(&p));
    let name = crate::llm::CLOUD
        .into_iter()
        .find(|x| *x == p)
        .unwrap_or("openai");
    // Try it at once, so a wrong key shows here and not in the next chat.
    let check = if app.llm.key(name).is_some() {
        match app.llm.list(name).await {
            Ok(l) => json!({ "ok": true, "models": l.len() }),
            Err(e) => json!({ "ok": false, "error": e.msg }),
        }
    } else {
        Value::Null
    };
    Ok(Json(
        json!({ "providers": app.llm.providers(), "check": check }),
    ))
}
pub async fn models(State(app): State<S>, _u: User) -> J {
    let list = app.llm.models().await;
    let default = app
        .llm
        .pick(None)
        .await
        .map(|m| m.name)
        .unwrap_or_else(|_| app.llm.default_model.clone());
    let images = crate::media::image_models(&app.cfg);
    Ok(Json(json!({
        "default": default, "models": list.iter().map(|m| &m.name).collect::<Vec<_>>(), "installed": list,
        "voice": crate::media::can_hear(&app.cfg), "images": !images.is_empty(), "video": crate::media::has_video(&app.cfg), "video_model": crate::media::video_model_name(&app.cfg), "video_max_seconds": crate::media::max_video_seconds(&app.cfg), "video_compose": crate::media::can_compose_video(&app.cfg), "image_models": images,
        "host_os": std::env::consts::OS,
        "photo_edit": { "match": crate::media::EDIT_MATCH, "except": crate::media::EDIT_EXCEPT }, "style_match": crate::media::STYLE_MATCH,
    })))
}
pub async fn skills(_u: User) -> Json<Value> {
    Json(json!({ "skills": crate::catalog::SKILLS.skills }))
}

// ---- notes ----
pub async fn notes(State(app): State<S>, u: User) -> J {
    Ok(Json(json!({
        "notifications": app.db.rows("SELECT id,title,body,kind,resource_type AS \"resource_type!o\",resource_id AS \"resource_id!o\",read_at,created_at FROM notifications WHERE user_id=?1 ORDER BY created_at DESC LIMIT 200", [&u.id])?,
        "unread": app.db.int("SELECT COUNT(*) FROM notifications WHERE user_id=?1 AND read_at IS NULL", [&u.id])?,
    })))
}
pub async fn note_new(State(app): State<S>, u: User, b: Body) -> R<Response> {
    app.notify(
        &u.id,
        "note",
        &named(&b.str("title"), 140, "The title")?,
        &at_most(&b, "body", 2000)?,
        None,
    );
    Ok(made(json!({ "ok": true })))
}
pub async fn note_read(State(app): State<S>, u: User, Path(id): Path<String>, b: Body) -> J {
    if b.0["read"] == false {
        app.db.exec(
            "UPDATE notifications SET read_at=NULL WHERE id=?1 AND user_id=?2",
            (id, &u.id),
        )?;
    } else {
        app.db.exec(
            "UPDATE notifications SET read_at=COALESCE(read_at,?3) WHERE id=?1 AND user_id=?2",
            (id, &u.id, now()),
        )?;
    }
    Ok(ok())
}
pub async fn notes_read(State(app): State<S>, u: User) -> J {
    app.db.exec(
        "UPDATE notifications SET read_at=?2 WHERE user_id=?1 AND read_at IS NULL",
        (&u.id, now()),
    )?;
    Ok(ok())
}
pub async fn note_delete(State(app): State<S>, u: User, Path(id): Path<String>) -> J {
    app.db.exec(
        "DELETE FROM notifications WHERE id=?1 AND user_id=?2",
        (id, &u.id),
    )?;
    Ok(ok())
}
pub async fn notes_clear(State(app): State<S>, u: User) -> J {
    app.db
        .exec("DELETE FROM notifications WHERE user_id=?1", [&u.id])?;
    Ok(ok())
}

// ---- what the engine did ----
pub async fn logs(State(app): State<S>, u: User) -> J {
    Ok(Json(json!({
        "admin": u.is_admin, "since": (chrono::Utc::now() - chrono::Duration::from_std(app.started.elapsed()).unwrap_or_default()).to_rfc3339(), "app": app.logs.list(u.is_admin),
        "activity": app.db.rows("SELECT time,action,agent AS \"agent!o\",decision AS \"decision!o\",detail AS \"detail!o\" FROM audit WHERE user_id=?1 ORDER BY id DESC LIMIT 200", [&u.id])?,
    })))
}
pub async fn usage(State(app): State<S>, u: User) -> J {
    let r = rows(&app.db.lock(), "SELECT (SELECT COUNT(*) FROM conversations WHERE user_id=?1) AS conversations,(SELECT COUNT(*) FROM conversations WHERE user_id=?1 AND archived) AS archived_chats,
        (SELECT COUNT(*) FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE c.user_id=?1) AS messages,(SELECT COALESCE(SUM(output_tokens),0) FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE c.user_id=?1) AS output_tokens,
        (SELECT COUNT(*) FROM projects WHERE user_id=?1) AS projects,(SELECT COUNT(*) FROM files WHERE user_id=?1 AND kind='space') AS space_files,(SELECT COUNT(*) FROM files WHERE user_id=?1 AND kind='attachment') AS attachment_files,
        (SELECT COUNT(*) FROM uploads WHERE user_id=?1) AS uploads,(SELECT COALESCE(SUM(bytes),0) FROM files WHERE user_id=?1)+(SELECT COALESCE(SUM(bytes),0) FROM uploads WHERE user_id=?1) AS storage_bytes,
        (SELECT COUNT(*) FROM plugins WHERE user_id=?1 AND enabled) AS enabled_plugins,(SELECT COUNT(*) FROM notifications WHERE user_id=?1 AND read_at IS NULL) AS unread_notifications,
        (SELECT COALESCE(SUM(input_tokens),0) FROM runs WHERE user_id=?1) AS agent_tokens_read,(SELECT COALESCE(SUM(output_tokens),0) FROM runs WHERE user_id=?1) AS agent_tokens_written", [&u.id])?.pop();
    Ok(Json(json!({ "usage": r })))
}
/// Everything of one account as one file, without passwords, keys and the bytes of pictures.
pub async fn export(State(app): State<S>, u: User) -> R<Response> {
    let mut out =
        json!({ "exported_at": now(), "account": u.json(), "settings": app.settings(&u.id) });
    for (k, sql) in [
        ("projects", "SELECT * FROM projects WHERE user_id=?1"),
        (
            "conversations",
            "SELECT * FROM conversations WHERE user_id=?1",
        ),
        (
            "messages",
            "SELECT m.* FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE c.user_id=?1 ORDER BY m.created_at",
        ),
        (
            "files",
            "SELECT id,project_id,name,kind,media_type,bytes,text,created_at FROM files WHERE user_id=?1",
        ),
        ("memories", "SELECT * FROM memories WHERE user_id=?1"),
        (
            "studio_brand_kits",
            "SELECT * FROM studio_brand_kits WHERE user_id=?1",
        ),
        (
            "studio_carousels",
            "SELECT * FROM studio_carousels WHERE user_id=?1",
        ),
        (
            "studio_templates",
            "SELECT id,name,source,format,config AS \"config!j\",created_at,updated_at FROM studio_templates WHERE user_id=?1",
        ),
        ("knowledge", "SELECT * FROM knowledge WHERE user_id=?1"),
        (
            "knowledge_documents",
            "SELECT s.*,(SELECT json_group_array(json_object('place',p.place,'heading',p.heading,'text',p.text)) FROM knowledge_pieces p WHERE p.source_id=s.id) AS \"pieces!j\" FROM knowledge_sources s JOIN knowledge k ON k.id=s.knowledge_id WHERE k.user_id=?1",
        ),
        ("folders", "SELECT * FROM folders WHERE user_id=?1"),
        (
            "folder_notes",
            "SELECT * FROM folder_notes WHERE user_id=?1",
        ),
        ("agent_runs", "SELECT * FROM runs WHERE user_id=?1"),
        (
            "agent_steps",
            "SELECT s.* FROM run_steps s JOIN runs r ON r.id=s.run_id WHERE r.user_id=?1",
        ),
        ("teams", "SELECT * FROM teams WHERE user_id=?1"),
        (
            "team_tasks",
            "SELECT c.*,(SELECT json_group_array(needs_id) FROM card_needs n WHERE n.card_id=c.id) AS \"needs!j\" FROM cards c JOIN teams t ON t.id=c.team_id WHERE t.user_id=?1 ORDER BY c.team_id,c.n",
        ),
        (
            "team_notes",
            "SELECT n.* FROM card_notes n JOIN teams t ON t.id=n.team_id WHERE t.user_id=?1",
        ),
        (
            "team_history",
            "SELECT e.* FROM team_events e JOIN teams t ON t.id=e.team_id WHERE t.user_id=?1",
        ),
        (
            "team_reviews",
            "SELECT b.* FROM review_batches b JOIN teams t ON t.id=b.team_id WHERE t.user_id=?1",
        ),
        (
            "team_review_passes",
            "SELECT p.* FROM review_passes p JOIN review_batches b ON b.id=p.batch_id JOIN teams t ON t.id=b.team_id WHERE t.user_id=?1",
        ),
        (
            "team_review_findings",
            "SELECT f.* FROM review_findings f JOIN review_batches b ON b.id=f.batch_id JOIN teams t ON t.id=b.team_id WHERE t.user_id=?1",
        ),
        (
            "team_rounds",
            "SELECT r.* FROM team_rounds r JOIN teams t ON t.id=r.team_id WHERE t.user_id=?1",
        ),
        ("reviews", "SELECT * FROM reviews WHERE user_id=?1"),
        ("missions", "SELECT * FROM missions WHERE user_id=?1"),
        (
            "mission_nodes",
            "SELECT n.*,(SELECT json_group_array(needs_id) FROM mission_needs d WHERE d.node_id=n.id) AS \"needs!j\" FROM mission_nodes n JOIN missions m ON m.id=n.mission_id WHERE m.user_id=?1 ORDER BY n.mission_id,n.n",
        ),
        (
            "mission_events",
            "SELECT e.* FROM mission_events e JOIN missions m ON m.id=e.mission_id WHERE m.user_id=?1",
        ),
        (
            "mission_triggers",
            "SELECT * FROM mission_triggers WHERE user_id=?1",
        ),
        (
            "notifications",
            "SELECT * FROM notifications WHERE user_id=?1",
        ),
        ("activity", "SELECT * FROM audit WHERE user_id=?1"),
    ] {
        out[k] = json!(app.db.rows(sql, [&u.id])?);
    }
    app.audit(&u.id, "data.export", None, None, None);
    Ok((
        [
            (header::CONTENT_TYPE, "application/json"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"eomara-export.json\"",
            ),
        ],
        out.to_string(),
    )
        .into_response())
}
/// Removes the account and all that belongs to it.
pub async fn account_delete(State(app): State<S>, u: User) -> J {
    u.recent(&app)?;
    // First what is on the disk, because afterwards nothing knows whose it was.
    crate::teams::remove_all(&app, &u.id).await?;
    crate::missions::remove_all(&app, &u.id).await?;
    app.runs.stop_all_of(&u.id).await;
    crate::work::remove_all(&app, &u.id, None).await?;
    app.db.exec("DELETE FROM users WHERE id=?1", [&u.id])?;
    // The next owner is a new profile at this computer, and not whoever made an account first.
    crate::auth::ensure_local_profile(&app.db)?;
    Ok(ok())
}
pub async fn health(State(app): State<S>) -> Json<Value> {
    let up = app.llm.up().await;
    let word = |b: bool| if b { "ok" } else { "down" };
    Json(
        json!({ "status": if up { "ready" } else { "degraded" }, "ollama": word(up), "model_service": "Ollama", "storage": "ok", "postgres": "not used (SQLite)", "redis": "not used", "default_model": app.llm.default_model,
        "queue_depth": app.gens.running(), "version": env!("CARGO_PKG_VERSION"), "uptime_seconds": app.started.elapsed().as_secs() }),
    )
}
pub async fn livez() -> &'static str {
    "ok"
}
pub async fn readyz(State(app): State<S>) -> R<&'static str> {
    app.db.int("SELECT 1", [])?;
    Ok("ok")
}
