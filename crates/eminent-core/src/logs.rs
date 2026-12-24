//! The last events of the engine, for the Logs page. Never the text of a chat, a file or a key.
use serde::Serialize;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
use tracing::{
    Event, Level, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, layer::Context};

#[derive(Serialize, Clone)]
pub struct Entry {
    pub time: String,
    pub level: String,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub count: u32,
}
#[derive(Clone, Default)]
pub struct LogRing(Arc<Mutex<VecDeque<Entry>>>);

#[derive(Default)]
struct Read {
    event: Option<String>,
    detail: Option<String>,
    message: String,
}
impl Visit for Read {
    fn record_str(&mut self, f: &Field, v: &str) {
        match f.name() {
            "event" => self.event = Some(v.into()),
            "detail" => self.detail = Some(v.into()),
            "message" => self.message = v.into(),
            _ => {}
        }
    }
    fn record_debug(&mut self, f: &Field, v: &dyn std::fmt::Debug) {
        self.record_str(f, &format!("{v:?}"));
    }
}
impl LogRing {
    pub fn list(&self, admin: bool) -> Vec<Entry> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .rev()
            .map(|e| Entry {
                detail: e.detail.clone().filter(|_| admin),
                ..e.clone()
            })
            .collect()
    }
}
impl<S: Subscriber> Layer<S> for LogRing {
    fn on_event(&self, ev: &Event<'_>, _: Context<'_, S>) {
        if *ev.metadata().level() > Level::INFO || !ev.metadata().target().starts_with("eminent") {
            return;
        }
        let mut r = Read::default();
        ev.record(&mut r);
        let entry = Entry {
            time: crate::db::now(),
            level: ev.metadata().level().to_string().to_lowercase(),
            event: r.event.unwrap_or(r.message),
            detail: r
                .detail
                .map(|d| crate::guard::redact(&d).0.chars().take(500).collect()),
            count: 1,
        };
        let mut list = self.0.lock().unwrap();
        if let Some(last) = list.back_mut()
            && last.event == entry.event
            && last.detail == entry.detail
            && last.level == entry.level
        {
            last.count += 1;
            last.time = entry.time;
            return;
        }
        if list.len() == 500 {
            list.pop_front();
        }
        list.push_back(entry);
    }
}
