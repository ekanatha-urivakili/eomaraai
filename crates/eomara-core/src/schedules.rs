//! Agent tasks that start by themselves at a time of the day.
//! They pass the same checks as tasks that a person starts, and whatever asks first still waits for the person.
use crate::{
    agents,
    app::S,
    auth::User,
    db::{new_id, now},
    err::{R, bad, gone},
    http::Body,
    jobs::Schedule,
    llm::s,
};
use axum::{
    Json,
    extract::{Path, State},
};
use chrono::Datelike;
use serde_json::{Value, json};

const ROW: &str = "SELECT s.id,s.name,s.agent,s.model,s.effort AS \"effort!o\",s.folder_id,f.name AS folder,s.goal,s.days,s.at,s.zone,s.enabled AS \"enabled!b\",s.last_day AS \"last_day!o\",s.last_run AS \"last_run!o\",s.last_error AS \"last_error!o\" FROM schedules s JOIN folders f ON f.id=s.folder_id";

/// Days are written as numbers, Monday is 1.
fn on(days: &str, weekday: u32) -> bool {
    days.split(',').any(|d| d.parse() == Ok(weekday))
}
fn time(r: &Value) -> Schedule {
    Schedule {
        enabled: r["enabled"] == true,
        time: s(&r["at"]),
        time_zone: s(&r["zone"]),
    }
}
pub async fn list(State(app): State<S>, u: User) -> R<Json<Value>> {
    Ok(Json(
        json!({ "schedules": app.db.rows(&format!("{ROW} WHERE s.user_id=?1 ORDER BY s.at,s.name"), [&u.id])? }),
    ))
}
pub async fn save(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let (name, goal) = (
        b.str("name").trim().to_string(),
        b.str("goal").trim().to_string(),
    );
    if name.is_empty() || name.chars().count() > 100 {
        return Err(bad("Give it a name of up to 100 characters."));
    }
    if goal.is_empty() || goal.chars().count() > 8000 {
        return Err(bad("The goal must have 1 to 8000 characters."));
    }
    let role = crate::catalog::ROLES
        .iter()
        .find(|r| r.id == b.str("agent"))
        .ok_or_else(|| bad("Choose an agent."))?;
    let folder = crate::tools::folder(&app, &u.id, &b.str("folder_id"))?;
    let mut days: Vec<u64> = b.0["days"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .filter(|d| (1..=7).contains(d))
        .collect();
    days.sort_unstable();
    days.dedup();
    if days.is_empty() {
        return Err(bad("Choose at least one day."));
    }
    let days = days
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let when = Schedule {
        enabled: true,
        time: b.str("at"),
        time_zone: b.str("zone"),
    };
    when.parts()?;
    if app
        .db
        .int("SELECT COUNT(*) FROM schedules WHERE user_id=?1", [&u.id])?
        >= 50
    {
        return Err(bad("There are 50 planned tasks already. Delete one first."));
    }
    // A time that has passed today counts from tomorrow on.
    let last = when.due(chrono::Utc::now());
    let effort = crate::effort::of(&b.0["effort"])?.map(|e| e.name());
    let id = new_id();
    app.db.exec("INSERT INTO schedules(id,user_id,name,agent,model,folder_id,goal,days,at,zone,last_day,created_at,effort) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        rusqlite::params![id, u.id, name, role.id, b.str("model"), folder.id, goal, days, when.time, when.time_zone, last, now(), effort])?;
    app.audit(&u.id, "schedule.add", Some(&role.id), None, None);
    Ok(Json(
        app.db
            .row(&format!("{ROW} WHERE s.id=?1"), [&id])?
            .ok_or_else(|| gone("planned task"))?,
    ))
}
pub async fn patch(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let on = b.0["enabled"]
        .as_bool()
        .ok_or_else(|| bad("enabled must be true or false."))?;
    if app.db.exec(
        "UPDATE schedules SET enabled=?3 WHERE id=?1 AND user_id=?2",
        (&id, &u.id, on),
    )? == 0
    {
        return Err(gone("planned task"));
    }
    Ok(Json(json!({ "ok": true })))
}
pub async fn delete(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    if app.db.exec(
        "DELETE FROM schedules WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
    )? == 0
    {
        return Err(gone("planned task"));
    }
    Ok(Json(json!({ "ok": true })))
}
pub async fn now_(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let r = app
        .db
        .row(
            &format!("{ROW} WHERE s.id=?1 AND s.user_id=?2"),
            (&id, &u.id),
        )?
        .ok_or_else(|| gone("planned task"))?;
    Ok(Json(json!({ "run": start(&app, &u.id, &r).await? })))
}
async fn start(app: &S, user: &str, r: &Value) -> R<String> {
    let body = Body(
        json!({ "agent": r["agent"], "goal": r["goal"], "model": r["model"], "folder": r["folder_id"], "effort": r["effort"], "planned": true }),
    );
    let done = agents::launch(app, user, &body).await;
    let (run, error) = match &done {
        Ok(id) => (Some(id.clone()), None),
        Err(e) => (None, Some(e.msg.clone())),
    };
    app.db.exec(
        "UPDATE schedules SET last_run=COALESCE(?2,last_run), last_error=?3 WHERE id=?1",
        (s(&r["id"]), run, error),
    )?;
    done
}
/// Starts what is due. The day is kept first, so that a crash cannot repeat a task for ever.
pub async fn tick(app: &S, at: chrono::DateTime<chrono::Utc>) {
    let sql = ROW.replacen("SELECT ", "SELECT s.user_id,", 1);
    for r in app
        .db
        .rows(&format!("{sql} WHERE s.enabled=1"), [])
        .unwrap_or_default()
    {
        let Some(day) = time(&r).due(at).filter(|d| r["last_day"] != d.as_str()) else {
            continue;
        };
        let weekday = day
            .parse::<chrono::NaiveDate>()
            .map_or(0, |d| d.weekday().number_from_monday());
        if !on(&s(&r["days"]), weekday) {
            continue;
        }
        let _ = app.db.exec(
            "UPDATE schedules SET last_day=?2 WHERE id=?1",
            (s(&r["id"]), &day),
        );
        let user = s(&r["user_id"]);
        if let Err(e) = start(app, &user, &r).await {
            tracing::warn!(event = "planned_task_failed", detail = %e.msg, "schedules");
            // Said in any case, because nobody would notice otherwise.
            app.notify(
                &user,
                "agent",
                &format!("{} could not start", s(&r["name"])),
                &e.msg,
                None,
            );
        }
    }
}
pub async fn clock(app: S) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        crate::access::sweep(&app);
        let now = chrono::Utc::now();
        tick(&app, now).await;
        crate::missions::triggers::tick(&app, now).await;
    }
}
