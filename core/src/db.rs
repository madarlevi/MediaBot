use crate::{model::Source, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
};

pub struct Db(Mutex<Connection>);

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS cache (key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS confirmed (key TEXT PRIMARY KEY, tmdb_id INTEGER NOT NULL, created INTEGER NOT NULL, source TEXT NOT NULL DEFAULT 'tmdb');
CREATE TABLE IF NOT EXISTS batches (id INTEGER PRIMARY KEY AUTOINCREMENT, created TEXT NOT NULL, action TEXT NOT NULL, status TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS ops (batch_id INTEGER NOT NULL REFERENCES batches(id) ON DELETE CASCADE, seq INTEGER NOT NULL, source TEXT NOT NULL,
  target TEXT NOT NULL, status TEXT NOT NULL, error TEXT, size INTEGER NOT NULL DEFAULT 0, mtime INTEGER, PRIMARY KEY (batch_id, seq));
CREATE TABLE IF NOT EXISTS created_dirs (batch_id INTEGER NOT NULL REFERENCES batches(id) ON DELETE CASCADE, path TEXT NOT NULL);
PRAGMA user_version = 2;";

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        Self::init(Connection::open(path)?)
    }
    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(c: Connection) -> Result<Self> {
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 1 {
            c.execute_batch(
                "ALTER TABLE confirmed ADD COLUMN source TEXT NOT NULL DEFAULT 'tmdb'; PRAGMA user_version = 2;",
            )?;
        }
        c.execute_batch(SCHEMA)?;
        Ok(Db(Mutex::new(c)))
    }
    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn().query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn()
            .execute("INSERT INTO settings VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2", [key, value])?;
        Ok(())
    }
    pub fn cache_get(&self, key: &str, max_age_secs: i64) -> Result<Option<String>> {
        let min = chrono::Utc::now().timestamp() - max_age_secs;
        Ok(self
            .conn()
            .query_row("SELECT body FROM cache WHERE key = ?1 AND fetched > ?2", params![key, min], |r| r.get(0))
            .optional()?)
    }
    pub fn cache_put(&self, key: &str, body: &str) -> Result<()> {
        self.conn().execute(
            "INSERT OR REPLACE INTO cache VALUES (?1, ?2, ?3)",
            params![key, body, chrono::Utc::now().timestamp()],
        )?;
        Ok(())
    }
    pub fn cache_clear(&self) -> Result<usize> {
        Ok(self.conn().execute("DELETE FROM cache", [])?)
    }
    pub fn confirmed(&self, key: &str) -> Result<Option<(Source, u64)>> {
        let one = |r: &rusqlite::Row| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?));
        let r = self.conn().query_row("SELECT tmdb_id, source FROM confirmed WHERE key = ?1", [key], one).optional()?;
        Ok(r.map(|(id, s)| (if s == "tvdb" { Source::Tvdb } else { Source::Tmdb }, id as u64)))
    }
    pub fn confirm(&self, key: &str, source: Source, id: u64) -> Result<()> {
        let source = if source == Source::Tvdb { "tvdb" } else { "tmdb" };
        self.conn().execute(
            "INSERT OR REPLACE INTO confirmed (key, tmdb_id, created, source) VALUES (?1, ?2, ?3, ?4)",
            params![key, id as i64, chrono::Utc::now().timestamp(), source],
        )?;
        Ok(())
    }
    pub fn confirmed_clear(&self) -> Result<usize> {
        Ok(self.conn().execute("DELETE FROM confirmed", [])?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_across_reopen_and_expires_cache() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sub/x.db");
        let db = Db::open(&p).unwrap();
        db.set_setting("k", "1").unwrap();
        db.set_setting("k", "ő").unwrap();
        db.confirm("movie|dune", Source::Tvdb, 438631).unwrap();
        db.cache_put("u", "{}").unwrap();
        drop(db);
        let db = Db::open(&p).unwrap();
        assert_eq!(db.get_setting("k").unwrap().as_deref(), Some("ő"));
        assert_eq!(db.confirmed("movie|dune").unwrap(), Some((Source::Tvdb, 438631)));
        assert!(db.cache_get("u", 60).unwrap().is_some());
        assert!(db.cache_get("u", -1).unwrap().is_none());
    }
    #[test]
    fn upgrades_a_version_1_database() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.db");
        let old = Connection::open(&p).unwrap();
        old.execute_batch(
            "CREATE TABLE confirmed (key TEXT PRIMARY KEY, tmdb_id INTEGER NOT NULL, created INTEGER NOT NULL);
             INSERT INTO confirmed VALUES ('movie|dune', 5, 1); PRAGMA user_version = 1;",
        )
        .unwrap();
        drop(old);
        for _ in 0..2 {
            let db = Db::open(&p).unwrap();
            assert_eq!(db.confirmed("movie|dune").unwrap(), Some((Source::Tmdb, 5)));
            db.confirm("tv|x", Source::Tvdb, 7).unwrap();
        }
    }
}
