//! What people say, and what it is called on the computer: “VS Code” is “Visual Studio Code”, and “argos dot co dot uk” is an address.
use super::desk::plain;
use regex::Regex;
use std::sync::LazyLock;
use url::{Host, Url};

// ---- apps ----
/// Makers that people leave out. Alone they name no app: “Google” is a website, and not Google Chrome.
const MAKERS: &[&str] = &["microsoft", "google", "apple", "mozilla", "adobe"];
/// Other names, without spaces, and what they can stand for. The first that is there counts.
const ALIASES: &[(&[&str], &[&str])] = &[
    (
        &["vscode", "vsc", "code", "visualcode"],
        &["visual studio code", "code", "code oss", "vscodium"],
    ),
    (
        &["settings", "preferences", "systempreferences"],
        &["system settings", "system preferences", "settings"],
    ),
    (&["chrome"], &["google chrome", "chromium"]),
    (
        &["files", "filemanager", "explorer", "fileexplorer"],
        &["files", "finder", "file explorer", "file manager"],
    ),
    (
        &["texteditor", "editor", "notepad"],
        &["text editor", "textedit", "notepad"],
    ),
    (&["calc"], &["calculator"]),
    (&["imessage"], &["messages"]),
];
/// Words for parts of a window. “Open the file” is not about an app that has “file” in its name.
const NO_APP: &[&str] = &[
    "file", "folder", "window", "menu", "page", "tab", "link", "document", "app", "new", "first",
    "last", "next",
];
fn joined(name: &str) -> String {
    let p = plain(name);
    let l: Vec<&str> = p.split(' ').collect();
    match l.split_first() {
        Some((m, rest)) if MAKERS.contains(m) && !rest.is_empty() => rest.concat(),
        _ => l.concat(),
    }
}
/// The app that somebody means, by its own name, by another name, or by a part of it that no other app has.
pub fn app(name: &str, all: &[String]) -> Option<String> {
    let want = plain(name);
    if want.is_empty() {
        return None;
    }
    let exact = |w: &str| all.iter().find(|a| plain(a) == w).cloned();
    if let Some(a) = exact(&want) {
        return Some(a);
    }
    let short = joined(&want);
    let alias = ALIASES.iter().find(|(k, _)| k.contains(&short.as_str()));
    if let Some(a) = alias.and_then(|(_, l)| l.iter().find_map(|w| exact(w))) {
        return Some(a);
    }
    if let Some(a) = all.iter().find(|a| joined(a) == short) {
        return Some(a.clone());
    }
    let words: Vec<&str> = want.split(' ').collect();
    if words
        .iter()
        .all(|w| w.len() < 3 || MAKERS.contains(w) || NO_APP.contains(w))
    {
        return None;
    }
    let mut hits: Vec<&String> = all
        .iter()
        .filter(|a| {
            let a = plain(a);
            words.iter().all(|w| a.split(' ').any(|x| x == *w))
        })
        .collect();
    hits.sort();
    hits.dedup();
    match hits[..] {
        [one] => Some(one.clone()),
        _ => None, // the person has to say which
    }
}

// ---- browsers ----
const BROWSERS: &str = "google chrome|chrome|safari|mozilla firefox|firefox|microsoft edge|edge|brave browser|brave|arc|opera|vivaldi|chromium";
/// Whether an app is a browser, by its full name.
pub fn is_browser(app: &str) -> bool {
    let p = plain(app);
    p == "browser" || BROWSERS.split('|').any(|b| b == p)
}

// ---- websites ----
/// Endings that are a kind of file more often than a website, when nothing else says that a website is meant.
const FILES: &[&str] = &[
    "app", "md", "sh", "py", "rs", "zip", "mov", "pl", "ps", "cc", "so", "txt", "pdf", "doc",
    "docx", "xls", "xlsx", "ppt", "pptx", "csv", "json", "js", "ts", "tsx", "jsx", "html", "htm",
    "css", "xml", "yml", "yaml", "toml", "png", "jpg", "jpeg", "gif", "svg", "mp3", "mp4", "exe",
    "dmg", "pages", "numbers", "key",
];
/// Names that belong to this computer or its network, and never to a public website.
const INSIDE: &[&str] = &[
    "local",
    "localhost",
    "internal",
    "intranet",
    "lan",
    "home",
    "corp",
    "private",
    "test",
    "invalid",
    "arpa",
    "onion",
];
/// The address of a public website, in one form. Numbers, ports, passwords and names of the own network are none.
/// `sure` says that a website is meant, so that “readme.md” can be one.
pub fn address(text: &str, sure: bool) -> Option<String> {
    let t = text
        .trim()
        .trim_matches(['"', '“', '”', '\'', ',', '.', '!', '?', ' ']);
    if t.is_empty() || t.len() > 300 || t.contains(char::is_whitespace) {
        return None;
    }
    let low = t.to_lowercase();
    let with = low.starts_with("https://") || low.starts_with("http://");
    if !with && t.contains("://") {
        return None;
    }
    let u = Url::parse(&if with {
        t.to_string()
    } else {
        format!("https://{t}")
    })
    .ok()?;
    if !u.username().is_empty() || u.password().is_some() || u.port().is_some() {
        return None;
    }
    let Some(Host::Domain(host)) = u.host() else {
        return None;
    };
    let labels: Vec<&str> = host.trim_end_matches('.').split('.').collect();
    let end = labels.last()?;
    if labels.len() < 2
        || labels.iter().any(|l| l.is_empty())
        || INSIDE.contains(end)
        || end.len() < 2
        || !(end.starts_with("xn--") || end.chars().all(|c| c.is_ascii_alphabetic()))
    {
        return None;
    }
    if !sure && !with && labels.len() == 2 && FILES.contains(end) {
        return None;
    }
    let bare = u.path() == "/" && u.query().is_none() && u.fragment().is_none();
    Some(if bare {
        u.as_str().trim_end_matches('/').to_string()
    } else {
        u.to_string()
    })
}
/// The address as a person reads it. Without encryption it says so.
pub fn short(url: &str) -> &str {
    url.strip_prefix("https://").unwrap_or(url)
}
fn core(url: &str) -> &str {
    let t = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    t.strip_prefix("www.").unwrap_or(t)
}
/// “argos dot co dot uk” as Whisper sometimes writes it.
fn dotted(text: &str) -> String {
    static DOT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(\w)\s+dot\s+(\w)").expect("pattern"));
    // Neighbours share a letter only when a name has one letter, so twice is enough.
    let once = DOT.replace_all(text, "$1.$2");
    DOT.replace_all(&once, "$1.$2").into_owned()
}
/// How sure it is that a person meant this address.
#[derive(Debug, PartialEq)]
pub enum Meant {
    /// They said exactly this address.
    Named,
    /// They said the name of the website, and the address is its plain front page.
    Known,
    No,
}
pub fn meant(url: &str, goal: &str) -> Meant {
    let goal = dotted(goal);
    let said = |t: &str| address(t, true).is_some_and(|a| core(&a) == core(url));
    if goal.split_whitespace().any(said) {
        return Meant::Named;
    }
    const ENDS: &[&str] = &[
        "com", "org", "net", "co.uk", "org.uk", "ac.uk", "gov.uk", "uk", "gov", "edu", "de", "fr",
        "es", "it", "nl", "ie", "in", "co.in", "eu", "ca", "com.au", "io", "ai", "tv",
    ];
    let Some((name, end)) = core(url).split_once('.') else {
        return Meant::No;
    };
    let words = plain(&goal);
    let words: Vec<&str> = words.split(' ').collect();
    let known = name.len() > 2
        && ENDS.contains(&end)
        && (words.contains(&name) || words.windows(2).any(|w| w.concat() == name));
    if known { Meant::Known } else { Meant::No }
}

/// A website that somebody asked for, and nothing else: the address, and the browser if they named one.
pub fn site(goal: &str) -> Option<(String, Option<String>)> {
    static POLITE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^\s*(?:(?:please|can\s+you|could\s+you|would\s+you)\s+)*").expect("p")
    });
    static FIRST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)^(?:open|launch|start|switch\s+to|use)\s+(?:up\s+)?(?:the\s+|my\s+|a\s+)?({BROWSERS}|web\s+browser|browser)(?:\s+browser|\s+app)?\s*(?:,\s*)?(?:and\s+then|and|then|to)?\s+(.+)$"
        ))
        .expect("pattern")
    });
    static TAIL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)\s+(?:(?:in|on|with|using|via)\s+(?:the\s+|my\s+|a\s+)?(?:new\s+)?(?:({BROWSERS})|tab|window|web\s+browser|browser)(?:\s+browser)?|and\s+(?:the\s+)?browser)$"
        ))
        .expect("pattern")
    });
    static GO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:open|launch|start|load|visit|go\s+to|browse\s+to|navigate\s+to|take\s+me\s+to|show\s+me)\s+(?:up\s+)?(?:the\s+)?((?:web\s*)?(?:site|page)\s+|address\s+|url\s+)?(\S+?)(\s+(?:web\s*)?(?:site|page))?$").expect("pattern")
    });
    static FIND: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:(google)\s+|(?:search|look)\s+(?:(on\s+google|google|the\s+web|the\s+internet|online|the\s+net)\s+)?for\s+)(.+?)(\s+(?:on|with|in)\s+(?:google|the\s+web|the\s+internet)|\s+online)?$").expect("pattern")
    });
    // Whisper hears “open Argos.co.uk in browser” as “OpenArgos.co.uk and browser”. OpenAI.com stays whole.
    static GLUED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(Open|Visit)([A-Z][a-z]\S*\.)").expect("pattern"));
    // What comes after a search is more than a search.
    static MORE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:and|then)\s+(?:then\s+)?(?:open|click|press|tap|choose|select|pick|buy|add|read|tell|show|write|copy|save|send|go|give|summari[sz]e)\b").expect("pattern")
    });
    let clean = |t: &str| {
        let t = t.trim().trim_end_matches(['.', '!', '?']).trim_end();
        let polite = t.to_lowercase().ends_with(" please");
        if polite { &t[..t.len() - 7] } else { t }
            .trim_end_matches([',', ' '])
            .to_string()
    };
    let t = clean(&POLITE.replace(goal, ""));
    let t = dotted(&GLUED.replace(&t, "$1 $2"));
    let (mut t, mut browser, mut web) = (t, None, false);
    let own = |b: &str| (!plain(b).ends_with("browser")).then(|| plain(b));
    let begun = FIRST
        .captures(&t)
        .map(|c| (own(&c[1]), c[2].trim().to_string()));
    if let Some((b, rest)) = begun {
        (browser, t, web) = (b, rest, true);
    }
    while let Some((at, b)) = TAIL
        .captures(&t)
        .and_then(|c| Some((c.get(0)?.start(), c.get(1).map(|b| plain(b.as_str())))))
    {
        browser = browser.or(b);
        web = true;
        t.truncate(at);
    }
    if let Some(c) = GO.captures(&t) {
        let sure = web || c.get(1).is_some() || c.get(3).is_some();
        return address(&c[2], sure).map(|a| (a, browser));
    }
    let c = FIND.captures(&t)?;
    let online = web || c.get(1).or(c.get(2)).or(c.get(4)).is_some();
    let what = c[3].trim();
    if !online || MORE.is_match(what) || is_browser(what) || what.chars().count() > 200 {
        return None;
    }
    let q: String = url::form_urlencoded::byte_serialize(what.as_bytes()).collect();
    Some((format!("https://www.google.com/search?q={q}"), browser))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mac() -> Vec<String> {
        [
            "Visual Studio Code",
            "Google Chrome",
            "Google Chat",
            "Microsoft Word",
            "Microsoft OneNote",
            "System Settings",
            "TextEdit",
            "Notes",
            "WhatsApp",
            "File Merge",
            "GitHub Desktop",
            "Docker Desktop",
        ]
        .map(String::from)
        .into()
    }
    #[test]
    fn an_app_is_found_by_what_people_call_it() {
        for (said, is) in [
            ("VS Code", "Visual Studio Code"),
            ("V.S. Code", "Visual Studio Code"),
            ("vscode", "Visual Studio Code"),
            ("Chrome", "Google Chrome"),
            ("word", "Microsoft Word"),
            ("one note", "Microsoft OneNote"),
            ("text edit", "TextEdit"),
            ("What's App", "WhatsApp"),
            ("settings", "System Settings"),
            ("GitHub", "GitHub Desktop"),
            ("notes", "Notes"),
        ] {
            assert_eq!(app(said, &mac()).as_deref(), Some(is), "{said}");
        }
        // More than one, only the maker, or a part of a window: nobody guesses.
        for t in [
            "desktop",
            "Google",
            "file",
            "the first mail",
            "Code Red",
            "",
        ] {
            assert_eq!(app(t, &mac()), None, "{t}");
        }
    }
    #[test]
    fn a_website_is_understood() {
        let y = |t: &str, u: &str, b: Option<&str>| {
            assert_eq!(site(t), Some((u.into(), b.map(String::from))), "{t}")
        };
        let argos = "https://argos.co.uk";
        y(
            "Open argos.co.uk in browser on Chrome.",
            argos,
            Some("chrome"),
        );
        y(
            "please open argos.co.uk in a new tab in Safari",
            argos,
            Some("safari"),
        );
        y(
            "OpenArgos.co.uk and browser on Chrome.",
            argos,
            Some("chrome"),
        );
        y("Go to argos dot co dot uk.", argos, None);
        y("Open the website Argos.co.uk please.", argos, None);
        y("Open Chrome and go to argos.co.uk", argos, Some("chrome"));
        y("open my browser, then open argos.co.uk", argos, None);
        y(
            "visit http://example.org/a?b=1",
            "http://example.org/a?b=1",
            None,
        );
        y(
            "Google red kettles",
            "https://www.google.com/search?q=red+kettles",
            None,
        );
        y(
            "Open Firefox and search for tea & milk",
            "https://www.google.com/search?q=tea+%26+milk",
            Some("firefox"),
        );
        for t in [
            "Open Chrome",
            "Open Google Chrome",
            "Google Chrome",
            "Open Notes",
            "Open TextEdit.app",
            "open report.pdf",
            "Search for milk",
            "Go to sleep",
            "Open argos.co.uk and buy a kettle",
            "Google kettles and open the first result",
            "Open localhost:5310",
            "OpenAI.com",
            "Open Argos in Chrome",
        ] {
            assert_eq!(site(t), None, "{t}");
        }
    }
    #[test]
    fn only_public_websites_have_an_address() {
        for bad in [
            "localhost",
            "http://localhost:5310/app",
            "127.0.0.1",
            "http://2130706433",
            "[::1]",
            "my-mac.local",
            "router.lan",
            "example.org:8080",
            "https://ann:secret@example.org",
            "https://bank.com@evil.org",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "chrome://settings",
            "-a",
            "word",
        ] {
            assert_eq!(address(bad, true), None, "{bad}");
        }
        assert_eq!(address("README.md", false), None);
        assert_eq!(
            address("Example.ORG/", false).as_deref(),
            Some("https://example.org")
        );
    }
    #[test]
    fn an_address_counts_as_meant_only_when_it_was_said() {
        let m = |u: &str, g: &str| meant(u, g);
        assert_eq!(
            m("https://www.argos.co.uk", "Open argos dot co dot uk now"),
            Meant::Named
        );
        assert_eq!(m("https://youtube.com", "open YouTube"), Meant::Known);
        assert_eq!(m("https://youtube.com", "open you tube"), Meant::Known);
        for (u, g) in [
            ("https://argos.co.uk/?q=secret", "open argos.co.uk"),
            ("https://youtube.com/x", "open YouTube"),
            ("https://youtube.evil.com", "open YouTube"),
            ("https://secret.youtube.com", "open YouTube"),
            ("https://evil.org", "open YouTube"),
        ] {
            assert_eq!(m(u, g), Meant::No, "{u}");
        }
    }
}
