//! Cache local SQLite (rusqlite bundled) : journal, quêtes, backups d'INI,
//! cache clé/valeur de l'API.
//!
//! Une seule connexion, protégée par un `Mutex`. Toutes les opérations sont
//! courtes et appelées depuis `spawn_blocking` : aucune I/O disque sur le
//! thread de rendu.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection};

pub struct Store {
    conn: Mutex<Connection>,
    pub path: PathBuf,
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS kv (
                 k TEXT PRIMARY KEY,
                 v TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS doc (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 body TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS backup (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 label TEXT NOT NULL,
                 body TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: path.to_path_buf(),
        })
    }

    pub fn memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS doc (id INTEGER PRIMARY KEY CHECK (id = 1), body TEXT NOT NULL, updated_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS backup (id INTEGER PRIMARY KEY AUTOINCREMENT, label TEXT NOT NULL, body TEXT NOT NULL, created_at INTEGER NOT NULL);",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: PathBuf::from(":memory:"),
        })
    }

    fn lock(&self) -> Option<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().ok()
    }

    pub fn kv_get(&self, key: &str) -> Option<String> {
        let conn = self.lock()?;
        conn.query_row("SELECT v FROM kv WHERE k = ?1", params![key], |row| {
            row.get::<_, String>(0)
        })
        .ok()
    }

    pub fn kv_set(&self, key: &str, value: &str) {
        if let Some(conn) = self.lock() {
            let _ = conn.execute(
                "INSERT INTO kv (k, v) VALUES (?1, ?2)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![key, value],
            );
        }
    }

    pub fn doc(&self) -> String {
        let Some(conn) = self.lock() else {
            return String::new();
        };
        conn.query_row("SELECT body FROM doc WHERE id = 1", [], |row| {
            row.get::<_, String>(0)
        })
        .unwrap_or_default()
    }

    pub fn save_doc(&self, body: &str) {
        if let Some(conn) = self.lock() {
            let _ = conn.execute(
                "INSERT INTO doc (id, body, updated_at) VALUES (1, ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET body = excluded.body, updated_at = excluded.updated_at",
                params![body, crate::core::unix_now() as i64],
            );
        }
    }

    pub fn save_backup(&self, label: &str, body: &str) -> Option<i64> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO backup (label, body, created_at) VALUES (?1, ?2, ?3)",
            params![label, body, crate::core::unix_now() as i64],
        )
        .ok()?;
        Some(conn.last_insert_rowid())
    }

    pub fn backups(&self) -> Vec<BackupRow> {
        let Some(conn) = self.lock() else {
            return Vec::new();
        };
        let mut stmt = match conn.prepare(
            "SELECT id, label, created_at, length(body) FROM backup ORDER BY created_at DESC LIMIT 50",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |row| {
            Ok(BackupRow {
                id: row.get(0)?,
                label: row.get(1)?,
                created_at: row.get::<_, i64>(2)? as u64,
                bytes: row.get::<_, i64>(3)? as usize,
            })
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    pub fn backup_body(&self, id: i64) -> Option<String> {
        let conn = self.lock()?;
        conn.query_row("SELECT body FROM backup WHERE id = ?1", params![id], |row| {
            row.get::<_, String>(0)
        })
        .ok()
    }

    /// Conserve uniquement les `keep` backups les plus récents.
    pub fn prune_backups(&self, keep: usize) {
        if let Some(conn) = self.lock() {
            let _ = conn.execute(
                "DELETE FROM backup WHERE id NOT IN (
                    SELECT id FROM backup ORDER BY created_at DESC LIMIT ?1
                 )",
                params![keep as i64],
            );
        }
    }
}

#[derive(Debug, Clone)]
pub struct BackupRow {
    pub id: i64,
    pub label: String,
    pub created_at: u64,
    pub bytes: usize,
}
