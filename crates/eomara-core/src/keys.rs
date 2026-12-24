//! Secrets at rest. A random key file (0600) in the data folder seals provider keys, plugin tokens and authenticator secrets.
use crate::err::{R, internal};
use aes_gcm::{Aes256Gcm, KeyInit, aead::Aead};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use sha2::{Digest, Sha256};
use std::{io::Write, path::Path};

pub fn random<const N: usize>() -> [u8; N] {
    rand::random()
}
pub fn token() -> String {
    URL_SAFE_NO_PAD.encode(random::<32>())
}
pub fn sha(data: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(data.as_ref()))
}

/// Compares without telling by the time where the two differ.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (Sha256::digest(a.as_bytes()), Sha256::digest(b.as_bytes()));
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Reads a private file, or makes it with the given content, readable by its owner only.
/// Keeps other accounts of this computer out of a folder. On Windows the profile folder of the person does that already.
pub fn only_owner(_dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(_dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}
pub fn private_file(path: &Path, make: impl FnOnce() -> String) -> R<String> {
    if let Ok(s) = std::fs::read_to_string(path) {
        return Ok(s.trim().to_string());
    }
    let s = make();
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(path)?;
    f.write_all(s.as_bytes())?;
    Ok(s)
}

const KEY_FILE: &str = "secret.key";
/// This file says that the key is in the keychain.
const MOVED: &str = "secret.in-keychain";
trait Store {
    fn get(&self, account: &str) -> R<String>;
    fn set(&self, account: &str, value: &str) -> R<()>;
    fn remove(&self, account: &str);
}
/// The keychain of the person who is signed in to this Mac.
struct System;
#[cfg(target_os = "macos")]
impl Store for System {
    fn get(&self, account: &str) -> R<String> {
        use security_framework::passwords::get_generic_password as get;
        get("Eomara AI", account)
            .or_else(|_| {
                // A key from the time when this app was called EminentAI.
                let before = account.replace("/.local/share/eomara", "/.local/share/eminent");
                get("EminentAI", &before)
            })
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .ok_or_else(|| internal("The keychain did not give the key of this app. Unlock it, allow the access, and start again."))
    }
    fn set(&self, account: &str, value: &str) -> R<()> {
        security_framework::passwords::set_generic_password("Eomara AI", account, value.as_bytes())
            .map_err(internal)
    }
    fn remove(&self, account: &str) {
        let _ = security_framework::passwords::delete_generic_password("Eomara AI", account);
    }
}
#[cfg(not(target_os = "macos"))]
impl Store for System {
    fn get(&self, _: &str) -> R<String> {
        Err(internal("This computer has no keychain."))
    }
    fn set(&self, _: &str, _: &str) -> R<()> {
        Err(internal("This computer has no keychain."))
    }
    fn remove(&self, _: &str) {}
}
/// Each data folder has a key of its own.
fn account(data: &Path) -> String {
    let p = crate::tools::real(data).unwrap_or_else(|_| data.into());
    format!("secret.key of {}", p.display())
}
/// Moves the key between its file and the keychain. The old place is emptied only after the new one gave the key back.
pub fn move_key(data: &Path, to_keychain: bool) -> R<()> {
    move_with(data, to_keychain, &System)
}
fn move_with(data: &Path, to_keychain: bool, store: &dyn Store) -> R<()> {
    let (file, mark, name) = (data.join(KEY_FILE), data.join(MOVED), account(data));
    if to_keychain {
        if !file.exists() {
            return Err(crate::err::bad(if mark.exists() {
                "The key is in the keychain already."
            } else {
                "There is no key yet. Start the engine once first."
            }));
        }
        let key = private_file(&file, String::new)?;
        store.set(&name, &key)?;
        if store.get(&name)? != key {
            return Err(internal(
                "The keychain did not keep the key. Nothing was changed.",
            ));
        }
        private_file(&mark, || {
            "The key of this folder is in the macOS keychain.".into()
        })?;
        std::fs::remove_file(&file)?;
    } else {
        if file.exists() {
            return Err(crate::err::bad("The key is in its file already."));
        }
        let key = store.get(&name)?;
        if private_file(&file, || key.clone())? != key {
            return Err(internal("The file could not be written."));
        }
        let _ = std::fs::remove_file(&mark);
        store.remove(&name);
    }
    Ok(())
}

pub struct SealBox(Aes256Gcm);
impl SealBox {
    pub fn open(data: &Path) -> R<Self> {
        Self::open_with(data, &System)
    }
    fn open_with(data: &Path, store: &dyn Store) -> R<Self> {
        let file = data.join(KEY_FILE);
        let text = if !file.exists() && data.join(MOVED).exists() {
            // Never make a new key here: everything that was sealed with the old one would be lost.
            store.get(&account(data))?
        } else {
            private_file(&file, || hex::encode(random::<32>()))?
        };
        let raw = hex::decode(text).map_err(internal)?;
        Ok(Self(Aes256Gcm::new_from_slice(&raw).map_err(internal)?))
    }
    pub fn random() -> Self {
        Self(Aes256Gcm::new_from_slice(&random::<32>()).expect("32 bytes"))
    }
    pub fn seal(&self, plain: &str) -> R<String> {
        let nonce = random::<12>();
        let mut out = nonce.to_vec();
        out.extend(
            self.0
                .encrypt(&nonce.into(), plain.as_bytes())
                .map_err(internal)?,
        );
        Ok(STANDARD.encode(out))
    }
    pub fn unseal(&self, boxed: &str) -> R<String> {
        let raw = STANDARD.decode(boxed).map_err(internal)?;
        if raw.len() < 12 {
            return Err(internal("sealed value is too short"));
        }
        let nonce: [u8; 12] = raw[..12].try_into().map_err(internal)?;
        let plain = self
            .0
            .decrypt(&nonce.into(), &raw[12..])
            .map_err(internal)?;
        String::from_utf8(plain).map_err(internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::Mutex};
    /// Stands in for the keychain, so that tests never touch the real one.
    #[derive(Default)]
    struct Fake(Mutex<HashMap<String, String>>, bool);
    impl Store for Fake {
        fn get(&self, a: &str) -> R<String> {
            self.0
                .lock()
                .unwrap()
                .get(a)
                .cloned()
                .ok_or_else(|| internal("none"))
        }
        fn set(&self, a: &str, v: &str) -> R<()> {
            let v = if self.1 { "damaged" } else { v };
            self.0.lock().unwrap().insert(a.into(), v.into());
            Ok(())
        }
        fn remove(&self, a: &str) {
            self.0.lock().unwrap().remove(a);
        }
    }
    #[test]
    fn the_key_moves_and_nothing_is_lost() {
        let d = std::env::temp_dir().join(format!("eomara-key-{}", token()));
        std::fs::create_dir_all(&d).unwrap();
        let k = Fake::default();
        assert!(move_with(&d, true, &k).is_err(), "no key yet");
        let sealed = SealBox::open_with(&d, &k)
            .unwrap()
            .seal("a secret")
            .unwrap();
        let reads = |k: &Fake| SealBox::open_with(&d, k).and_then(|b| b.unseal(&sealed));
        assert!(move_with(&d, true, &Fake(Default::default(), true)).is_err());
        assert_eq!(
            reads(&k).unwrap(),
            "a secret",
            "a failed move changes nothing"
        );
        move_with(&d, true, &k).unwrap();
        assert!(!d.join(KEY_FILE).exists());
        assert_eq!(reads(&k).unwrap(), "a secret");
        assert!(
            reads(&Fake::default()).is_err() && !d.join(KEY_FILE).exists(),
            "a locked keychain must not lead to a new key"
        );
        move_with(&d, false, &k).unwrap();
        assert_eq!(reads(&Fake::default()).unwrap(), "a secret");
        assert!(k.0.lock().unwrap().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
