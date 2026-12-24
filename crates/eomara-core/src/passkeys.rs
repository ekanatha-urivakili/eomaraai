//! Passkeys: Touch ID, Face ID and security keys (W3C WebAuthn, ES256, no attestation).
//!
//! The browser hands over the authenticator data and the public key in decoded form, so there is no CBOR parser here.
//! That is safe, because without attestation the key is self-declared anyway.
use crate::{
    app::S,
    auth::{Kind, User, fresh_codes, signed_in},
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
        if c["crossOrigin"] == true
            || origin.split_once("://").map(|x| x.1) != Some(&self.host.to_lowercase())
        {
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
        let point = point(key)?;
        // The decoded key must be the one that the authenticator reported.
        let cose = &data[55 + n..];
        let has = |part: &[u8]| cose.windows(32).any(|w| w == part);
        if !has(&point[1..33]) || !has(&point[33..65]) {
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
        ring::signature::UnparsedPublicKey::new(
            &ring::signature::ECDSA_P256_SHA256_ASN1,
            point(key)?,
        )
        .verify(&signed, sig)
        .map_err(|_| "bad signature")?;
        // Synced passkeys always report 0. For other keys a counter that does not grow means a copy.
        if (count != 0 || stored != 0) && count <= stored {
            return Err("the signature counter did not increase");
        }
        Ok(count)
    }
}
fn point(spki: &[u8]) -> Check<&[u8]> {
    match spki.strip_prefix(&P256) {
        Some(p) if p.len() == 65 && p[0] == 4 => Ok(p),
        _ => Err("unsupported public key"),
    }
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
pub fn count(app: &S, user: &str) -> R<i64> {
    app.db
        .int("SELECT COUNT(*) FROM passkeys WHERE user_id=?1", [user])
}
pub fn list(app: &S, user: &str) -> R<Vec<Value>> {
    app.db.rows(
        "SELECT id,name,created_at,last_used_at FROM passkeys WHERE user_id=?1 ORDER BY created_at",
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
/// Signs in with a passkey, alone or after the password. It counts as both steps, because the device checks a
/// fingerprint, a face or its passcode.
pub async fn login(State(app): State<S>, h: HeaderMap, b: Body) -> R<Response> {
    let t = app
        .limits
        .look(&b.str("ticket"), &[Kind::Code, Kind::Passkey])?;
    let no = || ApiError::new(401, "That passkey is not registered here.").code("passkey");
    let row = app
        .db
        .row(
            "SELECT id,user_id,public_key,counter FROM passkeys WHERE credential=?1",
            [b.str("credential_id")],
        )?
        .ok_or_else(no)?;
    let user = crate::llm::s(&row["user_id"]);
    if t.user.as_ref().is_some_and(|u| *u != user) {
        return Err(no());
    }
    app.limits.check(&user)?;
    let host = host_of(&h);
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
        &bytes(&b, "client_data_json")?,
        &bytes(&b, "authenticator_data")?,
        &bytes(&b, "signature")?,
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
    signed_in(&app, &user, "auth.login_passkey", &h)
}
pub async fn options(State(app): State<S>, u: User, h: HeaderMap) -> R<Json<Value>> {
    u.recent(&app)?;
    let host = need_name(&h)?;
    let (ticket, challenge) = app.limits.ticket(Some(u.id.clone()), Kind::NewPasskey);
    Ok(Json(json!({
        "ticket": ticket, "challenge": B64.encode(challenge), "rp_id": host, "algorithm": -7,
        "user_id": B64.encode(&sha(&u.id)[..32]), "user_name": u.email, "exclude": ids(&app, &u.id, &host)?,
    })))
}
pub async fn create(State(app): State<S>, u: User, h: HeaderMap, b: Body) -> R<Response> {
    u.recent(&app)?;
    let name = match b.str("name").trim() {
        "" => "Passkey".to_string(),
        n => n.to_string(),
    };
    if name.chars().count() > 60 {
        return Err(bad("The name can have up to 60 characters."));
    }
    let host = host_of(&h);
    let t = app.limits.look(&b.str("ticket"), &[Kind::NewPasskey])?;
    if t.user.as_ref() != Some(&u.id) {
        return Err(ApiError::new(401, "That took too long. Start again."));
    }
    app.limits.take(&b.str("ticket"))?;
    let key = bytes(&b, "public_key")?;
    let (id, count) = Expect {
        host: &host,
        challenge: &t.challenge,
    }
    .register(
        &bytes(&b, "client_data_json")?,
        &bytes(&b, "authenticator_data")?,
        &key,
    )
    .map_err(|why| {
        refused(why);
        bad("The answer of the passkey is not valid.")
    })?;
    if self::count(&app, &u.id)? >= MOST {
        return Err(ApiError::new(
            409,
            "There are 20 passkeys already. Remove one first.",
        ));
    }
    let made = app.db.exec("INSERT OR IGNORE INTO passkeys(id,user_id,credential,public_key,counter,host,name,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        (new_id(), &u.id, B64.encode(id), B64.encode(key), count, name_of(&host), name, now()))?;
    if made == 0 {
        return Err(ApiError::new(409, "This passkey is already registered."));
    }
    app.audit(&u.id, "auth.passkey_add", None, None, None);
    // The first second step brings recovery codes.
    let none = app.db.int(
        "SELECT COUNT(*) FROM recovery_codes WHERE user_id=?1",
        [&u.id],
    )? == 0;
    let codes = none.then(|| fresh_codes(&app, &u.id)).transpose()?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "recovery_codes": codes })),
    )
        .into_response())
}
pub async fn remove(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.recent(&app)?;
    if app.db.exec(
        "DELETE FROM passkeys WHERE id=?1 AND user_id=?2",
        (id, &u.id),
    )? == 0
    {
        return Err(gone("Passkey"));
    }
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
}
