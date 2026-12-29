//! SQLite storage: one connection behind a lock, in WAL mode. Queries are short, so the lock is held briefly.
//!
//! `rows` turns a row into JSON by its column names. A suffix on the name says how:
//! `x!b` is a boolean, `x!j` holds JSON, `x!o` is left out when it is null, and `x!jo` is JSON that is left out when it is null.
use crate::err::R;
use rusqlite::{Connection, OptionalExtension, Params, Row, Transaction, types::ValueRef};
use serde_json::{Map, Value, json};
use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
};

pub struct Db {
    conn: Mutex<Connection>,
}

/// Each entry runs once, in order. Never change an entry that has shipped: add another one.
const MIGRATIONS: &[&str] = &[
    include_str!("../data/schema_1.sql"),
    include_str!("../data/schema_2.sql"),
    include_str!("../data/schema_3.sql"),
    include_str!("../data/schema_4.sql"),
    include_str!("../data/schema_5.sql"),
    include_str!("../data/schema_6.sql"),
    include_str!("../data/schema_7.sql"),
    include_str!("../data/schema_8.sql"),
    include_str!("../data/schema_9.sql"),
    include_str!("../data/schema_10.sql"),
    include_str!("../data/schema_11.sql"),
    include_str!("../data/schema_12.sql"),
    include_str!("../data/schema_13.sql"),
    include_str!("../data/schema_14.sql"),
    include_str!("../data/schema_15.sql"),
    include_str!("../data/schema_16.sql"),
    include_str!("../data/schema_17.sql"),
    include_str!("../data/schema_18.sql"),
    include_str!("../data/schema_19.sql"),
    include_str!("../data/schema_20.sql"),
    include_str!("../data/schema_21.sql"),
    include_str!("../data/schema_22.sql"),
    include_str!("../data/schema_23.sql"),
    include_str!("../data/schema_24.sql"),
];

/// Whether the pages of a database file fit together. The file is only read.
pub fn healthy(file: &std::path::Path) -> bool {
    Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|c| c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)))
        .is_ok_and(|x| x == "ok")
}

/// The copies of projects that something in a database names. The file is only read, and only the tables that it has.
pub fn copies_in_use(file: &std::path::Path) -> R<Vec<String>> {
    let c = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut out = vec![];
    for t in ["runs", "teams", "cards", "missions"] {
        let there: i64 = c.query_row(
            "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name='worktree'",
            [t],
            |r| r.get(0),
        )?;
        if there > 0 {
            let mut q = c.prepare(&format!(
                "SELECT DISTINCT worktree FROM {t} WHERE worktree IS NOT NULL"
            ))?;
            for p in q.query_map([], |r| r.get::<_, String>(0))? {
                out.push(p?);
            }
        }
    }
    Ok(out)
}

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
pub fn after(seconds: i64) -> String {
    (chrono::Utc::now() + chrono::Duration::seconds(seconds))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
/// A time as the clock of this computer shows it.
pub fn clock(time: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(time).map_or_else(
        |_| String::new(),
        |d| {
            d.with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string()
        },
    )
}
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

pub fn to_json(row: &Row) -> rusqlite::Result<Value> {
    let mut out = Map::new();
    for i in 0..row.as_ref().column_count() {
        let full = row.as_ref().column_name(i)?;
        let (name, kind) = full.split_once('!').unwrap_or((full, ""));
        let v = match row.get_ref(i)? {
            ValueRef::Null => Value::Null,
            ValueRef::Integer(n) if kind == "b" => json!(n != 0),
            ValueRef::Integer(n) => json!(n),
            ValueRef::Real(n) => json!(n),
            ValueRef::Text(t) => {
                let t = String::from_utf8_lossy(t);
                if kind.starts_with('j') {
                    serde_json::from_str(&t).unwrap_or(Value::Null)
                } else {
                    json!(t)
                }
            }
            ValueRef::Blob(_) => Value::Null,
        };
        if v.is_null() && kind.ends_with('o') {
            continue;
        }
        out.insert(name.to_string(), v);
    }
    Ok(Value::Object(out))
}

impl Db {
    pub fn open(path: &Path) -> R<Self> {
        Self::prepare(Connection::open(path)?)
    }
    pub fn memory() -> R<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut conn: Connection) -> R<Self> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA secure_delete=ON;")?;
        let done: usize =
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(done) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn rows(&self, sql: &str, p: impl Params) -> R<Vec<Value>> {
        rows(&self.lock(), sql, p)
    }
    pub fn row(&self, sql: &str, p: impl Params) -> R<Option<Value>> {
        Ok(self.rows(sql, p)?.into_iter().next())
    }
    pub fn exec(&self, sql: &str, p: impl Params) -> R<usize> {
        Ok(self.lock().prepare_cached(sql)?.execute(p)?)
    }
    pub fn int(&self, sql: &str, p: impl Params) -> R<i64> {
        Ok(self
            .lock()
            .query_row(sql, p, |r| r.get::<_, Option<i64>>(0))
            .optional()?
            .flatten()
            .unwrap_or(0))
    }
    pub fn text(&self, sql: &str, p: impl Params) -> R<Option<String>> {
        Ok(self
            .lock()
            .query_row(sql, p, |r| r.get::<_, Option<String>>(0))
            .optional()?
            .flatten())
    }
    /// Runs all of it or none of it.
    pub fn tx<T>(&self, f: impl FnOnce(&Transaction) -> R<T>) -> R<T> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }
}
pub fn rows(conn: &Connection, sql: &str, p: impl Params) -> R<Vec<Value>> {
    let mut st = conn.prepare_cached(sql)?;
    let list = st.query_map(p, to_json)?.collect::<Result<Vec<_>, _>>()?;
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_reviews_start_with_zero_counted_tokens() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..22] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 22).unwrap();
        conn.execute_batch(
            "INSERT INTO users(id,email,password_hash,is_admin,created_at) VALUES('u','a@example.test','x',1,'2026');
             INSERT INTO folders(id,user_id,path,name,access,created_at) VALUES('f','u','project','Project','read','2026');
             INSERT INTO reviews(id,user_id,folder_id,mode,model,status,summary,created_at)
             VALUES('r','u','f','working','m','done','Kept review','2026');",
        )
        .unwrap();
        let db = Db::prepare(conn).unwrap();
        assert_eq!(
            db.row("SELECT summary,tokens_used FROM reviews WHERE id='r'", [])
                .unwrap(),
            Some(json!({ "summary": "Kept review", "tokens_used": 0 }))
        );
    }

    #[test]
    fn tasks_from_before_the_origin_stay_as_they_are() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..20] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 20).unwrap();
        conn.execute_batch("INSERT INTO users(id,email,password_hash,is_admin,created_at) VALUES('u','a@example.test','x',1,'2026');
            INSERT INTO runs(id,user_id,agent,model,goal,state,created_at,updated_at) VALUES('r','u','engineer','m','Old goal','done','2026','2026');").unwrap();
        let db = Db::prepare(conn).unwrap();
        let r = db
            .row("SELECT goal,origin AS \"origin!o\" FROM runs", ())
            .unwrap();
        assert_eq!(r.unwrap(), serde_json::json!({ "goal": "Old goal" }));
        assert_eq!(
            db.int("PRAGMA user_version", ()).unwrap(),
            MIGRATIONS.len() as i64
        );
    }
    #[test]
    fn findings_from_before_side_default_to_new() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..23] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 23).unwrap();
        conn.execute_batch("INSERT INTO users(id,email,password_hash,is_admin,created_at) VALUES('u','a@example.test','x',1,'2026');
            INSERT INTO teams(id,user_id,folder,repo,kind,name,goal,state,created_at,updated_at) VALUES('t','u','/p','/p/.git','review','R','G','finished','2026','2026');
            INSERT INTO review_batches(id,team_id,source,base_tree,target_tree,preset,model,state,created_at) VALUES('b','t','HEAD','a','b','quick','m','finished','2026');
            INSERT INTO review_passes(id,batch_id,pass,n,state,created_at) VALUES('p','b','code',1,'findings','2026');
            INSERT INTO review_findings(id,batch_id,pass_id,severity,title,claim,path,line,quote,created_at) VALUES('f','b','p','high','T','C','a.rs',3,'x','2026');").unwrap();
        let db = Db::prepare(conn).unwrap();
        let r = db
            .row("SELECT id,side FROM review_findings WHERE id='f'", ())
            .unwrap()
            .unwrap();
        assert_eq!(r, serde_json::json!({ "id": "f", "side": "new" }));
    }
}
