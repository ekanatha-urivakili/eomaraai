//! Passkeys: Touch ID, Face ID, Windows Hello, Android and security keys (W3C WebAuthn, no attestation).
//!
//! Keys are ES256 or RS256. Many computers with Windows Hello make only the second kind.
//!
//! The browser hands over the authenticator data and the public key in decoded form, so there is no CBOR parser here.
//! That is safe, because without attestation the key is self-declared anyway.
use crate::{
    app::S,
    auth::{self, Kind, Ticket, User, codes_for_step, signed_in},
    db::{new_id, now},
    err::{ApiError, R, bad, gone},
    http::Body,
    keys::{same, sha},
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, prelude::BASE64_STANDARD as B64, prelude::BASE64_URL_SAFE_NO_PAD as B64URL};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The fixed start of a P-256 public key in SPKI form. The 65 bytes of the point follow.
const P256: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];
/// How the identifier of an RSA key starts in SPKI form: rsaEncryption, without parameters.
const RSA: [u8; 13] = [
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00,
];
/// The names of ES256 and RS256 in COSE, the preferred one first.
const ALGORITHMS: [i64; 2] = [-7, -257];
const MOST: i64 = 20;

/// What the server knows about the ceremony.
struct Expect<'a> {
    host: &'a str,
    challenge: &'a [u8],
}
type Check<T> = Result<T, &'static str>;

impl Expect<'_> {
    fn client(&self, raw: &[u8], kind: &str) -> Check<()> {
        let c: Value = serde_json::from_slice(raw).map_err(|_| "unreadable client data")?;
        if c["type"] != kind {
            return Err("wrong ceremony");
        }
        if self.challenge.len() < 16
            || !same(
                c["challenge"].as_str().unwrap_or(""),
                &B64URL.encode(self.challenge),
            )
        {
            return Err("wrong challenge");
        }
        let origin = c["origin"].as_str().unwrap_or("").to_lowercase();
        let host_lc = self.host.to_lowercase();
        let rp = name_of(&host_lc);
        let local_ctx = crate::server::is_local(rp) || rp.ends_with(".localhost");
        let valid_origin = origin.split_once("://").is_some_and(|(scheme, rest)| {
            rest == host_lc && (scheme == "https" || (scheme == "http" && local_ctx))
        });
        if c["crossOrigin"] == true || !valid_origin {
            return Err("wrong origin");
        }
        Ok(())
    }
    /// Returns the signature counter.
    fn device(&self, data: &[u8]) -> Check<u32> {
        if data.len() < 37 {
            return Err("authenticator data is too short");
        }
        if data[..32] != Sha256::digest(name_of(self.host).as_bytes())[..] {
            return Err("wrong relying party");
        }
        // present, and a fingerprint, a face or the passcode was checked
        if data[32] & 0b101 != 0b101 {
            return Err("the user was not verified");
        }
        Ok(u32::from_be_bytes([data[33], data[34], data[35], data[36]]))
    }
    /// Returns the id of the new credential and its counter.
    fn register(&self, client: &[u8], data: &[u8], key: &[u8]) -> Check<(Vec<u8>, u32)> {
        self.client(client, "webauthn.create")?;
        let count = self.device(data)?;
        if data[32] & 0x40 == 0 || data.len() < 55 {
            return Err("no credential in the authenticator data");
        }
        let n = u16::from_be_bytes([data[53], data[54]]) as usize;
        if n == 0 || n > 1023 || data.len() < 55 + n {
            return Err("bad credential id");
        }
        // The decoded key must be the one that the authenticator reported.
        let cose = &data[55 + n..];
        let has = |part: &[u8]| cose.windows(part.len()).any(|w| w == part);
        if !match Key::read(key)? {
            Key::Point(p) => has(&p[1..33]) && has(&p[33..65]),
            Key::Rsa { modulus, .. } => has(modulus),
        } {
            return Err("the public key does not match the authenticator data");
        }
        Ok((data[55..55 + n].to_vec(), count))
    }
    fn verify(
        &self,
        key: &[u8],
        stored: u32,
        client: &[u8],
        data: &[u8],
        sig: &[u8],
    ) -> Check<u32> {
        self.client(client, "webauthn.get")?;
        let count = self.device(data)?;
        let mut signed = data.to_vec();
        signed.extend_from_slice(&Sha256::digest(client));
        use ring::signature::{
            ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey,
        };
        match Key::read(key)? {
            Key::Point(p) => {
                UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, p).verify(&signed, sig)
            }
            Key::Rsa { whole, .. } => {
                UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, whole).verify(&signed, sig)
            }
        }
        .map_err(|_| "bad signature")?;
        // Synced passkeys always report 0. For other keys a counter that does not grow means a copy.
        if (count != 0 || stored != 0) && count <= stored {
            return Err("the signature counter did not increase");
        }
        Ok(count)
    }
}
/// A public key, as the browser hands it over in SPKI form.
enum Key<'a> {
    Point(&'a [u8]),
    Rsa { whole: &'a [u8], modulus: &'a [u8] },
}
impl<'a> Key<'a> {
    fn read(spki: &'a [u8]) -> Check<Self> {
        if let Some(p) = spki.strip_prefix(&P256)
            && p.len() == 65
            && p[0] == 4
        {
            return Ok(Self::Point(p));
        }
        Self::rsa(spki).ok_or("unsupported public key")
    }
    fn rsa(spki: &'a [u8]) -> Option<Self> {
        let (all, after) = der(spki, 0x30)?;
        let (kind, rest) = der(all, 0x30)?;
        let (bits, end) = der(rest, 0x03)?;
        let whole = bits.strip_prefix(&[0])?;
        let modulus = der(der(whole, 0x30)?.0, 0x02)?.0;
        let modulus = modulus.strip_prefix(&[0]).unwrap_or(modulus);
        // 2048 to 8192 bits, as the check of the signature takes them
        (after.is_empty() && end.is_empty() && kind == RSA && (256..=1024).contains(&modulus.len()))
            .then_some(Self::Rsa { whole, modulus })
    }
}
/// One element of DER with this tag: what is in it, and what follows it.
fn der(data: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    let (&first, rest) = data.split_first()?;
    let (&n, rest) = rest.split_first()?;
    let (n, rest) = match n {
        0..=0x7f => (n as usize, rest),
        0x81 | 0x82 => {
            let (len, rest) = rest.split_at_checked((n & 0x7f) as usize)?;
            (len.iter().fold(0, |a, b| a << 8 | *b as usize), rest)
        }
        _ => return None,
    };
    (first == tag).then(|| rest.split_at_checked(n))?
}

fn name_of(host: &str) -> &str {
    crate::server::host_only(host)
}
fn host_of(h: &HeaderMap) -> String {
    h.get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_lowercase()
}
/// Browsers refuse passkeys on an IP address.
pub fn usable(h: &HeaderMap) -> Option<String> {
    let name = name_of(&host_of(h)).to_string();
    (!name.is_empty() && name.parse::<std::net::IpAddr>().is_err()).then_some(name)
}
fn need_name(h: &HeaderMap) -> R<String> {
    usable(h).ok_or_else(|| {
        bad("Passkeys need the localhost address of this app, not one with numbers.")
            .code("passkey_host")
    })
}
pub fn ids(app: &S, user: &str, host: &str) -> R<Vec<String>> {
    Ok(app
        .db
        .rows(
            "SELECT credential FROM passkeys WHERE user_id=?1 AND host=?2",
            (user, host),
        )?
        .iter()
        .map(|r| crate::llm::s(&r["credential"]))
        .collect())
}
pub fn ids_for_reauth(app: &S, user: &str, host: &str) -> R<Vec<String>> {
    Ok(app
        .db
        .rows(
            "SELECT credential FROM passkeys WHERE user_id=?1 AND host=?2 AND from_pairing=0",
            (user, host),
        )?
        .iter()
        .map(|r| crate::llm::s(&r["credential"]))
        .collect())
}
pub fn count(app: &S, user: &str) -> R<i64> {
    app.db
        .int("SELECT COUNT(*) FROM passkeys WHERE user_id=?1", [user])
}
pub fn list(app: &S, user: &str) -> R<Vec<Value>> {
    app.db.rows(
        "SELECT id,name,host,created_at,last_used_at FROM passkeys WHERE user_id=?1 ORDER BY created_at",
        [user],
    )
}
fn bytes(b: &Body, k: &str) -> R<Vec<u8>> {
    B64.decode(b.str(k))
        .map_err(|_| bad("The answer of the passkey is not valid."))
}
fn refused(why: &str) {
    tracing::warn!(event = "passkey_refused", why, "passkey refused");
}

/// Starts a sign-in without a password.
pub async fn login_options(State(app): State<S>, h: HeaderMap) -> R<Json<Value>> {
    let host = need_name(&h)?;
    let (ticket, challenge) = app.limits.ticket(None, Kind::Passkey);
    Ok(Json(
        json!({ "ticket": ticket, "challenge": B64.encode(challenge), "rp_id": host }),
    ))
}
/// Checks the answer of a passkey, and returns whose it is and whether it came from pairing bootstrap.
fn proven(app: &S, h: &HeaderMap, b: &Body, kinds: &[Kind]) -> R<(String, bool)> {
    let t = app.limits.look(&b.str("ticket"), kinds)?;
    let no = || ApiError::new(401, "That passkey is not registered here.").code("passkey");
    let row = app
        .db
        .row(
            "SELECT id,user_id,public_key,counter,from_pairing AS \"from_pairing!b\" FROM passkeys WHERE credential=?1",
            [b.str("credential_id")],
        )?
        .ok_or_else(no)?;
    let user = crate::llm::s(&row["user_id"]);
    let from_pairing = row["from_pairing"] == true;
    if t.user.as_ref().is_some_and(|u| *u != user) {
        return Err(no());
    }
    if kinds == [Kind::Again] && from_pairing {
        return Err(ApiError::new(
            403,
            "Open the app at the address where you made your passkey, and do this there.",
        )
        .code("only_here"));
    }
    app.limits.check(&user)?;
    let host = host_of(h);
    let key = B64
        .decode(crate::llm::s(&row["public_key"]))
        .unwrap_or_default();
    let count = Expect {
        host: &host,
        challenge: &t.challenge,
    }
    .verify(
        &key,
        row["counter"].as_u64().unwrap_or(0) as u32,
        &bytes(b, "client_data_json")?,
        &bytes(b, "authenticator_data")?,
        &bytes(b, "signature")?,
    )
    .map_err(|why| {
        refused(why);
        app.limits.failed(&user);
        no()
    })?;
    // Each challenge works once.
    app.limits.take(&b.str("ticket"))?;
    app.limits.good(&user);
    app.db.exec(
        "UPDATE passkeys SET counter=?2, last_used_at=?3 WHERE id=?1",
        (crate::llm::s(&row["id"]), count, now()),
    )?;
    Ok((user, from_pairing))
}
/// Signs in with a passkey, alone or after the password. It counts as both steps, because the device checks a
/// fingerprint, a face or its passcode. A passkey enrolled only through pairing still signs in for chat,
/// without counting as recent re-authentication for sensitive changes.
pub async fn login(State(app): State<S>, h: HeaderMap, b: Body) -> R<Response> {
    let (user, from_pairing) = proven(&app, &h, &b, &[Kind::Code, Kind::Passkey])?;
    auth::signed_in_with_reauth(&app, &user, "auth.login_passkey", &h, !from_pairing)
}
/// Starts the question for the passkey before a sensitive change, in place of the password.
pub async fn again_options(State(app): State<S>, u: User, h: HeaderMap) -> R<Json<Value>> {
    let host = need_name(&h)?;
    let ids = ids_for_reauth(&app, &u.id, &host)?;
    if ids.is_empty() {
        return Err(bad("You have no passkey for this address."));
    }
    let (ticket, challenge) = app.limits.ticket(Some(u.id.clone()), Kind::Again);
    Ok(Json(
        json!({ "ticket": ticket, "challenge": B64.encode(challenge), "rp_id": host, "credential_ids": ids }),
    ))
}
pub async fn again(State(app): State<S>, u: User, h: HeaderMap, b: Body) -> R<Json<Value>> {
    // The ticket belongs to one person, and only a passkey of that person passes.
    if app
        .limits
        .look(&b.str("ticket"), &[Kind::Again])?
        .user
        .as_ref()
        != Some(&u.id)
    {
        return Err(late());
    }
    proven(&app, &h, &b, &[Kind::Again])?;
    u.proved(&app)?;
    Ok(Json(json!({ "ok": true })))
}
fn late() -> ApiError {
    ApiError::new(401, "That took too long. Start again.").code("expired")
}
/// What the browser needs to make a passkey.
fn wanted(ticket: (String, Vec<u8>), host: &str, id: &str, name: &str, have: Vec<String>) -> Value {
    json!({
        "ticket": ticket.0, "challenge": B64.encode(ticket.1), "rp_id": host, "algorithms": ALGORITHMS,
        "user_id": B64.encode(&sha(id)[..32]), "user_name": name, "exclude": have,
    })
}
struct New {
    credential: String,
    key: String,
    count: u32,
    host: String,
    name: String,
}
impl New {
    /// Reads and checks what the browser made. The ticket is used up.
    fn read(app: &S, h: &HeaderMap, b: &Body, t: &Ticket) -> R<Self> {
        let name = match b.str("name").trim() {
            "" => "Passkey".to_string(),
            n => n.to_string(),
        };
        if name.chars().count() > 60 {
            return Err(bad("The name can have up to 60 characters."));
        }
        app.limits.take(&b.str("ticket"))?;
        let host = host_of(h);
        let key = bytes(b, "public_key")?;
        let (id, count) = Expect {
            host: &host,
            challenge: &t.challenge,
        }
        .register(
            &bytes(b, "client_data_json")?,
            &bytes(b, "authenticator_data")?,
            &key,
        )
        .map_err(|why| {
            refused(why);
            bad("The answer of the passkey is not valid.")
        })?;
        Ok(Self {
            credential: B64.encode(id),
            key: B64.encode(key),
            count,
            host: name_of(&host).into(),
            name,
        })
    }
    fn store(&self, t: &rusqlite::Transaction, user: &str, from_pairing: bool) -> R<()> {
        let have: i64 = t.query_row(
            "SELECT COUNT(*) FROM passkeys WHERE user_id=?1",
            [user],
            |r| r.get(0),
        )?;
        if have >= MOST {
            return Err(ApiError::new(
                409,
                "There are 20 passkeys already. Remove one first.",
            ));
        }
        let made = t.execute("INSERT OR IGNORE INTO passkeys(id,user_id,credential,public_key,counter,host,name,created_at,from_pairing) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            (new_id(), user, &self.credential, &self.key, self.count, &self.host, &self.name, now(), from_pairing))?;
        if made == 0 {
            return Err(ApiError::new(409, "This passkey is already registered."));
        }
        Ok(())
    }
}
/// Starts a new account that is opened with a passkey, and has no password.
pub async fn account_options(
    State(app): State<S>,
    h: HeaderMap,
    ext: axum::http::Extensions,
    b: Body,
) -> R<Json<Value>> {
    let host = need_name(&h)?;
    let email = auth::valid_email(&b.str("email"))?;
    if app
        .db
        .int("SELECT COUNT(*) FROM users WHERE email=?1", [&email])?
        > 0
    {
        return Err(auth::taken());
    }
    // At this computer the account takes over the profile without an address, if that is the open one.
    let id = if auth::is_far(&ext, &h) {
        None
    } else {
        auth::nameless(&app.db.lock())?
    }
    .unwrap_or_else(new_id);
    let t = app
        .limits
        .ticket_for(Some(id.clone()), email.clone(), Kind::NewAccount);
    Ok(Json(wanted(t, &host, &id, &email, vec![])))
}
pub async fn account(
    State(app): State<S>,
    h: HeaderMap,
    ext: axum::http::Extensions,
    b: Body,
) -> R<Response> {
    let t = app.limits.look(&b.str("ticket"), &[Kind::NewAccount])?;
    let id = t.user.clone().ok_or_else(late)?;
    let new = New::read(&app, &h, &b, &t)?;
    let far = auth::is_far(&ext, &h);
    // Both or none, because an account without a passkey could never be opened.
    let id = app.db.tx(|x| {
        let id = auth::add_account(x, far, &t.email, "", &id)?.ok_or_else(auth::taken)?;
        new.store(x, &id, false)?;
        Ok(id)
    })?;
    let mut r = signed_in(&app, &id, "auth.register_passkey", &h)?;
    *r.status_mut() = StatusCode::CREATED;
    Ok(r)
}
pub async fn options(State(app): State<S>, u: User, h: HeaderMap) -> R<Json<Value>> {
    let _ = u.may_add_passkey(&app)?;
    let host = need_name(&h)?;
    let t = app.limits.ticket(Some(u.id.clone()), Kind::NewPasskey);
    let name = if u.email_set { &u.email } else { "Eomara AI" };
    let have = ids(&app, &u.id, &host)?;
    Ok(Json(wanted(t, &host, &u.id, name, have)))
}
pub async fn create(State(app): State<S>, u: User, h: HeaderMap, b: Body) -> R<Response> {
    let from_pairing = u.may_add_passkey(&app)?;
    let t = app.limits.look(&b.str("ticket"), &[Kind::NewPasskey])?;
    if t.user.as_ref() != Some(&u.id) {
        return Err(late());
    }
    let new = New::read(&app, &h, &b, &t)?;
    app.db.tx(|x| {
        new.store(x, &u.id, from_pairing)?;
        if from_pairing && let Some(s) = u.session_hash() {
            x.execute(
                "UPDATE sessions SET paired_passkey_used=1 WHERE token_hash=?1",
                [s],
            )?;
        }
        Ok(())
    })?;
    app.audit(&u.id, "auth.passkey_add", None, None, None);
    // The first second step brings recovery codes. Without a password there is no first step that they could follow.
    Ok((
        StatusCode::CREATED,
        Json(json!({ "recovery_codes": codes_for_step(&app, &u.id)? })),
    )
        .into_response())
}
pub async fn remove(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.recent(&app)?;
    app.db.tx(|t| {
        let n = t.execute(
            "DELETE FROM passkeys WHERE id=?1 AND user_id=?2",
            (&id, &u.id),
        )?;
        if n == 0 {
            return Err(gone("Passkey"));
        }
        let shut: i64 = t.query_row("SELECT COUNT(*) FROM users WHERE id=?1 AND auth_mode='protected' AND password_hash='' AND NOT EXISTS(SELECT 1 FROM passkeys WHERE user_id=?1)", [&u.id], |r| r.get(0))?;
        if shut > 0 {
            return Err(ApiError::new(
                409,
                "This passkey is the only way into your account. Set a password or add another passkey first.",
            )
            .code("last_passkey"));
        }
        Ok(())
    })?;
    crate::auth::drop_codes_without_step(&app, &u.id)?;
    app.audit(&u.id, "auth.passkey_remove", None, None, None);
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
    };
    fn device(host: &str, flags: u8, count: u32) -> Vec<u8> {
        let mut d = Sha256::digest(host.as_bytes()).to_vec();
        d.push(flags);
        d.extend(count.to_be_bytes());
        d
    }
    #[test]
    fn a_passkey_is_checked_from_end_to_end() {
        let rng = SystemRandom::new();
        let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let pair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, doc.as_ref(), &rng).unwrap();
        let spki = [&P256[..], pair.public_key().as_ref()].concat();
        let challenge = [7u8; 32];
        let ex = Expect {
            host: "localhost:5310",
            challenge: &challenge,
        };
        let client = |kind: &str, origin: &str| {
            json!({ "type": kind, "challenge": B64URL.encode(challenge), "origin": origin })
                .to_string()
                .into_bytes()
        };
        let mut data = device("localhost", 0x45, 0);
        data.extend([0; 16]);
        data.extend([0, 4, 1, 2, 3, 4]);
        data.extend(&pair.public_key().as_ref()[1..]);
        let new = client("webauthn.create", "http://localhost:5310");
        assert_eq!(ex.register(&new, &data, &spki), Ok((vec![1, 2, 3, 4], 0)));
        let mut other = spki.clone();
        other[40] ^= 1;
        assert!(ex.register(&new, &data, &other).is_err());
        assert!(
            ex.register(&client("webauthn.create", "http://evil.test"), &data, &spki)
                .is_err()
        );

        let sign = |client: &[u8], data: &[u8]| {
            let all = [data, &Sha256::digest(client)[..]].concat();
            pair.sign(&rng, &all).unwrap().as_ref().to_vec()
        };
        let (c, d) = (
            client("webauthn.get", "http://localhost:5310"),
            device("localhost", 5, 3),
        );
        let s = sign(&c, &d);
        assert_eq!(ex.verify(&spki, 2, &c, &d, &s), Ok(3));
        assert!(
            ex.verify(&spki, 3, &c, &d, &s).is_err(),
            "a counter that stands still"
        );
        assert!(ex.verify(&spki, 2, &c, &d, &s[..s.len() - 1]).is_err());
        let unseen = device("localhost", 1, 3);
        assert!(
            ex.verify(&spki, 2, &c, &unseen, &sign(&c, &unseen))
                .is_err(),
            "without a fingerprint"
        );
        let wrong = device("evil.test", 5, 3);
        assert!(
            ex.verify(&spki, 2, &c, &wrong, &sign(&c, &wrong)).is_err(),
            "another site"
        );
        let old = Expect {
            host: "localhost:5310",
            challenge: &[8u8; 32],
        };
        assert!(
            old.verify(&spki, 2, &c, &d, &s).is_err(),
            "another challenge"
        );
    }
    /// Windows Hello often makes RSA keys. This one and its signature come from openssl, for the challenge of sevens.
    #[test]
    fn an_rsa_key_of_windows_hello_is_checked() {
        let spki = B64.decode("MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAv5BoZ9+nw+zVvvIIch9PyEqdVd7Oo+QeXqBvcCYGjnpJB3o7NSWxYj9CqOpk0rYcux6QLaP+UymLzZvL3dEro2vRo0aRjzLZ8uJGu5uOt5CcdLxU8TdbQyVy66eiIT7l37LU7WbtgmLabRyxmVnX+PgFoUuIDnnaTiVdF10HFfwJRwGwxhg1GbFxPmrZNt/U/orAUdrULB37FqSEFbRWWvCGGkAcK/WtgWPqeclj8bIoP+Sa+SECY9QlGAxP0GTdbxlNZ7Q3CyWlfJ6kMhOpP+WJBlYk1NZ6/TNGhVQIA8QgRy7s0YvX8OKoiablRqlGFUjCcAQw7TNgNoX80eXHhwIDAQAB").unwrap();
        let sig = B64.decode("HkFuCqHwTiScwHiO0RXmkGWqEypeNo2/5HZkL5lJmtp4OhxQlYAfudXYccghV3V0DJLf5AcsMrXSM/r0j/NSMy5sQXiT3j+FKCpRQKm8cf92EL74HA124ViC5f5RMGyxEXOWchpzGKYk7vntOLGzcbmaxjJxTJF/9eEwQJ6rRDSWyEDjcSLmOCzK9mAD5jux3qr8wEE1mOuYgKmwQuZRUkqg1pHHZiJz2qf92M6/zFMudS/U61knALEjm6plDdcKxk8NAqyWYV5M7dKsLza9zISMkMerFNb6ksI5H5KYWxLS18WtsimiUiJNtAxNfxttBtZgla8nJvPcQIElrlEkWQ==").unwrap();
        let ex = Expect {
            host: "localhost:5310",
            challenge: &[7u8; 32],
        };
        let c = br#"{"type":"webauthn.get","challenge":"BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc","origin":"http://localhost:5310"}"#;
        let d = device("localhost", 5, 3);
        assert_eq!(ex.verify(&spki, 2, c, &d, &sig), Ok(3));
        let mut wrong = sig.clone();
        wrong[9] ^= 1;
        assert!(ex.verify(&spki, 2, c, &d, &wrong).is_err());
        let Ok(Key::Rsa { modulus, .. }) = Key::read(&spki) else {
            panic!("no RSA key");
        };
        assert_eq!(modulus.len(), 256);
        // The key has to be in what the device reported.
        let new = String::from_utf8_lossy(c).replace("webauthn.get", "webauthn.create");
        let mut made = device("localhost", 0x45, 0);
        made.extend([0; 16]);
        made.extend([0, 2, 8, 9]);
        assert!(ex.register(new.as_bytes(), &made, &spki).is_err());
        made.extend(modulus);
        assert_eq!(
            ex.register(new.as_bytes(), &made, &spki),
            Ok((vec![8, 9], 0))
        );
        // Nothing that is cut off or longer than it says is read as a key.
        for n in 0..spki.len() {
            assert!(Key::read(&spki[..n]).is_err());
        }
        assert!(Key::read(&[&spki[..], &[0]].concat()).is_err());
    }
}
