//! What agents of a team do this second. It is in memory only: what counts is in the database, and a restart loses nothing.
use crate::{db::now, llm::Delta};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

struct Pulse {
    what: String,
    /// The last words, and how many characters there were before and with them.
    text: String,
    chars: usize,
    /// When the model gave its last word. A program that runs has a time limit of its own, so it is never quiet.
    heard: Option<(Instant, String)>,
}
#[derive(Clone, Default)]
pub struct Pulses(Arc<Mutex<HashMap<String, Pulse>>>);
/// So much of what a model writes is shown.
const TAIL: usize = 3000;
/// A model without a word for so long may be stuck.
const QUIET: Duration = Duration::from_secs(180);

/// Takes the pulse of a run away when the run ends, however it ends.
pub struct Beats(Pulses, String);
impl Drop for Beats {
    fn drop(&mut self) {
        self.0.0.lock().unwrap().remove(&self.1);
    }
}
impl Pulses {
    pub fn begin(&self, run: &str) -> Beats {
        self.put(run, "Begins".into(), false);
        Beats(self.clone(), run.into())
    }
    fn put(&self, run: &str, what: String, model: bool) {
        let p = Pulse {
            what,
            text: String::new(),
            chars: 0,
            heard: model.then(|| (Instant::now(), now())),
        };
        self.0.lock().unwrap().insert(run.into(), p);
    }
    /// The model has the task and has not said anything yet.
    pub fn reads(&self, run: &str) {
        self.put(run, "Reads the task".into(), true);
    }
    /// A tool runs.
    pub fn does(&self, run: &str, what: String) {
        self.put(run, what, false);
    }
    pub fn hears(&self, run: &str, d: &Delta) {
        let mut l = self.0.lock().unwrap();
        let Some(p) = l.get_mut(run) else { return };
        let (text, what) = match d {
            Delta::Text(t) => (*t, "Writes"),
            Delta::Think(t) => (*t, "Thinks"),
        };
        if p.what != what {
            p.what = what.into();
            p.text.clear();
            p.chars = 0;
        }
        p.chars += text.chars().count();
        p.text.push_str(text);
        if p.text.len() > TAIL * 2 {
            let mut at = p.text.len() - TAIL;
            while !p.text.is_char_boundary(at) {
                at += 1;
            }
            p.text.drain(..at);
        }
        p.heard = Some((Instant::now(), now()));
    }
    /// What a card shows. The words themselves come only for the card that is open.
    pub fn of(&self, run: &str, words: bool) -> Option<Value> {
        let l = self.0.lock().unwrap();
        let p = l.get(run)?;
        let quiet = p.heard.as_ref().filter(|h| h.0.elapsed() > QUIET);
        let mut v = json!({ "what": p.what, "chars": p.chars, "quiet": quiet.map(|h| &h.1) });
        if words {
            v["text"] = json!(p.text);
        }
        Some(v)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pulse_ends_with_its_run_and_never_cuts_a_letter() {
        let p = Pulses::default();
        let beats = p.begin("r");
        p.reads("r");
        assert_eq!(p.of("r", false).unwrap()["what"], "Reads the task");
        p.hears("r", &Delta::Think("hm"));
        for _ in 0..5000 {
            p.hears("r", &Delta::Text("ä"));
        }
        let v = p.of("r", true).unwrap();
        assert_eq!(
            (v["what"].as_str(), v["chars"].as_u64()),
            (Some("Writes"), Some(5000))
        );
        assert!(v["text"].as_str().unwrap().chars().all(|c| c == 'ä'));
        assert!(p.of("r", false).unwrap()["text"].is_null() && v["quiet"].is_null());
        drop(beats);
        assert!(p.of("r", true).is_none());
        // Nobody listens to a run that is no task of a team.
        p.hears("other", &Delta::Text("x"));
        assert!(p.of("other", true).is_none());
    }
}
