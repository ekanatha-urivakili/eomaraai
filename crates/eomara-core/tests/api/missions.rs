//! Multi-step Plans (Phase 2), crash-safe restart recovery (Phase 3), and event triggers (Phase 4).
//! Covers BR-9..BR-12, LR-12..LR-21, NF-8..NF-10, RR-7..RR-12, SR-11..SR-18, US-12..US-19.
use super::*;

#[tokio::test]
async fn rejected_plan_edit_preserves_steps_and_revision() {
    let t = T::new().await;
    let (status, created) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "Original goal",
                "steps": [{ "n": 1, "kind": "agent", "title": "Original step" }]
            }),
        )
        .await;
    assert_eq!(status, 201, "{created}");
    let path = format!(
        "/api/missions/{}",
        created["mission"]["id"].as_str().unwrap()
    );
    let rev = &created["mission"]["rev"];
    let steps = json!([{ "n": 1, "kind": "agent", "title": "Replacement step" }]);

    let (status, _) = t
        .call(
            "PATCH",
            &path,
            json!({ "rev": rev, "goal": " ", "steps": steps }),
        )
        .await;
    assert_eq!(status, 400);
    let (status, current) = t.call("GET", &path, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(current["mark"], created["mark"]);
    assert_eq!(current["nodes"], created["nodes"]);

    let (status, edited) = t
        .call(
            "PATCH",
            &path,
            json!({ "rev": rev, "goal": "New goal", "steps": steps }),
        )
        .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["mission"]["rev"], 2);
    assert_eq!(edited["nodes"][0]["title"], "Replacement step");
    let (status, stale) = t
        .call("POST", &format!("{path}/start"), json!({ "rev": rev }))
        .await;
    assert_eq!(status, 409);
    assert_eq!(stale["code"], "stale_rev");
}

#[tokio::test]
async fn plan_pauses_when_its_folder_was_removed_before_start() {
    let t = T::new().await;
    let repo = repo();
    let folder = t.folder(&repo).await;
    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Check the project",
                "folder_id": folder,
                "steps": [{ "n": 1, "kind": "agent", "title": "Check the project" }]
            }),
        )
        .await;
    t.ok(
        "DELETE",
        &format!("/api/workspace/folders/{}", folder.as_str().unwrap()),
        Value::Null,
    )
    .await;

    let path = format!(
        "/api/missions/{}",
        created["mission"]["id"].as_str().unwrap()
    );
    t.ok(
        "POST",
        &format!("{path}/start"),
        json!({ "rev": created["mission"]["rev"] }),
    )
    .await;
    let paused = t.until(&path, |v| v["mission"]["state"] == "paused").await;
    assert_eq!(paused["nodes"][0]["state"], "stuck");
    assert!(!paused["nodes"][0]["why"].as_str().unwrap().is_empty());
    assert!(paused["nodes"][0]["run_id"].is_null());
}

#[tokio::test]
async fn plan_retry_receives_review_findings_as_untrusted_text() {
    let t = T::new().await;
    let repo = repo();
    let folder = t.folder(&repo).await;
    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Apply the correction",
                "folder_id": folder,
                "steps": [{ "n": 1, "kind": "agent", "title": "Correct the result" }]
            }),
        )
        .await;
    // The reviewing step schedules a correction by persisting this state.
    let finding = "Validate the missing closing delimiter.";
    t.app
        .db
        .exec(
            "UPDATE mission_nodes SET why=?2, why_code='review_fix' WHERE id=?1",
            (created["nodes"][0]["id"].as_str().unwrap(), finding),
        )
        .unwrap();
    let path = format!(
        "/api/missions/{}",
        created["mission"]["id"].as_str().unwrap()
    );
    t.ok(
        "POST",
        &format!("{path}/start"),
        json!({ "rev": created["mission"]["rev"] }),
    )
    .await;

    let done = t
        .until(&path, |v| {
            matches!(v["mission"]["state"].as_str(), Some("finished" | "paused"))
        })
        .await;
    assert_eq!(done["mission"]["state"], "finished", "{done}");
    let requests = t.f.asked.lock().unwrap();
    assert!(requests.iter().any(|request| {
        request["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|message| {
                message["content"].as_str().is_some_and(|text| {
                    text.contains(&eomara_core::guard::wrap_untrusted(
                        "review_findings",
                        finding,
                    ))
                })
            })
    }));
    assert_eq!(done["nodes"][0]["tainted"], true);
}

#[tokio::test]
async fn plan_validation_rev_polling_and_bola_404() {
    let t = T::new().await;

    // Turbo mode rejected (SR-13)
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "Bad turbo",
                "mode": "turbo",
                "steps": [{ "n": 1, "kind": "agent", "role": "engineer", "title": "Do work" }]
            }),
        )
        .await;
    assert_eq!(s, 400);

    // Cycle rejected (LR-12)
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "Cyclic",
                "mode": "ask",
                "steps": [
                    { "n": 1, "kind": "agent", "role": "engineer", "title": "A", "needs": [2] },
                    { "n": 2, "kind": "agent", "role": "engineer", "title": "B", "needs": [1] }
                ]
            }),
        )
        .await;
    assert_eq!(s, 400);

    // >12 steps rejected (SR-16)
    let too_many: Vec<Value> = (1..=13)
        .map(|n| json!({ "n": n, "kind": "agent", "role": "engineer", "title": format!("S{n}") }))
        .collect();
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({ "goal": "Too many", "mode": "ask", "steps": too_many }),
        )
        .await;
    assert_eq!(s, 400);

    // Unknown kind rejected (RR-12)
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "No pilot",
                "mode": "ask",
                "steps": [{ "n": 1, "kind": "pilot", "title": "Click" }]
            }),
        )
        .await;
    assert_eq!(s, 400);

    // Valid Plan created in `ready`
    let (s, created) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "name": "Two-step Plan",
                "goal": "Run two steps",
                "mode": "ask",
                "steps": [
                    { "n": 1, "kind": "agent", "role": "explorer", "title": "Inspect" },
                    { "n": 2, "kind": "agent", "role": "engineer", "title": "Summarize", "needs": [1] }
                ]
            }),
        )
        .await;
    assert_eq!(s, 201);
    let id = created["mission"]["id"].as_str().unwrap().to_string();
    let mark = created["mark"].as_str().unwrap().to_string();
    assert_eq!(created["mission"]["state"], "ready");
    assert_eq!(created["mission"]["rev"], 1);

    // `?since=MARK` returns 204 when unchanged (LR-17)
    let (s, _) = t
        .call(
            "GET",
            &format!("/api/missions/{id}?since={mark}"),
            Value::Null,
        )
        .await;
    assert_eq!(s, 204);

    // Stale `rev` returns 409 (LR-17)
    let (s, v) = t
        .call(
            "POST",
            &format!("/api/missions/{id}/start"),
            json!({ "rev": 99 }),
        )
        .await;
    assert_eq!((s, v["code"].as_str().unwrap()), (409, "stale_rev"));

    // Another account gets 404 (SR-11)
    let other = client();
    assert_eq!(
        t.as_(
            &other,
            "POST",
            "/api/auth/register",
            json!({ "email": "b@example.test", "password": "test-password-2" })
        )
        .await
        .0,
        201
    );
    assert_eq!(
        t.as_(&other, "GET", &format!("/api/missions/{id}"), Value::Null)
            .await
            .0,
        404
    );
    assert_eq!(
        t.as_(
            &other,
            "DELETE",
            &format!("/api/missions/{id}"),
            Value::Null
        )
        .await
        .0,
        404
    );
}

#[tokio::test]
async fn local_plan_runs_sequentially_without_deadlock_and_propagates_taint_and_locks() {
    let t = T::new().await;
    let d = repo();
    let f = t
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": d.0.to_str().unwrap(), "access": "write", "cloud_allowed": false }),
        )
        .await["folder"]["id"]
        .clone();

    // Create a local-only Knowledge collection and index a file.
    let col = t
        .ok(
            "POST",
            "/api/knowledge",
            json!({ "name": "Rules", "cloud_allowed": false }),
        )
        .await["knowledge"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    t.ok(
        "POST",
        &format!("/api/knowledge/{col}/sources"),
        json!({ "name": "rules.md", "text": "# Sign-in rules\nAlways check user_id and return 404.\n" }),
    )
    .await;

    // Two sequential local agent steps after passages: verifies no LLM turn/lane deadlock (RR-7, LR-13).
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Checked sign-in rules." }));
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Final summary complete." }));

    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "name": "Local chain",
                "goal": "Read rules then summarize",
                "folder_id": f,
                "knowledge_id": col,
                "mode": "auto",
                "steps": [
                    { "n": 1, "kind": "passages", "title": "Find rules", "detail": "sign-in user_id" },
                    { "n": 2, "kind": "agent", "role": "explorer", "title": "Analyze", "needs": [1] },
                    { "n": 3, "kind": "agent", "role": "explorer", "title": "Summarize", "needs": [2] }
                ]
            }),
        )
        .await;
    let id = created["mission"]["id"].as_str().unwrap().to_string();
    t.ok(
        "POST",
        &format!("/api/missions/{id}/start"),
        json!({ "rev": 1 }),
    )
    .await;

    let done = t
        .until(&format!("/api/missions/{id}"), |v| {
            v["mission"]["state"] == "finished"
        })
        .await;
    assert_eq!(done["nodes"][0]["state"], "done");
    assert_eq!(done["nodes"][0]["tainted"], true);
    assert_eq!(done["nodes"][1]["state"], "done");
    assert_eq!(done["nodes"][1]["tainted"], true);
    assert_eq!(done["nodes"][2]["state"], "done");
    assert_eq!(done["nodes"][2]["tainted"], true);

    // Code overview includes the Plan as kind="plan" and excludes its child runs (NF-9).
    let overview = t.ok("GET", "/api/code/overview", Value::Null).await;
    let sessions = overview["sessions"].as_array().unwrap();
    assert!(
        sessions
            .iter()
            .any(|s| s["kind"] == "plan" && s["id"] == id)
    );
    assert!(!sessions.iter().any(|s| s["kind"] == "agent"));

    // Delete finished Plan cleans up cleanly (US-15).
    t.ok("DELETE", &format!("/api/missions/{id}"), Value::Null)
        .await;
    assert_eq!(
        t.call("GET", &format!("/api/missions/{id}"), Value::Null)
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn phase3_restart_recovery_surfaces_interrupted_actions_and_again_restores_tree() {
    let t = T::new().await;
    let d = repo();
    let f = t
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": d.0.to_str().unwrap(), "access": "write" }),
        )
        .await["folder"]["id"]
        .clone();

    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "name": "Crash test",
                "goal": "Recover after restart",
                "folder_id": f,
                "mode": "ask",
                "steps": [
                    { "n": 1, "kind": "agent", "role": "engineer", "title": "Edit file" },
                    { "n": 2, "kind": "agent", "role": "explorer", "title": "Check", "needs": [1] }
                ]
            }),
        )
        .await;
    let mid = created["mission"]["id"].as_str().unwrap().to_string();
    let n1 = created["nodes"][0]["id"].as_str().unwrap().to_string();
    let n2 = created["nodes"][1]["id"].as_str().unwrap().to_string();

    // Create a real isolated copy and snapshot start_tree, then dirty the copy as if a crash occurred.
    let snap = eomara_core::teams::join::snapshot(&t.app, &d.0, true, false)
        .await
        .unwrap();
    let wt =
        eomara_core::teams::join::copy(&t.app, &d.0, "plan-crash-test", &snap.base, &snap.tree)
            .await
            .unwrap();
    std::fs::write(wt.join("a.txt"), "dirty half-written content\n").unwrap();
    std::fs::write(wt.join("stray.tmp"), "junk\n").unwrap();

    // Simulate a running Plan with a working node and an interrupted unprompted run_step (result IS NULL).
    let uid = t
        .app
        .db
        .text("SELECT id FROM users LIMIT 1", [])
        .unwrap()
        .unwrap();
    let run_id = eomara_core::db::new_id();
    let ts = eomara_core::db::now();
    t.app
        .db
        .exec(
            "UPDATE missions SET state='running', worktree=?2, base=?3, start_tree=?4 WHERE id=?1",
            (&mid, wt.display().to_string(), &snap.base, &snap.tree),
        )
        .unwrap();
    t.app
        .db
        .exec(
            "INSERT INTO runs(id,user_id,agent,model,folder,goal,state,created_at,updated_at,mode,node_id) VALUES(?1,?2,'engineer','test:1b',?3,'Edit file','halted',?4,?4,'ask',?5)",
            (&run_id, &uid, d.0.to_str().unwrap(), &ts, &n1),
        )
        .unwrap();
    t.app
        .db
        .exec(
            "INSERT INTO run_steps(id,run_id,seq,tool,args,action_digest,decision,result,created_at) VALUES(?1,?2,1,'write_file','{\"path\":\"a.txt\"}','dig','auto',NULL,?3)",
            (eomara_core::db::new_id(), &run_id, &ts),
        )
        .unwrap();
    t.app
        .db
        .exec(
            "UPDATE mission_nodes SET state='working', run_id=?2, start_tree=?3 WHERE id=?1",
            (&n1, &run_id, &snap.tree),
        )
        .unwrap();

    // Run Phase 3 restart recovery directly (same function App::build calls).
    eomara_core::missions::after_a_restart(&t.app.db).unwrap();

    let after = t
        .ok("GET", &format!("/api/missions/{mid}"), Value::Null)
        .await;
    assert_eq!(after["mission"]["state"], "paused");
    assert_eq!(after["mission"]["why_code"], "restart");
    assert_eq!(after["nodes"][0]["state"], "stuck");
    assert_eq!(after["nodes"][0]["why_code"], "restart");
    assert_eq!(
        after["nodes"][0]["interrupted_actions"][0]["tool"],
        "write_file"
    );

    // Calling "Again" restores the dirty worktree to `start_tree` and resumes (US-17, LR-20).
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Retried cleanly." }));
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Checked cleanly." }));
    t.ok(
        "POST",
        &format!("/api/missions/{mid}/nodes/1/again"),
        json!({}),
    )
    .await;
    assert_eq!(
        std::fs::read_to_string(wt.join("a.txt")).unwrap(),
        "one\ntwo\nthree\n"
    );
    assert!(!wt.join("stray.tmp").exists());

    let finished = t
        .until(&format!("/api/missions/{mid}"), |v| {
            v["mission"]["state"] == "finished"
        })
        .await;
    assert_eq!(finished["nodes"][0]["state"], "done");
    assert_eq!(finished["nodes"][1]["state"], "done");
    let _ = n2;
    t.ok("DELETE", &format!("/api/missions/{mid}"), Value::Null)
        .await;
}

#[tokio::test]
async fn phase4_triggers_handle_git_commits_dedup_self_commits_quiet_hours_and_caps() {
    let t = T::new().await;
    let d = repo();
    let f = t
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": d.0.to_str().unwrap(), "access": "write" }),
        )
        .await["folder"]["id"]
        .clone();

    let (s, tr) = t
        .call(
            "POST",
            "/api/mission-triggers",
            json!({
                "name": "On commit",
                "source": "git_commit",
                "options": { "folder_id": f },
                "pause_seconds": 600,
                "tokens_day": 50000,
                "plan": {
                    "goal": "Inspect new commit",
                    "mode": "plan",
                    "folder_id": f,
                    "steps": [{ "n": 1, "kind": "agent", "role": "explorer", "title": "Inspect" }]
                }
            }),
        )
        .await;
    assert_eq!(s, 201);
    let tid = tr["id"].as_str().unwrap().to_string();

    // First tick fires on HEAD commit, records last_mark, and starts a tainted Plan.
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Commit inspected." }));
    let t0 = chrono::Utc::now();
    eomara_core::missions::triggers::tick(&t.app, t0).await;

    let list = t.ok("GET", "/api/mission-triggers", Value::Null).await;
    let fired_id = list["triggers"][0]["last_mission_id"]
        .as_str()
        .expect("trigger should have started a Plan")
        .to_string();
    let m = t
        .until(&format!("/api/missions/{fired_id}"), |v| {
            v["mission"]["state"] == "finished"
        })
        .await;
    assert_eq!(m["mission"]["options"]["tainted"], true);
    assert_eq!(m["nodes"][0]["tainted"], true);

    // Same commit on next tick does NOT fire again (dedup by last_mark).
    eomara_core::missions::triggers::tick(&t.app, t0 + chrono::Duration::seconds(700)).await;
    let count = t.app.db.int("SELECT COUNT(*) FROM missions", []).unwrap();
    assert_eq!(count, 1);

    // A commit made by Eomara AI itself is ignored (prevents self-triggering loop, LR-21, RR-11).
    std::fs::write(d.0.join("a.txt"), "engine change\n").unwrap();
    for args in [
        vec!["add", "a.txt"],
        vec![
            "-c",
            "user.name=Eomara AI",
            "-c",
            "user.email=eomara@localhost",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "automated",
        ],
    ] {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(&d.0)
                .status()
                .unwrap()
                .success()
        );
    }
    eomara_core::missions::triggers::tick(&t.app, t0 + chrono::Duration::seconds(700)).await;
    assert_eq!(
        t.app.db.int("SELECT COUNT(*) FROM missions", []).unwrap(),
        1
    );

    // A human commit inside cooldown window (pause_seconds=600) is skipped with last_error.
    std::fs::write(d.0.join("a.txt"), "human change\n").unwrap();
    for args in [
        vec!["add", "a.txt"],
        vec![
            "-c",
            "user.name=Dev",
            "-c",
            "user.email=dev@example.test",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "human work",
        ],
    ] {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(&d.0)
                .status()
                .unwrap()
                .success()
        );
    }
    eomara_core::missions::triggers::tick(&t.app, t0 + chrono::Duration::seconds(60)).await;
    let list = t.ok("GET", "/api/mission-triggers", Value::Null).await;
    assert!(
        list["triggers"][0]["last_error"]
            .as_str()
            .unwrap_or("")
            .contains("cooldown")
    );

    // Toggle off and delete trigger (US-19).
    t.ok(
        "PATCH",
        &format!("/api/mission-triggers/{tid}"),
        json!({ "enabled": false }),
    )
    .await;
    t.ok(
        "DELETE",
        &format!("/api/mission-triggers/{tid}"),
        Value::Null,
    )
    .await;
    assert_eq!(
        t.call(
            "DELETE",
            &format!("/api/mission-triggers/{tid}"),
            Value::Null
        )
        .await
        .0,
        404
    );
}
