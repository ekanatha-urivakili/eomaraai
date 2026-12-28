//! An answer from locked documents stays on this computer, also when the chat goes on without the collection.
use super::*;

const CLOUD: &str = "anthropic/claude-test";
const REFUNDS: &str = "When are refunds for cancelled flights paid?";

impl T {
    /// A chat that answered from a locked collection and does not use it any more, with the collection.
    async fn answered(&self) -> (String, String) {
        let k = self.collection(json!({})).await;
        let c = self.asks_in(&k).await;
        self.replies([json!({ "content": "Refunds are paid within 14 days [1]." })]);
        self.say(&c, REFUNDS, json!({})).await;
        let none = json!({ "knowledge_id": "" });
        self.ok("PATCH", &format!("/api/conversations/{c}"), none)
            .await;
        (c, k)
    }
    async fn locked(&self, path: &str, b: Value) -> String {
        let before = self.asked();
        let (code, v) = self.call("POST", path, b).await;
        assert_eq!((code, &v["code"]), (403, &json!("cloud_locked")), "{v}");
        assert_eq!(self.asked(), before, "nothing goes to a model");
        v.to_string()
    }
}

#[tokio::test]
async fn a_chat_keeps_answers_from_a_locked_collection_from_a_cloud_model() {
    let t = T::new().await;
    t.with_key().await;
    let (c, k) = t.answered().await;
    let path = format!("/api/branches/{c}/generations");
    let ask = json!({ "content": "Sure?", "model": CLOUD });
    let why = t.locked(&path, ask.clone()).await;
    assert!(
        why.contains("An earlier answer") && why.contains("Travel"),
        "{why}"
    );
    let list = t.thread(&c).await["messages"].clone();
    assert_eq!(
        list.as_array().unwrap().len(),
        2,
        "a refused question is not kept"
    );

    // A copy of the chat has the same lock.
    let copy = t
        .ok("POST", &format!("/api/branches/{c}/fork"), json!({}))
        .await["conversation"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    t.locked(&format!("/api/branches/{copy}/generations"), ask.clone())
        .await;

    // The first question alone has nothing of the documents, whether it is asked again or written anew.
    let first = list[0]["id"].as_str().unwrap().to_string();
    let cloud = json!({ "model": CLOUD });
    let g = t
        .ok(
            "POST",
            &format!("/api/messages/{first}/regenerate"),
            cloud.clone(),
        )
        .await;
    t.events(g["events_url"].as_str().unwrap()).await;
    let new = json!({ "model": CLOUD, "replace_message_id": first });
    t.say(&c, "Hello", new).await;
    t.say(&c, "And again", cloud.clone()).await;

    // A local model goes on, and a later answer without sources can repeat the first.
    t.say(&copy, "Sure?", json!({})).await;
    let last = t.last_answer(&copy).await;
    t.locked(&format!("/api/messages/{last}/regenerate"), cloud.clone())
        .await;

    // The lock is read now.
    let open = json!({ "cloud_allowed": true });
    t.ok("PATCH", &format!("/api/knowledge/{k}"), open).await;
    t.say(&copy, "Sure?", cloud).await;
    t.ok("DELETE", &format!("/api/knowledge/{k}"), Value::Null)
        .await;
    t.locked(&format!("/api/branches/{copy}/generations"), ask)
        .await;
}
#[tokio::test]
async fn a_chat_that_is_not_stored_keeps_the_lock_too() {
    let t = T::new().await;
    t.with_key().await;
    let k = t.collection(json!({})).await;
    let d = repo();
    let f = t.folder(&d).await; // a cloud model may not read it
    t.replies([json!({ "content": "It has one file." })]);
    let task = json!({ "agent": "explorer", "goal": "Look", "folder": f });
    let (run, _) = t.task(task, "done").await;
    let run = run.rsplit('/').next().unwrap();
    let chat = |more: Value, model: &str| {
        let mut answer = json!({ "role": "assistant", "content": "Within 14 days." });
        for (k, v) in more.as_object().unwrap() {
            answer[k] = v.clone();
        }
        let ask = |t: &str| json!({ "role": "user", "content": t });
        json!({ "model": model, "messages": [ask("When?"), answer, ask("Sure?")] })
    };
    for from in [
        json!({ "sources": { "id": k } }),
        json!({ "sources": { "folders": [f] } }),
        json!({ "sources": { "id": "removed" } }),
        json!({ "run": run }),
        json!({ "run": "unknown" }),
    ] {
        t.locked("/api/chat/generations", chat(from.clone(), CLOUD))
            .await;
        // To the end, so that its call to the model is not counted with the next one.
        let g = t
            .ok("POST", "/api/chat/generations", chat(from, "test:1b"))
            .await;
        t.events(g["events_url"].as_str().unwrap()).await;
    }
    t.ok("POST", "/api/chat/generations", chat(json!({}), CLOUD))
        .await;
}
#[tokio::test]
async fn a_cloud_model_is_not_reminded_of_an_answer_from_a_locked_collection() {
    let t = T::new().await;
    t.with_key().await;
    let (_, k) = t.answered().await;
    let on = json!({ "memory": { "cloud": true } });
    t.ok("PUT", "/api/settings", on).await;
    let c = t.chat().await;
    let ask = "Refunds for cancelled flights: when are they paid, as we said before?";
    let last = || t.f.asked.lock().unwrap().last().unwrap().to_string();
    t.say(&c, ask, json!({ "model": CLOUD })).await;
    assert!(!last().contains("within 14 days"), "{}", last());
    // A local model is reminded, and a cloud model as soon as the collection allows it.
    let c = t.chat().await;
    t.say(&c, ask, json!({})).await;
    assert!(
        t.f.asked
            .lock()
            .unwrap()
            .iter()
            .any(|a| a["messages"].to_string().contains("as we said before")
                && a.to_string().contains("Parts of earlier chats"))
    );
    let open = json!({ "cloud_allowed": true });
    t.ok("PATCH", &format!("/api/knowledge/{k}"), open).await;
    let c = t.chat().await;
    t.say(&c, ask, json!({ "model": CLOUD })).await;
    assert!(last().contains("within 14 days"), "{}", last());
}

#[tokio::test]
async fn deleting_the_first_answer_keeps_the_lock_on_its_descendants() {
    deletion_keeps_origins(false).await;
}

#[tokio::test]
async fn deleting_the_first_answer_keeps_the_lock_on_legacy_descendants() {
    deletion_keeps_origins(true).await;
}

async fn deletion_keeps_origins(legacy: bool) {
    let t = T::new().await;
    t.with_key().await;
    let (c, _) = t.answered().await;
    let original = t.last_answer(&c).await;
    t.replies([json!({ "content": "Yes, within 14 days." })]);
    t.say(&c, "Can you confirm the deadline?", json!({})).await;
    let derived = t.last_answer(&c).await;
    if legacy {
        t.app
            .db
            .exec("UPDATE messages SET sources=NULL WHERE id=?1", [&derived])
            .unwrap();
    }
    t.ok("DELETE", &format!("/api/messages/{original}"), Value::Null)
        .await;
    assert_eq!(t.last_answer(&c).await, derived);
    t.locked(
        &format!("/api/branches/{c}/generations"),
        json!({ "model": CLOUD, "content": "Why?" }),
    )
    .await;
}

#[tokio::test]
async fn an_answer_derived_from_recall_keeps_the_lock_when_the_original_chat_is_deleted() {
    let t = T::new().await;
    t.with_key().await;
    let (original, _) = t.answered().await;
    let derived = t.chat().await;
    t.replies([json!({ "content": "Refunds are paid within 14 days." })]);
    t.say(
        &derived,
        "Refunds for cancelled flights: when are they paid, as we said before?",
        json!({}),
    )
    .await;
    assert!(
        t.f.asked
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .to_string()
            .contains("Parts of earlier chats")
    );
    t.ok(
        "DELETE",
        &format!("/api/conversations/{original}"),
        Value::Null,
    )
    .await;
    t.locked(
        &format!("/api/branches/{derived}/generations"),
        json!({ "model": CLOUD, "content": "Why?" }),
    )
    .await;
    let from = t.last_answer(&derived).await;
    t.locked(
        "/api/agent/runs",
        json!({ "agent": "explorer", "goal": "Explain the result", "model": CLOUD, "from": { "kind": "message", "id": from } }),
    )
    .await;
}

#[tokio::test]
async fn a_temporary_answer_keeps_origins_when_earlier_messages_no_longer_fit() {
    let t = T::new().await;
    t.with_key().await;
    let k = t.collection(json!({})).await;
    t.replies([json!({ "content": "Refunds are paid within 14 days." })]);
    let g = t
        .ok(
            "POST",
            "/api/chat/generations",
            json!({ "model": "test:1b", "messages": [
            { "role": "user", "content": REFUNDS },
            { "role": "assistant", "content": "Within 14 days.", "sources": { "id": k } },
            { "role": "user", "content": "Can you repeat that?" }
        ] }),
        )
        .await;
    t.events(g["events_url"].as_str().unwrap()).await;
    let id = g["id"].as_str().unwrap();
    let reply = t
        .ok(
            "GET",
            &format!("/api/generations/{id}/snapshot"),
            Value::Null,
        )
        .await;
    assert_eq!(reply["sources"]["origin"]["collections"], json!([k]));
    t.locked(
        "/api/chat/generations",
        json!({ "model": CLOUD, "messages": [
            { "role": "assistant", "content": reply["content"], "sources": reply["sources"] },
            { "role": "user", "content": "Why?" }
        ] }),
    )
    .await;
}
