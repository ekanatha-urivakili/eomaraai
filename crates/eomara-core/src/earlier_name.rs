//! This app was called EminentAI until December 2026. Its data moves to the folder of the new name once, before the engine opens it.
use crate::err::{R, bad, internal};
use rusqlite::Connection;
use std::path::Path;

const OLD_DB: &str = "eminent.db";
const DB: &str = "eomara.db";

/// Moves the data to the place that is used now. A person who chose a folder keeps it.
pub fn adopt() -> R<()> {
    let home = crate::app::home();
    adopt_from(
        &home.join(".local/share/eminent"),
        &crate::app::default_data(),
    )
}
/// The database goes last. So a move that was cut off is taken up again at the next start, and no empty database is made in its place.
fn adopt_from(old: &Path, new: &Path) -> R<()> {
    let db = old.join(OLD_DB);
    if !db.exists() || new.join(DB).exists() {
        return Ok(());
    }
    {
        let c = Connection::open(&db).map_err(internal)?;
        // This brings everything into one file. It fails when another program has the database open.
        let mode = c.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get::<_, String>(0));
        if !mode.is_ok_and(|m| m == "delete") {
            return Err(bad(
                "An engine of the earlier version still runs and uses your data. Stop it, then start again.",
            ));
        }
    }
    if ["-wal", "-shm"]
        .iter()
        .any(|x| old.join(format!("{OLD_DB}{x}")).exists())
    {
        return Err(internal(
            "the database of the earlier version is not closed",
        ));
    }
    std::fs::create_dir_all(new)?;
    #[cfg(unix)]
    std::fs::set_permissions(new, std::fs::metadata(old)?.permissions())?;
    let mine = |n: &str| matches!(n, "engine.log" | "keys.env" | ".DS_Store" | OLD_DB);
    let files: Vec<_> = std::fs::read_dir(old)?.collect::<Result<_, _>>()?;
    for f in &files {
        let n = f.file_name();
        if !mine(&n.to_string_lossy()) && new.join(&n).exists() {
            return Err(bad(format!(
                "Both {} and {} hold data. Nothing was moved.",
                old.display(),
                new.display()
            )));
        }
    }
    if old.join("keys.env").exists() {
        let read = |p: &Path| std::fs::read_to_string(p.join("keys.env")).unwrap_or_default();
        let to = new.join("keys.env");
        if !to.exists() {
            std::fs::rename(old.join("keys.env"), &to)?; // it keeps its permissions
        } else {
            let (have, more) = (read(new), read(old));
            let name = |l: &str| settings(l).split('=').next().unwrap_or("").to_string();
            let add: Vec<&str> = more
                .lines()
                .filter(|l| !have.lines().any(|h| name(h) == name(l)))
                .collect();
            std::fs::write(&to, format!("{}\n{}\n", have.trim_end(), add.join("\n")))?;
            std::fs::remove_file(old.join("keys.env"))?;
        }
    }
    let keys = new.join("keys.env");
    if let Ok(text) = std::fs::read_to_string(&keys) {
        std::fs::write(&keys, settings(&text))?;
    }
    for f in &files {
        let n = f.file_name();
        if !mine(&n.to_string_lossy()) {
            std::fs::rename(f.path(), new.join(&n))?;
        }
    }
    std::fs::rename(&db, new.join(DB))?;
    for n in ["engine.log", ".DS_Store"] {
        let _ = std::fs::remove_file(old.join(n));
    }
    let _ = std::fs::remove_dir(old); // only an empty one
    Ok(())
}
/// The settings with the names of today.
fn settings(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for l in text.split_inclusive('\n') {
        let bare = l.trim_start().trim_start_matches("export ");
        match bare.strip_prefix("EMINENT_") {
            Some(rest) => {
                out.push_str("EOMARA_");
                out.push_str(rest);
            }
            None => out.push_str(l),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place() -> (std::path::PathBuf, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("eomara-name-{}", crate::db::new_id()));
        std::fs::create_dir_all(d.join("old/tls")).unwrap();
        std::fs::write(d.join("old/secret.key"), "k").unwrap();
        std::fs::write(d.join("old/tls/ca.crt"), "c").unwrap();
        std::fs::write(d.join("old/engine.log"), "l").unwrap();
        std::fs::write(
            d.join("old/keys.env"),
            "# mine\nEMINENT_LAN_URL=https://a.local:1\nOPENAI_API_KEY=EMINENT_x\n",
        )
        .unwrap();
        let c = Connection::open(d.join("old").join(OLD_DB)).unwrap();
        c.execute_batch(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES('kept');",
        )
        .unwrap();
        (d.join("old"), d.join("new"))
    }
    #[test]
    fn everything_moves_once() {
        let (old, new) = place();
        // The desktop app makes the new folder and its log before the engine starts.
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("engine.log"), "new").unwrap();
        adopt_from(&old, &new).unwrap();
        assert!(!old.exists());
        assert_eq!(
            std::fs::read_to_string(new.join("secret.key")).unwrap(),
            "k"
        );
        assert!(new.join("tls/ca.crt").exists());
        assert_eq!(
            std::fs::read_to_string(new.join("keys.env")).unwrap(),
            "# mine\nEOMARA_LAN_URL=https://a.local:1\nOPENAI_API_KEY=EMINENT_x\n"
        );
        let x: String = Connection::open(new.join(DB))
            .unwrap()
            .query_row("SELECT x FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(x, "kept");
        adopt_from(&old, &new).unwrap();
        std::fs::remove_dir_all(new.parent().unwrap()).unwrap();
    }
    #[test]
    fn an_open_database_and_other_data_are_left_alone() {
        let (old, new) = place();
        let c = Connection::open(old.join(OLD_DB)).unwrap();
        c.query_row("SELECT count(*) FROM t", [], |r| r.get::<_, i64>(0))
            .unwrap();
        assert!(adopt_from(&old, &new).is_err());
        assert!(old.join("secret.key").exists() && !new.exists());
        drop(c);
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("secret.key"), "another").unwrap();
        assert!(adopt_from(&old, &new).is_err());
        assert!(old.join(OLD_DB).exists() && old.join("keys.env").exists());
        std::fs::remove_file(new.join("secret.key")).unwrap();
        // A setting that was made under the new name wins.
        std::fs::write(new.join("keys.env"), "EOMARA_LAN_URL=https://b.local:2\n").unwrap();
        adopt_from(&old, &new).unwrap();
        let k = std::fs::read_to_string(new.join("keys.env")).unwrap();
        assert!(k.contains("b.local") && !k.contains("a.local") && k.contains("OPENAI"));
        std::fs::remove_dir_all(new.parent().unwrap()).unwrap();
    }
}
