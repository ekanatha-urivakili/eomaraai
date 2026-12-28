//! Collections of a person's own documents. A document is cut into pieces, and a search finds the pieces that fit a question
//! by their words and, when Ollama has a model for it, by their meaning.
//!
//! A collection leaves this computer only when its owner said so, and the same holds for each folder in it.
use crate::{
    access,
    app::S,
    auth::User,
    db::{new_id, now, rows},
    docs,
    err::{ApiError, R, bad, gone},
    guard,
    http::Body,
    keys::sha,
    llm::{is_cloud, s},
    meaning,
    memory::key_words,
    prompt, tools,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};
use text_splitter::{ChunkConfig, MarkdownSplitter, TextSplitter};

const PIECE: usize = 1000;
const OVERLAP: usize = 150;
const MOST_PIECES: i64 = 20_000;
const MOST_FILES: usize = 2000;
const MOST_COLLECTIONS: i64 = 50;
/// How many vectors are read at once, so that nobody else waits long for the database.
const PAGE: usize = 2000;

pub struct Collection {
    pub id: String,
    pub name: String,
    /// It answers only from what was found.
    pub strict: bool,
    pub cloud: bool,
}
#[derive(Clone, Debug)]
pub struct Passage {
    pub piece: i64,
    pub source: String,
    pub folder_id: Option<String>,
    pub name: String,
    pub place: String,
    pub heading: String,
    pub text: String,
    /// How near its meaning is to the question, from -1 to 1.
    pub near: Option<f32>,
}
impl Passage {
    /// The document and the place in it, such as `handbook.pdf, page 3`.
    pub fn label(&self) -> String {
        if self.place.is_empty() {
            self.name.clone()
        } else {
            format!("{}, {}", self.name, self.place)
        }
    }
}

// ---- reading that goes on ----
#[derive(Clone, Default)]
struct Job {
    stage: &'static str,
    done: usize,
    total: usize,
}
/// The collections that are being read, and what the last reading of each left out.
#[derive(Default)]
pub struct Reading {
    jobs: Mutex<HashMap<String, Job>>,
    left_out: Mutex<HashMap<String, Vec<Value>>>,
}
impl Reading {
    /// Whether this caller may read now. Only one at a time reads a collection.
    fn begin(&self, id: &str, stage: &'static str) -> bool {
        let mut j = self.jobs.lock().unwrap();
        if j.contains_key(id) {
            return false;
        }
        j.insert(
            id.into(),
            Job {
                stage,
                ..Default::default()
            },
        );
        true
    }
    fn at(&self, id: &str, stage: &'static str, done: usize, total: usize) {
        if let Some(j) = self.jobs.lock().unwrap().get_mut(id) {
            *j = Job { stage, done, total };
        }
    }
    fn end(&self, id: &str) {
        self.jobs.lock().unwrap().remove(id);
    }
    fn view(&self, id: &str) -> Value {
        self.jobs.lock().unwrap().get(id).map_or(
            Value::Null,
            |j| json!({ "stage": j.stage, "done": j.done, "total": j.total }),
        )
    }
    fn left(&self, id: &str) -> Vec<Value> {
        self.left_out
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .unwrap_or_default()
    }
}

// ---- cutting ----
#[derive(Debug, PartialEq)]
struct Piece {
    place: String,
    heading: String,
    text: String,
}
/// The place of each page mark or line in a text, and the headings above it.
struct Places {
    /// Where each page begins.
    pages: Vec<(usize, usize)>,
    lines: Vec<usize>,
    headings: Vec<(usize, String)>,
}
impl Places {
    fn of(text: &str, markdown: bool) -> Self {
        let mut p = Places {
            pages: vec![],
            lines: vec![],
            headings: vec![],
        };
        let mut path: Vec<(usize, String)> = vec![];
        let mut code = false;
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let t = line.trim();
            p.lines.push(at);
            if let Some(n) = page_mark(t) {
                p.pages.push((at, n));
            }
            if t.starts_with("```") || t.starts_with("~~~") {
                code = !code;
            }
            let level = t.bytes().take_while(|b| *b == b'#').count();
            if markdown && !code && (1..=6).contains(&level) && t[level..].starts_with(' ') {
                path.retain(|h| h.0 < level);
                path.push((level, t[level..].trim().trim_end_matches('#').trim().into()));
                let whole = path
                    .iter()
                    .map(|h| h.1.as_str())
                    .collect::<Vec<_>>()
                    .join(" > ");
                p.headings.push((at, guard::clip(&whole, 200)));
            }
            at += line.len();
        }
        p
    }
    fn place(&self, from: usize, to: usize) -> String {
        if !self.pages.is_empty() {
            let page = |at: usize| {
                let i = self.pages.partition_point(|p| p.0 <= at);
                self.pages[i.saturating_sub(1)].1
            };
            let (a, b) = (page(from), page(to));
            return if a == b {
                format!("page {a}")
            } else {
                format!("pages {a}–{b}")
            };
        }
        format!("line {}", self.lines.partition_point(|l| *l <= from).max(1))
    }
    fn heading(&self, from: usize) -> String {
        let i = self.headings.partition_point(|h| h.0 <= from);
        if i == 0 {
            String::new()
        } else {
            self.headings[i - 1].1.clone()
        }
    }
}
/// `[page 12]`, as `docs.rs` writes it.
fn page_mark(line: &str) -> Option<usize> {
    line.strip_prefix("[page ")?.strip_suffix(']')?.parse().ok()
}
/// Cuts a document at headings, paragraphs and sentences.
fn cut(name: &str, text: &str) -> Vec<Piece> {
    let low = name.to_lowercase();
    let markdown = low.ends_with(".md") || low.ends_with(".markdown") || low.ends_with(".mdx");
    // Markdown is cut at its headings, where an overlap would put the end of one section under the name of another.
    let Ok(config) = ChunkConfig::new(PIECE).with_overlap(if markdown { 0 } else { OVERLAP })
    else {
        return vec![];
    };
    let places = Places::of(text, markdown);
    let list: Vec<(usize, &str)> = if markdown {
        MarkdownSplitter::new(config).chunk_indices(text).collect()
    } else {
        TextSplitter::new(config).chunk_indices(text).collect()
    };
    list.into_iter()
        .filter_map(|(at, t)| {
            let clean = t
                .lines()
                .filter(|l| page_mark(l.trim()).is_none())
                .collect::<Vec<_>>()
                .join("\n");
            (clean.chars().filter(|c| c.is_alphanumeric()).count() > 2).then(|| Piece {
                place: places.place(at, at + t.len().saturating_sub(1)),
                heading: places.heading(at),
                text: clean.trim().to_string(),
            })
        })
        .collect()
}

// ---- storing ----
struct Doc {
    name: String,
    text: String,
    cut: bool,
    file: Option<String>,
    folder: Option<String>,
    path: Option<String>,
    hash: String,
}
/// Stores a document in place of an earlier version of it. Says so when the collection is full.
async fn store(app: &S, collection: &str, d: Doc) -> R<usize> {
    let (name, text) = (d.name.clone(), d.text.clone());
    let list = tokio::task::spawn_blocking(move || cut(&name, &text)).await?;
    if list.is_empty() {
        return Err(bad("There is no text in it."));
    }
    let chars = d.text.chars().count() as i64;
    app.db.tx(|t| {
        // The collection can be deleted while a long document is cut.
        if rows(t, "SELECT id FROM knowledge WHERE id=?1", [collection])?.is_empty() {
            return Err(gone("collection"));
        }
        match (&d.file, &d.folder) {
            (Some(f), _) => t.execute(
                "DELETE FROM knowledge_sources WHERE knowledge_id=?1 AND file_id=?2",
                (collection, f),
            )?,
            (_, Some(f)) => t.execute(
                "DELETE FROM knowledge_sources WHERE knowledge_id=?1 AND folder_id=?2 AND path=?3",
                (collection, f, &d.path),
            )?,
            _ => t.execute(
                "DELETE FROM knowledge_sources WHERE knowledge_id=?1 AND file_id IS NULL AND folder_id IS NULL AND name=?2",
                (collection, &d.name),
            )?,
        };
        let there: i64 = t.query_row("SELECT COUNT(*) FROM knowledge_pieces p JOIN knowledge_sources s ON s.id=p.source_id WHERE s.knowledge_id=?1", [collection], |r| r.get(0))?;
        if there + list.len() as i64 > MOST_PIECES {
            return Err(bad("The collection is full. Make another one for the rest."));
        }
        let id = new_id();
        t.execute("INSERT INTO knowledge_sources(id,knowledge_id,file_id,folder_id,path,name,hash,chars,cut,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            rusqlite::params![id, collection, d.file, d.folder, d.path, d.name, d.hash, chars, d.cut, now()])?;
        let mut q = t.prepare_cached("INSERT INTO knowledge_pieces(source_id,place,heading,text) VALUES(?1,?2,?3,?4)")?;
        for p in &list {
            q.execute((&id, &p.place, &p.heading, &p.text))?;
        }
        t.execute("UPDATE knowledge SET updated_at=?2 WHERE id=?1", (collection, now()))?;
        Ok(())
    })?;
    Ok(list.len())
}
struct ReadingGuard {
    app: S,
    id: String,
}
impl Drop for ReadingGuard {
    fn drop(&mut self) {
        self.app.reading.end(&self.id);
    }
}
/// Makes the vectors that are missing, one after the other, while the search by words works already.
fn learn_meaning(app: &S, collection: &str) {
    let (app, id) = (app.clone(), collection.to_string());
    if !app.reading.begin(&id, "meaning") {
        return;
    }
    tokio::spawn(async move {
        let _guard = ReadingGuard {
            app: app.clone(),
            id: id.clone(),
        };
        if let Err(e) = vectors(&app, &id).await {
            tracing::warn!(event = "embedding_failed", detail = %e.msg, "search by words only");
        }
    });
}
async fn vectors(app: &S, collection: &str) -> R<()> {
    let Some(model) = app.llm.embedder().await else {
        return Ok(());
    };
    let total = app.db.int("SELECT COUNT(*) FROM knowledge_pieces p JOIN knowledge_sources s ON s.id=p.source_id WHERE s.knowledge_id=?1 AND p.embedder IS NOT ?2", (collection, &model))? as usize;
    let mut done = 0;
    while !app.stopping.load(std::sync::atomic::Ordering::Relaxed) {
        let part: Vec<(i64, String)> = {
            let db = app.db.lock();
            let mut q = db.prepare_cached("SELECT p.id, s.name||' > '||p.heading||char(10)||p.text FROM knowledge_pieces p JOIN knowledge_sources s ON s.id=p.source_id WHERE s.knowledge_id=?1 AND p.embedder IS NOT ?2 ORDER BY p.id LIMIT 32")?;
            q.query_map((collection, &model), |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        if part.is_empty() {
            break;
        }
        let texts: Vec<String> = part
            .iter()
            .map(|p| meaning::framed(&model, &p.1, false))
            .collect();
        let made = app.llm.embed(&model, &texts).await?;
        app.db.tx(|t| {
            for ((id, _), v) in part.iter().zip(made) {
                let bytes: Vec<u8> = meaning::unit(v)
                    .iter()
                    .flat_map(|x| x.to_le_bytes())
                    .collect();
                t.execute(
                    "UPDATE knowledge_pieces SET vector=?2, embedder=?3 WHERE id=?1",
                    (id, bytes, &model),
                )?;
            }
            Ok(())
        })?;
        done += part.len();
        app.reading.at(collection, "meaning", done, total.max(done));
    }
    Ok(())
}

const DOCUMENTS: &[&str] = &["pdf", "docx", "pptx", "xlsx"];
fn kind_of(path: &std::path::Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}
/// Reads a folder again: new and changed files are stored, files that are gone are taken out, the rest stays as it is.
async fn read_folder(app: &S, user: &str, collection: &str, folder: &str) -> R<Vec<Value>> {
    let f = tools::folder(app, user, folder)?;
    let root = f.root.clone();
    let mut list: Vec<std::path::PathBuf> = tokio::task::spawn_blocking(move || {
        tools::walk(&root, &root).take(MOST_FILES + 1).collect()
    })
    .await?;
    list.sort();
    let mut left_out = vec![];
    if list.len() > MOST_FILES {
        list.truncate(MOST_FILES);
        left_out.push(json!({ "name": f.root.file_name().unwrap_or_default().to_string_lossy(), "why": format!("The folder has more than {MOST_FILES} files. The rest was not read.") }));
    }
    let known: HashMap<String, String> = app
        .db
        .rows(
            "SELECT path,hash FROM knowledge_sources WHERE knowledge_id=?1 AND folder_id=?2",
            (collection, &f.id),
        )?
        .iter()
        .map(|r| (s(&r["path"]), s(&r["hash"])))
        .collect();
    let mut seen = HashSet::new();
    let total = list.len();
    for (i, p) in list.into_iter().enumerate() {
        app.reading.at(collection, "reading", i, total);
        // The time of the folder can end, and the engine can stop, while this goes on.
        tools::folder(app, user, folder)?;
        if app.stopping.load(std::sync::atomic::Ordering::Relaxed) {
            // What was not reached is not gone.
            return Ok(left_out);
        }
        let rel = tools::show(&f.root, &p);
        let document = DOCUMENTS.contains(&kind_of(&p).as_str());
        let most = if document {
            docs::MAX_FILE as u64
        } else {
            1_000_000
        };
        let root = f.root.clone();
        let rel_for_read = rel.clone();
        let read = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, &'static str> {
            let safe =
                tools::resolve(&root, &rel_for_read).map_err(|_| "The file cannot be read.")?;
            let size = std::fs::metadata(&safe).map_or(0, |m| m.len());
            if size > most {
                return Err("The file is too large.");
            }
            std::fs::read(&safe).map_err(|_| "The file cannot be read.")
        })
        .await;
        let data = match read {
            Ok(Ok(data)) => data,
            Ok(Err(why)) => {
                left_out.push(json!({ "name": rel, "why": why }));
                continue;
            }
            Err(_) => {
                left_out.push(json!({ "name": rel, "why": "The file cannot be read." }));
                continue;
            }
        };
        // Pictures, programs and the like are no documents, so they are not worth a word.
        if data.is_empty()
            || (!document && (data.contains(&0) || std::str::from_utf8(&data).is_err()))
        {
            continue;
        }
        let hash = sha(&data);
        seen.insert(rel.clone());
        if known.get(&rel) == Some(&hash) {
            continue;
        }
        let kept = match docs::read(&rel, data).await {
            Ok(read) if read.only_text().is_err() => Err(bad(
                "Its pages are pictures without text. Add the file itself, and a model that sees reads them.",
            )),
            Ok(read) => {
                let text = read.only_text()?;
                if !read.unread.is_empty() {
                    left_out.push(json!({ "name": rel, "why": format!("{} of its pages are pictures and were not read.", read.unread.len()) }));
                }
                let d = Doc {
                    name: rel.clone(),
                    text,
                    cut: read.cut || !read.unread.is_empty(),
                    file: None,
                    folder: Some(f.id.clone()),
                    path: Some(rel.clone()),
                    hash,
                };
                store(app, collection, d).await.map(|_| ())
            }
            Err(e) => Err(e),
        };
        if let Err(e) = kept {
            if e.status == StatusCode::NOT_FOUND {
                return Err(e);
            }
            // The text from before is not what the file says now, so no answer may come from it.
            seen.remove(&rel);
            left_out.push(json!({ "name": rel, "why": e.msg }));
        }
    }
    for old in known.keys().filter(|k| !seen.contains(*k)) {
        app.db.exec(
            "DELETE FROM knowledge_sources WHERE knowledge_id=?1 AND folder_id=?2 AND path=?3",
            (collection, &f.id, old),
        )?;
    }
    Ok(left_out)
}
/// Reads folders in the background. The page asks how far it is.
fn read_folders(app: &S, user: &str, collection: &str, folders: Vec<String>) -> R<()> {
    if !app.reading.begin(collection, "reading") {
        return Err(busy());
    }
    let (app, user, id) = (app.clone(), user.to_string(), collection.to_string());
    tokio::spawn(async move {
        let mut deleted = false;
        let mut out = vec![];
        {
            let _guard = ReadingGuard {
                app: app.clone(),
                id: id.clone(),
            };
            for f in folders {
                match read_folder(&app, &user, &id, &f).await {
                    Ok(l) => out.extend(l),
                    // A folder that was taken away is not found either, and then the others are still read.
                    Err(e)
                        if e.status == StatusCode::NOT_FOUND
                            && app
                                .db
                                .int("SELECT COUNT(*) FROM knowledge WHERE id=?1", [&id])
                                .is_ok_and(|n| n == 0) =>
                    {
                        deleted = true;
                        break;
                    }
                    Err(e) => out.push(json!({ "name": "", "why": e.msg })),
                }
            }
            if !deleted {
                app.reading.left_out.lock().unwrap().insert(id.clone(), out);
            }
        }
        if !deleted {
            learn_meaning(&app, &id);
        }
    });
    Ok(())
}
fn busy() -> ApiError {
    ApiError::new(
        409,
        "The collection is being read. Wait until that is done.",
    )
    .code("busy")
}

// ---- searching ----
/// The collection of this person, and whether this model may see it.
pub fn open(app: &S, user: &str, id_or_name: &str, model: Option<&str>) -> R<Collection> {
    open_collection(app, user, id_or_name, true, model)
}
/// Stored identifiers refer to the original collection even when another collection uses the ID as its name.
pub(crate) fn open_id(app: &S, user: &str, id: &str, model: Option<&str>) -> R<Collection> {
    open_collection(app, user, id, false, model)
}
fn open_collection(
    app: &S,
    user: &str,
    id_or_name: &str,
    allow_name: bool,
    model: Option<&str>,
) -> R<Collection> {
    let r = app.db.row("SELECT id,name,strict AS \"strict!b\",cloud_allowed AS \"cloud!b\" FROM knowledge WHERE user_id=?1 AND (id=?2 OR (?3 AND name=?2)) ORDER BY id=?2 DESC", (user, id_or_name, allow_name))?.ok_or_else(|| gone("collection"))?;
    let c = Collection {
        id: s(&r["id"]),
        name: s(&r["name"]),
        strict: r["strict"] == true,
        cloud: r["cloud"] == true,
    };
    if model.is_some_and(is_cloud) {
        let locked = |what: String| {
            ApiError::new(403, format!("{what} is kept on this computer. Allow cloud models for it, or choose a local model.")).code("cloud_locked")
        };
        if !c.cloud {
            return Err(locked(format!("The collection “{}”", c.name)));
        }
        if let Some(f) = app.db.text(
            "SELECT f.name FROM folders f WHERE NOT f.cloud_allowed AND (EXISTS(SELECT 1 FROM knowledge_sources s WHERE s.knowledge_id=?1 AND s.folder_id=f.id) OR EXISTS(SELECT 1 FROM knowledge_folders kf WHERE kf.knowledge_id=?1 AND kf.folder_id=f.id)) LIMIT 1",
            [&c.id],
        )? {
            return Err(locked(format!("The folder “{f}” in this collection")));
        }
    }
    Ok(c)
}
/// Pieces of folders whose time is over are not found, from the moment it ends.
const OPEN: &str = "s.knowledge_id=?1 AND (s.folder_id IS NULL OR EXISTS(SELECT 1 FROM folders f WHERE f.id=s.folder_id AND (f.expires_at IS NULL OR f.expires_at>?2)))";

fn by_words(app: &S, id: &str, question: &str) -> R<Vec<i64>> {
    let mut words: Vec<String> = key_words(question).take(24).collect();
    if words.is_empty() {
        words = prompt::words(question).into_iter().take(24).collect();
    }
    if words.is_empty() {
        return Ok(vec![]);
    }
    // Only letters and digits are left of the words, so they cannot be commands of the search.
    let ask = words
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(" OR ");
    let db = app.db.lock();
    let mut q = db.prepare_cached(&format!("SELECT p.id FROM knowledge_fts JOIN knowledge_pieces p ON p.id=knowledge_fts.rowid JOIN knowledge_sources s ON s.id=p.source_id WHERE knowledge_fts MATCH ?3 AND {OPEN} ORDER BY bm25(knowledge_fts, 2.0, 1.0) LIMIT 50"))?;
    Ok(q.query_map((id, now(), ask), |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}
async fn by_meaning(app: &S, id: &str, question: &str) -> R<Vec<(i64, f32)>> {
    let Some(model) = app.llm.embedder().await else {
        return Ok(vec![]);
    };
    let asked = app
        .llm
        .embed(&model, &[meaning::framed(&model, question, true)])
        .await?
        .pop()
        .map(meaning::unit)
        .unwrap_or_default();
    let mut best: Vec<(i64, f32)> = vec![];
    let mut last = 0i64;
    loop {
        let part: Vec<(i64, Vec<u8>)> = {
            let db = app.db.lock();
            let mut q = db.prepare_cached(&format!("SELECT p.id,p.vector FROM knowledge_pieces p JOIN knowledge_sources s ON s.id=p.source_id WHERE {OPEN} AND p.embedder=?3 AND p.id>?4 ORDER BY p.id LIMIT {PAGE}"))?;
            q.query_map((id, now(), &model, last), |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        let Some(end) = part.last().map(|p| p.0) else {
            break;
        };
        last = end;
        best.extend(part.iter().map(|(id, b)| {
            let v: Vec<f32> = b
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect();
            (*id, meaning::dot(&asked, &v))
        }));
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        best.truncate(50);
        tokio::task::yield_now().await;
    }
    Ok(best)
}
/// Whether two texts say nearly the same: most of their words are shared.
fn alike(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    let both = a.intersection(b).count() as f64;
    both / (a.len() + b.len()).saturating_sub(both as usize).max(1) as f64 > 0.8
}
/// The best passages for a question, at most `most`, without near copies.
pub async fn search(app: &S, c: &Collection, question: &str, most: usize) -> R<Vec<Passage>> {
    let words = by_words(app, &c.id, question)?;
    let near = match by_meaning(app, &c.id, question).await {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!(event = "embedding_failed", detail = %e.msg, "search by words only");
            vec![]
        }
    };
    let mut score: HashMap<i64, f64> = HashMap::new();
    for order in [&words, &near.iter().map(|n| n.0).collect::<Vec<_>>()] {
        for (place, id) in order.iter().enumerate() {
            *score.entry(*id).or_default() += 1.0 / (60.0 + place as f64);
        }
    }
    let mut order: Vec<(i64, f64)> = score.into_iter().collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let near: HashMap<i64, f32> = near.into_iter().collect();
    let (mut out, mut kept): (Vec<Passage>, Vec<HashSet<String>>) = (vec![], vec![]);
    for (id, _) in order {
        if out.len() == most {
            break;
        }
        let Some(r) = app.db.row("SELECT p.place,p.heading,p.text,s.id AS source,s.name,s.folder_id FROM knowledge_pieces p JOIN knowledge_sources s ON s.id=p.source_id WHERE p.id=?1 AND s.knowledge_id=?2", (id, &c.id))? else {
            continue;
        };
        let text = s(&r["text"]);
        let set: HashSet<String> = prompt::words(&text).into_iter().collect();
        if kept.iter().any(|k| alike(k, &set)) {
            continue;
        }
        kept.push(set);
        out.push(Passage {
            piece: id,
            source: s(&r["source"]),
            folder_id: r["folder_id"].as_str().map(str::to_string),
            name: s(&r["name"]),
            place: s(&r["place"]),
            heading: s(&r["heading"]),
            text,
            near: near.get(&id).copied(),
        });
    }
    Ok(out)
}
/// The passages as text for an agent. Its result is wrapped as untrusted by the caller.
/// The text, and the folders that its passages come from.
pub async fn for_agent(
    app: &S,
    c: &Collection,
    question: &str,
    cloud: bool,
) -> R<(String, Vec<String>)> {
    if question.trim().is_empty() {
        return Err(bad("Write what to look for."));
    }
    let l = search(app, c, question, 6).await?;
    if l.is_empty() {
        return Ok((format!("Nothing about this is in “{}”.", c.name), vec![]));
    }
    let t = l
        .iter()
        .map(|p| format!("--- {}\n{}", p.label(), p.text))
        .collect::<Vec<_>>()
        .join("\n\n");
    let folders = folders_of(&l);
    Ok((if cloud { guard::redact(&t).0 } else { t }, folders))
}
/// The folders that passages come from. A folder keeps its lock after it was taken out of the collection.
pub fn folders_of(list: &[Passage]) -> Vec<String> {
    let mut seen = HashSet::new();
    list.iter()
        .filter_map(|p| p.folder_id.as_ref())
        .filter(|id| seen.insert(*id))
        .cloned()
        .collect()
}
/// The number of characters of the documents that the passages come from.
pub fn whole(app: &S, list: &[Passage]) -> R<i64> {
    let mut seen = HashSet::new();
    let mut sum = 0;
    for p in list.iter().filter(|p| seen.insert(&p.source)) {
        sum += app.db.int(
            "SELECT chars FROM knowledge_sources WHERE id=?1",
            [&p.source],
        )?;
    }
    Ok(sum)
}

// ---- the API ----
const LIST: &str = "SELECT k.id,k.name,k.strict AS \"strict!b\",k.cloud_allowed AS \"cloud_allowed!b\",k.created_at,k.updated_at,
  (SELECT COUNT(*) FROM knowledge_sources s WHERE s.knowledge_id=k.id) AS documents,
  (SELECT COUNT(*) FROM knowledge_pieces p JOIN knowledge_sources s ON s.id=p.source_id WHERE s.knowledge_id=k.id) AS pieces,
  (SELECT COUNT(*) FROM knowledge_pieces p JOIN knowledge_sources s ON s.id=p.source_id WHERE s.knowledge_id=k.id AND p.embedder IS NOT NULL) AS with_meaning
  FROM knowledge k";
fn view(app: &S, user: &str, id: &str) -> R<Value> {
    let mut k = app
        .db
        .row(
            &format!("{LIST} WHERE k.id=?1 AND k.user_id=?2"),
            (id, user),
        )?
        .ok_or_else(|| gone("collection"))?;
    k["sources"] = json!(app.db.rows("SELECT id,name,chars,cut AS \"cut!b\",file_id AS \"file_id!o\",created_at,(SELECT COUNT(*) FROM knowledge_pieces p WHERE p.source_id=s.id) AS pieces FROM knowledge_sources s WHERE knowledge_id=?1 AND folder_id IS NULL ORDER BY name COLLATE NOCASE", [id])?);
    let mut folders = app.db.rows("SELECT f.id,f.name,f.path,f.expires_at,f.cloud_allowed AS \"cloud_allowed!b\",COUNT(s.id) AS documents,COALESCE(SUM(s.chars),0) AS chars FROM knowledge_folders l JOIN folders f ON f.id=l.folder_id LEFT JOIN knowledge_sources s ON s.knowledge_id=l.knowledge_id AND s.folder_id=l.folder_id WHERE l.knowledge_id=?1 GROUP BY f.id ORDER BY f.name", [id])?;
    for f in &mut folders {
        f["over"] = json!(access::over(&f["expires_at"]));
    }
    k["folders"] = json!(folders);
    k["job"] = app.reading.view(id);
    k["left_out"] = json!(app.reading.left(id));
    Ok(k)
}
pub async fn list(State(app): State<S>, u: User) -> R<Json<Value>> {
    let mut l = app.db.rows(
        &format!("{LIST} WHERE k.user_id=?1 ORDER BY k.name"),
        [&u.id],
    )?;
    for k in &mut l {
        k["job"] = app.reading.view(&s(&k["id"]));
    }
    Ok(Json(
        json!({ "knowledge": l, "embedder": app.llm.embedder().await }),
    ))
}
pub async fn get(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let id = open(&app, &u.id, &id, None)?.id;
    Ok(Json(json!({ "knowledge": view(&app, &u.id, &id)? })))
}
fn named(app: &S, user: &str, b: &Body, but: &str) -> R<String> {
    let name = b.str("name").trim().to_string();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(bad("The name must have 1 to 80 characters."));
    }
    if app.db.int(
        "SELECT COUNT(*) FROM knowledge WHERE user_id=?1 AND name=?2 AND id<>?3",
        (user, &name, but),
    )? > 0
    {
        return Err(ApiError::new(
            409,
            "There is a collection with this name already.",
        ));
    }
    Ok(name)
}
pub async fn create(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let name = named(&app, &u.id, &b, "")?;
    if app
        .db
        .int("SELECT COUNT(*) FROM knowledge WHERE user_id=?1", [&u.id])?
        >= MOST_COLLECTIONS
    {
        return Err(bad(format!("At most {MOST_COLLECTIONS} collections.")));
    }
    let id = new_id();
    app.db.exec("INSERT INTO knowledge(id,user_id,name,strict,cloud_allowed,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?6)",
        (&id, &u.id, &name, b.0["strict"] != false, b.0["cloud_allowed"] == true, now()))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "knowledge": view(&app, &u.id, &id)? })),
    )
        .into_response())
}
pub async fn change(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let id = open(&app, &u.id, &id, None)?.id;
    if b.has("name") {
        let name = named(&app, &u.id, &b, &id)?;
        app.db.exec(
            "UPDATE knowledge SET name=?2, updated_at=?3 WHERE id=?1",
            (&id, name, now()),
        )?;
    }
    if let Some(x) = b.0["strict"].as_bool() {
        app.db
            .exec("UPDATE knowledge SET strict=?2 WHERE id=?1", (&id, x))?;
    }
    if let Some(x) = b.0["cloud_allowed"].as_bool() {
        app.db.exec(
            "UPDATE knowledge SET cloud_allowed=?2 WHERE id=?1",
            (&id, x),
        )?;
        app.audit(
            &u.id,
            "knowledge.cloud",
            None,
            Some(if x { "allowed" } else { "refused" }),
            None,
        );
    }
    Ok(Json(json!({ "knowledge": view(&app, &u.id, &id)? })))
}
pub async fn remove(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let id = open(&app, &u.id, &id, None)?.id;
    app.db.exec("DELETE FROM knowledge WHERE id=?1", [&id])?;
    app.reading.left_out.lock().unwrap().remove(&id);
    Ok(Json(json!({ "ok": true })))
}
/// Adds a file of Space, a text, or a folder that agents may read.
pub async fn add(State(app): State<S>, u: User, Path(id): Path<String>, b: Body) -> R<Response> {
    let id = open(&app, &u.id, &id, None)?.id;
    if b.has("folder_id") {
        let f = tools::folder(&app, &u.id, &b.str("folder_id"))?;
        app.db.exec(
            "INSERT OR IGNORE INTO knowledge_folders(knowledge_id,folder_id) VALUES(?1,?2)",
            (&id, &f.id),
        )?;
        read_folders(&app, &u.id, &id, vec![f.id.clone()])?;
        return Ok((
            StatusCode::ACCEPTED,
            Json(json!({ "knowledge": view(&app, &u.id, &id)? })),
        )
            .into_response());
    }
    let d = if b.has("file_id") {
        let file = b.str("file_id");
        let f = crate::reader::stored(&app, &u.id, &file, None, &mut |_| {}).await?;
        let read = docs::Doc {
            text: f.text,
            unread: f.unread,
            ..Default::default()
        };
        let text = read.only_text()?;
        Doc {
            name: f.name,
            hash: sha(&text),
            cut: text.len() + 4 > docs::MAX_TEXT,
            text,
            file: Some(file),
            folder: None,
            path: None,
        }
    } else {
        let (name, text) = (b.str("name").trim().to_string(), b.str("text"));
        if name.is_empty() || name.chars().count() > 200 {
            return Err(bad("The text needs a name of 1 to 200 characters."));
        }
        if text.trim().is_empty() || text.len() > docs::MAX_TEXT {
            return Err(bad("The text is empty or longer than 2 MB."));
        }
        Doc {
            name,
            hash: sha(&text),
            text,
            cut: false,
            file: None,
            folder: None,
            path: None,
        }
    };
    store(&app, &id, d).await?;
    learn_meaning(&app, &id);
    Ok((
        StatusCode::CREATED,
        Json(json!({ "knowledge": view(&app, &u.id, &id)? })),
    )
        .into_response())
}
/// Takes out one document, or with the id of a folder all of its documents.
pub async fn take_out(
    State(app): State<S>,
    u: User,
    Path((id, source)): Path<(String, String)>,
) -> R<Json<Value>> {
    let id = open(&app, &u.id, &id, None)?.id;
    if app.reading.view(&id)["stage"] == "reading" {
        return Err(busy());
    }
    let gone_now = app.db.exec(
        "DELETE FROM knowledge_sources WHERE knowledge_id=?1 AND (id=?2 OR folder_id=?2)",
        (&id, &source),
    )? + app.db.exec(
        "DELETE FROM knowledge_folders WHERE knowledge_id=?1 AND folder_id=?2",
        (&id, &source),
    )?;
    if gone_now == 0 {
        return Err(gone("document"));
    }
    Ok(Json(json!({ "knowledge": view(&app, &u.id, &id)? })))
}
/// Reads the folders of a collection again.
pub async fn update(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Response> {
    let id = open(&app, &u.id, &id, None)?.id;
    let folders: Vec<String> = app
        .db
        .rows(
            "SELECT folder_id FROM knowledge_folders WHERE knowledge_id=?1",
            [&id],
        )?
        .iter()
        .map(|r| s(&r["folder_id"]))
        .collect();
    if folders.is_empty() {
        learn_meaning(&app, &id);
    } else {
        read_folders(&app, &u.id, &id, folders)?;
    }
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "knowledge": view(&app, &u.id, &id)? })),
    )
        .into_response())
}
pub async fn find(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let c = open(&app, &u.id, &id, None)?;
    let q = b.str("query").trim().to_string();
    if q.is_empty() || q.chars().count() > 2000 {
        return Err(bad("The question must have 1 to 2000 characters."));
    }
    let most = b.0["limit"].as_u64().unwrap_or(8).clamp(1, 20) as usize;
    let l = search(&app, &c, &q, most).await?;
    Ok(Json(
        json!({ "knowledge": { "id": c.id, "name": c.name }, "passages": l.iter().enumerate().map(|(i, p)| json!({ "n": i + 1, "source_id": p.source, "name": p.name, "place": p.place, "heading": p.heading, "text": p.text, "orders": guard::orders(&p.text) })).collect::<Vec<_>>() }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_document_is_cut_where_it_makes_sense() {
        let filler = "The team meets on Monday and writes down what was decided. ".repeat(30);
        let text = format!(
            "# Handbook\n\n## Travel\n\nTrains are paid in second class.\n\n{filler}\n\n## Refunds\n\nMoney comes back within 14 days.\n"
        );
        let l = cut("handbook.md", &text);
        assert!(l.len() > 2, "{}", l.len());
        assert!(l.iter().all(|p| p.text.chars().count() <= PIECE));
        let last = l.last().unwrap();
        assert!(last.text.contains("14 days"));
        // A piece can hold the end of one section and the next one. Its own headings are in its text.
        assert!(last.heading.starts_with("Handbook > ") && last.text.contains("## Refunds"));
        assert_eq!(l[0].place, "line 1");
    }
    #[test]
    fn a_piece_of_a_pdf_knows_its_page() {
        let page = "Words about nothing in particular. ".repeat(40);
        let text = format!("[page 1]\n{page}\n\n[page 2]\n{page}\n\n[page 3]\nThe end.\n");
        let l = cut("a.pdf", &text);
        assert_eq!(l[0].place, "page 1");
        assert!(l.last().unwrap().place.contains('3'));
        assert!(l.iter().all(|p| !p.text.contains("[page")));
    }
    #[test]
    fn a_hash_in_code_is_no_heading() {
        let l = cut(
            "a.md",
            "# Top\n\n```sh\n# a comment\nls\n```\n\nText below.",
        );
        assert_eq!(l.last().unwrap().heading, "Top");
    }
    #[test]
    fn near_copies_are_found() {
        let set = |t: &str| prompt::words(t).into_iter().collect::<HashSet<_>>();
        let a = set("the price of the ticket is ten pounds in the north");
        assert!(alike(&a, &a));
        assert!(!alike(&a, &set("dogs may ride for free on sundays")));
    }
}
