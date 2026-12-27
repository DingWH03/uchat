use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection};
use uchat_model::{ContactList, GroupSimpleInfo, MessageType, SessionMessage, UserSimpleInfo};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Conversation {
    pub peer_id: u32,
    pub is_group: bool,
    pub title: String,
    pub last_message: String,
    pub last_ts: i64,
    pub unread_count: u32,
    pub avatar_path: Option<String>,
}

#[derive(Clone)]
pub struct Storage {
    data_dir: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS sync_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS users (
    user_id INTEGER PRIMARY KEY,
    username TEXT NOT NULL DEFAULT '',
    avatar_url TEXT NOT NULL DEFAULT '',
    avatar_local_path TEXT,
    online INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS groups (
    group_id INTEGER PRIMARY KEY,
    title TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS conversations (
    peer_id INTEGER NOT NULL,
    is_group INTEGER NOT NULL,
    last_message TEXT NOT NULL DEFAULT '',
    last_ts INTEGER NOT NULL DEFAULT 0,
    unread_count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (peer_id, is_group)
);
CREATE TABLE IF NOT EXISTS messages (
    message_id INTEGER PRIMARY KEY,
    peer_id INTEGER NOT NULL,
    is_group INTEGER NOT NULL,
    sender_id INTEGER NOT NULL,
    content TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    message_type TEXT NOT NULL DEFAULT 'text'
);
CREATE INDEX IF NOT EXISTS idx_messages_peer ON messages(peer_id, is_group, timestamp);
CREATE TABLE IF NOT EXISTS sessions (
    user_id INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL
);
";

impl Storage {
    pub fn new(data_dir: &str) -> anyhow::Result<Self> {
        let dir = PathBuf::from(data_dir);
        std::fs::create_dir_all(&dir)?;
        std::fs::create_dir_all(dir.join("avatars"))?;

        let db_path = dir.join("uchat.db");
        let conn = Connection::open(&db_path)?;
        conn.execute_batch(SCHEMA)?;

        let storage = Self {
            data_dir: dir,
            conn: Arc::new(Mutex::new(conn)),
        };
        storage.migrate_from_json()?;
        Ok(storage)
    }

    fn conn(&self) -> Arc<Mutex<Connection>> {
        self.conn.clone()
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn clone_handle(&self) -> Self {
        Self {
            data_dir: self.data_dir.clone(),
            conn: self.conn.clone(),
        }
    }

    // --- sync_meta ---

    pub fn get_sync_meta(&self, key: &str) -> anyhow::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM sync_meta WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_sync_meta_i64(&self, key: &str) -> anyhow::Result<i64> {
        match self.get_sync_meta(key)? {
            Some(v) => Ok(v.parse().unwrap_or(0)),
            None => Ok(0),
        }
    }

    pub fn set_sync_meta(&self, key: &str, value: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO sync_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn set_sync_meta_i64(&self, key: &str, value: i64) -> anyhow::Result<()> {
        self.set_sync_meta(key, &value.to_string())
    }

    // --- sessions ---

    pub fn save_session(&self, user_id: u32, session_id: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO sessions (user_id, session_id) VALUES (?1, ?2)
             ON CONFLICT(user_id) DO UPDATE SET session_id = excluded.session_id",
            params![user_id, session_id],
        )?;
        Ok(())
    }

    pub fn load_session(&self, user_id: u32) -> anyhow::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT session_id FROM sessions WHERE user_id = ?1")?;
        let mut rows = stmt.query(params![user_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn clear_session(&self, user_id: u32) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user_id])?;
        Ok(())
    }

    // --- contacts ---

    pub fn upsert_contacts(&self, contacts: &ContactList) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        for friend in &contacts.friends {
            tx.execute(
                "INSERT INTO users (user_id, username, avatar_url) VALUES (?1, ?2, ?3)
                 ON CONFLICT(user_id) DO UPDATE SET
                   username = excluded.username,
                   avatar_url = excluded.avatar_url",
                params![friend.user_id, friend.username, friend.avatar_url],
            )?;
        }
        for group in &contacts.groups {
            tx.execute(
                "INSERT INTO groups (group_id, title) VALUES (?1, ?2)
                 ON CONFLICT(group_id) DO UPDATE SET title = excluded.title",
                params![group.group_id, group.title],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_contacts(&self) -> anyhow::Result<ContactList> {
        let conn = self.conn.lock().unwrap();
        let mut friends = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT user_id, username, avatar_url FROM users ORDER BY username",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(UserSimpleInfo {
                    user_id: row.get(0)?,
                    username: row.get(1)?,
                    avatar_url: row.get(2)?,
                })
            })?;
            for row in rows {
                friends.push(row?);
            }
        }
        let mut groups = Vec::new();
        {
            let mut stmt = conn.prepare("SELECT group_id, title FROM groups ORDER BY title")?;
            let rows = stmt.query_map([], |row| {
                Ok(GroupSimpleInfo {
                    group_id: row.get(0)?,
                    title: row.get(1)?,
                })
            })?;
            for row in rows {
                groups.push(row?);
            }
        }
        Ok(ContactList { friends, groups })
    }

    pub fn get_user(&self, user_id: u32) -> anyhow::Result<Option<UserSimpleInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT user_id, username, avatar_url FROM users WHERE user_id = ?1")?;
        let mut rows = stmt.query(params![user_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(UserSimpleInfo {
                user_id: row.get(0)?,
                username: row.get(1)?,
                avatar_url: row.get(2)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn set_user_online(&self, user_id: u32, online: bool) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE users SET online = ?1 WHERE user_id = ?2",
            params![online as i32, user_id],
        )?;
        Ok(())
    }

    pub fn get_avatar_local_path(&self, user_id: u32) -> anyhow::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT avatar_local_path FROM users WHERE user_id = ?1")?;
        let mut rows = stmt.query(params![user_id])?;
        if let Some(row) = rows.next()? {
            Ok(row.get(0)?)
        } else {
            Ok(None)
        }
    }

    pub fn save_avatar(&self, user_id: u32, data: &[u8], ext: &str) -> anyhow::Result<String> {
        let path = self
            .data_dir
            .join("avatars")
            .join(format!("{}.{}", user_id, ext));
        std::fs::write(&path, data)?;
        let path_str = path.to_string_lossy().to_string();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO users (user_id, username, avatar_url, avatar_local_path)
             VALUES (?1, '', '', ?2)
             ON CONFLICT(user_id) DO UPDATE SET avatar_local_path = excluded.avatar_local_path",
            params![user_id, path_str],
        )?;
        Ok(path_str)
    }

    pub fn set_avatar_local_path(&self, user_id: u32, path: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE users SET avatar_local_path = ?1 WHERE user_id = ?2",
            params![path, user_id],
        )?;
        Ok(())
    }

    // --- messages ---

    pub fn upsert_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        messages: &[SessionMessage],
    ) -> anyhow::Result<()> {
        if messages.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let mut max_ts = 0i64;
        let mut last_msg = String::new();
        for msg in messages {
            tx.execute(
                "INSERT INTO messages (message_id, peer_id, is_group, sender_id, content, timestamp, message_type)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(message_id) DO NOTHING",
                params![
                    msg.message_id as i64,
                    peer_id,
                    is_group as i32,
                    msg.sender_id,
                    msg.message,
                    msg.timestamp,
                    msg.message_type.to_string(),
                ],
            )?;
            if msg.timestamp >= max_ts {
                max_ts = msg.timestamp;
                last_msg = msg.message.clone();
            }
        }
        if max_ts > 0 {
            tx.execute(
                "INSERT INTO conversations (peer_id, is_group, last_message, last_ts)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(peer_id, is_group) DO UPDATE SET
                   last_message = CASE WHEN excluded.last_ts >= conversations.last_ts
                                       THEN excluded.last_message ELSE conversations.last_message END,
                   last_ts = MAX(conversations.last_ts, excluded.last_ts)",
                params![peer_id, is_group as i32, last_msg, max_ts],
            )?;
            let current = Storage::get_sync_meta_i64_inner(&tx, "last_message_ts")?;
            if max_ts > current {
                tx.execute(
                    "INSERT INTO sync_meta (key, value) VALUES ('last_message_ts', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![max_ts.to_string()],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn get_sync_meta_i64_inner(
        tx: &rusqlite::Transaction,
        key: &str,
    ) -> anyhow::Result<i64> {
        let mut stmt = tx.prepare("SELECT value FROM sync_meta WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            let v: String = row.get(0)?;
            Ok(v.parse().unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    pub fn query_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let conn = self.conn.lock().unwrap();
        let limit = limit.max(1) as i64;
        let messages = match before_ts {
            Some(ts) => {
                let mut stmt = conn.prepare(
                    "SELECT message_id, sender_id, content, timestamp, message_type
                     FROM messages
                     WHERE peer_id = ?1 AND is_group = ?2 AND timestamp < ?3
                     ORDER BY timestamp DESC LIMIT ?4",
                )?;
                let rows = stmt.query_map(
                    params![peer_id, is_group as i32, ts, limit],
                    map_message_row,
                )?;
                collect_messages(rows)?
            }
            None => {
                let mut stmt = conn.prepare(
                    "SELECT message_id, sender_id, content, timestamp, message_type
                     FROM messages
                     WHERE peer_id = ?1 AND is_group = ?2
                     ORDER BY timestamp DESC LIMIT ?3",
                )?;
                let rows = stmt.query_map(
                    params![peer_id, is_group as i32, limit],
                    map_message_row,
                )?;
                collect_messages(rows)?
            }
        };
        Ok(messages)
    }

    /// Backward-compatible API used by legacy FFI.
    pub fn load_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        limit: u32,
        offset: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let conn = self.conn.lock().unwrap();
        let start = (offset * limit) as i64;
        let mut stmt = conn.prepare(
            "SELECT message_id, sender_id, content, timestamp, message_type
             FROM messages
             WHERE peer_id = ?1 AND is_group = ?2
             ORDER BY timestamp ASC LIMIT ?3 OFFSET ?4",
        )?;
        let rows = stmt.query_map(
            params![peer_id, is_group as i32, limit, start],
            map_message_row,
        )?;
        collect_messages(rows)
    }

    pub fn get_latest_message_ts(&self, peer_id: u32, is_group: bool) -> anyhow::Result<i64> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT COALESCE(MAX(timestamp), 0) FROM messages WHERE peer_id = ?1 AND is_group = ?2",
        )?;
        let ts: i64 = stmt.query_row(params![peer_id, is_group as i32], |row| row.get(0))?;
        Ok(ts)
    }

    pub fn load_conversations(&self) -> anyhow::Result<Vec<Conversation>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT c.peer_id, c.is_group, c.last_message, c.last_ts, c.unread_count,
                    COALESCE(g.title, u.username, ''),
                    u.avatar_local_path
             FROM conversations c
             LEFT JOIN groups g ON c.is_group = 1 AND g.group_id = c.peer_id
             LEFT JOIN users u ON c.is_group = 0 AND u.user_id = c.peer_id
             ORDER BY c.last_ts DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let is_group: i32 = row.get(1)?;
            Ok(Conversation {
                peer_id: row.get(0)?,
                is_group: is_group != 0,
                last_message: row.get(2)?,
                last_ts: row.get(3)?,
                unread_count: row.get::<_, i32>(4)? as u32,
                title: row.get(5)?,
                avatar_path: if is_group != 0 {
                    None
                } else {
                    row.get(6)?
                },
            })
        })?;
        let mut convs = Vec::new();
        for row in rows {
            convs.push(row?);
        }
        Ok(convs)
    }

    pub fn mark_conversation_read(&self, peer_id: u32, is_group: bool) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE conversations SET unread_count = 0 WHERE peer_id = ?1 AND is_group = ?2",
            params![peer_id, is_group as i32],
        )?;
        Ok(())
    }

    pub fn increment_unread(&self, peer_id: u32, is_group: bool) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO conversations (peer_id, is_group, unread_count)
             VALUES (?1, ?2, 1)
             ON CONFLICT(peer_id, is_group) DO UPDATE SET
               unread_count = conversations.unread_count + 1",
            params![peer_id, is_group as i32],
        )?;
        Ok(())
    }

    pub fn save_contacts(&self, contacts: &ContactList) -> anyhow::Result<()> {
        self.upsert_contacts(contacts)
    }

    // --- JSON migration ---

    fn migrate_from_json(&self) -> anyhow::Result<()> {
        let contacts_path = self.data_dir.join("contacts.json");
        if contacts_path.exists() {
            if let Ok(data) = std::fs::read_to_string(&contacts_path) {
                if let Ok(contacts) = serde_json::from_str::<ContactList>(&data) {
                    let _ = self.upsert_contacts(&contacts);
                }
            }
        }

        for entry in std::fs::read_dir(&self.data_dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("msg_u_") && name.ends_with(".json") {
                if let Ok(peer_id) = name.trim_start_matches("msg_u_").trim_end_matches(".json").parse::<u32>() {
                    self.migrate_message_file(&entry.path(), peer_id, false)?;
                }
            } else if name.starts_with("msg_g_") && name.ends_with(".json") {
                if let Ok(peer_id) = name.trim_start_matches("msg_g_").trim_end_matches(".json").parse::<u32>() {
                    self.migrate_message_file(&entry.path(), peer_id, true)?;
                }
            }
        }
        Ok(())
    }

    fn migrate_message_file(&self, path: &Path, peer_id: u32, is_group: bool) -> anyhow::Result<()> {
        #[derive(serde::Deserialize, Default)]
        struct MessageStore {
            messages: Vec<SessionMessage>,
        }
        if let Ok(data) = std::fs::read_to_string(path) {
            if let Ok(store) = serde_json::from_str::<MessageStore>(&data) {
                let _ = self.upsert_messages(peer_id, is_group, &store.messages);
            }
        }
        Ok(())
    }
}

fn map_message_row(row: &rusqlite::Row) -> rusqlite::Result<SessionMessage> {
    let message_type_str: String = row.get(4)?;
    let message_type = message_type_str.parse().unwrap_or(MessageType::Text);
    Ok(SessionMessage {
        message_id: row.get::<_, i64>(0)? as u64,
        sender_id: row.get(1)?,
        message: row.get(2)?,
        timestamp: row.get(3)?,
        message_type,
    })
}

fn collect_messages(
    rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row) -> rusqlite::Result<SessionMessage>>,
) -> anyhow::Result<Vec<SessionMessage>> {
    let mut messages = Vec::new();
    for row in rows {
        messages.push(row?);
    }
    messages.reverse();
    Ok(messages)
}
