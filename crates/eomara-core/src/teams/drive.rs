//! What moves a team on. For each team at work there is one loop here. It asks `rules.rs` what comes next, gives tasks to
//! agents, and puts together what they made. It is no model, so it costs nothing and does the same thing every time.
use super::{
    Card, Team, cards, check, drop_copy, join, model_of, place_of, plan, ready,
    rules::{self, At, Limits, Move, Place},
    shared::Shared,
    team, tell, tidy_up,
};
use crate::{
    agents::{self, Managed},
    app::S,
    db::{after, now},
    err::{ApiError, R},
    guard::{clip, wrap_untrusted},
    http::Body,
    llm::{is_cloud, s},
    tools,
};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::Ordering},
    time::{Duration, Instant},
};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// What the engine remembers of a team only while it runs.
#[derive(Default)]
pub struct Live {
    bell: Notify,
    /// Whether its loop goes on.
    looped: Mutex<bool>,
    /// Tasks that are checked right now.
    busy: Mutex<HashSet<String>>,
    /// Ends the checks when the team is stopped.
    halt: Mutex<CancellationToken>,
    /// Only one task at a time is put into the team copy.
    pub join: tokio::sync::Mutex<()>,
    /// What the person was told about already.
    told: Mutex<HashSet<String>>,
}
impl Live {
    /// Ends with the next stop of the team.
    pub fn halting(&self) -> CancellationToken {
        self.halt.lock().unwrap().clone()
    }
    pub fn stop_checks(&self) {
        std::mem::take(&mut *self.halt.lock().unwrap()).cancel();
    }
}
/// A provider that has too much to do is left alone for a while.
struct Rest {
    until: Instant,
    times: u32,
}
#[derive(Default)]
pub struct Teams {
    all: Mutex<HashMap<String, Arc<Live>>>,
    /// Ports and other things that commands of teams share.
    pub shared: Arc<Shared>,
    /// What a check does right now, by its task.
    stages: Mutex<HashMap<String, &'static str>>,
    rest: Mutex<HashMap<String, Rest>>,
    pub(crate) pulses: super::live::Pulses,
}
impl Teams {
    pub fn of(&self, id: &str) -> Arc<Live> {
        self.all
            .lock()
            .unwrap()
            .entry(id.into())
            .or_default()
            .clone()
    }
    /// Whether a team works, for anybody.
    pub fn any(&self) -> bool {
        self.all
            .lock()
            .unwrap()
            .values()
            .any(|l| *l.looped.lock().unwrap())
    }
    /// Lets every team look again whether there is a free place.
    pub fn ring(&self) {
        for l in self.all.lock().unwrap().values() {
            l.bell.notify_one();
        }
    }
    pub fn stage(&self, card: &str, what: &'static str) {
        self.stages.lock().unwrap().insert(card.into(), what);
    }
    pub fn stage_of(&self, card: &str) -> Option<&'static str> {
        self.stages.lock().unwrap().get(card).copied()
    }
    fn resting(&self, provider: &str) -> bool {
        self.rest
            .lock()
            .unwrap()
            .get(provider)
            .is_some_and(|r| r.until > Instant::now())
    }
    /// How long a provider is left alone now. Nothing after too many times.
    fn put_to_rest(&self, provider: &str) -> Option<Duration> {
        let mut all = self.rest.lock().unwrap();
        let r = all.entry(provider.into()).or_insert(Rest {
            until: Instant::now(),
            times: 0,
        });
        if r.until > Instant::now() {
            return Some(r.until - Instant::now()); // another task has met the same trouble
        }
        r.times += 1;
        if r.times > 5 {
            all.remove(provider);
            return None;
        }
        let d = Duration::from_secs(30 << (r.times - 1));
        r.until = Instant::now() + d;
        Some(d)
    }
    fn answered(&self, provider: &str) {
        let mut all = self.rest.lock().unwrap();
        if all.get(provider).is_some_and(|r| r.until <= Instant::now()) {
            all.remove(provider);
        }
    }
}
/// Something happened to a team. Starts its loop when there is none.
pub fn wake(app: &S, id: &str) {
    let live = app.teams.of(id);
    live.bell.notify_one();
    if app.stopping.load(Ordering::Relaxed)
        || std::mem::replace(&mut *live.looped.lock().unwrap(), true)
    {
        return;
    }
    let (app, id) = (app.clone(), id.to_string());
    tokio::spawn(async move {
        {
            let _awake = crate::awake::hold(&app);
            while !app.stopping.load(Ordering::Relaxed) {
                match turn(&app, &id, &live).await {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(e) if e.status == 404 => break, // it was deleted
                    Err(e) => {
                        tracing::warn!(event = "team_trouble", "{}", e.msg);
                        if let Ok(t) = team(&app, &id) {
                            let _ = pause(&app, &t, Some(&e.msg), e.code);
                        }
                        break;
                    }
                }
                // The bell rings when something happens. The clock is for limits, and in case a ring was missed.
                tokio::select! { () = live.bell.notified() => {}, () = tokio::time::sleep(Duration::from_secs(3)) => {} }
            }
        }
        *live.looped.lock().unwrap() = false;
        // It may have been started again just when the loop ended.
        if !app.stopping.load(Ordering::Relaxed)
            && team(&app, &id).is_ok_and(|t| t.state == "running")
        {
            wake(&app, &id);
        }
    });
}
pub fn pause(app: &S, t: &Team, why: Option<&str>, code: Option<&str>) -> R<()> {
    let n = app.db.exec(
        "UPDATE teams SET state='paused', why=?2, why_code=?3, rev=rev+1, updated_at=?4 WHERE id=?1 AND state='running'",
        (&t.id, why, code, now()),
    )?;
    if n > 0 {
        match why {
            Some(w) => {
                tell(app, &t.id, None, "pause", &format!("Paused. {w}"));
                note(app, t, &format!("{} is paused", t.name), w);
            }
            None => tell(app, &t.id, None, "pause", "You paused the team"),
        }
    }
    wake(app, &t.id);
    Ok(())
}
/// Ends the work of a team at once. The copies stay, so it can go on from there.
pub async fn stop(app: &S, t: &Team, state: &str, why: Option<&str>, code: Option<&str>) -> R<()> {
    let n = app.db.exec(
        "UPDATE teams SET state=?2, why=?3, why_code=?4, rev=rev+1, updated_at=?5 WHERE id=?1 AND state IN ('running','paused','planning')",
        (&t.id, state, why, code, now()),
    )?;
    let live = app.teams.of(&t.id);
    live.stop_checks();
    let runs: Vec<String> = cards(app, &t.id)?
        .into_iter()
        .filter(|c| At::read(&c.state) == At::Working)
        .filter_map(|c| c.run_id)
        .collect();
    for _ in 0..250 {
        let left: Vec<_> = runs.iter().filter(|r| app.runs.running(r)).collect();
        if left.is_empty() && live.busy.lock().unwrap().is_empty() {
            break;
        }
        left.iter().for_each(|r| app.runs.cancel(r));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    app.db.exec(
        "UPDATE cards SET state='todo', updated_at=?2 WHERE team_id=?1 AND state='working'",
        (&t.id, now()),
    )?;
    if n > 0 {
        tell(
            app,
            &t.id,
            None,
            "stop",
            &why.map_or("You stopped the team".into(), |w| format!("Paused. {w}")),
        );
        if let Some(w) = why {
            note(app, t, &format!("{} is paused", t.name), w);
        }
    }
    wake(app, &t.id);
    Ok(())
}
fn note(app: &S, t: &Team, title: &str, body: &str) {
    if crate::prefs::wants(app, &t.user_id, "agent_done") {
        app.notify(&t.user_id, "agent", title, body, Some(("team", &t.id)));
    }
}
/// How often the person hears that a team needs them, in seconds. More that comes in between is told together.
const QUIET: i64 = 300;
fn tell_needs(app: &S, t: &Team, live: &Live, l: &[Card]) -> R<()> {
    let now_: HashSet<String> = l
        .iter()
        .filter(|c| c.waits_for_the_person())
        .map(|c| {
            format!(
                "{} {} {}",
                c.id,
                c.state,
                if c.at() == At::Asking {
                    c.updated_at.clone()
                } else {
                    c.tries.to_string()
                }
            )
        })
        .collect();
    let mut told = live.told.lock().unwrap();
    told.retain(|m| now_.contains(m));
    if now_.is_subset(&told) || t.told_at.as_ref().is_some_and(|at| *at > after(-QUIET)) {
        return Ok(());
    }
    let waiting: Vec<&Card> = l.iter().filter(|c| c.waits_for_the_person()).collect();
    *told = now_;
    app.db
        .exec("UPDATE teams SET told_at=?2 WHERE id=?1", (&t.id, now()))?;
    if app.settings(&t.user_id)["notifications"]["agent_approvals"] != false {
        let body = match waiting.as_slice() {
            [c] => format!("Task {}, {}", c.n, c.title),
            l => format!("{} tasks wait for you", l.len()),
        };
        app.notify(
            &t.user_id,
            "agent",
            &format!("{} needs you", t.name),
            &body,
            Some(("team", &t.id)),
        );
    }
    Ok(())
}

/// Looks at the board once, and does what comes next. Returns whether the loop goes on.
async fn turn(app: &S, id: &str, live: &Arc<Live>) -> R<bool> {
    let t = team(app, id)?;
    for c in cards(app, id)? {
        if At::read(&c.state) == At::Working && matches!(c.at.as_deref(), Some("done" | "halted")) {
            ended(app, &t, &c).await?;
        }
    }
    let t = team(app, id)?;
    let l = cards(app, id)?;
    tell_needs(app, &t, live, &l)?;
    let busy = live.busy.lock().unwrap().clone();
    if t.state != "running" {
        // Those at work may finish, and their end is still to be read.
        return Ok(!busy.is_empty() || l.iter().any(|c| At::read(&c.state) == At::Working));
    }
    if t.tokens_most.is_some_and(|m| t.tokens_used >= m) {
        stop(
            app,
            &t,
            "paused",
            Some("The limit for tokens is reached. Allow more to go on."),
            Some("tokens"),
        )
        .await?;
        return Ok(true);
    }
    if t.ends_at.as_ref().is_some_and(|e| *e <= now()) {
        stop(
            app,
            &t,
            "paused",
            Some("The time that you gave the team is over."),
            Some("time"),
        )
        .await?;
        return Ok(true);
    }
    // The permission may have ended, or been taken away.
    let f = match tools::folder(app, &t.user_id, &t.folder) {
        Ok(f) if f.writable => f,
        Ok(_) => {
            return halted(
                app,
                &t,
                "Agents may only read this folder now. Allow changes to go on.",
                "read_only",
            )
            .await;
        }
        Err(e) => return halted(app, &t, &e.msg, e.code.unwrap_or("folder")).await,
    };
    let t = prepared(app, t, &f.root).await?;
    if !t.options.tests.is_empty() && t.options.tests_at_start.is_none() {
        test_first(app, &t, live);
        return Ok(true);
    }

    let mut blocked_any = false;
    for c in l
        .iter()
        .filter(|c| c.round == Some(t.round) && At::read(&c.state) == At::Todo)
    {
        if let Some(bad_dep) =
            c.needs
                .iter()
                .find_map(|dep_id| match l.iter().find(|x| x.id == *dep_id) {
                    None => Some("It needs a task that no longer exists.".to_string()),
                    Some(x) if x.state == "dropped" => {
                        Some(format!("It needs task {}, which was left out.", x.n))
                    }
                    Some(x) if At::read(&x.state) == At::Later => {
                        Some(format!("It needs task {}, which was moved to Later.", x.n))
                    }
                    _ => None,
                })
        {
            let n = app.db.exec(
                "UPDATE cards SET state='stuck', why_code='needs', why=?2, updated_at=?3 WHERE id=?1 AND state='todo'",
                (&c.id, &bad_dep, now()),
            )?;
            if n > 0 {
                tell(app, &t.id, Some(&c.id), "stuck", &bad_dep);
                blocked_any = true;
            }
        }
    }
    if blocked_any {
        return Ok(true);
    }

    let now_: Vec<&Card> = l
        .iter()
        .filter(|c| c.round == Some(t.round) || At::read(&c.state) == At::Later)
        .collect();
    let at = |id: &String| now_.iter().position(|c| c.id == *id);
    let board: Vec<rules::Card> = now_
        .iter()
        .map(|c| rules::Card {
            at: c.at(),
            // What it needs may be from an earlier round, and is done then.
            needs: c
                .needs
                .iter()
                .filter(|n| !l.iter().any(|x| x.id == **n && x.state == "done"))
                .map(|n| at(n).unwrap_or(usize::MAX))
                .collect(),
            paths: c.paths.clone(),
            place: place_of(&model_of(app, &t, c)),
            passed: c.passed,
            busy: busy.contains(&c.id),
        })
        .collect();
    let limits = limits(app, &t, &board).await?;
    for m in rules::next(&board, &limits) {
        match m {
            Move::Start(i) => start(app, &t, now_[i], &l, &f, live).await?,
            Move::Passed(i) => {
                app.db.exec(
                    "UPDATE cards SET passed=passed+1 WHERE id=?1",
                    [&now_[i].id],
                )?;
            }
            Move::Check(i) => check(app, &t, now_[i], live),
            Move::Finish => {
                finish(app, &t, &l).await?;
                return Ok(false);
            }
        }
    }
    Ok(true)
}
async fn halted(app: &S, t: &Team, why: &str, code: &str) -> R<bool> {
    stop(app, t, "paused", Some(why), Some(code)).await?;
    Ok(true)
}
async fn limits(app: &S, t: &Team, board: &[rules::Card]) -> R<Limits> {
    // Runs that hold a place now, of all teams, Plans and single tasks.
    let runs = app.db.rows("SELECT user_id,model,card_id,node_id FROM runs WHERE state NOT IN ('done','halted','awaiting_approval') AND agent<>?1", [crate::pilot::ID])?;
    let mut l = Limits {
        local: !runs.iter().any(|r| !is_cloud(&s(&r["model"]))),
        strict: t.options.strict,
        by_hand: t.options.by_hand,
        ..Default::default()
    };
    let (mut any_local, mut local_models) = (false, HashSet::new());
    for c in board.iter().filter(|c| !c.at.closed()) {
        match &c.place {
            Place::Local(m) => {
                any_local = true;
                local_models.insert(m);
            }
            Place::Cloud(p) => {
                let used = runs
                    .iter()
                    .filter(|r| {
                        r["user_id"] == t.user_id.as_str()
                            && (!r["card_id"].is_null() || !r["node_id"].is_null())
                    })
                    .filter(|r| place_of(&s(&r["model"])) == c.place)
                    .count();
                let free = if app.teams.resting(p) {
                    0
                } else {
                    t.options.at_once.saturating_sub(used)
                };
                l.cloud.insert(p.clone(), free);
            }
        }
    }
    l.places = usize::from(any_local)
        + if l.cloud.is_empty() {
            0
        } else {
            t.options.at_once
        };
    // It matters only when tasks have different local models.
    if local_models.len() > 1 && l.local {
        l.loaded = app.llm.loaded().await.into_iter().map(|m| m.0).collect();
    }
    Ok(l)
}
/// The first time: the state that the team starts from, and the copy where everything is put together.
async fn prepared(app: &S, mut t: Team, root: &Path) -> R<Team> {
    if let (Some(a), Some(b)) = (&t.start_tree, &t.team_tree)
        && (!join::exists(root, a).await || !join::exists(root, b).await)
    {
        return Err(ApiError::new(409, "The states of this team are no longer in the project. Its folder may have been replaced.").code("lost"));
    }
    if t.start_tree.is_none() {
        let from = join::snapshot(app, root, t.options.unsaved, t.options.secrets).await?;
        join::keep(root, &t.id, "start", &from.tree).await?;
        join::keep(root, &t.id, "team", &from.tree).await?;
        app.db.exec(
            "UPDATE teams SET base=?2, start_tree=?3, team_tree=?3 WHERE id=?1",
            (&t.id, &from.base, &from.tree),
        )?;
        t = team(app, &t.id)?;
    }
    Ok(t)
}
const FIRST: &str = "the tests before the first task";
/// Runs the tests once before anybody changed something. When they fail, the person decides whether to go on.
fn test_first(app: &S, t: &Team, live: &Arc<Live>) {
    if !live.busy.lock().unwrap().insert(FIRST.into()) {
        return;
    }
    let halt = live.halting();
    let (app, t, live) = (app.clone(), t.clone(), live.clone());
    tokio::spawn(async move {
        let root = PathBuf::from(&t.folder);
        let r = tokio::select! {
            biased;
            () = halt.cancelled() => Ok(true),
            r = async {
                let _one = live.join.lock().await;
                let copy = team_copy(&app, &t, &root).await?;
                check::at_start(&app, &t, &copy).await
            } => r,
        };
        live.busy.lock().unwrap().remove(FIRST);
        let done = match r {
            Ok(true) => Ok(()),
            Ok(false) => pause(
                &app,
                &t,
                Some(
                    "The tests fail already, before the team changed anything. Repair them first, or go on: then failed tests stop nobody.",
                ),
                Some("tests_before"),
            ),
            Err(e) => pause(&app, &t, Some(&e.msg), e.code),
        };
        if let Err(e) = done {
            tracing::warn!(event = "team_trouble", "{}", e.msg);
        }
        live.bell.notify_one();
    });
}
/// What git ignores and the tests need, such as installed packages.
async fn bring(app: &S, t: &Team, root: &Path, copy: &Path) -> R<()> {
    let failed = ready::bring(root, copy, &t.options.bring).await?;
    if !failed.is_empty() {
        tell(
            app,
            &t.id,
            None,
            "bring",
            &format!("Could not be brought along: {}", failed.join(", ")),
        );
    }
    Ok(())
}
async fn team_copy(app: &S, t: &Team, root: &Path) -> R<PathBuf> {
    if let Some(w) = t
        .worktree
        .as_ref()
        .map(PathBuf::from)
        .filter(|w| w.exists())
    {
        return Ok(w);
    }
    let (base, tree) = states(t)?;
    let at = join::copy(app, root, &format!("{}-team", tail(&t.id)), base, tree).await?;
    bring(app, t, root, &at).await?;
    app.db.exec(
        "UPDATE teams SET worktree=?2 WHERE id=?1",
        (&t.id, at.display().to_string()),
    )?;
    Ok(at)
}
fn states(t: &Team) -> R<(&str, &str)> {
    match (&t.base, &t.team_tree) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(crate::err::internal("a team without a start")),
    }
}
/// Paths are short on Windows, so a part of the id has to do.
fn tail(id: &str) -> &str {
    &id[id.len().saturating_sub(12)..]
}

/// Gives a task to an agent.
async fn start(app: &S, t: &Team, c: &Card, all: &[Card], f: &tools::Folder, live: &Live) -> R<()> {
    let n = app.db.exec(
        "UPDATE cards SET state='working', why=NULL, why_code=NULL, run_id=NULL, tries=tries+1, passed=0, updated_at=?2 WHERE id=?1 AND state='todo'",
        (&c.id, now()),
    )?;
    if n == 0 {
        return Ok(());
    }
    let halt = live.halting();
    let res = tokio::select! {
        biased;
        () = halt.cancelled() => {
            let _ = app.db.exec(
                "UPDATE cards SET state='todo', updated_at=?2 WHERE id=?1 AND state='working' AND run_id IS NULL",
                (&c.id, now()),
            );
            return Ok(());
        }
        r = launched(app, t, c, all, f) => r,
    };
    match res {
        Ok(run) => {
            let attached = app.db.tx(|tx| {
                let running: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM teams WHERE id=?1 AND state='running'",
                    [&t.id],
                    |r| r.get(0),
                )?;
                if running == 0 {
                    return Ok(0usize);
                }
                Ok(tx.execute(
                    "UPDATE cards SET run_id=?2 WHERE id=?1 AND state='working'",
                    (&c.id, &run),
                )?)
            })?;
            if attached == 0 {
                app.runs.cancel(&run);
                return Ok(());
            }
            tell(
                app,
                &t.id,
                Some(&c.id),
                "start",
                if c.tries == 0 { "Began" } else { "Began again" },
            );
            Ok(())
        }
        Err(e) => trouble(app, t, c, e.code, &e.msg).await,
    }
}
async fn launched(app: &S, t: &Team, c: &Card, all: &[Card], f: &tools::Folder) -> R<String> {
    let model = model_of(app, t, c);
    agents::check_cloud(Some(f), &model)?;
    // What it did before is still in its copy, unless it has to begin again.
    let old = c
        .worktree
        .as_ref()
        .map(PathBuf::from)
        .filter(|w| w.exists());
    let again = old.is_some() && c.start_tree.is_some();
    let (copy, from) = match (old, &c.start_tree) {
        (Some(w), Some(from)) => (w, from.clone()),
        _ => {
            let (base, tree) = states(t)?;
            let at = join::copy(
                app,
                &f.root,
                &format!("{}-{}", tail(&t.id), c.n),
                base,
                tree,
            )
            .await?;
            bring(app, t, &f.root, &at).await?;
            join::keep(&f.root, &t.id, &format!("{}-start", c.n), tree).await?;
            app.db.exec(
                "UPDATE cards SET worktree=?2, start_tree=?3, result_tree=NULL WHERE id=?1",
                (&c.id, at.display().to_string(), tree),
            )?;
            (at, tree.to_string())
        }
    };
    let still_running = app.db.int(
        "SELECT COUNT(*) FROM teams t JOIN cards c ON c.team_id=t.id WHERE t.id=?1 AND t.state='running' AND c.id=?2 AND c.state='working'",
        (&t.id, &c.id),
    )? > 0;
    if !still_running {
        return Err(crate::err::ApiError::new(409, "The team was stopped.").code("stopped"));
    }
    let more = told(app, t, c, all, (&copy, &from), again, is_cloud(&model)).await?;
    let goal = if c.detail.trim().is_empty() || c.detail.starts_with(c.title.trim_end_matches('…'))
    {
        if c.detail.trim().is_empty() {
            c.title.clone()
        } else {
            c.detail.clone()
        }
    } else {
        format!("{}\n\n{}", c.title, c.detail)
    };
    let body = Body(json!({
        "agent": c.role, "goal": goal, "folder": t.folder, "mode": t.options.mode, "model": model,
        "effort": c.effort.as_ref().or(t.options.effort.as_ref()), "web": t.options.web,
    }));
    let m = Managed {
        team: t.id.clone(),
        card: c.id.clone(),
        mission: None,
        node: None,
        copy: Some(copy),
        more,
        tainted: c.tainted,
        origin: Default::default(),
        // With one place, a finished task passes its answer on anyway, and every tool takes room.
        talks: is_cloud(&model) && t.options.at_once > 1,
    };
    agents::launch_for(app, &t.user_id, &body, Some(m)).await
}
/// What an agent hears about its team. Small models get lost in long texts, so it is short.
async fn told(
    app: &S,
    t: &Team,
    c: &Card,
    all: &[Card],
    (copy, from): (&Path, &str),
    again: bool,
    cloud: bool,
) -> R<String> {
    let mut o = format!(
        "You are one of several agents. Together they work on this goal: {}\nYour part is only the task above. It is task {}.",
        clip(&plan::title_of(&t.goal), 300),
        c.n
    );
    if !c.points.is_empty() {
        o.push_str("\n\nThe task is done when all of this is true:");
        for p in &c.points {
            o.push_str(&format!("\n- {p}"));
        }
    }
    if !c.paths.is_empty() {
        o.push_str(&format!(
            "\n\nThese files and folders belong to your task: {}",
            c.paths.join(", ")
        ));
    }
    let needed: Vec<&Card> = all
        .iter()
        .filter(|x| c.needs.contains(&x.id) && x.state == "done")
        .collect();
    let room = if cloud { 6000 } else { 2400 };
    for x in &needed {
        let files: Vec<&str> = x.files.iter().take(20).map(|f| f.path.as_str()).collect();
        o.push_str(&format!(
            "\n\nTask {}, “{}”, is done, and its work is in your folder. It changed: {}.",
            x.n,
            x.title,
            if files.is_empty() {
                "nothing".into()
            } else {
                files.join(", ")
            }
        ));
        if let Some(n) = x.note.as_ref().filter(|_| !x.tainted) {
            o.push('\n');
            o.push_str(&wrap_untrusted(
                &format!("the answer of task {}", x.n),
                &clip(n, (room / needed.len()).min(1500)),
            ));
        }
    }
    let mine = |p: &String| c.paths.contains(p);
    let others: Vec<String> = all
        .iter()
        .filter(|x| x.id != c.id && !At::read(&x.state).closed() && !x.paths.is_empty())
        .map(|x| {
            format!(
                "{} (task {})",
                x.paths
                    .iter()
                    .filter(|p| !mine(p))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
                x.n
            )
        })
        .filter(|l| !l.starts_with(" ("))
        .take(12)
        .collect();
    if !others.is_empty() {
        o.push_str(&format!(
            "\n\nLeave these alone, other tasks change them: {}",
            others.join("; ")
        ));
    }
    if again {
        let now_ = join::capture(app, copy, from).await?;
        let l = join::changed(copy, from, &now_).await?;
        if !l.is_empty() {
            let l: Vec<String> = l
                .into_iter()
                .take(40)
                .map(|c| format!("{} ({})", c.path, c.state))
                .collect();
            o.push_str(&format!("\n\nYou have worked on this task before. Your changes are in the folder already: {}. Look at them, and go on from there.", l.join(", ")));
        }
        if let Some(n) = c.note.as_ref() {
            o.push_str("\nThis was your answer:\n");
            o.push_str(&wrap_untrusted("your answer", &clip(n, 1500)));
        }
    } else if c.conflicts > 0
        && let (Some(a), Some(b)) = (&c.start_tree, &c.result_tree)
    {
        // Another task was faster, and changed the same lines.
        let old = join::diff(copy, a, b, None).await?;
        o.push_str("\n\nYou did this task before, but another task changed the same lines in the meantime. The folder has the work of the others now. Do your task again there, and keep what they did. This was your change:\n");
        o.push_str(&wrap_untrusted(
            "your earlier change",
            &clip(&old, if cloud { 20_000 } else { 5000 }),
        ));
    }
    let found = check::found(c);
    if c.fixes > 0 && !found.is_empty() {
        o.push_str("\n\nYour work was checked, and this was found. Look at each point yourself. Repair only these points. No new features, no new libraries, and leave everything else as it is.\n");
        o.push_str(&wrap_untrusted(
            "the check",
            &clip(&found, if cloud { 12_000 } else { 5000 }),
        ));
    }
    if let Some(r) = &c.remark {
        o.push_str(&format!("\n\nThis has to be different now:\n{r}"));
    }
    for n in super::unread(app, &c.id)? {
        o.push_str("\n\n");
        o.push_str(&n);
    }
    if !t.options.tests.is_empty() && tools::sandboxed() {
        o.push_str(&format!(
            "\n\nThe tests of the project run with: {}",
            t.options.tests.join(" ")
        ));
    }
    o.push_str("\n\nOther agents work on the other tasks. Do only yours. When a test fails in a file that you did not change, do not repair it: name it in your answer.");
    Ok(o)
}

/// A run of a task has ended.
async fn ended(app: &S, t: &Team, c: &Card) -> R<()> {
    let Some(run) = &c.run_id else { return Ok(()) };
    let r = app
        .db
        .row("SELECT state,model,final_answer,halt_reason,halt_code,tainted AS \"tainted!b\" FROM runs WHERE id=?1", [run])?
        .unwrap_or_default();
    if r["tainted"] == true {
        app.db
            .exec("UPDATE cards SET tainted=1 WHERE id=?1", [&c.id])?;
    }
    if r["state"] == "done" {
        if let Place::Cloud(p) = place_of(&s(&r["model"])) {
            app.teams.answered(&p);
        }
        app.db.exec(
            "UPDATE cards SET state='checking', note=?2, remark=NULL, updated_at=?3 WHERE id=?1 AND state='working'",
            (&c.id, clip(&s(&r["final_answer"]), 8000), now()),
        )?;
        return Ok(());
    }
    // Small models often do the work and then try it again and again. What they made is judged like any other change.
    if r["halt_code"] == "loop" && t.options.second && made_something(app, c).await {
        let n = app.db.exec(
            "UPDATE cards SET state='checking', note=NULL, remark=NULL, updated_at=?2 WHERE id=?1 AND state='working'",
            (&c.id, now()),
        )?;
        if n > 0 {
            let text = "It began to repeat itself and was stopped. What it made is checked";
            tell(app, &t.id, Some(&c.id), "loop", text);
        }
        return Ok(());
    }
    trouble(app, t, c, r["halt_code"].as_str(), &s(&r["halt_reason"])).await
}
async fn made_something(app: &S, c: &Card) -> bool {
    let (Some(from), Some(w)) = (&c.start_tree, &c.worktree) else {
        return false;
    };
    matches!(join::capture(app, Path::new(w), from).await, Ok(now) if now != *from)
}
/// A task could not begin or did not get to its end. When others would meet the same trouble, the whole team waits.
async fn trouble(app: &S, t: &Team, c: &Card, code: Option<&str>, why: &str) -> R<()> {
    let back = |state: &str, why: Option<&str>, code: Option<&str>| {
        app.db.exec(
            "UPDATE cards SET state=?2, why=?3, why_code=?4, updated_at=?5 WHERE id=?1 AND state='working'",
            (&c.id, state, why, code, now()),
        )
    };
    match code {
        Some("stopped") if t.state != "running" => {
            back("todo", None, None)?;
        }
        Some("stopped") => {
            back("stuck", Some("You stopped it."), code)?;
            tell(app, &t.id, Some(&c.id), "stop", "You stopped this task");
        }
        Some("provider_busy") => {
            let Place::Cloud(p) = place_of(&model_of(app, t, c)) else {
                back("stuck", Some(why), code)?;
                return Ok(());
            };
            match app.teams.put_to_rest(&p) {
                Some(d) => {
                    let when = (chrono::Local::now() + d).format("%H:%M");
                    let why = format!(
                        "{} It tries again at {when}.",
                        why.trim_end_matches(" Try again in a moment.")
                    );
                    back("todo", Some(&why), code)?;
                    tell(app, &t.id, Some(&c.id), "wait", &why);
                }
                None => {
                    back("todo", None, None)?;
                    pause(app, t, Some(why), code)?;
                }
            }
        }
        Some(
            "provider_key" | "ollama_down" | "model_missing" | "model_off" | "cloud_locked"
            | "expired" | "read_only",
        ) => {
            back("todo", None, None)?;
            pause(app, t, Some(why), code)?;
        }
        _ => {
            let why = match code {
                Some("steps") => "It needed more steps than it had.",
                Some("loop") => {
                    "It got stuck in a loop, because it asked for the same thing three times."
                }
                Some("unanswered") => "Nobody answered its question for a day.",
                _ => why,
            };
            back("stuck", Some(why), Some(code.unwrap_or("failed")))?;
            tell(app, &t.id, Some(&c.id), "stuck", why);
        }
    }
    Ok(())
}

/// Checks a finished task beside the loop, because tests can take minutes and others go on meanwhile.
fn check(app: &S, t: &Team, c: &Card, live: &Arc<Live>) {
    if !live.busy.lock().unwrap().insert(c.id.clone()) {
        return;
    }
    let halt = live.halting();
    let (app, t, c, live) = (app.clone(), t.clone(), c.clone(), live.clone());
    tokio::spawn(async move {
        // Only fixed words, never the title of a task.
        let about = [("eomara.operation", "check a task of a team")];
        let span = app.llm.trace.begin("check task".to_string(), &about);
        let r = tokio::select! {
            biased;
            () = halt.cancelled() => Ok(()),
            r = put_together(&app, &t, &c, &live) => r,
        };
        span.end(r.is_ok());
        if let Err(e) = r {
            tracing::warn!(event = "team_check_failed", "{}", e.msg);
            let _ = to(&app, &t, &c, "stuck", &e.msg, "failed");
        }
        app.teams.stages.lock().unwrap().remove(&c.id);
        live.busy.lock().unwrap().remove(&c.id);
        live.bell.notify_one();
    });
}
/// Moves a task that is checked to where the person has to look at it.
fn to(app: &S, t: &Team, c: &Card, state: &str, why: &str, code: &str) -> R<()> {
    let n = app.db.exec(
        "UPDATE cards SET state=?2, why=?3, why_code=?4, updated_at=?5 WHERE id=?1 AND state='checking'",
        (&c.id, state, why, code, now()),
    )?;
    if n > 0 {
        tell(app, &t.id, Some(&c.id), state, why);
    }
    Ok(())
}
/// Why a person has to look at a change first. Nothing for most of them.
fn look_first(t: &Team, c: &Card, files: &[join::Changed]) -> Option<(String, &'static str)> {
    if files.is_empty() {
        return None;
    }
    let named = |f: &dyn Fn(&str) -> bool| files.iter().map(|x| x.path.as_str()).find(|p| f(p));
    if let Some(p) = named(&|p| tools::starts_programs(p)) {
        return Some((
            format!("It changed {p}, which can start programs on this computer. Look at it first."),
            "programs",
        ));
    }
    if let Some(p) = named(&|p| crate::repo::names_packages(p)) {
        return Some((
            format!("It changed {p}, which names packages that are installed. Look at it first."),
            "packages",
        ));
    }
    if c.tainted {
        return Some((
            "It read text from outside this computer, so its change needs your eyes.".into(),
            "outside",
        ));
    }
    if t.options.strict
        && !c.paths.is_empty()
        && let Some(p) = named(&|p| !c.paths.iter().any(|x| rules::inside(p, x)))
    {
        return Some((
            format!("It also changed {p}, which does not belong to this task."),
            "paths",
        ));
    }
    t.options
        .look
        .then(|| ("Finished. Look at the change.".into(), "look"))
}
async fn put_together(app: &S, t: &Team, c: &Card, live: &Live) -> R<()> {
    let root = PathBuf::from(&t.folder);
    let Some(from) = c.start_tree.clone() else {
        return Err(crate::err::internal("a task without a start"));
    };
    // What the person accepted is what counts, and not what the copy may have by now.
    let to_ = match (&c.result_tree, &c.worktree) {
        (Some(r), _) if c.accepted => r.clone(),
        (_, Some(w)) => join::capture(app, Path::new(w), &from).await?,
        (Some(r), None) => r.clone(),
        _ => {
            return Err(crate::err::bad(
                "The copy of this task does not exist any more.",
            ));
        }
    };
    let files = join::changed(&root, &from, &to_).await?;
    join::keep(&root, &t.id, &c.n.to_string(), &to_).await?;
    if c.fixes > 0 && c.result_tree.is_some() && !c.accepted {
        // A correction should stay small. When it reaches further, the card says so.
        let more: Vec<&str> = files
            .iter()
            .map(|f| f.path.as_str())
            .filter(|p| !c.files.iter().any(|f| f.path == *p))
            .take(5)
            .collect();
        if !more.is_empty() {
            tell(
                app,
                &t.id,
                Some(&c.id),
                "wide",
                &format!("The correction also changed {}", more.join(", ")),
            );
        }
    }
    app.db.exec(
        "UPDATE cards SET result_tree=?2, files=?3 WHERE id=?1",
        (&c.id, &to_, serde_json::to_string(&files)?),
    )?;
    let copy = c.worktree.as_ref().map(PathBuf::from);
    if !c.accepted && !files.is_empty() {
        let copy = copy.as_deref().filter(|w| w.exists());
        match check::work(app, t, c, &root, copy, &from, &to_).await? {
            check::Next::Good => {}
            check::Next::Look(why, code) => return to(app, t, c, "review", &why, code),
            check::Next::Again(why) => {
                app.db
                    .exec("UPDATE cards SET fixes=fixes+1 WHERE id=?1", [&c.id])?;
                return to(app, t, c, "todo", &why, "fix");
            }
        }
        app.teams.stage(&c.id, "Is put together with the others");
    }
    if !c.accepted
        && let Some((why, code)) = look_first(t, c, &files)
    {
        return to(app, t, c, "review", &why, code);
    }
    // One after the other from here on. The state of the team may be a newer one by now.
    let _one = live.join.lock().await;
    let t = &team(app, &t.id)?;
    let (_, head) = states(t)?;
    let mut new = head.to_string();
    if !files.is_empty() {
        let copy = team_copy(app, t, &root).await?;
        // The person decided that its version counts.
        let whole = c.accepted && c.conflicts >= 99;
        match join::join(app, &copy, head, (&from, &to_), whole).await? {
            join::Joined::Yes(tree) => new = tree,
            join::Joined::Conflict(l) => return conflict(app, t, c, &l).await,
        }
        // Two changes can be right alone and wrong together. When nothing else came in, the tests ran on this very state.
        if new != to_
            && !t.options.tests.is_empty()
            && t.options.tests_at_start.as_deref() != Some("failing")
        {
            if !tools::sandboxed() && !check::allowed(c, &new) {
                join::reset(&copy, head).await?;
                join::keep(&root, &t.id, &format!("{}-tests", c.n), &new).await?;
                let mut checks: Vec<_> = c
                    .checks
                    .iter()
                    .filter(|x| x["kind"] == "allowed")
                    .cloned()
                    .collect();
                checks.push(json!({ "kind": "merged_tests", "from": head, "tree": new }));
                let why = format!(
                    "Look at the merged change, then the tests run: {}. This system has no fence around commands, so they can reach your other files.",
                    t.options.tests.join(" ")
                );
                let changed = app.db.exec(
                    "UPDATE cards SET state='review', why=?2, why_code='tests_ask', checks=?3, updated_at=?4 WHERE id=?1 AND state='checking'",
                    (&c.id, &why, json!(checks).to_string(), now()),
                )?;
                if changed > 0 {
                    tell(app, &t.id, Some(&c.id), "review", &why);
                }
                return Ok(());
            }
            app.teams
                .stage(&c.id, "Runs the tests together with the others");
            let (ok, text) = check::tests(app, t, Some(c), &copy).await?;
            join::reset(&copy, if ok || c.accepted { &new } else { head }).await?;
            if !ok && !c.accepted {
                return together(app, t, c, &text).await;
            }
            if !ok {
                tell(
                    app,
                    &t.id,
                    Some(&c.id),
                    "tests",
                    "The tests fail together with the others. You accepted this change",
                );
            }
        }
    }
    join::keep(&root, &t.id, "team", &new).await?;
    // A branch has one commit for each task, so each state on the way needs a name too.
    join::keep(&root, &t.id, &format!("joined-{}", c.n), &new).await?;
    let ts = now();
    let committed = app.db.tx(|tx| {
        let n = tx.execute(
            "UPDATE cards SET state='done', why=NULL, why_code=NULL, joined_tree=?2, updated_at=?3 WHERE id=?1 AND state='checking'",
            (&c.id, &new, &ts),
        )?;
        if n == 0 {
            return Ok(false);
        }
        tx.execute(
            "UPDATE teams SET team_tree=?2, updated_at=?3 WHERE id=?1",
            (&t.id, &new, &ts),
        )?;
        Ok(true)
    })?;
    if !committed {
        // It was left out at the last moment. The copy and refs go back to what counts.
        let _ = join::keep(&root, &t.id, "team", head).await;
        let _ = join::drop_ref(&root, &t.id, &format!("joined-{}", c.n)).await;
        if let Some(w) = &t.worktree {
            join::reset(Path::new(w), head).await?;
        }
        return Ok(());
    }
    let text = match files.len() {
        0 => "Done, without a change".into(),
        1 => "Done. 1 file changed".into(),
        n => format!("Done. {n} files changed"),
    };
    tell(app, &t.id, Some(&c.id), "done", &text);
    // Its work is in the team copy now, and git keeps its state.
    let _ = drop_copy(app, &root, "cards", &c.id, c.worktree.as_deref()).await;
    Ok(())
}
/// Two tasks changed the same lines. The first time, the slower one does its task again on the new state.
async fn conflict(app: &S, t: &Team, c: &Card, files: &[String]) -> R<()> {
    let l = files.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    app.db.exec(
        "UPDATE cards SET conflicts=conflicts+1, accepted=0 WHERE id=?1",
        [&c.id],
    )?;
    if c.conflicts == 0 {
        drop_copy(
            app,
            Path::new(&t.folder),
            "cards",
            &c.id,
            c.worktree.as_deref(),
        )
        .await?;
        return to(
            app,
            t,
            c,
            "todo",
            &format!(
                "Another task changed the same lines in {l}. It is done again on the new state."
            ),
            "conflict",
        );
    }
    to(
        app,
        t,
        c,
        "stuck",
        &format!("Another task changed the same lines in {l}."),
        "conflict",
    )
}
/// It was right alone, and is wrong together with what others did in the meantime.
async fn together(app: &S, t: &Team, c: &Card, text: &str) -> R<()> {
    let mut checks = c.checks.clone();
    checks.retain(|x| x["kind"] != "tests");
    checks.push(json!({ "kind": "tests", "ok": false, "known": false, "together": true, "text": t.options.tests.join(" "), "output": clip(text, 4000) }));
    app.db.exec(
        "UPDATE cards SET checks=?2, fixes=fixes+1, conflicts=conflicts+1 WHERE id=?1",
        (&c.id, json!(checks).to_string()),
    )?;
    if c.fixes >= check::FIXES || c.conflicts > 0 {
        return to(
            app,
            t,
            c,
            "review",
            "The tests fail together with the work of the others.",
            "tests",
        );
    }
    let root = Path::new(&t.folder);
    drop_copy(app, root, "cards", &c.id, c.worktree.as_deref()).await?;
    to(
        app,
        t,
        c,
        "todo",
        "The tests fail together with the work of the others. It is done again on the new state.",
        "fix",
    )
}
async fn finish(app: &S, t: &Team, l: &[Card]) -> R<()> {
    let of: Vec<&Card> = l.iter().filter(|c| c.round == Some(t.round)).collect();
    let done = of.iter().filter(|c| c.state == "done").count();
    // The states stay in git, so the copies would only take space. They go first: who sees the end finds nothing half done.
    tidy_up(app, t, false).await;
    let n = app.db.exec("UPDATE teams SET state='finished', why=NULL, why_code=NULL, rev=rev+1, updated_at=?2 WHERE id=?1 AND state='running'", (&t.id, now()))?;
    if n == 0 {
        return Ok(());
    }
    let before = app.db.int(
        "SELECT COALESCE(SUM(tokens_used),0) FROM team_rounds WHERE team_id=?1",
        [&t.id],
    )?;
    let outcomes: Vec<_> = of
        .iter()
        .map(|c| json!({ "n": c.n, "title": c.title, "state": c.state, "files": c.files.len() }))
        .collect();
    app.db.exec("INSERT OR REPLACE INTO team_rounds(team_id,round,goal,outcomes,tokens_used,team_tree,ended_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        (&t.id, t.round, &t.goal, json!(outcomes).to_string(), t.tokens_used - before, &t.team_tree, now()))?;
    let text = if done == 1 {
        "1 task is done".to_string()
    } else {
        format!("{done} tasks are done")
    };
    tell(app, &t.id, None, "finish", &format!("Finished. {text}"));
    app.audit(
        &t.user_id,
        "team.end",
        Some(&t.kind),
        Some("finished"),
        None,
    );
    // Each task can be right while the goal is missed, so with several results someone looks at the whole.
    let wrote = of
        .iter()
        .filter(|c| c.state == "done" && !c.files.is_empty())
        .count();
    if t.options.second
        && wrote > 1
        && let Err(e) = super::report::of_the_goal(app, t).await
    {
        tell(
            app,
            &t.id,
            None,
            "review",
            &format!("The goal could not be checked. {}", e.msg),
        );
    }
    note(
        app,
        t,
        &format!("{} is finished", t.name),
        &format!("{text}. Look at the result, and take it into your folder."),
    );
    Ok(())
}
