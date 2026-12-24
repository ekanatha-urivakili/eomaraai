//! Brings chats over from the earlier app. It reads the file that "Export all chats" writes there (and here).
use crate::{
    app::S,
    auth::User,
    db::{new_id, now},
    err::{R, bad},
    guard::clip,
    http::Body,
};
use axum::{Json, extract::State};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

static PICTURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"!?\[([^\]\n]{0,300})\]\(/api/(?:uploads|files)/[^)\s]+\)").expect("pattern")
});
const MOST_CHATS: usize = 20_000;

fn time(v: &Value) -> Option<String> {
    let t = chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok()?;
    Some(
        t.to_utc()
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    )
}
/// The export holds no pictures, so an address of one would point to nothing.
fn text(t: &str) -> String {
    PICTURE
        .replace_all(t, |c: &regex::Captures| {
            let name = c[1].trim();
            if name.is_empty() {
                "*(a file that stayed in the earlier app)*".to_string()
            } else {
                format!("*({name}: this file stayed in the earlier app)*")
            }
        })
        .into_owned()
}
pub async fn chats(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let list = b.0["conversations"]
        .as_array()
        .filter(|l| l.iter().all(|c| c["messages"].is_array()))
        .ok_or_else(|| bad("This is not a file from “Export all chats”."))?;
    if list.len() > MOST_CHATS {
        return Err(bad("The file has more than 20,000 chats."));
    }
    let (mut made, mut there, mut empty, mut messages) = (0, 0, 0, 0);
    app.db.tx(|t| {
        for c in list {
            let said: Vec<(&str, String, Option<String>)> = c["messages"].as_array().into_iter().flatten().filter_map(|m| {
                let role = m["role"].as_str().filter(|r| ["user", "assistant"].contains(r))?;
                let words = m["content"].as_str().filter(|w| !w.trim().is_empty())?;
                Some((role, text(words), time(&m["created_at"])))
            }).collect();
            if said.is_empty() { empty += 1; continue; }
            let title = match c["title"].as_str().map(str::trim) { Some(x) if !x.is_empty() => clip(x, 200), _ => "Imported chat".into() };
            let begun = time(&c["created_at"]).or_else(|| said[0].2.clone()).unwrap_or_else(now);
            let changed = time(&c["updated_at"]).unwrap_or_else(|| begun.clone());
            // The same file twice adds nothing.
            if t.query_row("SELECT COUNT(*) FROM conversations WHERE user_id=?1 AND title=?2 AND created_at=?3", (&u.id, &title, &begun), |r| r.get::<_, i64>(0))? > 0 { there += 1; continue; }
            let id = new_id();
            t.execute("INSERT INTO conversations(id,user_id,title,archived,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6)", (&id, &u.id, &title, c["archived"] == true, &begun, &changed))?;
            let mut last: Option<String> = None;
            for (role, words, at) in said {
                let m = new_id();
                t.execute("INSERT INTO messages(id,conversation_id,parent_id,role,content,created_at) VALUES(?1,?2,?3,?4,?5,?6)", (&m, &id, &last, role, words, at.unwrap_or_else(|| begun.clone())))?;
                last = Some(m);
                messages += 1;
            }
            t.execute("UPDATE conversations SET leaf=?2 WHERE id=?1", (&id, last))?;
            made += 1;
        }
        Ok(())
    })?;
    app.audit(
        &u.id,
        "import.chats",
        None,
        None,
        Some(&format!("{made} chats")),
    );
    Ok(Json(
        json!({ "imported": made, "already_there": there, "empty": empty, "messages": messages }),
    ))
}
