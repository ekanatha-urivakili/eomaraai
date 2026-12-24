//! Permissions that end by themselves: for how long a folder or GitHub is open, and what happens when the time is over.
use crate::{
    app::S,
    db::{after, now},
    err::{ApiError, R, bad},
    llm::s,
};
use serde_json::Value;

/// The longest time for a permission that ends: 30 days.
const MOST_HOURS: i64 = 720;

/// The end of a permission from the hours in a request. 0 means until it is taken back, and is refused where `must_end`.
pub fn end_of(hours: &Value, must_end: bool) -> R<Option<String>> {
    match hours.as_i64() {
        Some(0) if !must_end => Ok(None),
        Some(h) if (1..=MOST_HOURS).contains(&h) => Ok(Some(after(h * 3600))),
        _ => Err(bad(format!(
            "Choose for how long: 1 to {MOST_HOURS} hours."
        ))),
    }
}
/// Whether the end has passed. The times are all written in the same form, so they compare as text.
pub fn over(expires_at: &Value) -> bool {
    expires_at.as_str().is_some_and(|t| t <= now().as_str())
}
/// The seconds that are left, when there is an end.
pub fn left(expires_at: &Value) -> Option<i64> {
    let t = chrono::DateTime::parse_from_rfc3339(expires_at.as_str()?).ok()?;
    Some((t.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_seconds())
}
pub fn ended(what: &str) -> ApiError {
    ApiError::new(
        403,
        format!("The time for {what} is over. Allow it again to go on."),
    )
    .code("expired")
}
/// Erases what is over, and tells the person once. The rows of folders stay, because reviews and undo belong to them.
pub fn sweep(app: &S) {
    let t = now();
    let run = || -> R<()> {
        for r in app.db.rows(
            "UPDATE folders SET end_told=1 WHERE expires_at<=?1 AND end_told=0 RETURNING id,user_id,name",
            [&t],
        )? {
            let (user, name) = (s(&r["user_id"]), s(&r["name"]));
            app.audit(&user, "folder.end", None, Some("expired"), Some(&name));
            app.notify(
                &user,
                "agent",
                &format!("The access to {name} has ended"),
                "Agents can no longer open this folder. The files are still on your computer. You can allow it again under Space.",
                None,
            );
        }
        for r in app.db.rows(
            "DELETE FROM github WHERE expires_at<=?1 RETURNING user_id",
            [&t],
        )? {
            let user = s(&r["user_id"]);
            app.audit(&user, "github.end", None, Some("expired"), None);
            app.notify(
                &user,
                "agent",
                "The access to GitHub has ended",
                "The app has forgotten how to reach your account. Connect again on the GitHub page.",
                None,
            );
        }
        Ok(())
    };
    if let Err(e) = run() {
        tracing::warn!(event = "access_sweep_failed", detail = %e.msg, "access");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_permission_has_an_end_within_30_days() {
        assert_eq!(end_of(&json!(0), false).unwrap(), None);
        assert!(end_of(&json!(0), true).is_err());
        for wrong in [json!(-1), json!(721), json!("8"), Value::Null] {
            assert!(end_of(&wrong, false).is_err(), "{wrong}");
        }
        let end = json!(end_of(&json!(1), true).unwrap());
        assert!(!over(&end) && (3590..=3600).contains(&left(&end).unwrap()));
        assert!(over(&json!(after(-1))));
        assert!(!over(&Value::Null) && left(&Value::Null).is_none());
    }
}
