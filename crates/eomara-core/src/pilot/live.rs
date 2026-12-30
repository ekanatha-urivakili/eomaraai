//! The task that goes on now, and what the person does meanwhile: says more, takes the mouse, or presses Esc twice.
use super::desk::{Desk, Place};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

struct Live {
    id: String,
    /// What the person said since the task began, and no step has taken up yet.
    words: Vec<String>,
    /// Whether more words still reach the task. It closes together with the last look for words, so that none gets lost.
    open: bool,
    /// It waits because the person uses the mouse or the keyboard.
    paused: bool,
}
/// A frame around an element with a short text, which the desktop app draws on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub place: Place,
    pub text: String,
}
/// Structured live action state for the desktop always-on-top HUD, including steps without element bounds (LR-29).
#[derive(Clone, Debug, PartialEq)]
pub struct LiveAction {
    pub kind: String,
    pub text: String,
    pub app: String,
    pub seq: usize,
    pub status: String,
    pub place: Option<Place>,
}
#[derive(Default)]
pub struct Now {
    live: Mutex<Option<Live>>,
    mark: Mutex<Option<(Mark, Instant)>>,
    action: Mutex<Option<(LiveAction, Instant)>>,
    /// When something that can draw marks asked for them last.
    watched: Mutex<Option<Instant>>,
    /// The picture that belongs to the open question, as PNG. It is never written to the disk.
    picture: Mutex<Option<Vec<u8>>>,
}
impl Now {
    /// Only one task at a time.
    pub fn begin(&self, id: &str) -> bool {
        let mut l = self.live.lock().unwrap();
        if l.is_some() {
            return false;
        }
        *l = Some(Live {
            id: id.into(),
            words: vec![],
            open: true,
            paused: false,
        });
        true
    }
    pub fn id(&self) -> Option<String> {
        self.live.lock().unwrap().as_ref().map(|l| l.id.clone())
    }
    pub fn paused(&self, id: &str) -> bool {
        let l = self.live.lock().unwrap();
        l.as_ref().is_some_and(|l| l.id == id && l.paused)
    }
    pub fn pause(&self, on: bool) {
        if let Some(l) = self.live.lock().unwrap().as_mut() {
            l.paused = on;
        }
    }
    /// More words for the task. False when it does not listen any more.
    pub fn say(&self, id: &str, text: &str) -> bool {
        match self.live.lock().unwrap().as_mut() {
            Some(l) if l.id == id && l.open && l.words.len() < 20 => {
                l.words.push(text.into());
                true
            }
            _ => false,
        }
    }
    pub fn waiting(&self) -> bool {
        let l = self.live.lock().unwrap();
        l.as_ref().is_some_and(|l| !l.words.is_empty())
    }
    pub fn take(&self) -> Vec<String> {
        let mut l = self.live.lock().unwrap();
        l.as_mut()
            .map(|l| std::mem::take(&mut l.words))
            .unwrap_or_default()
    }
    /// The last look for words. Without any, the task ends and hears nothing more.
    pub fn finish(&self) -> Vec<String> {
        let mut l = self.live.lock().unwrap();
        let Some(l) = l.as_mut() else { return vec![] };
        l.open = !l.words.is_empty();
        std::mem::take(&mut l.words)
    }
    pub fn end(&self, id: &str) {
        let mut l = self.live.lock().unwrap();
        if l.as_ref().is_some_and(|l| l.id == id) {
            *l = None;
            *self.picture.lock().unwrap() = None;
            *self.action.lock().unwrap() = None;
            // “Show me where” stays for its few seconds. The frame of a question that nobody can answer any more goes.
            let mut mark = self.mark.lock().unwrap();
            if mark
                .as_ref()
                .is_some_and(|(_, until)| *until > Instant::now() + Duration::from_secs(10))
            {
                *mark = None;
            }
        }
    }

    pub fn mark(&self, m: Mark, stays: Duration) {
        *self.mark.lock().unwrap() = Some((m, Instant::now() + stays));
    }
    pub fn unmark(&self) {
        *self.mark.lock().unwrap() = None;
    }
    pub fn set_action(&self, a: LiveAction, stays: Duration) {
        *self.action.lock().unwrap() = Some((a, Instant::now() + stays));
    }
    /// Says whether there was one that can still be on the screen.
    pub fn clear_action(&self) -> bool {
        self.action.lock().unwrap().take().is_some() && self.is_watched()
    }
    pub fn current_action(&self) -> Value {
        *self.watched.lock().unwrap() = Some(Instant::now());
        match &*self.action.lock().unwrap() {
            Some((a, until)) if *until > Instant::now() => {
                let place = a
                    .place
                    .map(|p| json!({ "x": p.x, "y": p.y, "w": p.w, "h": p.h }));
                json!({
                    "kind": a.kind,
                    "text": a.text,
                    "app": a.app,
                    "seq": a.seq,
                    "status": a.status,
                    "place": place,
                })
            }
            _ => Value::Null,
        }
    }
    /// The mark for something that draws it, and a note that somebody does.
    pub fn marked(&self) -> Value {
        *self.watched.lock().unwrap() = Some(Instant::now());
        match &*self.mark.lock().unwrap() {
            Some((m, until)) if *until > Instant::now() => {
                let p = m.place;
                json!({ "x": p.x, "y": p.y, "w": p.w, "h": p.h, "text": m.text })
            }
            _ => Value::Null,
        }
    }
    pub fn is_watched(&self) -> bool {
        let w = self.watched.lock().unwrap();
        w.is_some_and(|w| w.elapsed() < Duration::from_secs(3))
    }

    pub fn put_picture(&self, png: Option<Vec<u8>>) {
        *self.picture.lock().unwrap() = png;
    }
    pub fn picture(&self) -> Option<Vec<u8>> {
        self.picture.lock().unwrap().clone()
    }
}

/// Counts presses of Esc from looks at whether it is down.
#[derive(Default)]
struct Esc {
    down: bool,
    last: Option<Instant>,
}
impl Esc {
    fn twice(&mut self, down: bool, now: Instant) -> bool {
        let pressed = down && !self.down;
        self.down = down;
        if !pressed {
            return false;
        }
        let again = self
            .last
            .is_some_and(|l| now.duration_since(l) < Duration::from_millis(600));
        self.last = Some(now);
        again
    }
}
/// Ends when the person pressed Esc twice. On systems that do not tell, it never does.
pub async fn esc_twice(desk: Arc<dyn Desk>) {
    let mut e = Esc::default();
    loop {
        if e.twice(desk.esc(), Instant::now()) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

/// Where something is in its window, in words.
pub fn whereabouts(window: Option<Place>, p: Option<Place>) -> &'static str {
    let (Some(w), Some(p)) = (window, p) else {
        return "";
    };
    let (x, y) = p.middle();
    if !w.holds(x, y) {
        return "outside of what can be seen now. Scroll to it";
    }
    let part = |at: i32, from: i32, size: i32| (at - from) * 3 / size.max(1);
    match (part(y, w.y, w.h), part(x, w.x, w.w)) {
        (0, 0) => "at the top left",
        (0, 1) => "at the top",
        (0, _) => "at the top right",
        (1, 0) => "on the left",
        (1, 1) => "in the middle",
        (1, _) => "on the right",
        (_, 0) => "at the bottom left",
        (_, 1) => "at the bottom",
        _ => "at the bottom right",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_reach_a_task_until_its_last_look() {
        let n = Now::default();
        assert!(!n.say("a", "too early"));
        assert!(n.begin("a") && !n.begin("b"), "one at a time");
        assert!(n.say("a", "in blue") && !n.say("b", "for another"));
        assert!(n.waiting());
        assert_eq!(n.finish(), ["in blue"]);
        assert!(n.say("a", "and bigger"), "it goes on, so it still listens");
        assert_eq!(n.take(), ["and bigger"]);
        assert!(n.finish().is_empty());
        assert!(!n.say("a", "too late"), "nothing is taken and then lost");
        n.end("a");
        assert!(n.id().is_none());
    }
    #[test]
    fn esc_counts_when_it_is_pressed_twice_quickly() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut e = Esc::default();
        assert!(!e.twice(true, at(0)) && !e.twice(true, at(100)), "held");
        assert!(!e.twice(false, at(150)) && e.twice(true, at(300)));
        let mut slow = Esc::default();
        assert!(!slow.twice(true, at(0)) && !slow.twice(false, at(50)));
        assert!(!slow.twice(true, at(900)));
    }
    #[test]
    fn a_place_has_words() {
        let w = Place {
            x: 100,
            y: 100,
            w: 900,
            h: 600,
        };
        let at = |x, y| {
            let p = Place { x, y, w: 10, h: 10 };
            whereabouts(Some(w), Some(p))
        };
        assert_eq!(at(110, 110), "at the top left");
        assert_eq!(at(950, 110), "at the top right");
        assert_eq!(at(500, 400), "in the middle");
        assert!(at(5, 5).starts_with("outside"));
        assert_eq!(whereabouts(None, None), "");
    }
    #[test]
    fn live_action_tracks_and_clears_with_task_end() {
        let n = Now::default();
        assert!(n.begin("task-1"));
        assert_eq!(n.current_action(), Value::Null);
        n.set_action(
            LiveAction {
                kind: "key".into(),
                text: "Press cmd+t in Google Chrome".into(),
                app: "Google Chrome".into(),
                seq: 2,
                status: "running".into(),
                place: None,
            },
            Duration::from_secs(5),
        );
        let a = n.current_action();
        assert_eq!(a["kind"], "key");
        assert_eq!(a["app"], "Google Chrome");
        assert_eq!(a["seq"], 2);
        assert_eq!(a["status"], "running");
        assert!(a["place"].is_null());
        n.end("task-1");
        assert_eq!(n.current_action(), Value::Null);
    }
    #[test]
    fn show_me_where_outlives_the_task_and_the_frame_of_a_question_does_not() {
        let m = Mark {
            place: Place {
                x: 1,
                y: 1,
                w: 9,
                h: 9,
            },
            text: "Save".into(),
        };
        let n = Now::default();
        assert!(n.begin("a"));
        n.mark(m.clone(), Duration::from_secs(6));
        n.end("a");
        assert!(!n.marked().is_null(), "the person still looks at it");
        assert!(n.begin("b"));
        n.mark(m, Duration::from_secs(1800));
        n.end("b");
        assert!(
            n.marked().is_null(),
            "nobody waits for this answer any more"
        );
    }
}
