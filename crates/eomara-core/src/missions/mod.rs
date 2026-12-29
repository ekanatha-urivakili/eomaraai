//! Multi-step Plans (`missions/`): routes, state views, crash-safe restart recovery, and cleanup (Phases 2-4).
pub mod drive;
pub mod plan;
pub mod triggers;

use crate::{
    app::S,
    auth::User,
    db::{Db, new_id, now},
    err::{ApiError, R, bad, gone},
    http::Body,
    llm::s,
    teams::join,
    tools, work,
};
use axum::{
    Json,
    extract::{Path as Part, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Mutex,
};
use tokio::sync::Notify;

pub use drive::wake;

/// Runtime coordination for active Plan drivers.
#[derive(Default)]
pub struct Missions {
    active: Mutex<HashSet<String>>,
    notify: Notify,
}
impl Missions {
    pub(crate) fn claim(&self, id: &str) -> bool {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_string())
    }
    pub(crate) fn release(&self, id: &str) {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
    }
    pub fn ring(&self) {
        self.notify.notify_waiters();
    }
    pub(crate) async fn wait(&self) {
        self.notify.notified().await;
    }
}
pub(crate) struct DriveGuard(pub S, pub String);
impl Drop for DriveGuard {
    fn drop(&mut self) {
        self.0.missions.release(&self.1);
    }
}

pub(crate) fn display_name(m: &Value) -> String {
    let n = s(&m["name"]);
    if n.is_empty() {
        crate::agents::clip_line(&s(&m["goal"]))
    } else {
        n
    }
}

pub(crate) fn event(app: &S, mission_id: &str, node_id: Option<&str>, kind: &str, text: &str) {
    let _ = app.db.exec(
        "INSERT INTO mission_events(mission_id,node_id,kind,text,time) VALUES(?1,?2,?3,?4,?5)",
        (mission_id, node_id, kind, text, now()),
    );
}

pub(crate) fn load_mission_row(app: &S, id: &str) -> R<Option<Value>> {
    app.db.row(
        "SELECT id,user_id,name,goal,state,why,why_code,options AS \"options!j\",rev,folder,worktree AS \"worktree!o\",branch AS \"branch!o\",base,start_tree,tokens_used,tokens_most,ends_at AS \"ends_at!o\",created_at,updated_at FROM missions WHERE id=?1",
        [id],
    )
}

pub(crate) fn load_nodes(app: &S, mission_id: &str) -> R<Vec<Value>> {
    let mut nodes = app.db.rows(
        "SELECT n.id,n.mission_id,n.n,n.kind,n.role,n.title,n.detail,n.model,n.effort AS \"effort!o\",n.state,n.why,n.why_code,n.fixes,n.tainted AS \"tainted!b\",n.sources AS \"sources!j\",n.output,n.cut,n.start_tree,n.result_tree,n.run_id AS \"run_id!o\",n.review_id AS \"review_id!o\",n.created_at,n.updated_at,(SELECT json_group_array(needs_id) FROM mission_needs WHERE node_id=n.id) AS \"needs!j\" FROM mission_nodes n WHERE n.mission_id=?1 ORDER BY n.n",
        [mission_id],
    )?;
    for n in &mut nodes {
        // Attach interrupted actions (Phase 3: pre-execution logged actions with no result) and pending approval.
        if let Some(run_id) = n["run_id"].as_str().map(str::to_string) {
            let interrupted = app.db.rows(
                "SELECT id,seq,tool,args AS \"args!j\",decision,created_at FROM run_steps WHERE run_id=?1 AND decision IN ('approved','auto') AND result IS NULL ORDER BY seq",
                [&run_id],
            )?;
            if !interrupted.is_empty() {
                n["interrupted_actions"] = json!(interrupted);
            }
            if let Some(r) = app.db.row(
                "SELECT state,pending AS \"pending!jo\" FROM runs WHERE id=?1",
                [&run_id],
            )? && !r["pending"].is_null()
            {
                n["asks"] = r["pending"].clone();
            }
        }
    }
    Ok(nodes)
}

pub(crate) fn replace_steps(app: &S, mission_id: &str, steps: &[plan::StepSpec]) -> R<()> {
    app.db.tx(|tx| write_steps(tx, mission_id, steps))
}

fn write_steps(
    tx: &rusqlite::Transaction<'_>,
    mission_id: &str,
    steps: &[plan::StepSpec],
) -> R<()> {
    let ts = now();
    tx.execute(
        "DELETE FROM mission_needs WHERE mission_id=?1",
        [mission_id],
    )?;
    tx.execute(
        "DELETE FROM mission_nodes WHERE mission_id=?1",
        [mission_id],
    )?;
    let mut id_by_n: HashMap<usize, String> = HashMap::with_capacity(steps.len());
    for st in steps {
        let nid = new_id();
        id_by_n.insert(st.n, nid.clone());
        tx.execute(
                "INSERT INTO mission_nodes(id,mission_id,n,kind,role,title,detail,model,effort,state,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'todo',?10,?10)",
                rusqlite::params![
                    &nid,
                    mission_id,
                    st.n as i64,
                    &st.kind,
                    &st.role,
                    &st.title,
                    &st.detail,
                    &st.model,
                    &st.effort,
                    &ts
                ],
            )?;
    }
    for st in steps {
        let nid = &id_by_n[&st.n];
        for &need_n in &st.needs {
            if let Some(dep_id) = id_by_n.get(&need_n) {
                tx.execute(
                    "INSERT INTO mission_needs(mission_id,node_id,needs_id) VALUES(?1,?2,?3)",
                    (mission_id, nid, dep_id),
                )?;
            }
        }
    }
    Ok(())
}

/// Phase 3: Crash-safe restart reconciliation called in `App::build` (no git, no model calls, NF-8, LR-19, SR-15).
pub fn after_a_restart(db: &Db) -> R<()> {
    let ts = now();
    // 1. Planning Plans fail cleanly on restart.
    db.exec(
        "UPDATE missions SET state='failed', why='The engine was restarted while planning.', why_code='restart', updated_at=?1 WHERE state='planning'",
        [&ts],
    )?;
    // 2. Running Plans pause cleanly — never auto-resume (D8).
    db.exec(
        "UPDATE missions SET state='paused', why='The engine was restarted.', why_code='restart', updated_at=?1 WHERE state='running'",
        [&ts],
    )?;
    // 3. Reconcile any step that was working or waiting for approval.
    let open_nodes = db.rows(
        "SELECT id,mission_id,n,kind,sources AS \"sources!j\",run_id AS \"run_id!o\",review_id AS \"review_id!o\" FROM mission_nodes WHERE state IN ('working','asking')",
        [],
    )?;
    for n in open_nodes {
        let nid = s(&n["id"]);
        let mid = s(&n["mission_id"]);
        let kind = s(&n["kind"]);
        // Also find a run or review linked via node_id in case crash happened before run_id was written on the node.
        if kind == "agent" {
            let run = db.row(
                "SELECT id,state,COALESCE(final_answer,'') AS answer,tainted AS \"tainted!b\",origin AS \"origin!j\" FROM runs WHERE id=COALESCE(?1,'') OR node_id=?2 ORDER BY created_at DESC LIMIT 1",
                (n["run_id"].as_str(), &nid),
            )?;
            if let Some(r) = run {
                let rid = s(&r["id"]);
                if s(&r["state"]) == "done" {
                    let mut origin = crate::handoff::Origin::default();
                    origin.add(&n["sources"]);
                    origin.add(&r["origin"]);
                    db.exec(
                        "UPDATE mission_nodes SET state='done', run_id=?2, output=?3, tainted=MAX(tainted,?4), updated_at=?5, sources=?6 WHERE id=?1",
                        (&nid, &rid, s(&r["answer"]), r["tainted"] == true, &ts, origin.encoded()),
                    )?;
                    continue;
                }
                db.exec(
                    "UPDATE mission_nodes SET state='stuck', run_id=?2, why='Interrupted by a restart of the engine.', why_code='restart', updated_at=?3 WHERE id=?1",
                    (&nid, &rid, &ts),
                )?;
                let _ = db.exec(
                    "INSERT INTO mission_events(mission_id,node_id,kind,text,time) VALUES(?1,?2,'restart','Step was interrupted by a restart.',?3)",
                    (&mid, &nid, &ts),
                );
                continue;
            }
        } else if kind == "review" {
            let rev = db.row(
                "SELECT id,status,COALESCE(summary,'') AS summary FROM reviews WHERE id=COALESCE(?1,'') OR node_id=?2 ORDER BY created_at DESC LIMIT 1",
                (n["review_id"].as_str(), &nid),
            )?;
            if let Some(r) = rev {
                let rid = s(&r["id"]);
                if s(&r["status"]) == "done" {
                    db.exec(
                        "UPDATE mission_nodes SET state='done', review_id=?2, output=?3, tainted=1, updated_at=?4 WHERE id=?1",
                        (&nid, &rid, s(&r["summary"]), &ts),
                    )?;
                    continue;
                }
                db.exec(
                    "UPDATE mission_nodes SET state='stuck', review_id=?2, why='Interrupted by a restart of the engine.', why_code='restart', updated_at=?3 WHERE id=?1",
                    (&nid, &rid, &ts),
                )?;
                continue;
            }
        }
        db.exec(
            "UPDATE mission_nodes SET state='stuck', why='Interrupted by a restart of the engine.', why_code='restart', updated_at=?2 WHERE id=?1",
            (&nid, &ts),
        )?;
    }
    Ok(())
}

/// Removes all Plans and their isolated copies for an account (NF-9, called in `data::account_delete`).
pub async fn remove_all(app: &S, user: &str) -> R<()> {
    let rows = app.db.rows(
        "SELECT id,folder,worktree AS \"worktree!o\",branch AS \"branch!o\" FROM missions WHERE user_id=?1",
        [user],
    )?;
    for r in rows {
        let id = s(&r["id"]);
        stop_active_children(app, &id).await;
        if let Some(wt) = r["worktree"].as_str().filter(|x| !x.is_empty()) {
            let folder_str = s(&r["folder"]);
            let repo = Path::new(&folder_str);
            let _ = work::remove(app, repo, Path::new(wt), &s(&r["branch"])).await;
            let _ = join::forget(repo, &id).await;
        }
    }
    app.db
        .exec("DELETE FROM missions WHERE user_id=?1", [user])?;
    app.db
        .exec("DELETE FROM mission_triggers WHERE user_id=?1", [user])?;
    Ok(())
}

async fn stop_active_children(app: &S, mission_id: &str) {
    let run_ids = app
        .db
        .rows(
            "SELECT r.id FROM runs r JOIN mission_nodes n ON n.id=r.node_id WHERE n.mission_id=?1 AND r.state NOT IN ('done','halted')",
            [mission_id],
        )
        .unwrap_or_default();
    for r in run_ids {
        app.runs.cancel(&s(&r["id"]));
    }
    let rev_ids = app
        .db
        .rows(
            "SELECT r.id FROM reviews r JOIN mission_nodes n ON n.id=r.node_id WHERE n.mission_id=?1 AND r.status='running'",
            [mission_id],
        )
        .unwrap_or_default();
    for r in rev_ids {
        app.runs.cancel(&s(&r["id"]));
    }
}

pub(crate) async fn create_from_body(app: &S, user: &str, b: &Body, auto_start: bool) -> R<String> {
    let goal = b.str("goal").trim().to_string();
    if goal.is_empty() || goal.chars().count() > 8000 {
        return Err(bad("The goal must have 1 to 8000 characters."));
    }
    let name = b.str("name").trim().chars().take(120).collect::<String>();
    let mode = b.0["mode"].as_str().unwrap_or("ask");
    if mode == "turbo" {
        return Err(bad("Turbo mode is not available in a Plan."));
    }
    if !matches!(mode, "ask" | "edits" | "plan" | "auto") {
        return Err(bad("The mode must be ask, edits, plan or auto."));
    }

    let folder_id = b.str("folder_id");
    let folder_path = if !folder_id.is_empty() {
        let f = tools::folder(app, user, &folder_id)?;
        f.root.display().to_string()
    } else {
        String::new()
    };
    let knowledge_id = b.str("knowledge_id");
    if !knowledge_id.is_empty() {
        crate::knowledge::open_id(app, user, &knowledge_id, None)?;
    }

    let tokens_most = b.0["tokens_most"]
        .as_i64()
        .unwrap_or(200_000)
        .clamp(drive::MIN_STEP_TOKENS, 5_000_000);
    let ends_at = b.0["minutes"]
        .as_i64()
        .filter(|m| *m > 0)
        .map(|m| crate::db::after(m.min(24 * 60) * 60));

    let has_steps = b.0["steps"].as_array().is_some_and(|a| !a.is_empty());
    let ai_plan = b.0["propose"] == true || !has_steps;
    let validated_steps = if has_steps {
        let parsed = plan::parse_steps(&b.0["steps"])?;
        Some(plan::validate(&parsed, mode)?)
    } else {
        None
    };

    let options = json!({
        "mode": mode,
        "model": b.str("model"),
        "folder_id": folder_id,
        "knowledge_id": knowledge_id,
        "max_cloud": b.0["max_cloud"].as_u64().unwrap_or(3).clamp(1, 6),
        "ai_proposed": ai_plan,
        "trigger_id": b.0["trigger_id"],
        "trigger_event": b.0["trigger_event"],
        "tainted": b.0["tainted"] == true,
    });

    let id = new_id();
    let ts = now();
    let initial_state = if ai_plan {
        "planning"
    } else if auto_start {
        "running"
    } else {
        "ready"
    };
    app.db.exec(
        "INSERT INTO missions(id,user_id,name,goal,state,options,folder,tokens_most,ends_at,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10)",
        rusqlite::params![
            &id,
            user,
            &name,
            &goal,
            initial_state,
            options.to_string(),
            &folder_path,
            tokens_most,
            &ends_at,
            &ts
        ],
    )?;
    if let Some(steps) = &validated_steps {
        replace_steps(app, &id, steps)?;
    }
    app.audit(user, "mission.create", None, Some(initial_state), None);
    event(app, &id, None, "created", "Plan created.");

    if ai_plan {
        let (a, u, mid, g, md, model_opt) = (
            app.clone(),
            user.to_string(),
            id.clone(),
            goal,
            mode.to_string(),
            b.0["model"].as_str().map(str::to_string),
        );
        let (has_f, has_k) = (!folder_id.is_empty(), !knowledge_id.is_empty());
        tokio::spawn(async move {
            let _ =
                plan::propose(&a, &u, &mid, &g, &md, (has_f, has_k), model_opt.as_deref()).await;
        });
    }
    Ok(id)
}

fn mission_view(app: &S, user: &str, id: &str) -> R<Value> {
    let m = app
        .db
        .row(
            "SELECT id,user_id,name,goal,state,why,why_code,options AS \"options!j\",rev,folder,worktree AS \"worktree!o\",branch AS \"branch!o\",base,start_tree,tokens_used,tokens_most,ends_at AS \"ends_at!o\",created_at,updated_at FROM missions WHERE id=?1 AND user_id=?2",
            (id, user),
        )?
        .ok_or_else(|| gone("plan"))?;
    let nodes = load_nodes(app, id)?;
    let mut events = app.db.rows(
        "SELECT id,node_id AS \"node_id!o\",kind,text,time FROM mission_events WHERE mission_id=?1 ORDER BY id DESC LIMIT 100",
        [id],
    )?;
    events.reverse();
    let mark = format!(
        "{}:{}:{}",
        m["rev"],
        s(&m["updated_at"]),
        events.last().and_then(|e| e["id"].as_i64()).unwrap_or(0)
    );
    Ok(json!({
        "mission": m,
        "nodes": nodes,
        "events": events,
        "mark": mark,
    }))
}

pub async fn list(State(app): State<S>, u: User) -> R<Json<Value>> {
    let rows = app.db.rows(
        "SELECT id,name,goal,state,why,why_code,rev,folder,tokens_used,tokens_most,created_at,updated_at,(SELECT COUNT(*) FROM mission_nodes WHERE mission_id=missions.id) AS total_steps,(SELECT COUNT(*) FROM mission_nodes WHERE mission_id=missions.id AND state='done') AS done_steps FROM missions WHERE user_id=?1 ORDER BY updated_at DESC LIMIT 50",
        [&u.id],
    )?;
    Ok(Json(json!({ "missions": rows })))
}

pub async fn create(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let id = create_from_body(&app, &u.id, &b, false).await?;
    Ok((StatusCode::CREATED, Json(mission_view(&app, &u.id, &id)?)).into_response())
}

pub async fn get(
    State(app): State<S>,
    u: User,
    Part(id): Part<String>,
    Query(q): Query<HashMap<String, String>>,
) -> R<Response> {
    let v = mission_view(&app, &u.id, &id)?;
    if let Some(since) = q.get("since")
        && s(&v["mark"]) == *since
    {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    Ok(Json(v).into_response())
}

pub async fn patch(
    State(app): State<S>,
    u: User,
    Part(id): Part<String>,
    b: Body,
) -> R<Json<Value>> {
    let m = app
        .db
        .row(
            "SELECT id,state,rev,options AS \"options!j\" FROM missions WHERE id=?1 AND user_id=?2",
            (&id, &u.id),
        )?
        .ok_or_else(|| gone("plan"))?;
    let expected_rev = b.0["rev"]
        .as_i64()
        .ok_or_else(|| bad("Include the current rev to edit a Plan."))?;
    if m["rev"].as_i64() != Some(expected_rev) {
        return Err(stale_revision());
    }
    if !matches!(s(&m["state"]).as_str(), "ready" | "failed" | "paused") {
        return Err(bad("Only a ready, paused or failed Plan can be edited."));
    }
    if m["state"] == "paused" && b.has("steps") {
        return Err(bad(
            "Start a new Plan to change the steps of a paused Plan.",
        ));
    }
    let mode = b.0["mode"]
        .as_str()
        .or_else(|| m["options"]["mode"].as_str())
        .unwrap_or("ask");
    let steps = if b.has("steps") {
        let parsed = plan::parse_steps(&b.0["steps"])?;
        Some(plan::validate(&parsed, mode)?)
    } else {
        None
    };
    let mut opts = m["options"].clone();
    if b.has("mode") {
        if mode == "turbo" {
            return Err(bad("Turbo mode is not available in a Plan."));
        }
        opts["mode"] = json!(mode);
    }
    if b.has("model") {
        opts["model"] = json!(b.str("model"));
    }
    let name = b.0["name"]
        .as_str()
        .map(|x| x.trim().chars().take(120).collect::<String>());
    let goal = b.0["goal"].as_str().map(|x| x.trim().to_string());
    if let Some(g) = &goal
        && (g.is_empty() || g.chars().count() > 8000)
    {
        return Err(bad("The goal must have 1 to 8000 characters."));
    }
    let new_state = if s(&m["state"]) == "failed" && b.has("steps") {
        "ready".to_string()
    } else {
        s(&m["state"])
    };
    app.db.tx(|tx| {
        let updated = tx.execute(
            "UPDATE missions SET name=COALESCE(?3,name), goal=COALESCE(?4,goal), options=?5, state=?6, rev=rev+1, updated_at=?7 WHERE id=?1 AND user_id=?2 AND rev=?8 AND state=?9",
            (&id, &u.id, name, goal, opts.to_string(), &new_state, now(), expected_rev, s(&m["state"])),
        )?;
        if updated == 0 {
            return Err(stale_revision());
        }
        if let Some(steps) = &steps {
            write_steps(tx, &id, steps)?;
        }
        Ok(())
    })?;
    Ok(Json(mission_view(&app, &u.id, &id)?))
}

pub async fn start(
    State(app): State<S>,
    u: User,
    Part(id): Part<String>,
    b: Body,
) -> R<Json<Value>> {
    let m = app
        .db
        .row(
            "SELECT id,state,rev FROM missions WHERE id=?1 AND user_id=?2",
            (&id, &u.id),
        )?
        .ok_or_else(|| gone("plan"))?;
    let expected_rev = b.0["rev"]
        .as_i64()
        .ok_or_else(|| bad("Include the rev you reviewed to start this Plan."))?;
    if m["rev"].as_i64() != Some(expected_rev) {
        return Err(stale_revision());
    }
    if !matches!(s(&m["state"]).as_str(), "ready" | "paused") {
        return Err(bad("Only a ready or paused Plan can be started."));
    }
    let count = app.db.int(
        "SELECT COUNT(*) FROM mission_nodes WHERE mission_id=?1",
        [&id],
    )?;
    if count == 0 {
        return Err(bad("Add at least one step before starting."));
    }
    let updated = app.db.exec(
        "UPDATE missions SET state='running', why='', why_code='', rev=rev+1, updated_at=?3 WHERE id=?1 AND user_id=?2 AND rev=?4 AND state IN ('ready','paused')",
        (&id, &u.id, now(), expected_rev),
    )?;
    if updated == 0 {
        return Err(stale_revision());
    }
    event(&app, &id, None, "started", "Plan started.");
    app.audit(&u.id, "mission.start", None, None, None);
    drive::wake(&app, &id);
    Ok(Json(mission_view(&app, &u.id, &id)?))
}

fn stale_revision() -> ApiError {
    ApiError::new(
        409,
        "This Plan changed. Reload and review it before continuing.",
    )
    .code("stale_rev")
}

pub async fn pause(State(app): State<S>, u: User, Part(id): Part<String>) -> R<Json<Value>> {
    let updated = app.db.exec(
        "UPDATE missions SET state='paused', why='Paused by the person.', why_code='paused', rev=rev+1, updated_at=?3 WHERE id=?1 AND user_id=?2 AND state='running'",
        (&id, &u.id, now()),
    )?;
    if updated == 0 {
        // Verify ownership for 404 vs 400.
        app.db
            .row(
                "SELECT 1 AS x FROM missions WHERE id=?1 AND user_id=?2",
                (&id, &u.id),
            )?
            .ok_or_else(|| gone("plan"))?;
        return Err(bad("Only a running Plan can be paused."));
    }
    event(&app, &id, None, "paused", "Paused by the person.");
    app.missions.ring();
    Ok(Json(mission_view(&app, &u.id, &id)?))
}

pub async fn stop(State(app): State<S>, u: User, Part(id): Part<String>) -> R<Json<Value>> {
    let m = app
        .db
        .row(
            "SELECT id,state FROM missions WHERE id=?1 AND user_id=?2",
            (&id, &u.id),
        )?
        .ok_or_else(|| gone("plan"))?;
    if matches!(s(&m["state"]).as_str(), "finished" | "stopped") {
        return Ok(Json(mission_view(&app, &u.id, &id)?));
    }
    app.db.exec(
        "UPDATE missions SET state='stopped', why='Stopped by the person.', why_code='stopped', rev=rev+1, updated_at=?3 WHERE id=?1 AND user_id=?2",
        (&id, &u.id, now()),
    )?;
    // Immediately cancel all active runs and reviews of this Plan (SR-17).
    stop_active_children(&app, &id).await;
    event(&app, &id, None, "stopped", "Plan stopped.");
    app.audit(&u.id, "mission.stop", None, None, None);
    app.missions.ring();
    Ok(Json(mission_view(&app, &u.id, &id)?))
}

/// Phase 3: Retry a stuck step from its kept pre-step git tree (`start_tree`) and resume the Plan (LR-20, US-17).
pub async fn node_again(
    State(app): State<S>,
    u: User,
    Part((id, n)): Part<(String, i64)>,
) -> R<Json<Value>> {
    let m = app
        .db
        .row(
            "SELECT id,state,worktree AS \"worktree!o\" FROM missions WHERE id=?1 AND user_id=?2",
            (&id, &u.id),
        )?
        .ok_or_else(|| gone("plan"))?;
    if matches!(s(&m["state"]).as_str(), "finished" | "stopped") {
        return Err(bad("This Plan is already closed."));
    }
    let node = app
        .db
        .row(
            "SELECT id,state,start_tree FROM mission_nodes WHERE mission_id=?1 AND n=?2",
            (&id, n),
        )?
        .ok_or_else(|| gone("step"))?;
    if s(&node["state"]) != "stuck" {
        return Err(bad("Only a stuck step can be tried again."));
    }
    let start_tree = s(&node["start_tree"]);
    if let Some(wt) = m["worktree"].as_str().filter(|w| !w.is_empty())
        && !start_tree.is_empty()
    {
        drive::restore_tree(Path::new(wt), &start_tree).await?;
    }
    let nid = s(&node["id"]);
    app.db.exec(
        "UPDATE mission_nodes SET state='todo', why='', why_code='', run_id=NULL, review_id=NULL, updated_at=?2 WHERE id=?1",
        (&nid, now()),
    )?;
    app.db.exec(
        "UPDATE missions SET state='running', why='', why_code='', rev=rev+1, updated_at=?2 WHERE id=?1",
        (&id, now()),
    )?;
    event(
        &app,
        &id,
        Some(&nid),
        "again",
        &format!("Retrying step {n} from its saved state."),
    );
    drive::wake(&app, &id);
    Ok(Json(mission_view(&app, &u.id, &id)?))
}

/// Phase 3: Leave out a stuck step and let the Plan continue (US-17).
pub async fn node_leave(
    State(app): State<S>,
    u: User,
    Part((id, n)): Part<(String, i64)>,
) -> R<Json<Value>> {
    let m = app
        .db
        .row(
            "SELECT id,state FROM missions WHERE id=?1 AND user_id=?2",
            (&id, &u.id),
        )?
        .ok_or_else(|| gone("plan"))?;
    if matches!(s(&m["state"]).as_str(), "finished" | "stopped") {
        return Err(bad("This Plan is already closed."));
    }
    let node = app
        .db
        .row(
            "SELECT id,state FROM mission_nodes WHERE mission_id=?1 AND n=?2",
            (&id, n),
        )?
        .ok_or_else(|| gone("step"))?;
    if !matches!(s(&node["state"]).as_str(), "stuck" | "todo") {
        return Err(bad("Only a stuck or pending step can be left out."));
    }
    let nid = s(&node["id"]);
    app.db.exec(
        "UPDATE mission_nodes SET state='dropped', why='Left out by the person.', why_code='dropped', updated_at=?2 WHERE id=?1",
        (&nid, now()),
    )?;
    if s(&m["state"]) == "paused" {
        app.db.exec(
            "UPDATE missions SET state='running', why='', why_code='', rev=rev+1, updated_at=?2 WHERE id=?1",
            (&id, now()),
        )?;
        drive::wake(&app, &id);
    }
    event(
        &app,
        &id,
        Some(&nid),
        "dropped",
        &format!("Step {n} left out."),
    );
    Ok(Json(mission_view(&app, &u.id, &id)?))
}

/// Deletes a closed Plan and cleans up its isolated copy (SR-17, US-15).
pub async fn remove(State(app): State<S>, u: User, Part(id): Part<String>) -> R<Json<Value>> {
    let m = app
        .db
        .row(
            "SELECT id,state,folder,worktree AS \"worktree!o\",branch AS \"branch!o\" FROM missions WHERE id=?1 AND user_id=?2",
            (&id, &u.id),
        )?
        .ok_or_else(|| gone("plan"))?;
    if !matches!(
        s(&m["state"]).as_str(),
        "finished" | "stopped" | "failed" | "ready"
    ) {
        return Err(bad("Stop this Plan before deleting it."));
    }
    if let Some(wt) = m["worktree"].as_str().filter(|x| !x.is_empty()) {
        let folder_str = s(&m["folder"]);
        let repo = Path::new(&folder_str);
        let _ = work::remove(&app, repo, Path::new(wt), &s(&m["branch"])).await;
        let _ = join::forget(repo, &id).await;
    }
    app.db.exec(
        "DELETE FROM missions WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
    )?;
    Ok(Json(json!({ "ok": true })))
}
