use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    In,
    Out,
}

impl Direction {
    fn as_str(self) -> &'static str {
        match self {
            Direction::In => "in",
            Direction::Out => "out",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Image,
    Video,
    Voice,
    Audio,
    Document,
    Sticker,
    Animation,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MediaKind::Image => "image",
            MediaKind::Video => "video",
            MediaKind::Voice => "voice",
            MediaKind::Audio => "audio",
            MediaKind::Document => "document",
            MediaKind::Sticker => "sticker",
            MediaKind::Animation => "animation",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        Some(match s {
            "image" => MediaKind::Image,
            "video" => MediaKind::Video,
            "voice" => MediaKind::Voice,
            "audio" => MediaKind::Audio,
            "document" => MediaKind::Document,
            "sticker" => MediaKind::Sticker,
            "animation" => MediaKind::Animation,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: i64,
    pub chat_id: String,
    pub direction: Direction,
    pub text: String,
    pub ts: DateTime<Utc>,
    pub tg_message_id: Option<i64>,
    pub read: bool,
    pub media_kind: Option<MediaKind>,
    pub media_path: Option<String>,
    pub media_name: Option<String>,
    pub media_mime: Option<String>,
    pub media_size: Option<i64>,
}

pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: PathBuf, key_hex: &str) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        match Self::open_inner(&path, key_hex) {
            Ok(db) => Ok(db),
            Err(e) => {
                eprintln!("[db] open failed ({e}); wiping and retrying");
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::remove_file(path.with_extension("db-shm"));
                let _ = std::fs::remove_file(path.with_extension("db-wal"));
                Self::open_inner(&path, key_hex)
            }
        }
    }

    fn open_inner(path: &PathBuf, key_hex: &str) -> Result<Self> {
        let conn = Connection::open(path).with_context(|| format!("open {path:?}"))?;
        let pragma = format!("PRAGMA key = \"x'{key_hex}'\";");
        conn.execute_batch(&pragma)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS messages (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                chat_id         TEXT NOT NULL,
                direction       TEXT NOT NULL CHECK (direction IN ('in','out')),
                text            TEXT NOT NULL,
                ts              TEXT NOT NULL,
                tg_message_id   INTEGER,
                read            INTEGER NOT NULL DEFAULT 0,
                media_kind      TEXT,
                media_path      TEXT,
                media_name      TEXT,
                media_mime      TEXT,
                media_size      INTEGER
             );
             CREATE INDEX IF NOT EXISTS idx_messages_chat_ts
                ON messages(chat_id, ts);
             CREATE TABLE IF NOT EXISTS meta (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
             );",
        )?;
        // Migrate older schemas missing media cols
        for col in [
            ("media_kind", "TEXT"),
            ("media_path", "TEXT"),
            ("media_name", "TEXT"),
            ("media_mime", "TEXT"),
            ("media_size", "INTEGER"),
        ] {
            let alter = format!("ALTER TABLE messages ADD COLUMN {} {}", col.0, col.1);
            let _ = conn.execute(&alter, []);
        }
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn insert_message(
        &self,
        chat_id: &str,
        direction: Direction,
        text: &str,
        ts: DateTime<Utc>,
        tg_message_id: Option<i64>,
        media: Option<MediaRecord>,
    ) -> Result<i64> {
        let conn = self.conn.lock();
        let (kind, path, name, mime, size) = match media {
            Some(m) => (
                Some(m.kind.as_str().to_string()),
                Some(m.path),
                m.name,
                m.mime,
                m.size,
            ),
            None => (None, None, None, None, None),
        };
        conn.execute(
            "INSERT INTO messages
              (chat_id, direction, text, ts, tg_message_id, read,
               media_kind, media_path, media_name, media_mime, media_size)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                chat_id,
                direction.as_str(),
                text,
                ts.to_rfc3339(),
                tg_message_id,
                matches!(direction, Direction::Out) as i32,
                kind,
                path,
                name,
                mime,
                size,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_messages(&self, chat_id: &str, limit: i64) -> Result<Vec<Message>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, chat_id, direction, text, ts, tg_message_id, read,
                    media_kind, media_path, media_name, media_mime, media_size
             FROM messages
             WHERE chat_id = ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![chat_id, limit], |row| {
            let dir: String = row.get(2)?;
            let ts_str: String = row.get(4)?;
            let kind_s: Option<String> = row.get(7)?;
            Ok(Message {
                id: row.get(0)?,
                chat_id: row.get(1)?,
                direction: match dir.as_str() {
                    "in" => Direction::In,
                    _ => Direction::Out,
                },
                text: row.get(3)?,
                ts: DateTime::parse_from_rfc3339(&ts_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                tg_message_id: row.get(5)?,
                read: row.get::<_, i32>(6)? != 0,
                media_kind: kind_s.as_deref().and_then(MediaKind::from_str),
                media_path: row.get(8)?,
                media_name: row.get(9)?,
                media_mime: row.get(10)?,
                media_size: row.get(11)?,
            })
        })?;
        let mut out: Vec<Message> = rows.filter_map(|r| r.ok()).collect();
        out.reverse();
        Ok(out)
    }

    pub fn mark_all_read(&self, chat_id: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE messages SET read = 1 WHERE chat_id = ?1 AND read = 0",
            params![chat_id],
        )?;
        Ok(())
    }

    pub fn unread_count(&self, chat_id: &str) -> Result<i64> {
        let conn = self.conn.lock();
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE chat_id = ?1 AND read = 0",
            params![chat_id],
            |r| r.get(0),
        )?;
        Ok(n)
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock();
        let v = conn
            .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
                r.get::<_, String>(0)
            });
        match v {
            Ok(s) => Ok(Some(s)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO meta(key,value) VALUES(?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct MediaRecord {
    pub kind: MediaKind,
    pub path: String,
    pub name: Option<String>,
    pub mime: Option<String>,
    pub size: Option<i64>,
}
