//! Phase 4: Event-driven triggers for saved, human-accepted Plans (LR-21, RR-11, SR-13, SR-16, US-18, US-19).
use crate::{
    app::S,
    auth::User,
    db::{new_id, now},
    err::{R, bad, gone},
    http::Body,
    jobs::Schedule,
    llm::s,
    prefs, tools,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Datelike, Local, Utc};
use serde_json::{Value, json};

const MAX_TRIGGERS: i64 = 50;
const DEFAULT_TOKENS_DAY: i64 = 200_000;
const DEFAULT_PAUSE_SECONDS: i64 = 300;

const ROW: &str = "SELECT id,user_id,name,source,options AS \"options!j\",plan AS \"plan!j\",last_mark,last_fired_at AS \"last_fired_at!o\",pause_seconds,tokens_day,enabled AS \"enabled!b\",last_mission_id AS \"last_mission_id!o\",last_error AS \"last_error!o\",created_at,updated_at FROM mission_triggers";

pub async fn list(State(app): State<S>, u: User) -> R<Json<Value>> {
    let rows = app.db.rows(
        &format!("{ROW} WHERE user_id=?1 ORDER BY created_at DESC"),
        [&u.id],
    )?;
    Ok(Json(json!({ "triggers": rows })))
}

pub async fn create(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let name = b.str("name").trim().to_string();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(bad("Give the trigger a name of 1 to 100 characters."));
    }
    let source = b.str("source");
    if !matches!(source.as_str(), "schedule" | "git_commit" | "github_pr") {
        return Err(bad(
            "The trigger source must be schedule, git_commit or github_pr.",
        ));
    }
    if app.db.int(
        "SELECT COUNT(*) FROM mission_triggers WHERE user_id=?1",
        [&u.id],
    )? >= MAX_TRIGGERS
    {
        return Err(bad(format!(
            "There are {MAX_TRIGGERS} Plan triggers already. Delete one first."
        )));
    }

    let options = b.0["options"].clone();
    if !options.is_object() {
        return Err(bad("options must be an object."));
    }
    validate_source_options(&app, &u.id, &source, &options)?;

    // Validate the saved human-accepted Plan definition (no unattended model planning!).
    let plan = b.0["plan"].clone();
    let goal = s(&plan["goal"]).trim().to_string();
    if goal.is_empty() || goal.chars().count() > 8000 {
        return Err(bad("The Plan goal must have 1 to 8000 characters."));
    }
    let mode = plan["mode"].as_str().unwrap_or("ask");
    let steps = super::plan::parse_steps(&plan["steps"])?;
    super::plan::validate(&steps, mode)?;

    let pause_seconds = b.0["pause_seconds"]
        .as_i64()
        .unwrap_or(DEFAULT_PAUSE_SECONDS)
        .clamp(0, 86_400);
    let tokens_day = b.0["tokens_day"]
        .as_i64()
        .unwrap_or(DEFAULT_TOKENS_DAY)
        .clamp(super::drive::MIN_STEP_TOKENS, 10_000_000);
    let enabled = b.0["enabled"].as_bool().unwrap_or(true);
    let initial_mark = b.str("last_mark");

    let id = new_id();
    let ts = now();
    app.db.exec(
        "INSERT INTO mission_triggers(id,user_id,name,source,options,plan,last_mark,pause_seconds,tokens_day,enabled,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)",
        rusqlite::params![
            &id,
            &u.id,
            &name,
            &source,
            options.to_string(),
            plan.to_string(),
            &initial_mark,
            pause_seconds,
            tokens_day,
            enabled,
            &ts
        ],
    )?;
    app.audit(&u.id, "mission_trigger.create", None, Some(&source), None);
    let row = app
        .db
        .row(&format!("{ROW} WHERE id=?1 AND user_id=?2"), (&id, &u.id))?
        .ok_or_else(|| gone("trigger"))?;
    Ok((StatusCode::CREATED, Json(row)).into_response())
}

pub async fn patch(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let existing = app
        .db
        .row(&format!("{ROW} WHERE id=?1 AND user_id=?2"), (&id, &u.id))?
        .ok_or_else(|| gone("trigger"))?;
    let enabled = b.0["enabled"]
        .as_bool()
        .unwrap_or(existing["enabled"] == true);
    let pause_seconds = b.0["pause_seconds"]
        .as_i64()
        .unwrap_or_else(|| {
            existing["pause_seconds"]
                .as_i64()
                .unwrap_or(DEFAULT_PAUSE_SECONDS)
        })
        .clamp(0, 86_400);
    let tokens_day = b.0["tokens_day"]
        .as_i64()
        .unwrap_or_else(|| {
            existing["tokens_day"]
                .as_i64()
                .unwrap_or(DEFAULT_TOKENS_DAY)
        })
        .clamp(super::drive::MIN_STEP_TOKENS, 10_000_000);
    app.db.exec(
        "UPDATE mission_triggers SET enabled=?3, pause_seconds=?4, tokens_day=?5, updated_at=?6 WHERE id=?1 AND user_id=?2",
        (&id, &u.id, enabled, pause_seconds, tokens_day, now()),
    )?;
    let row = app
        .db
        .row(&format!("{ROW} WHERE id=?1 AND user_id=?2"), (&id, &u.id))?
        .ok_or_else(|| gone("trigger"))?;
    Ok(Json(row))
}

pub async fn delete(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    if app.db.exec(
        "DELETE FROM mission_triggers WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
    )? == 0
    {
        return Err(gone("trigger"));
    }
    Ok(Json(json!({ "ok": true })))
}

fn validate_source_options(app: &S, user: &str, source: &str, options: &Value) -> R<()> {
    match source {
        "schedule" => {
            let days = options["days"]
                .as_array()
                .ok_or_else(|| bad("Schedule trigger needs days (1-7)."))?;
            if days.is_empty()
                || !days
                    .iter()
                    .all(|d| d.as_u64().is_some_and(|n| (1..=7).contains(&n)))
            {
                return Err(bad("Choose at least one day (1-7)."));
            }
            let sched = Schedule {
                enabled: true,
                time: s(&options["at"]),
                time_zone: s(&options["zone"]),
            };
            sched.parts()?;
            Ok(())
        }
        "git_commit" => {
            let fid = s(&options["folder_id"]);
            if fid.is_empty() {
                return Err(bad("Git commit trigger needs a folder_id."));
            }
            tools::folder(app, user, &fid)?;
            Ok(())
        }
        "github_pr" => {
            let fid = s(&options["folder_id"]);
            if fid.is_empty() {
                return Err(bad("GitHub pull request trigger needs a folder_id."));
            }
            let f = tools::folder(app, user, &fid)?;
            crate::github::repo_of(&f)?;
            Ok(())
        }
        _ => Err(bad("Unknown trigger source.")),
    }
}

/// Evaluates all enabled Plan triggers at time `at`. Called by `schedules::clock` and directly in tests.
pub async fn tick(app: &S, at: DateTime<Utc>) {
    let rows = app
        .db
        .rows(&format!("{ROW} WHERE enabled=1"), [])
        .unwrap_or_default();
    let local_at: DateTime<Local> = at.with_timezone(&Local);
    for t in rows {
        if let Err(e) = eval_one(app, &t, at, local_at).await {
            let _ = app.db.exec(
                "UPDATE mission_triggers SET last_error=?2, updated_at=?3 WHERE id=?1",
                (s(&t["id"]), &e.msg, now()),
            );
        }
    }
}

async fn eval_one(app: &S, t: &Value, at: DateTime<Utc>, local_at: DateTime<Local>) -> R<()> {
    let id = s(&t["id"]);
    let user = s(&t["user_id"]);
    let source = s(&t["source"]);
    let options = &t["options"];
    let last_mark = s(&t["last_mark"]);

    // 1. Check whether a new event occurred.
    let event = match source.as_str() {
        "schedule" => check_schedule(options, &last_mark, at),
        "git_commit" => check_git_commit(app, &user, options, &last_mark).await?,
        "github_pr" => check_github_pr(app, &user, options, &last_mark).await?,
        _ => None,
    };
    let Some((new_mark, event_summary)) = event else {
        return Ok(());
    };

    // 2. Engine-side quiet hours check (LR-21, SR-16).
    if prefs::is_quiet(app, &user, local_at) {
        note_skip(app, &id, "Skipped during quiet hours.")?;
        return Ok(());
    }

    // 3. Cooldown (`pause_seconds`) check (LR-21).
    let pause = t["pause_seconds"].as_i64().unwrap_or(DEFAULT_PAUSE_SECONDS);
    if pause > 0
        && let Some(prev) = t["last_fired_at"].as_str()
        && let Ok(prev_dt) = DateTime::parse_from_rfc3339(prev)
        && (at - prev_dt.with_timezone(&Utc)).num_seconds() < pause
    {
        note_skip(app, &id, "Skipped because cooldown pause is still active.")?;
        return Ok(());
    }

    // 4. Daily token budget (`tokens_day`) check (LR-21, SR-16).
    let day_start = at.format("%Y-%m-%dT00:00:00.000Z").to_string();
    let plans = app.db.rows(
        "SELECT id,state,tokens_used,tokens_most FROM missions WHERE user_id=?1 AND (created_at>=?2 OR state IN ('running','paused')) AND json_extract(options, '$.trigger_id')=?3",
        (&user, &day_start, &id),
    )?;
    let mut used_today = 0i64;
    for plan in plans {
        let recorded = plan["tokens_used"].as_i64().unwrap_or_default();
        let live = super::drive::tokens_used(app, &s(&plan["id"]))?;
        let held = if matches!(plan["state"].as_str(), Some("running" | "paused")) {
            plan["tokens_most"].as_i64().unwrap_or_default()
        } else {
            0
        };
        used_today = used_today.saturating_add(recorded.max(live).max(held));
    }
    let cap = t["tokens_day"].as_i64().unwrap_or(DEFAULT_TOKENS_DAY);
    let remaining_today = cap - used_today;
    if remaining_today < super::drive::MIN_STEP_TOKENS {
        note_skip(app, &id, "Skipped because daily token limit is exhausted.")?;
        return Ok(());
    }

    // 5. Persist `last_mark` and `last_fired_at` FIRST so a crash can never repeat the event (LR-21).
    let fired_at = at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let marked = app.db.exec(
        "UPDATE mission_triggers SET last_mark=?2, last_fired_at=?3, last_error=NULL, updated_at=?4 WHERE id=?1 AND user_id=?5 AND enabled=1 AND last_mark=?6",
        (&id, &new_mark, &fired_at, now(), &user, &last_mark),
    )?;
    if marked == 0 {
        return Ok(());
    }

    // 6. Create and start the saved human-accepted Plan, tainted from the start with untrusted event metadata (SR-13).
    let mut plan_body = t["plan"].clone();
    if !plan_body.is_object() {
        return Err(bad("Saved Plan is invalid."));
    }
    plan_body["name"] = json!(format!("{} ({})", s(&t["name"]), new_mark));
    plan_body["trigger_id"] = json!(&id);
    plan_body["trigger_event"] = json!(event_summary);
    plan_body["tainted"] = json!(true);
    let plan_cap = plan_body["tokens_most"]
        .as_i64()
        .unwrap_or(remaining_today)
        .min(remaining_today);
    plan_body["tokens_most"] = json!(plan_cap);

    let mission_id = super::create_from_body(app, &user, &Body(plan_body), true).await?;
    app.db.exec(
        "UPDATE mission_triggers SET last_mission_id=?2, updated_at=?3 WHERE id=?1",
        (&id, &mission_id, now()),
    )?;
    super::drive::wake(app, &mission_id);
    Ok(())
}

fn note_skip(app: &S, trigger_id: &str, why: &str) -> R<()> {
    app.db.exec(
        "UPDATE mission_triggers SET last_error=?2, updated_at=?3 WHERE id=?1",
        (trigger_id, why, now()),
    )?;
    Ok(())
}

fn check_schedule(options: &Value, last_mark: &str, at: DateTime<Utc>) -> Option<(String, String)> {
    let sched = Schedule {
        enabled: true,
        time: s(&options["at"]),
        time_zone: s(&options["zone"]),
    };
    let day = sched.due(at)?;
    if chrono::NaiveDate::parse_from_str(last_mark, "%Y-%m-%d").is_ok() && day.as_str() <= last_mark
    {
        return None;
    }
    let weekday = day
        .parse::<chrono::NaiveDate>()
        .map_or(0, |d| d.weekday().number_from_monday());
    let allowed = options["days"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|d| d.as_u64() == Some(weekday as u64));
    if !allowed {
        return None;
    }
    Some((day.clone(), format!("Scheduled run for {day}.")))
}

async fn check_git_commit(
    app: &S,
    user: &str,
    options: &Value,
    last_mark: &str,
) -> R<Option<(String, String)>> {
    let f = tools::folder(app, user, &s(&options["folder_id"]))?;
    let git_ref = options["ref"]
        .as_str()
        .filter(|r| !r.is_empty() && !r.starts_with('-'))
        .unwrap_or("HEAD");
    let sha = tools::git(&f.root, &["rev-parse", "--verify", "-q", git_ref])
        .await?
        .trim()
        .to_string();
    if sha.is_empty() || sha == last_mark {
        return Ok(None);
    }
    // Ignore commits made by Eomara itself to prevent self-triggering loops (LR-21, RR-11).
    let info = tools::git(&f.root, &["log", "-1", "--format=%an%n%ae%n%s", &sha]).await?;
    let mut lines = info.lines();
    let author = lines.next().unwrap_or("");
    let email = lines.next().unwrap_or("");
    let subject = lines.next().unwrap_or("");
    if author.eq_ignore_ascii_case("Eomara AI")
        || email.eq_ignore_ascii_case("eomara@localhost")
        || subject.starts_with("[eomara]")
    {
        return Ok(None);
    }
    Ok(Some((
        sha.clone(),
        format!("New git commit {sha} on {git_ref}: {subject}"),
    )))
}

async fn check_github_pr(
    app: &S,
    user: &str,
    options: &Value,
    last_mark: &str,
) -> R<Option<(String, String)>> {
    let f = tools::folder(app, user, &s(&options["folder_id"]))?;
    let repo = crate::github::repo_of(&f)?;
    let pulls = crate::github::requests(app, user, repo).await?;
    let last_num: i64 = last_mark.parse().unwrap_or(0);
    let newest = pulls
        .into_iter()
        .filter_map(|p| Some((p["number"].as_i64()?, p)))
        .filter(|(n, _)| *n > last_num)
        .max_by_key(|(n, _)| *n);
    let Some((num, pr)) = newest else {
        return Ok(None);
    };
    let title = s(&pr["title"]);
    Ok(Some((
        num.to_string(),
        format!("New GitHub pull request #{num} in {repo}: {title}"),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_ignores_days_already_passed_when_clock_moves_back() {
        let options = json!({ "days": [1, 2, 3, 4, 5, 6, 7], "at": "09:00", "zone": "UTC" });
        let at = |day| {
            DateTime::parse_from_rfc3339(day)
                .unwrap()
                .with_timezone(&Utc)
        };
        let mark = "2026-12-29";
        assert!(check_schedule(&options, mark, at("2026-12-28T10:00:00Z")).is_none());
        assert!(check_schedule(&options, mark, at("2026-12-29T10:00:00Z")).is_none());
        assert_eq!(
            check_schedule(&options, mark, at("2026-12-30T10:00:00Z"))
                .unwrap()
                .0,
            "2026-12-30"
        );
    }
}
