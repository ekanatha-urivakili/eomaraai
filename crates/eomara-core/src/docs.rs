//! Reads the text of a document. PDF and Office files are parsed in a thread that may fail without harm.
//!
//! A page that is only a picture has no text here. It is named in `unread`, and `reader.rs` lets a model look at it.
use crate::{
    err::{R, bad},
    pages,
};
use regex::Regex;
use std::{
    collections::HashMap,
    io::{Cursor, Read},
    sync::LazyLock,
};

/// A file as it is sent to `POST /api/files`.
pub fn as_base64(b: &[u8]) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b)
}
pub const MAX_FILE: usize = 20 << 20;
pub const MAX_TEXT: usize = 2_000_000;
/// Stands in the text for a page that nobody has read yet.
pub const UNREAD: &str = "[This page is a picture. Its text has not been read.]";
const UNKNOWN: &str = "This kind of file cannot be read. Use text, PDF, Word, Excel, PowerPoint, OpenDocument, EPUB or RTF.";

#[derive(Debug, Default, Clone)]
pub struct Doc {
    pub text: String,
    /// Whether some of the text was left out.
    pub cut: bool,
    pub media: &'static str,
    /// The places that are pictures, as they stand in the text: `page 3`, `slide 2` or `picture 1`.
    pub unread: Vec<String>,
}
impl Doc {
    /// The text alone, for a use that has no model at hand. Fails when all of it is pictures.
    pub fn only_text(&self) -> R<String> {
        let mut text = self.text.clone();
        for u in &self.unread {
            text = text.replacen(&format!("[{u}]\n{UNREAD}\n"), "", 1);
        }
        if text.trim().is_empty() {
            return Err(bad(
                "Its pages are pictures without text. Attach it to a chat, which reads them with a model that sees.",
            ));
        }
        Ok(text)
    }
}
/// Puts what was read in the place of a picture.
pub fn fill(text: &str, place: &str, read: &str) -> String {
    text.replacen(
        &format!("[{place}]\n{UNREAD}"),
        &format!("[{place}]\n{}", read.trim()),
        1,
    )
}

pub fn ext_of(name: &str) -> String {
    name.rsplit_once('.')
        .map(|x| x.1.to_lowercase())
        .unwrap_or_default()
}

/// The text of a file, and which parts of it are pictures.
pub async fn read(name: &str, data: Vec<u8>) -> R<Doc> {
    if data.is_empty() {
        return Err(bad("The file is empty."));
    }
    if data.len() > MAX_FILE {
        return Err(bad("A file can have at most 20 MB."));
    }
    let ext = ext_of(name);
    let job = tokio::task::spawn_blocking(move || parse(&ext, data));
    let mut doc = tokio::time::timeout(std::time::Duration::from_secs(60), job)
        .await
        .map_err(|_| bad("The file took too long to read."))?
        .map_err(|_| bad("The file is damaged and cannot be read."))??;
    if doc.text.trim().is_empty() {
        return Err(bad("There is nothing to read in this file."));
    }
    if doc.text.len() > MAX_TEXT {
        doc.text.truncate(doc.text.floor_char_boundary(MAX_TEXT));
        doc.cut = true;
        let text = &doc.text;
        doc.unread
            .retain(|u| text.contains(&format!("[{u}]\n{UNREAD}")));
    }
    Ok(doc)
}
fn parse(ext: &str, data: Vec<u8>) -> R<Doc> {
    if data.starts_with(b"%PDF") {
        return pdf(data);
    }
    if data.starts_with(b"PK\x03\x04") {
        return office(ext, data);
    }
    if let Some(media) = crate::data::sniff(&data).filter(|m| m.starts_with("image/")) {
        if pages::picture(&data, 64).is_none() {
            return Err(bad("The picture is damaged and cannot be read."));
        }
        return Ok(Doc {
            text: format!("[picture 1]\n{UNREAD}\n"),
            media,
            unread: vec!["picture 1".into()],
            ..Default::default()
        });
    }
    if data.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
        return Err(bad(
            "This is a file of an old Office version. Save it as .docx, .xlsx or .pptx, or as a PDF.",
        ));
    }
    if data.contains(&0) {
        return Err(bad(UNKNOWN));
    }
    if data.starts_with(b"{\\rtf") {
        return Ok(Doc {
            text: rtf(&data),
            media: "application/rtf",
            ..Default::default()
        });
    }
    let t = String::from_utf8(data)
        .unwrap_or_else(|e| e.as_bytes().iter().map(|b| *b as char).collect());
    Ok(Doc {
        text: t.trim_start_matches('\u{feff}').to_string(),
        media: match ext {
            "md" => "text/markdown",
            "csv" => "text/csv",
            "json" => "application/json",
            _ => "text/plain",
        },
        ..Default::default()
    })
}

/// Whether the text of a page can be used. Some files have text whose letters nobody can tell apart.
fn usable(text: &str) -> bool {
    let (mut all, mut odd) = (0, 0);
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        all += 1;
        if c == '\u{fffd}' || c.is_control() || ('\u{e000}'..='\u{f8ff}').contains(&c) {
            odd += 1;
        }
    }
    all > 0 && odd * 3 < all
}
fn pdf(data: Vec<u8>) -> R<Doc> {
    // It can fail on a file that can still be drawn.
    let found = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(&data))
        .ok()
        .and_then(Result::ok);
    let total = pages::count(&data).max(found.as_ref().map_or(0, Vec::len));
    if total == 0 {
        return Err(bad(
            "The PDF cannot be read. It may be protected or damaged.",
        ));
    }
    let count = total.min(2000);
    let texts: Vec<String> = (0..count)
        .map(|i| {
            found
                .as_ref()
                .and_then(|f| f.get(i))
                .map(|t| t.trim().to_string())
                .filter(|t| usable(t))
                .unwrap_or_default()
        })
        .collect();
    let letters = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count();
    let few: Vec<usize> = (0..count).filter(|i| letters(&texts[*i]) < 12).collect();
    let drawn = pages::drawn(&data, &few);
    let mut doc = Doc {
        media: "application/pdf",
        cut: total > count,
        ..Default::default()
    };
    for (i, t) in texts.iter().enumerate() {
        let place = format!("page {}", i + 1);
        let seen = drawn.get(&i).copied().unwrap_or_default();
        // A heading alone on a page is no picture, and neither is an empty page.
        let picture = few.contains(&i)
            && if letters(t) == 0 {
                seen.pictures + seen.shapes > 0
            } else {
                seen.pictures > 0 || seen.shapes > 40
            };
        let body = if picture { UNREAD } else { t.as_str() };
        if body.is_empty() {
            continue;
        }
        if !doc.text.is_empty() {
            doc.text.push('\n');
        }
        doc.text.push_str(&format!("[{place}]\n{body}\n"));
        if picture {
            doc.unread.push(place);
        }
    }
    Ok(doc)
}

// ---- Office ----
/// The parts of an Office file. A small archive can hold a very large file, so all of it together has a limit.
pub struct Parts {
    zip: zip::ZipArchive<Cursor<Vec<u8>>>,
    left: u64,
    pub names: Vec<String>,
}
impl Parts {
    pub fn open(data: Vec<u8>) -> Option<Self> {
        let zip = zip::ZipArchive::new(Cursor::new(data)).ok()?;
        let mut names: Vec<String> = zip
            .file_names()
            .take(10_000)
            .filter_map(|n| n.ok())
            .map(|n| n.to_string())
            .collect();
        names.sort_by(|a, b| (a.len(), a.as_str()).cmp(&(b.len(), b.as_str()))); // slide2 comes before slide10
        Some(Self {
            zip,
            left: 64 << 20,
            names,
        })
    }
    pub fn bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        let mut out = vec![];
        let f = self.zip.by_name(name).ok()?;
        f.take(self.left).read_to_end(&mut out).ok()?;
        self.left = self.left.saturating_sub(out.len() as u64);
        Some(out)
    }
    pub fn xml(&mut self, name: &str) -> String {
        self.bytes(name)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default()
    }
    pub fn like(&self, start: &str, end: &str) -> Vec<String> {
        self.names
            .iter()
            .filter(|n| n.starts_with(start) && n.ends_with(end))
            .cloned()
            .collect()
    }
    /// The pictures of one slide, or all of a Word file.
    pub fn pictures(&mut self, place: &str) -> Vec<Vec<u8>> {
        let Some((kind, n)) = place.split_once(' ') else {
            return vec![];
        };
        let n: usize = n.parse().unwrap_or(0);
        let names = if kind == "slide" {
            let rels = self.xml(&format!("ppt/slides/_rels/slide{n}.xml.rels"));
            TARGET
                .captures_iter(&rels)
                .map(|c| format!("ppt/{}", c[1].trim_start_matches("../")))
                .filter(|t| t.starts_with("ppt/media/"))
                .collect()
        } else {
            let all = self.like("word/media/", "");
            all.get(n.wrapping_sub(1)).cloned().into_iter().collect()
        };
        let mut names: Vec<String> = names;
        names.dedup();
        names.iter().take(6).filter_map(|n| self.bytes(n)).collect()
    }
}
static TARGET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"Target="([^"]+)""#).expect("pattern"));

fn office(ext: &str, data: Vec<u8>) -> R<Doc> {
    let mut z = Parts::open(data).ok_or_else(|| bad("The file is damaged and cannot be read."))?;
    let has = |z: &Parts, n: &str| z.names.iter().any(|x| x == n);
    let mut doc = Doc::default();
    if ext == "docx" || has(&z, "word/document.xml") {
        doc.media = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
        doc.text = word(&z.xml("word/document.xml"));
        if doc.text.chars().filter(|c| c.is_alphanumeric()).count() < 12 {
            for i in 1..=z.like("word/media/", "").len().min(100) {
                let place = format!("picture {i}");
                doc.text.push_str(&format!("\n[{place}]\n{UNREAD}\n"));
                doc.unread.push(place);
            }
        }
    } else if ext == "pptx" || has(&z, "ppt/presentation.xml") {
        doc.media = "application/vnd.openxmlformats-officedocument.presentationml.presentation";
        for name in z.like("ppt/slides/slide", ".xml") {
            let place = name
                .trim_start_matches("ppt/slides/slide")
                .trim_end_matches(".xml");
            let place = format!("slide {place}");
            let text = strip_xml(&z.xml(&name));
            let picture = text.trim().is_empty() && !z.pictures(&place).is_empty();
            let body = if picture { UNREAD } else { text.trim() };
            if body.is_empty() {
                continue;
            }
            doc.text.push_str(&format!("[{place}]\n{body}\n\n"));
            if picture {
                doc.unread.push(place);
            }
            if doc.text.len() > MAX_TEXT || z.left == 0 {
                doc.cut = true;
                break;
            }
        }
    } else if ext == "xlsx" || has(&z, "xl/workbook.xml") {
        doc.media = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
        doc.text = sheets(&mut z);
    } else if has(&z, "content.xml") {
        doc.media = "application/vnd.oasis.opendocument.text";
        doc.text = strip_xml(&z.xml("content.xml"));
    } else if has(&z, "META-INF/container.xml") {
        doc.media = "application/epub+zip";
        for name in z.names.clone() {
            if doc.text.len() > MAX_TEXT || z.left == 0 {
                doc.cut = true;
                break;
            }
            if [".xhtml", ".html", ".htm"]
                .iter()
                .any(|e| name.ends_with(e))
            {
                doc.text.push_str(strip_xml(&z.xml(&name)).trim());
                doc.text.push_str("\n\n");
            }
        }
    } else {
        return Err(bad(UNKNOWN));
    }
    doc.cut |= z.left == 0;
    Ok(doc)
}

/// A Word document as Markdown: headings, lists and tables keep their form.
fn word(xml: &str) -> String {
    static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)<w:tr[ >].*?</w:tr>|<w:p(?: [^>]*)?/>|<w:p[ >].*?</w:p>").expect("pattern")
    });
    static CELL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<w:tc[ >].*?</w:tc>").expect("pattern"));
    static STYLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<w:pStyle w:val="([^"]+)""#).expect("pattern"));
    let mut out = String::new();
    let mut row = 0;
    for b in BLOCK.find_iter(xml) {
        let b = b.as_str();
        if b.starts_with("<w:tr") {
            let cells: Vec<String> = CELL
                .find_iter(b)
                .map(|c| cell(&strip_xml(c.as_str())))
                .collect();
            line(&mut out, &cells, row == 0);
            row += 1;
            continue;
        }
        row = 0;
        let text = strip_xml(b);
        let text = text.trim_end_matches('\n');
        let style = STYLE.captures(b).map_or("", |c| c.get(1).unwrap().as_str());
        let level = match style.strip_prefix("Heading") {
            Some(n) => n.parse::<usize>().unwrap_or(0).min(6),
            None => usize::from(style == "Title"),
        };
        if !text.trim().is_empty() {
            if level > 0 {
                out.push_str(&"#".repeat(level));
                out.push(' ');
            } else if b.contains("<w:numPr>") {
                out.push_str("- ");
            }
        }
        out.push_str(text);
        out.push('\n');
    }
    out
}
fn cell(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}
fn line(out: &mut String, cells: &[String], first: bool) {
    out.push_str(&format!("| {} |\n", cells.join(" | ")));
    if first {
        out.push_str(&format!("|{}\n", " --- |".repeat(cells.len().max(1))));
    }
}

/// Every sheet as a table, with its numbers and dates.
fn sheets(z: &mut Parts) -> String {
    static SHEET: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<sheet [^>]*>").expect("pattern"));
    static REL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<Relationship [^>]*>").expect("pattern"));
    static ROW: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<row[ >].*?</row>").expect("pattern"));
    static CELL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<c( [^>]*?)?(?:/>|>(.*?)</c>)").expect("pattern"));
    static VALUE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<v[^>]*>(.*?)</v>").expect("pattern"));
    static ITEM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<si>(.*?)</si>|<si/>").expect("pattern"));
    let shared: Vec<String> = {
        let xml = z.xml("xl/sharedStrings.xml");
        ITEM.captures_iter(&xml)
            .map(|c| cell(&strip_xml(c.get(1).map_or("", |m| m.as_str()))))
            .collect()
    };
    let dates = date_styles(&z.xml("xl/styles.xml"));
    let book = z.xml("xl/workbook.xml");
    let from = if book.contains("date1904=\"1\"") {
        1462.0
    } else {
        0.0
    };
    let rels = z.xml("xl/_rels/workbook.xml.rels");
    let target: HashMap<String, String> = REL
        .find_iter(&rels)
        .filter_map(|r| Some((attr(r.as_str(), "Id")?, attr(r.as_str(), "Target")?)))
        .collect();
    let mut list: Vec<(String, String)> = SHEET
        .find_iter(&book)
        .filter_map(|s| {
            let to = target.get(&attr(s.as_str(), "r:id")?)?;
            let path = match to.strip_prefix('/') {
                Some(p) => p.to_string(),
                None => format!("xl/{to}"),
            };
            Some((unescape(&attr(s.as_str(), "name")?), path))
        })
        .collect();
    if list.is_empty() {
        let found = z.like("xl/worksheets/sheet", ".xml");
        list = (1..).map(|i| format!("Sheet {i}")).zip(found).collect();
    }
    let mut out = String::new();
    for (name, path) in list {
        let xml = z.xml(&path);
        out.push_str(&format!("## {name}\n\n"));
        let mut first = true;
        for r in ROW.find_iter(&xml) {
            let mut cells: Vec<String> = vec![];
            for c in CELL.captures_iter(r.as_str()) {
                let own = c.get(1).map_or("", |m| m.as_str());
                let body = c.get(2).map_or("", |m| m.as_str());
                let at = attr(own, "r").map_or(cells.len(), |r| column(&r));
                if at >= 512 {
                    continue; // nobody fills so many, and one lonely cell must not make a row of that length
                }
                let raw = VALUE
                    .captures(body)
                    .map_or(String::new(), |v| unescape(&v[1]));
                let value = match attr(own, "t").as_deref() {
                    Some("s") => raw
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| shared.get(i).cloned())
                        .unwrap_or_default(),
                    Some("inlineStr") => cell(&strip_xml(body)),
                    Some("b") => if raw == "1" { "TRUE" } else { "FALSE" }.into(),
                    Some(_) => cell(&raw),
                    None => {
                        let day = attr(own, "s")
                            .and_then(|s| s.parse::<usize>().ok())
                            .is_some_and(|s| dates.get(s) == Some(&true));
                        raw.parse::<f64>()
                            .ok()
                            .filter(|_| day)
                            .and_then(|n| date(n + from))
                            .unwrap_or(raw)
                    }
                };
                if cells.len() <= at {
                    cells.resize(at + 1, String::new());
                }
                cells[at] = value;
            }
            if cells.iter().all(String::is_empty) {
                continue;
            }
            line(&mut out, &cells, first);
            first = false;
            if out.len() > MAX_TEXT {
                return out;
            }
        }
        out.push('\n');
    }
    out
}
fn attr(tag: &str, name: &str) -> Option<String> {
    let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let rest = &tag[from..];
    Some(rest[..rest.find('"')?].to_string())
}
/// The column of a cell such as `AB12`, from 0.
fn column(place: &str) -> usize {
    place
        .bytes()
        .take_while(u8::is_ascii_uppercase)
        .take(4)
        .fold(0usize, |n, b| n * 26 + usize::from(b - b'A') + 1)
        .saturating_sub(1)
}
/// For each style of a cell, whether it shows a date.
fn date_styles(xml: &str) -> Vec<bool> {
    static FORMAT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<numFmt [^>]*>").expect("pattern"));
    static XF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<xf [^>]*>").expect("pattern"));
    static LITERAL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""[^"]*"|\[[^\]]*\]|\\."#).expect("pattern"));
    let own: HashMap<String, bool> = FORMAT
        .find_iter(xml)
        .filter_map(|f| {
            let code = unescape(&attr(f.as_str(), "formatCode")?).to_lowercase();
            let code = LITERAL.replace_all(&code, "");
            Some((
                attr(f.as_str(), "numFmtId")?,
                code.contains('y') || code.contains('d'),
            ))
        })
        .collect();
    let Some(from) = xml.find("<cellXfs") else {
        return vec![];
    };
    let end = xml[from..]
        .find("</cellXfs>")
        .map_or(xml.len(), |e| from + e);
    XF.find_iter(&xml[from..end])
        .map(|x| {
            attr(x.as_str(), "numFmtId").is_some_and(|id| {
                own.get(&id).copied().unwrap_or(matches!(
                    id.parse::<u32>(),
                    Ok(14..=17 | 22 | 27..=31 | 36 | 50..=58)
                ))
            })
        })
        .collect()
}
fn date(serial: f64) -> Option<String> {
    if !(1.0..2_958_466.0).contains(&serial) {
        return None;
    }
    let start = chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?.and_hms_opt(0, 0, 0)?;
    let t = start + chrono::Duration::seconds((serial * 86400.0).round() as i64);
    Some(
        t.format(if serial.fract() == 0.0 {
            "%Y-%m-%d"
        } else {
            "%Y-%m-%d %H:%M"
        })
        .to_string(),
    )
}

/// The text of an RTF file, as TextEdit writes it.
fn rtf(data: &[u8]) -> String {
    const HIDDEN: [&str; 9] = [
        "fonttbl",
        "colortbl",
        "stylesheet",
        "info",
        "pict",
        "expandedcolortbl",
        "listtable",
        "listoverridetable",
        "themedata",
    ];
    let mut out = String::new();
    let mut open: Vec<bool> = vec![false]; // whether each open group is hidden
    let mut skip = 0; // signs that stand in for a letter that came before
    let mut i = 0;
    while i < data.len() {
        let hidden = *open.last().unwrap_or(&false);
        match data[i] {
            b'{' => open.push(hidden),
            b'}' => {
                open.pop();
            }
            b'\\' if i + 1 < data.len() => {
                i += 1;
                let c = data[i];
                if c == b'\'' {
                    let hex = data
                        .get(i + 1..i + 3)
                        .and_then(|h| std::str::from_utf8(h).ok())
                        .and_then(|h| u8::from_str_radix(h, 16).ok());
                    i += 2;
                    if skip > 0 {
                        skip -= 1;
                    } else if let Some(b) = hex.filter(|_| !hidden) {
                        out.push(match b {
                            0x91 | 0x92 => '\'',
                            0x93 | 0x94 => '"',
                            0x95 => '•',
                            0x96 | 0x97 => '–',
                            0x80 => '€',
                            _ => b as char,
                        });
                    }
                } else if c == b'*' {
                    if let Some(g) = open.last_mut() {
                        *g = true;
                    }
                } else if !c.is_ascii_alphabetic() {
                    if !hidden {
                        match c {
                            b'\n' | b'\r' => out.push('\n'),
                            b'~' => out.push(' '),
                            b'\\' | b'{' | b'}' => out.push(c as char),
                            _ => {}
                        }
                    }
                } else {
                    let from = i;
                    while i < data.len() && data[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = std::str::from_utf8(&data[from..i]).unwrap_or("");
                    let at = i;
                    while i < data.len()
                        && (data[i].is_ascii_digit() || (i == at && data[i] == b'-'))
                    {
                        i += 1;
                    }
                    let n: i32 = std::str::from_utf8(&data[at..i])
                        .ok()
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0);
                    if data.get(i) != Some(&b' ') {
                        i -= 1; // a space only ends the word
                    }
                    if HIDDEN.contains(&word) {
                        if let Some(g) = open.last_mut() {
                            *g = true;
                        }
                    } else if !hidden {
                        match word {
                            "par" | "line" | "row" => out.push('\n'),
                            "tab" | "cell" => out.push('\t'),
                            "u" => {
                                let code = if n < 0 { n + 65536 } else { n } as u32;
                                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                                skip = 1;
                            }
                            _ => {}
                        }
                    }
                }
            }
            b'\n' | b'\r' => {}
            b if !hidden => {
                if skip > 0 {
                    skip -= 1;
                } else {
                    out.push(b as char);
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

pub fn strip_xml(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(e) = rest.find('>') else { break };
        let tag = &rest[1..e];
        if [
            "/w:p", "/a:p", "w:br", "w:br/", "/w:tr", "a:br/", "/text:p", "/text:h", "/p", "/li",
            "/h1", "/h2", "/h3", "/h4", "/div", "/tr", "br/",
        ]
        .contains(&tag)
        {
            out.push('\n');
        } else if tag.starts_with("w:tab") || ["/w:tc", "/td", "/table:table-cell"].contains(&tag) {
            out.push('\t');
        }
        rest = &rest[e + 1..];
    }
    unescape(&out)
}
pub fn unescape(s: &str) -> String {
    static NUMBER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"&#(?:x([0-9a-fA-F]{1,6})|([0-9]{1,7}));").expect("pattern"));
    NUMBER
        .replace_all(s, |c: &regex::Captures| {
            let n = match (c.get(1), c.get(2)) {
                (Some(x), _) => u32::from_str_radix(x.as_str(), 16).ok(),
                (_, Some(d)) => d.as_str().parse().ok(),
                _ => None,
            };
            n.and_then(char::from_u32)
                .map_or_else(|| c[0].to_string(), String::from)
        })
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&pound;", "£")
        .replace("&amp;", "&")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    pub fn zipped(parts: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (name, data) in parts {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    #[tokio::test]
    async fn word_and_text() {
        let xml = b"<w:document><w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Tea &amp; cake</w:t></w:r></w:p><w:p><w:pPr><w:numPr></w:numPr></w:pPr><w:t>Second</w:t></w:p><w:tbl><w:tr><w:tc><w:p><w:t>a</w:t></w:p></w:tc><w:tc><w:p><w:t>b|c</w:t></w:p></w:tc></w:tr></w:tbl></w:document>";
        let d = read("a.docx", zipped(&[("word/document.xml", xml)]))
            .await
            .unwrap();
        assert_eq!(
            d.text.trim(),
            "# Tea & cake\n- Second\n| a | b\\|c |\n| --- | --- |"
        );
        assert_eq!(
            read("a.txt", b"hello".to_vec()).await.unwrap().text,
            "hello"
        );
        assert!(read("a.bin", vec![1, 0, 2]).await.is_err());
        assert!(read("a.pdf", b"%PDF-1.4 nonsense".to_vec()).await.is_err());
        let old = read("a.doc", vec![0xd0, 0xcf, 0x11, 0xe0, 0]).await;
        assert!(old.unwrap_err().msg.contains(".docx"));
    }
    /// Before, only the words of a sheet were read, and all of its numbers were missing.
    #[tokio::test]
    async fn a_sheet_keeps_its_numbers_and_dates() {
        let d = read("a.xlsx", zipped(&[
            ("xl/workbook.xml", br#"<workbook><sheets><sheet name="Q1 &amp; Q2" sheetId="1" r:id="rId7"/></sheets></workbook>"#),
            ("xl/_rels/workbook.xml.rels", br#"<Relationships><Relationship Id="rId7" Target="worksheets/sheet1.xml"/></Relationships>"#),
            ("xl/sharedStrings.xml", b"<sst><si><t>Item</t></si><si><r><t>Te</t></r><r><t>a</t></r></si></sst>"),
            ("xl/styles.xml", br#"<styleSheet><numFmts><numFmt numFmtId="170" formatCode="dd/mm/yyyy"/></numFmts><cellXfs><xf numFmtId="0"/><xf numFmtId="170"/></cellXfs></styleSheet>"#),
            ("xl/worksheets/sheet1.xml", br#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1"><v>12.5</v></c></row><row r="2"><c r="A2" t="s"><v>1</v></c><c r="B2" s="1"><v>46381</v></c><c r="C2"><v>3</v></c><c r="XFD2"><v>9</v></c></row></sheetData></worksheet>"#),
        ])).await.unwrap();
        assert_eq!(
            d.text.trim(),
            "## Q1 & Q2\n\n| Item |  | 12.5 |\n| --- | --- | --- |\n| Tea | 2026-12-25 | 3 |"
        );
    }
    #[tokio::test]
    async fn rich_text_and_open_document() {
        let d = read(
            "a.rtf",
            br"{\rtf1\ansi{\fonttbl\f0 Helvetica;}{\*\gen x;}\f0 Caf\'e9 \u8364? 5\par
Next}"
                .to_vec(),
        )
        .await
        .unwrap();
        assert_eq!(d.text, "Café € 5\nNext");
        let odt = zipped(&[(
            "content.xml",
            b"<office:text><text:h>One</text:h><text:p>Two &#8364;</text:p></office:text>",
        )]);
        assert_eq!(read("a.odt", odt).await.unwrap().text.trim(), "One\nTwo €");
    }
    /// The bug: every page was a label without text, and the file counted as read.
    #[tokio::test]
    async fn pages_that_are_pictures_are_named() {
        let d = read("scan.pdf", crate::pages::tests::scan(2))
            .await
            .unwrap();
        assert_eq!(d.unread, ["page 1", "page 2"]);
        assert!(d.only_text().is_err());
        let t = fill(&d.text, "page 2", " Hello ");
        assert!(t.contains("[page 2]\nHello") && t.matches(UNREAD).count() == 1);
        let slide = zipped(&[
            ("ppt/presentation.xml", b"<p/>"),
            ("ppt/slides/slide1.xml", b"<a:p><a:t>Words</a:t></a:p>"),
            ("ppt/slides/slide2.xml", b"<p:pic/>"),
            (
                "ppt/slides/_rels/slide2.xml.rels",
                br#"<R Target="../media/image1.png"/>"#,
            ),
            ("ppt/media/image1.png", b"png"),
        ]);
        let d = read("a.pptx", slide).await.unwrap();
        assert_eq!(d.unread, ["slide 2"]);
        assert_eq!(d.only_text().unwrap().trim(), "[slide 1]\nWords");
    }
}
