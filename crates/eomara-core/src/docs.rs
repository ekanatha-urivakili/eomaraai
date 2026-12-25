//! Reads the text of a document. PDF and Office files are parsed in a thread that may fail without harm.
use crate::err::{R, bad};
use std::io::{Cursor, Read};

/// A file as it is sent to `POST /api/files`.
pub fn as_base64(b: &[u8]) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b)
}
pub const MAX_FILE: usize = 20 << 20;
pub const MAX_TEXT: usize = 2_000_000;

/// The text of a file, and whether some of it was left out.
pub async fn text_of(name: &str, data: Vec<u8>) -> R<(String, bool, &'static str)> {
    if data.is_empty() {
        return Err(bad("The file is empty."));
    }
    if data.len() > MAX_FILE {
        return Err(bad("A file can have at most 20 MB."));
    }
    let ext = name
        .rsplit_once('.')
        .map(|x| x.1.to_lowercase())
        .unwrap_or_default();
    let job = tokio::task::spawn_blocking(move || -> R<(String, &'static str)> {
        if data.starts_with(b"%PDF") {
            return Ok((pdf(&data)?, "application/pdf"));
        }
        if data.starts_with(b"PK\x03\x04") {
            return office(&ext, data);
        }
        if data.contains(&0) {
            return Err(bad(
                "This kind of file cannot be read. Use text, PDF, Word, Excel or PowerPoint.",
            ));
        }
        let t = String::from_utf8(data)
            .unwrap_or_else(|e| e.as_bytes().iter().map(|b| *b as char).collect());
        Ok((
            t.trim_start_matches('\u{feff}').to_string(),
            match ext.as_str() {
                "md" => "text/markdown",
                "csv" => "text/csv",
                "json" => "application/json",
                _ => "text/plain",
            },
        ))
    });
    let (text, media) = tokio::time::timeout(std::time::Duration::from_secs(60), job)
        .await
        .map_err(|_| bad("The file took too long to read."))?
        .map_err(|_| bad("The file is damaged and cannot be read."))??;
    if text.trim().is_empty() {
        return Err(bad(
            "There is no text in this file. A scanned page needs text recognition first.",
        ));
    }
    let cut = text.len() > MAX_TEXT;
    Ok((
        if cut {
            text[..text.floor_char_boundary(MAX_TEXT)].to_string()
        } else {
            text
        },
        cut,
        media,
    ))
}
fn pdf(data: &[u8]) -> R<String> {
    let pages = pdf_extract::extract_text_from_mem_by_pages(data)
        .map_err(|_| bad("The PDF cannot be read. It may be protected or damaged."))?;
    Ok(pages
        .iter()
        .enumerate()
        .map(|(i, p)| format!("[page {}]\n{}\n", i + 1, p.trim()))
        .filter(|p| p.lines().count() > 1)
        .collect::<Vec<_>>()
        .join("\n"))
}
fn office(ext: &str, data: Vec<u8>) -> R<(String, &'static str)> {
    let mut z = zip::ZipArchive::new(Cursor::new(data))
        .map_err(|_| bad("The file is damaged and cannot be read."))?;
    let (want, media): (fn(&str) -> bool, _) = match ext {
        "docx" => (
            |n| n == "word/document.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "pptx" => (
            |n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"),
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ),
        "xlsx" => (
            |n| n == "xl/sharedStrings.xml",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        _ => {
            return Err(bad(
                "This kind of file cannot be read. Use text, PDF, Word, Excel or PowerPoint.",
            ));
        }
    };
    let mut names: Vec<String> = z
        .file_names()
        .filter_map(|n| n.ok())
        .map(|n| n.to_string())
        .filter(|n| want(n))
        .collect();
    names.sort_by_key(|n| (n.len(), n.clone())); // slide2 comes before slide10
    let mut out = String::new();
    let mut left = 64u64 << 20; // a small archive can hold a very large file
    for n in names {
        let mut xml = String::new();
        let f = z
            .by_name(&n)
            .map_err(|_| bad("The file is damaged and cannot be read."))?;
        f.take(left)
            .read_to_string(&mut xml)
            .map_err(|_| bad("The file is damaged and cannot be read."))?;
        left = left.saturating_sub(xml.len() as u64);
        out.push_str(&strip_xml(&xml));
        out.push('\n');
        if out.len() > MAX_TEXT || left == 0 {
            break;
        }
    }
    Ok((out, media))
}
pub fn strip_xml(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(e) = rest.find('>') else { break };
        let tag = &rest[1..e];
        if ["/w:p", "/a:p", "/si", "w:br", "w:br/", "/w:tr"].contains(&tag) {
            out.push('\n');
        } else if tag.starts_with("w:tab") || tag == "/w:tc" {
            out.push('\t');
        }
        rest = &rest[e + 1..];
    }
    unescape(&out)
}
pub fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&pound;", "£")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[tokio::test]
    async fn word_and_text() {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        z.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(b"<w:document><w:p><w:r><w:t>Tea &amp; cake</w:t></w:r></w:p><w:p><w:t>Second</w:t></w:p></w:document>").unwrap();
        let data = z.finish().unwrap().into_inner();
        assert_eq!(
            text_of("a.docx", data).await.unwrap().0.trim(),
            "Tea & cake\nSecond"
        );
        assert_eq!(
            text_of("a.txt", b"hello".to_vec()).await.unwrap().0,
            "hello"
        );
        assert!(text_of("a.bin", vec![1, 0, 2]).await.is_err());
        assert!(
            text_of("a.pdf", b"%PDF-1.4 nonsense".to_vec())
                .await
                .is_err()
        );
    }
}
