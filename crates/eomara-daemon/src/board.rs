//! The board of a team in the terminal app. One line for each task, and the chosen one in full.
use crate::{
    Api, Res, safe, t,
    tui::{wide, wrap},
};
use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::Paragraph,
};
use serde_json::{Value, json};

/// From this width on, the tasks and the chosen one are beside each other.
const BESIDE: u16 = 100;

/// What a key would do now. It belongs to what is on the screen, so a yes never answers something newer.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Can {
    #[default]
    Nothing,
    Answer {
        path: String,
        step: String,
        digest: String,
    },
    Accept(String),
    Retry,
    Take(String),
    Start(Value),
}
/// The board and one task, as the engine gave them. Task 0 is the team itself.
#[derive(Default, Debug)]
pub struct Page {
    pub team: Value,
    pub n: u64,
    pub text: String,
    /// What the agent of the task writes this second. It changes while the board stays the same.
    pub live: String,
    pub can: Can,
}
/// What the engine said to a question about the board.
#[derive(Debug)]
pub enum News {
    Page(Page),
    /// The board is the same, and this is what the agent of the task writes now.
    Live(String),
}
#[derive(Debug, PartialEq)]
pub enum Act {
    Nothing,
    /// Back to the chat, perhaps with the beginning of a command.
    Chat(String),
    /// Another task was chosen, so it has to be fetched.
    Look,
    /// A request for the engine, and what to say when it worked.
    Send(String, Value, &'static str),
}
#[derive(Default)]
pub struct Board {
    pub id: String,
    pub page: Page,
    pub chosen: u64,
    pub notice: Option<(bool, String)>,
    /// In a narrow window: the chosen task instead of the list.
    open: bool,
    up: usize,
    wide: bool,
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
const COLUMNS: [(&str, &str); 5] = [
    ("needs", "Needs you"),
    ("working", "Working"),
    ("todo", "To do"),
    ("done", "Done"),
    ("later", "Later"),
];
impl Board {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            ..Default::default()
        }
    }
    /// The numbers in the order of the screen. The team itself comes first.
    fn order(&self) -> Vec<u64> {
        let cards = &self.page.team["cards"];
        std::iter::once(0)
            .chain(COLUMNS.iter().flat_map(|(id, _)| {
                list(cards)
                    .filter(move |c| c["column"] == *id)
                    .filter_map(|c| c["n"].as_u64())
            }))
            .collect()
    }
    pub fn needs(&self) -> usize {
        list(&self.page.team["cards"])
            .filter(|c| c["column"] == "needs")
            .count()
            + usize::from(
                self.page.team["state"] == "paused" && !self.page.team["why_code"].is_null(),
            )
    }
    /// Takes over what the engine said. An answer about a task that is no longer chosen changes only the list.
    pub fn show(&mut self, page: Page) {
        if t(&page.team["id"]) != self.id {
            return;
        }
        if page.n == self.chosen {
            self.page = page;
        } else {
            self.page.team = page.team;
        }
    }
    /// The board stayed the same, and the agent of a task went on writing.
    pub fn hear(&mut self, id: &str, n: u64, live: String) {
        if id == self.id && n == self.page.n {
            self.page.live = live;
        }
    }
    pub fn key(&mut self, k: KeyEvent) -> Act {
        let step = |by: i64, b: &mut Self| {
            let l = b.order();
            let at = l.iter().position(|n| *n == b.chosen).unwrap_or(0) as i64;
            let new = l[(at + by).clamp(0, l.len() as i64 - 1) as usize];
            if new == b.chosen {
                return Act::Nothing;
            }
            b.chosen = new;
            b.up = 0;
            Act::Look
        };
        // Only what is shown can be answered.
        let shown = self.page.n == self.chosen && (self.wide || self.open);
        let n = self.chosen;
        let team = format!("/api/teams/{}", self.id);
        self.notice = None;
        let mod_held = k
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match k.code {
            KeyCode::Tab => Act::Chat(String::new()),
            KeyCode::Esc if self.open && !self.wide => {
                self.open = false;
                Act::Nothing
            }
            KeyCode::Esc => Act::Chat(String::new()),
            KeyCode::Up => step(-1, self),
            KeyCode::Down => step(1, self),
            KeyCode::PageUp => {
                self.up = self.up.saturating_sub(10);
                Act::Nothing
            }
            KeyCode::PageDown => {
                self.up += 10;
                Act::Nothing
            }
            KeyCode::Enter => {
                self.open = true;
                self.up = 0;
                Act::Nothing
            }
            KeyCode::Char('p') if !mod_held => match t(&self.page.team["state"]) {
                "running" => Act::Send(format!("{team}/pause"), json!({}), "Paused."),
                "paused" | "stopped" => {
                    Act::Send(format!("{team}/start"), json!({}), "It goes on.")
                }
                _ => Act::Nothing,
            },
            KeyCode::Char(c) if shown && !mod_held => match (c, self.page.can.clone()) {
                ('y' | 'n', Can::Answer { path, step, digest }) => {
                    self.page.can = Can::Nothing;
                    Act::Send(
                        format!("{path}/approvals/{step}"),
                        json!({ "action_digest": digest, "approved": c == 'y' }),
                        if c == 'y' { "Allowed." } else { "Refused." },
                    )
                }
                ('y', Can::Accept(digest)) => {
                    self.page.can = Can::Nothing;
                    Act::Send(
                        format!("{team}/cards/{n}/accept"),
                        json!({ "digest": digest }),
                        "Accepted.",
                    )
                }
                ('n', Can::Accept(_) | Can::Retry) => Act::Chat(format!("/team back {n} ")),
                ('r', Can::Retry) => {
                    self.page.can = Can::Nothing;
                    Act::Send(format!("{team}/cards/{n}/retry"), json!({}), "Once more.")
                }
                ('s', Can::Start(rev)) => {
                    self.page.can = Can::Nothing;
                    Act::Send(format!("{team}/start"), json!({ "rev": rev }), "Started.")
                }
                ('t', Can::Take(digest)) => {
                    self.page.can = Can::Nothing;
                    Act::Send(
                        format!("{team}/take"),
                        json!({ "digest": digest }),
                        "The result is in your folder. Nothing is committed.",
                    )
                }
                _ => Act::Nothing,
            },
            _ => Act::Nothing,
        }
    }
    fn hint(&self) -> (String, bool) {
        let shown = self.page.n == self.chosen && (self.wide || self.open);
        let now = match &self.page.can {
            _ if !shown => "",
            Can::Nothing => "",
            Can::Answer { .. } => "Allow this once?  y = yes   n = no",
            Can::Accept(_) => "Is this change good?  y = yes   n = say what to change",
            Can::Retry => "r = try again   n = say what to do",
            Can::Take(_) => "t = take the result into your folder",
            Can::Start(_) => "s = start",
        };
        if !now.is_empty() {
            return (now.into(), true);
        }
        let p = match t(&self.page.team["state"]) {
            "running" => "   p pauses",
            "paused" | "stopped" => "   p goes on",
            _ => "",
        };
        let open = if self.wide {
            ""
        } else if self.open {
            "   Esc shows the list"
        } else {
            "   Return opens"
        };
        (format!("↑↓ choose{open}{p}   Tab chat"), false)
    }
    fn lines(&self, width: usize) -> Vec<Line<'static>> {
        let v = &self.page.team;
        let cut = |s: String| {
            let mut l = wrap(&s, width);
            if l.len() > 1 {
                l.swap_remove(0).trim_end().to_string() + "…"
            } else {
                l.remove(0)
            }
        };
        let row = |n: u64, text: String| {
            let l = Line::raw(cut(safe(&text)));
            if n == self.chosen {
                l.style(Style::new().add_modifier(Modifier::REVERSED))
            } else {
                l
            }
        };
        let mut out = vec![row(
            0,
            format!("{}, {} of {} done", t(&v["name"]), v["done"], v["all"]),
        )];
        for (id, title) in COLUMNS {
            let l: Vec<&Value> = list(&v["cards"]).filter(|c| c["column"] == id).collect();
            if l.is_empty() {
                continue;
            }
            out.push(Line::default());
            let colour = if id == "needs" {
                Color::Yellow
            } else {
                Color::Reset
            };
            out.push(Line::styled(
                format!("{title} ({})", l.len()),
                Style::new().fg(colour).add_modifier(Modifier::BOLD),
            ));
            for c in l {
                let n = c["n"].as_u64().unwrap_or(0);
                out.push(row(n, format!(" {n}  {}", t(&c["title"]))));
                out.push(Line::styled(
                    cut(format!("    {}", safe(t(&c["says"])))),
                    Style::new().add_modifier(Modifier::DIM),
                ));
            }
        }
        out
    }
    fn draw_text(&mut self, f: &mut Frame, at: Rect) {
        if self.page.n != self.chosen {
            f.render_widget(Line::raw("…"), at);
            return;
        }
        let mut lines: Vec<Line> = vec![];
        for l in self.page.text.lines().chain(self.page.live.lines()) {
            let style = match l.chars().next() {
                Some('+') => Style::new().fg(Color::Green),
                Some('-') => Style::new().fg(Color::Red),
                Some('@') => Style::new().add_modifier(Modifier::DIM),
                _ => Style::new(),
            };
            lines.extend(
                wrap(l, at.width.max(1) as usize)
                    .into_iter()
                    .map(|x| Line::styled(x, style)),
            );
        }
        self.up = self.up.min(lines.len().saturating_sub(at.height as usize));
        f.render_widget(
            Paragraph::new(
                lines
                    .into_iter()
                    .skip(self.up)
                    .take(at.height as usize)
                    .collect::<Vec<_>>(),
            ),
            at,
        );
    }
    pub fn draw(&mut self, f: &mut Frame) {
        self.wide = f.area().width >= BESIDE;
        let [head, body, foot] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .areas(f.area());
        f.render_widget(
            Line::styled(
                format!("Team  {}", safe(t(&self.page.team["says"]))),
                Style::new().add_modifier(Modifier::BOLD),
            ),
            head,
        );
        let list = |b: &Self, f: &mut Frame, at: Rect| {
            let l = b.lines(at.width as usize);
            // The chosen task stays in view.
            let on = l
                .iter()
                .position(|x| x.style.add_modifier.contains(Modifier::REVERSED))
                .unwrap_or(0);
            let from = (on + 3).saturating_sub(at.height as usize);
            f.render_widget(
                Paragraph::new(l.into_iter().skip(from).collect::<Vec<_>>()),
                at,
            );
        };
        if self.wide {
            let [left, _, right] = Layout::horizontal([
                Constraint::Percentage(36),
                Constraint::Length(2),
                Constraint::Min(1),
            ])
            .areas(body);
            list(self, f, left);
            self.draw_text(f, right);
        } else if self.open {
            self.draw_text(f, body);
        } else {
            list(self, f, body);
        }
        let (says, asks) = self.hint();
        debug_assert!(wide(&says) < 80);
        let (foot_text, style) = match &self.notice {
            Some((true, msg)) => (
                safe(msg),
                Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
            Some((false, msg)) => (safe(msg), Style::new().fg(Color::Green)),
            None => (
                says,
                if asks {
                    Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::new().add_modifier(Modifier::DIM)
                },
            ),
        };
        f.render_widget(Line::styled(foot_text, style), foot);
    }
}

/// The end of what the agent of a task writes right now. Nothing when it does not write.
fn live_of(team: &Value, n: u64) -> String {
    let live = &team["live"][n.to_string()];
    if live.is_null() {
        return String::new();
    }
    let text = t(&live["text"]);
    // The end of what it writes is the news.
    let from = text.char_indices().rev().nth(1500).map_or(0, |x| x.0);
    safe(&format!("{} …\n{}", t(&live["what"]), &text[from..]))
}
/// Fetches the board and everything about the chosen task. When the board still has the mark `since`, only the live words come.
pub async fn fetch_since(api: &Api, id: &str, n: u64, since: Option<&str>) -> Res<News> {
    let path = format!("/api/teams/{id}");
    let url = match since {
        Some(m) if !m.is_empty() => format!("{path}?live={n}&since={m}"),
        _ => format!("{path}?live={n}"),
    };
    let team = api.get(&url).await?;
    if team["same"] == true {
        return Ok(News::Live(live_of(&team, n)));
    }
    let (mut o, mut can) = (String::new(), Can::Nothing);
    let mut add = |s: String| {
        if !s.trim().is_empty() {
            o.push_str(&s);
            o.push('\n');
        }
    };
    let card = list(&team["cards"]).find(|c| c["n"] == n);
    let Some(c) = card else {
        if !t(&team["why"]).is_empty() {
            add(format!("{}\n", t(&team["why"])));
        }
        match t(&team["state"]) {
            "ready" => {
                add(crate::team::plan(&team));
                can = Can::Start(team["rev"].clone());
            }
            _ => {
                for r in list(&team["reviews"]).take(1) {
                    for p in list(&r["passes"]).flat_map(|p| list(&p["points"])) {
                        add(format!("{}: {}", t(&p["state"]), t(&p["text"])));
                    }
                    for x in list(&r["passes"]).filter_map(crate::team::unreadable) {
                        add(x);
                    }
                }
                for e in list(&team["events"]) {
                    add(crate::team::event(e));
                }
            }
        }
        if team["changed"] == true && matches!(t(&team["state"]), "finished" | "stopped") {
            let d = api.get(&format!("{path}/changes")).await?;
            add(format!("\n{}", t(&d["diff"])));
            can = Can::Take(t(&d["digest"]).into());
        }
        return Ok(News::Page(Page {
            team,
            n: 0,
            text: safe(&o),
            live: String::new(),
            can,
        }));
    };
    add(format!("{n}  {}", t(&c["title"])));
    add(format!("{}, {}\n", t(&c["role_name"]), t(&c["model"])));
    add(t(&c["why"]).into());
    let run = match c["run_id"].as_str() {
        Some(r) => api.get(&format!("/api/agent/runs/{r}")).await?,
        None => Value::Null,
    };
    let asks = &run["pending_approval"];
    if c["column"] == "needs" && c["state"] == "working" && !asks.is_null() {
        add(format!("{}. {}\n", t(&c["says"]), t(&asks["reason"])));
        add(asks["diff"]
            .as_str()
            .map_or_else(|| format!("{:#}", asks["args"]), str::to_string));
        can = Can::Answer {
            path: format!("/api/agent/runs/{}", t(&c["run_id"])),
            step: t(&asks["step_id"]).into(),
            digest: t(&asks["action_digest"]).into(),
        };
    }
    for x in list(&c["checks"]) {
        match t(&x["kind"]) {
            "point" => add(format!(
                "{}: {} {}",
                t(&x["state"]),
                t(&x["text"]),
                t(&x["place"])
            )),
            "tests" => add(format!(
                "{} {}\n{}",
                t(&x["text"]),
                if x["ok"] == true { "passes" } else { "fails" },
                if x["ok"] == true { "" } else { t(&x["output"]) }
            )),
            _ => {}
        }
    }
    for s in list(&run["steps"]) {
        let what = s["says"].as_str().unwrap_or(t(&s["tool"]));
        add(format!("· {what}"));
    }
    let live = if c["column"] == "working" {
        live_of(&team, n)
    } else {
        String::new()
    };
    if matches!(t(&c["state"]), "review" | "stuck" | "done") && !run.is_null() {
        let d = api.get(&format!("{path}/changes?card={n}")).await?;
        add(format!("\n{}", t(&d["diff"])));
        can = match t(&c["state"]) {
            "review" => Can::Accept(t(&d["digest"]).into()),
            "stuck" => Can::Retry,
            _ => Can::Nothing,
        };
    } else if c["state"] == "stuck" {
        can = Can::Retry;
    }
    Ok(News::Page(Page {
        team,
        n,
        text: safe(&o),
        live,
        can,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyModifiers};
    fn press(b: &mut Board, c: KeyCode) -> Act {
        b.key(KeyEvent::new(c, KeyModifiers::NONE))
    }
    fn screen(b: &mut Board, width: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(width, 20)).unwrap();
        t.draw(|f| b.draw(f)).unwrap();
        t.backend().to_string()
    }
    fn board() -> Board {
        let card = |n: u64, column: &str| json!({ "n": n, "title": format!("Task {n}"), "column": column, "state": "review", "says": "Look at it" });
        let mut b = Board::new("t1");
        b.show(Page {
            team: json!({ "id": "t1", "name": "Shop", "state": "running", "says": "1 task needs you.", "done": 1, "all": 3, "cards": [card(1, "done"), card(2, "needs"), card(3, "todo")] }),
            text: "What happened".into(),
            ..Default::default()
        });
        b
    }
    fn waits(b: &mut Board, can: Can) {
        let team = b.page.team.clone();
        b.show(Page {
            team,
            n: 2,
            text: "+new line".into(),
            can,
            ..Default::default()
        });
    }
    #[test]
    fn live_words_go_on_while_the_board_stays_the_same() {
        let mut b = board();
        b.hear("t1", 0, "Writes …\nfirst words".into());
        assert!(screen(&mut b, 120).contains("first words"));
        b.hear("t1", 0, "Writes …\nnext words".into());
        let s = screen(&mut b, 120);
        assert!(s.contains("What happened") && s.contains("next words") && !s.contains("first"));
        // Words of another task or another team are not for this page.
        b.hear("t1", 2, "other task".into());
        b.hear("t2", 0, "other team".into());
        assert!(!screen(&mut b, 120).contains("other"));
    }
    #[test]
    fn what_needs_the_person_is_first() {
        let mut b = board();
        assert_eq!(b.order(), [0, 2, 3, 1]);
        assert_eq!(b.needs(), 1);
        let s = screen(&mut b, 60);
        assert!(
            s.contains("Needs you (1)") && s.contains("Shop, 1 of 3 done"),
            "{s}"
        );
        assert!(
            !s.contains("What happened"),
            "one of the two in a narrow window"
        );
        let s = screen(&mut b, 120);
        assert!(
            s.contains("Needs you (1)") && s.contains("What happened"),
            "{s}"
        );
    }
    #[test]
    fn a_yes_counts_only_for_what_is_on_the_screen() {
        let mut b = board();
        screen(&mut b, 120);
        assert_eq!(press(&mut b, KeyCode::Char('y')), Act::Nothing);
        assert_eq!(press(&mut b, KeyCode::Down), Act::Look);
        assert_eq!(b.chosen, 2);
        // The task is chosen, but its question is not here yet.
        assert_eq!(press(&mut b, KeyCode::Char('y')), Act::Nothing);
        let can = Can::Answer {
            path: "/r".into(),
            step: "s".into(),
            digest: "d".into(),
        };
        waits(&mut b, can.clone());
        assert!(screen(&mut b, 120).contains("Allow this once?"));
        assert_eq!(press(&mut b, KeyCode::Char('Y')), Act::Nothing);
        assert_eq!(
            press(&mut b, KeyCode::Char('y')),
            Act::Send(
                "/r/approvals/s".into(),
                json!({ "action_digest": "d", "approved": true }),
                "Allowed."
            )
        );
        assert_eq!(press(&mut b, KeyCode::Char('y')), Act::Nothing, "only once");
        // In a narrow window, the list hides the question. It has to be opened first.
        waits(&mut b, can);
        screen(&mut b, 60);
        assert_eq!(press(&mut b, KeyCode::Char('y')), Act::Nothing);
        press(&mut b, KeyCode::Enter);
        assert!(screen(&mut b, 60).contains("+new line"));
        assert!(
            matches!(press(&mut b, KeyCode::Char('n')), Act::Send(_, v, "Refused.") if v["approved"] == false)
        );
    }
    #[test]
    fn a_change_is_accepted_as_it_was_shown_or_sent_back_with_words() {
        let mut b = board();
        b.chosen = 2;
        waits(&mut b, Can::Accept("seen".into()));
        screen(&mut b, 120);
        assert_eq!(
            press(&mut b, KeyCode::Char('n')),
            Act::Chat("/team back 2 ".into())
        );
        assert_eq!(
            press(&mut b, KeyCode::Char('y')),
            Act::Send(
                "/api/teams/t1/cards/2/accept".into(),
                json!({ "digest": "seen" }),
                "Accepted."
            )
        );
        assert_eq!(press(&mut b, KeyCode::Tab), Act::Chat(String::new()));
    }
    #[test]
    fn paused_team_with_reason_counts_as_needing_attention() {
        let mut b = board();
        let base = b.needs();
        b.page.team["state"] = json!("paused");
        b.page.team["why_code"] = json!("no_key");
        assert_eq!(b.needs(), base + 1);
    }
}
