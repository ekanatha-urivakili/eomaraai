//! Web and social media link context for chats and media generation.
//!
//! Fetches public URLs (Instagram, X, Threads, Facebook, YouTube, direct images/videos, and web pages)
//! through `fetch::get` (which enforces public-internet-only SSRF rules and user-blocked sites),
//! extracts readable metadata/text and preview frames, and wraps all untrusted text via `guard::wrap_untrusted`.
use crate::{
    app::S,
    data::sniff,
    err::{R, bad},
    fetch,
    guard::{clip, wrap_untrusted},
    llm::Image,
    media::Temp,
    prefs,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use regex::Regex;
use serde_json::Value;
use std::{path::Path, process::Stdio, sync::LazyLock, time::Duration};

const MAX_URLS: usize = 3;
const MAX_MEDIA_BYTES: usize = 16 << 20;
const MAX_IMAGE_BYTES: usize = 6 << 20;
const MAX_HTML_BYTES: usize = 2 << 20;
const MAX_TEXT_CHARS: usize = 4000;

/// Only plain local video containers are read by ffmpeg (no playlists or network protocols).
const PLAIN_VIDEO: [&str; 4] = [
    "-protocol_whitelist",
    "file",
    "-format_whitelist",
    "mov,matroska",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    YouTube,
    Instagram,
    X,
    Threads,
    Facebook,
    Web,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Instagram => "Instagram",
            Self::X => "X",
            Self::Threads => "Threads",
            Self::Facebook => "Facebook",
            Self::Web => "Web",
        }
    }
}

pub fn platform_of(address: &str) -> Platform {
    let Ok(u) = url::Url::parse(address.trim()) else {
        return Platform::Web;
    };
    let host = u.host_str().unwrap_or("").to_lowercase();
    let is = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if is("youtube.com") || is("youtu.be") {
        Platform::YouTube
    } else if is("instagram.com") || is("instagr.am") {
        Platform::Instagram
    } else if is("x.com") || is("twitter.com") || is("t.co") {
        Platform::X
    } else if is("threads.net") || is("threads.com") {
        Platform::Threads
    } else if is("facebook.com") || is("fb.watch") || is("fb.com") {
        Platform::Facebook
    } else {
        Platform::Web
    }
}

/// The public http and https addresses in a text, each one once. A bracket belongs to an address only when it was opened in it,
/// so `https://a.test/Rust_(language)` stays whole, and a link of Markdown or one in brackets ends where it should.
pub fn extract_urls(text: &str) -> Vec<String> {
    static URL_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)https?://[^\s<>\[\]"“”]+"#).expect("url regex"));
    let mut out: Vec<String> = vec![];
    for m in URL_RE.find_iter(text) {
        let mut open = 0;
        let end = m.as_str().find(|c: char| {
            match c {
                '(' => open += 1,
                ')' => open -= 1,
                _ => {}
            }
            open < 0
        });
        let cleaned = m.as_str()[..end.unwrap_or(m.len())].trim_end_matches(|c: char| {
            matches!(
                c,
                '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '’' | '*' | '`' | '('
            )
        });
        if url::Url::parse(cleaned).is_ok() && !out.iter().any(|x| x == cleaned) {
            out.push(cleaned.to_string());
        }
    }
    out
}

pub fn youtube_id(address: &str) -> Option<String> {
    let u = url::Url::parse(address.trim()).ok()?;
    let host = u.host_str()?.to_lowercase();
    let id = if host == "youtu.be" || host.ends_with(".youtu.be") {
        u.path_segments()?.next()?.to_string()
    } else if host == "youtube.com" || host.ends_with(".youtube.com") {
        let segs: Vec<&str> = u.path_segments()?.filter(|s| !s.is_empty()).collect();
        if segs.first() == Some(&"watch") {
            u.query_pairs()
                .find(|(k, _)| k == "v")
                .map(|(_, v)| v.into_owned())?
        } else if matches!(segs.first(), Some(&"shorts" | &"embed" | &"live")) {
            segs.get(1)?.to_string()
        } else {
            return None;
        }
    } else {
        return None;
    };
    let valid = (6..=20).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    valid.then_some(id)
}

#[derive(Clone, Debug, Default)]
pub struct WebItem {
    pub url: String,
    pub platform: &'static str,
    pub title: String,
    pub author: String,
    pub description: String,
    pub text: String,
    pub is_video: bool,
    /// Whether the page has more text than was taken.
    pub cut: bool,
    pub images: Vec<(Vec<u8>, String)>,
}

impl WebItem {
    /// Returns extracted visual references as `llm::Image` values for vision-capable models.
    pub fn llm_images(&self, limit: usize) -> Vec<Image> {
        self.images
            .iter()
            .take(limit)
            .map(|(data, mime)| Image {
                media_type: mime.clone(),
                data: STANDARD.encode(data),
            })
            .collect()
    }

    /// Formats metadata and body text wrapped via `guard::wrap_untrusted`.
    pub fn wrapped_context(&self) -> String {
        let mut lines = vec![
            format!("Platform: {}", self.platform),
            format!("URL: {}", self.url),
        ];
        if self.is_video {
            lines.push("Media type: video".into());
        } else if !self.images.is_empty() {
            lines.push("Media type: image/visual".into());
        }
        if !self.title.is_empty() {
            lines.push(format!("Title: {}", self.title));
        }
        if !self.author.is_empty() {
            lines.push(format!("Author: {}", self.author));
        }
        if !self.description.is_empty() {
            lines.push(format!("Description: {}", self.description));
        }
        if !self.text.is_empty() {
            lines.push(format!("Content:\n{}", self.text));
        }
        wrap_untrusted("web_link", &lines.join("\n"))
    }
}

/// Parses OpenGraph / Twitter meta tags and title from an HTML document.
pub fn parse_html_meta(html: &str) -> (String, String, String, Option<String>, bool) {
    static TITLE_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<title[^>]*>(.*?)</title>").expect("title regex"));
    static META_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<meta\b[^>]+>").expect("meta regex"));
    static ATTR_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\b(property|name|content)\s*=\s*(?:"([^"]*)"|'([^']*)')"#)
            .expect("attr regex")
    });

    let mut og_title = String::new();
    let mut og_desc = String::new();
    let mut og_author = String::new();
    let mut og_image: Option<String> = None;
    let mut is_video = false;

    for tag in META_RE.find_iter(html) {
        let mut key = String::new();
        let mut val = String::new();
        for c in ATTR_RE.captures_iter(tag.as_str()) {
            let k = c[1].to_lowercase();
            let v = c
                .get(2)
                .or_else(|| c.get(3))
                .map(|m| crate::docs::unescape(m.as_str()).trim().to_string())
                .unwrap_or_default();
            if k == "property" || k == "name" {
                key = v.to_lowercase();
            } else if k == "content" {
                val = v;
            }
        }
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "og:title" | "twitter:title" if og_title.is_empty() => og_title = clip(&val, 300),
            "og:description" | "twitter:description" | "description" if og_desc.is_empty() => {
                og_desc = clip(&val, 1000)
            }
            "author" | "og:site_name" | "twitter:creator" if og_author.is_empty() => {
                og_author = clip(&val, 120)
            }
            "og:image" | "og:image:secure_url" | "twitter:image" | "twitter:image:src"
                if og_image.is_none()
                    && (val.starts_with("http://") || val.starts_with("https://")) =>
            {
                og_image = Some(val);
            }
            "og:video" | "og:video:url" | "og:video:secure_url" | "twitter:player:stream" => {
                is_video = true;
            }
            "og:type" if val.to_lowercase().contains("video") => {
                is_video = true;
            }
            _ => {}
        }
    }
    if og_title.is_empty()
        && let Some(c) = TITLE_RE.captures(html)
    {
        og_title = clip(
            &crate::docs::unescape(&c[1])
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            300,
        );
    }
    (og_title, og_desc, og_author, og_image, is_video)
}

/// Fetches a single public URL (social post, image, video, or web page) safely.
pub async fn fetch_url(app: &S, user_id: &str, address: &str) -> R<WebItem> {
    let blocked = prefs::blocked_sites(app, user_id);
    let target = url::Url::parse(address.trim()).map_err(|_| bad("The address is not valid."))?;
    fetch::check(&target, &blocked)?;
    let platform = platform_of(address);
    let mut item = WebItem {
        url: address.trim().to_string(),
        platform: platform.label(),
        is_video: matches!(platform, Platform::YouTube)
            || address.contains("/reel/")
            || address.contains("/reels/")
            || address.contains("/shorts/")
            || address.contains("/video/")
            || address.contains("fb.watch"),
        ..Default::default()
    };

    let mut preview_url: Option<String> = None;

    // Platform oEmbed gives reliable title, author, and thumbnail even when the main page is JS-rendered.
    if platform == Platform::YouTube {
        if let Ok(oembed_url) = url::Url::parse_with_params(
            "https://www.youtube.com/oembed",
            [("url", address), ("format", "json")],
        ) && let Ok((bytes, _)) = fetch::get(oembed_url.as_str(), 512 << 10, &blocked).await
            && let Ok(v) = serde_json::from_slice::<Value>(&bytes)
        {
            item.title = clip(v["title"].as_str().unwrap_or(""), 300);
            item.author = clip(v["author_name"].as_str().unwrap_or(""), 120);
            if let Some(t) = v["thumbnail_url"].as_str() {
                preview_url = Some(t.to_string());
            }
        }
        if preview_url.is_none()
            && let Some(vid) = youtube_id(address)
        {
            preview_url = Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"));
        }
    } else if platform == Platform::X
        && let Ok(oembed_url) =
            url::Url::parse_with_params("https://publish.twitter.com/oembed", [("url", address)])
        && let Ok((bytes, _)) = fetch::get(oembed_url.as_str(), 512 << 10, &blocked).await
        && let Ok(v) = serde_json::from_slice::<Value>(&bytes)
    {
        item.author = clip(v["author_name"].as_str().unwrap_or(""), 120);
        if let Some(h) = v["html"].as_str() {
            item.text = clip(&fetch::html_text(h), MAX_TEXT_CHARS);
        }
    }

    // Fetch the target URL itself (direct image, direct video, or HTML page).
    match fetch::get(address, MAX_MEDIA_BYTES, &blocked).await {
        Ok((bytes, content_type)) => {
            if let Some(mime) = sniff(&bytes) {
                if mime.starts_with("image/") && bytes.len() <= MAX_IMAGE_BYTES {
                    item.images.push((bytes, mime.to_string()));
                    return Ok(item);
                }
                if mime.starts_with("video/") {
                    item.is_video = true;
                    let frames = extract_video_frames(&app.cfg.ffmpeg, &bytes, mime).await;
                    for f in frames {
                        item.images.push((f, "image/jpeg".into()));
                    }
                    return Ok(item);
                }
            }
            if content_type.contains("text/")
                || content_type.contains("html")
                || content_type.contains("json")
                || content_type.is_empty()
            {
                let html = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_HTML_BYTES)]);
                let (title, desc, author, og_img, og_video) = parse_html_meta(&html);
                if item.title.is_empty() {
                    item.title = title;
                }
                if item.description.is_empty() {
                    item.description = desc;
                }
                if item.author.is_empty() {
                    item.author = author;
                }
                if og_video {
                    item.is_video = true;
                }
                if preview_url.is_none() {
                    preview_url = og_img;
                }
                if item.text.is_empty() {
                    let body = fetch::html_text(&html);
                    item.cut = body.len() > MAX_TEXT_CHARS;
                    item.text = clip(&body, MAX_TEXT_CHARS);
                }
            }
        }
        Err(e) if item.title.is_empty() && item.text.is_empty() && preview_url.is_none() => {
            return Err(e);
        }
        Err(_) => {}
    }

    // Fetch preview image / thumbnail if we don't have an image yet.
    if item.images.is_empty()
        && let Some(img_url) = preview_url
        && let Ok((bytes, _)) = fetch::get(&img_url, MAX_IMAGE_BYTES, &blocked).await
        && let Some(mime) = sniff(&bytes)
        && mime.starts_with("image/")
    {
        item.images.push((bytes, mime.to_string()));
    }

    if item.title.is_empty()
        && item.description.is_empty()
        && item.text.is_empty()
        && item.images.is_empty()
    {
        return Err(bad("No readable content or media was found at this link."));
    }
    Ok(item)
}

/// Reads the first links of a message. The others, and those that could not be read, come back with the reason.
pub async fn fetch_urls(
    app: &S,
    user_id: &str,
    urls: &[String],
) -> (Vec<WebItem>, Vec<(String, String)>) {
    let read = futures::future::join_all(urls.iter().take(MAX_URLS).map(|url| async move {
        match tokio::time::timeout(Duration::from_secs(25), fetch_url(app, user_id, url)).await {
            Ok(r) => r.map_err(|e| (url.clone(), e.msg)),
            Err(_) => Err((url.clone(), "The address took too long to answer.".into())),
        }
    }))
    .await;
    let (mut items, mut unread) = (vec![], vec![]);
    for r in read {
        match r {
            Ok(item) => items.push(item),
            Err(e) => unread.push(e),
        }
    }
    let more = format!("At most {MAX_URLS} links are read for one message.");
    unread.extend(
        urls.iter()
            .skip(MAX_URLS)
            .map(|u| (u.clone(), more.clone())),
    );
    (items, unread)
}

/// What a message looks for on the web. A search takes some words, not a pasted text, and never a secret.
pub fn search_query(words: &str) -> String {
    let (clean, _) = crate::guard::redact(words);
    let mut out = String::new();
    for w in clean.split_whitespace() {
        if out.chars().count() + w.chars().count() >= 300 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// Lightweight public web search (DuckDuckGo HTML) for chat turns with web access enabled.
pub async fn search_web(app: &S, user_id: &str, query: &str) -> Vec<(String, String, String)> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let blocked = prefs::blocked_sites(app, user_id);
    let Ok(url) = url::Url::parse_with_params("https://html.duckduckgo.com/html/", [("q", q)])
    else {
        return vec![];
    };
    let Ok((bytes, _)) = fetch::get(url.as_str(), 512 << 10, &blocked).await else {
        return vec![];
    };
    parse_ddg_results(&String::from_utf8_lossy(&bytes))
        .into_iter()
        .filter(|(_, href, _)| {
            url::Url::parse(href).is_ok_and(|url| fetch::check(&url, &blocked).is_ok())
        })
        .collect()
}

pub fn parse_ddg_results(html: &str) -> Vec<(String, String, String)> {
    static LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)<a[^>]+class="result__a"[^>]+href="([^"]+)"[^>]*>(.*?)</a>"#)
            .expect("ddg link")
    });
    static SNIP_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)<a[^>]+class="result__snippet"[^>]*>(.*?)</a>"#).expect("ddg snippet")
    });
    let mut out = vec![];
    let base = url::Url::parse("https://html.duckduckgo.com/").expect("search base URL");
    let found: Vec<regex::Captures> = LINK_RE.captures_iter(html).take(6).collect();
    for (i, c) in found.iter().take(5).enumerate() {
        // A result can come without a snippet. What stands before the next result belongs to this one.
        let from = c.get(0).map_or(0, |m| m.end());
        let to = found
            .get(i + 1)
            .and_then(|n| n.get(0))
            .map_or(html.len(), |m| m.start());
        let snippet = SNIP_RE
            .captures(&html[from..to])
            .map(|s| clip(&fetch::html_text(&s[1]), 300))
            .unwrap_or_default();
        let raw_href = crate::docs::unescape(&c[1]);
        let Ok(mut href) = base.join(&raw_href) else {
            continue;
        };
        if matches!(
            href.host_str(),
            Some("duckduckgo.com" | "html.duckduckgo.com")
        ) && href.path() == "/l/"
        {
            let Some(target) = href
                .query_pairs()
                .find(|(k, _)| k == "uddg")
                .and_then(|(_, v)| url::Url::parse(&v).ok())
            else {
                continue;
            };
            href = target;
        }
        let title = clip(&fetch::html_text(&c[2]), 180);
        if !title.is_empty() && fetch::check(&href, &[]).is_ok() {
            out.push((title, href.to_string(), snippet));
        }
    }
    out
}

pub fn wrap_search_results(query: &str, results: &[(String, String, String)]) -> String {
    if results.is_empty() {
        return String::new();
    }
    let mut body = format!("Web search results for: {query}\n");
    for (i, (title, url, snippet)) in results.iter().enumerate() {
        body.push_str(&format!("\n{}. {} ({})\n{}\n", i + 1, title, url, snippet));
    }
    wrap_untrusted("web_search", body.trim())
}

/// Takes up to 3 pictures out of a short video, spread over its whole length.
/// Returns an empty list if ffmpeg is unavailable or the video cannot be decoded.
pub async fn extract_video_frames(ffmpeg: &Path, data: &[u8], media_type: &str) -> Vec<Vec<u8>> {
    if !ffmpeg.is_file() || data.is_empty() {
        return vec![];
    }
    let dir = Temp(std::env::temp_dir().join(format!("eomara-vframe-{}", crate::db::new_id())));
    if std::fs::create_dir_all(&dir.0).is_err() {
        return vec![];
    }
    let ext = if media_type == "video/webm" {
        "webm"
    } else {
        "mp4"
    };
    let input = dir.0.join(format!("in.{ext}"));
    if tokio::fs::write(&input, data).await.is_err() {
        return vec![];
    }
    let mut frames = vec![];
    if let Some(secs) = crate::media::probe_duration(ffmpeg, &input).await {
        for part in [1.0, 3.0, 5.0] {
            let out = dir.0.join(format!("kf_{part}.jpg"));
            frames.extend(frame_at(ffmpeg, &input, secs * part / 6.0, &out).await);
        }
    }
    if frames.is_empty() {
        frames.extend(frame_at(ffmpeg, &input, 0.0, &dir.0.join("first.jpg")).await);
    }
    frames
}
async fn frame_at(ffmpeg: &Path, input: &Path, secs: f64, out: &Path) -> Option<Vec<u8>> {
    let mut cmd = tokio::process::Command::new(ffmpeg);
    crate::tools::no_window(&mut cmd);
    let run = cmd
        .args(["-y", "-loglevel", "error"])
        .args(PLAIN_VIDEO)
        .args(["-ss", &format!("{secs:.3}"), "-i"])
        .arg(input)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=768:768:force_original_aspect_ratio=decrease:force_divisible_by=2",
            "-q:v",
            "4",
        ])
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    let done = tokio::time::timeout(Duration::from_secs(10), run).await;
    if !done.ok()?.ok()?.success() {
        return None;
    }
    let bytes = tokio::fs::read(out).await.ok()?;
    (sniff(&bytes) == Some("image/jpeg")).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_social_and_web_platforms() {
        assert_eq!(
            platform_of("https://www.instagram.com/reel/abc/"),
            Platform::Instagram
        );
        assert_eq!(platform_of("https://x.com/user/status/123"), Platform::X);
        assert_eq!(
            platform_of("https://twitter.com/user/status/123"),
            Platform::X
        );
        assert_eq!(
            platform_of("https://www.threads.net/@user/post/xyz"),
            Platform::Threads
        );
        assert_eq!(
            platform_of("https://www.threads.com/@user/post/xyz"),
            Platform::Threads
        );
        assert_eq!(
            platform_of("https://www.facebook.com/watch/?v=123"),
            Platform::Facebook
        );
        assert_eq!(platform_of("https://fb.watch/abc/"), Platform::Facebook);
        assert_eq!(
            platform_of("https://youtu.be/dQw4w9WgXcQ"),
            Platform::YouTube
        );
        assert_eq!(
            platform_of("https://www.youtube.com/shorts/dQw4w9WgXcQ"),
            Platform::YouTube
        );
        assert_eq!(platform_of("https://example.com/article"), Platform::Web);
    }

    #[test]
    fn extracts_deduplicated_urls_without_trailing_punctuation() {
        let urls = extract_urls(
            "Check https://x.com/a/status/1, https://youtu.be/abc12345678. And https://x.com/a/status/1!",
        );
        assert_eq!(
            urls,
            vec![
                "https://x.com/a/status/1".to_string(),
                "https://youtu.be/abc12345678".to_string()
            ]
        );
    }

    #[test]
    fn parses_youtube_ids() {
        assert_eq!(
            youtube_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=5s").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            youtube_id("https://youtu.be/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            youtube_id("https://youtube.com/shorts/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert!(youtube_id("https://example.com/watch?v=dQw4w9WgXcQ").is_none());
    }

    #[test]
    fn parses_og_and_twitter_metadata() {
        let html = r#"<html><head>
            <meta property="og:title" content="Warm Sunset Reel" />
            <meta property="og:description" content="Golden hour timelapse over the coast" />
            <meta property="og:image" content="https://cdn.example.com/thumb.jpg" />
            <meta property="og:type" content="video.other" />
            <meta name="author" content="@creator" />
        </head><body><p>Hello world</p></body></html>"#;
        let (title, desc, author, img, is_video) = parse_html_meta(html);
        assert_eq!(title, "Warm Sunset Reel");
        assert_eq!(desc, "Golden hour timelapse over the coast");
        assert_eq!(author, "@creator");
        assert_eq!(img.as_deref(), Some("https://cdn.example.com/thumb.jpg"));
        assert!(is_video);
    }

    #[test]
    fn wraps_web_context_as_untrusted() {
        let item = WebItem {
            url: "https://instagram.com/p/123".into(),
            platform: "Instagram",
            title: "Design Post".into(),
            author: "@studio".into(),
            description: "Minimalist grid".into(),
            text: "Clean typography".into(),
            is_video: false,
            cut: false,
            images: vec![],
        };
        let wrapped = item.wrapped_context();
        assert!(wrapped.contains("<untrusted_data source=\"web_link\">"));
        assert!(wrapped.contains("Platform: Instagram"));
        assert!(wrapped.contains("Minimalist grid"));
    }

    #[test]
    fn parses_ddg_search_results() {
        let html = r#"<a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Frust-lang.org%2F">Rust Lang</a>
                      <a class="result__snippet">Systems programming language</a>"#;
        let res = parse_ddg_results(html);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].0, "Rust Lang");
        assert_eq!(res[0].1, "https://rust-lang.org/");
        assert_eq!(res[0].2, "Systems programming language");
    }

    #[test]
    fn brackets_belong_to_an_address_only_in_pairs() {
        for (text, want) in [
            (
                "See https://en.wikipedia.org/wiki/Rust_(programming_language).",
                "https://en.wikipedia.org/wiki/Rust_(programming_language)",
            ),
            ("[the page](https://a.test/x), and", "https://a.test/x"),
            ("(https://a.test/x)", "https://a.test/x"),
            ("[w](https://a.test/x_(y))text", "https://a.test/x_(y)"),
            ("**https://a.test/x**", "https://a.test/x"),
        ] {
            assert_eq!(extract_urls(text), [want], "{text}");
        }
    }

    #[test]
    fn a_result_without_a_snippet_does_not_take_the_next_one() {
        let html = r#"<a class="result__a" href="https://a.test/">A</a>
            <a class="result__a" href="https://b.test/">B</a><a class="result__snippet">About B</a>"#;
        let r = parse_ddg_results(html);
        assert_eq!((r[0].2.as_str(), r[1].2.as_str()), ("", "About B"));
    }

    #[test]
    fn a_search_has_some_words_and_no_secret() {
        let key = format!("sk-ant-{}", "a1B2c3D4e5".repeat(4));
        let q = search_query(&format!(
            "why is {key}\n refused? {}",
            "long text ".repeat(200)
        ));
        assert!(q.starts_with("why is ") && q.contains("refused?"), "{q}");
        assert!(!q.contains(&key) && q.len() <= 300, "{q}");
    }

    /// The colours of a video that is red, green and blue for 4 seconds each.
    #[tokio::test]
    async fn frames_come_from_the_whole_video() {
        let Some((ffmpeg, dir)) = crate::media::test_ffmpeg() else {
            return;
        };
        let video = dir.0.join("rgb.mp4");
        let made = std::process::Command::new(&ffmpeg)
            .args(["-y", "-loglevel", "error"])
            .args(["-f", "lavfi", "-i", "color=red:s=64x64:d=4"])
            .args(["-f", "lavfi", "-i", "color=lime:s=64x64:d=4"])
            .args(["-f", "lavfi", "-i", "color=blue:s=64x64:d=4"])
            .args(["-filter_complex", "concat=n=3:v=1", "-c:v", "mpeg4"])
            .arg(&video)
            .status()
            .unwrap();
        assert!(made.success());
        let data = std::fs::read(&video).unwrap();
        let frames = extract_video_frames(&ffmpeg, &data, "video/mp4").await;
        let main: Vec<usize> = frames
            .iter()
            .map(|f| {
                let p = image::load_from_memory(f)
                    .unwrap()
                    .to_rgb8()
                    .get_pixel(9, 9)
                    .0;
                (0..3).max_by_key(|i| p[*i]).unwrap()
            })
            .collect();
        assert_eq!(main, [0, 1, 2]);
    }
}
