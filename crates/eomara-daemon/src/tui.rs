//! `eomara chat`: a chat and the agents in the terminal. It is a client of the engine, as the web app is.
use crate::{
    Api, Res,
    board::{Act, Board, News, Page, fetch_since},
    safe, t,
};
use futures::StreamExt;
use ratatui::{
    Frame,
    crossterm::{
        event::{
            self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent,
            KeyEventKind, KeyModifiers,
        },
        execute,
    },
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_util::sync::CancellationToken;
use unicode_width::UnicodeWidthChar;

const HELP: &str = "Write and press Return to chat. Esc stops an answer, Page Up/Down scroll, Ctrl-C ends.\n/auto GOAL        run the coding agent in Auto mode (edits + safe sandboxed commands)\n/turbo GOAL       run the coding agent in Turbo mode (fastest autonomous execution)\n/agent NAME GOAL  let a specific agent work in the folder\n/agents           list the agents\n/mode ask|edits|plan|auto|turbo  choose how agents work\n/attach PATH      attach a file to your next message or agent task\n/effort LEVEL     low, medium, high, extra, max, or auto as in the app (/think is high)\n/workflow GOAL    a large task: one agent plans, one works, one checks\n/review           review the git changes of the folder\n/team GOAL        several agents split the goal, on a board (/team opens it, Tab changes)\n/team back|tell N TEXT  send task N back, or write to its agent\n/knowledge NAME   answer from a collection of your documents, or off\n/pilot GOAL       operate the apps of this computer\n/pilot on|off|stop  switch it, or end what it does (/pilot shows its settings)\n/pilot set opening ask|free  ask before apps and websites open, or not\n/pilot tell WORDS  say something to what it does now\n/design GOAL      write an architecture document with diagrams and phases\n/save PATH        save the last answer, as Markdown or, with .pdf, as a PDF\n/remember TEXT    keep something about you for later chats (/memory lists it)\n/model NAME       use another model (/models lists them)\n/new              start a new chat\n/quit             end";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Who {
    Me,
    Model,
    Note,
    Problem,
}
#[derive(Debug)]
struct Wait {
    path: String,
    step: String,
    digest: String,
    /// The agent asks something, with possible answers. Otherwise it wants to do something.
    question: bool,
    options: Vec<String>,
    /// The person said no and may write what to do instead.
    why: bool,
}
enum Ev {
    Term(Event),
    /// The whole answer so far, or the next part of it.
    Answer(String, bool),
    Say(Who, String),
    Ask(Wait, String),
    /// Nothing waits any more at this step: it was answered in another app, or its time was up.
    Gone(String),
    Chat(String),
    Model(String),
    Attached(String, String),
    /// The id and the name of the collection that answers come from.
    Knowledge(Option<(String, String)>),
    /// Which part of a document is being written.
    Step(String),
    /// Opens the board of a team.
    Open(String),
    Board(Page),
    /// The team, the task and what its agent writes now. The board itself is the same.
    Live(String, u64, String),
    Done,
}
#[derive(Default)]
struct View {
    said: Vec<(Who, String)>,
    input: String,
    /// What was being written when a question came. It returns after the answer.
    draft: String,
    model: String,
    folder: String,
    mode: String,
    /// Empty: as set in the app.
    effort: &'static str,
    attached_count: usize,
    busy: bool,
    wait: Option<Wait>,
    /// Lines above the end. 0 follows the newest text.
    up: usize,
    step: String,
    team: Option<Board>,
    /// The board is on the screen instead of the chat.
    on_board: bool,
}
enum Do {
    Nothing,
    Quit,
    Stop,
    Send(String),
    Answer(Wait, bool, String),
    Board(Act),
}
impl View {
    fn say(&mut self, who: Who, text: impl Into<String>) {
        self.said.push((who, safe(&text.into())));
    }
    /// The input is an answer to the agent, or the reason of a no.
    fn writes(&self) -> bool {
        self.wait.as_ref().is_some_and(|w| w.question || w.why)
    }
    fn ask(&mut self, w: Wait) {
        self.up = 0;
        if w.question {
            // Words that were meant for something else are no answer.
            self.draft = std::mem::take(&mut self.input);
        }
        self.wait = Some(w);
        if self.on_board
            && let Some(b) = &mut self.team
        {
            b.notice = Some((false, "The agent waits for you. Tab shows it.".into()));
        }
    }
    /// Ends what waits, and gives the words back that were being written before.
    fn end_wait(&mut self) -> Option<Wait> {
        if self.writes() {
            self.input = std::mem::take(&mut self.draft);
        }
        self.wait.take()
    }
    fn answer(&mut self, yes: bool, text: String) -> Do {
        self.end_wait()
            .map_or(Do::Nothing, |w| Do::Answer(w, yes, text))
    }
    /// A key while an agent waits. Only a clear y allows an action, and y and n are letters in an answer.
    fn key_waiting(&mut self, code: KeyCode, ctrl: bool) -> Do {
        let Some(w) = self.wait.as_mut() else {
            return Do::Nothing;
        };
        let typed = self.input.trim().to_string();
        match code {
            KeyCode::Char('u') if ctrl => self.input.clear(),
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Enter if w.question && !typed.is_empty() => {
                let options: Vec<&str> = w.options.iter().map(String::as_str).collect();
                let said = crate::chosen(&typed, &options);
                return self.answer(true, said);
            }
            KeyCode::Enter if w.why => return self.answer(false, typed),
            KeyCode::Esc if w.why => {
                w.why = false;
                self.input = std::mem::take(&mut self.draft);
            }
            KeyCode::Esc => return self.answer(false, String::new()),
            KeyCode::Char(c) if !ctrl && (w.question || w.why) => self.input.push(c),
            KeyCode::Char('y') if !ctrl && self.input.is_empty() => {
                return self.answer(true, String::new());
            }
            KeyCode::Char('n') if !ctrl => {
                w.why = true;
                self.draft = std::mem::take(&mut self.input);
            }
            _ => {}
        }
        Do::Nothing
    }
    fn key(&mut self, k: KeyEvent) -> Do {
        if k.kind == KeyEventKind::Release {
            return Do::Nothing;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(k.code, KeyCode::Char('c' | 'd')) {
            return Do::Quit;
        }
        if let Some(b) = self.team.as_mut().filter(|_| self.on_board) {
            return Do::Board(b.key(k));
        }
        match k.code {
            KeyCode::PageUp => self.up += 10,
            KeyCode::PageDown => self.up = self.up.saturating_sub(10),
            code if self.wait.is_some() => return self.key_waiting(code, ctrl),
            KeyCode::Tab if self.team.is_some() => self.on_board = true,
            KeyCode::Esc if self.busy => return Do::Stop,
            KeyCode::Char('u') if ctrl => self.input.clear(),
            KeyCode::Char(c) if !ctrl => self.input.push(c),
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Enter if !self.busy && !self.input.trim().is_empty() => {
                self.up = 0;
                return Do::Send(std::mem::take(&mut self.input).trim().to_string());
            }
            _ => {}
        }
        Do::Nothing
    }
    fn draw(&mut self, f: &mut Frame) {
        if let Some(b) = self.team.as_mut().filter(|_| self.on_board) {
            return b.draw(f);
        }
        let width = f.area().width.max(4) as usize;
        let typed = wrap(&self.input, width - 3);
        let rows = typed.len().clamp(1, 6) as u16;
        let [head, body, foot, hint] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(rows + 2),
            Constraint::Length(1),
        ])
        .areas(f.area());
        let mode_tag = if self.mode.is_empty() {
            "ask"
        } else {
            &self.mode
        };
        let extra = format!(
            "  [{mode_tag}]{}{}",
            if self.effort.is_empty() {
                String::new()
            } else {
                format!(" [{}]", crate::called(self.effort))
            },
            if self.attached_count > 0 {
                format!(" [{} file(s)]", self.attached_count)
            } else {
                String::new()
            }
        );
        f.render_widget(
            Line::from(vec![
                Span::styled("Eomara AI", Style::new().add_modifier(Modifier::BOLD)),
                Span::raw(format!("  {}  {}{extra}", self.model, self.folder)),
            ]),
            head,
        );
        let mut lines: Vec<Line> = vec![];
        for (who, text) in &self.said {
            let style = match who {
                Who::Me => Style::new().fg(Color::Cyan),
                Who::Model => Style::new(),
                Who::Note => Style::new().add_modifier(Modifier::DIM),
                Who::Problem => Style::new().fg(Color::Red),
            };
            for l in wrap(text, width) {
                let style = match l.chars().next() {
                    Some('+') if *who == Who::Note => Style::new().fg(Color::Green),
                    Some('-') if *who == Who::Note => Style::new().fg(Color::Red),
                    _ => style,
                };
                lines.push(Line::styled(l, style));
            }
            lines.push(Line::default());
        }
        let room = body.height as usize;
        self.up = self.up.min(lines.len().saturating_sub(room));
        let from = lines.len().saturating_sub(room + self.up);
        f.render_widget(
            Paragraph::new(lines.into_iter().skip(from).take(room).collect::<Vec<_>>()),
            body,
        );
        let last = typed.len().saturating_sub(rows as usize);
        let end = typed.last().map_or(0, |l| wide(l));
        f.render_widget(
            Paragraph::new(
                typed
                    .into_iter()
                    .skip(last)
                    .map(Line::raw)
                    .collect::<Vec<_>>(),
            )
            .block(Block::bordered()),
            foot,
        );
        let waits = self.team.as_ref().map(|b| match b.needs() {
            0 => "/help shows the commands   Tab shows the team".to_string(),
            n => format!("The team needs you ({n}). Tab shows it"),
        });
        let (says, style) = if let Some(w) = &self.wait {
            (
                if w.question {
                    "Answer or its number, then Return   Esc = the agent decides"
                } else if w.why {
                    "What should it do instead? (optional)  Return = refuse   Esc = back"
                } else if self.input.is_empty() {
                    "Allow this once?  y = yes   n = no"
                } else {
                    "Allow this once?  Clear input (Ctrl-U) then y = yes, or n = no"
                },
                Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            )
        } else if self.busy {
            (
                if self.step.is_empty() {
                    "Working …  Esc stops"
                } else {
                    &self.step
                },
                Style::new().add_modifier(Modifier::DIM),
            )
        } else {
            (
                waits.as_deref().unwrap_or("/help shows the commands"),
                Style::new().add_modifier(Modifier::DIM),
            )
        };
        f.render_widget(Line::styled(says, style), hint);
        if self.wait.is_none() || self.writes() {
            f.set_cursor_position((foot.x + 1 + end as u16, foot.y + rows));
        }
    }
}
pub fn wide(l: &str) -> usize {
    l.chars().filter_map(UnicodeWidthChar::width).sum()
}
/// Breaks text into lines of at most `width` columns, at spaces where that is possible.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = vec![];
    for l in text.replace('\t', "    ").split('\n') {
        let (mut line, mut used) = (String::new(), 0);
        for c in l.chars() {
            let w = c.width().unwrap_or(0);
            if used + w > width {
                let rest = match line.rfind(' ').filter(|i| *i > 0) {
                    Some(i) if c != ' ' => line.split_off(i + 1),
                    _ => String::new(),
                };
                out.push(std::mem::replace(&mut line, rest));
                used = wide(&line);
            }
            line.push(c);
            used += w;
        }
        out.push(line);
    }
    out
}

/// The part of a document that a progress event is about.
pub fn step(d: &Value) -> Option<String> {
    if d["stage"] == "reading" {
        return Some(format!(
            "Reading page {} of {}: {}",
            d["at"],
            d["of"],
            t(&d["name"])
        ));
    }
    (d["stage"] == "writing").then(|| {
        format!(
            "Writing part {} of {}: {}",
            d["at"],
            d["of"],
            t(&d["label"])
        )
    })
}
async fn follow(
    api: &Api,
    id: &str,
    to: &UnboundedSender<Ev>,
    stop: &CancellationToken,
) -> Res<()> {
    let mut from = Value::Null;
    let whole = events(api, id, stop, &mut |name, v| {
        let e = match name {
            "snapshot" => {
                from = v["sources"].clone();
                Ev::Answer(t(&v["content"]).into(), true)
            }
            "sources" => {
                from = v["data"].clone();
                return;
            }
            "token" => Ev::Answer(t(&v["data"]["delta"]).into(), false),
            "progress" => match step(&v["data"]) {
                Some(s) => Ev::Step(format!("{s}  Esc stops")),
                None => return,
            },
            _ => return,
        };
        let _ = to.send(e);
    })
    .await?;
    let from = crate::knowledge::sources(&from);
    if !from.is_empty() {
        let _ = to.send(Ev::Say(Who::Note, from.trim().into()));
    }
    if !whole {
        let _ = to.send(Ev::Say(Who::Note, "Stopped.".into()));
    }
    Ok(())
}
/// Reads the events of one answer until it ends. Returns whether it came to its own end.
pub async fn events(
    api: &Api,
    id: &str,
    stop: &CancellationToken,
    on: &mut (dyn FnMut(&str, &Value) + Send),
) -> Res<bool> {
    let r = api
        .req(
            reqwest::Method::GET,
            &format!("/api/generations/{id}/events"),
        )
        .send()
        .await
        .map_err(|_| "The engine does not answer.")?;
    if !r.status().is_success() {
        let v: Value = r.json().await.unwrap_or_default();
        return Err(v["error"]
            .as_str()
            .unwrap_or("The engine refused the request.")
            .into());
    }
    let (mut body, mut held) = (r.bytes_stream(), Vec::<u8>::new());
    loop {
        let part = tokio::select! {
            p = body.next() => p,
            () = stop.cancelled() => {
                api.post(&format!("/api/generations/{id}/cancel"), json!({})).await?;
                return Ok(false);
            }
        };
        let Some(part) = part else {
            return Err("The connection to the engine ended.".into());
        };
        held.extend(part.map_err(|_| "The connection to the engine ended.")?);
        while let Some((end, sep)) = held
            .windows(2)
            .position(|w| w == b"\n\n")
            .map(|p| (p, 2))
            .into_iter()
            .chain(
                held.windows(4)
                    .position(|w| w == b"\r\n\r\n")
                    .map(|p| (p, 4)),
            )
            .min_by_key(|x| x.0)
        {
            let block = String::from_utf8_lossy(&held[..end]).into_owned();
            held.drain(..end + sep);
            let of = |k: &str| {
                block
                    .lines()
                    .find_map(|l| l.strip_prefix(k))
                    .map(str::trim)
                    .unwrap_or("")
            };
            let v: Value = serde_json::from_str(of("data:")).unwrap_or_default();
            match of("event:") {
                "error" => {
                    return Err(v["data"]["error"]
                        .as_str()
                        .unwrap_or("The model gave no answer.")
                        .into());
                }
                "done" => return Ok(true),
                "cancelled" => return Ok(false),
                name => on(name, &v),
            }
        }
    }
}
/// Adds the level to a request, unless the setting of the app is to decide.
fn at(mut body: Value, effort: &str) -> Value {
    if !effort.is_empty() {
        body["effort"] = json!(effort);
    }
    body
}
/// What `/effort` was given: a level, or nothing for the setting of the app.
fn level(word: &str) -> Option<&'static str> {
    if word.eq_ignore_ascii_case("auto") {
        return Some("");
    }
    eomara_core::effort::Effort::read(word).map(|e| e.name())
}
struct ChatReq<'a> {
    chat: Option<String>,
    model: &'a str,
    text: &'a str,
    effort: &'a str,
    attached: &'a [(String, String)],
    knowledge: Option<&'a str>,
}

async fn chat(
    api: &Api,
    req: ChatReq<'_>,
    to: &UnboundedSender<Ev>,
    stop: &CancellationToken,
) -> Res<()> {
    let id = match req.chat {
        Some(c) => c,
        None => {
            let title: String = req.text.chars().take(60).collect();
            let c = api
                .post(
                    "/api/conversations",
                    json!({ "title": title, "knowledge_id": req.knowledge }),
                )
                .await?;
            let id = t(&c["conversation"]["id"]).to_string();
            let _ = to.send(Ev::Chat(id.clone()));
            id
        }
    };
    let mut content = req.text.to_string();
    for (name, body) in req.attached {
        content.push_str(&format!("\n\nFile `{name}`:\n```\n{body}\n```"));
    }
    let g = api
        .post(
            &format!("/api/branches/{id}/generations"),
            at(
                json!({ "content": content, "model": req.model }),
                req.effort,
            ),
        )
        .await?;
    follow(api, t(&g["id"]), to, stop).await
}
/// Finds a collection, and lets the chat that is open answer from it. `off` ends that.
async fn collection(api: &Api, name: &str, chat: Option<String>) -> Res<Option<(String, String)>> {
    let k = if name.eq_ignore_ascii_case("off") || name.eq_ignore_ascii_case("none") {
        None
    } else {
        let k = crate::knowledge::named(api, name).await?;
        Some((t(&k["id"]).to_string(), t(&k["name"]).to_string()))
    };
    if let Some(c) = chat {
        let id = k.as_ref().map_or("", |k| k.0.as_str());
        api.call(
            reqwest::Method::PATCH,
            &format!("/api/conversations/{c}"),
            Some(json!({ "knowledge_id": id })),
        )
        .await?;
    }
    Ok(k)
}
/// What waits for the person in a run, and how it is said.
fn waiting(path: &str, p: &Value) -> (Wait, String) {
    let options: Vec<String> = p["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| t(o).to_string())
        .collect();
    let says = if let Some(q) = p["question"].as_str() {
        let mut l = format!("The agent asks: {q}");
        for (i, o) in options.iter().enumerate() {
            l += &format!("\n  {}. {o}", i + 1);
        }
        l
    } else if let Some(says) = p["says"].as_str() {
        format!("{says}? {}", t(&p["reason"]))
    } else {
        format!(
            "The agent wants to use {}. {}\n{}",
            t(&p["tool"]),
            t(&p["reason"]),
            p["diff"]
                .as_str()
                .map_or_else(|| format!("{:#}", p["args"]), str::to_string)
        )
    };
    let wait = Wait {
        path: path.into(),
        step: t(&p["step_id"]).into(),
        digest: t(&p["action_digest"]).into(),
        question: p["question"].is_string(),
        options,
        why: false,
    };
    (wait, says)
}
/// Sends an answer. When the engine refuses its words and the step still waits, it is asked again.
async fn send_answer(api: &Api, w: Wait, yes: bool, text: String, to: &UnboundedSender<Ev>) {
    let body = json!({ "action_digest": w.digest, "approved": yes, "text": text });
    let Err(e) = api
        .post(&format!("{}/approvals/{}", w.path, w.step), body)
        .await
    else {
        return;
    };
    let _ = to.send(Ev::Say(Who::Problem, e));
    if let Ok(r) = api.get(&w.path).await
        && r["pending_approval"]["step_id"] == w.step.as_str()
    {
        let (w, says) = waiting(&w.path, &r["pending_approval"]);
        let _ = to.send(Ev::Ask(w, says));
    }
}
/// What the engine recorded, also of a task that was stopped.
fn told(run: &Value, to: &UnboundedSender<Ev>) {
    if let Some(l) = crate::recorded(run) {
        let _ = to.send(Ev::Say(Who::Note, l));
    }
}
async fn agent(
    api: &Api,
    start: &str,
    mut body: Value,
    to: &UnboundedSender<Ev>,
    stop: &CancellationToken,
) -> Res<()> {
    body["questions"] = json!(true); // this app can show them. Pilot has none
    let r = api.post(start, body).await?;
    if r["stopped"] == true {
        let _ = to.send(Ev::Say(Who::Note, "Stopped.".into()));
        return Ok(());
    }
    if let Some(said) = r["said"].as_str() {
        let _ = to.send(Ev::Say(Who::Note, said.into()));
        return Ok(());
    }
    let path = format!("/api/agent/runs/{}", t(&r["id"]));
    let (mut shown, mut asked, mut stage) = (0, String::new(), String::new());
    loop {
        if stop.is_cancelled() {
            let r = api.post(&format!("{path}/cancel"), json!({})).await?;
            let _ = to.send(Ev::Say(Who::Problem, "Stopped.".into()));
            told(&r, to);
            return Ok(());
        }
        let r = api.get(&path).await?;
        if !asked.is_empty() && t(&r["pending_approval"]["step_id"]) != asked {
            let _ = to.send(Ev::Gone(std::mem::take(&mut asked)));
        }
        if let Some(s) = crate::new_stage(&r, &mut stage) {
            let _ = to.send(Ev::Say(Who::Note, s.into()));
        }
        let steps = r["steps"].as_array().cloned().unwrap_or_default();
        for x in steps
            .iter()
            .skip(shown)
            .take_while(|x| x["decision"] != "pending")
        {
            shown += 1;
            let args: String = x["args"].to_string().chars().take(140).collect();
            // Pilot says in words what a step does.
            let what = x["says"]
                .as_str()
                .map_or_else(|| format!("{} {args}", t(&x["tool"])), str::to_string);
            let _ = to.send(Ev::Say(
                Who::Note,
                format!("· {what} [{}]", t(&x["decision"])),
            ));
        }
        match t(&r["state"]) {
            "done" => {
                let _ = to.send(Ev::Say(Who::Model, t(&r["final_answer"]).into()));
                told(&r, to);
                return Ok(());
            }
            "halted" => {
                let _ = to.send(Ev::Say(Who::Problem, t(&r["halt_reason"]).into()));
                told(&r, to);
                return Ok(());
            }
            "awaiting_approval" if t(&r["pending_approval"]["step_id"]) != asked => {
                let (w, says) = waiting(&path, &r["pending_approval"]);
                asked.clone_from(&w.step);
                let _ = to.send(Ev::Ask(w, says));
            }
            _ => {}
        }
        tokio::select! { () = tokio::time::sleep(Duration::from_millis(300)) => {}, () = stop.cancelled() => {} }
    }
}
async fn review(
    api: &Api,
    folder: &Value,
    model: &str,
    effort: &str,
    to: &UnboundedSender<Ev>,
    stop: &CancellationToken,
) -> Res<()> {
    let r = api
        .post(
            "/api/reviews",
            at(
                json!({ "folder_id": folder, "mode": "working", "model": model }),
                effort,
            ),
        )
        .await?;
    let path = format!("/api/reviews/{}", t(&r["id"]));
    let r = loop {
        if stop.is_cancelled() {
            api.post(&format!("{path}/cancel"), json!({})).await?;
            return Err("Stopped.".into());
        }
        let r = api.get(&path).await?;
        if r["status"] != "running" {
            break r;
        }
        tokio::select! { () = tokio::time::sleep(Duration::from_millis(400)) => {}, () = stop.cancelled() => {} }
    };
    if r["status"] == "failed" {
        return Err(t(&r["error"]).into());
    }
    let mut out = String::new();
    for x in r["findings"].as_array().into_iter().flatten() {
        out += &format!(
            "{}:{}  {}\n{}\n{}\n\n",
            t(&x["path"]),
            x["line"],
            t(&x["severity"]).to_uppercase(),
            t(&x["title"]),
            t(&x["body"])
        );
    }
    let _ = to.send(Ev::Say(Who::Model, out + t(&r["summary"])));
    Ok(())
}

/// Reads the board again and again, often only while somebody looks at it, until the app ends.
async fn keep_up(
    api: Arc<Api>,
    mut seen: tokio::sync::watch::Receiver<(String, u64, bool)>,
    to: UnboundedSender<Ev>,
) {
    let mut said = String::new();
    let mut last_key = (String::new(), 0u64);
    let mut last_mark = String::new();
    loop {
        let (id, n, looks) = seen.borrow_and_update().clone();
        if !id.is_empty() {
            if last_key != (id.clone(), n) {
                last_key = (id.clone(), n);
                last_mark.clear();
            }
            let since = (!last_mark.is_empty()).then_some(last_mark.as_str());
            match fetch_since(&api, &id, n, since).await {
                Ok(News::Page(p)) => {
                    said.clear();
                    last_mark = t(&p.team["mark"]).to_string();
                    if to.send(Ev::Board(p)).is_err() {
                        return;
                    }
                }
                Ok(News::Live(live)) => {
                    said.clear();
                    if to.send(Ev::Live(id, n, live)).is_err() {
                        return;
                    }
                }
                // The same trouble is said once, not every second.
                Err(e) if e != said => {
                    said.clone_from(&e);
                    if to.send(Ev::Say(Who::Problem, e)).is_err() {
                        return;
                    }
                }
                Err(_) => {}
            }
        }
        let rest = Duration::from_millis(if looks { 1000 } else { 5000 });
        tokio::select! {
            r = seen.changed() => if r.is_err() { return },
            () = tokio::time::sleep(rest) => {}
        }
    }
}
/// `/team`: opens the newest team of the folder, begins one, or writes to a task.
async fn team(
    api: &Api,
    rest: &str,
    open: Option<String>,
    folder: &Value,
    model: &str,
    effort: &str,
) -> Res<Ev> {
    let newest = async || match open {
        Some(id) => Ok(id),
        None => {
            let v = api.get("/api/workspace").await?;
            let path = v["folders"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|f| f["id"] == *folder)
                .map(|f| f["path"].clone());
            let l = api.get("/api/teams").await?;
            l["teams"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|x| Some(&x["folder"]) == path.as_ref())
                .map(|x| t(&x["id"]).to_string())
                .ok_or_else(|| "This folder has no team yet. Begin with /team GOAL".to_string())
        }
    };
    if rest.is_empty() {
        return Ok(Ev::Open(newest().await?));
    }
    let first = rest.split_whitespace().next().unwrap_or("");
    if matches!(first, "back" | "tell") {
        let mut parts = rest.split_whitespace();
        let what = parts.next().unwrap_or("");
        let n_str = parts.next().unwrap_or("");
        let n = n_str
            .parse::<u64>()
            .map_err(|_| format!("Usage: /team {what} TASK_NUMBER MESSAGE"))?;
        let text = rest
            .strip_prefix(what)
            .unwrap_or("")
            .trim_start()
            .strip_prefix(n_str)
            .unwrap_or("")
            .trim();
        if text.is_empty() {
            return Err(format!("Usage: /team {what} TASK_NUMBER MESSAGE"));
        }
        let id = newest().await?;
        api.post(
            &format!("/api/teams/{id}/cards/{n}/{what}"),
            json!({ "text": text }),
        )
        .await?;
        return Ok(Ev::Open(id));
    }
    let v = api
        .post(
            "/api/teams",
            json!({ "folder": folder, "goal": rest, "options": at(json!({ "model": model }), effort) }),
        )
        .await?;
    Ok(Ev::Open(t(&v["id"]).into()))
}

pub async fn run(
    api: Api,
    folder: Option<Value>,
    model: Option<String>,
    effort: Option<&'static str>,
) -> Res<()> {
    let mut mode = String::from("auto");
    let mut attached: Vec<(String, String)> = vec![];
    let mut known: Option<(String, String)> = None;
    let models = api.get("/api/models").await?;
    let mut v = View {
        model: model.unwrap_or_else(|| t(&models["default"]).into()),
        folder: folder
            .as_ref()
            .map_or("no folder".into(), |f| safe(t(&f["path"]))),
        mode: mode.clone(),
        effort: effort.unwrap_or_default(),
        ..Default::default()
    };
    v.say(Who::Note, HELP);
    let api = Arc::new(api);
    let (to, mut from) = unbounded_channel();
    let keys = to.clone();
    std::thread::spawn(move || {
        while let Ok(e) = event::read() {
            if keys.send(Ev::Term(e)).is_err() {
                return;
            }
        }
    });
    // This also puts the terminal back in order when the program crashes.
    struct PasteGuard;
    impl Drop for PasteGuard {
        fn drop(&mut self) {
            let _ = execute!(std::io::stdout(), DisableBracketedPaste);
        }
    }
    let mut term = ratatui::try_init().map_err(|e| e.to_string())?;
    let _ = execute!(std::io::stdout(), EnableBracketedPaste);
    let _paste_guard = PasteGuard;
    let mut stop = CancellationToken::new();
    let mut here: Option<String> = None;
    // Which team and which task the board shows, and whether somebody looks at it.
    let (look, seen) = tokio::sync::watch::channel((String::new(), 0u64, false));
    tokio::spawn(keep_up(api.clone(), seen, to.clone()));
    let r = loop {
        if let Err(e) = term.draw(|f| v.draw(f)) {
            break Err(e.to_string());
        }
        let Some(e) = from.recv().await else {
            break Ok(());
        };
        match e {
            Ev::Term(Event::Paste(p)) if (v.wait.is_none() || v.writes()) && !v.on_board => {
                v.input.push_str(&safe(&p))
            }
            Ev::Term(Event::Key(k)) => match v.key(k) {
                Do::Nothing => {}
                Do::Quit => break Ok(()),
                Do::Stop => stop.cancel(),
                Do::Answer(w, yes, text) => {
                    v.say(
                        Who::Note,
                        match (w.question, yes) {
                            (true, true) => format!("You answered: {text}"),
                            (true, false) => "The agent decides by itself.".into(),
                            (false, true) => "Allowed.".into(),
                            (false, false) if text.is_empty() => "Refused.".into(),
                            (false, false) => format!("Refused: {text}"),
                        },
                    );
                    let (api, to) = (api.clone(), to.clone());
                    tokio::spawn(async move { send_answer(&api, w, yes, text, &to).await });
                }
                Do::Board(a) => match a {
                    Act::Nothing => {}
                    Act::Chat(text) => {
                        v.on_board = false;
                        if !text.is_empty() {
                            v.input = text;
                        }
                    }
                    Act::Look => {}
                    Act::Send(path, body, says) => {
                        let (api, to, look) = (api.clone(), to.clone(), look.clone());
                        tokio::spawn(async move {
                            let _ = to.send(match api.post(&path, body).await {
                                Ok(_) => Ev::Say(Who::Note, says.into()),
                                Err(e) => Ev::Say(Who::Problem, e),
                            });
                            look.send_modify(|_| {}); // the board is read again at once
                        });
                    }
                },
                Do::Send(text) => {
                    v.say(Who::Me, format!("> {text}"));
                    let (cmd, rest) = text.split_once(' ').unwrap_or((&text, ""));
                    let rest = rest.trim();
                    let id = folder.as_ref().map(|f| f["id"].clone());
                    let need =
                        "Start this in a folder that agents may use, or name one with --folder.";
                    match cmd {
                        "/quit" | "/exit" => break Ok(()),
                        "/help" => v.say(Who::Note, HELP),
                        "/new" => {
                            here = None;
                            v.said.clear();
                            v.say(Who::Note, "A new chat.");
                        }
                        "/models" => {
                            let (api, to) = (api.clone(), to.clone());
                            tokio::spawn(async move {
                                match api.get("/api/models").await {
                                    Ok(m) => {
                                        let l: Vec<String> = m["models"]
                                            .as_array()
                                            .into_iter()
                                            .flatten()
                                            .map(|x| t(x).to_string())
                                            .collect();
                                        let _ = to.send(Ev::Say(Who::Note, l.join("\n")));
                                    }
                                    Err(e) => {
                                        let _ = to.send(Ev::Say(Who::Problem, e));
                                    }
                                }
                            });
                        }
                        "/model" => {
                            let (api, to, wanted) = (api.clone(), to.clone(), rest.to_string());
                            tokio::spawn(async move {
                                match api.get("/api/models").await {
                                    Ok(m)
                                        if m["models"]
                                            .as_array()
                                            .is_some_and(|l| l.iter().any(|x| x == wanted.as_str())) =>
                                    {
                                        let _ = to.send(Ev::Model(wanted));
                                    }
                                    Ok(_) => {
                                        let _ = to.send(Ev::Say(
                                            Who::Problem,
                                            "There is no such model. /models lists them.".into(),
                                        ));
                                    }
                                    Err(e) => {
                                        let _ = to.send(Ev::Say(Who::Problem, e));
                                    }
                                }
                            });
                        }
                        "/agents" => {
                            let (api, to) = (api.clone(), to.clone());
                            tokio::spawn(async move {
                                match api.get("/api/agents").await {
                                    Ok(a) => {
                                        let l: Vec<String> = a["agents"]
                                            .as_array()
                                            .into_iter()
                                            .flatten()
                                            .map(|a| format!("{}  {}", t(&a["id"]), t(&a["description"])))
                                            .collect();
                                        let _ = to.send(Ev::Say(Who::Note, l.join("\n")));
                                    }
                                    Err(e) => {
                                        let _ = to.send(Ev::Say(Who::Problem, e));
                                    }
                                }
                            });
                        }
                        "/mode" if ["ask", "edits", "plan", "auto", "turbo"].contains(&rest) => {
                            mode = rest.into();
                            v.mode = mode.clone();
                            v.say(Who::Note, format!("Agents work in the mode “{mode}” now."));
                        }
                        "/mode" => v.say(
                            Who::Problem,
                            "Write /mode ask, /mode edits, /mode plan, /mode auto or /mode turbo.",
                        ),
                        "/think" => {
                            v.effort = if v.effort == "high" { "" } else { "high" };
                            v.say(
                                Who::Note,
                                if v.effort.is_empty() {
                                    "The effort is as set in the app."
                                } else {
                                    "The effort is high. The model thinks first, if it can."
                                },
                            );
                        }
                        "/effort" => match level(rest) {
                            Some(l) => {
                                v.effort = l;
                                v.say(
                                    Who::Note,
                                    if l.is_empty() {
                                        "The effort is as set in the app.".into()
                                    } else {
                                        format!("The effort is {} now.", crate::called(l))
                                    },
                                );
                            }
                            None => v.say(
                                Who::Problem,
                                "Write /effort low, medium, high, extra, max or auto.",
                            ),
                        },
                        "/attach" if rest.is_empty() => {
                            v.say(Who::Problem, "Write /attach path/to/file");
                        }
                        "/attach" if is_secret_path(rest) => {
                            v.say(
                                Who::Problem,
                                format!("Skipped {rest}: secret files stay off prompts."),
                            );
                        }
                        "/attach" => {
                            let (path, to) = (rest.to_string(), to.clone());
                            tokio::spawn(async move {
                                let p = path.clone();
                                let res = tokio::task::spawn_blocking(move || -> Res<String> {
                                    let pb = std::path::Path::new(&p);
                                    if eomara_core::tools::is_secret(pb)
                                        || eomara_core::tools::real(pb).is_ok_and(|r| {
                                            eomara_core::tools::is_secret(&r)
                                        })
                                    {
                                        return Err(format!(
                                            "Skipped {p}: secret files stay off prompts."
                                        ));
                                    }
                                    let meta = std::fs::metadata(pb)
                                        .map_err(|e| format!("Could not read {p}: {e}"))?;
                                    if meta.len() > 1_048_576 {
                                        return Err(format!(
                                            "Skipped {p}: file exceeds 1 MB limit."
                                        ));
                                    }
                                    std::fs::read_to_string(pb)
                                        .map_err(|e| format!("Could not read {p}: {e}"))
                                })
                                .await;
                                match res {
                                    Ok(Ok(body)) => {
                                        let clipped: String = body.chars().take(16_000).collect();
                                        let _ = to.send(Ev::Attached(path, clipped));
                                    }
                                    Ok(Err(msg)) => {
                                        let _ = to.send(Ev::Say(Who::Problem, msg));
                                    }
                                    Err(e) => {
                                        let _ = to.send(Ev::Say(
                                            Who::Problem,
                                            format!("Could not read {path}: {e}"),
                                        ));
                                    }
                                }
                            });
                        }
                        "/save" => match v.said.iter().rfind(|x| x.0 == Who::Model) {
                            _ if rest.is_empty() => {
                                v.say(Who::Problem, "Write /save notes.md or /save notes.pdf")
                            }
                            None => v.say(Who::Problem, "There is no answer to save yet."),
                            Some((_, text)) => {
                                let (api, to, text, path) = (
                                    api.clone(),
                                    to.clone(),
                                    text.clone(),
                                    std::path::PathBuf::from(rest),
                                );
                                tokio::spawn(async move {
                                    match crate::design::save(&api, &text, &path).await {
                                        Ok(m) => {
                                            let _ = to.send(Ev::Say(Who::Note, m));
                                        }
                                        Err(e) => {
                                            let _ = to.send(Ev::Say(Who::Problem, e));
                                        }
                                    }
                                });
                            }
                        },
                        "/memory" => {
                            let (api, to) = (api.clone(), to.clone());
                            tokio::spawn(async move {
                                match api.get("/api/memories").await {
                                    Ok(m) => {
                                        let l: Vec<String> = m["memories"]
                                            .as_array()
                                            .into_iter()
                                            .flatten()
                                            .map(|m| format!("· {}", t(&m["text"])))
                                            .collect();
                                        let _ = to.send(Ev::Say(
                                            Who::Note,
                                            if l.is_empty() {
                                                "Nothing yet. Write /remember and what to keep."
                                                    .into()
                                            } else {
                                                l.join("\n")
                                            },
                                        ));
                                    }
                                    Err(e) => {
                                        let _ = to.send(Ev::Say(Who::Problem, e));
                                    }
                                }
                            });
                        }
                        "/knowledge" if rest.is_empty() => v.say(
                            Who::Note,
                            match &known {
                                Some((_, name)) => format!(
                                    "Answering from {}. Use /knowledge NAME to switch, or /knowledge off.",
                                    safe(name)
                                ),
                                None => "Write /knowledge NAME to answer from a collection, or /knowledge off.".into(),
                            },
                        ),
                        "/knowledge" => {
                            let (api, to, name, here) =
                                (api.clone(), to.clone(), rest.to_string(), here.clone());
                            tokio::spawn(async move {
                                let e = match collection(&api, &name, here).await {
                                    Ok(k) => Ev::Knowledge(k),
                                    Err(e) => Ev::Say(Who::Problem, e),
                                };
                                let _ = to.send(e);
                            });
                        }
                        "/pilot" if crate::pilot::switch(rest).is_some() => {
                            let (api, to) = (api.clone(), to.clone());
                            let s = crate::pilot::switch(rest).expect("checked");
                            tokio::spawn(async move {
                                let r = match s {
                                    Ok(s) => crate::pilot::turn(&api, s).await,
                                    Err(e) => Err(e),
                                };
                                let _ = to.send(match r {
                                    Ok(m) => Ev::Say(Who::Note, m),
                                    Err(e) => Ev::Say(Who::Problem, e),
                                });
                            });
                        }
                        "/design" | "/remember" if rest.is_empty() => {
                            v.say(Who::Problem, format!("Write what it is about after {cmd}."))
                        }
                        "/agent" | "/auto" | "/turbo" | "/workflow" | "/review" | "/team"
                            if id.is_none() =>
                        {
                            v.say(Who::Problem, need)
                        }
                        "/auto" | "/turbo" | "/workflow" if rest.is_empty() => v.say(
                            Who::Problem,
                            format!("Write it like this: {cmd} Add unit tests for auth.rs"),
                        ),
                        "/team" => {
                            let (api, to, rest) = (api.clone(), to.clone(), rest.to_string());
                            let open = v.team.as_ref().map(|b| b.id.clone());
                            let (model, effort) = (v.model.clone(), v.effort);
                            let folder = id.expect("checked");
                            tokio::spawn(async move {
                                let e = match team(&api, &rest, open, &folder, &model, effort).await {
                                    Ok(e) => e,
                                    Err(e) => Ev::Say(Who::Problem, e),
                                };
                                let _ = to.send(e);
                            });
                        }
                        "/agent" if !rest.contains(' ') => v.say(
                            Who::Problem,
                            "Write it like this: /agent explorer Where are the settings read?",
                        ),
                        _ => {
                            v.busy = true;
                            stop = CancellationToken::new();
                            let (api, to, stop, model, here, effort) = (
                                api.clone(),
                                to.clone(),
                                stop.clone(),
                                v.model.clone(),
                                here.clone(),
                                v.effort,
                            );
                            let (cmd, rest) = (cmd.to_string(), rest.to_string());
                            let known = known.clone();
                            let mode = mode.clone();
                            let files = std::mem::take(&mut attached);
                            v.attached_count = 0;
                            tokio::spawn(async move {
                                let file_json: Vec<Value> = files
                                    .iter()
                                    .map(|(n, b)| json!({ "name": n, "text": b }))
                                    .collect();
                                let r = match cmd.as_str() {
                                    "/auto" => {
                                        agent(&api, "/api/agent/runs", at(json!({ "agent": "engineer", "goal": rest, "folder": id, "model": model, "mode": "auto", "files": file_json }), effort), &to, &stop).await
                                    }
                                    "/workflow" => {
                                        agent(&api, "/api/agent/runs", at(json!({ "agent": "engineer", "goal": rest, "folder": id, "model": model, "mode": if mode == "plan" { "auto" } else { &mode }, "workflow": true, "files": file_json }), effort), &to, &stop).await
                                    }
                                    "/turbo" => {
                                        agent(&api, "/api/agent/runs", at(json!({ "agent": "engineer", "goal": rest, "folder": id, "model": model, "mode": "turbo", "files": file_json }), effort), &to, &stop).await
                                    }
                                    "/agent" => {
                                        let (who, goal) = rest.split_once(' ').expect("checked");
                                        agent(&api, "/api/agent/runs", at(json!({ "agent": who, "goal": goal, "folder": id, "model": model, "mode": mode, "files": file_json }), effort), &to, &stop).await
                                    }
                                    "/pilot" => {
                                        agent(&api, "/api/pilot/tasks", at(json!({ "goal": rest, "model": model }), effort), &to, &stop).await
                                    }
                                    "/review" => {
                                        review(&api, &id.expect("checked"), &model, effort, &to, &stop)
                                            .await
                                    }
                                    _ => {
                                        let text = match cmd.as_str() {
                                            "/design" => format!("/design-doc {rest}"),
                                            _ => text.clone(),
                                        };
                                        chat(
                                            &api,
                                            ChatReq {
                                                chat: here,
                                                model: &model,
                                                text: &text,
                                                effort,
                                                attached: &files,
                                                knowledge: known.as_ref().map(|k| k.0.as_str()),
                                            },
                                            &to,
                                            &stop,
                                        )
                                        .await
                                    }
                                };
                                if let Err(e) = r {
                                    let _ = to.send(Ev::Say(Who::Problem, e));
                                }
                                let _ = to.send(Ev::Done);
                            });
                        }
                    }
                }
            },
            Ev::Term(_) => {}
            Ev::Answer(text, whole) => {
                let text = safe(&text);
                if whole {
                    if matches!(v.said.last(), Some((Who::Model, _))) {
                        if let Some(l) = v.said.last_mut() {
                            l.1 = text;
                        }
                    } else {
                        v.said.push((Who::Model, text));
                    }
                } else {
                    if !matches!(v.said.last(), Some((Who::Model, _))) {
                        v.said.push((Who::Model, String::new()));
                    }
                    if let Some(l) = v.said.last_mut() {
                        l.1.push_str(&text);
                    }
                }
            }
            Ev::Model(m) => v.model = m,
            Ev::Attached(path, clipped) => {
                attached.push((path.clone(), clipped));
                v.attached_count = attached.len();
                v.say(Who::Note, format!("Attached {path}."));
            }
            Ev::Say(w, text) => {
                if v.on_board
                    && let Some(b) = &mut v.team
                {
                    b.notice = Some((w == Who::Problem, text.clone()));
                }
                v.say(w, text);
            }
            Ev::Ask(w, text) => {
                v.say(Who::Note, text);
                v.ask(w);
            }
            Ev::Gone(step) => {
                if v.wait.as_ref().is_some_and(|w| w.step == step) {
                    v.end_wait();
                    v.say(Who::Note, "This does not wait for you any more.");
                }
            }
            Ev::Knowledge(k) => {
                v.say(
                    Who::Note,
                    match &k {
                        Some(k) => format!("Answers come from {} now.", safe(&k.1)),
                        None => "Answers come from what the model knows.".into(),
                    },
                );
                known = k;
            }
            Ev::Open(id) => {
                if v.team.as_ref().is_none_or(|b| b.id != id) {
                    v.team = Some(Board::new(&id));
                }
                v.on_board = true;
            }
            Ev::Board(page) => {
                if let Some(b) = &mut v.team {
                    b.show(page);
                }
            }
            Ev::Live(id, n, live) => {
                if let Some(b) = &mut v.team {
                    b.hear(&id, n, live);
                }
            }
            Ev::Chat(id) => here = Some(id),
            Ev::Step(s) => v.step = safe(&s),
            Ev::Done => {
                v.step.clear();
                v.busy = false;
                v.end_wait();
            }
        }
        if let Some(b) = &v.team {
            let now = (b.id.clone(), b.chosen, v.on_board);
            look.send_if_modified(|was| {
                let new = *was != now;
                *was = now;
                new
            });
        }
    };
    let _ = execute!(std::io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    if v.busy {
        stop.cancel(); // an answer or an agent does not go on unseen
        let _ = tokio::time::timeout(Duration::from_secs(3), async {
            while let Some(e) = from.recv().await {
                if matches!(e, Ev::Done) {
                    break;
                }
            }
        })
        .await;
    }
    r
}

fn is_secret_path(path: &str) -> bool {
    let secret_dir = |p: &std::path::Path| {
        let mut it = p.components().peekable();
        while let Some(c) = it.next() {
            if it.peek().is_some()
                && matches!(
                    c.as_os_str().to_string_lossy().to_lowercase().as_str(),
                    "secret" | "secrets"
                )
            {
                return true;
            }
        }
        false
    };
    let pb = std::path::Path::new(path);
    eomara_core::tools::is_secret(pb)
        || secret_dir(pb)
        || eomara_core::tools::real(pb)
            .is_ok_and(|r| eomara_core::tools::is_secret(&r) || secret_dir(&r))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    fn press(v: &mut View, c: KeyCode) -> Do {
        v.key(KeyEvent::new(c, KeyModifiers::NONE))
    }
    fn write(v: &mut View, text: &str) {
        for c in text.chars() {
            assert!(matches!(press(v, KeyCode::Char(c)), Do::Nothing), "{c}");
        }
    }
    fn action() -> Wait {
        Wait {
            path: "p".into(),
            step: "s".into(),
            digest: "d".into(),
            question: false,
            options: vec![],
            why: false,
        }
    }
    fn question() -> Wait {
        Wait {
            question: true,
            options: vec!["English".into(), "Telugu".into()],
            ..action()
        }
    }
    fn screen(v: &mut View) -> String {
        let mut t = Terminal::new(TestBackend::new(40, 12)).unwrap();
        t.draw(|f| v.draw(f)).unwrap();
        t.backend().to_string()
    }
    #[test]
    fn long_lines_break_at_spaces() {
        assert_eq!(wrap("one two three", 8), ["one two ", "three"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("日本語", 4), ["日本", "語"]);
        assert_eq!(wrap("", 4), [""]);
    }
    #[test]
    fn typing_shows_and_sends() {
        let mut v = View {
            model: "test:1b".into(),
            ..Default::default()
        };
        for c in "Hi".chars() {
            press(&mut v, KeyCode::Char(c));
        }
        let s = screen(&mut v);
        assert!(s.contains("test:1b") && s.contains("│Hi"), "{s}");
        assert!(matches!(press(&mut v, KeyCode::Enter), Do::Send(t) if t == "Hi"));
        assert!(v.input.is_empty());
        v.busy = true;
        v.input = "more".into();
        assert!(
            matches!(press(&mut v, KeyCode::Enter), Do::Nothing),
            "one thing at a time"
        );
        assert!(matches!(press(&mut v, KeyCode::Esc), Do::Stop));
    }
    #[test]
    fn only_a_clear_yes_allows() {
        let wait = || Some(action());
        let mut v = View {
            busy: true,
            wait: wait(),
            ..Default::default()
        };
        assert!(screen(&mut v).contains("Allow this once?"));
        for k in [KeyCode::Enter, KeyCode::Char('Y'), KeyCode::Char(' ')] {
            assert!(matches!(press(&mut v, k), Do::Nothing));
        }
        assert!(v.input.is_empty());
        assert!(matches!(
            press(&mut v, KeyCode::Char('y')),
            Do::Answer(_, true, _)
        ));
        v.wait = wait();
        assert!(matches!(
            press(&mut v, KeyCode::Esc),
            Do::Answer(_, false, _)
        ));
        v.wait = wait();
        v.input = "half a sentence".into();
        assert!(
            matches!(press(&mut v, KeyCode::Char('y')), Do::Nothing),
            "typed before the question came"
        );
        // Tab cannot obscure an active approval, and Ctrl-U clears stray input so y works.
        v.team = Some(Board::new("t1"));
        assert!(matches!(press(&mut v, KeyCode::Tab), Do::Nothing));
        assert!(!v.on_board);
        v.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        assert!(v.input.is_empty());
        assert!(matches!(
            press(&mut v, KeyCode::Char('y')),
            Do::Answer(_, true, _)
        ));
    }
    #[test]
    fn a_question_takes_words_a_number_or_nothing() {
        let mut v = View {
            busy: true,
            input: "a later wish".into(),
            ..Default::default()
        };
        v.ask(question());
        assert!(screen(&mut v).contains("Answer or its number"));
        assert!(
            matches!(press(&mut v, KeyCode::Enter), Do::Nothing),
            "what was being written before is no answer, and nothing is none either"
        );
        write(&mut v, "yes, any name"); // y and n are letters here
        assert!(screen(&mut v).contains("│yes, any name"));
        assert!(
            matches!(press(&mut v, KeyCode::Enter), Do::Answer(w, true, t) if w.question && t == "yes, any name")
        );
        assert!(v.wait.is_none());
        assert_eq!(v.input, "a later wish");
        v.ask(question());
        write(&mut v, "2");
        assert!(matches!(press(&mut v, KeyCode::Enter), Do::Answer(_, true, t) if t == "Telugu"));
        v.ask(question());
        write(&mut v, "hm");
        assert!(matches!(press(&mut v, KeyCode::Esc), Do::Answer(_, false, t) if t.is_empty()));
        assert_eq!(v.input, "a later wish");
    }
    #[test]
    fn a_no_can_say_what_to_do_instead() {
        let mut v = View {
            busy: true,
            input: "half".into(),
            ..Default::default()
        };
        v.ask(action());
        write(&mut v, "n");
        assert!(screen(&mut v).contains("What should it do instead?"));
        assert!(matches!(press(&mut v, KeyCode::Esc), Do::Nothing), "back");
        assert!(screen(&mut v).contains("Allow this once?"));
        assert_eq!(v.input, "half");
        write(&mut v, "nname it my.txt");
        assert!(
            matches!(press(&mut v, KeyCode::Enter), Do::Answer(_, false, t) if t == "name it my.txt")
        );
        assert_eq!(v.input, "half");
        v.ask(action());
        write(&mut v, "n");
        assert!(
            matches!(press(&mut v, KeyCode::Enter), Do::Answer(_, false, t) if t.is_empty()),
            "a reason is not needed"
        );
        // Somebody who looks at the board is told.
        v.team = Some(Board::new("t1"));
        v.on_board = true;
        v.ask(question());
        let said = v.team.as_ref().unwrap().notice.as_ref().unwrap();
        assert!(said.1.contains("Tab"));
    }
    /// An engine with one run. It asks, refuses words with a key, and ends after an answer.
    async fn engine() -> (Api, Arc<std::sync::Mutex<Vec<Value>>>) {
        use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
        type Got = Arc<std::sync::Mutex<Vec<Value>>>;
        let run = |got: &Got| {
            let ended = got.lock().unwrap().iter().any(|b| b["end"] == true);
            let state = if ended { "done" } else { "awaiting_approval" };
            let mut r =
                json!({ "id": "r1", "state": state, "steps": [], "final_answer": "It is there." });
            if ended {
                r["record"] = json!(["Changed a.txt"]);
            } else {
                r["pending_approval"] = json!({ "step_id": "s1", "tool": "ask_person", "action_digest": "d1", "question": "Which?", "options": ["One", "Two"] });
            }
            r
        };
        let end = |got: &Got, mut b: Value| {
            b["end"] = json!(true);
            got.lock().unwrap().push(b);
        };
        let got = Got::default();
        let app = Router::new()
            .route(
                "/api/agent/runs",
                post(
                    move |State(got): State<Got>, Json(b): Json<Value>| async move {
                        got.lock().unwrap().push(b);
                        Json(run(&got))
                    },
                ),
            )
            .route(
                "/api/agent/runs/r1",
                axum::routing::get(move |State(got): State<Got>| async move { Json(run(&got)) }),
            )
            .route(
                "/api/agent/runs/r1/approvals/s1",
                post(
                    move |State(got): State<Got>, Json(b): Json<Value>| async move {
                        if t(&b["text"]).contains("sk-") {
                            return (
                                StatusCode::BAD_REQUEST,
                                Json(json!({ "error": "This seems to contain a key" })),
                            );
                        }
                        end(&got, b);
                        (StatusCode::OK, Json(run(&got)))
                    },
                ),
            )
            .route(
                "/api/agent/runs/r1/cancel",
                post(move |State(got): State<Got>| async move {
                    end(&got, json!({}));
                    Json(run(&got))
                }),
            )
            .with_state(got.clone());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = Api {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            base: format!("http://{}", l.local_addr().unwrap()),
            token: "x".into(),
            email: None,
        };
        tokio::spawn(async move { axum::serve(l, app).await });
        (api, got)
    }
    #[tokio::test]
    async fn a_task_asks_and_its_record_is_shown() {
        let (api, got) = engine().await;
        let (api, stop) = (Arc::new(api), CancellationToken::new());
        let (to, mut from) = unbounded_channel();
        let (a, t2, s2) = (api.clone(), to.clone(), stop.clone());
        let works = tokio::spawn(async move {
            agent(&a, "/api/agent/runs", json!({ "goal": "x" }), &t2, &s2).await
        });
        let Some(Ev::Ask(w, says)) = from.recv().await else {
            panic!("a question")
        };
        assert_eq!(says, "The agent asks: Which?\n  1. One\n  2. Two");
        assert_eq!(got.lock().unwrap()[0]["questions"], true);
        // Words with a key are refused, and the question is there again.
        send_answer(&api, w, true, "sk-1".into(), &to).await;
        assert!(matches!(from.recv().await, Some(Ev::Say(Who::Problem, e)) if e.contains("key")));
        let Some(Ev::Ask(w, _)) = from.recv().await else {
            panic!("the question again")
        };
        send_answer(&api, w, true, "Two".into(), &to).await;
        assert!(matches!(from.recv().await, Some(Ev::Gone(s)) if s == "s1"));
        assert!(matches!(from.recv().await, Some(Ev::Say(Who::Model, a)) if a == "It is there."));
        assert!(
            matches!(from.recv().await, Some(Ev::Say(Who::Note, l)) if l == "Recorded by the engine: Changed a.txt.")
        );
        works.await.unwrap().unwrap();
        let sent = got.lock().unwrap()[1].clone();
        assert_eq!(
            (&sent["action_digest"], &sent["approved"], &sent["text"]),
            (&json!("d1"), &json!(true), &json!("Two"))
        );
    }
    #[tokio::test]
    async fn an_open_task_shows_new_words_of_its_agent_on_an_unchanged_board() {
        use axum::{Json, Router, extract::RawQuery, routing::get};
        let app = Router::new()
            .route(
                "/api/teams/t1",
                get(|RawQuery(q): RawQuery| async move {
                    let live = |text: &str| json!({ "1": { "what": "Writes", "text": text } });
                    Json(if q.unwrap_or_default().contains("since=m1") {
                        json!({ "same": true, "mark": "m1", "live": live("next words") })
                    } else {
                        json!({ "id": "t1", "mark": "m1", "live": live("first words"), "cards": [{ "n": 1, "title": "One", "column": "working", "state": "working" }] })
                    })
                }),
            );
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = Api {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            base: format!("http://{}", l.local_addr().unwrap()),
            token: "x".into(),
            email: None,
        };
        tokio::spawn(async move { axum::serve(l, app).await });
        let (to, mut from) = unbounded_channel();
        let (look, seen) = tokio::sync::watch::channel(("t1".to_string(), 1u64, true));
        tokio::spawn(keep_up(Arc::new(api), seen, to));
        let Some(Ev::Board(p)) = from.recv().await else {
            panic!("the board")
        };
        assert!(p.live.contains("first words"), "{p:?}");
        look.send_modify(|_| {});
        let Some(Ev::Live(id, 1, live)) = from.recv().await else {
            panic!("the live words")
        };
        assert!(id == "t1" && live.contains("next words"), "{live}");
    }
    #[tokio::test]
    async fn a_task_that_is_stopped_has_a_record_too() {
        let (api, _) = engine().await;
        let (to, mut from) = unbounded_channel();
        let stop = CancellationToken::new();
        stop.cancel();
        agent(&api, "/api/agent/runs", json!({}), &to, &stop)
            .await
            .unwrap();
        assert!(matches!(from.recv().await, Some(Ev::Say(Who::Problem, e)) if e == "Stopped."));
        assert!(
            matches!(from.recv().await, Some(Ev::Say(Who::Note, l)) if l.contains("Changed a.txt"))
        );
    }
    #[test]
    fn control_codes_never_reach_the_screen() {
        let mut v = View::default();
        v.say(Who::Model, "a\u{1b}[2Jb");
        assert_eq!(v.said[0].1, "a[2Jb");
        for i in 0..50 {
            v.say(Who::Note, format!("line {i}"));
        }
        assert!(screen(&mut v).contains("line 49"));
        v.up = 1000;
        assert!(screen(&mut v).contains("a[2Jb"));
    }
    #[test]
    fn the_effort_is_read_shown_and_sent() {
        assert_eq!(
            ["extra", "HIGH", "auto", "huge", ""].map(level),
            [Some("xhigh"), Some("high"), Some(""), None, None]
        );
        assert_eq!(
            at(json!({}), ""),
            json!({}),
            "the setting of the app decides"
        );
        assert_eq!(at(json!({}), "max"), json!({ "effort": "max" }));
        let mut v = View::default();
        assert!(!screen(&mut v).contains("[extra]"));
        v.effort = "xhigh";
        assert!(screen(&mut v).contains("[extra]"));
    }
    #[test]
    fn secret_paths_are_rejected_for_attach() {
        assert!(is_secret_path(".env"));
        assert!(is_secret_path("config/.env.local"));
        assert!(is_secret_path("keys/server.pem"));
        assert!(is_secret_path("secrets/token.txt"));
        assert!(is_secret_path(".ssh/config"));
        assert!(is_secret_path("cli.token"));
        assert!(is_secret_path("keys.env"));
        assert!(is_secret_path("secrets.json"));
        assert!(!is_secret_path(".env.example"));
        assert!(!is_secret_path("src/main.rs"));
    }
}
