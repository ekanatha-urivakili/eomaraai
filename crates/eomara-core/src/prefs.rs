//! What a person chooses in the settings and the engine has to obey: which websites stay closed, what may notify, how the
//! desktop app behaves. The page only shows these choices. They are checked here.
use crate::{
    app::S,
    auth::User,
    effort::Effort,
    err::{R, bad},
    host::Here,
    http::Body,
    llm::s,
};
use axum::{
    Json,
    extract::{Query, State},
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Mutex};

/// The parts of the settings that can be saved.
pub const PARTS: [&str; 8] = [
    "preferences",
    "profile",
    "instructions",
    "voice",
    "notifications",
    "memory",
    "wellbeing",
    "sites",
];

/// Checks a part before it is saved, and brings it into its form.
pub fn checked(part: &str, new: &Value) -> R<Value> {
    if !new.is_object() {
        return Err(bad(format!("The {part} settings must be an object.")));
    }
    let mut v = new.clone();
    match part {
        "preferences" => {
            let level =
                |e: &Value| e.is_null() || e == "" || e.as_str().and_then(Effort::read).is_some();
            let each = &v["work_efforts"];
            if !level(&v["effort"])
                || !(each.is_null()
                    || each
                        .as_object()
                        .is_some_and(|o| o.len() <= 10 && o.values().all(level)))
            {
                return Err(bad("The effort must be low, medium, high, extra or max."));
            }
            if !v["branch_prefix"].is_null()
                && !v["branch_prefix"]
                    .as_str()
                    .is_some_and(|p| p.is_empty() || good_prefix(p))
            {
                return Err(bad(
                    "A branch prefix has 1 to 30 letters, digits, dots, dashes or underscores, and starts with a letter or digit.",
                ));
            }
        }
        "sites" => {
            if let Some(l) = v["blocked"].as_array() {
                if l.len() > 200 {
                    return Err(bad("At most 200 websites can be blocked."));
                }
                let mut names = l.iter().map(|x| site(&s(x))).collect::<R<Vec<_>>>()?;
                names.sort();
                names.dedup();
                v["blocked"] = json!(names);
            } else if !v["blocked"].is_null() {
                return Err(bad("The blocked websites must be a list."));
            }
        }
        _ => {}
    }
    Ok(v)
}
fn good_prefix(p: &str) -> bool {
    p.len() <= 30
        && p.starts_with(|c: char| c.is_ascii_alphanumeric())
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        && !p.contains("..")
        && !p.ends_with('.')
        && !p.ends_with(".lock")
}
/// What the branches of separate copies start with.
pub fn branch_prefix(app: &S, user: &str) -> String {
    app.settings(user)["preferences"]["branch_prefix"]
        .as_str()
        .filter(|p| good_prefix(p))
        .unwrap_or("eomara")
        .to_string()
}
/// Whether the person wants to hear about this. What was never chosen is on.
pub fn wants(app: &S, user: &str, what: &str) -> bool {
    app.settings(user)["notifications"][what] != false
}
/// Whether `at` falls inside the person's configured wellbeing quiet hours.
/// `days` uses 1=Monday..7=Sunday for the day quiet hours begin; after midnight belongs to the day before.
pub fn is_quiet(app: &S, user: &str, at: chrono::DateTime<chrono::Local>) -> bool {
    is_quiet_value(&app.settings(user)["wellbeing"], at)
}
pub(crate) fn is_quiet_value(w: &Value, at: chrono::DateTime<chrono::Local>) -> bool {
    use chrono::{Datelike, Timelike};
    if w["quiet"] != true {
        return false;
    }
    let parse = |raw: &str, fallback: u32| -> u32 {
        let Some((h, m)) = raw.split_once(':') else {
            return fallback;
        };
        match (h.parse::<u32>(), m.parse::<u32>()) {
            (Ok(h), Ok(m)) if h < 24 && m < 60 => h * 60 + m,
            _ => fallback,
        }
    };
    let from = parse(w["from"].as_str().unwrap_or("22:00"), 22 * 60);
    let to = parse(w["to"].as_str().unwrap_or("07:00"), 7 * 60);
    if from == to {
        return false;
    }
    let days: Vec<u32> = w["days"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_u64().map(|n| n as u32))
                .filter(|d| (1..=7).contains(d))
                .collect()
        })
        .unwrap_or_else(|| vec![1, 2, 3, 4, 5, 6, 7]);
    let now_min = at.hour() * 60 + at.minute();
    let today = at.weekday().number_from_monday();
    let yesterday = if today == 1 { 7 } else { today - 1 };
    if from < to {
        days.contains(&today) && now_min >= from && now_min < to
    } else if now_min >= from {
        days.contains(&today)
    } else {
        days.contains(&yesterday) && now_min < to
    }
}

// ---- websites ----
/// The name of a website, from a name or a whole address.
fn site(text: &str) -> R<String> {
    let t = text.trim().trim_start_matches("*.");
    let t = if t.contains("://") {
        t.to_string()
    } else {
        format!("https://{t}")
    };
    url::Url::parse(&t)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_start_matches("*.").trim_end_matches('.').to_string())
        })
        .filter(|h| !h.contains('*') && (h.contains('.') || h.starts_with('[')))
        .ok_or_else(|| bad(format!("“{}” is not the name of a website.", text.trim())))
}
pub fn blocked_sites(app: &S, user: &str) -> Vec<String> {
    app.settings(user)["sites"]["blocked"]
        .as_array()
        .into_iter()
        .flatten()
        .map(s)
        .filter(|n| !n.is_empty())
        .collect()
}
/// A blocked name closes its subdomains too.
pub fn is_blocked(host: &str, blocked: &[String]) -> bool {
    let host = host.trim_end_matches('.').to_lowercase();
    blocked.iter().any(|b| {
        host == *b
            || host
                .strip_suffix(b.as_str())
                .is_some_and(|r| r.ends_with('.'))
    })
}

// ---- the report ----
/// How a person used the app in the last days, in the time of their place. Only they can see it, and it never leaves this computer.
pub async fn report(
    State(app): State<S>,
    u: User,
    q: Query<HashMap<String, String>>,
) -> R<Json<Value>> {
    let num = |k: &str, d: i64, a: i64, b: i64| {
        q.get(k)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(d)
            .clamp(a, b)
    };
    let days = num("days", 30, 1, 366);
    let shift = format!("{} minutes", num("offset", 0, -900, 900));
    let from = crate::db::after(-days * 86_400);
    let mine = "FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE c.user_id=?1 AND m.created_at>=?2";
    let by = |what: &str| {
        app.db.rows(
            &format!(
                "SELECT {what}, COUNT(*) AS messages {mine} AND m.role='user' GROUP BY 1 ORDER BY 1"
            ),
            (&u.id, &from, &shift),
        )
    };
    let per_day = by("date(m.created_at,?3) AS day")?;
    let per_hour = by("CAST(strftime('%H',m.created_at,?3) AS INTEGER) AS hour")?;
    let models = app.db.rows(&format!("SELECT m.model, COUNT(*) AS replies, COALESCE(SUM(m.output_tokens),0) AS tokens {mine} AND m.role='assistant' AND m.model IS NOT NULL GROUP BY 1 ORDER BY 2 DESC LIMIT 20"), (&u.id, &from))?;
    let efforts = app.db.rows(&format!("SELECT COALESCE(m.effort,'') AS effort, COUNT(*) AS replies {mine} AND m.role='assistant' GROUP BY 1 ORDER BY 2 DESC"), (&u.id, &from))?;
    let runs = app.db.int(
        "SELECT COUNT(*) FROM runs WHERE user_id=?1 AND created_at>=?2",
        (&u.id, &from),
    )?;
    // A run without tokens is older than the counting.
    let agents = app.db.rows("SELECT model, COUNT(*) AS runs, SUM(input_tokens) AS read, SUM(output_tokens) AS written FROM runs WHERE user_id=?1 AND created_at>=?2 AND input_tokens+output_tokens>0 GROUP BY 1 ORDER BY 3+4 DESC LIMIT 20", (&u.id, &from))?;
    Ok(Json(
        json!({ "days": days, "per_day": per_day, "per_hour": per_hour, "models": models, "efforts": efforts, "runs": runs, "agents": agents }),
    ))
}

// ---- the desktop app ----
const DESKTOP: &str = "desktop.json";
/// The choices for the app on this computer. They are a file, because the window reads them before anybody signs in.
pub fn desktop(app: &S) -> Value {
    std::fs::read_to_string(app.cfg.data.join(DESKTOP))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}
fn shown(app: &S) -> Value {
    let d = desktop(app);
    let old = std::fs::read_to_string(app.cfg.data.join("desktop.shortcut")).unwrap_or_default();
    json!({
        "shortcut": d["shortcut"].as_str().unwrap_or(old.trim()), "pilot_shortcut": d["pilot_shortcut"].as_str().unwrap_or(""), "tray": d["tray"] != false, "login": d["login"] == true,
        "awake": d["awake"] == true, "ask_downloads": d["ask_downloads"] == true, "can_stay_awake": crate::awake::possible(), "updates": d["updates"] != false,
    })
}
pub async fn desktop_get(State(app): State<S>, here: Here) -> Json<Value> {
    let _ = here;
    Json(json!({ "desktop": shown(&app) }))
}
static DESKTOP_LOCK: Mutex<()> = Mutex::new(());

pub async fn desktop_put(State(app): State<S>, Here(u): Here, b: Body) -> R<Json<Value>> {
    let _guard = DESKTOP_LOCK.lock().unwrap();
    let mut d = desktop(&app);
    for (k, v) in b.0.as_object().into_iter().flatten() {
        let good = match k.as_str() {
            "tray" | "login" | "awake" | "ask_downloads" | "updates" => v.is_boolean(),
            // The desktop app checks the keys themselves. Without a modifier they would be taken from every other program.
            "shortcut" | "pilot_shortcut" => v.as_str().is_some_and(|t| {
                t.is_empty()
                    || t == "off"
                    || (t.len() <= 60
                        && t.contains('+')
                        && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '+'))
            }),
            _ => false,
        };
        if !good {
            return Err(bad(format!("This cannot be saved for {k}.")));
        }
        d[k] = v.clone();
    }
    // Written beside it and then moved, so that the desktop app never reads half a file.
    let (at, next) = (
        app.cfg.data.join(DESKTOP),
        app.cfg.data.join("desktop.json.new"),
    );
    std::fs::write(&next, d.to_string())?;
    std::fs::rename(&next, &at)?;
    app.audit(&u.id, "desktop.settings", None, None, None);
    Ok(Json(json!({ "desktop": shown(&app) })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_blocked_website_takes_its_subdomains_along() {
        let v = checked(
            "sites",
            &json!({ "blocked": ["https://News.example.com/a?b", "*.shop.test", "https://*.shop.test/p", "shop.test."] }),
        )
        .unwrap();
        assert_eq!(v["blocked"], json!(["news.example.com", "shop.test"]));
        let l = vec!["shop.test".to_string()];
        assert!(is_blocked("shop.test", &l) && is_blocked("WWW.shop.test.", &l));
        assert!(!is_blocked("myshop.test", &l) && !is_blocked("shop.test.org", &l));
        for wrong in [
            json!({ "blocked": ["not a site"] }),
            json!({ "blocked": ["word"] }),
            json!({ "blocked": ["foo.*.test"] }),
            json!({ "blocked": "x" }),
            json!("not an object"),
        ] {
            assert!(checked("sites", &wrong).is_err(), "{wrong}");
        }
    }
    #[test]
    fn a_branch_prefix_is_a_plain_name() {
        for good in ["eomara", "feature-1", "my.name"] {
            assert!(good_prefix(good), "{good}");
        }
        for wrong in ["", "-x", "a b", "a/b", "a..b", "x.lock", "x.", "--help"] {
            assert!(!good_prefix(wrong), "{wrong}");
        }
        assert!(checked("preferences", &json!({ "branch_prefix": "-x" })).is_err());
        assert!(checked("preferences", &json!({ "branch_prefix": 123 })).is_err());
        assert!(checked("preferences", &json!("bad")).is_err());
        assert!(checked("preferences", &json!({ "effort": "huge" })).is_err());
        assert!(
            checked(
                "preferences",
                &json!({ "effort": "", "work_efforts": { "coding": "max" } })
            )
            .is_ok()
        );
    }
    #[test]
    fn quiet_hours_handle_overnight_and_disabled_ranges() {
        use chrono::{Local, TimeZone};
        let at = |y, m, d, h, min| Local.with_ymd_and_hms(y, m, d, h, min, 0).single().unwrap();
        // 2026-12-25 is a Friday (weekday 5).
        let night = json!({ "quiet": true, "days": [5], "from": "22:00", "to": "07:00" });
        assert!(is_quiet_value(&night, at(2026, 12, 25, 23, 0)));
        assert!(is_quiet_value(&night, at(2026, 12, 26, 6, 30)));
        assert!(!is_quiet_value(&night, at(2026, 12, 26, 7, 0)));
        assert!(!is_quiet_value(&night, at(2026, 12, 25, 21, 59)));
        let off = json!({ "quiet": false, "days": [5], "from": "22:00", "to": "07:00" });
        assert!(!is_quiet_value(&off, at(2026, 12, 25, 23, 0)));
        let day = json!({ "quiet": true, "days": [5], "from": "13:00", "to": "14:00" });
        assert!(is_quiet_value(&day, at(2026, 12, 25, 13, 30)));
        assert!(!is_quiet_value(&day, at(2026, 12, 25, 14, 0)));
    }
}
