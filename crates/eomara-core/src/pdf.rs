//! Writes a Markdown document as a PDF: A4 pages, the fonts that every PDF reader has, bookmarks, tables, code and pictures.
//!
//! Those fonts have the letters of western Europe only. Other signs are replaced by similar ones where possible, and what is left
//! out is counted and reported.
use crate::{
    err::{ApiError, R, bad},
    http::Body,
};
use axum::{http::header, response::IntoResponse};
use base64::Engine;
use regex::Regex;
use std::{fmt::Write, sync::LazyLock};

const W: f64 = 595.0;
const H: f64 = 842.0;
const EDGE: f64 = 56.0;
const WIDE: f64 = W - 2.0 * EDGE;

pub async fn make(_: crate::auth::User, b: Body) -> R<impl IntoResponse> {
    let text = b.str("markdown");
    if text.trim().is_empty() {
        return Err(bad("There is nothing to save."));
    }
    if text.len() > 2_000_000 {
        return Err(bad("The document is too long for a PDF."));
    }
    let list = b.list("pictures");
    if list.len() > 100 {
        return Err(bad("At most 100 pictures in one PDF."));
    }
    let mut pictures = vec![];
    for p in &list {
        let data = p.split_once("base64,").map_or(p.as_str(), |x| x.1);
        let raw = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|_| bad("A picture is damaged."))?;
        pictures.push(Picture::read(raw).ok_or_else(|| bad("The pictures must be JPEG."))?);
    }
    let title = b.str("title");
    let (file, lost) = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        tokio::task::spawn_blocking(move || write(&title, &text, pictures)),
    )
    .await
    .map_err(|_| ApiError::new(504, "Writing the PDF took too long."))?
    .map_err(|_| ApiError::new(500, "The PDF could not be written."))??;
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"document.pdf\"".to_string(),
            ),
            (
                header::HeaderName::from_static("x-left-out"),
                lost.to_string(),
            ),
        ],
        file,
    ))
}

pub struct Picture {
    wide: u16,
    high: u16,
    colors: u8,
    data: Vec<u8>,
}
impl Picture {
    /// Reads the size from the header of a JPEG file.
    pub fn read(data: Vec<u8>) -> Option<Self> {
        if !data.starts_with(&[0xff, 0xd8]) {
            return None;
        }
        let mut at = 2;
        while at + 9 < data.len() {
            if data[at] != 0xff {
                return None;
            }
            let kind = data[at + 1];
            if kind == 0xff {
                at += 1;
                continue;
            }
            if kind == 0x01 || (0xd0..=0xd8).contains(&kind) {
                at += 2;
                continue;
            }
            if kind == 0xd9 || kind == 0xda {
                break;
            }
            let two = |i: usize| u16::from_be_bytes([data[i], data[i + 1]]);
            if (0xc0..=0xcf).contains(&kind) && ![0xc4, 0xc8, 0xcc].contains(&kind) {
                let (high, wide, colors) = (two(at + 5), two(at + 7), data[at + 9]);
                if wide == 0 || high == 0 || ![1, 3].contains(&colors) {
                    return None;
                }
                return Some(Self {
                    wide,
                    high,
                    colors,
                    data,
                });
            }
            at += 2 + usize::from(two(at + 2)).max(2);
        }
        None
    }
}

// ---- letters ----
/// Widths of the signs 32 to 126, in thousandths of the size.
const PLAIN: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Font {
    Plain = 1,
    Bold = 2,
    Slanted = 3,
    Code = 4,
}
use Font::*;
/// The signs of a line: bytes in the encoding of the PDF, each with its font.
type Signs = Vec<(u8, Font)>;

fn width(b: u8, f: Font) -> f64 {
    if f == Code {
        return 0.6;
    }
    // A letter with an accent is as wide as the one without.
    let base = match b {
        32..=126 => b,
        0xc0..=0xc5 => b'A',
        0xc7 => b'C',
        0xc8..=0xcb => b'E',
        0xcc..=0xcf => b'I',
        0xd1 => b'N',
        0xd2..=0xd6 | 0xd8 => b'O',
        0xd9..=0xdc => b'U',
        0xe0..=0xe5 => b'a',
        0xe7 => b'c',
        0xe8..=0xeb => b'e',
        0xec..=0xef => b'i',
        0xf1 => b'n',
        0xf2..=0xf6 | 0xf8 => b'o',
        0xf9..=0xfc => b'u',
        0x91 | 0x92 | 0xb7 | 0xa0 => b' ',
        0x95 => b'(',
        0x85 | 0x97 | 0xc6 | 0x99 => return 1.0,
        _ => b'0',
    };
    let table = if f == Bold { &BOLD } else { &PLAIN };
    f64::from(table[usize::from(base - 32)]) / 1000.0
}
#[derive(Default)]
struct Lost {
    letters: usize,
    signs: usize,
    all: usize,
}
fn encode(text: &str, f: Font, lost: &mut Lost, out: &mut Signs) {
    const HIGH: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    for c in text.chars() {
        let n = u32::from(c);
        if c.is_alphabetic() {
            lost.all += 1;
        }
        let like = match c {
            ' '..='~' | '\u{a0}'..='\u{ff}' => {
                out.push((n as u8, f));
                continue;
            }
            '\t' => "    ",
            '→' | '➔' | '➜' | '⟶' => "->",
            '←' => "<-",
            '↔' => "<->",
            '⇒' => "=>",
            '↓' | '▼' => "v",
            '↑' | '▲' => "^",
            '▶' | '►' => ">",
            '≥' => ">=",
            '≤' => "<=",
            '≠' => "!=",
            '≈' | '∼' => "~",
            '−' | '‐' | '‑' | '─' | '━' | '═' => "-",
            '│' | '┃' | '║' | '├' | '┤' => "|",
            '┌' | '┐' | '└' | '┘' | '┬' | '┴' | '┼' | '╰' | '╯' | '╭' | '╮' => {
                "+"
            }
            '∞' => "infinite",
            '✓' | '✔' | '✅' | '☑' => "[x]",
            '☐' => "[ ]",
            '✗' | '✘' | '❌' => "[no]",
            '⚠' => "!",
            '●' | '▪' | '◦' | '■' | '○' => "•",
            '″' => "\"",
            '′' => "'",
            'ł' => "l",
            'Ł' => "L",
            'ı' | 'ī' => "i",
            'ğ' => "g",
            'ş' | 'ś' | 'ș' => "s",
            'Ş' | 'Ś' | 'Ș' => "S",
            'ć' | 'č' => "c",
            'Ć' | 'Č' => "C",
            'ń' | 'ň' => "n",
            'ę' | 'ě' | 'ē' => "e",
            'ą' | 'ă' | 'ā' => "a",
            'ő' | 'ō' => "o",
            'ű' | 'ů' | 'ū' => "u",
            'ř' => "r",
            'ź' | 'ż' => "z",
            'Ż' | 'Ź' => "Z",
            'ț' | 'ť' => "t",
            'μ' => "µ",
            '\u{2002}'..='\u{200a}' | '\u{202f}' | '\u{3000}' => " ",
            // They change how the sign before them looks, or take no room.
            '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{fe00}'..='\u{fe0f}' => "",
            c if c.is_control() => "",
            c => {
                if let Some(i) = HIGH.chars().position(|h| h == c) {
                    out.push((0x80 + i as u8, f));
                } else if c.is_alphabetic() {
                    lost.letters += 1;
                    out.push((b'?', f));
                } else {
                    lost.signs += 1;
                }
                continue;
            }
        };
        for l in like.chars() {
            let b = if l == '•' { 0x95 } else { u32::from(l) as u8 };
            out.push((b, f));
        }
    }
}
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^!?\[([^\]]*)\]\(<?([^)\s>]*)>?[^)]*\)").expect("pattern"));
static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^<br\s*/?>").expect("pattern"));
/// Bold, slanted and code inside a line. Links keep their address when the text does not show it.
fn inline(text: &str, base: Font, lost: &mut Lost) -> Signs {
    let mut out = vec![];
    let (mut bold, mut slanted) = (false, false);
    let (mut no_bold_star, mut no_bold_under, mut no_star, mut no_under) =
        (false, false, false, false);
    let mut plain = String::new();
    let mut rest = text;
    let mut before = ' ';
    while let Some(c) = rest.chars().next() {
        let font = if bold || base == Bold {
            Bold
        } else if slanted {
            Slanted
        } else {
            base
        };
        let mut step = c.len_utf8();
        let next = rest[step..].chars().next().unwrap_or(' ');
        let mark = rest.starts_with("**") || rest.starts_with("__");
        let word = before.is_alphanumeric();
        if c == '\\' && next.is_ascii_punctuation() {
            plain.push(next);
            step += next.len_utf8();
        } else if c == '`' {
            let ticks = rest.chars().take_while(|x| *x == '`').count();
            if let Some(end) = rest[ticks..].find(&"`".repeat(ticks)) {
                encode(&std::mem::take(&mut plain), font, lost, &mut out);
                encode(rest[ticks..ticks + end].trim(), Code, lost, &mut out);
                step = 2 * ticks + end;
            } else {
                plain.push_str(&rest[..ticks]);
                step = ticks;
            }
        } else if mark && c == '*' || mark && (bold || !word) {
            let after = rest[2..].chars().next().unwrap_or(' ');
            let miss = if c == '*' {
                &mut no_bold_star
            } else {
                &mut no_bold_under
            };
            let has_close = if bold {
                true
            } else if *miss || after.is_whitespace() {
                false
            } else if rest[2..].contains(&rest[..2]) {
                true
            } else {
                *miss = true;
                false
            };
            if has_close {
                encode(&std::mem::take(&mut plain), font, lost, &mut out);
                bold = !bold;
            } else {
                plain.push_str(&rest[..2]);
            }
            step = 2;
        } else if (c == '*' || c == '_')
            && (if slanted {
                !before.is_whitespace() && !next.is_alphanumeric()
            } else {
                let miss = if c == '*' {
                    &mut no_star
                } else {
                    &mut no_under
                };
                if !word && !next.is_whitespace() && !*miss {
                    if rest[1..].contains(c) {
                        true
                    } else {
                        *miss = true;
                        false
                    }
                } else {
                    false
                }
            })
        {
            encode(&std::mem::take(&mut plain), font, lost, &mut out);
            slanted = !slanted;
        } else if rest.starts_with("~~") {
            step = 2;
        } else if (c == '[' || c == '!')
            && let Some(m) = LINK.captures(rest)
        {
            plain.push_str(&m[1]);
            if m[2].starts_with("http") && m[1] != m[2] {
                plain.push_str(&format!(" ({})", &m[2]));
            }
            step = m[0].len();
        } else if let Some(m) = BREAK.find(rest) {
            plain.push(' ');
            step = m.end();
        } else {
            plain.push(c);
        }
        before = rest[..step].chars().last().unwrap_or(' ');
        rest = &rest[step..];
    }
    let font = if bold || base == Bold {
        Bold
    } else if slanted {
        Slanted
    } else {
        base
    };
    encode(&plain, font, lost, &mut out);
    out
}
fn long(signs: &[(u8, Font)], size: f64) -> f64 {
    signs.iter().map(|(b, f)| width(*b, *f) * size).sum()
}
/// Breaks a line at spaces, and inside a word that is wider than the line.
fn wrap(signs: &[(u8, Font)], size: f64, room: f64) -> Vec<Signs> {
    let mut out = vec![];
    let (mut from, mut space, mut used, mut i) = (0, None, 0.0, 0);
    while i < signs.len() {
        let w = width(signs[i].0, signs[i].1) * size;
        if signs[i].0 == b' ' {
            space = Some(i);
        }
        if used + w > room && i > from && signs[i].0 != b' ' {
            let end = space.filter(|s| *s > from).unwrap_or(i);
            out.push(signs[from..end].to_vec());
            from = if signs[end].0 == b' ' { end + 1 } else { end };
            (i, used, space) = (from, 0.0, None);
            continue;
        }
        used += w;
        i += 1;
    }
    out.push(signs[from..].to_vec());
    out
}

// ---- blocks ----
#[derive(Debug, PartialEq)]
enum Block {
    Head(usize, String),
    Text(String),
    /// Level, mark and text.
    Item(usize, String, String),
    Quote(String),
    Code(Vec<String>),
    Table(Vec<Vec<String>>),
    Picture(usize),
    Rule,
}
static ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s*)([-*+]|\d{1,4}[.)])\s+(.*)$").expect("pattern"));
static SPLIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$").expect("pattern"));
static SHOWN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*!\[[^\]]*\]\(picture:(\d+)\)\s*$").expect("pattern"));
fn cells(row: &str) -> Vec<String> {
    let t = row.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.replace("\\|", "\u{1}")
        .split('|')
        .map(|c| c.replace('\u{1}', "|").trim().to_string())
        .collect()
}
fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<Block> = vec![];
    let mut open = false; // whether the next line belongs to the block before it
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        i += 1;
        let ticks = t.chars().take_while(|c| *c == '`').count();
        let hashes = t.chars().take_while(|c| *c == '#').count();
        let was = std::mem::replace(&mut open, false);
        if t.is_empty() {
        } else if ticks >= 3 {
            let close = "`".repeat(ticks);
            let mut code = vec![];
            while i < lines.len() && !lines[i].trim().starts_with(&close) {
                code.push(lines[i].to_string());
                i += 1;
            }
            i += 1;
            out.push(Block::Code(code));
        } else if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            out.push(Block::Head(
                hashes,
                t[hashes..].trim().trim_end_matches('#').trim().into(),
            ));
        } else if let Some(n) = SHOWN.captures(l).and_then(|c| c[1].parse().ok()) {
            out.push(Block::Picture(n));
        } else if t.contains('|')
            && i < lines.len()
            && lines[i].contains('-')
            && SPLIT.is_match(lines[i])
            && cells(lines[i]).len() == cells(t).len()
        {
            let mut table = vec![cells(t)];
            i += 1;
            while i < lines.len() && lines[i].contains('|') && !lines[i].trim().is_empty() {
                let mut row = cells(lines[i]);
                row.resize(table[0].len(), String::new());
                table.push(row);
                i += 1;
            }
            out.push(Block::Table(table));
        } else if t.len() >= 3
            && ["-", "*", "_"]
                .iter()
                .any(|r| t.replace(' ', "").replace(r, "").is_empty())
        {
            out.push(Block::Rule);
        } else if let Some(c) = ITEM.captures(l) {
            let deep = c[1].replace('\t', "    ").len();
            let mark = if c[2].len() == 1 {
                "•".to_string()
            } else {
                c[2].to_string()
            };
            let (mark, text) = match c[3].get(..4) {
                Some("[ ] ") => ("☐".into(), c[3][4..].to_string()),
                Some("[x] " | "[X] ") => ("☑".into(), c[3][4..].to_string()),
                _ => (mark, c[3].to_string()),
            };
            out.push(Block::Item(deep.div_ceil(3).min(4), mark, text));
            open = true;
        } else if let Some(q) = t.strip_prefix('>') {
            match out.last_mut() {
                Some(Block::Quote(b)) if was => {
                    b.push(' ');
                    b.push_str(q.trim());
                }
                _ => out.push(Block::Quote(q.trim().into())),
            }
            open = true;
        } else {
            match out.last_mut() {
                Some(Block::Text(b) | Block::Quote(b) | Block::Item(_, _, b)) if was => {
                    b.push(' ');
                    b.push_str(t);
                }
                _ => out.push(Block::Text(t.into())),
            }
            open = true;
        }
    }
    out
}

// ---- pages ----
struct Paper {
    pages: Vec<String>,
    /// How far down the page is used, from the top.
    y: f64,
    marks: Vec<(usize, Signs, usize, f64)>,
    lost: Lost,
}
fn literal(signs: &[(u8, Font)]) -> String {
    let mut out = String::from("(");
    for (b, _) in signs {
        match b {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(char::from(*b));
            }
            32..=126 => out.push(char::from(*b)),
            _ => {
                let _ = write!(out, "\\{b:03o}");
            }
        }
    }
    out.push(')');
    out
}
impl Paper {
    fn put(&mut self, s: &str) {
        if let Some(p) = self.pages.last_mut() {
            p.push_str(s);
        }
    }
    fn turn(&mut self) {
        self.pages.push(String::new());
        self.y = EDGE;
    }
    fn need(&mut self, high: f64) {
        if self.y + high > H - EDGE {
            self.turn();
        }
    }
    fn gap(&mut self, high: f64) {
        if self.y > EDGE {
            self.y += high;
        }
    }
    /// Writes signs with their base line `down` from the top.
    fn signs(&mut self, signs: &[(u8, Font)], size: f64, x: f64, down: f64) {
        let mut x = x;
        for run in signs.chunk_by(|a, b| a.1 == b.1) {
            let t = format!(
                "BT /F{} {size} Tf {x:.2} {:.2} Td {} Tj ET\n",
                run[0].1 as u8,
                H - down,
                literal(run)
            );
            self.put(&t);
            x += long(run, size);
        }
    }
    fn fill(&mut self, gray: f64, x: f64, down: f64, w: f64, h: f64) {
        let t = format!(
            "{gray} g {x:.2} {:.2} {w:.2} {h:.2} re f 0 g\n",
            H - down - h
        );
        self.put(&t);
    }
    fn text(&mut self, signs: &[(u8, Font)], size: f64, left: f64, high: f64) {
        for l in wrap(signs, size, WIDE - left) {
            self.need(high);
            self.signs(&l, size, EDGE + left, self.y + size);
            self.y += high;
        }
    }
    fn block(&mut self, b: &Block, pictures: &[Picture]) {
        match b {
            Block::Head(n, t) => {
                let (size, above) =
                    [(20.0, 18.0), (15.0, 16.0), (12.5, 12.0), (11.0, 9.0)][(*n).clamp(1, 4) - 1];
                let signs = inline(t, Bold, &mut self.lost);
                self.gap(above);
                // A heading never stands alone at the end of a page.
                self.need(size * 1.3 + 48.0);
                if *n <= 3 {
                    self.marks
                        .push((*n, signs.clone(), self.pages.len() - 1, self.y));
                }
                self.text(&signs, size, 0.0, size * 1.3);
                self.y += 4.0;
            }
            Block::Text(t) => {
                let signs = inline(t, Plain, &mut self.lost);
                self.text(&signs, 10.0, 0.0, 14.0);
                self.y += 6.0;
            }
            Block::Item(deep, mark, t) => {
                let left = 16.0 * (*deep as f64);
                let signs = inline(t, Plain, &mut self.lost);
                let mut m = vec![];
                encode(mark, Plain, &mut self.lost, &mut m);
                self.need(14.0);
                self.signs(&m, 10.0, EDGE + left, self.y + 10.0);
                let after = (long(&m, 10.0) + 5.0).max(14.0);
                self.text(&signs, 10.0, left + after, 14.0);
                self.y += 2.0;
            }
            Block::Quote(t) => {
                let signs = inline(t, Slanted, &mut self.lost);
                for l in wrap(&signs, 10.0, WIDE - 14.0) {
                    self.need(14.0);
                    self.fill(0.75, EDGE, self.y, 2.0, 14.0);
                    self.signs(&l, 10.0, EDGE + 14.0, self.y + 10.0);
                    self.y += 14.0;
                }
                self.y += 6.0;
            }
            Block::Code(lines) => {
                self.gap(2.0);
                for l in lines {
                    let mut signs = vec![];
                    encode(l, Code, &mut self.lost, &mut signs);
                    for part in wrap(&signs, 8.5, WIDE - 16.0) {
                        self.need(11.5);
                        self.fill(0.95, EDGE, self.y, WIDE, 11.6);
                        self.signs(&part, 8.5, EDGE + 8.0, self.y + 8.6);
                        self.y += 11.5;
                    }
                }
                self.y += 8.0;
            }
            Block::Table(rows) => self.table(rows),
            Block::Picture(n) => {
                let Some(p) = pictures.get(*n) else { return };
                let (w, h) = (f64::from(p.wide), f64::from(p.high));
                // The page draws pictures at twice their size, so that they are sharp.
                let by = (WIDE / w).min((H - 2.0 * EDGE - 20.0) / h).min(0.5);
                let (w, h) = (w * by, h * by);
                self.gap(4.0);
                self.need(h);
                let t = format!(
                    "q {w:.2} 0 0 {h:.2} {:.2} {:.2} cm /P{n} Do Q\n",
                    EDGE + (WIDE - w) / 2.0,
                    H - self.y - h
                );
                self.put(&t);
                self.y += h + 10.0;
            }
            Block::Rule => {
                self.gap(4.0);
                self.need(10.0);
                self.fill(0.8, EDGE, self.y, WIDE, 0.7);
                self.y += 10.0;
            }
        }
    }
    fn table(&mut self, rows: &[Vec<String>]) {
        const SIZE: f64 = 9.0;
        const LINE: f64 = 12.0;
        let n = rows[0].len();
        let made: Vec<Vec<Signs>> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let font = if i == 0 { Bold } else { Plain };
                r.iter().map(|c| inline(c, font, &mut self.lost)).collect()
            })
            .collect();
        // Each column gets the room of its longest word, and shares the rest by the length of its text.
        let of = |c: usize, f: &dyn Fn(&Signs) -> f64| {
            made.iter().map(|r| f(&r[c])).fold(0.0, f64::max) + 10.0
        };
        let word = |s: &Signs| {
            s.split(|x| x.0 == b' ')
                .map(|w| long(w, SIZE))
                .fold(0.0, f64::max)
        };
        let least: Vec<f64> = (0..n).map(|c| of(c, &word).min(WIDE / n as f64)).collect();
        let most: Vec<f64> = (0..n).map(|c| of(c, &|s| long(s, SIZE))).collect();
        let (low, high) = (least.iter().sum::<f64>(), most.iter().sum::<f64>());
        let wide: Vec<f64> = if high <= WIDE {
            most
        } else {
            let extra: Vec<f64> = (0..n).map(|c| (most[c] - least[c]).max(0.0)).collect();
            let all = extra.iter().sum::<f64>().max(1.0);
            (0..n)
                .map(|c| least[c] + (WIDE - low) * extra[c] / all)
                .collect()
        };
        self.gap(2.0);
        let cut: Vec<Vec<Vec<Signs>>> = made
            .iter()
            .map(|r| {
                (0..n)
                    .map(|c| wrap(&r[c], SIZE, (wide[c] - 9.0).max(1.0)))
                    .collect()
            })
            .collect();
        let head_cap = ((H - 2.0 * EDGE) / (3.0 * LINE)).max(1.0) as usize;
        for (i, row) in cut.iter().enumerate() {
            let lines = row.iter().map(Vec::len).max().unwrap_or(1);
            let whole = lines as f64 * LINE + 6.0;
            if whole < H / 2.0 && self.y + whole > H - EDGE {
                self.turn();
                if i > 0 {
                    self.row(&cut[0], &wide, 0, head_cap, true, SIZE, LINE);
                }
            }
            // A very long row goes on over the next page.
            let mut from = 0;
            while from < lines {
                self.need(LINE + 6.0);
                let fits = ((H - EDGE - self.y - 6.0) / LINE).max(1.0) as usize;
                self.row(row, &wide, from, from + fits, i == 0, SIZE, LINE);
                from += fits;
            }
        }
        self.y += 10.0;
    }
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        row: &[Vec<Signs>],
        wide: &[f64],
        from: usize,
        to: usize,
        head: bool,
        size: f64,
        line: f64,
    ) {
        let shown = row
            .iter()
            .map(|c| c.len().min(to).saturating_sub(from))
            .max()
            .unwrap_or(0);
        let high = shown as f64 * line + 6.0;
        let all: f64 = wide.iter().sum();
        if head {
            self.fill(0.92, EDGE, self.y, all, high);
        }
        let mut x = EDGE;
        for (c, w) in row.iter().zip(wide) {
            for (k, l) in c.iter().take(to).skip(from).enumerate() {
                let down = self.y + 3.0 + size + k as f64 * line;
                self.signs(l, size, x + 4.0, down);
            }
            x += w;
        }
        self.y += high;
        self.fill(0.8, EDGE, self.y - 0.5, all, 0.5);
    }
}

/// The file, and how many signs were left out of it.
pub fn write(title: &str, markdown: &str, pictures: Vec<Picture>) -> R<(Vec<u8>, usize)> {
    let mut p = Paper {
        pages: vec![],
        y: EDGE,
        marks: vec![],
        lost: Lost::default(),
    };
    p.turn();
    for b in blocks(markdown) {
        p.block(&b, &pictures);
    }
    if p.lost.letters * 50 > p.lost.all {
        return Err(bad(
            "This document has letters that the PDF writer does not know, such as Chinese or Arabic ones. Save it as .md instead.",
        )
        .code("letters"));
    }
    let count = p.pages.len();
    for (i, page) in p.pages.iter_mut().enumerate() {
        let mut signs = vec![];
        encode(
            &format!("{} / {count}", i + 1),
            Plain,
            &mut Lost::default(),
            &mut signs,
        );
        let x = (W - long(&signs, 8.0)) / 2.0;
        let _ = writeln!(
            page,
            "0.45 g BT /F1 8 Tf {x:.2} 30 Td {} Tj ET 0 g",
            literal(&signs)
        );
    }
    // 1 catalog, 2 pages, 3 to 6 fonts, 7 information, then pictures, pages with their content, and bookmarks.
    let mut objects: Vec<Vec<u8>> = vec![vec![]; 7];
    for (i, f) in [
        "Helvetica",
        "Helvetica-Bold",
        "Helvetica-Oblique",
        "Courier",
    ]
    .iter()
    .enumerate()
    {
        objects[2 + i] =
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>")
                .into_bytes();
    }
    let mut name = vec![];
    encode(title, Plain, &mut Lost::default(), &mut name);
    objects[6] = format!("<< /Title {} /Producer (Eomara AI) >>", literal(&name)).into_bytes();
    let mut shown = String::new();
    for (i, pic) in pictures.iter().enumerate() {
        let space = if pic.colors == 1 { "Gray" } else { "RGB" };
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /Device{space} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", pic.wide, pic.high, pic.data.len()).into_bytes();
        o.extend(&pic.data);
        o.extend(b"\nendstream");
        objects.push(o);
        let _ = write!(shown, "/P{i} {} 0 R ", objects.len());
    }
    let first = objects.len() + 1;
    for page in &p.pages {
        let me = objects.len() + 1;
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >> /XObject << {shown}>> >> /Contents {} 0 R >>", me + 1).into_bytes());
        objects
            .push(format!("<< /Length {} >>\nstream\n{page}\nendstream", page.len()).into_bytes());
    }
    let kids: String = (0..count)
        .map(|i| format!("{} 0 R ", first + 2 * i))
        .collect();
    objects[1] = format!("<< /Type /Pages /Count {count} /Kids [{kids}] >>").into_bytes();
    let tree = bookmarks(&p.marks, objects.len() + 1, first);
    objects[0] = if tree.is_empty() {
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()
    } else {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Outlines {} 0 R /PageMode /UseOutlines >>",
            objects.len() + 1
        )
        .into_bytes()
    };
    objects.extend(tree.into_iter().map(String::into_bytes));
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut places = vec![];
    for (i, o) in objects.iter().enumerate() {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    let mut end = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for at in places {
        let _ = writeln!(end, "{at:010} 00000 n ");
    }
    let _ = write!(
        end,
        "trailer\n<< /Size {} /Root 1 0 R /Info 7 0 R >>\nstartxref\n{start}\n%%EOF\n",
        objects.len() + 1
    );
    out.extend(end.into_bytes());
    Ok((out, p.lost.letters + p.lost.signs))
}
/// The headings as a tree. The first object is the root, and `at` is its number.
fn bookmarks(marks: &[(usize, Signs, usize, f64)], at: usize, first_page: usize) -> Vec<String> {
    let marks = &marks[..marks.len().min(2000)];
    if marks.is_empty() {
        return vec![];
    }
    let id = |i: usize| at + 1 + i;
    let mut parent: Vec<Option<usize>> = Vec::with_capacity(marks.len());
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for (i, (level, ..)) in marks.iter().enumerate() {
        while stack.last().is_some_and(|(l, _)| *l >= *level) {
            stack.pop();
        }
        parent.push(stack.last().map(|(_, idx)| *idx));
        stack.push((*level, i));
    }
    let mut root_kids: Vec<usize> = Vec::new();
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); marks.len()];
    for (i, p) in parent.iter().enumerate() {
        match p {
            Some(p) => kids[*p].push(i),
            None => root_kids.push(i),
        }
    }
    let mut desc = vec![0usize; marks.len()];
    for i in (0..marks.len()).rev() {
        if let Some(p) = parent[i] {
            desc[p] += 1 + desc[i];
        }
    }
    let ends = |k: &[usize], total: usize| match (k.first(), k.last()) {
        (Some(a), Some(b)) => format!(" /First {} 0 R /Last {} 0 R /Count {total}", id(*a), id(*b)),
        _ => String::new(),
    };
    let mut out = vec![format!(
        "<< /Type /Outlines{} >>",
        ends(&root_kids, marks.len())
    )];
    let mut sibling_pos = vec![0usize; marks.len()];
    for (pos, &i) in root_kids.iter().enumerate() {
        sibling_pos[i] = pos;
    }
    for list in &kids {
        for (pos, &i) in list.iter().enumerate() {
            sibling_pos[i] = pos;
        }
    }
    for (i, (_, title, page, y)) in marks.iter().enumerate() {
        let kin = match parent[i] {
            Some(p) => &kids[p],
            None => &root_kids,
        };
        let me = sibling_pos[i];
        let mut o = format!(
            "<< /Title {} /Parent {} 0 R /Dest [{} 0 R /XYZ 0 {:.0} null]",
            literal(title),
            parent[i].map_or(at, id),
            first_page + 2 * page,
            H - y + 6.0
        );
        if me > 0 {
            let _ = write!(o, " /Prev {} 0 R", id(kin[me - 1]));
        }
        if let Some(next) = kin.get(me + 1) {
            let _ = write!(o, " /Next {} 0 R", id(*next));
        }
        o.push_str(&ends(&kids[i], desc[i]));
        o.push_str(" >>");
        out.push(o);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(w, h)
            .write_to(&mut out, image::ImageFormat::Jpeg)
            .unwrap();
        out.into_inner()
    }
    #[test]
    fn a_document_can_be_read_back() {
        let long = "word ".repeat(3000);
        let text = format!(
            "# Shop (new)\n\nHello **bold** and `code` → naïve “quoted” 😀.\nSame paragraph.\n\n## Parts\n\n1. one\n   - inner\n- [x] ready\n\n| A | B |\n|---|:--|\n| x | y \\| z |\n\n```rust\nfn main() {{}}\n```\n\n![Diagram](picture:0)\n\n### Deep\n\n{long}\n"
        );
        let (file, lost) =
            write("Shop", &text, vec![Picture::read(jpeg(600, 300)).unwrap()]).unwrap();
        assert_eq!(lost, 1, "the smiling face");
        let back = pdf_extract::extract_text_from_mem(&file).unwrap();
        for x in [
            "Shop (new)",
            "bold",
            "->",
            "naïve",
            "“quoted”",
            "Same paragraph",
            "inner",
            "[x]",
            "y | z",
            "fn main() {}",
            "Deep",
            "1 / ",
        ] {
            assert!(back.contains(x), "{x} is missing in {}", &back[..600]);
        }
        let raw = String::from_utf8_lossy(&file);
        assert!(raw.contains("/Subtype /Image /Width 600 /Height 300"));
        assert!(
            raw.contains("/Title (Shop \\(new\\))") && raw.matches("/Type /Page ").count() >= 4
        );
        // Root outline /Count must reflect all 3 nested headings (# -> ## -> ###).
        assert!(raw.contains("/Type /Outlines") && raw.contains("/Count 3 >>"));
    }
    #[test]
    fn letters_it_does_not_know_are_not_dropped_silently() {
        let e = write("x", "# 建築\n\n这是一个文档", vec![]).unwrap_err();
        assert!(e.msg.contains(".md"));
        assert!(write("x", &format!("{} 建", "hello ".repeat(100)), vec![]).is_ok());
    }
    #[test]
    fn strange_input_never_fails() {
        for x in [
            "",
            "|",
            "|-|",
            "| a |\n|---|",
            "```",
            "**",
            "*a",
            "`",
            "[x](",
            "\\",
            "- ",
            "> ",
            "#",
            "![d](picture:9)",
            "| a | b |\n|--|--|\n| c |",
            "***",
            "a_b_c __x",
        ] {
            write("", x, vec![]).unwrap();
        }
        let table = format!("| a | b |\n|---|---|\n| {} | x |", "text ".repeat(4000));
        write("", &table, vec![]).unwrap();
        write("", &"x".repeat(5000), vec![]).unwrap();
        // Adversarial unmatched backticks and emphasis must stay linear, not O(N^2).
        let ticks = "`".repeat(50_000);
        write("", &ticks, vec![]).unwrap();
        let stars = "**a ".repeat(10_000);
        write("", &stars, vec![]).unwrap();
        // JPEG with standalone RST marker before SOF0.
        let mut jpg = jpeg(16, 16);
        jpg.splice(2..2, [0xff, 0xd0]);
        assert!(Picture::read(jpg).is_some());
        assert!(Picture::read(vec![0xff, 0xd8, 0xff, 0xe0, 0, 0, 0, 0, 0, 0, 0, 0]).is_none());
        assert!(Picture::read(b"GIF89a".to_vec()).is_none());
    }
    #[test]
    fn marks_inside_a_line() {
        let show = |t: &str| {
            inline(t, Plain, &mut Lost::default())
                .chunk_by(|a, b| a.1 == b.1)
                .map(|r| {
                    (
                        r.iter().map(|x| char::from(x.0)).collect::<String>(),
                        r[0].1,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            show("a **b** _c_ `d*e`"),
            [
                ("a ".into(), Plain),
                ("b".into(), Bold),
                (" ".into(), Plain),
                ("c".into(), Slanted),
                (" ".into(), Plain),
                ("d*e".into(), Code)
            ]
        );
        assert_eq!(
            show("snake_case_name 2 * 3 * 4"),
            [("snake_case_name 2 * 3 * 4".into(), Plain)]
        );
        assert_eq!(
            show("[docs](https://x.y)"),
            [("docs (https://x.y)".into(), Plain)]
        );
    }
    #[test]
    fn many_headings_build_bookmarks_in_linear_time() {
        let md = "# Heading\n".repeat(4000);
        let (bytes, _) = write("Big", &md, vec![]).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
    }
}
