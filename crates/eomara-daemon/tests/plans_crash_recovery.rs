//! Real-daemon crash-kill integration tests for multi-step Plans (LLD-04, Section 10).
//!
//! Spawns the real `eomarad` binary against a temporary `EOMARA_DATA` directory and a
//! controllable fake Ollama server, hard-kills the daemon at each LLD-04 interruption
//! point, restarts it on the same SQLite database, and verifies crash-safe recovery
//! with no auto-resume and no duplicate actions.

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::Notify;

enum FakeAction {
    Reply(Value),
    Hold(Arc<Notify>),
}

#[derive(Default)]
struct FakeOllama {
    actions: Mutex<VecDeque<FakeAction>>,
    chat_calls: AtomicUsize,
}

impl FakeOllama {
    fn push_reply(&self, reply: Value) {
        self.actions
            .lock()
            .unwrap()
            .push_back(FakeAction::Reply(reply));
    }

    fn push_hold(&self) -> Arc<Notify> {
        let hit = Arc::new(Notify::new());
        self.actions
            .lock()
            .unwrap()
            .push_back(FakeAction::Hold(hit.clone()));
        hit
    }

    fn calls(&self) -> usize {
        self.chat_calls.load(Ordering::SeqCst)
    }
}

async fn start_fake_ollama() -> (Arc<FakeOllama>, String) {
    let state = Arc::new(FakeOllama::default());

    async fn version() -> Json<Value> {
        Json(json!({ "version": "1" }))
    }

    async fn tags() -> Json<Value> {
        Json(json!({ "models": [{ "name": "test:1b", "digest": "a", "size": 1_000_000 }] }))
    }

    async fn show() -> Json<Value> {
        Json(json!({
            "capabilities": ["completion", "tools"],
            "details": { "family": "llama" },
            "model_info": { "general.context_length": 8192 }
        }))
    }

    async fn chat(State(f): State<Arc<FakeOllama>>, Json(_body): Json<Value>) -> String {
        f.chat_calls.fetch_add(1, Ordering::SeqCst);
        let action = f.actions.lock().unwrap().pop_front();
        match action {
            Some(FakeAction::Hold(hit)) => {
                hit.notify_waiters();
                // Hold the request open until the daemon is killed and drops the connection.
                std::future::pending::<()>().await;
                String::new()
            }
            Some(FakeAction::Reply(reply)) => format_ndjson(&reply),
            None => format_ndjson(&json!({ "content": "Default test reply." })),
        }
    }

    let router = Router::new()
        .route("/api/version", get(version))
        .route("/api/tags", get(tags))
        .route("/api/show", post(show))
        .route("/api/chat", post(chat))
        .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    (state, url)
}

fn format_ndjson(reply: &Value) -> String {
    let mut out = String::new();
    if let Some(content) = reply["content"].as_str()
        && !content.is_empty()
    {
        out.push_str(&format!(
            "{}\n",
            json!({ "message": { "content": content }, "done": false })
        ));
    }
    out.push_str(&format!(
        "{}\n",
        json!({
            "message": { "content": "", "tool_calls": reply["tool_calls"] },
            "done": true,
            "done_reason": "stop",
            "eval_count": 5,
            "prompt_eval_count": 7
        })
    ));
    out
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "eomara-daemon-crash-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn init_git_repo(dir: &Path) {
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(&["init"]);
    std::fs::write(dir.join("a.txt"), "initial\n").unwrap();
    run(&["add", "."]);
    run(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-m",
        "init",
    ]);
}

fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

struct Daemon {
    child: Option<Child>,
    port: u16,
    base: String,
    origin: String,
    http: reqwest::Client,
    cookie: Option<String>,
}

impl Daemon {
    async fn start(data_dir: &Path, ollama_url: &str, port: u16, cookie: Option<String>) -> Self {
        let bin = env!("CARGO_BIN_EXE_eomarad");
        let child = Command::new(bin)
            .env("EOMARA_DATA", data_dir)
            .env("EOMARA_PORT", port.to_string())
            .env("OLLAMA_URL", ollama_url)
            .env("EOMARA_MODEL", "test:1b")
            .env("EOMARA_UPDATES_URL", "off")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn eomarad");

        let base = format!("http://127.0.0.1:{port}");
        let origin = base.clone();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap();

        let mut daemon = Self {
            child: Some(child),
            port,
            base,
            origin,
            http,
            cookie,
        };
        daemon.wait_ready().await;
        daemon
    }

    async fn wait_ready(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if let Ok(resp) = self
                .http
                .get(format!("{}/api/auth/status", self.base))
                .send()
                .await
                && resp.status().is_success()
            {
                return;
            }
            if let Some(child) = self.child.as_mut()
                && let Ok(Some(status)) = child.try_wait()
            {
                let mut err = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut stderr, &mut err);
                }
                panic!(
                    "eomarad exited early ({status}) on port {}: {err}",
                    self.port
                );
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("eomarad did not become ready on port {}", self.port);
    }

    /// Hard-kills the real daemon process (`SIGKILL` on Unix, `TerminateProcess` on Windows).
    fn kill_hard(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    async fn register(&mut self) {
        let resp = self
            .http
            .post(format!("{}/api/auth/register", self.base))
            .header("origin", &self.origin)
            .json(&json!({ "email": "crash@example.test", "password": "test-password-1" }))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 201, "register failed");
        let cookie = resp
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .filter_map(|s| s.split(';').next())
            .collect::<Vec<_>>()
            .join("; ");
        assert!(!cookie.is_empty(), "missing session cookie from register");
        self.cookie = Some(cookie);
    }

    async fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let mut req = self
            .http
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .header("origin", &self.origin);
        if let Some(c) = &self.cookie {
            req = req.header("cookie", c);
        }
        if !body.is_null() {
            req = req.json(&body);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap();
        let json = serde_json::from_str(&text).unwrap_or(json!(text));
        (status, json)
    }

    async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, val) = self.call(method, path, body).await;
        assert!(
            (200..300).contains(&status),
            "{method} {path} -> {status}: {val}"
        );
        val
    }

    async fn until(&self, path: &str, pred: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut last = Value::Null;
        while Instant::now() < deadline {
            last = self.ok("GET", path, Value::Null).await;
            if pred(&last) {
                return last;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("timed out waiting on {path}; last={last}");
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.kill_hard();
    }
}

#[tokio::test]
async fn daemon_kill_while_planning_fails_plan_without_auto_resuming() {
    let root = TempDir::new("planning");
    let data = root.path().join("data");
    let (ollama, ollama_url) = start_fake_ollama().await;
    let port = free_port();

    let mut daemon = Daemon::start(&data, &ollama_url, port, None).await;
    daemon.register().await;
    let cookie = daemon.cookie.clone();

    let planning_hit = ollama.push_hold();
    let created = daemon
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Propose a plan and survive a crash",
                "propose": true
            }),
        )
        .await;
    let mid = created["mission"]["id"].as_str().unwrap().to_string();
    let path = format!("/api/missions/{mid}");

    // Wait until the real daemon has actually sent the planning prompt to Ollama.
    tokio::time::timeout(Duration::from_secs(10), planning_hit.notified())
        .await
        .expect("daemon never reached Ollama during planning");

    // Hard-kill the daemon mid-planning.
    daemon.kill_hard();
    let calls_before_restart = ollama.calls();

    // Restart the real daemon on the same database.
    let daemon = Daemon::start(&data, &ollama_url, port, cookie).await;
    let recovered = daemon.ok("GET", &path, Value::Null).await;
    assert_eq!(recovered["mission"]["state"], "failed", "{recovered}");
    assert_eq!(recovered["mission"]["why_code"], "restart", "{recovered}");

    // D8: nothing resumes automatically after a restart.
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(ollama.calls(), calls_before_restart);
}

#[tokio::test]
async fn daemon_kill_while_waiting_for_approval_pauses_and_supports_leave() {
    let root = TempDir::new("asking");
    let data = root.path().join("data");
    let repo = root.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    init_git_repo(&repo);
    let (ollama, ollama_url) = start_fake_ollama().await;
    let port = free_port();

    let mut daemon = Daemon::start(&data, &ollama_url, port, None).await;
    daemon.register().await;
    let cookie = daemon.cookie.clone();

    let folder_id = daemon
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": repo.to_str().unwrap(), "access": "write" }),
        )
        .await["folder"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Queue a write_file tool call that requires approval in `ask` mode.
    ollama.push_reply(json!({
        "content": "",
        "tool_calls": [{
            "function": {
                "name": "write_file",
                "arguments": { "path": "pending.txt", "content": "should not exist\n" }
            }
        }]
    }));

    let created = daemon
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Test approval interruption on crash",
                "folder_id": folder_id,
                "mode": "ask",
                "steps": [
                    { "n": 1, "kind": "agent", "title": "Write pending file" },
                    { "n": 2, "kind": "agent", "title": "Follow-up step", "needs": [1] }
                ]
            }),
        )
        .await;
    let mid = created["mission"]["id"].as_str().unwrap().to_string();
    let path = format!("/api/missions/{mid}");

    daemon
        .ok(
            "POST",
            &format!("{path}/start"),
            json!({ "rev": created["mission"]["rev"] }),
        )
        .await;

    // Wait until Step 1 is actively waiting on human approval (`asks` is populated).
    let asking = daemon
        .until(&path, |v| !v["nodes"][0]["asks"].is_null())
        .await;
    let wt = PathBuf::from(asking["mission"]["worktree"].as_str().unwrap());
    assert!(!wt.join("pending.txt").exists());

    // Hard-kill the daemon while the approval question is waiting.
    daemon.kill_hard();
    let calls_before_restart = ollama.calls();

    // Restart the real daemon on the same database.
    let daemon = Daemon::start(&data, &ollama_url, port, cookie).await;
    let recovered = daemon.ok("GET", &path, Value::Null).await;
    assert_eq!(recovered["mission"]["state"], "paused", "{recovered}");
    assert_eq!(recovered["mission"]["why_code"], "restart", "{recovered}");
    assert_eq!(recovered["nodes"][0]["state"], "stuck", "{recovered}");
    assert_eq!(recovered["nodes"][0]["why_code"], "restart", "{recovered}");
    assert!(recovered["nodes"][0]["asks"].is_null(), "{recovered}");
    assert_eq!(recovered["nodes"][1]["state"], "todo", "{recovered}");
    assert!(!wt.join("pending.txt").exists());

    // D8: nothing auto-resumes after restart.
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(ollama.calls(), calls_before_restart);

    // Leave out the stuck step: Step 2 depends on Step 1, so it becomes `dependency_dropped`
    // and pauses without ever executing Step 1's pending write.
    daemon
        .ok("POST", &format!("{path}/nodes/1/leave"), json!({}))
        .await;
    let dep_blocked = daemon
        .until(&path, |v| {
            v["mission"]["state"] == "paused" && v["nodes"][1]["why_code"] == "dependency_dropped"
        })
        .await;
    assert_eq!(dep_blocked["nodes"][0]["state"], "dropped", "{dep_blocked}");
    assert_eq!(dep_blocked["nodes"][1]["state"], "stuck", "{dep_blocked}");
    assert!(!wt.join("pending.txt").exists());
    assert_eq!(ollama.calls(), calls_before_restart);

    // Leaving out the blocked dependent step finishes the Plan cleanly with zero extra model calls.
    daemon
        .ok("POST", &format!("{path}/nodes/2/leave"), json!({}))
        .await;
    let finished = daemon
        .until(&path, |v| v["mission"]["state"] == "finished")
        .await;
    assert_eq!(finished["nodes"][0]["state"], "dropped", "{finished}");
    assert_eq!(finished["nodes"][1]["state"], "dropped", "{finished}");
    assert!(!wt.join("pending.txt").exists());
    assert_eq!(ollama.calls(), calls_before_restart);
}

#[tokio::test]
async fn daemon_kill_mid_write_step_restores_dirty_worktree_on_again() {
    let root = TempDir::new("working");
    let data = root.path().join("data");
    let repo = root.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    init_git_repo(&repo);
    let (ollama, ollama_url) = start_fake_ollama().await;
    let port = free_port();

    let mut daemon = Daemon::start(&data, &ollama_url, port, None).await;
    daemon.register().await;
    let cookie = daemon.cookie.clone();

    let folder_id = daemon
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": repo.to_str().unwrap(), "access": "write" }),
        )
        .await["folder"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Turn 1 writes `draft.txt` (auto-accepted in `edits` mode); Turn 2 holds open so we can
    // kill the daemon while the isolated copy is dirty and the step is still working.
    ollama.push_reply(json!({
        "content": "",
        "tool_calls": [{
            "function": {
                "name": "write_file",
                "arguments": { "path": "draft.txt", "content": "crashed draft\n" }
            }
        }]
    }));
    let turn2_hit = ollama.push_hold();

    let created = daemon
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Write a file and recover cleanly from a crash",
                "folder_id": folder_id,
                "mode": "edits",
                "steps": [
                    { "n": 1, "kind": "agent", "title": "Write file" },
                    { "n": 2, "kind": "agent", "title": "Verify result", "needs": [1] }
                ]
            }),
        )
        .await;
    let mid = created["mission"]["id"].as_str().unwrap().to_string();
    let path = format!("/api/missions/{mid}");

    daemon
        .ok(
            "POST",
            &format!("{path}/start"),
            json!({ "rev": created["mission"]["rev"] }),
        )
        .await;

    // Wait until Turn 1's write_file completed and Turn 2 reached Ollama.
    tokio::time::timeout(Duration::from_secs(10), turn2_hit.notified())
        .await
        .expect("daemon never reached Turn 2 after write_file");

    let mid_flight = daemon.ok("GET", &path, Value::Null).await;
    let wt = PathBuf::from(mid_flight["mission"]["worktree"].as_str().unwrap());
    assert!(
        wt.join("draft.txt").exists(),
        "expected dirty worktree with draft.txt before crash"
    );

    // Hard-kill the daemon mid-step with a dirty worktree.
    daemon.kill_hard();
    let calls_before_restart = ollama.calls();

    // Restart the real daemon on the same database.
    let daemon = Daemon::start(&data, &ollama_url, port, cookie).await;
    let recovered = daemon.ok("GET", &path, Value::Null).await;
    assert_eq!(recovered["mission"]["state"], "paused", "{recovered}");
    assert_eq!(recovered["mission"]["why_code"], "restart", "{recovered}");
    assert_eq!(recovered["nodes"][0]["state"], "stuck", "{recovered}");
    assert_eq!(recovered["nodes"][0]["why_code"], "restart", "{recovered}");
    assert_eq!(recovered["nodes"][1]["state"], "todo", "{recovered}");

    // D8: nothing auto-resumes after restart.
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(ollama.calls(), calls_before_restart);

    // Retry Step 1 via Again: must restore worktree to `start_tree` (removing `draft.txt`),
    // run Step 1 cleanly once, then finish Step 2.
    ollama.push_reply(json!({
        "content": "",
        "tool_calls": [{
            "function": {
                "name": "write_file",
                "arguments": { "path": "final.txt", "content": "clean retry\n" }
            }
        }]
    }));
    ollama.push_reply(json!({ "content": "Step 1 retried cleanly." }));
    ollama.push_reply(json!({ "content": "Step 2 verified cleanly." }));

    daemon
        .ok("POST", &format!("{path}/nodes/1/again"), json!({}))
        .await;

    let finished = daemon
        .until(&path, |v| v["mission"]["state"] == "finished")
        .await;
    assert_eq!(finished["nodes"][0]["state"], "done", "{finished}");
    assert_eq!(finished["nodes"][1]["state"], "done", "{finished}");
    assert!(
        !wt.join("draft.txt").exists(),
        "dirty draft.txt from crashed attempt must be removed by start_tree restore"
    );
    assert_eq!(
        std::fs::read_to_string(wt.join("a.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "initial\n"
    );
    assert_eq!(
        std::fs::read_to_string(wt.join("final.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "clean retry\n"
    );
    assert_eq!(ollama.calls(), calls_before_restart + 3);
}
