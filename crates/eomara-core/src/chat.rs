//! Chats. Messages form a tree: editing a message or asking for another answer adds a sibling, and `leaf` names the end of the
//! path that is shown. An answer is written by a task of its own, so closing the page does not stop it.
use crate::{
    app::S,
    auth::User,
    catalog,
    db::{new_id, now, rows},
    design::{self, Out, Part, Tidy},
    diagrams, docs,
    effort::{self, Effort},
    err::{ApiError, R, bad, gone},
    grounded::{self, Found, Ground},
    guard::clip,
    handoff::{self, Origin},
    http::Body,
    keys::sha,
    knowledge::{self, Collection},
    llm::{Delta, Image, Installed, Msg, Req, s},
    look,
    memory::{self, Recall},
    prompt::{self, Fit, Turn},
    reader,
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

pub static IMAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"!\[([^\]]*)\]\(/api/uploads/([0-9a-fA-F-]{36})([^)]*)\)").unwrap()
});

// ---- running answers ----
#[derive(Default)]
struct Live {
    events: Vec<(&'static str, String)>,
    content: String,
    thinking: String,
    /// A long architecture document, which the page shows beside the chat.
    document: bool,
    /// The last of these events, for a page that starts to listen after them.
    context: Value,
    progress: Value,
    /// The passages of the answer, and later how it compares with them.
    sources: Value,
    status: &'static str,
}
pub struct Gen {
    pub id: String,
    user: String,
    conv: String,
    /// The message that is answered. Empty in a temporary chat.
    question: String,
    live: Mutex<Live>,
    seen: watch::Sender<usize>,
    pub cancel: CancellationToken,
}
#[derive(Default)]
pub struct Gens(Mutex<HashMap<String, Arc<Gen>>>);

impl Gen {
    fn emit(&self, name: &'static str, data: Value) {
        let mut l = self.live.lock().unwrap();
        match name {
            "token" => l.content.push_str(data["delta"].as_str().unwrap_or("")),
            "thinking" => l.thinking.push_str(data["delta"].as_str().unwrap_or("")),
            "document" => l.document = true,
            "context" => l.context = data.clone(),
            "progress" => l.progress = data.clone(),
            "sources" => l.sources = data.clone(),
            "done" | "cancelled" | "error" => l.status = name,
            _ => {}
        }
        l.events
            .push((name, json!({ "type": name, "data": data }).to_string()));
        let n = l.events.len();
        drop(l);
        self.seen.send_replace(n);
    }
    fn snapshot(&self) -> (usize, Value) {
        let l = self.live.lock().unwrap();
        (
            l.events.len(),
            json!({ "id": self.id, "content": l.content, "thinking": l.thinking, "document": l.document, "context": l.context, "progress": l.progress, "sources": l.sources, "status": l.status }),
        )
    }
    fn ended(&self) -> bool {
        self.live.lock().unwrap().status != "running"
    }
}
impl Gens {
    fn add(&self, user: &str, conv: &str, question: &str) -> Arc<Gen> {
        let g = Arc::new(Gen {
            id: new_id(),
            user: user.into(),
            conv: conv.into(),
            question: question.into(),
            live: Mutex::new(Live {
                status: "running",
                ..Default::default()
            }),
            seen: watch::channel(0).0,
            cancel: CancellationToken::new(),
        });
        self.0.lock().unwrap().insert(g.id.clone(), g.clone());
        g
    }
    fn get(&self, id: &str, user: &str) -> R<Arc<Gen>> {
        self.0
            .lock()
            .unwrap()
            .get(id)
            .filter(|g| g.user == user)
            .cloned()
            .ok_or_else(|| gone("reply"))
    }
    pub fn of_conv(&self, conv: &str) -> Option<String> {
        self.0
            .lock()
            .unwrap()
            .values()
            .find(|g| g.conv == conv && !g.ended())
            .map(|g| g.id.clone())
    }
    pub fn running(&self) -> usize {
        self.0
            .lock()
            .unwrap()
            .values()
            .filter(|g| !g.ended())
            .count()
    }
    pub fn cancel_all(&self) {
        for g in self.0.lock().unwrap().values() {
            g.cancel.cancel();
        }
    }
    /// After a message was deleted: stops the answer to it, and drops the texts of answers that are held for late readers.
    fn forget(&self, conv: &str, message: &str) {
        self.0.lock().unwrap().retain(|_, g| {
            if g.question == message {
                g.cancel.cancel();
            }
            g.conv != conv || !g.ended()
        });
    }
    pub fn cancel_conv(&self, conv: &str) {
        for g in self.0.lock().unwrap().values().filter(|g| g.conv == conv) {
            g.cancel.cancel();
        }
    }
}

// ---- reading a chat ----
const CONV: &str = "SELECT id,user_id,title,archived AS \"archived!b\",id AS active_branch_id,project_id AS \"project_id!o\",knowledge_id AS \"knowledge_id!o\",created_at,updated_at,pinned_at,revision FROM conversations";
pub fn conv(app: &S, user: &str, id: &str) -> R<Value> {
    let mut c = app
        .db
        .row(&format!("{CONV} WHERE id=?1 AND user_id=?2"), (id, user))?
        .ok_or_else(|| gone("chat"))?;
    c["generating"] = json!(app.gens.of_conv(id).is_some());
    Ok(c)
}
const MSG: &str = "SELECT id,conversation_id,parent_id,role,content,thinking AS \"thinking!o\",model AS \"model!o\",effort AS \"effort!o\",status,intent AS \"intent!o\",feedback AS \"feedback!o\",output_tokens AS \"output_tokens!o\",total_ms AS \"total_ms!o\",files AS \"files!j\",sources AS \"sources!jo\",created_at FROM messages";
/// The path from the first message to the leaf, with the siblings of each message.
fn path_of(all: Vec<Value>, leaf: &str) -> Vec<Value> {
    let mut kin: HashMap<(String, String), Vec<String>> = HashMap::new();
    for m in &all {
        kin.entry((s(&m["parent_id"]), s(&m["role"])))
            .or_default()
            .push(s(&m["id"]));
    }
    let mut by: HashMap<String, Value> = all.into_iter().map(|m| (s(&m["id"]), m)).collect();
    let (mut out, mut at) = (vec![], leaf.to_string());
    while let Some(mut m) = by.remove(&at) {
        at = s(&m["parent_id"]);
        let sib = &kin[&(at.clone(), s(&m["role"]))];
        if sib.len() > 1 {
            m["siblings"] = json!(sib);
        }
        if m["files"].as_array().is_none_or(Vec::is_empty) {
            m.as_object_mut().unwrap().remove("files");
        }
        out.push(m);
    }
    out.reverse();
    out
}
pub fn thread(app: &S, id: &str) -> R<Value> {
    let c = app
        .db
        .row("SELECT leaf,revision FROM conversations WHERE id=?1", [id])?
        .ok_or_else(|| gone("chat"))?;
    let all = app.db.rows(
        &format!("{MSG} WHERE conversation_id=?1 ORDER BY created_at, id"),
        [id],
    )?;
    let mut t = json!({ "messages": path_of(all, &s(&c["leaf"])), "revision": c["revision"] });
    if let Some(g) = app.gens.of_conv(id) {
        t["generation_id"] = json!(g);
    }
    Ok(t)
}
pub async fn messages(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    conv(&app, &u.id, &id)?;
    Ok(Json(thread(&app, &id)?))
}

// ---- changing a chat ----
struct New<'a> {
    conv: &'a str,
    parent: Option<&'a str>,
    role: &'a str,
    content: &'a str,
    thinking: Option<&'a str>,
    model: Option<&'a str>,
    effort: Option<&'a str>,
    status: &'a str,
    intent: Option<&'a str>,
    tokens: Option<i64>,
    ms: Option<i64>,
    files: Value,
    sources: Option<String>,
}
fn add(t: &rusqlite::Transaction, n: New) -> R<(String, i64)> {
    let id = new_id();
    t.execute("INSERT INTO messages(id,conversation_id,parent_id,role,content,thinking,model,status,intent,output_tokens,total_ms,files,created_at,effort,sources) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        rusqlite::params![id, n.conv, n.parent, n.role, n.content, n.thinking.filter(|x| !x.is_empty()), n.model, n.status, n.intent, n.tokens, n.ms, n.files.to_string(), now(), n.effort, n.sources])?;
    Ok((id.clone(), move_leaf(t, n.conv, Some(&id))?))
}
fn move_leaf(t: &rusqlite::Transaction, conv: &str, leaf: Option<&str>) -> R<i64> {
    Ok(t.query_row("UPDATE conversations SET leaf=?2, revision=revision+1, updated_at=?3 WHERE id=?1 RETURNING revision", (conv, leaf, now()), |r| r.get(0))?)
}
fn expect(t: &rusqlite::Transaction, conv: &str, b: &Body) -> R<Option<String>> {
    let c = rows(
        t,
        "SELECT leaf,revision FROM conversations WHERE id=?1",
        [conv],
    )?
    .pop()
    .ok_or_else(|| gone("chat"))?;
    if let Some(want) = b.0["expected_revision"].as_i64()
        && want != c["revision"]
    {
        return Err(ApiError::new(409, "This chat was changed on another page.")
            .code("stale_revision")
            .extra(json!({ "current_revision": c["revision"] })));
    }
    Ok(c["leaf"].as_str().map(str::to_string))
}
pub fn title_from(text: &str) -> String {
    let plain = IMAGE.replace_all(text, "");
    let one = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = one.chars().take(60).collect();
    if t.trim().is_empty() {
        "New chat".into()
    } else if one.chars().count() > 60 {
        format!("{}…", t.trim_end())
    } else {
        t
    }
}
/// Names a chat after its first message, unless the person named it.
fn autotitle(
    t: &rusqlite::Transaction,
    conv: &str,
    content: &str,
    first: bool,
) -> R<Option<String>> {
    if !first {
        return Ok(None);
    }
    let title = title_from(content);
    let n = t.execute("UPDATE conversations SET title=?2 WHERE id=?1 AND title IN ('New chat','New conversation','')", (conv, &title))?;
    Ok((n == 1).then_some(title))
}
/// Adds a message without asking a model, for pictures that the page made.
pub async fn append(State(app): State<S>, u: User, Path(id): Path<String>, b: Body) -> R<Response> {
    conv(&app, &u.id, &id)?;
    let (role, content) = (b.str("role"), b.str("content"));
    if !["user", "assistant"].contains(&role.as_str()) {
        return Err(bad("The role must be user or assistant."));
    }
    if content.trim().is_empty() || content.len() > 200_000 {
        return Err(bad("The message is empty or too long."));
    }
    let (mid, rev) = app.db.tx(|t| {
        let leaf = expect(t, &id, &b)?;
        autotitle(t, &id, &content, leaf.is_none())?;
        add(
            t,
            New {
                conv: &id,
                parent: leaf.as_deref(),
                role: &role,
                content: &content,
                thinking: None,
                model: None,
                effort: None,
                status: "complete",
                intent: None,
                tokens: None,
                ms: None,
                files: json!([]),
                sources: None,
            },
        )
    })?;
    let m = app.db.row(&format!("{MSG} WHERE id=?1"), [&mid])?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "message": m, "revision": rev })),
    )
        .into_response())
}
fn idle(app: &S, id: &str) -> R<()> {
    if app.gens.of_conv(id).is_some() {
        Err(ApiError::new(409, "A reply is still being written in this chat.").code("busy"))
    } else {
        Ok(())
    }
}

/// The end of the newest path below a message.
fn newest_end(t: &rusqlite::Transaction, from: &str) -> R<String> {
    let mut at = from.to_string();
    while let Some(m) = rows(
        t,
        "SELECT id FROM messages WHERE parent_id=?1 ORDER BY created_at DESC, id DESC LIMIT 1",
        [&at],
    )?
    .pop()
    {
        at = s(&m["id"]);
    }
    Ok(at)
}
/// Shows another version of a message, down to the newest end below it.
pub async fn select(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    conv(&app, &u.id, &id)?;
    idle(&app, &id)?;
    let mut at = b.str("message_id");
    if app.db.int(
        "SELECT COUNT(*) FROM messages WHERE id=?1 AND conversation_id=?2",
        (&at, &id),
    )? == 0
    {
        return Err(gone("message"));
    }
    app.db.tx(|t| {
        at = newest_end(t, &at)?;
        move_leaf(t, &id, Some(&at))
    })?;
    Ok(Json(thread(&app, &id)?))
}
/// Copies the chat up to a message into a new chat.
pub async fn fork(State(app): State<S>, u: User, Path(id): Path<String>, b: Body) -> R<Response> {
    let c = conv(&app, &u.id, &id)?;
    let list = thread(&app, &id)?["messages"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let upto = b.str("message_id");
    let n = if upto.is_empty() {
        list.len()
    } else {
        1 + list
            .iter()
            .position(|m| m["id"] == upto.as_str())
            .ok_or_else(|| gone("message"))?
    };
    let new = new_id();
    app.db.tx(|t| {
        t.execute("INSERT INTO conversations(id,user_id,project_id,title,created_at,updated_at,knowledge_id) VALUES(?1,?2,?3,?4,?5,?5,?6)", (&new, &u.id, c["project_id"].as_str(), format!("{} (copy)", s(&c["title"])), now(), c["knowledge_id"].as_str()))?;
        let mut parent: Option<String> = None;
        for m in &list[..n] {
            parent = Some(add(t, New { conv: &new, parent: parent.as_deref(), role: &s(&m["role"]), content: &s(&m["content"]), thinking: m["thinking"].as_str(), model: m["model"].as_str(), effort: m["effort"].as_str(), status: &s(&m["status"]), intent: None, tokens: m["output_tokens"].as_i64(), ms: m["total_ms"].as_i64(), files: m.get("files").cloned().unwrap_or(json!([])), sources: m.get("sources").map(Value::to_string) })?.0);
        }
        Ok(())
    })?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "conversation": conv(&app, &u.id, &new)? })),
    )
        .into_response())
}
fn owned(app: &S, user: &str, id: &str) -> R<Value> {
    app.db.row(&format!("{MSG} WHERE id=?1 AND conversation_id IN (SELECT id FROM conversations WHERE user_id=?2)"), (id, user))?.ok_or_else(|| gone("message"))
}
pub async fn feedback(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    owned(&app, &u.id, &id)?;
    let v = b.0["value"].as_i64().unwrap_or(0).clamp(-1, 1);
    app.db.exec(
        "UPDATE messages SET feedback=?2 WHERE id=?1",
        (&id, (v != 0).then_some(v)),
    )?;
    Ok(Json(json!({ "ok": true })))
}
/// Saves a diagram that the person changed in the chat, in place of the old one.
pub async fn redraw(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let m = owned(&app, &u.id, &id)?;
    let c = s(&m["conversation_id"]);
    idle(&app, &c)?;
    let content = diagrams::replace(&s(&m["content"]), &b.str("before"), &b.str("after"))?;
    let rev = app.db.tx(|t| {
        t.execute(
            "UPDATE messages SET content=?2 WHERE id=?1",
            (&id, &content),
        )?;
        Ok(t.query_row("UPDATE conversations SET revision=revision+1, updated_at=?2 WHERE id=?1 RETURNING revision", (&c, now()), |r| r.get::<_, i64>(0))?)
    })?;
    Ok(Json(json!({ "content": content, "revision": rev })))
}
/// Deletes one message for good, and nothing else: what follows it moves to its other version, or to the message before it.
pub async fn remove(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let m = owned(&app, &u.id, &id)?;
    let c = s(&m["conversation_id"]);
    let before = m["parent_id"].as_str();
    let content = s(&m["content"]);
    app.db.tx(|t| {
        let mut removed = Origin::default();
        if m["role"] == "assistant" {
            removed.add_sources(&m["sources"]);
        }
        if !removed.is_empty() {
            // Older answers can rely on the origin of the message being removed.
            let descendants = rows(t, "WITH RECURSIVE branch(id) AS (
                SELECT id FROM messages WHERE conversation_id=?1 AND parent_id=?2
                UNION SELECT m.id FROM messages m JOIN branch b ON m.parent_id=b.id WHERE m.conversation_id=?1)
                SELECT m.id,m.sources AS \"sources!j\" FROM branch b JOIN messages m ON m.id=b.id WHERE m.role='assistant'", (&c, &id))?;
            for r in descendants {
                let mut sources = r["sources"].clone();
                let mut origin = Origin::default();
                origin.add_sources(&sources);
                origin.merge(&removed);
                origin.attach(&mut sources);
                t.execute("UPDATE messages SET sources=?3 WHERE id=?2 AND conversation_id=?1", (&c, s(&r["id"]), sources.to_string()))?;
            }
        }
        let other = rows(
            t,
            "SELECT id FROM messages WHERE conversation_id=?1 AND parent_id IS ?2 AND role=?3 AND id<>?4 ORDER BY created_at DESC, id DESC LIMIT 1",
            (&c, before, s(&m["role"]), &id),
        )?
        .pop()
        .map(|o| s(&o["id"]));
        let leaf = rows(t, "SELECT leaf FROM conversations WHERE id=?1", [&c])?
            .pop()
            .ok_or_else(|| gone("chat"))?;
        if leaf["leaf"] == id.as_str() {
            let next = match &other {
                Some(o) => Some(newest_end(t, o)?),
                None => before.map(str::to_string),
            };
            move_leaf(t, &c, next.as_deref())?;
        }
        t.execute(
            "UPDATE messages SET parent_id=?2 WHERE parent_id=?1",
            (&id, other.as_deref().or(before)),
        )?;
        t.execute("DELETE FROM messages WHERE id=?1", [&id])?;
        // The name of the chat may be the text of this message.
        if m["role"] == "user" && !content.is_empty() {
            let first = rows(t, "SELECT content FROM messages WHERE conversation_id=?1 AND role='user' ORDER BY created_at, id LIMIT 1", [&c])?.pop();
            let title = first.map_or("New chat".into(), |f| title_from(&s(&f["content"])));
            t.execute(
                "UPDATE conversations SET title=?3 WHERE id=?1 AND title=?2",
                (&c, title_from(&content), title),
            )?;
        }
        t.execute(
            "DELETE FROM idempotency WHERE user_id=?1 AND instr(reply,?2)>0",
            (&u.id, &id),
        )?;
        // Its pictures go too, unless another message or a shared copy shows them.
        for p in IMAGE.captures_iter(&content) {
            t.execute("DELETE FROM uploads WHERE id=?1 AND user_id=?2
                AND NOT EXISTS(SELECT 1 FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE c.user_id=?2 AND instr(m.content,'/api/uploads/'||?1)>0)
                AND NOT EXISTS(SELECT 1 FROM shares s JOIN conversations c ON c.id=s.conversation_id WHERE c.user_id=?2 AND instr(s.messages,'/uploads/'||?1)>0)", (&p[2], &u.id))?;
        }
        Ok(())
    })?;
    app.gens.forget(&c, &id);
    Ok(Json(json!({ "ok": true })))
}

// ---- asking a model ----
fn load_image(app: &S, user: &str, id: &str) -> R<Option<Image>> {
    use base64::Engine;
    let found = app.db.lock().query_row(
        "SELECT media_type,data FROM uploads WHERE id=?1 AND user_id=?2",
        (id, user),
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
    );
    match found {
        Ok((media_type, data)) if media_type.starts_with("image/") => Ok(Some(Image {
            media_type,
            data: base64::engine::general_purpose::STANDARD.encode(data),
        })),
        Ok(_) => Ok(None),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn load_upload_bytes(app: &S, user: &str, id: &str) -> R<Option<(String, Vec<u8>)>> {
    let found = app.db.lock().query_row(
        "SELECT media_type,data FROM uploads WHERE id=?1 AND user_id=?2",
        (id, user),
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
    );
    match found {
        Ok(v) if v.0.starts_with("video/") => Ok(Some(v)),
        Ok(_) => Ok(None),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.into()),
    }
}
/// A picture that a temporary chat sends along. Only its first bytes say what it is.
fn picture(data: &str) -> R<Image> {
    use base64::Engine;
    let data = data.split_once("base64,").map_or(data, |x| x.1);
    let raw = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| bad("The picture is damaged."))?;
    if raw.len() > 8 << 20 {
        return Err(bad("The picture is too large."));
    }
    Ok(Image {
        media_type: crate::data::sniff(&raw)
            .ok_or_else(|| bad("Only PNG, JPEG, WebP and GIF pictures can be used."))?
            .into(),
        data: data.to_string(),
    })
}
struct Asked {
    user: String,
    /// The chat, which is not searched for what was said in other chats. Empty in a temporary one.
    conv: String,
    /// Whether it may look at what is remembered. A temporary chat may not, unless the app that asks says so.
    recalls: bool,
    turns: Vec<Turn>,
    /// Which files of the turns are stored: the turn, the place in it, and the id.
    stored: Vec<(usize, usize, String)>,
    /// How the files of a temporary chat look: the turn, the name, and the description.
    looks: Vec<(usize, String, String)>,
    images: Vec<Image>,
    /// Uploaded short videos on the latest media turn: `(upload_id, alt)`.
    videos: Vec<(String, String)>,
    /// Whether web access/search was requested for this turn.
    web: bool,
    system: String,
    guidance: Option<String>,
    model: Installed,
    think: bool,
    effort: Option<Effort>,
    /// The parts of a document to write, instead of a short answer.
    document: Option<Vec<Part>>,
    /// The words of the person alone.
    words: String,
    /// The collection that the answer has to come from.
    knowledge: Option<Collection>,
    /// The locks of the earlier answers that the model can see.
    origin: Origin,
}
impl Asked {
    /// Tells the model one more thing about this answer.
    fn also(&mut self, note: &str) {
        let all = self.guidance.get_or_insert_default();
        if !all.is_empty() {
            all.push('\n');
        }
        all.push_str(note);
    }
}
/// The collection of a chat, if it has one that this model may see.
fn collection(app: &S, user: &str, id: &Value, model: &Installed) -> R<Option<Collection>> {
    match id.as_str().filter(|i| !i.is_empty()) {
        Some(id) => knowledge::open(app, user, id, Some(&model.name)).map(Some),
        None => Ok(None),
    }
}

/// Refuses a cloud model when an answer up to this message came from documents that stay on this computer.
fn may_read(app: &S, user: &str, upto: Option<&str>, model: &Installed) -> R<()> {
    match upto {
        Some(id) if !id.is_empty() && crate::llm::is_cloud(&model.name) => {
            handoff::of_message(app, user, id)?.check_chat(app, user, &model.name)
        }
        _ => Ok(()),
    }
}

/// How a model is to work on an answer: the level of effort, or only the switch that older apps send.
#[derive(Clone, Copy)]
struct How {
    think: bool,
    effort: Option<Effort>,
    web: bool,
}
fn how(app: &S, user: &str, b: &Body) -> R<How> {
    Ok(How {
        think: b.0["think"] == true,
        effort: effort::chosen(app, user, b, None)?,
        web: b.0["web"] == true,
    })
}

/// The rules, user instructions, and those of the project. Dynamic profile/date lines sit at the end so the preamble and instructions prefix stay cacheable.
pub fn system_for(app: &S, user: &str, project: Option<&str>) -> String {
    let set = app.settings(user);
    let mut out = prompt::PREAMBLE.to_string();
    let i = &set["instructions"];
    if i["enabled"] == true {
        if let Some(a) = i["about"].as_str().filter(|a| !a.trim().is_empty()) {
            out.push_str(&format!("\n\nAbout the user:\n{}", a.trim()));
        }
        if let Some(a) = i["style"].as_str().filter(|a| !a.trim().is_empty()) {
            out.push_str(&format!(
                "\n\nHow the user wants you to answer:\n{}",
                a.trim()
            ));
        }
    }
    if let Some(p) = project.and_then(|p| {
        app.db
            .row(
                "SELECT name,instructions FROM projects WHERE id=?1 AND user_id=?2",
                (p, user),
            )
            .ok()
            .flatten()
    }) && !s(&p["instructions"]).trim().is_empty()
    {
        out.push_str(&format!(
            "\n\nInstructions of the project \"{}\":\n{}",
            s(&p["name"]),
            s(&p["instructions"]).trim()
        ));
    }
    if let Some(n) = set["profile"]["display_name"]
        .as_str()
        .filter(|n| !n.trim().is_empty())
    {
        out.push_str(&format!("\n\nThe user's name is {}.", n.trim()));
    }
    if let Some(w) = set["profile"]["work"]
        .as_str()
        .filter(|w| !w.trim().is_empty())
    {
        out.push_str(&format!("\nThe user's work: {}.", w.trim()));
    }
    out.push_str(&format!(
        "\nToday is {}.",
        chrono::Local::now().format("%A, %-d %B %Y")
    ));
    out
}
fn role(r: &str) -> &'static str {
    if r == "assistant" {
        "assistant"
    } else {
        "user"
    }
}

/// Takes the shown path of a chat and prepares it for a model.
fn gather(
    app: &S,
    user: &str,
    project: Option<&str>,
    list: &[Value],
    model: Installed,
    how: How,
) -> R<Asked> {
    let last_images = list.iter().rposition(|m| {
        m["role"] == "user"
            && (m["images"].as_array().is_some_and(|i| !i.is_empty())
                || IMAGE.is_match(m["content"].as_str().unwrap_or("")))
    });
    let sees = model.capabilities.iter().any(|c| c == "vision");
    let (mut turns, mut images, mut videos) = (vec![], vec![], vec![]);
    let (mut stored, mut looks) = (vec![], vec![]);
    for (i, m) in list.iter().enumerate() {
        let raw = s(&m["content"]);
        let send = Some(i) == last_images;
        if send {
            for c in IMAGE.captures_iter(&raw) {
                if &c[3] == "?type=video" {
                    if videos.len() < 2 {
                        videos.push((c[2].to_string(), c[1].to_string()));
                    }
                } else if sees
                    && images.len() < 4
                    && let Some(img) = load_image(app, user, &c[2])?
                {
                    images.push(img);
                }
            }
        }
        let content = IMAGE
            .replace_all(&diagrams::for_model(&raw), |c: &regex::Captures| {
                if &c[3] == "?type=video" {
                    format!("[video: {}]", &c[1])
                } else if send && sees {
                    String::new()
                } else {
                    format!("[image: {}]", &c[1])
                }
            })
            .trim()
            .to_string();
        let mut files = vec![];
        if send && sees {
            for d in m["images"]
                .as_array()
                .into_iter()
                .flatten()
                .take(4usize.saturating_sub(images.len()))
            {
                images.push(picture(d.as_str().unwrap_or(""))?);
            }
        }
        for f in m["documents"].as_array().into_iter().flatten().take(5) {
            if let Some(l) = f["look"].as_str().filter(|l| !l.is_empty()) {
                looks.push((turns.len(), s(&f["name"]), clip(l, 8000)));
            }
            files.push((s(&f["name"]), s(&f["text"])));
        } // of a temporary chat
        for f in m["files"].as_array().into_iter().flatten() {
            if let Some(t) = f["text"].as_str() {
                files.push((s(&f["name"]), t.to_string()));
            } else if let Some(t) = app.db.text(
                "SELECT text FROM files WHERE id=?1 AND user_id=?2",
                (s(&f["id"]), user),
            )? {
                stored.push((turns.len(), files.len(), s(&f["id"])));
                files.push((s(&f["name"]), t));
            }
        }
        if content.is_empty() && files.is_empty() && !send {
            continue;
        }
        turns.push(Turn {
            role: role(&s(&m["role"])),
            content,
            files,
        });
    }
    let last_user = list.iter().rposition(|m| m["role"] == "user").unwrap_or(0);
    let last = list
        .iter()
        .rev()
        .find(|m| m["role"] == "user")
        .map(|m| s(&m["content"]))
        .unwrap_or_default();
    let document = design::wanted(&last);
    let long = document
        .as_deref()
        .filter(|_| model.provider.is_some())
        .map(design::outline);
    let guidance = long
        .or_else(|| catalog::skill_of(&last).map(catalog::guidance))
        .or_else(|| {
            let shown = Some(last_user) == last_images && !images.is_empty();
            catalog::hint(&last, shown).map(str::to_string)
        });
    Ok(Asked {
        user: user.to_string(),
        conv: String::new(),
        recalls: false,
        turns,
        stored,
        looks,
        images,
        videos,
        web: how.web,
        system: system_for(app, user, project),
        guidance,
        model,
        think: how.think,
        effort: how.effort,
        document,
        words: IMAGE.replace_all(&last, "").into_owned(),
        knowledge: None,
        origin: Origin::default(),
    })
}
fn check_sight(content: &str, m: &Installed) -> R<usize> {
    let (videos, n) = IMAGE
        .captures_iter(content)
        .fold((0, 0), |(videos, images), c| {
            if &c[3] == "?type=video" {
                (videos + 1, images)
            } else {
                (videos, images + 1)
            }
        });
    if videos > 2 {
        return Err(bad("At most 2 short videos in one message."));
    }
    if n > 4 {
        return Err(bad("At most 4 pictures in one message."));
    }
    if n > 0 && !m.capabilities.iter().any(|c| c == "vision") {
        return Err(bad(format!(
            "{} cannot read images. Choose a model with vision.",
            m.name
        )));
    }
    Ok(n)
}

/// Answers a repeated request with the first answer to it, so a lost reply never sends a message twice.
fn seen_before(app: &S, user: &str, h: &HeaderMap, b: &Body) -> R<(Option<String>, Option<Value>)> {
    let Some(key) = h
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|k| !k.is_empty() && k.len() <= 100)
    else {
        return Ok((None, None));
    };
    let Some(old) = app.db.row(
        "SELECT body_hash,reply AS \"reply!j\" FROM idempotency WHERE user_id=?1 AND key=?2",
        (user, key),
    )?
    else {
        return Ok((Some(key.into()), None));
    };
    if old["body_hash"] != sha(b.0.to_string()).as_str() {
        return Err(ApiError::new(409, "This key was used for another message.")
            .code("idempotency_mismatch"));
    }
    Ok((Some(key.into()), Some(old["reply"].clone())))
}
fn remember(app: &S, user: &str, key: Option<String>, b: &Body, reply: &Value) -> R<()> {
    if let Some(k) = key {
        app.db.exec("INSERT OR REPLACE INTO idempotency(user_id,key,body_hash,reply,created_at) VALUES(?1,?2,?3,?4,?5)", (user, k, sha(b.0.to_string()), reply.to_string(), now()))?;
    }
    Ok(())
}

pub async fn generate(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    h: HeaderMap,
    b: Body,
) -> R<Response> {
    let c = conv(&app, &u.id, &id)?;
    let (key, old) = seen_before(&app, &u.id, &h, &b)?;
    if let Some(r) = old {
        return Ok((StatusCode::ACCEPTED, Json(r)).into_response());
    }
    let content = b.str("content").trim().to_string();
    let ids: Vec<String> = b.list("file_ids");
    if content.is_empty() && ids.is_empty() {
        return Err(bad("Write a message first."));
    }
    if content.len() > 200_000 {
        return Err(bad("The message is too long. Attach it as a file."));
    }
    if ids.len() > 5 {
        return Err(bad("At most 5 files in one message."));
    }
    let how = how(&app, &u.id, &b)?;
    let model = app.llm.pick(b.0["model"].as_str()).await?;
    check_sight(&content, &model)?;
    collection(&app, &u.id, &c["knowledge_id"], &model)?;
    // Before the question is stored, so that a refused one leaves the chat as it was.
    let upto = match b.0["replace_message_id"].as_str() {
        Some(r) => app.db.text(
            "SELECT COALESCE(parent_id,'') FROM messages WHERE id=?1 AND conversation_id=?2",
            (r, &id),
        )?,
        None => app.db.text(
            "SELECT COALESCE(leaf,'') FROM conversations WHERE id=?1",
            [&id],
        )?,
    };
    may_read(&app, &u.id, upto.as_deref(), &model)?;
    let mut files = vec![];
    for f in &ids {
        files.push(
            app.db
                .row(
                    "SELECT id,name,bytes FROM files WHERE id=?1 AND user_id=?2",
                    (f, &u.id),
                )?
                .ok_or_else(|| gone("file"))?,
        );
    }
    idle(&app, &id)?;
    memory::keep_told(&app, &u.id, &content)?;
    let intent = catalog::skill_of(&content).map(|k| k.id.clone());
    let (mid, rev, title) = app.db.tx(|t| {
        let leaf = expect(t, &id, &b)?;
        let parent = match b.0["replace_message_id"].as_str() {
            Some(r) => rows(
                t,
                "SELECT parent_id FROM messages WHERE id=?1 AND conversation_id=?2 AND role='user'",
                (r, &id),
            )?
            .pop()
            .ok_or_else(|| gone("message"))?["parent_id"]
                .as_str()
                .map(str::to_string),
            None => leaf.clone(),
        };
        let title = autotitle(
            t,
            &id,
            if content.is_empty() {
                files[0]["name"].as_str().unwrap_or("")
            } else {
                &content
            },
            leaf.is_none(),
        )?;
        let (mid, rev) = add(
            t,
            New {
                conv: &id,
                parent: parent.as_deref(),
                role: "user",
                content: &content,
                thinking: None,
                model: None,
                effort: None,
                status: "complete",
                intent: intent.as_deref(),
                tokens: None,
                ms: None,
                files: json!(files),
                sources: None,
            },
        )?;
        Ok((mid, rev, title))
    })?;
    let g = begin(&app, &u.id, &c, model, how, &mid)?;
    let mut reply = json!({ "id": g.id, "events_url": format!("/api/generations/{}/events", g.id), "route": { "intent": intent, "route_source": if intent.is_some() { "command" } else { "default" } }, "user_message_id": mid, "revision": rev });
    if let Some(t) = title {
        reply["title"] = json!(t);
    }
    remember(&app, &u.id, key, &b, &reply)?;
    Ok((StatusCode::ACCEPTED, Json(reply)).into_response())
}
pub async fn regenerate(
    State(app): State<S>,
    u: User,
    Path(mid): Path<String>,
    h: HeaderMap,
    b: Body,
) -> R<Response> {
    let m = owned(&app, &u.id, &mid)?;
    let id = s(&m["conversation_id"]);
    let c = conv(&app, &u.id, &id)?;
    let (key, old) = seen_before(&app, &u.id, &h, &b)?;
    if let Some(r) = old {
        return Ok((StatusCode::ACCEPTED, Json(r)).into_response());
    }
    let asked = if m["role"] == "assistant" {
        s(&m["parent_id"])
    } else {
        mid
    };
    let question = owned(&app, &u.id, &asked)?;
    let how = how(&app, &u.id, &b)?;
    let model = app.llm.pick(b.0["model"].as_str()).await?;
    check_sight(&s(&question["content"]), &model)?;
    collection(&app, &u.id, &c["knowledge_id"], &model)?;
    may_read(&app, &u.id, Some(&asked), &model)?;
    idle(&app, &id)?;
    let rev = app.db.tx(|t| {
        expect(t, &id, &b)?;
        move_leaf(t, &id, Some(&asked))
    })?;
    let g = begin(&app, &u.id, &c, model, how, &asked)?;
    let reply = json!({ "id": g.id, "events_url": format!("/api/generations/{}/events", g.id), "user_message_id": asked, "revision": rev });
    remember(&app, &u.id, key, &b, &reply)?;
    Ok((StatusCode::ACCEPTED, Json(reply)).into_response())
}
/// A temporary chat: the page sends all of it each time, and nothing of it is stored.
pub async fn temporary(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let list = b.0["messages"].as_array().cloned().unwrap_or_default();
    if list.is_empty() || list.last().is_none_or(|m| m["role"] != "user") {
        return Err(bad("The last message must be yours."));
    }
    if list.len() > 500 {
        return Err(bad("This chat is too long."));
    }
    if s(&list[list.len() - 1]["content"])
        .trim_start()
        .starts_with("/remember")
    {
        return Err(bad(
            "A temporary chat is not remembered. Use /remember in another chat.",
        ));
    }
    let how = how(&app, &u.id, &b)?;
    let model = app.llm.pick(b.0["model"].as_str()).await?;
    check_sight(&s(&list[list.len() - 1]["content"]), &model)?;
    let known = collection(&app, &u.id, &b.0["knowledge_id"], &model)?;
    let origin = handoff::of_answers(&app, &u.id, &list)?;
    origin.check_chat(&app, &u.id, &model.name)?;
    let mut asked = gather(&app, &u.id, None, &list, model, how)?;
    asked.knowledge = known;
    asked.origin = origin;
    // VS Code keeps its chats to itself, but they are not meant to be private from the same person.
    asked.recalls = b.0["memory"] == true;
    let g = app.gens.add(&u.id, "", "");
    tokio::spawn(write(app.clone(), g.clone(), asked, None));
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "id": g.id, "events_url": format!("/api/generations/{}/events", g.id) })),
    )
        .into_response())
}
fn begin(app: &S, user: &str, c: &Value, model: Installed, how: How, parent: &str) -> R<Arc<Gen>> {
    let id = s(&c["id"]);
    let list = thread(app, &id)?["messages"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let known = collection(app, user, &c["knowledge_id"], &model)?;
    // Again, because the chat or a lock can have changed since the request was checked.
    let origin = handoff::of_answers(app, user, &list)?;
    origin.check_chat(app, user, &model.name)?;
    let mut asked = gather(app, user, c["project_id"].as_str(), &list, model, how)?;
    asked.knowledge = known;
    asked.origin = origin;
    asked.conv = id.clone();
    asked.recalls = true;
    let g = app.gens.add(user, &id, parent);
    tokio::spawn(write(
        app.clone(),
        g.clone(),
        asked,
        Some((id, parent.to_string())),
    ));
    Ok(g)
}

/// Writes one answer. What was written is kept also when it is stopped or fails.
async fn write(app: S, g: Arc<Gen>, asked: Asked, save: Option<(String, String)>) {
    let started = Instant::now();
    let model = asked.model.name.clone();
    let user = asked.user.clone();
    let intent = asked.document.is_some().then_some(design::ID);
    let mut effort = asked.model.at(asked.effort);
    let mut learn_from = None;
    let result = tokio::select! {
        biased;
        _ = g.cancel.cancelled() => None,
        r = answer(&app, &g, asked) => Some(r),
    };
    let (_, snap) = g.snapshot();
    let (text, thinking) = (s(&snap["content"]), s(&snap["thinking"]));
    let (event, status, tokens, error) = match &result {
        None => ("cancelled", "interrupted", None, None),
        Some(Ok((n, _))) if !text.trim().is_empty() => ("done", "complete", Some(*n), None),
        Some(Ok(_)) => (
            "error",
            "failed",
            None,
            Some("The model gave no answer. Try again, or choose a lower effort.".to_string()),
        ),
        Some(Err(e)) => ("error", "failed", None, Some(e.msg.clone())),
    };
    if let Some(Ok((_, used))) = &result {
        effort = *used;
    }
    let ms = started.elapsed().as_millis() as i64;
    let mut data = json!({});
    if let Some((conv, parent)) = save
        && !text.trim().is_empty()
    {
        let saved = app.db.tx(|t| {
            // The chat or the question may have been deleted meanwhile, or the chat moved on.
            let leaf = rows(
                t,
                "SELECT leaf FROM conversations WHERE id=?1 AND EXISTS(SELECT 1 FROM messages WHERE id=?2)",
                [&conv, &parent],
            )?
            .pop()
            .ok_or_else(|| gone("question"))?;
            let n = New {
                conv: &conv,
                parent: Some(&parent),
                role: "assistant",
                content: text.trim_end(),
                thinking: Some(&thinking),
                model: Some(&model),
                effort: effort.map(Effort::name),
                status,
                intent,
                tokens,
                ms: Some(ms),
                files: json!([]),
                sources: snap.get("sources").filter(|x| x.is_object()).map(Value::to_string),
            };
            let (id, rev) = add(t, n)?;
            if leaf["leaf"] != parent.as_str() {
                move_leaf(t, &conv, leaf["leaf"].as_str())?;
            }
            Ok((id, rev))
        });
        match saved {
            Ok((id, rev)) => {
                learn_from = (status == "complete").then_some(parent);
                data["saved"] =
                    json!({ "message_id": id, "revision": rev, "total_ms": ms, "effort": effort })
            }
            Err(e) => tracing::warn!(event = "reply_not_saved", detail = %e.msg, "reply not saved"),
        }
    }
    if let Some(e) = error {
        tracing::warn!(event = "reply_failed", detail = %e, model, "reply failed");
        data["error"] = json!(e);
    } else {
        tracing::info!(event = "reply", model, ms, status, "reply");
    }
    g.emit(event, data);
    if let Some(m) = learn_from {
        memory::learn(&app, &user, &m, &model).await;
    }
    tokio::time::sleep(Duration::from_secs(600)).await;
    app.gens.0.lock().unwrap().remove(&g.id);
}
/// Small parts of an answer are sent together, about thirty times a second.
struct Sender<'a> {
    g: &'a Gen,
    think: bool,
    held: String,
    last: Instant,
}
impl<'a> Sender<'a> {
    fn new(g: &'a Gen) -> Self {
        Self {
            g,
            think: false,
            held: String::new(),
            last: Instant::now(),
        }
    }
    fn push(&mut self, think: bool, t: &str) {
        if think != self.think {
            self.flush();
            self.think = think;
        }
        self.held.push_str(t);
        if self.last.elapsed() > Duration::from_millis(33) {
            self.flush();
        }
    }
    fn flush(&mut self) {
        if !self.held.is_empty() {
            self.g.emit(
                if self.think { "thinking" } else { "token" },
                json!({ "delta": std::mem::take(&mut self.held) }),
            );
        }
        self.last = Instant::now();
    }
}
/// Lets a model read the pages of attached files that are pictures. Returns what is still unread, for the note below the answer.
async fn read_pictures(app: &S, g: &Arc<Gen>, a: &mut Asked) -> R<Vec<String>> {
    let mut left = vec![];
    let newest = a.turns.len().saturating_sub(1);
    for (turn, i, id) in a.stored.iter().rev() {
        let mut on = |v| g.emit("progress", v);
        let f = match reader::stored(app, &a.user, id, Some(&a.model), &mut on).await {
            Ok(f) => f,
            Err(e) if *turn == newest => return Err(e),
            Err(_) => continue, // an old file must not stop the answer to a new question
        };
        if !f.unread.is_empty() {
            let all = docs::Doc {
                text: f.text.clone(),
                unread: f.unread.clone(),
                ..Default::default()
            };
            if *turn == newest && all.only_text().is_err() {
                return Err(bad(reader::NO_EYES));
            }
            left.push(reader::unread_note(&f.name, &f.unread));
        }
        if let Some(file) = a.turns.get_mut(*turn).and_then(|t| t.files.get_mut(*i)) {
            file.1 = f.text;
        }
    }
    Ok(left)
}
/// How the files of one turn look, and the pictures of the question.
async fn looks(app: &S, g: &Arc<Gen>, a: &Asked, turn: usize) -> R<Vec<(String, String)>> {
    g.emit("progress", json!({ "stage": "looking" }));
    let mut out: Vec<(String, String)> = a
        .looks
        .iter()
        .filter(|l| l.0 == turn)
        .map(|l| (l.1.clone(), l.2.clone()))
        .collect();
    for (_, i, id) in a.stored.iter().filter(|f| f.0 == turn) {
        if let Some(l) = look::of_stored(app, &a.user, id, Some(&a.model)).await? {
            out.push((a.turns[turn].files[*i].0.clone(), l.markdown()));
        }
    }
    if turn + 1 == a.turns.len() && !a.images.is_empty() {
        let eyes = reader::eyes(app, Some(&a.model)).await;
        for (i, img) in a.images.iter().enumerate() {
            use base64::Engine;
            let Ok(data) = base64::engine::general_purpose::STANDARD.decode(&img.data) else {
                continue;
            };
            let l = look::of(app, data, eyes.as_ref()).await?;
            out.push((format!("picture {}", i + 1), l.markdown()));
        }
    }
    Ok(out)
}
/// The most text of a file that is written into a chat.
const MOST_SHOWN: usize = 120_000;
/// Writes out files as they are. No model is asked, so nothing is changed, left out or made up.
fn as_it_is(files: &[(String, String)], looks: &[(String, String)], want: reader::Plain) -> String {
    let mut out = String::new();
    let many = files.len() > 1;
    for (name, text) in files {
        if many {
            out.push_str(&format!("## {}\n\n", name.replace('\n', " ")));
        }
        if want.text {
            let text = reader::for_person(text);
            let end = text.floor_char_boundary(MOST_SHOWN / files.len());
            out.push_str(&text[..end]);
            if end < text.len() {
                out.push_str(&format!(
                    "\n\n*{} more characters of {name} are not shown here. The whole file is in Space.*",
                    text[end..].chars().count()
                ));
            }
            out.push_str("\n\n");
        }
        for (_, l) in looks.iter().filter(|l| want.look && l.0 == *name) {
            if want.text {
                out.push_str("---\n\n**Style**\n\n");
            }
            out.push_str(l);
            out.push_str("\n\n");
        }
    }
    out.trim_end().to_string()
}
/// Gives a file that is longer than the context to the model part by part, for example to translate all of it.
async fn by_parts(
    app: &S,
    g: &Arc<Gen>,
    a: &Asked,
    files: &[(String, String)],
    context: usize,
    out: &mut Sender<'_>,
) -> R<(i64, Option<Effort>)> {
    const MOST_PARTS: usize = 60;
    // A part and what is written about it both have to fit.
    let used = prompt::tokens(&a.system) + prompt::tokens(&a.words) + 250;
    let size = (context.saturating_sub(used) * 3 * 4 / 10).clamp(900, 24_000);
    let mut parts: Vec<(&str, String)> = files
        .iter()
        .flat_map(|(n, t)| {
            prompt::pieces(t, size)
                .into_iter()
                .map(move |p| (n.as_str(), p))
        })
        .collect();
    let left = parts.len().saturating_sub(MOST_PARTS);
    parts.truncate(MOST_PARTS);
    let (mut tokens, mut effort) = (0, None);
    for (i, (name, part)) in parts.iter().enumerate() {
        out.flush();
        g.emit(
            "progress",
            json!({ "stage": "writing", "label": name, "at": i + 1, "of": parts.len() }),
        );
        let _lane = if crate::llm::is_cloud(&a.model.name) {
            None
        } else {
            Some(app.llm.take_lane().await)
        };
        let ask = format!(
            "{}\n\nThis is part {} of {} of the file. Do it for all of this part, and write only the result, without an introduction or a remark.\n\n{}",
            a.words.trim(),
            i + 1,
            parts.len(),
            crate::guard::wrap_untrusted(name, part)
        );
        let req = Req {
            model: a.model.name.clone(),
            system: a.system.clone(),
            messages: vec![Msg::user(ask)],
            effort: a.effort,
            ..Default::default()
        };
        if i > 0 {
            out.push(false, "\n\n");
        }
        let r = app
            .llm
            .run(&req, &mut |d| match d {
                Delta::Think(t) => out.push(true, t),
                Delta::Text(t) => out.push(false, t),
            })
            .await?;
        if matches!(r.stop.as_str(), "length" | "max_tokens") {
            out.push(
                false,
                &format!(
                    "\n\n*The end of part {} is missing, because it became too long.*",
                    i + 1
                ),
            );
        }
        tokens += r.output_tokens;
        effort = r.effort;
    }
    if left > 0 {
        out.push(
            false,
            &format!(
                "\n\n*{left} more parts of the text were left out. Ask for them in a smaller file.*"
            ),
        );
    }
    out.flush();
    Ok((tokens, effort))
}
/// Whether the message asks to keep the look of a picture, video or link as a template of Carousel Studio.
/// A template of another kind, such as one for an email, and a carousel about some topic are for the model.
pub(crate) fn wants_save_template(words: &str, has_visual: bool) -> bool {
    static ACTION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^\s*(?:please\s+)?(?:(?:can|could|would)\s+you\s+(?:please\s+)?)?(?:(?:save|add|create|make|use|turn|extract|apply|put)\b|i(?:\s+want|\s+would\s+like|['’]d\s+like)\s)")
            .expect("action regex")
    });
    static KEEP: LazyLock<Regex> = LazyLock::new(|| {
        let template =
            r"(?:a|an|my|one)?\s*(?:(?:new|saved|editable|reusable|studio|slide)\s+)*template\b";
        let shown = r"(?:(?:this|that|the|my|these|those)\s+(?:\w+\s+)?(?:images?|pictures?|photos?|screenshots?|posts?|videos?|clips?|reels?|links?|pages?|slides?|websites?|style|theme|look|design)|this|it)\b";
        let look = r"\b(?:styles?|themes?|look|designs?|colou?rs?|palette|aesthetic|template)\b";
        Regex::new(&format!(
            r"(?i)\bcarousel(?:\s+studio)?\s+template\b|{look}[^.!?\n]*\bcarousel\s+studio\b|\bcarousel\s+studio\b[^.!?\n]*{look}|\b{shown}[^.!?\n]{{0,40}}\b(?:as|into)\s+{template}|\btemplate\s+(?:from|of|out\s+of|based\s+on|with|in|like)\s+{shown}"
        ))
        .expect("keep regex")
    });
    static OTHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:e-?mails?|letters?|resumes?|cv|contracts?|invoices?|forms?|prompts?|code|html|word|excel|spreadsheets?|messages?|reports?)\s+templates?\b")
            .expect("other regex")
    });
    has_visual && ACTION.is_match(words) && KEEP.is_match(words) && !OTHER.is_match(words)
}

/// Whether the message asks to change a template. Which one, or whether it means one of Carousel Studio at all, is seen afterwards.
pub(crate) fn wants_update_template(words: &str) -> bool {
    static TARGET: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\btemplate\b").expect("template regex"));
    static EDIT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^\s*(?:please\s+)?(?:update|change|edit|modify|tweak|adjust|refine|customize|customise|switch|set|rename)\b")
            .expect("edit regex")
    });
    TARGET.is_match(request(words)) && EDIT.is_match(words)
}
/// Whether it can only mean a template of Carousel Studio, though none was found by its name.
fn names_studio(words: &str) -> bool {
    static STUDIO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)\bcarousel\b|\b(?:my|the)\s+(?:saved|studio)\s+template\b|\bmy\s+template\b",
        )
        .expect("studio regex")
    });
    STUDIO.is_match(request(words))
}
/// The first line of a message. What follows is mostly a pasted text, and its words ask for nothing.
fn request(words: &str) -> &str {
    let line = words.trim().lines().next().unwrap_or("");
    &line[..line.floor_char_boundary(300)]
}

/// Extracts an optional template name such as `called "Warm Editorial"` or `named Sunset`.
pub(crate) fn extract_template_name(words: &str, fallback: &str) -> String {
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\b(?:called|named|as)\s+["“']([^"”'\n]{2,60})["”']"#)
            .expect("quoted name regex")
    });
    if let Some(c) = QUOTED.captures(words) {
        let n = c[1].trim();
        if !n.is_empty() {
            return n.to_string();
        }
    }
    crate::carousel::short_name(fallback, 60)
}

fn format_template_reply(tpl: &Value, updated: bool) -> String {
    let id = s(&tpl["id"]);
    let name = s(&tpl["name"])
        .replace(['\n', '\r'], " ")
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace('*', "\\*")
        .replace('_', "\\_")
        .replace('`', "\\`");
    let format = s(&tpl["format"]);
    let cfg = &tpl["config"];
    let bg = s(&cfg["bg"]);
    let ink = s(&cfg["ink"]);
    let accent = s(&cfg["accent"]);
    let paper = s(&cfg["paper"]);
    let frame = s(&cfg["frame"]);
    let heading = s(&cfg["headingFont"]);
    let heading_short = heading
        .split(',')
        .next()
        .unwrap_or(&heading)
        .trim_matches('"');
    let verb = if updated {
        "Updated and automatically saved"
    } else {
        "Created and saved"
    };
    format!(
        "{verb} the Carousel Studio template **{name}**.\n\n\
         - **Palette:** background `{bg}`, text `{ink}`, accent `{accent}`\n\
         - **Typography:** `{heading_short}`\n\
         - **Layout details:** format `{format}`, paper `{paper}`, frame `{frame}`\n\n\
         [Open in Carousel Studio](/app/create?template={id})\n\n\
         You can ask here or edit it directly in Carousel Studio for further updates—changes to **{name}** are saved automatically."
    )
}

async fn answer(app: &S, g: &Arc<Gen>, mut a: Asked) -> R<(i64, Option<Effort>)> {
    let cloud = crate::llm::is_cloud(&a.model.name);
    let local = !cloud;
    let sees = a.model.capabilities.iter().any(|c| c == "vision");
    let mut sources = Value::Null;
    a.origin.attach(&mut sources);
    if sources.is_object() {
        g.emit("sources", sources.clone());
    }

    // Extract keyframes from uploaded short videos so vision models (and template extraction) can inspect them.
    let mut visual_bytes: Vec<(String, Vec<u8>)> = vec![];
    for (i, img) in a.images.iter().enumerate() {
        use base64::Engine;
        if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(&img.data) {
            visual_bytes.push((format!("Image {}", i + 1), raw));
        }
    }
    let mut unread_videos = vec![];
    if !a.videos.is_empty() {
        g.emit("progress", json!({ "stage": "reading_video" }));
        for (vid, alt) in &a.videos {
            let label = if alt.is_empty() { "Video" } else { alt };
            if visual_bytes.len() >= 4 || (!sees && !wants_save_template(&a.words, true)) {
                unread_videos.push(label.to_owned());
                continue;
            }
            let Some((mime, raw)) = load_upload_bytes(app, &a.user, vid)? else {
                unread_videos.push(label.to_owned());
                continue;
            };
            let frames =
                crate::web_context::extract_video_frames(&app.cfg.ffmpeg, &raw, &mime).await;
            if frames.is_empty() {
                unread_videos.push(label.to_owned());
            }
            for frame in frames.into_iter().take(4 - visual_bytes.len()) {
                if sees {
                    use base64::Engine;
                    a.images.push(Image {
                        media_type: "image/jpeg".into(),
                        data: base64::engine::general_purpose::STANDARD.encode(&frame),
                    });
                }
                visual_bytes.push((label.to_owned(), frame));
            }
        }
    }

    // A file that came with the message is what "my template" means then.
    let bare = a.turns.last().is_none_or(|t| t.files.is_empty());
    // Fetch public web / social links (Instagram, X, Threads, Facebook, YouTube, web pages) mentioned in the message,
    // or run a public web search when web access is explicitly enabled.
    let urls = crate::web_context::extract_urls(&a.words);
    let mut web_context_blocks: Vec<String> = vec![];
    // What the answer goes without. The person and the model are both told.
    let mut without = Fit {
        unread_videos,
        ..Default::default()
    };
    if !urls.is_empty() {
        g.emit("progress", json!({ "stage": "fetching_web" }));
        let (items, unread) = crate::web_context::fetch_urls(app, &a.user, &urls).await;
        without.unread_links = unread
            .iter()
            .map(|(url, why)| {
                let short: String = url.chars().take(120).collect();
                let dots = if short.len() < url.len() { "…" } else { "" };
                format!("{short}{dots} ({})", why.trim_end_matches('.'))
            })
            .collect();
        if !unread.is_empty() {
            a.also(&format!(
                "{} of the links in the last message could not be opened, so you do not know what is there. Say that in one sentence, and never guess or invent the content.",
                unread.len()
            ));
        }
        for item in items {
            let label = if !item.title.is_empty() {
                item.title.clone()
            } else {
                format!("{} style", item.platform)
            };
            for (raw, mime) in &item.images {
                if visual_bytes.len() < 4 {
                    visual_bytes.push((label.clone(), raw.clone()));
                }
                if sees && a.images.len() < 4 {
                    use base64::Engine;
                    a.images.push(Image {
                        media_type: mime.clone(),
                        data: base64::engine::general_purpose::STANDARD.encode(raw),
                    });
                }
            }
            if item.cut {
                without.excerpts.push(prompt::Excerpt {
                    name: label.clone(),
                });
            }
            web_context_blocks.push(item.wrapped_context());
        }
    } else if a.web && !a.words.trim().is_empty() {
        g.emit("progress", json!({ "stage": "searching_web" }));
        let query = crate::web_context::search_query(&a.words);
        let results = crate::web_context::search_web(app, &a.user, &query).await;
        let wrapped = crate::web_context::wrap_search_results(&query, &results);
        if wrapped.is_empty() {
            without.search_empty = true;
            a.also("A search on the web was asked for, but it brought nothing. Say that in one sentence, and answer from what you know.");
        } else {
            web_context_blocks.push(wrapped);
        }
    }
    if !web_context_blocks.is_empty()
        && let Some(last_turn) = a.turns.last_mut()
    {
        last_turn
            .files
            .push(("Web context".into(), web_context_blocks.join("\n\n")));
    }

    // Reading takes the lane for each page, so it comes before the lane of the answer.
    without.unread_pages = read_pictures(app, g, &mut a).await?;
    let free = a.document.is_none() && a.knowledge.is_none();

    let can_save_template = free && !a.conv.is_empty();
    // Direct Carousel Studio template creation from an uploaded image, video frame, or social/web link.
    if can_save_template && wants_save_template(&a.words, !visual_bytes.is_empty()) {
        g.emit("progress", json!({ "stage": "looking" }));
        let eyes = reader::eyes(app, Some(&a.model)).await;
        let (fallback_name, bytes) = visual_bytes[0].clone();
        let look = look::of(app, bytes, eyes.as_ref()).await?;
        let name = extract_template_name(&a.words, &format!("Style of {fallback_name}"));
        let config = crate::carousel::look_to_reference(&name, &look);
        let format = crate::carousel::format_for_look(&look);
        let source = urls.first().cloned().unwrap_or(fallback_name);
        let saved = crate::carousel::add_template(app, &a.user, &name, &source, format, &config)?;
        let reply = format_template_reply(&saved, false);
        g.emit("context", json!(without));
        g.emit("token", json!({ "delta": reply }));
        return Ok((0, None));
    }

    // Direct Carousel Studio template iterative update & auto-save. Any other template is a matter for the model.
    let change = can_save_template && bare && wants_update_template(&a.words);
    let target = if change {
        crate::carousel::find_template_for_user(app, &a.user, request(&a.words))?
    } else {
        None
    };
    if change
        && target.is_none()
        && names_studio(&a.words)
        && !crate::carousel::user_templates(app, &a.user)?.is_empty()
    {
        g.emit("context", json!(without));
        g.emit("token", json!({ "delta": "Which saved Carousel Studio template should I update? Include its name in your next message." }));
        return Ok((0, None));
    }
    if let Some(target) = target {
        g.emit("progress", json!({ "stage": "looking" }));
        let tid = s(&target["id"]);
        let updated = crate::carousel::refine_template_with_model(
            app,
            &a.user,
            &tid,
            &a.words,
            Some(&a.model.name),
        )
        .await?;
        let reply = format_template_reply(&updated, true);
        g.emit("context", json!(without));
        g.emit("token", json!({ "delta": reply }));
        return Ok((0, None));
    }
    // The files that a question is about are the last ones, also when they came with an earlier message.
    let about = a.turns.iter().rposition(|t| !t.files.is_empty());
    let shown = a.turns.len().saturating_sub(1);
    if free && let Some(turn) = about.filter(|_| a.images.is_empty()) {
        let files = a.turns[turn].files.clone();
        let want = reader::plain(&a.words)
            .filter(|w| !w.text || files.iter().all(|f| reader::is_document(&f.0)));
        if let Some(want) = want {
            let looks = if want.look {
                looks(app, g, &a, turn).await?
            } else {
                vec![]
            };
            let text = as_it_is(&files, &looks, want);
            if !text.is_empty() {
                if !want.text {
                    without.unread_pages.clear();
                }
                g.emit("context", json!(without));
                g.emit("token", json!({ "delta": text }));
                return Ok((0, None));
            }
        }
    }
    if free && reader::about_look(&a.words) {
        let turn = if a.images.is_empty() {
            about
        } else {
            Some(shown)
        };
        if let Some(turn) = turn {
            let mut more: Vec<(String, String)> = looks(app, g, &a, turn)
                .await?
                .into_iter()
                .map(|(n, l)| (format!("Measured look of {n}"), l))
                .collect();
            more.append(&mut a.turns[turn].files);
            a.turns[turn].files = more;
        }
    }
    if a.document.is_some() {
        g.emit("document", json!({}));
    }
    if local && app.llm.lane_busy() {
        g.emit("progress", json!({ "stage": "queued" }));
    }
    let lane = if local {
        Some(app.llm.take_lane().await)
    } else {
        None
    };
    g.emit("progress", json!({ "stage": "loading" }));
    let context = app.llm.context_of(&a.model).await;
    let reserve = (context / 4).clamp(256, 8192) + a.images.len() * 1000;
    let budget = context.saturating_sub(reserve);
    if free
        && a.images.is_empty()
        && reader::whole(&a.words)
        && let Some(turn) = about
    {
        let files = a.turns[turn].files.clone();
        // What `prompt::fit` would leave of the budget for files.
        let used = prompt::tokens(&a.system) + prompt::tokens(&a.words);
        let room = budget.saturating_sub(used) * 2 / 3;
        if files.iter().map(|f| prompt::tokens(&f.1)).sum::<usize>() > room {
            drop(lane); // it is taken again for each part
            g.emit("context", json!(without));
            let mut out = Sender::new(g);
            return by_parts(app, g, &a, &files, context, &mut out).await;
        }
    }
    let mut ground = None;
    if let Some(c) = a.knowledge.take() {
        // Re-verify collection and folder cloud permissions right before retrieval in case they changed mid-turn.
        let c = knowledge::open_id(app, &a.user, &c.id, Some(&a.model.name))?;
        g.emit("progress", json!({ "stage": "searching" }));
        for t in a.turns.iter_mut().filter(|t| t.role == "assistant") {
            t.content = grounded::without_marks(&t.content);
        }
        let ask = grounded::Asked {
            user: &a.user,
            origin: &a.origin,
            collection: &c,
            model: &a.model,
            turns: &a.turns,
            question: &a.words,
            // A long document is written from what it asks for, so a gap does not stop it.
            attached: a.document.is_some()
                || !a.images.is_empty()
                || a.turns.last().is_some_and(|t| !t.files.is_empty()),
            room: budget * 3 / 2,
        };
        let (found, shown) = grounded::prepare(app, &ask).await?;
        sources = shown;
        a.origin.attach(&mut sources);
        g.emit("sources", sources.clone());
        match found {
            Found::Nothing(text) => {
                g.emit("context", json!(without));
                g.emit("token", json!({ "delta": text }));
                return Ok((0, None));
            }
            Found::Enough(x) => ground = Some(x),
        }
        // What was said in other chats is no document, so it stays out of an answer that comes from documents alone.
        a.recalls &= !c.strict;
    }
    let question = a.turns.last().map_or("", |t| t.content.as_str());
    let near = crate::meaning::near(
        app,
        &a.user,
        &prompt::to_compare(&a.turns, budget),
        question,
    )
    .await;
    // A temporary chat knows nothing of the others.
    let mut known = if !a.recalls {
        Recall::default()
    } else {
        let room = (budget / 5).min(4000);
        memory::recall(app, &a.user, &a.conv, &a.words, &a.model.name, room)
    };
    if !known.origin.is_empty() {
        a.origin.merge(&known.origin);
        a.origin.attach(&mut sources);
        g.emit("sources", sources.clone());
    }
    if let Some(x) = &ground {
        known.text.push_str(&x.text);
    }
    let report = |fit: &Fit| {
        let mut fit = fit.clone();
        fit.memories = known.facts;
        fit.past_chats = known.chats.clone();
        fit.unread_pages = without.unread_pages.clone();
        fit.unread_videos = without.unread_videos.clone();
        fit.unread_links = without.unread_links.clone();
        fit.search_empty = without.search_empty;
        fit.excerpts.extend(without.excerpts.iter().cloned());
        g.emit("context", json!(fit));
    };
    let mut out = Sender::new(g);
    if let (Some(parts), true) = (&a.document, local) {
        drop(lane); // it is taken again for each part
        report(&Fit::default()); // a part tells it again only when something did not fit
        let job = design::Job {
            model: &a.model.name,
            system: &a.system,
            turns: &a.turns,
            near: &near,
            extra: &known.text,
            parts,
            context,
        };
        let r = design::write(app, job, &mut |o| match o {
            Out::Text(t) => out.push(false, t),
            Out::At(at) => {
                out.flush();
                g.emit("progress", at);
            }
            Out::Fit(f) => report(f),
        })
        .await;
        out.flush();
        // The parts of a document have fixed lengths, so a local model writes them without a level.
        // Such a document is mostly a proposal, so it is not compared with the passages.
        return r.map(|n| (n, None));
    }
    let told = a.model.told(a.effort);
    let guidance: Vec<&str> = [
        a.guidance.as_deref(),
        ground.as_ref().map(|x| x.guidance.as_str()),
        Some(told),
    ]
    .into_iter()
    .flatten()
    .filter(|t| !t.is_empty())
    .collect();
    let guidance = Some(guidance.join("\n")).filter(|g| !g.is_empty());
    let (turns, fit): (Vec<Turn>, Fit) = prompt::fit(
        &a.system,
        &a.turns,
        guidance.as_deref(),
        &known.text,
        budget,
        &near,
    );
    report(&fit);
    let mut messages: Vec<Msg> = turns
        .into_iter()
        .map(|t| Msg {
            role: t.role,
            content: t.content,
            ..Default::default()
        })
        .collect();
    if let Some(last) = messages.last_mut() {
        last.images = a.images;
    }
    let req = Req {
        model: a.model.name.clone(),
        system: a.system,
        messages,
        think: a.think,
        effort: a.effort,
        ..Default::default()
    };
    let mut tidy = a.document.is_some().then(Tidy::whole);
    let mut origin = a.origin;
    origin.add_sources(&sources);
    origin.check_chat(app, &a.user, &a.model.name)?;
    let r = app
        .llm
        .run(&req, &mut |d| match (d, &mut tidy) {
            (Delta::Think(t), _) => out.push(true, t),
            (Delta::Text(t), None) => out.push(false, t),
            (Delta::Text(t), Some(tidy)) => out.push(false, &tidy.push(t)),
        })
        .await;
    let cut = r
        .as_ref()
        .is_ok_and(|r| matches!(r.stop.as_str(), "length" | "max_tokens"));
    if let Some(mut t) = tidy {
        out.push(false, &t.end(cut));
    }
    out.flush();
    let r = r?;
    if let Some(Ground { passages, .. }) = ground.filter(|x| !x.passages.is_empty()) {
        let files: Vec<&str> = a
            .turns
            .iter()
            .flat_map(|t| t.files.iter().map(|f| f.1.as_str()))
            .collect();
        let (result, used) = grounded::check(&r.text, &passages, &files);
        for p in sources["passages"].as_array_mut().into_iter().flatten() {
            p["used"] = json!(
                p["n"]
                    .as_u64()
                    .is_some_and(|n| used.contains(&(n as usize)))
            );
        }
        sources["check"] = result;
        g.emit("sources", sources);
    }
    Ok((r.output_tokens, r.effort))
}

// ---- following an answer ----
pub async fn events(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    h: HeaderMap,
) -> R<Response> {
    let g = app.gens.get(&id, &u.id)?;
    let after = h
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    let stream = async_stream::stream! {
        let mut rx = g.seen.subscribe();
        let mut at = match after {
            Some(n) if n <= g.live.lock().unwrap().events.len() => n,
            _ => {
                let (n, snap) = g.snapshot();
                // The end is sent as an event of its own, because the page waits for it.
                let n = if snap["status"] != "running" {
                    n.saturating_sub(1)
                } else {
                    n
                };
                yield Ok::<_, Infallible>(Event::default().id(n.to_string()).event("snapshot").data(snap.to_string()));
                n
            }
        };
        loop {
            rx.borrow_and_update();
            let next: Vec<(&'static str, String)> = g.live.lock().unwrap().events[at..].to_vec();
            for (name, data) in next {
                at += 1;
                yield Ok(Event::default().id(at.to_string()).event(name).data(data));
                if matches!(name, "done" | "cancelled" | "error") { return; }
            }
            if rx.changed().await.is_err() { return; }
        }
    };
    Ok((
        [("cache-control", "no-store"), ("x-accel-buffering", "no")],
        Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))),
    )
        .into_response())
}
pub async fn snapshot(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    Ok(Json(app.gens.get(&id, &u.id)?.snapshot().1))
}
pub async fn cancel(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    app.gens.get(&id, &u.id)?.cancel.cancel();
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles() {
        assert_eq!(title_from("  hello\n world "), "hello world");
        assert_eq!(
            title_from("![cat](/api/uploads/00000000-0000-0000-0000-000000000000)"),
            "New chat"
        );
        assert_eq!(title_from(&"word ".repeat(40)).chars().count(), 60);
    }
    #[test]
    fn a_path_has_its_siblings() {
        let m = |id: &str, p: Value, r: &str| json!({ "id": id, "parent_id": p, "role": r, "content": "", "files": [] });
        let all = vec![
            m("1", Value::Null, "user"),
            m("2", json!("1"), "assistant"),
            m("3", json!("1"), "assistant"),
            m("4", json!("3"), "user"),
        ];
        let p = path_of(all, "4");
        assert_eq!(
            p.iter().map(|m| s(&m["id"])).collect::<Vec<_>>(),
            ["1", "3", "4"]
        );
        assert_eq!(p[1]["siblings"], json!(["2", "3"]));
        assert!(p[0].get("siblings").is_none());
    }
    #[test]
    fn template_intents_and_names() {
        assert!(wants_save_template(
            "I want the uploaded image's theme in carousel studio and save it as a template",
            true
        ));
        assert!(!wants_save_template("Explain Rust lifetimes", true));
        assert!(!wants_save_template(
            "Save this as a carousel template",
            false
        ));
        assert!(wants_update_template(
            "Update my template to have a darker background and gold accent"
        ));
        assert!(!wants_update_template("What is a C++ template?"));
        assert!(!wants_update_template(
            "How do I rename my Carousel template?"
        ));
        assert!(!wants_save_template(
            "Explain how I could save this style as a Carousel template",
            true
        ));
        for yes in [
            "Save this as a template",
            "Can you turn this picture into a template?",
            "Create a template from this link: https://a.test/x",
            "Use this style in Carousel Studio",
            "Make a carousel template of it",
        ] {
            assert!(wants_save_template(yes, true), "{yes}");
        }
        for no in [
            "Create a carousel about autumn hikes",
            "Create a carousel from these photos",
            "Use this template to write a letter",
            "Make an email template from this screenshot",
            "Create a template for job applications",
        ] {
            assert!(!wants_save_template(no, true), "{no}");
        }
        // The words of a pasted text ask for nothing.
        assert!(!wants_update_template(
            "Edit this text:\nOur template is old"
        ));
        assert!(names_studio("Update my template") && names_studio("Edit the Carousel template"));
        assert!(!names_studio("Edit this email template"));
        assert_eq!(
            extract_template_name("Save it", &format!("Style of {}", "long title ".repeat(20)))
                .chars()
                .count(),
            60
        );
        assert_eq!(
            extract_template_name(
                r#"Save this as a template called "Warm Editorial""#,
                "Fallback"
            ),
            "Warm Editorial"
        );
        assert_eq!(
            extract_template_name("Save as a template", "Fallback"),
            "Fallback"
        );
    }
}
