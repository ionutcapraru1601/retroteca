//! Conturi, rafturi, fișierele utilizatorilor și mesajele BBS, într-o bază SQLite.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use retroteca_core::{diary::Note, model::*};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

pub const SESSION_DAYS: u64 = 30;
/// Câte partide ține minte jurnalul unui cont.
const PLAYS: i64 = 5000;
const NOTES: i64 = 4_000_000;

pub struct Store {
    db: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub admin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Msg {
    pub id: i64,
    pub author: String,
    pub subject: String,
    pub body: String,
    pub at: u64,
}

#[derive(Debug, Clone)]
pub struct Member {
    pub id: i64,
    pub name: String,
    pub about: String,
    pub computer: String,
    pub calls: u64,
    pub seen: u64,
    pub created: u64,
    pub posts: u64,
    pub banned: bool,
}

const MEMBER: &str = "SELECT id, name, about, computer, calls, seen, created, (SELECT COUNT(*) FROM msgs WHERE user=users.id), banned FROM users";

fn member(r: &rusqlite::Row) -> rusqlite::Result<Member> {
    Ok(Member { id: r.get(0)?, name: r.get(1)?, about: r.get(2)?, computer: r.get(3)?, calls: r.get(4)?, seen: r.get(5)?, created: r.get(6)?, posts: r.get(7)?, banned: r.get(8)? })
}

#[derive(Debug, Clone)]
pub struct Mail {
    pub id: i64,
    pub who: String,
    pub subject: String,
    pub body: String,
    pub at: u64,
    pub read: bool,
}

#[derive(Debug, Clone)]
pub struct Poll {
    pub id: i64,
    pub author: String,
    pub question: String,
    pub options: Vec<String>,
    pub votes: Vec<u64>,
    pub mine: Option<usize>,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn random(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("generatorul de numere aleatoare al sistemului");
    b
}

fn sha(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}

/// Argon2id cu parametrii impliciți ai bibliotecii (19 MB, 2 treceri).
pub fn hash(pass: &str) -> Result<String> {
    let salt = SaltString::encode_b64(&random(16)).or_else(|e| err("internal", e))?;
    Argon2::default().hash_password(pass.as_bytes(), &salt).map(|h| h.to_string()).or_else(|e| err("internal", e))
}

pub fn verify(pass: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(pass.as_bytes(), &h).is_ok())
}

pub fn good_name(n: &str) -> bool {
    (3..=20).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn sql<T>(r: rusqlite::Result<T>) -> Result<T> {
    r.or_else(|e| {
        eprintln!("SQLite: {e}");
        err("internal", "")
    })
}

impl Store {
    pub fn open(p: &Path) -> Result<Store> {
        let c = sql(Connection::open(p))?;
        sql(c.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;
             CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE, pass TEXT, code TEXT, sso TEXT UNIQUE, created INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS sessions(token TEXT PRIMARY KEY, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, expires INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS shelf(user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, item TEXT NOT NULL, added INTEGER NOT NULL, PRIMARY KEY(user, item));
             CREATE TABLE IF NOT EXISTS files(id TEXT PRIMARY KEY, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, title TEXT NOT NULL, size INTEGER NOT NULL, added INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS files_user ON files(user);
             CREATE TABLE IF NOT EXISTS msgs(id INTEGER PRIMARY KEY, board INTEGER NOT NULL, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, subject TEXT NOT NULL, body TEXT NOT NULL, at INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS msgs_board ON msgs(board, id);
             CREATE TABLE IF NOT EXISTS used(sig TEXT PRIMARY KEY, expires INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS salts(day INTEGER PRIMARY KEY, salt BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS visits(day INTEGER NOT NULL, who BLOB NOT NULL, PRIMARY KEY(day, who)) WITHOUT ROWID;",
        ))?;
        // Ce a apărut odată cu BBS-ul complet.
        if sql(c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)))? < 1 {
            sql(c.execute_batch(
                "BEGIN;
                 ALTER TABLE users ADD COLUMN about TEXT NOT NULL DEFAULT '';
                 ALTER TABLE users ADD COLUMN computer TEXT NOT NULL DEFAULT '';
                 ALTER TABLE users ADD COLUMN calls INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE users ADD COLUMN seen INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE users ADD COLUMN banned INTEGER NOT NULL DEFAULT 0;
                 CREATE TABLE mail(id INTEGER PRIMARY KEY, src INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, dst INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, subject TEXT NOT NULL, body TEXT NOT NULL, at INTEGER NOT NULL, read INTEGER NOT NULL DEFAULT 0, gone_src INTEGER NOT NULL DEFAULT 0, gone_dst INTEGER NOT NULL DEFAULT 0);
                 CREATE INDEX mail_dst ON mail(dst, id);
                 CREATE INDEX mail_src ON mail(src, id);
                 CREATE TABLE wall(id INTEGER PRIMARY KEY, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, text TEXT NOT NULL, color INTEGER NOT NULL, at INTEGER NOT NULL);
                 CREATE TABLE polls(id INTEGER PRIMARY KEY, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, question TEXT NOT NULL, options TEXT NOT NULL, at INTEGER NOT NULL);
                 CREATE TABLE votes(poll INTEGER NOT NULL REFERENCES polls(id) ON DELETE CASCADE, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, choice INTEGER NOT NULL, PRIMARY KEY(poll, user));
                 CREATE TABLE scores(game TEXT NOT NULL, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, score INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(game, user));
                 CREATE TABLE marks(user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, board INTEGER NOT NULL, last INTEGER NOT NULL, PRIMARY KEY(user, board));
                 CREATE TABLE counts(key TEXT PRIMARY KEY, n INTEGER NOT NULL);
                 PRAGMA user_version=1;
                 COMMIT;",
            ))?;
        }
        // Salvările din jocuri, provocarea săptămânii și amprenta fișierelor, după care aplicația își recunoaște titlurile.
        if sql(c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)))? < 2 {
            sql(c.execute_batch(
                "BEGIN;
                 CREATE TABLE saves(user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, key TEXT NOT NULL, at INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY(user, key));
                 CREATE TABLE weekly(game TEXT NOT NULL, week INTEGER NOT NULL, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, score INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(game, week, user));
                 ALTER TABLE files ADD COLUMN sha TEXT NOT NULL DEFAULT '';
                 PRAGMA user_version=2;
                 COMMIT;",
            ))?;
        }
        // Jurnalul fiecăruia: favorite, stare, notă, însemnări și timpul jucat.
        if sql(c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)))? < 3 {
            sql(c.execute_batch(
                "BEGIN;
                 CREATE TABLE notes(user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, item TEXT NOT NULL, fav INTEGER NOT NULL, state TEXT NOT NULL, stars INTEGER NOT NULL, text TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(user, item));
                 CREATE TABLE plays(user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, item TEXT NOT NULL, at INTEGER NOT NULL, secs INTEGER NOT NULL, PRIMARY KEY(user, item, at));
                 PRAGMA user_version=3;
                 COMMIT;",
            ))?;
        }
        // Codurile și ghidurile fiecăruia, ca JSON, lângă însemnările lui.
        if sql(c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)))? < 4 {
            sql(c.execute_batch(
                "BEGIN;
                 ALTER TABLE notes ADD COLUMN extra TEXT NOT NULL DEFAULT '';
                 PRAGMA user_version=4;
                 COMMIT;",
            ))?;
        }
        Ok(Store { db: Mutex::new(c) })
    }

    fn c(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---------- Conturi ----------

    pub fn create(&self, name: &str, pass: Option<&str>, code: Option<&str>) -> Result<i64> {
        if !good_name(name) {
            return err("bad_name", "");
        }
        let c = self.c();
        match c.execute("INSERT INTO users(name, pass, code, created) VALUES(?,?,?,?)", params![name, pass, code, now()]) {
            Ok(_) => Ok(c.last_insert_rowid()),
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => err("name_taken", ""),
            Err(e) => sql(Err(e)),
        }
    }

    /// (id, nume, hash-ul parolei, hash-ul codului BBS). Un cont făcut pe BBS intră pe site cu același cod.
    #[allow(clippy::type_complexity)]
    pub fn secrets(&self, name: &str) -> Result<Option<(i64, String, Option<String>, Option<String>)>> {
        sql(self.c().query_row("SELECT id, name, COALESCE(pass, CASE WHEN sso IS NULL THEN code END), code FROM users WHERE name=? AND banned=0", [name], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional())
    }

    pub fn set_pass(&self, user: i64, hash: &str) -> Result<()> {
        sql(self.c().execute("UPDATE users SET pass=? WHERE id=?", params![hash, user])).map(|_| ())
    }

    pub fn set_code(&self, user: i64, hash: &str) -> Result<()> {
        sql(self.c().execute("UPDATE users SET code=? WHERE id=?", params![hash, user])).map(|_| ())
    }

    pub fn delete_user(&self, user: i64) -> Result<()> {
        sql(self.c().execute("DELETE FROM users WHERE id=?", [user])).map(|_| ())
    }

    /// Contul legat de un cont de pe alt site (retrolab.ro). Un nume deja luat primește un sufix.
    pub fn sso_user(&self, ext: &str, name: &str) -> Result<i64> {
        if let Some(id) = sql(self.c().query_row("SELECT id FROM users WHERE sso=?", [ext], |r| r.get(0)).optional())? {
            return Ok(id);
        }
        let mut base: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(16).collect();
        while base.len() < 3 {
            base.push('_');
        }
        for n in 0..1000 {
            let try_ = if n == 0 { base.clone() } else { format!("{base}{}", n + 1) };
            match self.create(&try_, None, None) {
                Ok(id) => {
                    sql(self.c().execute("UPDATE users SET sso=? WHERE id=?", params![ext, id]))?;
                    return Ok(id);
                }
                Err(e) if e.code == "name_taken" => continue,
                Err(e) => return Err(e),
            }
        }
        err("name_taken", "")
    }

    /// O semnătură SSO este bună o singură dată.
    pub fn use_once(&self, sig: &str, expires: u64) -> Result<bool> {
        let c = self.c();
        sql(c.execute("DELETE FROM used WHERE expires < ?", [now()]))?;
        sql(c.execute("INSERT OR IGNORE INTO used(sig, expires) VALUES(?,?)", params![sig, expires])).map(|n| n == 1)
    }

    pub fn open_session(&self, user: i64) -> Result<String> {
        let token = hex(&random(32));
        let c = self.c();
        sql(c.execute("DELETE FROM sessions WHERE expires < ?", [now()]))?;
        sql(c.execute("INSERT INTO sessions(token, user, expires) VALUES(?,?,?)", params![sha(&token), user, now() + SESSION_DAYS * 86400]))?;
        Ok(token)
    }

    pub fn session(&self, token: &str) -> Result<Option<(i64, String)>> {
        // O sesiune folosită nu expiră: aplicația de desktop rămâne legată de cont.
        sql(self.c().execute("UPDATE sessions SET expires=?1 WHERE token=?2 AND expires BETWEEN ?3 AND ?4", params![now() + SESSION_DAYS * 86400, sha(token), now(), now() + SESSION_DAYS * 43200]))?;
        sql(self
            .c()
            .query_row("SELECT u.id, u.name FROM sessions s JOIN users u ON u.id=s.user WHERE s.token=? AND s.expires>? AND u.banned=0", params![sha(token), now()], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional())
    }

    pub fn close_session(&self, token: &str) -> Result<()> {
        sql(self.c().execute("DELETE FROM sessions WHERE token=?", [sha(token)])).map(|_| ())
    }

    /// După schimbarea parolei rămâne deschisă numai sesiunea curentă.
    pub fn close_others(&self, user: i64, token: &str) -> Result<()> {
        sql(self.c().execute("DELETE FROM sessions WHERE user=? AND token<>?", params![user, sha(token)])).map(|_| ())
    }

    // ---------- Raft ----------

    pub fn shelf(&self, user: i64) -> Result<Vec<String>> {
        let c = self.c();
        let mut q = sql(c.prepare("SELECT item FROM shelf WHERE user=? ORDER BY added DESC"))?;
        let v = sql(q.query_map([user], |r| r.get(0)).and_then(|r| r.collect()));
        v
    }

    pub fn shelf_set(&self, user: i64, item: &str, on: bool) -> Result<()> {
        let c = self.c();
        if on {
            sql(c.execute("INSERT OR IGNORE INTO shelf(user, item, added) VALUES(?,?,?)", params![user, item, now()]))?;
        } else {
            sql(c.execute("DELETE FROM shelf WHERE user=? AND item=?", params![user, item]))?;
        }
        Ok(())
    }

    /// Adaugă fișierul numai dacă încape în spațiul contului.
    pub fn file_add(&self, user: i64, t: &Title, size: u64, sha: &str, quota: u64) -> Result<()> {
        let c = self.c();
        let n = sql(c.execute(
            "INSERT INTO files(id, user, title, size, added, sha) SELECT ?1,?2,?3,?4,?5,?7 WHERE (SELECT COALESCE(SUM(size),0) FROM files WHERE user=?2) + (SELECT COALESCE(SUM(LENGTH(data)),0) FROM saves WHERE user=?2) + ?4 <= ?6",
            params![t.id, user, serde_json::to_string(t)?, size, now(), quota, sha],
        ))?;
        if n == 0 { err("quota", "") } else { Ok(()) }
    }

    /// Amprentele fișierelor unui cont: (id, sha256).
    pub fn prints(&self, user: i64) -> Result<std::collections::HashMap<String, String>> {
        Ok(self.rows("SELECT id, sha FROM files WHERE user=?", [user], |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect())
    }

    pub fn files(&self, user: i64) -> Result<Vec<Title>> {
        let c = self.c();
        let mut q = sql(c.prepare("SELECT title FROM files WHERE user=? ORDER BY added DESC"))?;
        let v: Vec<String> = sql(q.query_map([user], |r| r.get(0)).and_then(|r| r.collect()))?;
        Ok(v.iter().filter_map(|t| serde_json::from_str(t).ok()).collect())
    }

    /// Un fișier este văzut numai de cel care l-a încărcat.
    pub fn file(&self, user: i64, id: &str) -> Result<Option<Title>> {
        let t: Option<String> = sql(self.c().query_row("SELECT title FROM files WHERE id=? AND user=?", params![id, user], |r| r.get(0)).optional())?;
        Ok(t.and_then(|t| serde_json::from_str(&t).ok()))
    }

    pub fn file_delete(&self, user: i64, id: &str) -> Result<bool> {
        sql(self.c().execute("DELETE FROM files WHERE id=? AND user=?", params![id, user])).map(|n| n == 1)
    }

    pub fn used(&self, user: i64) -> Result<u64> {
        sql(self.c().query_row("SELECT (SELECT COALESCE(SUM(size),0) FROM files WHERE user=?1) + (SELECT COALESCE(SUM(LENGTH(data)),0) FROM saves WHERE user=?1)", [user], |r| r.get(0)))
    }

    // ---------- Salvările din jocuri ----------

    /// Una de fiecare joc; intră în spațiul contului.
    pub fn save_put(&self, user: i64, key: &str, at: u64, data: &[u8], quota: u64) -> Result<()> {
        let n = sql(self.c().execute(
            "INSERT INTO saves(user, key, at, data) SELECT ?1,?2,?3,?4 WHERE (SELECT COALESCE(SUM(size),0) FROM files WHERE user=?1) + (SELECT COALESCE(SUM(LENGTH(data)),0) FROM saves WHERE user=?1 AND key<>?2) + LENGTH(?4) <= ?5
             ON CONFLICT(user, key) DO UPDATE SET at=excluded.at, data=excluded.data",
            params![user, key, at, data, quota],
        ))?;
        if n == 0 { err("quota", "") } else { Ok(()) }
    }

    pub fn save_get(&self, user: i64, key: &str) -> Result<Option<Vec<u8>>> {
        sql(self.c().query_row("SELECT data FROM saves WHERE user=? AND key=?", params![user, key], |r| r.get(0)).optional())
    }

    // ---------- Jurnal ----------

    pub fn notes(&self, user: i64) -> Result<HashMap<String, Note>> {
        let own = |r: &rusqlite::Row| {
            let (cheats, guides) = serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default();
            Ok((r.get(0)?, Note { fav: r.get(1)?, state: r.get(2)?, stars: r.get(3)?, text: r.get(4)?, at: r.get(5)?, cheats, guides }))
        };
        Ok(self.rows("SELECT item, fav, state, stars, text, at, extra FROM notes WHERE user=?", [user], own)?.into_iter().collect())
    }

    /// Secunde și partide, pentru fiecare titlu.
    pub fn time(&self, user: i64) -> Result<HashMap<String, (u64, u64)>> {
        Ok(self.rows("SELECT item, SUM(secs), COUNT(*) FROM plays WHERE user=? GROUP BY item", [user], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.into_iter().collect())
    }

    /// Cele mai noi partide: (titlul, începutul, secunde).
    pub fn plays(&self, user: i64, n: i64) -> Result<Vec<(String, u64, u64)>> {
        self.rows("SELECT item, at, secs FROM plays WHERE user=? ORDER BY at DESC LIMIT ?", params![user, n], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    }

    /// Scrie totul sau nimic. Partida în curs vine de mai multe ori, cu timpul ei crescut.
    pub fn diary_put(&self, user: i64, notes: &[(String, Note)], log: &[(String, u64, u64)]) -> Result<()> {
        let c = self.c();
        let t = sql(c.unchecked_transaction())?;
        for (id, n) in notes {
            let extra = if n.cheats.is_empty() && n.guides.is_empty() { String::new() } else { serde_json::to_string(&(&n.cheats, &n.guides))? };
            sql(t.execute("INSERT OR REPLACE INTO notes(user, item, fav, state, stars, text, at, extra) VALUES(?,?,?,?,?,?,?,?)", params![user, id, n.fav, n.state, n.stars, n.text, n.at, extra]))?;
        }
        // Câte însemnări, coduri și ghiduri încap într-un cont; la depășire nu se scrie nimic.
        if !notes.is_empty() && sql(t.query_row("SELECT COALESCE(SUM(LENGTH(text) + LENGTH(extra)), 0) FROM notes WHERE user=?", [user], |r| r.get::<_, i64>(0)))? > NOTES {
            return err("too_big", "notes");
        }
        for (id, at, secs) in log {
            sql(t.execute("INSERT INTO plays(user, item, at, secs) VALUES(?,?,?,?) ON CONFLICT(user, item, at) DO UPDATE SET secs=MAX(secs, excluded.secs)", params![user, id, at, secs]))?;
        }
        if !log.is_empty() {
            sql(t.execute("DELETE FROM plays WHERE user=?1 AND at < (SELECT at FROM plays WHERE user=?1 ORDER BY at DESC LIMIT 1 OFFSET ?2)", params![user, PLAYS]))?;
        }
        sql(t.commit())
    }

    pub fn diary_drop(&self, user: i64, item: &str) -> Result<()> {
        let c = self.c();
        for q in ["DELETE FROM notes WHERE user=? AND item=?", "DELETE FROM plays WHERE user=? AND item=?"] {
            sql(c.execute(q, params![user, item]))?;
        }
        Ok(())
    }

    // ---------- Mesaje BBS ----------

    pub fn post(&self, board: i64, user: i64, subject: &str, body: &str) -> Result<()> {
        sql(self.c().execute("INSERT INTO msgs(board, user, subject, body, at) VALUES(?,?,?,?,?)", params![board, user, subject, body, now()])).map(|_| ())
    }

    pub fn msgs(&self, board: i64, before: i64, n: i64) -> Result<Vec<Msg>> {
        let c = self.c();
        let mut q = sql(c.prepare("SELECT m.id, u.name, m.subject, m.body, m.at FROM msgs m JOIN users u ON u.id=m.user WHERE m.board=? AND m.id<? ORDER BY m.id DESC LIMIT ?"))?;
        let v = sql(q.query_map(params![board, before, n], |r| Ok(Msg { id: r.get(0)?, author: r.get(1)?, subject: r.get(2)?, body: r.get(3)?, at: r.get(4)? })).and_then(|r| r.collect()));
        v
    }

    pub fn msg_delete(&self, id: i64) -> Result<bool> {
        sql(self.c().execute("DELETE FROM msgs WHERE id=?", [id])).map(|n| n == 1)
    }

    pub fn recent_posts(&self, user: i64, secs: u64) -> Result<u64> {
        sql(self.c().query_row("SELECT COUNT(*) FROM msgs WHERE user=? AND at>?", params![user, now().saturating_sub(secs)], |r| r.get(0)))
    }

    // ---------- Vizitele site-ului ----------

    /// Numără un vizitator o singură dată pe zi. Adresa lui nu se păstrează: rămâne până la
    /// miezul nopții o amprentă amestecată cu o cheie aruncată odată cu ziua.
    /// Întoarce totalul și câți au venit azi.
    pub fn visit(&self, who: Option<&str>) -> Result<(u64, u64)> {
        let (c, day) = (self.c(), (now() / 86400) as i64);
        if let Some(who) = who {
            sql(c.execute("DELETE FROM visits WHERE day<?", [day]))?;
            sql(c.execute("DELETE FROM salts WHERE day<?", [day]))?;
            sql(c.execute("INSERT OR IGNORE INTO salts(day, salt) VALUES(?, randomblob(32))", [day]))?;
            let salt: Vec<u8> = sql(c.query_row("SELECT salt FROM salts WHERE day=?", [day], |r| r.get(0)))?;
            let mark = Sha256::new().chain_update(salt).chain_update(who).finalize();
            if sql(c.execute("INSERT OR IGNORE INTO visits(day, who) VALUES(?,?)", params![day, &mark[..16]]))? > 0 {
                sql(c.execute("INSERT INTO counts(key, n) VALUES('visits',1) ON CONFLICT(key) DO UPDATE SET n=n+1", []))?;
            }
        }
        let n = |q: &str, d: &[&dyn rusqlite::ToSql]| c.query_row(q, d, |r| r.get(0)).unwrap_or(0);
        Ok((n("SELECT n FROM counts WHERE key='visits'", &[]), n("SELECT COUNT(*) FROM visits WHERE day=?", &[&day])))
    }

    // ---------- Viața BBS-ului ----------

    /// Un vizitator cu cont a intrat.
    pub fn enter(&self, user: i64) -> Result<()> {
        sql(self.c().execute("UPDATE users SET calls=calls+1, seen=? WHERE id=?", params![now(), user])).map(|_| ())
    }

    pub fn count(&self, key: &str) -> Result<()> {
        sql(self.c().execute("INSERT INTO counts(key, n) VALUES(?,1) ON CONFLICT(key) DO UPDATE SET n=n+1", [key])).map(|_| ())
    }

    pub fn counted(&self, key: &str) -> u64 {
        self.c().query_row("SELECT n FROM counts WHERE key=?", [key], |r| r.get(0)).unwrap_or(0)
    }

    /// Mesaje, scrisori, jocuri jucate, sondaje.
    pub fn totals(&self) -> [u64; 4] {
        let c = self.c();
        ["SELECT COUNT(*) FROM msgs", "SELECT COUNT(*) FROM mail", "SELECT COALESCE(SUM(n),0) FROM counts WHERE key LIKE 'game|%'", "SELECT COUNT(*) FROM polls"].map(|q| c.query_row(q, [], |r| r.get(0)).unwrap_or(0))
    }

    pub fn talkers(&self, n: i64) -> Result<Vec<(String, i64)>> {
        self.rows("SELECT u.name, COUNT(*) AS k FROM msgs m JOIN users u ON u.id=m.user GROUP BY u.id ORDER BY k DESC, u.name LIMIT ?", params![n], |r| Ok((r.get(0)?, r.get(1)?)))
    }

    fn rows<T>(&self, q: &str, p: impl rusqlite::Params, f: impl FnMut(&rusqlite::Row) -> rusqlite::Result<T>) -> Result<Vec<T>> {
        let c = self.c();
        let mut q = sql(c.prepare(q))?;
        let v = sql(q.query_map(p, f).and_then(|r| r.collect()));
        v
    }

    /// Conturile în ordine alfabetică, începând cu cele de după `after`.
    pub fn members(&self, after: &str, n: i64) -> Result<Vec<Member>> {
        self.rows(&format!("{MEMBER} WHERE name>? ORDER BY name COLLATE NOCASE LIMIT ?"), params![after, n], member)
    }

    pub fn member(&self, name: &str) -> Result<Option<Member>> {
        Ok(self.rows(&format!("{MEMBER} WHERE name=?"), params![name], member)?.pop())
    }

    pub fn set_about(&self, user: i64, about: &str, computer: &str) -> Result<()> {
        sql(self.c().execute("UPDATE users SET about=?, computer=? WHERE id=?", params![about, computer, user])).map(|_| ())
    }

    pub fn ban(&self, user: i64, on: bool) -> Result<()> {
        let c = self.c();
        sql(c.execute("UPDATE users SET banned=? WHERE id=?", params![on, user]))?;
        sql(c.execute("DELETE FROM sessions WHERE user=? AND ?", params![user, on])).map(|_| ())
    }

    /// Câte mesaje noi are un cont pe fiecare panou.
    pub fn fresh(&self, user: i64, board: i64) -> u64 {
        self.c().query_row("SELECT COUNT(*) FROM msgs WHERE board=?2 AND user<>?1 AND id > COALESCE((SELECT last FROM marks WHERE user=?1 AND board=?2), 0)", params![user, board], |r| r.get(0)).unwrap_or(0)
    }

    pub fn mark(&self, user: i64, board: i64, last: i64) -> Result<()> {
        sql(self.c().execute("INSERT INTO marks(user, board, last) VALUES(?,?,?) ON CONFLICT(user, board) DO UPDATE SET last=MAX(last, excluded.last)", params![user, board, last])).map(|_| ())
    }

    pub fn marked(&self, user: i64, board: i64) -> i64 {
        self.c().query_row("SELECT last FROM marks WHERE user=? AND board=?", params![user, board], |r| r.get(0)).unwrap_or(0)
    }

    pub fn board_size(&self, board: i64) -> u64 {
        self.c().query_row("SELECT COUNT(*) FROM msgs WHERE board=?", [board], |r| r.get(0)).unwrap_or(0)
    }

    // ---------- Scrisori ----------

    pub fn mail_send(&self, src: i64, dst: i64, subject: &str, body: &str) -> Result<()> {
        sql(self.c().execute("INSERT INTO mail(src, dst, subject, body, at) VALUES(?,?,?,?,?)", params![src, dst, subject, body, now()])).map(|_| ())
    }

    /// Scrisorile primite sau trimise; fiecare vede numai partea lui.
    pub fn mail(&self, user: i64, sent: bool, before: i64, n: i64) -> Result<Vec<Mail>> {
        let (me, other, gone) = if sent { ("src", "dst", "gone_src") } else { ("dst", "src", "gone_dst") };
        self.rows(
            &format!("SELECT m.id, u.name, m.subject, m.body, m.at, m.read FROM mail m JOIN users u ON u.id=m.{other} WHERE m.{me}=? AND m.{gone}=0 AND m.id<? ORDER BY m.id DESC LIMIT ?"),
            params![user, before, n],
            |r| Ok(Mail { id: r.get(0)?, who: r.get(1)?, subject: r.get(2)?, body: r.get(3)?, at: r.get(4)?, read: r.get(5)? }),
        )
    }

    pub fn mail_read(&self, user: i64, id: i64) -> Result<()> {
        sql(self.c().execute("UPDATE mail SET read=1 WHERE id=? AND dst=?", params![id, user])).map(|_| ())
    }

    /// O scrisoare dispare cu totul abia după ce a fost ștearsă de amândoi.
    pub fn mail_delete(&self, user: i64, id: i64) -> Result<()> {
        let c = self.c();
        sql(c.execute("UPDATE mail SET gone_src = gone_src OR src=?1, gone_dst = gone_dst OR dst=?1 WHERE id=?2", params![user, id]))?;
        sql(c.execute("DELETE FROM mail WHERE id=? AND gone_src AND gone_dst", [id])).map(|_| ())
    }

    pub fn unread(&self, user: i64) -> u64 {
        self.c().query_row("SELECT COUNT(*) FROM mail WHERE dst=? AND read=0 AND gone_dst=0", [user], |r| r.get(0)).unwrap_or(0)
    }

    // ---------- Zidul și sondajele ----------

    pub fn wall_add(&self, user: i64, text: &str, color: u8) -> Result<()> {
        let c = self.c();
        sql(c.execute("INSERT INTO wall(user, text, color, at) VALUES(?,?,?,?)", params![user, text, color, now()]))?;
        sql(c.execute("DELETE FROM wall WHERE id <= (SELECT MAX(id) FROM wall) - 200", [])).map(|_| ())
    }

    /// (id, autor, text, culoare), cele mai noi primele.
    pub fn wall(&self, n: i64) -> Result<Vec<(i64, String, String, u8)>> {
        self.rows("SELECT w.id, u.name, w.text, w.color FROM wall w JOIN users u ON u.id=w.user ORDER BY w.id DESC LIMIT ?", params![n], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
    }

    pub fn wall_delete(&self, id: i64) -> Result<()> {
        sql(self.c().execute("DELETE FROM wall WHERE id=?", [id])).map(|_| ())
    }

    pub fn poll_add(&self, user: i64, question: &str, options: &[String]) -> Result<()> {
        sql(self.c().execute("INSERT INTO polls(user, question, options, at) VALUES(?,?,?,?)", params![user, question, serde_json::to_string(options)?, now()])).map(|_| ())
    }

    pub fn polls(&self, me: i64, before: i64, n: i64) -> Result<Vec<Poll>> {
        let mut v = self.rows(
            "SELECT p.id, u.name, p.question, p.options, (SELECT choice FROM votes WHERE poll=p.id AND user=?1) FROM polls p JOIN users u ON u.id=p.user WHERE p.id<?2 ORDER BY p.id DESC LIMIT ?3",
            params![me, before, n],
            |r| Ok(Poll { id: r.get(0)?, author: r.get(1)?, question: r.get(2)?, options: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(), votes: vec![], mine: r.get(4)? }),
        )?;
        for p in &mut v {
            p.votes = vec![0; p.options.len()];
            for (c, n) in self.rows("SELECT choice, COUNT(*) FROM votes WHERE poll=? GROUP BY choice", params![p.id], |r| Ok((r.get::<_, usize>(0)?, r.get::<_, u64>(1)?)))? {
                if let Some(x) = p.votes.get_mut(c) {
                    *x = n;
                }
            }
        }
        Ok(v)
    }

    /// Fiecare cont votează o singură dată.
    pub fn vote(&self, poll: i64, user: i64, choice: usize) -> Result<bool> {
        sql(self.c().execute("INSERT OR IGNORE INTO votes(poll, user, choice) VALUES(?,?,?)", params![poll, user, choice])).map(|n| n == 1)
    }

    pub fn poll_delete(&self, id: i64) -> Result<()> {
        sql(self.c().execute("DELETE FROM polls WHERE id=?", [id])).map(|_| ())
    }

    // ---------- Recorduri ----------

    /// Păstrează cel mai bun scor. `true` = scorul acesta este noul record personal.
    pub fn score(&self, game: &str, user: i64, score: i64) -> Result<bool> {
        sql(self.c().execute(
            "INSERT INTO scores(game, user, score, at) VALUES(?,?,?,?) ON CONFLICT(game, user) DO UPDATE SET score=excluded.score, at=excluded.at WHERE excluded.score > score",
            params![game, user, score, now()],
        ))
        .map(|n| n == 1)
    }

    /// Jocurile în doi adună victorii.
    pub fn win(&self, game: &str, user: i64) -> Result<()> {
        sql(self.c().execute("INSERT INTO scores(game, user, score, at) VALUES(?,?,1,?) ON CONFLICT(game, user) DO UPDATE SET score=score+1, at=excluded.at", params![game, user, now()])).map(|_| ())
    }

    pub fn scores(&self, game: &str, n: i64) -> Result<Vec<(String, i64, u64)>> {
        self.rows("SELECT u.name, s.score, s.at FROM scores s JOIN users u ON u.id=s.user WHERE s.game=? ORDER BY s.score DESC, s.at LIMIT ?", params![game, n], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    }

    /// Scorul săptămânii, pe lângă cel dintotdeauna. Întoarce locul pe lista săptămânii.
    pub fn weekly(&self, game: &str, week: u64, user: i64, score: i64) -> Result<u64> {
        let c = self.c();
        sql(c.execute(
            "INSERT INTO weekly(game, week, user, score, at) VALUES(?,?,?,?,?) ON CONFLICT(game, week, user) DO UPDATE SET score=excluded.score, at=excluded.at WHERE excluded.score > score",
            params![game, week, user, score, now()],
        ))?;
        sql(c.query_row(
            "SELECT COUNT(*) + 1 FROM weekly w JOIN weekly m ON m.game=w.game AND m.week=w.week AND m.user=?3 WHERE w.game=?1 AND w.week=?2 AND (w.score > m.score OR (w.score = m.score AND w.at < m.at))",
            params![game, week, user],
            |r| r.get(0),
        ))
    }

    pub fn week_scores(&self, game: &str, week: u64, n: i64) -> Result<Vec<(String, i64, u64)>> {
        self.rows("SELECT u.name, s.score, s.at FROM weekly s JOIN users u ON u.id=s.user WHERE s.game=? AND s.week=? AND u.banned=0 ORDER BY s.score DESC, s.at LIMIT ?", params![game, week, n], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    }

    /// Gazda scoate un scor care nu poate fi adevărat.
    pub fn score_drop(&self, game: &str, name: &str) -> Result<()> {
        let c = self.c();
        sql(c.execute("DELETE FROM scores WHERE game=?1 AND user=(SELECT id FROM users WHERE name=?2)", params![game, name]))?;
        sql(c.execute("DELETE FROM weekly WHERE game=?1 AND user=(SELECT id FROM users WHERE name=?2)", params![game, name])).map(|_| ())
    }

    pub fn users(&self) -> Result<u64> {
        sql(self.c().query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(id: &str) -> Title {
        serde_json::from_value(serde_json::json!({"id": id, "name": "X", "section": "spectrum", "kind": "game", "path": "x", "machine": "zx48"})).unwrap()
    }

    #[test]
    fn a_visitor_counts_once_a_day() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("a.db")).unwrap();
        assert_eq!(s.visit(Some("1.2.3.4|Firefox")).unwrap(), (1, 1));
        assert_eq!(s.visit(Some("1.2.3.4|Firefox")).unwrap(), (1, 1));
        assert_eq!(s.visit(Some("1.2.3.5|Firefox")).unwrap(), (2, 2));
        assert_eq!(s.visit(None).unwrap(), (2, 2));
        // A doua zi: cheia și amprentele de ieri dispar, totalul rămâne.
        s.c().execute_batch("UPDATE visits SET day=day-1; UPDATE salts SET day=day-1;").unwrap();
        assert_eq!(s.visit(Some("1.2.3.4|Firefox")).unwrap(), (3, 1));
        let left: u64 = s.c().query_row("SELECT (SELECT COUNT(*) FROM visits)+(SELECT COUNT(*) FROM salts)", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 2);
    }

    #[test]
    fn accounts_sessions_files() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("a.db")).unwrap();
        let h = hash("parola-lunga").unwrap();
        let a = s.create("Ana", Some(&h), None).unwrap();
        assert_eq!(s.create("ana", None, None).unwrap_err().code, "name_taken");
        assert_eq!(s.create("a b", None, None).unwrap_err().code, "bad_name");
        assert!(verify("parola-lunga", &h) && !verify("parola-lungă", &h));
        let (t, other) = (s.open_session(a).unwrap(), s.open_session(a).unwrap());
        assert_eq!(s.session(&t).unwrap().unwrap().1, "Ana");
        s.close_others(a, &t).unwrap();
        assert!(s.session(&other).unwrap().is_none() && s.session(&t).unwrap().is_some());
        let b = s.sso_user("42", "ana").unwrap();
        assert_eq!(s.sso_user("42", "ana").unwrap(), b);
        assert_ne!(a, b);
        s.file_add(a, &title("f1"), 60, "", 100).unwrap();
        assert_eq!(s.file_add(a, &title("f2"), 60, "", 100).unwrap_err().code, "quota");
        assert!(s.file(b, "f1").unwrap().is_none() && s.file(a, "f1").unwrap().is_some());
        assert!(!s.file_delete(b, "f1").unwrap());
        assert!(s.use_once("sig", now() + 9).unwrap() && !s.use_once("sig", now() + 9).unwrap());
        s.delete_user(a).unwrap();
        assert!(s.session(&t).unwrap().is_none() && s.files(a).unwrap().is_empty());
    }

    #[test]
    fn every_account_has_its_own_diary() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("a.db")).unwrap();
        let [a, b] = ["Ana", "Bogdan"].map(|n| s.create(n, None, None).unwrap());
        let n = Note { fav: true, state: "now".into(), stars: 5, text: "cod: 1234".into(), at: 7, ..Default::default() };
        let n = Note { cheats: vec![retroteca_core::info::Cheat { effect: "Vieți".into(), code: "POKE 35136,0".into() }], guides: vec![retroteca_core::diary::Guide { title: "Hartă".into(), text: "1. sus".into(), ..Default::default() }], ..n };
        s.diary_put(a, &[("livada".into(), n.clone())], &[("livada".into(), 100, 60), ("stele".into(), 300, 30)]).unwrap();
        s.diary_put(a, &[], &[("livada".into(), 100, 120), ("livada".into(), 200, 40)]).unwrap();
        s.diary_put(a, &[], &[("livada".into(), 100, 90)]).unwrap();
        assert_eq!((s.notes(a).unwrap()["livada"].clone(), s.time(a).unwrap()["livada"]), (n, (160, 2)));
        assert_eq!(s.plays(a, 2).unwrap(), [("stele".to_string(), 300, 30), ("livada".to_string(), 200, 40)]);
        assert!(s.notes(b).unwrap().is_empty() && s.plays(b, 9).unwrap().is_empty());
        // Jurnalul nu crește la nesfârșit: pleacă partidele cele mai vechi.
        let many: Vec<_> = (0..PLAYS as u64 + 5).map(|i| ("stele".to_string(), 1000 + i, 20)).collect();
        s.diary_put(a, &[], &many).unwrap();
        let left = s.plays(a, 1_000_000).unwrap();
        assert!(left.len() as i64 == PLAYS + 1 && left.iter().all(|p| p.1 >= 1000));
        // Prea multe însemnări: nu se scrie nimic din ele.
        let big: Vec<_> = (0..400).map(|i| (format!("t{i}"), Note { text: "x".repeat(12_000), at: 9, ..Default::default() })).collect();
        assert_eq!(s.diary_put(a, &big, &[]).unwrap_err().code, "too_big");
        assert_eq!(s.notes(a).unwrap().len(), 1);
        s.diary_drop(a, "livada").unwrap();
        assert!(s.notes(a).unwrap().is_empty() && !s.time(a).unwrap().is_empty());
        s.delete_user(a).unwrap();
        let n: i64 = s.c().query_row("SELECT (SELECT COUNT(*) FROM plays)+(SELECT COUNT(*) FROM notes)", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn bbs_life() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("a.db")).unwrap();
        let [a, b] = ["Ana", "Bogdan"].map(|n| s.create(n, None, None).unwrap());
        // Mesajele noi se numără de la ultima citire; ale tale nu sunt noi pentru tine.
        s.post(1, a, "Salut", "…").unwrap();
        assert_eq!((s.fresh(a, 1), s.fresh(b, 1)), (0, 1));
        let last = s.msgs(1, i64::MAX, 1).unwrap()[0].id;
        s.mark(b, 1, last).unwrap();
        s.mark(b, 1, 0).unwrap();
        assert_eq!(s.fresh(b, 1), 0);
        // O scrisoare: numai cei doi o văd, iar ștergerea unuia nu o ia celuilalt.
        s.mail_send(a, b, "Secret", "text").unwrap();
        assert_eq!((s.unread(a), s.unread(b)), (0, 1));
        let m = s.mail(b, false, i64::MAX, 9).unwrap().remove(0);
        s.mail_read(a, m.id).unwrap();
        assert_eq!(s.unread(b), 1);
        s.mail_read(b, m.id).unwrap();
        s.mail_delete(b, m.id).unwrap();
        assert!(s.unread(b) == 0 && s.mail(b, false, i64::MAX, 9).unwrap().is_empty() && s.mail(a, true, i64::MAX, 9).unwrap().len() == 1);
        // Un singur vot de om.
        s.poll_add(a, "C64 sau Spectrum?", &["C64".into(), "Spectrum".into()]).unwrap();
        let p = s.polls(b, i64::MAX, 9).unwrap()[0].id;
        assert!(s.vote(p, b, 1).unwrap() && !s.vote(p, b, 0).unwrap());
        let p = s.polls(b, i64::MAX, 9).unwrap().remove(0);
        assert_eq!((p.votes, p.mine), (vec![0, 1], Some(1)));
        // Recordul nu scade.
        assert!(s.score("turn", a, 50).unwrap() && !s.score("turn", a, 40).unwrap() && s.score("turn", b, 60).unwrap());
        assert_eq!(s.scores("turn", 9).unwrap().iter().map(|x| x.1).collect::<Vec<_>>(), [60, 50]);
        // Un cont suspendat nu mai intră nicăieri.
        let t = s.open_session(b).unwrap();
        s.ban(b, true).unwrap();
        assert!(s.session(&t).unwrap().is_none() && s.secrets("bogdan").unwrap().is_none());
        assert_eq!(s.members("", 9).unwrap().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Ana", "Bogdan"]);
        drop(s);
        // A doua deschidere nu reface tabelele.
        assert_eq!(Store::open(&d.path().join("a.db")).unwrap().wall(5).unwrap().len(), 0);
    }
}
