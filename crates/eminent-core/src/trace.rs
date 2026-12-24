//! Traces for an OpenTelemetry collector: how long models, agents and tools took. Off unless `EMINENT_OTLP_URL` is set.
//!
//! A span has names, times and token counts. It never has prompts, answers, arguments, paths or error texts.
use rand::random;
use serde_json::{Value, json};
use std::{
    future::Future,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{mpsc, oneshot};

tokio::task_local! { static PARENT: (String, String); }

enum Item {
    Span(Value),
    Flush(oneshot::Sender<()>),
}
/// Hands spans to the task that sends them. Without an address it does nothing.
#[derive(Clone, Default)]
pub struct Tracer(Option<mpsc::Sender<Item>>);
impl Tracer {
    /// Must be called inside the runtime when there is an address.
    pub fn new(url: Option<&str>) -> Self {
        let Some(url) = url else {
            return Self(None);
        };
        if crate::llm::check_base(url).is_err() {
            tracing::warn!(
                event = "trace_address_refused",
                "EMINENT_OTLP_URL must be https, or an address on this computer. No traces are sent."
            );
            return Self(None);
        }
        let (to, from) = mpsc::channel(2000);
        tokio::spawn(send(
            format!("{}/v1/traces", url.trim_end_matches('/')),
            from,
        ));
        Self(Some(to))
    }
    pub fn begin(&self, name: impl Into<String>, about: &[(&str, &str)]) -> Span {
        Span(self.0.as_ref().map(|to| {
            let (trace, parent) = PARENT
                .try_with(Clone::clone)
                .map(|(t, p)| (t, Some(p)))
                .unwrap_or_else(|_| (hex::encode(random::<[u8; 16]>()), None));
            Open {
                to: to.clone(),
                trace,
                id: hex::encode(random::<[u8; 8]>()),
                parent,
                name: name.into(),
                start: nanos(),
                about: about
                    .iter()
                    .map(|(k, v)| json!({ "key": k, "value": { "stringValue": v } }))
                    .collect(),
                status: 0,
            }
        }))
    }
    /// Sends what is left, before the engine ends.
    pub async fn flush(&self) {
        if let Some(to) = &self.0 {
            let (done, wait) = oneshot::channel();
            if to.try_send(Item::Flush(done)).is_ok() {
                let _ = tokio::time::timeout(Duration::from_secs(2), wait).await;
            }
        }
    }
}
struct Open {
    to: mpsc::Sender<Item>,
    trace: String,
    id: String,
    parent: Option<String>,
    name: String,
    start: String,
    about: Vec<Value>,
    status: u8,
}
/// One piece of work. It ends when it is dropped, so work that was stopped is counted too.
pub struct Span(Option<Open>);
impl Span {
    pub fn count(&mut self, key: &str, n: i64) {
        if let Some(o) = &mut self.0 {
            o.about
                .push(json!({ "key": key, "value": { "intValue": n.to_string() } }));
        }
    }
    pub fn end(mut self, ok: bool) {
        if let Some(o) = &mut self.0 {
            o.status = if ok { 1 } else { 2 };
        }
    }
    /// Work that starts in here belongs to this span.
    pub async fn inside<F: Future>(&self, work: F) -> F::Output {
        match &self.0 {
            Some(o) => PARENT.scope((o.trace.clone(), o.id.clone()), work).await,
            None => work.await,
        }
    }
}
impl Drop for Span {
    fn drop(&mut self) {
        let Some(o) = self.0.take() else { return };
        let mut v = json!({ "traceId": o.trace, "spanId": o.id, "name": o.name, "kind": 1, "startTimeUnixNano": o.start,
            "endTimeUnixNano": nanos(), "attributes": o.about, "status": { "code": o.status } });
        if let Some(p) = o.parent {
            v["parentSpanId"] = json!(p);
        }
        let _ = o.to.try_send(Item::Span(v)); // a slow collector must not slow the app
    }
}
fn nanos() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string()
}
async fn send(url: String, mut from: mpsc::Receiver<Item>) {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap_or_default();
    let (mut told, mut open) = (false, true);
    while open {
        let (mut spans, mut waits) = (vec![], vec![]);
        let until = tokio::time::sleep(Duration::from_secs(2));
        tokio::pin!(until);
        while waits.is_empty() && spans.len() < 200 {
            tokio::select! {
                i = from.recv() => match i {
                    Some(Item::Span(v)) => spans.push(v),
                    Some(Item::Flush(w)) => waits.push(w),
                    None => { open = false; break; }
                },
                () = &mut until => break,
            }
        }
        if !spans.is_empty() {
            let body = json!({ "resourceSpans": [{
                "resource": { "attributes": [
                    { "key": "service.name", "value": { "stringValue": "eminentai-local" } },
                    { "key": "service.version", "value": { "stringValue": env!("CARGO_PKG_VERSION") } }] },
                "scopeSpans": [{ "scope": { "name": "eminent-core" }, "spans": spans }] }] });
            let r = http.post(&url).json(&body).send().await;
            let ok = r.is_ok_and(|r| r.status().is_success());
            if !ok && !told {
                tracing::warn!(
                    event = "traces_not_sent",
                    "the collector did not take the traces"
                );
            }
            told = !ok;
        }
        for w in waits {
            let _ = w.send(());
        }
    }
}
