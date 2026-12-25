//! Text for the slides of Carousel Studio: from a brief with the chat model, or from public lists of current topics.
//! The page draws the slides itself. Only plain words come from here.
use crate::{
    app::S,
    auth::User,
    err::{ApiError, R, bad},
    guard::clip,
    http::Body,
    llm::{Msg, Req, is_cloud},
};
use axum::{Json, extract::State};
use regex::Regex;
use serde_json::{Value, json};
use std::{sync::LazyLock, time::Duration};

const ASK: &str = "Write the actual readable text for exactly {n} slides of an Instagram carousel, one idea per slide, in order. Return a title (up to 100 characters) and 1 to 3 short lines (up to 220 characters each) per slide. The first slide has a concise hook, the last one a useful takeaway. Follow the requested subject, language and audience. Use supplied notes as evidence, keep quoted wording exactly, and never invent facts. Plain text only, no layout instructions, no repeated entries.";

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty())
}
pub async fn draft(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let n = b.0["count"].as_u64().unwrap_or(0) as usize;
    if !(2..=6).contains(&n) {
        return Err(bad("Choose 2 to 6 slides."));
    }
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
        "brief" => {
            let brief = b.str("brief").trim().to_string();
            if brief.is_empty() || brief.len() > 4096 {
                return Err(bad("Enter a brief or source notes of up to 4 KB."));
            }
            (
                write(&app, &b.str("model"), &brief, n).await?,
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

async fn write(app: &S, model: &str, brief: &str, n: usize) -> R<Vec<Value>> {
    let model = app
        .llm
        .pick(Some(model).filter(|m| !m.is_empty()))
        .await?
        .name;
    let text = json!({ "type": "string" });
    let schema = json!({ "type": "object", "additionalProperties": false, "required": ["pages"], "properties": { "pages": { "type": "array", "items":
        { "type": "object", "additionalProperties": false, "required": ["title", "lines"], "properties": { "title": text, "lines": { "type": "array", "items": text } } } } } });
    let mut messages = vec![Msg::user(format!(
        "{}\n\nThe brief:\n{brief}",
        ASK.replace("{n}", &n.to_string())
    ))];
    let _lane = if is_cloud(&model) {
        None
    } else {
        Some(app.llm.take_lane().await)
    };
    for _ in 0..2 {
        let req = Req {
            model: model.clone(),
            messages: messages.clone(),
            schema: Some(schema.clone()),
            max_tokens: Some(if is_cloud(&model) { 8000 } else { 2400 }),
            ..Default::default()
        };
        let a = tokio::time::timeout(Duration::from_secs(300), app.llm.run(&req, &mut |_| {}))
            .await
            .map_err(|_| ApiError::new(504, "The chat model took too long."))??;
        if let Some(p) = pages(&a.text, n) {
            return Ok(p);
        }
        messages.push(Msg::assistant(clip(&a.text, 1000)));
        messages.push(Msg::user(format!("That was not complete JSON with exactly {n} pages, each with a title and 1 to 3 lines. Send all of it again.")));
    }
    Err(ApiError::new(
        502,
        "The chat model could not finish this draft. Try a shorter brief, or start with blank slides.",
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
            let lines: Vec<String> = p["lines"]
                .as_array()?
                .iter()
                .filter_map(|l| line(l, 220))
                .take(6)
                .collect();
            (!lines.is_empty())
                .then_some(json!({ "title": line(&p["title"], 100)?, "lines": lines }))
        })
        .collect();
    (list.len() == n).then_some(list)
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
}
