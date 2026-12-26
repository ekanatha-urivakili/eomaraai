//! Carousel Studio: AI slide drafting, public trend sources, saved carousel projects, and per-user brand kits.
//! The UI renders and paginates slides on canvas. Only structured text and metadata are stored here.
use crate::{
    app::S,
    auth::User,
    data::named,
    db::{new_id, now},
    err::{ApiError, R, bad, gone},
    guard::{clip, wrap_untrusted},
    http::Body,
    llm::{Msg, Req, is_cloud, s},
    look, media, prompt, reader,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use regex::Regex;
use serde_json::{Value, json};
use std::{sync::LazyLock, time::Duration};

const ASK: &str = "Write the actual readable text for exactly {n} slides of a social media carousel, one idea per slide, in order. Return a title (up to 100 characters) and 1 to 4 short lines (up to 220 characters each) per slide. The first slide has a concise hook, the last one a useful takeaway or call to action. Follow the requested subject, tone, language and audience. Use supplied notes as evidence, keep quoted wording exactly, and never invent facts. Plain text only, no layout instructions, no repeated entries.";

const FORMATS: [&str; 4] = ["portrait", "square", "story", "landscape"];
const DENSITIES: [&str; 3] = ["airy", "balanced", "compact"];
const TONES: [&str; 5] = [
    "executive",
    "educational",
    "storytelling",
    "technical",
    "punchy",
];
const MAX_BRIEF_BYTES: usize = 32 * 1024;
const MAX_SLIDES_BYTES: usize = 256 * 1024;
const MAX_CAPTION_BYTES: usize = 8 * 1024;
const MAX_CONFIG_BYTES: usize = 16 * 1024;

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty())
}

pub async fn draft(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let n = b.0["count"].as_u64().unwrap_or(0) as usize;
    if !(2..=15).contains(&n) {
        return Err(bad("Choose 2 to 15 slides."));
    }
    let tone = b.str("tone").trim().to_lowercase();
    let tone = TONES.iter().find(|&&t| t == tone).copied();
    let (slides, label) = match b.str("source").as_str() {
        "news" => {
            let region = env("CAROUSEL_NEWS_REGION")
                .filter(|r| r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic()))
                .unwrap_or_else(|| "GB".into());
            let blocked = crate::prefs::blocked_sites(&app, &u.id);
            let (feed, _) = crate::fetch::get(
                &format!("https://trends.google.com/trending/rss?geo={region}"),
                2 << 20,
                &blocked,
            )
            .await
            .map_err(|_| ApiError::new(502, "Google Trends is unavailable."))?;
            (
                news(&String::from_utf8_lossy(&feed), n),
                format!("Google Trends · {region}"),
            )
        }
        "x" => (x(n).await?, "X trends".into()),
        "brief" | "repurpose" => {
            let brief = b.str("brief").trim().to_string();
            if brief.is_empty() || brief.len() > MAX_BRIEF_BYTES {
                return Err(bad("Enter a brief or source notes of up to 32 KB."));
            }
            (
                write(&app, &b.str("model"), &brief, n, tone).await?,
                String::new(),
            )
        }
        _ => return Err(bad("There is no such source.")),
    };
    if slides.len() < 2 {
        return Err(ApiError::new(
            502,
            "The source returned fewer than two usable items.",
        ));
    }
    Ok(Json(json!({ "slides": slides, "label": label })))
}

/// Writes `n` slides. Notes that do not fit into the context of the model go to it in parts, and each part gets its share of the slides.
async fn write(app: &S, model: &str, brief: &str, n: usize, tone: Option<&str>) -> R<Vec<Value>> {
    let model = app.llm.pick(Some(model).filter(|m| !m.is_empty())).await?;
    let tone_hint = tone
        .map(|t| format!("\nRequested tone: {t}."))
        .unwrap_or_default();
    // The instructions, and about 150 tokens for each slide, twice in case it has to send them again.
    let room = app
        .llm
        .context_of(&model)
        .await
        .saturating_sub(500 + n * 300)
        .max(700);
    let parts = if prompt::tokens(brief) <= room {
        vec![brief.to_string()]
    } else {
        // The same number of parts for the same text, and none of them much smaller than the others.
        let count = prompt::tokens(brief).div_ceil(room);
        prompt::pieces(brief, brief.chars().count().div_ceil(count) + 200)
    };
    if parts.len() > n {
        return Err(bad(format!(
            "This text is too long for {n} slides with {}. Choose at least {} slides, a shorter text, or a model with a larger context.",
            model.name,
            parts.len()
        )));
    }
    let mut out = vec![];
    for (i, part) in parts.iter().enumerate() {
        // The first parts take what cannot be divided.
        let share = n / parts.len() + usize::from(i < n % parts.len());
        let mut ask = ASK.replace("{n}", &share.to_string());
        if parts.len() > 1 {
            ask = ask.replace(
                "The first slide has a concise hook, the last one a useful takeaway or call to action.",
                if i == 0 {
                    "The first slide has a concise hook. More slides about the rest of the notes follow later, so do not write an ending."
                } else if i + 1 == parts.len() {
                    "These are the last slides of a longer carousel, so do not introduce the subject again. The last one has a useful takeaway or call to action."
                } else {
                    "These slides are from the middle of a longer carousel, so write no introduction and no ending."
                },
            );
        }
        let wrapped = wrap_untrusted("carousel_brief", part);
        let first = format!("{ask}{tone_hint}\n\nThe brief:\n{wrapped}");
        out.extend(write_part(app, &model.name, first, share).await?);
    }
    Ok(out)
}
async fn write_part(app: &S, model: &str, ask: String, n: usize) -> R<Vec<Value>> {
    let text = json!({ "type": "string" });
    let schema = json!({ "type": "object", "additionalProperties": false, "required": ["pages"], "properties": { "pages": { "type": "array", "items":
        { "type": "object", "additionalProperties": false, "required": ["title", "lines"], "properties": { "title": text, "lines": { "type": "array", "items": text } } } } } });
    let mut messages = vec![Msg::user(ask)];
    let _lane = if is_cloud(model) {
        None
    } else {
        Some(app.llm.take_lane().await)
    };
    for _ in 0..2 {
        let req = Req {
            model: model.to_string(),
            messages: messages.clone(),
            schema: Some(schema.clone()),
            max_tokens: Some(if is_cloud(model) { 8000 } else { 3200 }),
            ..Default::default()
        };
        let a = tokio::time::timeout(Duration::from_secs(300), app.llm.run(&req, &mut |_| {}))
            .await
            .map_err(|_| ApiError::new(504, "The chat model took too long."))??;
        if let Some(p) = pages(&a.text, n) {
            return Ok(p);
        }
        messages.push(Msg::assistant(clip(&a.text, 1000)));
        messages.push(Msg::user(format!("That was not complete JSON with exactly {n} pages, each with a title and 1 to 4 lines. Send all of it again.")));
    }
    Err(ApiError::new(
        502,
        "The chat model could not finish this draft. Try a shorter brief, or use Direct Auto-Fit.",
    ))
}

fn pages(t: &str, n: usize) -> Option<Vec<Value>> {
    let v = crate::review::json_in(t)?;
    let line = |v: &Value, most: usize| {
        let t = v.as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
        (!t.is_empty()).then(|| clip(&t, most))
    };
    let list: Vec<Value> = v["pages"]
        .as_array()?
        .iter()
        .take(n)
        .filter_map(|p| {
            let title = line(&p["title"], 100)?;
            let lines: Vec<String> = p["lines"]
                .as_array()?
                .iter()
                .filter_map(|l| line(l, 220))
                .take(8)
                .collect();
            (!lines.is_empty()).then_some(
                json!({ "title": title.trim_start_matches('#').trim_start(), "lines": lines }),
            )
        })
        .collect();
    (list.len() == n).then_some(list)
}

// ---- a file as the template ----

/// Reads how a file looks, and with `with_text` also what is written in it. Nothing is stored here.
/// Each line of the reply is `progress`, then `template` or `error`.
pub async fn template(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let with_text = b.0["with_text"] == true;
    let source = if b.has("file_id") {
        let id = b.str("file_id");
        let f = app
            .db
            .row(
                "SELECT name FROM files WHERE id=?1 AND user_id=?2",
                (&id, &u.id),
            )?
            .ok_or_else(|| gone("file"))?;
        Err((id, crate::llm::s(&f["name"])))
    } else {
        Ok(crate::data::file_of(&b)?)
    };
    let model = match b.str("model") {
        m if m.is_empty() => None,
        m => app.llm.info(&m).await.ok(),
    };
    let stream = async_stream::stream! {
        let (tell, mut told) = tokio::sync::mpsc::unbounded_channel::<Value>();
        let job = make_template(&app, &u.id, source, model.as_ref(), with_text, tell);
        tokio::pin!(job);
        let line = |v: Value| Ok::<_, std::convert::Infallible>(axum::body::Bytes::from(format!("{v}\n")));
        let end = loop {
            tokio::select! {
                biased;
                Some(p) = told.recv() => yield line(json!({ "progress": p })),
                r = &mut job => break r,
            }
        };
        yield line(match end {
            Ok(t) => json!({ "template": t }),
            Err(e) => json!({ "error": e.msg }),
        });
    };
    Ok(media::lines(stream))
}
async fn make_template(
    app: &S,
    user: &str,
    source: Result<(String, Vec<u8>), (String, String)>,
    model: Option<&crate::llm::Installed>,
    with_text: bool,
    tell: tokio::sync::mpsc::UnboundedSender<Value>,
) -> R<Value> {
    let _ = tell.send(json!({ "stage": "looking" }));
    let eyes = reader::eyes(app, model).await;
    let (name, look, text, unread) = match source {
        Err((id, name)) => {
            let look = look::of_stored(app, user, &id, model)
                .await?
                .ok_or_else(|| bad("This file has no content to look at."))?;
            let (mut text, mut unread) = (String::new(), vec![]);
            if with_text {
                let mut on = |v| drop(tell.send(v));
                let f = reader::stored(app, user, &id, model, &mut on).await?;
                (text, unread) = (f.text, f.unread);
            }
            (name, look, text, unread)
        }
        Ok((name, data)) => {
            // This also says when the kind of file is unknown.
            let mut d = crate::docs::read(&name, data.clone()).await?;
            let look = look::of(app, data.clone(), eyes.as_ref()).await?;
            if with_text && let Some(eyes) = eyes.as_ref().filter(|_| !d.unread.is_empty()) {
                let mut on = |s: reader::Step| {
                    if let reader::Step::At { at, of } = s {
                        let _ = tell
                            .send(json!({ "stage": "reading", "name": name, "at": at, "of": of }));
                    }
                    Ok(())
                };
                let data = std::sync::Arc::new(data);
                reader::complete(app, eyes, data, &mut d.text, &mut d.unread, &mut on).await?;
            }
            let text = if with_text { d.text } else { String::new() };
            (name, look, text, if with_text { d.unread } else { vec![] })
        }
    };
    if look.colors.is_empty() && look.fonts.is_empty() {
        return Err(bad("There are no colours or fonts to take from this file."));
    }
    let text = words_of(&name, text);
    Ok(json!({ "name": name, "look": look, "text": text, "unread": unread }))
}
/// What a person reads in a file. A chat gets the source of a web page, but a slide needs its words, and a style sheet has none.
fn words_of(name: &str, text: String) -> String {
    static HEAD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)<h[1-6](?:\s[^>]*)?>").expect("pattern"));
    match crate::docs::ext_of(name).as_str() {
        "html" | "htm" => crate::fetch::html_text(&HEAD.replace_all(&text, "$0# ")),
        "css" | "svg" => String::new(),
        _ => text,
    }
}

// ---- saved carousel projects ----

const CAROUSEL_ROW: &str = "SELECT id,brand_kit_id AS \"brand_kit_id!o\",title,format,theme_id,raw_text,density,slides AS \"slides!j\",caption,created_at,updated_at FROM studio_carousels";

fn check_format(v: &str) -> R<&'static str> {
    FORMATS
        .iter()
        .find(|&&f| f == v)
        .copied()
        .ok_or_else(|| bad("Format must be portrait, square, story or landscape."))
}

fn check_density(v: &str) -> R<&'static str> {
    DENSITIES
        .iter()
        .find(|&&d| d == v)
        .copied()
        .ok_or_else(|| bad("Density must be airy, balanced or compact."))
}

fn check_theme_id(v: &str) -> R<String> {
    let t = v.trim();
    if t.is_empty()
        || t.len() > 64
        || !t
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(bad("Invalid theme id."));
    }
    Ok(t.to_string())
}

fn check_slides(v: &Value) -> R<String> {
    let Some(arr) = v.as_array() else {
        return Err(bad("Slides must be a list."));
    };
    if arr.len() > 20 {
        return Err(bad("A carousel can have at most 20 slides."));
    }
    let text = serde_json::to_string(arr).map_err(|_| bad("Slides could not be serialized."))?;
    if text.len() > MAX_SLIDES_BYTES {
        return Err(bad("Slides payload is too large."));
    }
    Ok(text)
}

fn own_kit(app: &S, user: &str, id: &str) -> R<()> {
    if app.db.int(
        "SELECT COUNT(*) FROM studio_brand_kits WHERE id=?1 AND user_id=?2",
        (id, user),
    )? == 1
    {
        Ok(())
    } else {
        Err(gone("brand kit"))
    }
}

fn one_carousel(app: &S, user: &str, id: &str) -> R<Value> {
    app.db
        .row(
            &format!("{CAROUSEL_ROW} WHERE id=?1 AND user_id=?2"),
            (id, user),
        )?
        .ok_or_else(|| gone("carousel"))
}

pub async fn list(State(app): State<S>, u: User) -> R<Json<Value>> {
    let rows = app.db.rows(
        &format!("{CAROUSEL_ROW} WHERE user_id=?1 ORDER BY updated_at DESC LIMIT {MOST_TEMPLATES}"),
        [&u.id],
    )?;
    Ok(Json(json!({ "carousels": rows })))
}

pub async fn get(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    Ok(Json(json!({ "carousel": one_carousel(&app, &u.id, &id)? })))
}

pub async fn create(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let title = if b.str("title").trim().is_empty() {
        "Untitled carousel".into()
    } else {
        named(&b.str("title"), 140, "The title")?
    };
    let format = if b.has("format") {
        check_format(&b.str("format"))?
    } else {
        "portrait"
    };
    let theme_id = if b.has("theme_id") {
        check_theme_id(&b.str("theme_id"))?
    } else {
        "editorial".into()
    };
    let density = if b.has("density") {
        check_density(&b.str("density"))?
    } else {
        "balanced"
    };
    let raw_text = b.str("raw_text");
    if raw_text.len() > MAX_BRIEF_BYTES {
        return Err(bad("Content can be at most 32 KB."));
    }
    let caption = b.str("caption");
    if caption.len() > MAX_CAPTION_BYTES {
        return Err(bad("Caption can be at most 8 KB."));
    }
    let slides = if b.has("slides") {
        check_slides(&b.0["slides"])?
    } else {
        "[]".into()
    };
    let kit = b.0["brand_kit_id"].as_str().filter(|k| !k.is_empty());
    if let Some(k) = kit {
        own_kit(&app, &u.id, k)?;
    }
    let id = new_id();
    let ts = now();
    app.db.exec(
        "INSERT INTO studio_carousels(id,user_id,brand_kit_id,title,format,theme_id,raw_text,density,slides,caption,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)",
        (&id, &u.id, kit, &title, format, &theme_id, &raw_text, density, &slides, &caption, &ts),
    )?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "carousel": one_carousel(&app, &u.id, &id)? })),
    )
        .into_response())
}

pub async fn patch(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    one_carousel(&app, &u.id, &id)?;
    let title = if b.has("title") {
        Some(named(&b.str("title"), 140, "The title")?)
    } else {
        None
    };
    let format = if b.has("format") {
        Some(check_format(&b.str("format"))?)
    } else {
        None
    };
    let theme_id = if b.has("theme_id") {
        Some(check_theme_id(&b.str("theme_id"))?)
    } else {
        None
    };
    let density = if b.has("density") {
        Some(check_density(&b.str("density"))?)
    } else {
        None
    };
    let raw_text = if b.has("raw_text") {
        let t = b.str("raw_text");
        if t.len() > MAX_BRIEF_BYTES {
            return Err(bad("Content can be at most 32 KB."));
        }
        Some(t)
    } else {
        None
    };
    let caption = if b.has("caption") {
        let c = b.str("caption");
        if c.len() > MAX_CAPTION_BYTES {
            return Err(bad("Caption can be at most 8 KB."));
        }
        Some(c)
    } else {
        None
    };
    let slides = if b.has("slides") {
        Some(check_slides(&b.0["slides"])?)
    } else {
        None
    };
    let update_kit = b.has("brand_kit_id");
    let kit = b.0["brand_kit_id"].as_str().filter(|k| !k.is_empty());
    if let Some(k) = kit {
        own_kit(&app, &u.id, k)?;
    }
    let ts = now();
    app.db.exec(
        "UPDATE studio_carousels SET title=COALESCE(?3,title), format=COALESCE(?4,format), theme_id=COALESCE(?5,theme_id), raw_text=COALESCE(?6,raw_text), density=COALESCE(?7,density), slides=COALESCE(?8,slides), caption=COALESCE(?9,caption), updated_at=?10 WHERE id=?1 AND user_id=?2",
        (&id, &u.id, title, format, theme_id, raw_text, density, slides, caption, &ts),
    )?;
    if update_kit {
        app.db.exec(
            "UPDATE studio_carousels SET brand_kit_id=?3, updated_at=?4 WHERE id=?1 AND user_id=?2",
            (&id, &u.id, kit, &ts),
        )?;
    }
    Ok(Json(json!({ "carousel": one_carousel(&app, &u.id, &id)? })))
}

pub async fn remove(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let n = app.db.exec(
        "DELETE FROM studio_carousels WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
    )?;
    if n == 0 {
        return Err(gone("carousel"));
    }
    Ok(Json(json!({ "ok": true })))
}

// ---- brand kits ----

const KIT_ROW: &str = "SELECT id,name,is_default AS \"is_default!b\",config AS \"config!j\",created_at,updated_at FROM studio_brand_kits";

fn check_config(v: &Value) -> R<String> {
    if !v.is_object() {
        return Err(bad("Brand kit config must be an object."));
    }
    let text = serde_json::to_string(v).map_err(|_| bad("Invalid brand kit config."))?;
    if text.len() > MAX_CONFIG_BYTES {
        return Err(bad("Brand kit config is too large."));
    }
    Ok(text)
}

fn one_kit(app: &S, user: &str, id: &str) -> R<Value> {
    app.db
        .row(&format!("{KIT_ROW} WHERE id=?1 AND user_id=?2"), (id, user))?
        .ok_or_else(|| gone("brand kit"))
}

pub async fn kits_list(State(app): State<S>, u: User) -> R<Json<Value>> {
    let rows = app.db.rows(
        &format!("{KIT_ROW} WHERE user_id=?1 ORDER BY is_default DESC, updated_at DESC LIMIT 50"),
        [&u.id],
    )?;
    Ok(Json(json!({ "brand_kits": rows })))
}

pub async fn kit_create(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let name = named(&b.str("name"), 80, "The brand kit name")?;
    let config = if b.has("config") {
        check_config(&b.0["config"])?
    } else {
        "{}".into()
    };
    let is_default = b.0["is_default"].as_bool().unwrap_or(false);
    let id = new_id();
    let ts = now();
    let made = app.db.tx(|t| {
        if t.query_row(
            "SELECT COUNT(*) FROM studio_brand_kits WHERE user_id=?1 AND name=?2",
            (&u.id, &name),
            |r| r.get::<_, i64>(0),
        )? > 0
        {
            return Ok(false);
        }
        if is_default {
            t.execute(
                "UPDATE studio_brand_kits SET is_default=0 WHERE user_id=?1",
                [&u.id],
            )?;
        }
        t.execute(
            "INSERT INTO studio_brand_kits(id,user_id,name,is_default,config,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?6)",
            (&id, &u.id, &name, is_default, &config, &ts),
        )?;
        Ok(true)
    })?;
    if !made {
        return Err(ApiError::new(
            409,
            "There is already a brand kit with this name.",
        ));
    }
    Ok((
        StatusCode::CREATED,
        Json(json!({ "brand_kit": one_kit(&app, &u.id, &id)? })),
    )
        .into_response())
}

pub async fn kit_patch(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    one_kit(&app, &u.id, &id)?;
    let name = if b.has("name") {
        Some(named(&b.str("name"), 80, "The brand kit name")?)
    } else {
        None
    };
    let config = if b.has("config") {
        Some(check_config(&b.0["config"])?)
    } else {
        None
    };
    let is_default = b.0["is_default"].as_bool();
    let ts = now();
    app.db.tx(|t| {
        if let Some(ref n) = name
            && t.query_row(
                "SELECT COUNT(*) FROM studio_brand_kits WHERE user_id=?1 AND name=?2 AND id<>?3",
                (&u.id, n, &id),
                |r| r.get::<_, i64>(0),
            )? > 0
        {
            return Err(ApiError::new(
                409,
                "There is already a brand kit with this name.",
            ));
        }
        if is_default == Some(true) {
            t.execute(
                "UPDATE studio_brand_kits SET is_default=0 WHERE user_id=?1",
                [&u.id],
            )?;
        }
        t.execute(
            "UPDATE studio_brand_kits SET name=COALESCE(?3,name), is_default=COALESCE(?4,is_default), config=COALESCE(?5,config), updated_at=?6 WHERE id=?1 AND user_id=?2",
            (&id, &u.id, &name, is_default, &config, &ts),
        )?;
        Ok(())
    })?;
    Ok(Json(json!({ "brand_kit": one_kit(&app, &u.id, &id)? })))
}

pub async fn kit_remove(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let n = app.db.exec(
        "DELETE FROM studio_brand_kits WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
    )?;
    if n == 0 {
        return Err(gone("brand kit"));
    }
    Ok(Json(json!({ "ok": true })))
}

// ---- saved carousel templates (created from uploads, links, or Studio; editable with auto-save & AI refine) ----

const TEMPLATE_ROW: &str = "SELECT id,name,source,format,config AS \"config!j\",created_at,updated_at FROM studio_templates";
const TEMPLATE_PAPERS: [&str; 4] = ["plain", "lined", "grid", "dots"];
const TEMPLATE_FRAMES: [&str; 3] = ["none", "single", "double"];

fn is_hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

fn parse_rgb(hex: &str) -> Option<[u8; 3]> {
    if !is_hex_color(hex) {
        return None;
    }
    let n = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn rel_luminance(rgb: [u8; 3]) -> f32 {
    let ch = |c: u8| {
        let v = f32::from(c) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(rgb[0]) + 0.7152 * ch(rgb[1]) + 0.0722 * ch(rgb[2])
}

fn color_contrast(a: &str, b: &str) -> f32 {
    let (Some(a), Some(b)) = (parse_rgb(a), parse_rgb(b)) else {
        return 1.0;
    };
    let (la, lb) = (rel_luminance(a), rel_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn is_dark_hex(hex: &str) -> bool {
    parse_rgb(hex).is_some_and(|c| rel_luminance(c) < 0.25)
}

fn mix_hex(a: &str, b: &str, part: f32) -> String {
    let (Some(a), Some(b)) = (parse_rgb(a), parse_rgb(b)) else {
        return a.to_string();
    };
    let m = |x: u8, y: u8| (f32::from(x) * (1.0 - part) + f32::from(y) * part).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        m(a[0], b[0]),
        m(a[1], b[1]),
        m(a[2], b[2])
    )
}

fn readable_ink(bg: &str, preferred: &str) -> String {
    if is_hex_color(preferred) && color_contrast(bg, preferred) >= 4.5 {
        return preferred.to_string();
    }
    if is_dark_hex(bg) {
        "#f8fafc".into()
    } else {
        "#111827".into()
    }
}

fn font_stack(name: &str, kind: &str) -> String {
    let rest = match kind {
        "handwritten" => {
            "\"Chalkboard SE\", \"Marker Felt\", \"Segoe Print\", \"Comic Sans MS\", cursive"
        }
        "serif" => "Georgia, \"Times New Roman\", serif",
        "slab" => "Rockwell, \"Roboto Slab\", Georgia, serif",
        "mono" => "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
        _ => "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif",
    };
    let safe: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .take(60)
        .collect();
    if safe.trim().is_empty() {
        rest.into()
    } else {
        format!("\"{}\", {rest}", safe.trim())
    }
}

/// Converts a measured `look::Look` into a Carousel Studio `Reference` template config.
pub fn look_to_reference(name: &str, look: &look::Look) -> Value {
    let color = |role: &str| {
        look.colors
            .iter()
            .find(|c| c.role == role && is_hex_color(&c.hex))
            .map(|c| c.hex.as_str())
    };
    let bg = color("background").unwrap_or("#ffffff");
    let default_ink = if is_dark_hex(bg) {
        "#f8fafc"
    } else {
        "#111827"
    };
    let ink = readable_ink(bg, color("text").unwrap_or(default_ink));
    let font = |role: &str| {
        look.fonts
            .iter()
            .find(|f| f.role == role)
            .or_else(|| look.fonts.first())
    };
    let heading = font("heading");
    let body = font("text");
    let title_size = heading
        .filter(|h| h.size > 0.0 && look.width > 0.0)
        .map(|h| ((h.size / look.width) * 1080.0).round() as u64)
        .map(|s| s.clamp(64, 132));
    let accents: Vec<&str> = look
        .colors
        .iter()
        .filter(|c| c.role == "accent" && is_hex_color(&c.hex))
        .map(|c| c.hex.as_str())
        .collect();
    let accent = accents
        .iter()
        .find(|&&c| color_contrast(bg, c) >= 4.5)
        .or_else(|| accents.iter().find(|&&c| color_contrast(bg, c) >= 3.0))
        .copied()
        .unwrap_or(&ink);
    let surface = color("surface").map(str::to_string).unwrap_or_else(|| {
        mix_hex(
            bg,
            if is_dark_hex(bg) {
                "#ffffff"
            } else {
                "#000000"
            },
            0.04,
        )
    });
    let title_ink = heading
        .filter(|h| is_hex_color(&h.color) && h.color != ink)
        .map(|h| readable_ink(bg, &h.color));
    let paper = TEMPLATE_PAPERS
        .iter()
        .find(|&&p| p == look.paper)
        .copied()
        .unwrap_or("plain");
    let frame = TEMPLATE_FRAMES
        .iter()
        .find(|&&f| f == look.frame)
        .copied()
        .unwrap_or("none");

    let mut out = json!({
        "name": short_name(name, 80),
        "bg": bg,
        "ink": ink,
        "accent": accent,
        "surface": surface,
        "headingFont": font_stack(heading.map_or("", |f| f.name.as_str()), heading.map_or("sans", |f| f.kind.as_str())),
        "bodyFont": font_stack(body.map_or("", |f| f.name.as_str()), body.map_or("sans", |f| f.kind.as_str())),
        "paper": paper,
        "frame": frame,
        "spiral": look.binding == "spiral",
    });
    if let Some(hl) = color("highlight") {
        out["highlight"] = json!(hl);
    }
    if let Some(ti) = title_ink {
        out["titleInk"] = json!(ti);
    }
    if let Some(ts) = title_size {
        out["titleSize"] = json!(ts);
    }
    out
}

pub fn format_for_look(look: &look::Look) -> &'static str {
    if !(look.width > 0.0 && look.height > 0.0) {
        return "portrait";
    }
    let ratio = look.width / look.height;
    if ratio > 1.25 {
        "landscape"
    } else if ratio > 0.9 {
        "square"
    } else if ratio > 0.62 {
        "portrait"
    } else {
        "story"
    }
}

fn sanitize_template_config(v: &Value, fallback_name: &str) -> R<Value> {
    let Some(obj) = v.as_object() else {
        return Err(bad("Template config must be an object."));
    };
    let bg = obj
        .get("bg")
        .and_then(Value::as_str)
        .filter(|c| is_hex_color(c))
        .unwrap_or("#ffffff");
    let default_ink = if is_dark_hex(bg) {
        "#f8fafc"
    } else {
        "#111827"
    };
    let ink = obj
        .get("ink")
        .and_then(Value::as_str)
        .filter(|c| is_hex_color(c))
        .unwrap_or(default_ink);
    let accent = obj
        .get("accent")
        .and_then(Value::as_str)
        .filter(|c| is_hex_color(c))
        .unwrap_or(ink);
    let surface = obj
        .get("surface")
        .and_then(Value::as_str)
        .filter(|c| is_hex_color(c))
        .map(str::to_string)
        .unwrap_or_else(|| {
            mix_hex(
                bg,
                if is_dark_hex(bg) {
                    "#ffffff"
                } else {
                    "#000000"
                },
                0.04,
            )
        });
    let heading_font = obj
        .get("headingFont")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| clip(s, 160))
        .unwrap_or_else(|| font_stack("", "sans"));
    let body_font = obj
        .get("bodyFont")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| clip(s, 160))
        .unwrap_or_else(|| font_stack("", "sans"));
    let paper = obj
        .get("paper")
        .and_then(Value::as_str)
        .and_then(|p| TEMPLATE_PAPERS.iter().find(|&&x| x == p).copied())
        .unwrap_or("plain");
    let frame = obj
        .get("frame")
        .and_then(Value::as_str)
        .and_then(|f| TEMPLATE_FRAMES.iter().find(|&&x| x == f).copied())
        .unwrap_or("none");
    let spiral = obj.get("spiral").and_then(Value::as_bool).unwrap_or(false);
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_name);

    let mut out = json!({
        "name": short_name(name, 80),
        "bg": bg,
        "ink": ink,
        "accent": accent,
        "surface": surface,
        "headingFont": heading_font,
        "bodyFont": body_font,
        "paper": paper,
        "frame": frame,
        "spiral": spiral,
    });
    if let Some(hl) = obj
        .get("highlight")
        .and_then(Value::as_str)
        .filter(|c| is_hex_color(c))
    {
        out["highlight"] = json!(hl);
    }
    if let Some(ti) = obj
        .get("titleInk")
        .and_then(Value::as_str)
        .filter(|c| is_hex_color(c))
    {
        out["titleInk"] = json!(ti);
    }
    if let Some(ts) = obj.get("titleSize").and_then(Value::as_u64) {
        out["titleSize"] = json!(ts.clamp(56, 140));
    }
    let text = serde_json::to_string(&out).map_err(|_| bad("Invalid template config."))?;
    if text.len() > MAX_CONFIG_BYTES {
        return Err(bad("Template config is too large."));
    }
    Ok(out)
}

fn one_template(app: &S, user: &str, id: &str) -> R<Value> {
    app.db
        .row(
            &format!("{TEMPLATE_ROW} WHERE id=?1 AND user_id=?2"),
            (id, user),
        )?
        .ok_or_else(|| gone("template"))
}

/// Lists all saved templates owned by `user` (newest updated first).
pub fn user_templates(app: &S, user: &str) -> R<Vec<Value>> {
    app.db.rows(
        &format!("{TEMPLATE_ROW} WHERE user_id=?1 ORDER BY updated_at DESC LIMIT {MOST_TEMPLATES}"),
        [user],
    )
}

/// A name on one line, without the remark that `clip` adds. A page can have a title of any length.
pub(crate) fn short_name(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(most).collect();
    short.trim_end().to_string()
}

/// How many templates one person can keep. The library shows all of them.
const MOST_TEMPLATES: i64 = 100;

/// Saves a new template. One that has the same name stays as it is, and the new one gets a number after its name.
pub fn add_template(
    app: &S,
    user: &str,
    name: &str,
    source: &str,
    format: &str,
    config: &Value,
) -> R<Value> {
    let wanted = named(name, 80, "The template name")?;
    let format = check_format(format).unwrap_or("portrait");
    let mut clean = sanitize_template_config(config, &wanted)?;
    let src = clip(source.trim(), 200);
    let (id, ts) = (new_id(), now());
    app.db.tx(|t| {
        let have: i64 = t.query_row(
            "SELECT COUNT(*) FROM studio_templates WHERE user_id=?1",
            [user],
            |r| r.get(0),
        )?;
        if have >= MOST_TEMPLATES {
            return Err(ApiError::new(
                409,
                format!("You have {MOST_TEMPLATES} templates. Delete one before you save another."),
            ));
        }
        let name = free_name(t, user, &wanted)?;
        if name != wanted {
            clean["name"] = json!(name);
        }
        t.execute(
            "INSERT INTO studio_templates(id,user_id,name,source,format,config,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?7)",
            (&id, user, &name, &src, format, clean.to_string(), &ts),
        )?;
        Ok(())
    })?;
    one_template(app, user, &id)
}
/// The name itself, or the first of "name (2)", "name (3)" and so on that no template of this person has.
fn free_name(conn: &rusqlite::Connection, user: &str, wanted: &str) -> R<String> {
    let mut name = wanted.to_string();
    for n in 2.. {
        if !name_is_used(conn, user, "", &name)? {
            break;
        }
        let end = format!(" ({n})");
        let most = 80 - end.len();
        let start: String = wanted.chars().take(most).collect();
        name = format!("{}{end}", start.trim_end());
    }
    Ok(name)
}

/// Resolves a name mentioned in the request, or an unnamed reference when only one template exists.
pub fn find_template_for_user(app: &S, user: &str, hint: &str) -> R<Option<Value>> {
    let all = user_templates(app, user)?;
    let lower = hint.to_lowercase();
    let mut matched = all.iter().filter(|t| {
        let name = t["name"].as_str().unwrap_or("").to_lowercase();
        !name.is_empty()
            && lower.match_indices(&name).any(|(start, _)| {
                let before = lower[..start].chars().next_back();
                let after = lower[start + name.len()..].chars().next();
                !before.is_some_and(char::is_alphanumeric)
                    && !after.is_some_and(char::is_alphanumeric)
            })
    });
    // "Sunset (2)" also contains "Sunset", so the longest name counts when it holds all the others.
    let longest = matched
        .clone()
        .max_by_key(|t| t["name"].as_str().map_or(0, str::len));
    let Some(best) = longest else {
        let only = all.len() == 1 && lower.contains("my template");
        return Ok(all.into_iter().next().filter(|_| only));
    };
    let name = best["name"].as_str().unwrap_or("").to_lowercase();
    let clear = matched.all(|t| name.contains(&t["name"].as_str().unwrap_or("").to_lowercase()));
    Ok(clear.then(|| best.clone()))
}

fn name_is_used(conn: &rusqlite::Connection, user: &str, id: &str, name: &str) -> R<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM studio_templates WHERE user_id=?1 AND lower(name)=lower(?2) AND id<>?3)",
        (user, name, id),
        |row| row.get(0),
    )?)
}
fn check_template_name(conn: &rusqlite::Connection, user: &str, id: &str, name: &str) -> R<()> {
    if name_is_used(conn, user, id, name)? {
        return Err(ApiError::new(
            409,
            "There is already a template with this name.",
        ));
    }
    Ok(())
}

/// Applies a natural-language design update to a saved template using the chat model and auto-saves it.
pub async fn refine_template_with_model(
    app: &S,
    user: &str,
    id: &str,
    instruction: &str,
    model_name: Option<&str>,
) -> R<Value> {
    let current = one_template(app, user, id)?;
    let instruction = instruction.trim();
    if instruction.is_empty() || instruction.len() > 4000 {
        return Err(bad("Describe the update you want for this template."));
    }
    let model = app
        .llm
        .pick(model_name.filter(|m| !m.trim().is_empty()))
        .await?;
    let schema = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["bg", "ink", "accent", "surface", "headingFont", "bodyFont", "paper", "frame", "spiral"],
        "properties": {
            "name": { "type": "string" },
            "format": { "type": "string", "enum": ["portrait", "square", "story", "landscape"] },
            "bg": { "type": "string" },
            "ink": { "type": "string" },
            "accent": { "type": "string" },
            "surface": { "type": "string" },
            "highlight": { "type": "string" },
            "titleInk": { "type": "string" },
            "headingFont": { "type": "string" },
            "bodyFont": { "type": "string" },
            "titleSize": { "type": "integer" },
            "paper": { "type": "string", "enum": ["plain", "lined", "grid", "dots"] },
            "frame": { "type": "string", "enum": ["none", "single", "double"] },
            "spiral": { "type": "boolean" }
        }
    });
    let wrapped = wrap_untrusted("template_update", instruction);
    let ask = format!(
        "You are updating a Carousel Studio visual template JSON. Apply the user's requested style changes while preserving any fields they did not ask to change. Use valid 6-digit hex colors (#rrggbb) with readable contrast between bg and ink (at least 4.5:1). Return ONLY the updated JSON object.\n\nCurrent template (format: {}):\n{}\n\nRequested update:\n{wrapped}",
        current["format"].as_str().unwrap_or("portrait"),
        wrap_untrusted("current_template", &current["config"].to_string())
    );
    let _lane = if is_cloud(&model.name) {
        None
    } else {
        Some(app.llm.take_lane().await)
    };
    let req = Req {
        model: model.name.clone(),
        messages: vec![Msg::user(ask)],
        schema: Some(schema),
        max_tokens: Some(if is_cloud(&model.name) { 2000 } else { 800 }),
        ..Default::default()
    };
    let ans = tokio::time::timeout(Duration::from_secs(120), app.llm.run(&req, &mut |_| {}))
        .await
        .map_err(|_| ApiError::new(504, "The model took too long to update the template."))??;
    let parsed = crate::review::json_in(&ans.text)
        .filter(Value::is_object)
        .ok_or_else(|| ApiError::new(502, "The model did not return a valid template update."))?;

    let mut merged = current["config"].clone();
    if let (Some(dst), Some(src)) = (merged.as_object_mut(), parsed.as_object()) {
        for (k, v) in src {
            if k != "format" && !v.is_null() {
                dst.insert(k.clone(), v.clone());
            }
        }
    }
    let next_name = parsed["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| current["name"].as_str().unwrap_or("Custom Template"));
    let next_format = parsed["format"]
        .as_str()
        .and_then(|f| check_format(f).ok())
        .unwrap_or_else(|| current["format"].as_str().unwrap_or("portrait"));
    let next_name = short_name(next_name, 80);
    merged["name"] = json!(next_name);
    let clean = sanitize_template_config(&merged, &next_name)?;
    let ts = now();
    app.db.tx(|tx| {
        check_template_name(tx, user, id, &next_name)?;
        let changed = tx.execute(
            "UPDATE studio_templates SET name=?3, format=?4, config=?5, updated_at=?6 WHERE id=?1 AND user_id=?2 AND updated_at=?7 AND name=?8 AND format=?9 AND config=?10",
            (id, user, &next_name, next_format, clean.to_string(), &ts, s(&current["updated_at"]), s(&current["name"]), s(&current["format"]), current["config"].to_string()),
        )?;
        if changed == 0 {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM studio_templates WHERE id=?1 AND user_id=?2)",
                (id, user),
                |row| row.get(0),
            )?;
            return Err(if exists {
                ApiError::new(409, "The template changed while AI was working. Try again.")
            } else {
                gone("template")
            });
        }
        Ok(())
    })?;
    one_template(app, user, id)
}

pub async fn templates_list(State(app): State<S>, u: User) -> R<Json<Value>> {
    Ok(Json(json!({ "templates": user_templates(&app, &u.id)? })))
}

pub async fn template_get(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    Ok(Json(json!({ "template": one_template(&app, &u.id, &id)? })))
}

pub async fn template_create(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let model = match b.str("model") {
        m if m.is_empty() => None,
        m => app.llm.info(&m).await.ok(),
    };
    let eyes = reader::eyes(&app, model.as_ref()).await;

    let (name, source, format, config) = if b.has("upload_id") {
        let uid = b.str("upload_id");
        let data: Vec<u8> = app
            .db
            .lock()
            .query_row(
                "SELECT data FROM uploads WHERE id=?1 AND user_id=?2",
                (&uid, &u.id),
                |r| r.get(0),
            )
            .map_err(|_| gone("picture"))?;
        let look = look::of(&app, data, eyes.as_ref()).await?;
        let n = if b.str("name").trim().is_empty() {
            "Image Template".into()
        } else {
            b.str("name")
        };
        (
            n.clone(),
            b.str("source"),
            format_for_look(&look).to_string(),
            look_to_reference(&n, &look),
        )
    } else if b.has("url") {
        let addr = b.str("url");
        let item = crate::web_context::fetch_url(&app, &u.id, &addr).await?;
        let img = item
            .images
            .into_iter()
            .next()
            .ok_or_else(|| bad("No image or preview thumbnail was found at that link."))?;
        let look = look::of(&app, img.0, eyes.as_ref()).await?;
        let n = if b.str("name").trim().is_empty() {
            if !item.title.is_empty() {
                short_name(&item.title, 60)
            } else {
                format!("{} Template", item.platform)
            }
        } else {
            b.str("name")
        };
        (
            n.clone(),
            addr,
            format_for_look(&look).to_string(),
            look_to_reference(&n, &look),
        )
    } else {
        let name = named(&b.str("name"), 80, "The template name")?;
        let format = if b.has("format") {
            check_format(&b.str("format"))?.to_string()
        } else {
            "portrait".into()
        };
        let config = sanitize_template_config(&b.0["config"], &name)?;
        (name, b.str("source"), format, config)
    };

    let saved = add_template(&app, &u.id, &name, &source, &format, &config)?;
    Ok((StatusCode::CREATED, Json(json!({ "template": saved }))).into_response())
}

pub async fn template_patch(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let current = one_template(&app, &u.id, &id)?;
    let name = if b.has("name") {
        Some(named(&b.str("name"), 80, "The template name")?)
    } else {
        None
    };
    let format = if b.has("format") {
        Some(check_format(&b.str("format"))?)
    } else {
        None
    };
    let config = if b.has("config") {
        let fallback = name
            .as_deref()
            .unwrap_or_else(|| current["name"].as_str().unwrap_or("Template"));
        Some(sanitize_template_config(&b.0["config"], fallback)?.to_string())
    } else {
        None
    };
    let ts = now();
    app.db.tx(|t| {
        if let Some(ref name) = name {
            check_template_name(t, &u.id, &id, name)?;
        }
        t.execute(
            "UPDATE studio_templates SET name=COALESCE(?3,name), format=COALESCE(?4,format), config=COALESCE(?5,config), updated_at=?6 WHERE id=?1 AND user_id=?2",
            (&id, &u.id, &name, format, &config, &ts),
        )?;
        Ok(())
    })?;
    Ok(Json(json!({ "template": one_template(&app, &u.id, &id)? })))
}

pub async fn template_remove(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
) -> R<Json<Value>> {
    let n = app.db.exec(
        "DELETE FROM studio_templates WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
    )?;
    if n == 0 {
        return Err(gone("template"));
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn template_refine(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let instruction = b.str("instruction");
    let model = b.0["model"].as_str();
    let updated = refine_template_with_model(&app, &u.id, &id, &instruction, model).await?;
    Ok(Json(json!({ "template": updated })))
}

/// The text of the first element with this name.
fn tag(xml: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let end = xml[start..].find(&format!("</{name}>"))? + start;
    let raw = xml[start..end].trim();
    let raw = raw
        .strip_prefix("<![CDATA[")
        .and_then(|r| r.strip_suffix("]]>"))
        .unwrap_or(raw);
    let t = raw
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    Some(clip(t.trim(), 300)).filter(|t| !t.is_empty())
}

fn news(feed: &str, n: usize) -> Vec<Value> {
    static ITEM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<item>(.*?)</item>").expect("pattern"));
    static STORY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<ht:news_item>(.*?)</ht:news_item>").expect("pattern"));
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for item in ITEM.captures_iter(feed) {
        let Some(topic) = tag(&item[1], "title").filter(|t| !seen.contains(&t.to_lowercase()))
        else {
            continue;
        };
        for story in STORY.captures_iter(&item[1]) {
            let (Some(headline), Some(link)) = (
                tag(&story[1], "ht:news_item_title"),
                tag(&story[1], "ht:news_item_url"),
            ) else {
                continue;
            };
            let Some(url) = url::Url::parse(&link).ok().filter(|u| {
                u.scheme() == "https" && u.username().is_empty() && u.password().is_none()
            }) else {
                continue;
            };
            let from = tag(&story[1], "ht:news_item_source").unwrap_or_default();
            seen.insert(topic.to_lowercase());
            out.push(json!({ "title": topic, "lines": [headline, from], "url": url.as_str() }));
            break;
        }
        if out.len() == n {
            break;
        }
    }
    out
}

async fn x(n: usize) -> R<Vec<Value>> {
    let place = env("CAROUSEL_X_WOEID").and_then(|p| p.trim().parse::<u32>().ok());
    let (Some(key), Some(place)) = (env("CAROUSEL_X_BEARER_TOKEN"), place) else {
        return Err(ApiError::new(
            503,
            "X trends need CAROUSEL_X_BEARER_TOKEN and CAROUSEL_X_WOEID in keys.env.",
        ));
    };
    let down = || ApiError::new(502, "X Trends is unavailable.");
    let r = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| down())?
        .get(format!(
            "https://api.x.com/2/trends/by/woeid/{place}?max_trends={n}"
        ))
        .bearer_auth(key.trim())
        .send()
        .await
        .map_err(|_| down())?;
    if !r.status().is_success() {
        return Err(ApiError::new(
            502,
            format!(
                "X Trends answered with {}. Check your API access and quota.",
                r.status().as_u16()
            ),
        ));
    }
    let v: Value = r.json().await.map_err(|_| down())?;
    Ok(v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["trend_name"].as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .take(n)
        .map(|t| {
            let url = url::Url::parse_with_params("https://x.com/search", [("q", t)])
                .map(String::from)
                .unwrap_or_default();
            json!({ "title": t, "lines": ["Trending on X"], "url": url })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_feed_becomes_slides() {
        let feed = "<rss><channel><title>Daily</title><item><title>Rust &amp; Go</title><ht:news_item><ht:news_item_title><![CDATA[A \"new\" release]]></ht:news_item_title><ht:news_item_url>https://news.example/a?x=1&amp;y=2</ht:news_item_url><ht:news_item_source>The Example</ht:news_item_source></ht:news_item></item>\
            <item><title>rust &amp; go</title><ht:news_item><ht:news_item_title>Again</ht:news_item_title><ht:news_item_url>https://news.example/b</ht:news_item_url></ht:news_item></item>\
            <item><title>Bad</title><ht:news_item><ht:news_item_title>x</ht:news_item_title><ht:news_item_url>javascript:alert(1)</ht:news_item_url></ht:news_item></item></channel></rss>";
        assert_eq!(
            news(feed, 5),
            [
                json!({ "title": "Rust & Go", "lines": ["A \"new\" release", "The Example"], "url": "https://news.example/a?x=1&y=2" })
            ]
        );
    }
    #[test]
    fn pages_are_checked() {
        let two =
            r#"{"pages":[{"title":"A","lines":["one\ntwo"]},{"title":"B","lines":["x",""]}]}"#;
        let p = pages(two, 2).unwrap();
        assert_eq!(p[0]["lines"], json!(["one two"]));
        assert!(pages(two, 3).is_none());
        assert!(pages(r#"{"pages":[{"title":"","lines":["x"]}]}"#, 1).is_none());
    }
    #[test]
    fn studio_validation_checks() {
        assert_eq!(check_format("portrait").unwrap(), "portrait");
        assert!(check_format("wide").is_err());
        assert_eq!(check_density("airy").unwrap(), "airy");
        assert!(check_density("dense").is_err());
        assert_eq!(check_theme_id("dark-tech").unwrap(), "dark-tech");
        assert!(check_theme_id("../evil").is_err());
        assert!(check_slides(&json!("not-array")).is_err());
        assert!(check_slides(&json!(vec![json!({}); 21])).is_err());
        assert!(check_config(&json!([1, 2])).is_err());
    }
    #[test]
    fn look_converts_to_accessible_template_reference() {
        let l = look::Look {
            width: 1080.0,
            height: 1350.0,
            unit: "px".into(),
            pages: 1,
            colors: vec![
                look::Color {
                    hex: "#10141c".into(),
                    role: "background".into(),
                    share: 70.0,
                },
                look::Color {
                    hex: "#f5f7fa".into(),
                    role: "text".into(),
                    share: 20.0,
                },
                look::Color {
                    hex: "#38bdf8".into(),
                    role: "accent".into(),
                    share: 10.0,
                },
            ],
            fonts: vec![look::Font {
                role: "heading".into(),
                name: "Georgia".into(),
                kind: "serif".into(),
                size: 72.0,
                color: "#f5f7fa".into(),
                bold: true,
                estimated: false,
            }],
            paper: "grid".into(),
            frame: "single".into(),
            binding: "none".into(),
            details: vec![],
            picture: false,
        };
        assert_eq!(format_for_look(&l), "portrait");
        let r = look_to_reference("Dark Grid", &l);
        assert_eq!(r["bg"], "#10141c");
        assert_eq!(r["ink"], "#f5f7fa");
        assert_eq!(r["accent"], "#38bdf8");
        assert_eq!(r["paper"], "grid");
        assert_eq!(r["frame"], "single");
        assert!(r["headingFont"].as_str().unwrap().contains("Georgia"));
    }
}
