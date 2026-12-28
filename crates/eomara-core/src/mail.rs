//! Mail from this app to its own accounts: digests of the job search and notes about the account.
//!
//! Each one is kept in the app, under All tools, Mail. With `EOMARA_SMTP_URL` it also goes to the address of the account.
//! There is no way to write to anyone else.
use crate::{
    app::{Config, S},
    auth::User,
    db::{new_id, now},
    err::{ApiError, R, gone, internal},
};
use axum::{
    Json,
    extract::{Path, State},
};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
};
use serde_json::{Value, json};
use std::time::Duration;

const KEEP: i64 = 100;
const ROW: &str = "SELECT id,sender AS \"from\",subject,created_at AS date";

type Smtp = AsyncSmtpTransport<Tokio1Executor>;
/// The mail server. A password never travels unencrypted, except to this computer.
fn smtp(cfg: &Config) -> R<Option<Smtp>> {
    let Some(address) = &cfg.smtp else {
        return Ok(None);
    };
    let no = |why: &str| {
        tracing::warn!(event = "mail_not_set_up", why, "EOMARA_SMTP_URL");
        ApiError::new(503, "The mail server is not set up correctly.")
    };
    let url = url::Url::parse(address).map_err(|_| no("not an address"))?;
    let here = matches!(
        url.host_str(),
        Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
    );
    let safe = url.scheme() == "smtps"
        || url
            .query_pairs()
            .any(|(k, v)| k == "tls" && v == "required");
    if !here && !safe {
        return Err(no("use smtps:// or add ?tls=required"));
    }
    Ok(Some(
        Smtp::from_url(address)
            .map_err(|_| no("not an address of a mail server"))?
            .timeout(Some(Duration::from_secs(15)))
            .build(),
    ))
}
pub fn leaves(cfg: &Config) -> bool {
    cfg.smtp.is_some()
}
/// Sends to the mail server only.
pub async fn send(app: &S, to: &str, subject: &str, text: &str) -> R<()> {
    let Some(server) = smtp(&app.cfg)? else {
        return Err(ApiError::new(503, "There is no mail server."));
    };
    let whom: Mailbox = to
        .parse()
        .map_err(|_| ApiError::new(400, "This address cannot receive mail."))?;
    let from: Mailbox = app
        .cfg
        .mail_from
        .parse()
        .map_err(|_| ApiError::new(503, "EOMARA_MAIL_FROM is not a mail address."))?;
    let m = Message::builder()
        .from(from)
        .to(whom)
        .subject(subject.split_whitespace().collect::<Vec<_>>().join(" "))
        .header(ContentType::TEXT_PLAIN)
        .body(text.to_string())
        .map_err(internal)?;
    server.send(m).await.map_err(|e| {
        // The error can hold the address of the person, so only its kind is logged.
        tracing::warn!(
            event = "mail_failed",
            refused = e.is_permanent(),
            timeout = e.is_timeout(),
            "mail"
        );
        ApiError::new(502, "The mail server did not take the mail.")
    })?;
    Ok(())
}
/// Keeps a mail in the app, and sends it too when there is a mail server.
pub async fn post(app: &S, user: &str, subject: &str, text: &str) -> R<()> {
    app.db.exec(
        "INSERT INTO mails(id,user_id,sender,subject,text,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        (new_id(), user, &app.cfg.mail_from, subject, text, now()),
    )?;
    app.db.exec("DELETE FROM mails WHERE user_id=?1 AND id NOT IN (SELECT id FROM mails WHERE user_id=?1 ORDER BY created_at DESC, id DESC LIMIT ?2)", (user, KEEP))?;
    if leaves(&app.cfg) {
        let to = app
            .db
            .text("SELECT email FROM users WHERE id=?1", [user])?
            .unwrap_or_default();
        send(app, &to, subject, text).await?;
    }
    Ok(())
}

pub async fn list(State(app): State<S>, u: User) -> R<Json<Value>> {
    let mails = app.db.rows(
        &format!("{ROW} FROM mails WHERE user_id=?1 ORDER BY created_at DESC, id DESC"),
        [&u.id],
    )?;
    Ok(Json(
        json!({ "available": true, "address": u.email, "leaves": leaves(&app.cfg), "mailbox": app.cfg.mailbox, "mails": mails }),
    ))
}
/// A mail to the own address, to see whether the mail server works.
pub async fn test(State(app): State<S>, u: User) -> R<Json<Value>> {
    let who = format!("test mail {}", u.id);
    app.limits.check(&who)?;
    app.limits.failed(&who); // each one counts, so that nobody can fill a mailbox
    post(
        &app,
        &u.id,
        "Test mail from Eomara AI",
        "This is a test. When you can read it, the mail of the app works.\n",
    )
    .await?;
    Ok(Json(json!({ "ok": true, "leaves": leaves(&app.cfg) })))
}
pub async fn read(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.recent(&app)?;
    let m = app
        .db
        .row(
            &format!("{ROW},text FROM mails WHERE id=?1 AND user_id=?2"),
            (id, &u.id),
        )?
        .ok_or_else(|| gone("Mail"))?;
    app.audit(&u.id, "inbox.read", None, None, None);
    Ok(Json(m))
}
pub async fn remove(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.recent(&app)?;
    if app
        .db
        .exec("DELETE FROM mails WHERE id=?1 AND user_id=?2", (id, &u.id))?
        == 0
    {
        return Err(gone("Mail"));
    }
    Ok(Json(json!({ "deleted": true })))
}
