//! Accounts on this machine: Argon2id passwords, sessions in a strict cookie, and authenticator codes as a second step.
use crate::{
    app::S,
    db::{Db, after, new_id, now},
    err::{ApiError, R, bad, gone},
    host::Here,
    http::Body,
    keys::{random, same, sha, token},
};
use argon2::{Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version};
use axum::{
    Json,
    extract::{ConnectInfo, FromRequestParts, Path, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{AppendHeaders, IntoResponse, Response},
};
use hmac::{Hmac, KeyInit, Mac};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

const COOKIE: &str = "eomara_session";
/// From the time when this app was called EminentAI. It is read, so that nobody has to sign in again, and never written.
const OLD_COOKIE: &str = "eminent_session";
const DAYS: i64 = 30;

fn argon() -> Argon2<'static> {
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(19456, 2, 1, None).expect("params"),
    )
}
pub fn hash_password(p: &str) -> R<String> {
    Ok(argon()
        .hash_password(p.as_bytes())
        .map_err(crate::err::internal)?
        .to_string())
}
fn verify(p: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| argon().verify_password(p.as_bytes(), &h).is_ok())
}
/// Checked when the address is unknown, so that the time of the answer does not tell which addresses exist.
static DECOY: LazyLock<String> = LazyLock::new(|| hash_password("decoy").unwrap_or_default());

const ACTIVE_USER_KEY: &str = "active_local_user_id";
const USER_COLS: &str = "id,email,is_admin AS \"is_admin!b\",auth_mode,email_set AS \"email_set!b\",password_hash<>'' AS \"has_password!b\",created_at";
const USER_JOIN_COLS: &str = "u.id,u.email,u.is_admin AS \"is_admin!b\",u.auth_mode,u.email_set AS \"email_set!b\",u.password_hash<>'' AS \"has_password!b\",u.created_at";
/// For how long a sign-in counts as recent, in seconds.
const RECENT: i64 = 600;

/// Someone at this computer has to own it. Another account never becomes the owner by itself, because anyone who
/// reaches the app can have made it.
pub fn ensure_local_profile(db: &Db) -> R<()> {
    if db.int("SELECT COUNT(*) FROM users WHERE is_admin=1", [])? > 0 {
        return Ok(());
    }
    let id = new_id();
    let ts = now();
    db.tx(|t| {
        t.execute(
            "INSERT INTO users(id,email,password_hash,is_admin,auth_mode,email_set,created_at) VALUES(?1,'local@localhost','',1,'local_anon',0,?2)",
            (&id, &ts),
        )?;
        t.execute(
            "INSERT OR REPLACE INTO machine_state(key,value,updated_at) VALUES(?1,?2,?3)",
            (ACTIVE_USER_KEY, &id, &ts),
        )?;
        Ok(())
    })?;
    Ok(())
}

fn set_active_local_user(db: &Db, id: &str) -> R<()> {
    db.exec(
        "INSERT OR REPLACE INTO machine_state(key,value,updated_at) VALUES(?1,?2,?3)",
        (ACTIVE_USER_KEY, id, now()),
    )?;
    Ok(())
}

fn active_local_user(db: &Db) -> R<Option<Value>> {
    if let Some(id) = db.text(
        "SELECT value FROM machine_state WHERE key=?1",
        [ACTIVE_USER_KEY],
    )? && let Some(u) = db.row(&format!("SELECT {USER_COLS} FROM users WHERE id=?1"), [&id])?
    {
        return Ok(Some(u));
    }
    db.row(
        &format!("SELECT {USER_COLS} FROM users WHERE is_admin=1 ORDER BY created_at LIMIT 1"),
        [],
    )
}

pub fn valid_email(raw: &str) -> R<String> {
    let email = raw.trim().to_lowercase();
    if email.len() > 254
        || !email.split_once('@').is_some_and(|(a, d)| {
            !a.is_empty() && d.len() > 2 && d.contains('.') && !email.contains(char::is_whitespace)
        })
    {
        return Err(bad("Enter a valid email address."));
    }
    Ok(email)
}

pub struct User {
    pub id: String,
    pub email: String,
    pub is_admin: bool,
    pub auth_mode: String,
    pub email_set: bool,
    pub created_at: String,
    /// A locked account can be without one, and is then opened with a passkey.
    password: bool,
    session: Option<String>,
    /// The request came from another device, or through the network or a tunnel.
    far: bool,
    /// The name in the address of the app. Empty for an address with numbers. A passkey belongs to it.
    host: String,
}
impl User {
    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "email": self.email,
            "is_admin": self.is_admin,
            "auth_mode": self.auth_mode,
            "email_set": self.email_set,
            "has_password": self.password,
            "locked": self.locked(),
            "created_at": self.created_at,
        })
    }
    pub fn locked(&self) -> bool {
        self.auth_mode == "protected"
    }
    pub fn has_password(&self) -> bool {
        self.password
    }
    /// What the page knows about the person. The owner at another address also learns where the rest of the app works.
    /// This is only a hint for the page. `host::Here` decides.
    fn seen_from(&self, app: &S, h: &HeaderMap) -> Value {
        let mut v = self.json();
        if self.is_admin && !crate::server::from_here(h) {
            v["local_url"] = json!(app.cfg.local_url());
        }
        v
    }
}
fn cookie(h: &HeaderMap) -> Option<String> {
    named(h, COOKIE).or_else(|| named(h, OLD_COOKIE))
}
fn named(h: &HeaderMap, name: &str) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|p| {
            p.trim()
                .strip_prefix(name)?
                .strip_prefix('=')
                .map(str::to_string)
        })
}
/// Whether a request came from elsewhere: through the listener for the network, or with another address than localhost.
pub fn is_far(ext: &axum::http::Extensions, h: &HeaderMap) -> bool {
    ext.get::<ConnectInfo<crate::lan::Peer>>().is_some() || !crate::server::from_here(h)
}
impl FromRequestParts<S> for User {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &S) -> R<Self> {
        let far = is_far(&parts.extensions, &parts.headers);
        let mut u = Self::who(parts, app, far)?;
        // The page says for whom it was drawn. The open profile can change in another window, and what is written here
        // must not end up in that one.
        if parts
            .headers
            .get("x-eomara-user")
            .is_some_and(|v| v.as_bytes() != u.id.as_bytes())
        {
            return Err(ApiError::new(401, "Another profile is open now.").code("other_profile"));
        }
        u.far = far;
        u.host = crate::passkeys::usable(&parts.headers).unwrap_or_default();
        Ok(u)
    }
}
impl User {
    fn who(parts: &Parts, app: &S, far: bool) -> R<Self> {
        let out = || ApiError::new(401, "Sign in first.");
        // The command line proves with a file that only the owner of this machine can read that it may act for a local profile.
        if let Some(t) = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
        {
            if !same(t, &app.cli_token) {
                return Err(out());
            }
            if let Some(email) = parts
                .headers
                .get("x-eomara-email")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
            {
                let u = app
                    .db
                    .row(
                        &format!("SELECT {USER_COLS} FROM users WHERE email=?1"),
                        [&email],
                    )?
                    .ok_or_else(|| bad(format!("No local profile found for {email}.")))?;
                return Ok(Self::of(&u, None));
            }
            let u =
                active_local_user(&app.db)?.ok_or_else(|| bad("No local profile exists yet."))?;
            return Ok(Self::of(&u, None));
        }
        if let Some(raw_cookie) = cookie(&parts.headers) {
            let hash = sha(raw_cookie);
            if let Some(u) = app.db.row(
                &format!("SELECT {USER_JOIN_COLS} FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?1 AND s.expires_at>?2"),
                (&hash, now()),
            )? {
                // Not at every request, so that reading a page does not write each time.
                app.db.exec(
                    "UPDATE sessions SET seen_at=?2 WHERE token_hash=?1 AND (seen_at IS NULL OR seen_at<?3)",
                    (&hash, now(), after(-300)),
                )?;
                return Ok(Self::of(&u, Some(hash)));
            }
        }
        // Without a password only for requests of this computer. Like a strict cookie, it does not go along with what
        // another website starts, and not with what another program on localhost starts either.
        let own = parts
            .headers
            .get("sec-fetch-site")
            .is_none_or(|v| v == "same-origin" || v == "none");
        if !far
            && own
            && let Some(u) = active_local_user(&app.db)?
            && u["auth_mode"] != "protected"
        {
            return Ok(Self::of(&u, None));
        }
        Err(out())
    }
    fn of(u: &Value, session: Option<String>) -> Self {
        Self {
            id: crate::llm::s(&u["id"]),
            email: crate::llm::s(&u["email"]),
            is_admin: u["is_admin"] == true,
            auth_mode: u["auth_mode"].as_str().unwrap_or("protected").to_string(),
            email_set: u["email_set"] != false,
            created_at: crate::llm::s(&u["created_at"]),
            password: u["has_password"] == true,
            session,
            far: false,
            host: String::new(),
        }
    }
    /// Passes only on the computer of the engine. A phone and a tunnel never pass.
    pub fn here(&self, app: &S) -> R<()> {
        if !self.far {
            return Ok(());
        }
        let no = "This works only on the computer where Eomara AI runs.";
        if !self.is_admin {
            return Err(ApiError::new(403, no).code("only_here"));
        }
        let at = app.cfg.local_url();
        Err(ApiError::new(403, format!("{no} Open {at}/app/ there."))
            .code("only_here")
            .extra(json!({ "local_url": at })))
    }
    /// Sensitive changes need the password or a passkey within the last ten minutes. A profile without a lock has nothing
    /// to ask for, so they work only at this computer: whoever holds a paired phone is not yet its owner.
    pub fn recent(&self, app: &S) -> R<()> {
        if !self.locked() {
            return self.here(app);
        }
        let Some(h) = &self.session else {
            return Ok(());
        };
        if app.db.int(
            "SELECT COUNT(*) FROM sessions WHERE token_hash=?1 AND reauth_until>?2",
            (h, now()),
        )? == 1
        {
            return Ok(());
        }
        let passkey = !crate::passkeys::ids_for_reauth(app, &self.id, &self.host)?.is_empty();
        if !self.password && !passkey {
            // Nothing that this address could ask for.
            self.here(app)?;
            return Err(ApiError::new(
                403,
                "Open the app at the address where you made your passkey, and do this there.",
            )
            .code("only_here"));
        }
        Err(ApiError::new(403, "Confirm that it is you to continue.")
            .code("reauth")
            .extra(json!({ "password": self.password, "passkey": passkey })))
    }
    /// Whether this device may get a passkey. Returns `true` when allowed only via the one-time pairing bootstrap
    /// window (a phone without a password right after pairing), and `false` when authorized via `recent()`.
    pub fn may_add_passkey(&self, app: &S) -> R<bool> {
        let denied = match self.recent(app) {
            Ok(()) => return Ok(false),
            Err(err) => err,
        };
        if self.far
            && !self.password
            && let Some(h) = &self.session
            && app.db.int(
                "SELECT COUNT(*) FROM sessions WHERE token_hash=?1 AND user_id=?2 AND created_at>?3 AND paired_passkey_used=0",
                (h, &self.id, after(-RECENT)),
            )? == 1
        {
            return Ok(true);
        }
        Err(denied)
    }
    pub(crate) fn consume_passkey_bootstrap(&self, tx: &rusqlite::Transaction) -> R<()> {
        let used = tx.execute(
            "UPDATE sessions SET paired_passkey_used=1 WHERE token_hash=?1 AND user_id=?2 AND created_at>?3 AND paired_passkey_used=0",
            (self.session.as_deref(), &self.id, after(-RECENT)),
        )?;
        if used != 1 {
            return Err(
                ApiError::new(403, "Pair this device again to add a passkey.").code("only_here"),
            );
        }
        Ok(())
    }
    pub fn proved(&self, app: &S) -> R<()> {
        app.db.exec(
            "UPDATE sessions SET reauth_until=?2 WHERE token_hash=?1",
            (self.session.clone().unwrap_or_default(), after(RECENT)),
        )?;
        Ok(())
    }
    pub fn admin(&self) -> R<()> {
        if self.is_admin {
            Ok(())
        } else {
            Err(ApiError::new(
                403,
                "Only the owner of this installation can do that.",
            ))
        }
    }
}

// ---- limits and second steps, in memory ----
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// The password was right, and a code or a passkey has to follow.
    Code,
    /// A sign-in with a passkey alone.
    Passkey,
    NewPasskey,
    /// A new account that is opened with a passkey. The person is not known yet, only the address for it.
    NewAccount,
    /// Someone who is signed in shows the passkey again.
    Again,
}
#[derive(Clone)]
pub struct Ticket {
    pub user: Option<String>,
    pub email: String,
    pub challenge: Vec<u8>,
    kind: Kind,
    until: Instant,
}
#[derive(Default)]
pub struct Limits {
    fails: Mutex<HashMap<String, (u32, Instant)>>,
    tickets: Mutex<HashMap<String, Ticket>>,
    pending_totp: Mutex<HashMap<String, String>>,
}
impl Limits {
    /// Remembers a step that is under way, and returns its secret name and a challenge for a passkey.
    pub fn ticket(&self, user: Option<String>, kind: Kind) -> (String, Vec<u8>) {
        self.ticket_for(user, String::new(), kind)
    }
    pub fn ticket_for(&self, user: Option<String>, email: String, kind: Kind) -> (String, Vec<u8>) {
        let (t, challenge) = (token(), random::<32>().to_vec());
        let mut list = self.tickets.lock().unwrap();
        list.retain(|_, x| x.until > Instant::now());
        // Anyone can start a sign-in, so cap open tickets by evicting only the oldest entry.
        if list.len() >= 1000
            && let Some(oldest) = list
                .iter()
                .min_by_key(|(_, x)| x.until)
                .map(|(k, _)| k.clone())
        {
            list.remove(&oldest);
        }
        list.insert(
            sha(&t),
            Ticket {
                user,
                email,
                challenge: challenge.clone(),
                kind,
                until: Instant::now() + Duration::from_secs(300),
            },
        );
        (t, challenge)
    }
    pub fn look(&self, name: &str, kinds: &[Kind]) -> R<Ticket> {
        self.tickets
            .lock()
            .unwrap()
            .get(&sha(name))
            .filter(|t| t.until > Instant::now() && kinds.contains(&t.kind))
            .cloned()
            .ok_or_else(late)
    }
    pub fn take(&self, name: &str) -> R<()> {
        self.tickets
            .lock()
            .unwrap()
            .remove(&sha(name))
            .map(|_| ())
            .ok_or_else(late)
    }
    pub fn check(&self, who: &str) -> R<()> {
        let mut f = self.fails.lock().unwrap();
        f.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(900));
        if f.get(who).is_some_and(|(n, _)| *n >= 10) {
            return Err(ApiError::new(429, "Too many attempts. Wait 15 minutes."));
        }
        Ok(())
    }
    /// For one address on the network. It allows more, because several people can share it.
    pub fn check_at(&self, who: &str) -> R<()> {
        let mut f = self.fails.lock().unwrap();
        f.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(900));
        if f.get(who).is_some_and(|(n, _)| *n >= 30) {
            return Err(ApiError::new(429, "Too many attempts. Wait 15 minutes."));
        }
        Ok(())
    }
    pub fn failed(&self, who: &str) {
        let mut f = self.fails.lock().unwrap();
        if f.len() >= 4096 {
            f.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(900));
            if f.len() >= 4096
                && let Some(oldest) = f
                    .iter()
                    .min_by_key(|(_, (_, at))| *at)
                    .map(|(k, _)| k.clone())
            {
                f.remove(&oldest);
            }
        }
        f.entry(who.into()).or_insert((0, Instant::now())).0 += 1;
    }
    pub fn good(&self, who: &str) {
        self.fails.lock().unwrap().remove(who);
    }
}

fn late() -> ApiError {
    ApiError::new(401, "The sign-in took too long. Start again.").code("expired")
}

fn ended(name: &str) -> String {
    format!("{name}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0")
}
#[derive(Clone, Copy)]
enum SignIn {
    Proved,
    Paired,
    Limited,
}
fn session(app: &S, user: &str, h: &HeaderMap, kind: SignIn) -> R<String> {
    let t = token();
    let recent = if matches!(kind, SignIn::Proved) {
        after(RECENT)
    } else {
        now()
    };
    app.db.exec("INSERT INTO sessions(token_hash,user_id,created_at,expires_at,reauth_until,id,device,seen_at,paired_passkey_used) VALUES(?1,?2,?3,?4,?5,?6,?7,?3,?8)", (sha(&t), user, now(), after(DAYS * 86400), recent, new_id(), device(h), !matches!(kind, SignIn::Paired)))?;
    Ok(format!(
        "{COOKIE}={t}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}",
        DAYS * 86400
    ))
}
pub fn signed_in(app: &S, id: &str, how: &str, h: &HeaderMap) -> R<Response> {
    enter(app, id, how, h, SignIn::Proved, None)
}
pub(crate) fn signed_in_with_reauth(
    app: &S,
    id: &str,
    how: &str,
    h: &HeaderMap,
    proved: bool,
) -> R<Response> {
    let kind = if proved {
        SignIn::Proved
    } else {
        SignIn::Limited
    };
    enter(app, id, how, h, kind, None)
}
fn enter(
    app: &S,
    id: &str,
    how: &str,
    h: &HeaderMap,
    kind: SignIn,
    codes: Option<Vec<String>>,
) -> R<Response> {
    let u = app
        .db
        .row(&format!("SELECT {USER_COLS} FROM users WHERE id=?1"), [id])?
        .ok_or_else(|| ApiError::new(401, "Sign in first."))?;
    app.audit(id, how, None, None, None);
    let mut seen = User::of(&u, None).seen_from(app, h);
    if let Some(codes) = codes {
        seen["recovery_codes"] = json!(codes);
    }
    Ok((
        AppendHeaders([
            (header::SET_COOKIE, session(app, id, h, kind)?),
            (header::SET_COOKIE, ended(OLD_COOKIE)),
        ]),
        Json(seen),
    )
        .into_response())
}
fn check_new(p: &str) -> R<()> {
    let n = p.chars().count();
    if n < 8 {
        return Err(bad("Use at least 8 characters for the password."));
    }
    if p.len() > 256 {
        return Err(bad("The password is too long."));
    }
    Ok(())
}
async fn slow<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> R<T> {
    Ok(tokio::task::spawn_blocking(f).await?)
}

pub async fn me(State(app): State<S>, u: User, h: HeaderMap) -> Json<Value> {
    Json(u.seen_from(&app, &h))
}

/// Adds an account, and returns its id, or nothing when the address is taken.
/// At this computer it takes over the profile that has no address yet, with all that is in it. From afar it never does,
/// and it never owns the installation: everyone who reaches the app can make an account.
pub fn add_account(
    t: &rusqlite::Transaction,
    far: bool,
    email: &str,
    hash: &str,
    fresh: &str,
) -> R<Option<String>> {
    if t.query_row("SELECT COUNT(*) FROM users WHERE email=?1", [email], |r| {
        r.get::<_, i64>(0)
    })? > 0
    {
        return Ok(None);
    }
    let first = if far { None } else { nameless(t)? };
    if let Some(id) = first {
        t.execute(
            "UPDATE users SET email=?2, password_hash=?3, auth_mode='protected', email_set=1 WHERE id=?1",
            (&id, email, hash),
        )?;
        return Ok(Some(id));
    }
    t.execute(
        "INSERT INTO users(id,email,password_hash,is_admin,auth_mode,email_set,created_at) VALUES(?1,?2,?3,0,'protected',1,?4)",
        (fresh, email, hash, now()),
    )?;
    Ok(Some(fresh.into()))
}
/// The profile of a fresh installation, while it is the open one and has no address.
pub fn nameless(c: &rusqlite::Connection) -> R<Option<String>> {
    Ok(c.query_row(
        "SELECT u.id FROM users u JOIN machine_state m ON m.value=u.id WHERE m.key=?1 AND u.auth_mode='local_anon'",
        [ACTIVE_USER_KEY],
        |r| r.get(0),
    )
    .optional()?)
}
pub fn taken() -> ApiError {
    ApiError::new(409, "There is already an account with this address.").code("email_exists")
}
pub async fn register(
    State(app): State<S>,
    h: HeaderMap,
    ext: axum::http::Extensions,
    b: Body,
) -> R<Response> {
    let email = valid_email(&b.str("email"))?;
    let password = b.str("password");
    check_new(&password)?;
    let far = is_far(&ext, &h);
    let hash = slow(move || hash_password(&password)).await??;
    let id = app
        .db
        .tx(|t| add_account(t, far, &email, &hash, &new_id()))?
        .ok_or_else(taken)?;
    let mut r = signed_in(&app, &id, "auth.register", &h)?;
    *r.status_mut() = StatusCode::CREATED;
    Ok(r)
}

pub async fn status(
    State(app): State<S>,
    h: HeaderMap,
    ext: axum::http::Extensions,
) -> R<Json<Value>> {
    let is_local = !is_far(&ext, &h);
    let active = active_local_user(&app.db)?;
    let local_open = is_local
        && active
            .as_ref()
            .is_some_and(|u| u["auth_mode"] != "protected");
    let has_protected = app
        .db
        .int("SELECT COUNT(*) FROM users WHERE auth_mode='protected'", [])?
        > 0;
    let remote_access = app.cfg.lan.is_some() || app.cfg.tunnel.is_some();
    Ok(Json(json!({
        "is_local": is_local,
        "local_open": local_open,
        "has_protected": has_protected,
        "remote_access": remote_access,
    })))
}

pub async fn profile_set_email(
    State(app): State<S>,
    u: User,
    h: HeaderMap,
    b: Body,
) -> R<Json<Value>> {
    u.recent(&app)?; // a link for a new password goes to this address
    let email = valid_email(&b.str("email"))?;
    let conflict = app.db.int(
        "SELECT COUNT(*) FROM users WHERE email=?1 AND id<>?2",
        (&email, &u.id),
    )? > 0;
    if conflict {
        return Err(
            ApiError::new(409, "There is already a profile with this email address.")
                .code("email_exists"),
        );
    }
    app.db.exec(
        "UPDATE users SET email=?2, email_set=1, auth_mode=CASE WHEN auth_mode='local_anon' THEN 'email_local' ELSE auth_mode END WHERE id=?1",
        (&u.id, &email),
    )?;
    app.audit(&u.id, "profile.set_email", None, None, Some(&email));
    let updated = app
        .db
        .row(
            &format!("SELECT {USER_COLS} FROM users WHERE id=?1"),
            [&u.id],
        )?
        .ok_or_else(|| gone("profile"))?;
    Ok(Json(User::of(&updated, None).seen_from(&app, &h)))
}

pub async fn profiles_list(State(app): State<S>, Here(_): Here) -> R<Json<Value>> {
    let active_id = active_local_user(&app.db)?
        .map(|u| crate::llm::s(&u["id"]))
        .unwrap_or_default();
    let mut rows = app.db.rows(
        &format!("SELECT {USER_COLS} FROM users ORDER BY created_at ASC"),
        [],
    )?;
    for r in &mut rows {
        r["active"] = json!(r["id"] == active_id);
        r["locked"] = json!(r["auth_mode"] == "protected");
    }
    Ok(Json(json!({ "profiles": rows })))
}

pub async fn profile_create(State(app): State<S>, Here(u): Here, b: Body) -> R<Response> {
    u.recent(&app)?;
    let email = valid_email(&b.str("email"))?;
    let is_admin = b.0["is_admin"].as_bool().unwrap_or(true);
    let id = new_id();
    let ts = now();
    let created = app.db.tx(|t| {
        if t.query_row("SELECT COUNT(*) FROM users WHERE email=?1", [&email], |r| r.get::<_, i64>(0))? > 0 {
            return Ok(false);
        }
        t.execute(
            "INSERT INTO users(id,email,password_hash,is_admin,auth_mode,email_set,created_at) VALUES(?1,?2,'',?3,'email_local',1,?4)",
            (&id, &email, is_admin, &ts),
        )?;
        Ok(true)
    })?;
    if !created {
        return Err(ApiError::new(
            409,
            "There is already a profile with this email address.",
        ));
    }
    let row = app
        .db
        .row(&format!("SELECT {USER_COLS} FROM users WHERE id=?1"), [&id])?
        .ok_or_else(|| gone("profile"))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "profile": User::of(&row, None).json() })),
    )
        .into_response())
}

pub async fn profile_switch(
    State(app): State<S>,
    Here(u): Here,
    Path(id): Path<String>,
) -> R<Response> {
    if u.locked() {
        u.recent(&app)?;
    }
    let row = app
        .db
        .row(&format!("SELECT {USER_COLS} FROM users WHERE id=?1"), [&id])?
        .ok_or_else(|| gone("profile"))?;
    if row["auth_mode"] == "protected" {
        return Err(
            ApiError::new(403, "This profile is locked. Sign in to open it.")
                .code("password_required"),
        );
    }
    set_active_local_user(&app.db, &id)?;
    // Not only the cookie goes: a session that nobody can see any more must not go on.
    if let Some(s) = &u.session {
        app.db
            .exec("DELETE FROM sessions WHERE token_hash=?1", [s])?;
    }
    app.audit(&id, "profile.switch", None, None, None);
    Ok((
        AppendHeaders([
            (header::SET_COOKIE, ended(COOKIE)),
            (header::SET_COOKIE, ended(OLD_COOKIE)),
        ]),
        Json(User::of(&row, None).json()),
    )
        .into_response())
}

/// Locks the profile that is open here, with a password or with a passkey that this address has already.
pub async fn lock(State(app): State<S>, Here(u): Here, h: HeaderMap, b: Body) -> R<Response> {
    if u.locked() {
        // Else an open browser would be enough to replace the password.
        return Err(
            ApiError::new(409, "This profile is locked already. Change its password.")
                .code("locked"),
        );
    }
    let password = b.str("password");
    if !password.is_empty() {
        check_new(&password)?;
    } else if crate::passkeys::ids(&app, &u.id, &u.host)?.is_empty() {
        return Err(bad(
            "Choose a password, or add a passkey at this address first.",
        ));
    }
    let email = if b.has("email") && !b.str("email").trim().is_empty() {
        let e = valid_email(&b.str("email"))?;
        if app.db.int(
            "SELECT COUNT(*) FROM users WHERE email=?1 AND id<>?2",
            (&e, &u.id),
        )? > 0
        {
            return Err(taken());
        }
        Some(e)
    } else if !u.email_set {
        return Err(bad("Enter your email address before adding a lock."));
    } else {
        None
    };
    let hash = match password.is_empty() {
        true => String::new(),
        false => slow(move || hash_password(&password)).await??,
    };
    app.db.tx(|t| {
        t.execute(
            "UPDATE users SET email=COALESCE(?2,email), password_hash=?3, auth_mode='protected', email_set=1 WHERE id=?1",
            (&u.id, email, &hash),
        )?;
        for table in ["sessions", "pairing_codes"] {
            t.execute(&format!("DELETE FROM {table} WHERE user_id=?1"), [&u.id])?;
        }
        Ok(())
    })?;
    set_active_local_user(&app.db, &u.id)?;
    let codes = codes_for_step(&app, &u.id)?;
    enter(&app, &u.id, "auth.lock", &h, SignIn::Proved, codes)
}

/// Opens the profile to everyone at this computer. All devices are signed out, and what belonged to the password goes
/// with it. Passkeys stay, because they still sign in from other addresses.
pub async fn unlock(State(app): State<S>, Here(u): Here) -> R<Response> {
    u.recent(&app)?;
    app.db.tx(|t| {
        t.execute(
            "UPDATE users SET password_hash='', auth_mode='email_local', totp_secret=NULL, totp_on=0 WHERE id=?1",
            [&u.id],
        )?;
        for table in ["sessions", "recovery_codes", "pairing_codes", "reset_codes"] {
            t.execute(&format!("DELETE FROM {table} WHERE user_id=?1"), [&u.id])?;
        }
        Ok(())
    })?;
    set_active_local_user(&app.db, &u.id)?;
    app.audit(&u.id, "auth.unlock", None, None, None);
    let row = app
        .db
        .row(
            &format!("SELECT {USER_COLS} FROM users WHERE id=?1"),
            [&u.id],
        )?
        .ok_or_else(|| gone("profile"))?;
    Ok((
        AppendHeaders([
            (header::SET_COOKIE, ended(COOKIE)),
            (header::SET_COOKIE, ended(OLD_COOKIE)),
        ]),
        Json(User::of(&row, None).json()),
    )
        .into_response())
}

const PAIR_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub async fn pair_create(State(app): State<S>, Here(u): Here) -> R<Json<Value>> {
    u.recent(&app)?; // the code signs in for 30 days, so an open browser alone is not enough
    let raw = random::<8>();
    let code: String = raw
        .iter()
        .map(|b| PAIR_ALPHABET[(*b as usize) % PAIR_ALPHABET.len()] as char)
        .collect();
    let pretty = format!("{}-{}", &code[..4], &code[4..]);
    let ts = now();
    // Only the last code works.
    app.db.exec(
        "DELETE FROM pairing_codes WHERE expires_at<=?1 OR user_id=?2",
        (&ts, &u.id),
    )?;
    app.db.exec(
        "INSERT INTO pairing_codes(code_hash,user_id,created_at,expires_at) VALUES(?1,?2,?3,?4)",
        (sha(&code), &u.id, &ts, after(300)),
    )?;
    app.audit(&u.id, "auth.pair_created", None, None, None);
    Ok(Json(json!({ "code": pretty, "expires_in": 300 })))
}

pub async fn pair_redeem(State(app): State<S>, h: HeaderMap, b: Body) -> R<Response> {
    // The guard of the server counts the tries of each address. One count for all would let a stranger stop everybody.
    let code: String = b
        .str("code")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase();
    if code.len() != 8 {
        return Err(ApiError::new(401, "That pairing code is not valid."));
    }
    let hash = sha(&code);
    let user_id = app.db.tx(|t| {
        Ok(t.query_row(
            "DELETE FROM pairing_codes WHERE code_hash=?1 AND expires_at>?2 RETURNING user_id",
            (&hash, now()),
            |r| r.get::<_, String>(0),
        )
        .optional()?)
    })?;
    let Some(user_id) = user_id else {
        return Err(ApiError::new(
            401,
            "That pairing code is expired or invalid.",
        ));
    };
    // The code lets a phone in. It is no password, so a sensitive change still asks for that.
    enter(
        &app,
        &user_id,
        "auth.pair_redeemed",
        &h,
        SignIn::Paired,
        None,
    )
}

pub async fn login(State(app): State<S>, h: HeaderMap, b: Body) -> R<Response> {
    let email = b.str("email").trim().to_lowercase();
    let password = b.str("password");
    app.limits.check(&email)?;
    let row = app.db.row(
        "SELECT id,password_hash,totp_on AS \"totp_on!b\" FROM users WHERE email=?1 AND auth_mode='protected'",
        [&email],
    )?;
    let hash = row
        .as_ref()
        .map(|r| crate::llm::s(&r["password_hash"]))
        .filter(|x| !x.is_empty()) // opened with a passkey only
        .unwrap_or_else(|| DECOY.clone());
    let ok = slow(move || verify(&password, &hash)).await?;
    let Some(row) = row.filter(|_| ok) else {
        app.limits.failed(&email);
        tracing::warn!(event = "sign_in_failed", "sign-in failed");
        return Err(ApiError::new(401, "The address or the password is wrong."));
    };
    let id = crate::llm::s(&row["id"]);
    let totp = row["totp_on"] == true;
    let passkey = crate::passkeys::count(&app, &id)? > 0;
    if totp || passkey {
        let (ticket, challenge) = app.limits.ticket(Some(id.clone()), Kind::Code);
        let recovery = app.db.int(
            "SELECT COUNT(*) FROM recovery_codes WHERE user_id=?1",
            [&id],
        )? > 0;
        let host = crate::passkeys::usable(&h).unwrap_or_default();
        // A passkey belongs to the address where it was made.
        let ids = crate::passkeys::ids(&app, &id, &host)?;
        return Ok((StatusCode::ACCEPTED, Json(json!({ "mfa": {
            "ticket": ticket, "totp": totp, "recovery": recovery, "passkey": passkey, "passkey_usable": !ids.is_empty(),
            "challenge": base64::Engine::encode(&base64::prelude::BASE64_STANDARD, challenge), "rp_id": host, "credential_ids": ids } }))).into_response());
    }
    app.limits.good(&email);
    signed_in(&app, &id, "auth.login", &h)
}
pub async fn login_code(State(app): State<S>, h: HeaderMap, b: Body) -> R<Response> {
    let ticket = b.str("ticket");
    let user = app
        .limits
        .look(&ticket, &[Kind::Code])?
        .user
        .ok_or_else(late)?;
    app.limits.check(&user)?;
    let code: String = b
        .str("code")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    let good = if code.len() == 6 && code.chars().all(|c| c.is_ascii_digit()) {
        use_totp(&app, &user, &code)?
    } else {
        app.db.exec(
            "DELETE FROM recovery_codes WHERE user_id=?1 AND code_hash=?2",
            (&user, sha(&code)),
        )? == 1
    };
    if !good {
        app.limits.failed(&user);
        return Err(ApiError::new(401, "That code is not right."));
    }
    app.limits.take(&ticket)?;
    app.limits.good(&user);
    signed_in(&app, &user, "auth.login_mfa", &h)
}
pub async fn logout(State(app): State<S>, u: User) -> R<Response> {
    if let Some(h) = &u.session {
        app.db
            .exec("DELETE FROM sessions WHERE token_hash=?1", [h])?;
    }
    Ok((
        AppendHeaders([
            (header::SET_COOKIE, ended(COOKIE)),
            (header::SET_COOKIE, ended(OLD_COOKIE)),
        ]),
        Json(json!({ "ok": true })),
    )
        .into_response())
}
pub async fn logout_others(State(app): State<S>, u: User) -> R<Json<Value>> {
    let n = app.db.exec(
        "DELETE FROM sessions WHERE user_id=?1 AND token_hash<>?2",
        (&u.id, u.session.clone().unwrap_or_default()),
    )?;
    app.audit(&u.id, "auth.sign_out_others", None, None, None);
    Ok(Json(json!({ "revoked": n })))
}
/// The browser and the system, in a few words. The whole text of a browser says too much to keep.
fn device(h: &HeaderMap) -> String {
    let ua = h
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let first =
        |l: &[(&str, &'static str)]| l.iter().find(|(k, _)| ua.contains(k)).map(|(_, n)| *n);
    let system = first(&[
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Mac OS", "Mac"),
        ("Linux", "Linux"),
    ]);
    let browser = first(&[
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("FxiOS", "Firefox"),
        ("CriOS", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
        ("AppleWebKit", "The app"),
    ]);
    match (browser, system) {
        (Some(b), Some(s)) => format!("{b} on {s}"),
        (b, s) => b.or(s).unwrap_or("Another program").into(),
    }
}
/// Where the person is signed in, the newest first.
pub async fn sessions(State(app): State<S>, u: User) -> R<Json<Value>> {
    let l = app.db.rows("SELECT id,COALESCE(device,'') AS device,created_at,seen_at AS \"seen_at!o\",token_hash=?2 AS \"current!b\" FROM sessions WHERE user_id=?1 AND expires_at>?3 ORDER BY COALESCE(seen_at,created_at) DESC", (&u.id, u.session.clone().unwrap_or_default(), now()))?;
    Ok(Json(json!({ "sessions": l })))
}
pub async fn session_end(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let n = app.db.exec(
        "DELETE FROM sessions WHERE id=?1 AND user_id=?2",
        (&id, &u.id),
    )?;
    if n == 0 {
        return Err(crate::err::gone("sign-in"));
    }
    app.audit(&u.id, "auth.sign_out_one", None, None, None);
    Ok(Json(json!({ "ok": true })))
}
async fn check_password(app: &S, u: &User, password: String) -> R<()> {
    app.limits.check(&u.email)?;
    let hash = app
        .db
        .text("SELECT password_hash FROM users WHERE id=?1", [&u.id])?
        .unwrap_or_default();
    if slow(move || verify(&password, &hash)).await? {
        app.limits.good(&u.email);
        return Ok(());
    }
    app.limits.failed(&u.email);
    Err(bad("The password is wrong."))
}
pub async fn reauth(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    check_password(&app, &u, b.str("password")).await?;
    u.proved(&app)?;
    Ok(Json(json!({ "ok": true })))
}
pub async fn change_password(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let new = b.str("new_password");
    check_new(&new)?;
    if !u.locked() {
        return Err(bad(
            "This profile has no lock. Add a password lock instead.",
        ));
    }
    if u.password {
        check_password(&app, &u, b.str("current_password")).await?;
    } else {
        u.recent(&app)?; // the first password of an account that a passkey opens
    }
    let hash = slow(move || hash_password(&new)).await??;
    app.db.exec(
        "UPDATE users SET password_hash=?2 WHERE id=?1",
        (&u.id, hash),
    )?;
    app.db.exec(
        "DELETE FROM sessions WHERE user_id=?1 AND token_hash<>?2",
        (&u.id, u.session.clone().unwrap_or_default()),
    )?;
    app.audit(&u.id, "auth.change_password", None, None, None);
    Ok(Json(
        json!({ "ok": true, "recovery_codes": codes_for_step(&app, &u.id)? }),
    ))
}
/// The owner of the machine makes a code with `eomara reset-code <email>`.
/// With a mail server the page can also have a link sent.
pub async fn forgot(State(app): State<S>, h: HeaderMap, b: Body) -> R<Json<Value>> {
    if !crate::mail::leaves(&app.cfg) {
        return Ok(Json(
            json!({ "ok": true, "hint": "Run `eomara reset-code` on this computer to get a code." }),
        ));
    }
    let email = b.str("email").trim().to_lowercase();
    let who = format!("forgot {email}");
    app.limits.check(&who)?;
    app.limits.failed(&who); // each mail counts, so that nobody can fill a mailbox
    // The guard of the server has checked this name.
    let host = h
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost")
        .to_string();
    let here = ["localhost", "127.0.0.1"].contains(&crate::server::host_only(&host));
    // In the background, so that the time of the answer does not tell whether the account exists.
    tokio::spawn(async move {
        let Ok(code) = reset_code(&app.db, &email) else {
            return;
        };
        let text = format!(
            "Someone asked for a new password for your account.\n\nOpen this address within 30 minutes and choose one:\n{}://{host}/app/reset#{code}\n\nIf it was not you, ignore this mail. Your password stays as it is.\n",
            if here { "http" } else { "https" }
        );
        let _ = crate::mail::send(&app, &email, "Choose a new password for Eomara AI", &text).await;
    });
    Ok(Json(json!({ "ok": true })))
}
pub async fn forgot_how(State(app): State<S>, h: HeaderMap) -> Json<Value> {
    // The local mailbox can only be opened on this computer, so others do not hear of it.
    let here = h
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| ["localhost", "127.0.0.1"].contains(&crate::server::host_only(v)));
    let mailbox = app.cfg.mailbox.as_ref().filter(|_| here);
    Json(json!({ "mail": crate::mail::leaves(&app.cfg), "mailbox": mailbox }))
}
pub fn reset_code(db: &crate::db::Db, email: &str) -> R<String> {
    let id = db
        .text(
            "SELECT id FROM users WHERE email=?1 AND auth_mode='protected'",
            [email.trim()],
        )?
        .ok_or_else(|| {
            bad("There is no account with this address, or it has no lock and opens without a password.")
        })?;
    let code = token();
    db.exec("DELETE FROM reset_codes WHERE user_id=?1", [&id])?;
    db.exec(
        "INSERT INTO reset_codes(code_hash,user_id,expires_at) VALUES(?1,?2,?3)",
        (sha(&code), &id, after(1800)),
    )?;
    Ok(code)
}
pub async fn reset(State(app): State<S>, b: Body) -> R<Json<Value>> {
    let new = if b.str("new_password").is_empty() {
        b.str("password")
    } else {
        b.str("new_password")
    };
    check_new(&new)?;
    let hash = slow(move || hash_password(&new)).await??;
    let code = sha(b.str("token"));
    let id = app
        .db
        .text(
            "SELECT user_id FROM reset_codes WHERE code_hash=?1 AND expires_at>?2",
            (&code, now()),
        )?
        .ok_or_else(|| bad("This code does not work any more. Make a new one."))?;
    app.db.tx(|t| {
        t.execute("DELETE FROM reset_codes WHERE user_id=?1", [&id])?;
        t.execute("DELETE FROM sessions WHERE user_id=?1", [&id])?;
        // Without a password, the lost passkey was the whole sign-in, and there are no recovery codes for it. As a second
        // step it would keep its owner out for good.
        t.execute(
            "DELETE FROM passkeys WHERE user_id=(SELECT id FROM users WHERE id=?1 AND password_hash='')",
            [&id],
        )?;
        t.execute(
            "UPDATE users SET password_hash=?2 WHERE id=?1",
            (&id, &hash),
        )?;
        Ok(())
    })?;
    app.audit(&id, "auth.reset_password", None, None, None);
    Ok(Json(json!({ "ok": true })))
}

// ---- authenticator codes (RFC 6238) ----
pub fn totp(secret: &[u8], step: u64) -> String {
    let mut mac = Hmac::<sha1::Sha1>::new_from_slice(secret).expect("any length");
    mac.update(&step.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let o = (h[19] & 15) as usize;
    let n = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]);
    format!("{:06}", n % 1_000_000)
}
fn step_now() -> u64 {
    chrono::Utc::now().timestamp() as u64 / 30
}
fn matching(secret: &[u8], code: &str) -> Option<u64> {
    let n = step_now();
    [n, n - 1, n + 1]
        .into_iter()
        .find(|s| same(&totp(secret, *s), code))
}
fn use_totp(app: &S, user: &str, code: &str) -> R<bool> {
    let Some(boxed) = app.db.text(
        "SELECT totp_secret FROM users WHERE id=?1 AND totp_on=1",
        [user],
    )?
    else {
        return Ok(false);
    };
    let secret = hex::decode(app.seal.unseal(&boxed)?).map_err(crate::err::internal)?;
    // Each code works once.
    Ok(match matching(&secret, code) {
        Some(s) => {
            app.db.exec(
                "UPDATE users SET totp_last=?2 WHERE id=?1 AND totp_last<?2",
                (user, s as i64),
            )? == 1
        }
        None => false,
    })
}
fn base32(data: &[u8]) -> String {
    let (mut out, mut bits, mut n) = (String::new(), 0u32, 0);
    for b in data {
        bits = bits << 8 | *b as u32;
        n += 8;
        while n >= 5 {
            n -= 5;
            out.push(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[(bits >> n & 31) as usize] as char);
        }
    }
    if n > 0 {
        out.push(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[(bits << (5 - n) & 31) as usize] as char);
    }
    out
}
pub async fn mfa(State(app): State<S>, u: User) -> R<Json<Value>> {
    let on = app
        .db
        .int("SELECT totp_on FROM users WHERE id=?1", [&u.id])?
        == 1;
    Ok(Json(
        json!({ "totp": on, "totp_available": true, "recovery_left": app.db.int("SELECT COUNT(*) FROM recovery_codes WHERE user_id=?1", [&u.id])?, "passkeys": crate::passkeys::list(&app, &u.id)? }),
    ))
}
pub async fn totp_setup(State(app): State<S>, u: User) -> R<Json<Value>> {
    u.recent(&app)?;
    let secret = random::<20>();
    let key = base32(&secret);
    let uri = format!(
        "otpauth://totp/Eomara%20AI:{}?secret={key}&issuer=Eomara%20AI",
        u.email.replace('@', "%40")
    );
    app.limits
        .pending_totp
        .lock()
        .unwrap()
        .insert(u.id.clone(), hex::encode(secret));
    let code = qrcode::QrCode::new(&uri).map_err(crate::err::internal)?;
    let (w, dots) = (code.width(), code.to_colors());
    let empty = "0".repeat(w + 8);
    let mut qr = vec![empty.clone(); 4];
    qr.extend(dots.chunks(w).map(|r| {
        format!(
            "0000{}0000",
            r.iter()
                .map(|c| if *c == qrcode::Color::Dark { '1' } else { '0' })
                .collect::<String>()
        )
    }));
    qr.extend(vec![empty; 4]);
    Ok(Json(json!({ "key": key, "uri": uri, "qr": qr })))
}
pub fn fresh_codes(app: &S, user: &str) -> R<Vec<String>> {
    let codes: Vec<String> = (0..10)
        .map(|_| {
            let c = hex::encode(random::<5>());
            format!("{}-{}", &c[..5], &c[5..])
        })
        .collect();
    app.db.tx(|t| {
        t.execute("DELETE FROM recovery_codes WHERE user_id=?1", [user])?;
        for c in &codes {
            t.execute(
                "INSERT INTO recovery_codes(user_id,code_hash) VALUES(?1,?2)",
                (user, sha(c.replace('-', ""))),
            )?;
        }
        Ok(())
    })?;
    Ok(codes)
}
/// Codes for someone whose password now has a second step, and who has none yet.
pub fn codes_for_step(app: &S, user: &str) -> R<Option<Vec<String>>> {
    let needs = app.db.int("SELECT COUNT(*) FROM users WHERE id=?1 AND password_hash<>'' AND (totp_on=1 OR EXISTS(SELECT 1 FROM passkeys WHERE user_id=?1)) AND NOT EXISTS(SELECT 1 FROM recovery_codes WHERE user_id=?1)", [user])? == 1;
    needs.then(|| fresh_codes(app, user)).transpose()
}
pub async fn totp_enable(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.recent(&app)?;
    let secret = app
        .limits
        .pending_totp
        .lock()
        .unwrap()
        .get(&u.id)
        .cloned()
        .ok_or_else(|| bad("Start again."))?;
    let code: String = b
        .str("code")
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let step = matching(&hex::decode(&secret).map_err(crate::err::internal)?, &code)
        .ok_or_else(|| bad("That code is not right. Check the clock of the phone."))?;
    app.db.exec(
        "UPDATE users SET totp_secret=?2, totp_on=1, totp_last=?3 WHERE id=?1",
        (&u.id, app.seal.seal(&secret)?, step as i64),
    )?;
    app.limits.pending_totp.lock().unwrap().remove(&u.id);
    app.audit(&u.id, "auth.second_step_on", None, None, None);
    Ok(Json(json!({ "recovery_codes": fresh_codes(&app, &u.id)? })))
}
pub async fn recovery(State(app): State<S>, u: User) -> R<Json<Value>> {
    u.recent(&app)?;
    Ok(Json(json!({ "recovery_codes": fresh_codes(&app, &u.id)? })))
}
pub async fn totp_off(State(app): State<S>, u: User) -> R<Json<Value>> {
    u.recent(&app)?;
    app.db.exec(
        "UPDATE users SET totp_secret=NULL, totp_on=0 WHERE id=?1",
        [&u.id],
    )?;
    drop_codes_without_step(&app, &u.id)?;
    app.audit(&u.id, "auth.second_step_off", None, None, None);
    Ok(Json(json!({ "ok": true })))
}
/// Recovery codes stand in for a second step, so they go with the last one.
pub fn drop_codes_without_step(app: &S, user: &str) -> R<()> {
    app.db.exec("DELETE FROM recovery_codes WHERE user_id=?1 AND NOT EXISTS(SELECT 1 FROM passkeys WHERE user_id=?1) AND NOT EXISTS(SELECT 1 FROM users WHERE id=?1 AND totp_on=1)", [user])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn totp_matches_the_standard() {
        // RFC 6238, appendix B, last six digits
        assert_eq!(totp(b"12345678901234567890", 59 / 30), "287082");
        assert_eq!(totp(b"12345678901234567890", 1111111109 / 30), "081804");
        assert_eq!(
            base32(b"12345678901234567890"),
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
    }
    #[test]
    fn passwords() {
        let h = hash_password("a long password").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify("a long password", &h) && !verify("another", &h));
    }
    #[test]
    fn ticket_cap_evicts_oldest_instead_of_clearing_all() {
        let lim = Limits::default();
        let (first, _) = lim.ticket(Some("u1".into()), Kind::Code);
        let mut last = String::new();
        for i in 0..1005 {
            let (t, _) = lim.ticket(Some(format!("u{i}")), Kind::Passkey);
            last = t;
        }
        assert!(lim.look(&last, &[Kind::Passkey]).is_ok());
        assert!(lim.tickets.lock().unwrap().len() == 1000);
        let _ = first;
    }
}
