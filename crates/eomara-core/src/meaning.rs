//! Search by meaning. A small embedding model in Ollama turns each piece of text into numbers, and pieces with a similar
//! meaning get similar numbers. The result is combined with the search by words, which finds exact names better.
//!
//! Without such a model everything works by words alone, so nothing here ever returns an error.
use crate::{app::S, err::R, guard::clip, keys::sha};
use rusqlite::OptionalExtension;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// How near each text is to the question, from -1 to 1. Texts without a number are missing.
pub type Near = HashMap<String, f32>;

const AT_ONCE: usize = 32;
/// The numbers are kept, so the next question goes on where this one stopped.
const PATIENCE: Duration = Duration::from_secs(20);
const KEEP: i64 = 60_000;

/// Some models want to know which side of the search a text is on.
pub(crate) fn framed(model: &str, text: &str, question: bool) -> String {
    let text = clip(text, 6000);
    match (model, question) {
        (m, true) if m.starts_with("nomic-embed-text") => format!("search_query: {text}"),
        (m, false) if m.starts_with("nomic-embed-text") => format!("search_document: {text}"),
        (m, true) if m.starts_with("embeddinggemma") => {
            format!("task: search result | query: {text}")
        }
        (m, false) if m.starts_with("embeddinggemma") => format!("title: none | text: {text}"),
        _ => text,
    }
}
pub(crate) fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if len > 0.0 {
        v.iter_mut().for_each(|x| *x /= len);
    }
    v
}
pub(crate) fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Compares the texts with the question. The first ones are read first, so put the likely ones there.
pub async fn near(app: &S, user: &str, texts: &[String], question: &str) -> Near {
    match look(app, user, texts, question).await {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!(event = "embedding_failed", detail = %e.msg, "search by words only");
            Near::new()
        }
    }
}
async fn look(app: &S, user: &str, texts: &[String], question: &str) -> R<Near> {
    let mut out = Near::new();
    if texts.is_empty() || question.trim().is_empty() {
        return Ok(out);
    }
    let Some(model) = app.llm.embedder().await else {
        return Ok(out);
    };
    let begun = Instant::now();
    let asked = app
        .llm
        .embed(&model, &[framed(&model, question, true)])
        .await?
        .pop()
        .map(unit)
        .unwrap_or_default();
    let mut new = vec![];
    {
        let db = app.db.lock();
        let mut q = db.prepare_cached(
            "SELECT vector FROM vectors WHERE user_id=?1 AND model=?2 AND hash=?3",
        )?;
        for t in texts {
            let h = sha(t);
            let kept: Option<Vec<u8>> = q.query_row((user, &model, &h), |r| r.get(0)).optional()?;
            match kept {
                Some(b) => {
                    let v: Vec<f32> = b
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| f32::from_le_bytes(*c))
                        .collect();
                    out.insert(t.clone(), dot(&asked, &v));
                }
                None => new.push((h, t)),
            }
        }
    }
    for part in new.chunks(AT_ONCE) {
        if begun.elapsed() > PATIENCE {
            break;
        }
        let list: Vec<String> = part.iter().map(|(_, t)| framed(&model, t, false)).collect();
        let vectors = app.llm.embed(&model, &list).await?;
        app.db.tx(|t| {
            for ((h, text), v) in part.iter().zip(vectors) {
                let v = unit(v);
                let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                t.execute(
                    "INSERT OR REPLACE INTO vectors(user_id,model,hash,vector) VALUES(?1,?2,?3,?4)",
                    (user, &model, h, bytes),
                )?;
                out.insert((*text).clone(), dot(&asked, &v));
            }
            Ok(())
        })?;
    }
    if !new.is_empty() {
        app.db.exec("DELETE FROM vectors WHERE user_id=?1 AND rowid NOT IN (SELECT rowid FROM vectors WHERE user_id=?1 ORDER BY rowid DESC LIMIT ?2)", (user, KEEP))?;
    }
    Ok(out)
}

/// Joins both orders (reciprocal rank fusion): a text that is high in one of them, or good in both, comes first.
pub fn fuse(list: &[String], by_words: Vec<(usize, f64)>, near: &Near) -> Vec<usize> {
    let mut by_meaning: Vec<(usize, f32)> = list
        .iter()
        .enumerate()
        .filter_map(|(i, t)| near.get(t).map(|n| (i, *n)))
        .collect();
    by_meaning.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut score: HashMap<usize, f64> = HashMap::new();
    let orders = [
        by_words.into_iter().map(|x| x.0).collect::<Vec<_>>(),
        by_meaning.into_iter().map(|x| x.0).take(50).collect(),
    ];
    for order in orders {
        for (place, i) in order.into_iter().enumerate() {
            *score.entry(i).or_default() += 1.0 / (60.0 + place as f64);
        }
    }
    let mut out: Vec<(usize, f64)> = score.into_iter().collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out.into_iter().map(|x| x.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_orders_count() {
        let l: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        let near = Near::from([("c".into(), 0.9), ("b".into(), 0.8)]);
        assert_eq!(fuse(&l, vec![(0, 5.0), (1, 4.0)], &near), [1, 0, 2]);
        assert_eq!(fuse(&l, vec![(0, 5.0), (1, 4.0)], &Near::new()), [0, 1]);
        assert_eq!(unit(vec![3.0, 4.0]), [0.6, 0.8]);
    }
}
