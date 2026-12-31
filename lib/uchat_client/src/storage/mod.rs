use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, params};
use uchat_model::{
    ContactList, GroupSimpleInfo, MessageChange, MessageReactionUpdate, MessageType, ReactionGroup,
    SessionMessage, UserSimpleInfo,
};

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

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct OutboxMessage {
    pub client_id: u64,
    pub peer_id: u32,
    pub is_group: bool,
    pub content: String,
    pub created_at: i64,
    pub attempts: u32,
    pub message_type: String,
    pub file_name: Option<String>,
    pub payload: Option<Vec<u8>>,
    pub reply_to_message_id: Option<u64>,
    pub mentions: Vec<u32>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MessageSearchHit {
    pub peer_id: u32,
    pub is_group: bool,
    pub message: SessionMessage,
}

#[derive(Clone)]
pub struct Storage {
    data_dir: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

const SCHEMA_VERSION: i32 = 5;
const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;
const MAX_AVATAR_CACHE_BYTES: u64 = 64 * 1024 * 1024;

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
    message_id INTEGER NOT NULL,
    peer_id INTEGER NOT NULL,
    is_group INTEGER NOT NULL,
    sender_id INTEGER NOT NULL,
    content TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    message_type TEXT NOT NULL DEFAULT 'text',
    PRIMARY KEY (is_group, message_id)
);
CREATE INDEX IF NOT EXISTS idx_messages_peer ON messages(peer_id, is_group, timestamp);
CREATE INDEX IF NOT EXISTS idx_messages_peer_cursor ON messages(peer_id, is_group, timestamp, message_id);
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
        let mut conn = Connection::open(&db_path)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Self::migrate_schema(&mut conn)?;
        Self::migrate_json_once(&conn, &dir)?;

        Ok(Self {
            data_dir: dir,
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// 按 PRAGMA user_version 顺序执行 schema 迁移。
    fn migrate_schema(conn: &mut Connection) -> anyhow::Result<()> {
        let mut version: i32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            anyhow::bail!(
                "数据库版本 {} 高于客户端支持的版本 {}",
                version,
                SCHEMA_VERSION
            );
        }
        if version < 1 {
            Self::migrate_legacy_messages_schema(conn)?;
            conn.execute_batch(SCHEMA)?;
            conn.pragma_update(None, "user_version", 1)?;
            version = 1;
        }
        if version < 2 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS outbox (
                    client_id INTEGER PRIMARY KEY,
                    peer_id INTEGER NOT NULL,
                    is_group INTEGER NOT NULL,
                    content TEXT NOT NULL,
                    created_at INTEGER NOT NULL,
                    attempts INTEGER NOT NULL DEFAULT 0
                );",
            )?;
            conn.pragma_update(None, "user_version", 2)?;
            version = 2;
        }
        if version < 3 {
            conn.execute_batch(
                "ALTER TABLE outbox ADD COLUMN message_type TEXT NOT NULL DEFAULT 'text';
                 ALTER TABLE outbox ADD COLUMN file_name TEXT;
                 ALTER TABLE outbox ADD COLUMN payload BLOB;",
            )?;
            conn.pragma_update(None, "user_version", 3)?;
            version = 3;
        }
        if version < 4 {
            conn.execute_batch(
                "ALTER TABLE messages ADD COLUMN reply_to_message_id INTEGER;
                 ALTER TABLE messages ADD COLUMN mentions TEXT NOT NULL DEFAULT '[]';
                 ALTER TABLE outbox ADD COLUMN reply_to_message_id INTEGER;
                 ALTER TABLE outbox ADD COLUMN mentions TEXT NOT NULL DEFAULT '[]';",
            )?;
            conn.pragma_update(None, "user_version", 4)?;
            version = 4;
        }
        if version < 5 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS message_reactions (
                    is_group INTEGER NOT NULL,
                    message_id INTEGER NOT NULL,
                    emoji TEXT NOT NULL,
                    user_ids TEXT NOT NULL,
                    PRIMARY KEY (is_group, message_id, emoji)
                );",
            )?;
            conn.pragma_update(None, "user_version", 5)?;
        }
        Ok(())
    }

    /// 旧版本 messages 表仅以 message_id 为主键，会与分组消息主键冲突；
    /// 升级为 (is_group, message_id) 复合主键并保留已有数据。
    fn migrate_legacy_messages_schema(conn: &Connection) -> anyhow::Result<()> {
        let table_exists: Option<String> = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'messages'",
                [],
                |row| row.get(0),
            )
            .ok();
        if table_exists.is_none() {
            return Ok(());
        }

        let mut pk_cols: Vec<(i32, String)> = Vec::new();
        {
            let mut stmt = conn.prepare("PRAGMA table_info(messages)")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, i32>(5)?, row.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (pk, name) = row?;
                if pk > 0 {
                    pk_cols.push((pk, name));
                }
            }
        }
        if pk_cols.iter().any(|(_, name)| name == "is_group") {
            return Ok(());
        }

        pk_cols.sort_by_key(|(pk, _)| *pk);
        if pk_cols.len() != 1 || pk_cols[0].1 != "message_id" {
            anyhow::bail!("unsupported messages table schema");
        }

        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(
            r#"
            ALTER TABLE messages RENAME TO messages_legacy;
            DROP INDEX IF EXISTS idx_messages_peer;
            CREATE TABLE messages (
                message_id INTEGER NOT NULL,
                peer_id INTEGER NOT NULL,
                is_group INTEGER NOT NULL,
                sender_id INTEGER NOT NULL,
                content TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                message_type TEXT NOT NULL DEFAULT 'text',
                PRIMARY KEY (is_group, message_id)
            );
            INSERT OR IGNORE INTO messages
                (message_id, peer_id, is_group, sender_id, content, timestamp, message_type)
            SELECT
                message_id, peer_id, is_group, sender_id, content, timestamp, message_type
            FROM messages_legacy;
            DROP TABLE messages_legacy;
            "#,
        )?;
        tx.commit()?;
        Ok(())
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

    /// 在阻塞线程池中执行 SQLite 操作，避免阻塞 Tokio 异步线程。
    async fn run_blocking<T, F>(&self, f: F) -> anyhow::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> anyhow::Result<T> + Send + 'static,
    {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let guard = conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            f(&guard)
        })
        .await
        .map_err(|e| anyhow::anyhow!("storage task join failed: {e}"))?
    }

    // --- sync_meta ---

    pub async fn get_sync_meta(&self, key: &str) -> anyhow::Result<Option<String>> {
        let key = key.to_string();
        self.run_blocking(move |conn| {
            let mut stmt = conn.prepare("SELECT value FROM sync_meta WHERE key = ?1")?;
            let mut rows = stmt.query(params![key])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
        .await
    }

    pub async fn get_sync_meta_i64(&self, key: &str) -> anyhow::Result<i64> {
        match self.get_sync_meta(key).await? {
            Some(v) => Ok(v.parse().unwrap_or(0)),
            None => Ok(0),
        }
    }

    pub async fn set_sync_meta(&self, key: &str, value: &str) -> anyhow::Result<()> {
        let key = key.to_string();
        let value = value.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO sync_meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn set_sync_meta_i64(&self, key: &str, value: i64) -> anyhow::Result<()> {
        self.set_sync_meta(key, &value.to_string()).await
    }

    // --- sessions ---

    /// 保存登录会话（仅保留当前活跃账号的会话；敏感值不写入日志）。
    pub async fn save_session(&self, user_id: u32, session_id: &str) -> anyhow::Result<()> {
        let session_id = session_id.to_string();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute("DELETE FROM sessions WHERE user_id != ?1", params![user_id])?;
            tx.execute(
                "INSERT INTO sessions (user_id, session_id) VALUES (?1, ?2)
                 ON CONFLICT(user_id) DO UPDATE SET session_id = excluded.session_id",
                params![user_id, session_id],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn load_session(&self, user_id: u32) -> anyhow::Result<Option<String>> {
        self.run_blocking(move |conn| {
            let mut stmt = conn.prepare("SELECT session_id FROM sessions WHERE user_id = ?1")?;
            let mut rows = stmt.query(params![user_id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
        .await
    }

    /// 获取本地保存的会话，用于启动时自动登录校验。
    pub async fn load_saved_session(&self) -> anyhow::Result<Option<(u32, String)>> {
        self.run_blocking(move |conn| {
            let mut stmt = conn
                .prepare("SELECT user_id, session_id FROM sessions ORDER BY rowid DESC LIMIT 1")?;
            let mut rows = stmt.query([])?;
            if let Some(row) = rows.next()? {
                Ok(Some((row.get(0)?, row.get(1)?)))
            } else {
                Ok(None)
            }
        })
        .await
    }

    pub async fn clear_session(&self, user_id: u32) -> anyhow::Result<()> {
        self.run_blocking(move |conn| {
            conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user_id])?;
            Ok(())
        })
        .await
    }

    pub async fn clear_all_sessions(&self) -> anyhow::Result<()> {
        self.run_blocking(move |conn| {
            conn.execute("DELETE FROM sessions", [])?;
            Ok(())
        })
        .await
    }

    // --- contacts ---

    pub async fn upsert_contacts(&self, contacts: &ContactList) -> anyhow::Result<()> {
        let contacts = contacts.clone();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            upsert_contacts_exec(&tx, &contacts)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn load_contacts(&self) -> anyhow::Result<ContactList> {
        self.run_blocking(|conn| {
            let mut friends = Vec::new();
            {
                let mut stmt = conn
                    .prepare("SELECT user_id, username, avatar_url FROM users ORDER BY username")?;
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
        })
        .await
    }

    pub async fn get_user(&self, user_id: u32) -> anyhow::Result<Option<UserSimpleInfo>> {
        self.run_blocking(move |conn| {
            let mut stmt =
                conn.prepare("SELECT user_id, username, avatar_url FROM users WHERE user_id = ?1")?;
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
        })
        .await
    }

    pub async fn set_user_online(&self, user_id: u32, online: bool) -> anyhow::Result<()> {
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE users SET online = ?1 WHERE user_id = ?2",
                params![online as i32, user_id],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn get_avatar_local_path(&self, user_id: u32) -> anyhow::Result<Option<String>> {
        self.run_blocking(move |conn| {
            let mut stmt =
                conn.prepare("SELECT avatar_local_path FROM users WHERE user_id = ?1")?;
            let mut rows = stmt.query(params![user_id])?;
            if let Some(row) = rows.next()? {
                Ok(row.get(0)?)
            } else {
                Ok(None)
            }
        })
        .await
    }

    /// 原子写入头像文件并更新本地记录；扩展名仅允许受支持的图片类型。
    pub async fn save_avatar(
        &self,
        user_id: u32,
        data: &[u8],
        ext: &str,
    ) -> anyhow::Result<String> {
        if data.is_empty() || data.len() > MAX_AVATAR_BYTES {
            anyhow::bail!("avatar size out of range");
        }
        if !matches!(ext, "png" | "jpg" | "webp") {
            anyhow::bail!("unsupported avatar extension: {ext}");
        }
        let data = data.to_vec();
        let ext = ext.to_string();
        let path = self
            .data_dir
            .join("avatars")
            .join(format!("{}.{}", user_id, ext));
        let write_path = path.clone();
        let temp_path = self.data_dir.join("avatars").join(format!(
            ".{}.{}.{}.tmp",
            user_id,
            ext,
            std::process::id()
        ));
        let temp_clone = temp_path.clone();
        tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            std::fs::write(&temp_clone, &data)?;
            std::fs::rename(&temp_clone, &write_path)?;
            Ok(())
        })
        .await
        .map_err(|e| anyhow::anyhow!("avatar write task failed: {e}"))??;

        let path_str = path.to_string_lossy().to_string();
        let path_for_db = path_str.clone();
        let db_path_str = self.data_dir.join("avatars").to_string_lossy().to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO users (user_id, username, avatar_url, avatar_local_path)
                 VALUES (?1, '', '', ?2)
                 ON CONFLICT(user_id) DO UPDATE SET avatar_local_path = excluded.avatar_local_path",
                params![user_id, path_for_db],
            )?;
            prune_avatar_cache(Path::new(&db_path_str), MAX_AVATAR_CACHE_BYTES)?;
            Ok(())
        })
        .await?;
        Ok(path_str)
    }

    pub async fn set_avatar_local_path(&self, user_id: u32, path: &str) -> anyhow::Result<()> {
        let path = path.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE users SET avatar_local_path = ?1 WHERE user_id = ?2",
                params![path, user_id],
            )?;
            Ok(())
        })
        .await
    }

    // --- messages ---

    pub async fn upsert_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        messages: &[SessionMessage],
    ) -> anyhow::Result<()> {
        if messages.is_empty() {
            return Ok(());
        }
        let messages = messages.to_vec();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            Self::upsert_messages_tx(&tx, peer_id, is_group, &messages)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// 在同步批次事务内写入消息并更新同步游标，保证“消息落库”和“游标推进”原子一致。
    pub async fn apply_sync_batch(
        &self,
        is_group: bool,
        pairs: &[uchat_model::IdMessagePair],
        timestamp_meta_key: &str,
        id_meta_key: &str,
        cursor: (i64, u64),
    ) -> anyhow::Result<()> {
        if pairs.is_empty() {
            return Ok(());
        }
        let pairs = pairs.to_vec();
        let ts_key = timestamp_meta_key.to_string();
        let id_key = id_meta_key.to_string();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            for pair in &pairs {
                Self::upsert_messages_tx(
                    &tx,
                    pair.id,
                    is_group,
                    std::slice::from_ref(&pair.message),
                )?;
            }
            Self::set_sync_meta_tx(&tx, &ts_key, &cursor.0.to_string())?;
            Self::set_sync_meta_tx(&tx, &id_key, &cursor.1.to_string())?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    fn set_sync_meta_tx(tx: &rusqlite::Transaction, key: &str, value: &str) -> anyhow::Result<()> {
        tx.execute(
            "INSERT INTO sync_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    fn upsert_messages_tx(
        tx: &rusqlite::Transaction,
        peer_id: u32,
        is_group: bool,
        messages: &[SessionMessage],
    ) -> anyhow::Result<()> {
        let mut max_key: Option<(i64, u64)> = None;
        let mut last_message = String::new();
        for msg in messages {
            tx.execute(
                "INSERT INTO messages (message_id, peer_id, is_group, sender_id, content, timestamp, message_type, reply_to_message_id, mentions)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(is_group, message_id) DO UPDATE SET
                   content = excluded.content,
                   message_type = excluded.message_type,
                   reply_to_message_id = excluded.reply_to_message_id,
                   mentions = excluded.mentions",
                params![
                    msg.message_id as i64,
                    peer_id,
                    is_group as i32,
                    msg.sender_id,
                    msg.message,
                    msg.timestamp,
                    msg.message_type.to_string(),
                    msg.reply_to_message_id.and_then(|v| i64::try_from(v).ok()),
                    mentions_to_json(&msg.mentions),
                ],
            )?;
            let key = (msg.timestamp, msg.message_id);
            if max_key.is_none_or(|current| key >= current) {
                max_key = Some(key);
                last_message = msg.message.clone();
            }
        }
        if let Some((max_ts, _)) = max_key {
            tx.execute(
                "INSERT INTO conversations (peer_id, is_group, last_message, last_ts)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(peer_id, is_group) DO UPDATE SET
                   last_message = CASE WHEN excluded.last_ts >= conversations.last_ts
                                       THEN excluded.last_message ELSE conversations.last_message END,
                   last_ts = MAX(conversations.last_ts, excluded.last_ts)",
                params![peer_id, is_group as i32, last_message, max_ts],
            )?;
        }
        Ok(())
    }

    pub async fn query_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        self.run_blocking(move |conn| {
            let limit = limit.max(1) as i64;
            let messages = match (before_ts, before_id) {
                (Some(ts), Some(id)) => {
                    let mut stmt = conn.prepare(
                        "SELECT message_id, sender_id, content, timestamp, message_type, reply_to_message_id, mentions
                         FROM messages
                         WHERE peer_id = ?1 AND is_group = ?2
                           AND (timestamp < ?3 OR (timestamp = ?3 AND message_id < ?4))
                         ORDER BY timestamp DESC, message_id DESC LIMIT ?5",
                    )?;
                    let rows = stmt.query_map(
                        params![peer_id, is_group as i32, ts, id as i64, limit],
                        map_message_row,
                    )?;
                    collect_messages(rows)?
                }
                (Some(ts), None) => {
                    let mut stmt = conn.prepare(
                        "SELECT message_id, sender_id, content, timestamp, message_type, reply_to_message_id, mentions
                         FROM messages
                         WHERE peer_id = ?1 AND is_group = ?2 AND timestamp < ?3
                         ORDER BY timestamp DESC, message_id DESC LIMIT ?4",
                    )?;
                    let rows = stmt.query_map(
                        params![peer_id, is_group as i32, ts, limit],
                        map_message_row,
                    )?;
                    collect_messages(rows)?
                }
                (None, _) => {
                    let mut stmt = conn.prepare(
                        "SELECT message_id, sender_id, content, timestamp, message_type, reply_to_message_id, mentions
                         FROM messages
                         WHERE peer_id = ?1 AND is_group = ?2
                         ORDER BY timestamp DESC, message_id DESC LIMIT ?3",
                    )?;
                    let rows =
                        stmt.query_map(params![peer_id, is_group as i32, limit], map_message_row)?;
                    collect_messages(rows)?
                }
            };
            Ok(messages)
        })
        .await
    }

    /// Backward-compatible API used by legacy FFI.
    pub async fn load_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        limit: u32,
        offset: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        self.run_blocking(move |conn| {
            let start = (offset * limit) as i64;
            let mut stmt = conn.prepare(
                "SELECT message_id, sender_id, content, timestamp, message_type, reply_to_message_id, mentions
                 FROM messages
                 WHERE peer_id = ?1 AND is_group = ?2
                 ORDER BY timestamp ASC, message_id ASC LIMIT ?3 OFFSET ?4",
            )?;
            let rows = stmt.query_map(
                params![peer_id, is_group as i32, limit, start],
                map_message_row,
            )?;
            collect_messages(rows)
        })
        .await
    }

    pub async fn get_latest_message_cursor(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<(i64, u64)> {
        self.run_blocking(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT timestamp, message_id FROM messages
                 WHERE peer_id = ?1 AND is_group = ?2
                 ORDER BY timestamp DESC, message_id DESC LIMIT 1",
            )?;
            let mut rows = stmt.query(params![peer_id, is_group as i32])?;
            if let Some(row) = rows.next()? {
                let ts: i64 = row.get(0)?;
                let id: i64 = row.get(1)?;
                Ok((ts, id.max(0) as u64))
            } else {
                Ok((0, 0))
            }
        })
        .await
    }

    pub async fn load_conversations(&self) -> anyhow::Result<Vec<Conversation>> {
        self.run_blocking(|conn| {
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
                    avatar_path: if is_group != 0 { None } else { row.get(6)? },
                })
            })?;
            let mut convs = Vec::new();
            for row in rows {
                convs.push(row?);
            }
            Ok(convs)
        })
        .await
    }

    pub async fn mark_conversation_read(&self, peer_id: u32, is_group: bool) -> anyhow::Result<()> {
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE conversations SET unread_count = 0 WHERE peer_id = ?1 AND is_group = ?2",
                params![peer_id, is_group as i32],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn increment_unread(&self, peer_id: u32, is_group: bool) -> anyhow::Result<()> {
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO conversations (peer_id, is_group, unread_count)
                 VALUES (?1, ?2, 1)
                 ON CONFLICT(peer_id, is_group) DO UPDATE SET
                   unread_count = conversations.unread_count + 1",
                params![peer_id, is_group as i32],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn save_contacts(&self, contacts: &ContactList) -> anyhow::Result<()> {
        self.upsert_contacts(contacts).await
    }

    /// 本地消息搜索：关键字 + 可选会话过滤 + keyset 分页（按时间倒序）。
    pub async fn search_messages(
        &self,
        query: &str,
        peer_id: Option<u32>,
        is_group: Option<bool>,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<MessageSearchHit>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");
        let limit = limit.clamp(1, 100) as i64;
        let before_id = before_id.and_then(|v| i64::try_from(v).ok());
        self.run_blocking(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT peer_id, is_group, message_id, sender_id, content, timestamp,
                        message_type, reply_to_message_id, mentions
                 FROM messages
                 WHERE content LIKE ?1 ESCAPE '\\'
                   AND (?2 IS NULL OR peer_id = ?2)
                   AND (?3 IS NULL OR is_group = ?3)
                   AND (?4 IS NULL OR timestamp < ?4 OR
                        (timestamp = ?4 AND message_id < COALESCE(?5, 9223372036854775807)))
                 ORDER BY timestamp DESC, message_id DESC
                 LIMIT ?6",
            )?;
            let rows = stmt.query_map(
                params![
                    pattern,
                    peer_id,
                    is_group.map(|v| if v { 1 } else { 0 }),
                    before_ts,
                    before_id,
                    limit,
                ],
                map_search_row,
            )?;
            let mut result = Vec::new();
            for row in rows {
                result.push(row?);
            }
            Ok(result)
        })
        .await
    }

    /// 应用消息变更（编辑/撤回）并推进变更游标，事务保证原子一致。
    pub async fn apply_message_changes(
        &self,
        changes: &[MessageChange],
        cursor: (i64, u64, bool),
    ) -> anyhow::Result<()> {
        let changes = changes.to_vec();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            for change in &changes {
                let msg = &change.message;
                tx.execute(
                    "INSERT INTO messages
                       (message_id, peer_id, is_group, sender_id, content, timestamp, message_type, reply_to_message_id, mentions)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(is_group, message_id) DO UPDATE SET
                       content = excluded.content,
                       message_type = excluded.message_type,
                       reply_to_message_id = excluded.reply_to_message_id,
                       mentions = excluded.mentions",
                    params![
                        msg.message_id as i64,
                        change.peer_id,
                        change.is_group as i32,
                        msg.sender_id,
                        msg.message,
                        msg.timestamp,
                        msg.message_type.to_string(),
                        msg.reply_to_message_id.and_then(|v| i64::try_from(v).ok()),
                        mentions_to_json(&msg.mentions),
                    ],
                )?;
                tx.execute(
                    "INSERT INTO conversations (peer_id, is_group, last_message, last_ts)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(peer_id, is_group) DO UPDATE SET
                       last_message = CASE WHEN excluded.last_ts >= conversations.last_ts
                                           THEN excluded.last_message ELSE conversations.last_message END,
                       last_ts = MAX(conversations.last_ts, excluded.last_ts)",
                    params![change.peer_id, change.is_group as i32, msg.message, msg.timestamp],
                )?;
            }
            Self::set_sync_meta_tx(&tx, "last_message_change_ts", &cursor.0.to_string())?;
            Self::set_sync_meta_tx(&tx, "last_message_change_id", &cursor.1.to_string())?;
            Self::set_sync_meta_tx(
                &tx,
                "last_message_change_group",
                if cursor.2 { "1" } else { "0" },
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    // --- outbox (offline send queue) ---

    pub async fn enqueue_outbox(
        &self,
        client_id: u64,
        peer_id: u32,
        is_group: bool,
        content: &str,
        created_at: i64,
    ) -> anyhow::Result<()> {
        self.enqueue_message_outbox(client_id, peer_id, is_group, content, created_at, None, &[])
            .await
    }

    pub async fn enqueue_message_outbox(
        &self,
        client_id: u64,
        peer_id: u32,
        is_group: bool,
        content: &str,
        created_at: i64,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) -> anyhow::Result<()> {
        let content = content.to_string();
        let reply = reply_to_message_id.and_then(|v| i64::try_from(v).ok());
        let mentions = mentions_to_json(mentions);
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO outbox
                 (client_id, peer_id, is_group, content, created_at, attempts,
                  message_type, reply_to_message_id, mentions)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, 'text', ?6, ?7)",
                params![
                    client_id as i64,
                    peer_id,
                    is_group as i32,
                    content,
                    created_at,
                    reply,
                    mentions,
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn enqueue_media_outbox(
        &self,
        client_id: u64,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        payload: &[u8],
        created_at: i64,
    ) -> anyhow::Result<()> {
        let file_name = file_name.to_string();
        let payload = payload.to_vec();
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO outbox
                 (client_id, peer_id, is_group, content, created_at, attempts,
                  message_type, file_name, payload)
                 VALUES (?1, ?2, ?3, '', ?4, 0, 'media', ?5, ?6)",
                params![
                    client_id as i64,
                    peer_id,
                    is_group as i32,
                    created_at,
                    file_name,
                    payload
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn remove_outbox(&self, client_id: u64) -> anyhow::Result<()> {
        self.run_blocking(move |conn| {
            conn.execute(
                "DELETE FROM outbox WHERE client_id = ?1",
                params![client_id as i64],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn increment_outbox_attempts(&self, client_id: u64) -> anyhow::Result<()> {
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE outbox SET attempts = attempts + 1 WHERE client_id = ?1",
                params![client_id as i64],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn list_outbox(&self) -> anyhow::Result<Vec<OutboxMessage>> {
        self.run_blocking(|conn| {
            let mut stmt = conn.prepare(
                "SELECT client_id, peer_id, is_group, content, created_at, attempts,
                        message_type, file_name, payload, reply_to_message_id, mentions
                 FROM outbox ORDER BY created_at ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(OutboxMessage {
                    client_id: row.get::<_, i64>(0)? as u64,
                    peer_id: row.get(1)?,
                    is_group: row.get::<_, i32>(2)? != 0,
                    content: row.get(3)?,
                    created_at: row.get(4)?,
                    attempts: row.get::<_, i32>(5)? as u32,
                    message_type: row.get(6)?,
                    file_name: row.get(7)?,
                    payload: row.get(8)?,
                    reply_to_message_id: row
                        .get::<_, Option<i64>>(9)?
                        .and_then(|v| u64::try_from(v).ok()),
                    mentions: mentions_from_json(&row.get::<_, String>(10)?),
                })
            })?;
            let mut list = Vec::new();
            for row in rows {
                list.push(row?);
            }
            Ok(list)
        })
        .await
    }

    /// 更新消息正文并返回更新后的消息（用于编辑/撤回广播）。
    pub async fn update_message_content(
        &self,
        peer_id: u32,
        is_group: bool,
        message_id: u64,
        content: &str,
    ) -> anyhow::Result<Option<SessionMessage>> {
        let content = content.to_string();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            let existing = {
                let mut stmt = tx.prepare(
                    "SELECT message_id, sender_id, timestamp, message_type, reply_to_message_id, mentions
                     FROM messages
                     WHERE peer_id = ?1 AND is_group = ?2 AND message_id = ?3",
                )?;
                let mut rows = stmt.query(params![peer_id, is_group as i32, message_id as i64])?;
                if let Some(row) = rows.next()? {
                    let type_str: String = row.get(3)?;
                    Some(SessionMessage {
                        message_id: row.get::<_, i64>(0)? as u64,
                        sender_id: row.get(1)?,
                        message: content.clone(),
                        timestamp: row.get(2)?,
                        message_type: type_str.parse().unwrap_or(MessageType::Text),
                        reply_to_message_id: row
                            .get::<_, Option<i64>>(4)?
                            .and_then(|v| u64::try_from(v).ok()),
                        mentions: mentions_from_json(&row.get::<_, String>(5)?),
                    })
                } else {
                    None
                }
            };
            if existing.is_some() {
                tx.execute(
                    "UPDATE messages SET content = ?1
                     WHERE peer_id = ?2 AND is_group = ?3 AND message_id = ?4",
                    params![content, peer_id, is_group as i32, message_id as i64],
                )?;
                tx.execute(
                    "UPDATE conversations SET last_message = ?1
                     WHERE peer_id = ?2 AND is_group = ?3",
                    params![content, peer_id, is_group as i32],
                )?;
            }
            tx.commit()?;
            Ok(existing)
        })
        .await
    }

    /// 用服务器/WS 推送的最新聚合覆盖本地某条消息的表情回应。
    pub async fn replace_message_reactions(
        &self,
        message_id: u64,
        is_group: bool,
        reactions: &[ReactionGroup],
    ) -> anyhow::Result<()> {
        let reactions = reactions.to_vec();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            ReplaceReactionsTx::exec(&tx, message_id, is_group, &reactions)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn apply_reaction_updates(
        &self,
        updates: &[MessageReactionUpdate],
    ) -> anyhow::Result<()> {
        let updates = updates.to_vec();
        self.run_blocking(move |conn| {
            let tx = conn.unchecked_transaction()?;
            for update in &updates {
                ReplaceReactionsTx::exec(
                    &tx,
                    update.message_id,
                    update.is_group,
                    &update.reactions,
                )?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn load_conversation_reactions(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Vec<MessageReactionUpdate>> {
        self.run_blocking(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT r.message_id, r.emoji, r.user_ids
                 FROM message_reactions r
                 JOIN messages m
                   ON m.message_id = r.message_id AND m.is_group = r.is_group
                 WHERE m.peer_id = ?1 AND m.is_group = ?2
                 ORDER BY r.message_id, r.emoji",
            )?;
            let rows = stmt.query_map(params![peer_id, is_group as i32], |row| {
                Ok((
                    row.get::<_, i64>(0)? as u64,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?;
            let mut map: std::collections::HashMap<u64, Vec<ReactionGroup>> =
                std::collections::HashMap::new();
            for row in rows {
                let (message_id, emoji, users_json) = row?;
                let users: Vec<u32> = serde_json::from_str(&users_json).unwrap_or_default();
                map.entry(message_id).or_default().push(ReactionGroup {
                    emoji,
                    user_ids: users,
                });
            }
            let mut list: Vec<MessageReactionUpdate> = map
                .into_iter()
                .map(|(message_id, reactions)| MessageReactionUpdate {
                    message_id,
                    is_group,
                    reactions,
                })
                .collect();
            list.sort_by_key(|u| u.message_id);
            Ok(list)
        })
        .await
    }

    // --- legacy JSON migration (runs once) ---

    fn migrate_json_once(conn: &Connection, data_dir: &Path) -> anyhow::Result<()> {
        let done: Option<String> = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = 'legacy_json_migrated'",
                [],
                |row| row.get(0),
            )
            .ok();
        if done.as_deref() == Some("1") {
            return Ok(());
        }

        #[derive(serde::Deserialize, Default)]
        struct MessageStore {
            messages: Vec<SessionMessage>,
        }

        let tx = conn.unchecked_transaction()?;

        let contacts_path = data_dir.join("contacts.json");
        if contacts_path.exists() {
            let data = std::fs::read_to_string(&contacts_path)?;
            let contacts: ContactList = serde_json::from_str(&data)?;
            upsert_contacts_exec(&tx, &contacts)?;
        }

        let mut files: Vec<PathBuf> = std::fs::read_dir(data_dir)?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .collect();
        files.sort();
        for path in files {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let parsed = if let Some(raw) = name
                .strip_prefix("msg_u_")
                .and_then(|s| s.strip_suffix(".json"))
            {
                raw.parse::<u32>().ok().map(|id| (id, false))
            } else if let Some(raw) = name
                .strip_prefix("msg_g_")
                .and_then(|s| s.strip_suffix(".json"))
            {
                raw.parse::<u32>().ok().map(|id| (id, true))
            } else {
                None
            };
            let Some((peer_id, is_group)) = parsed else {
                continue;
            };
            let data = std::fs::read_to_string(&path)?;
            let store: MessageStore = serde_json::from_str(&data)?;
            // 直接复用当前外层事务写入。
            for msg in &store.messages {
                tx.execute(
                    "INSERT INTO messages (message_id, peer_id, is_group, sender_id, content, timestamp, message_type, reply_to_message_id, mentions)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(is_group, message_id) DO NOTHING",
                    params![
                        msg.message_id as i64,
                        peer_id,
                        is_group as i32,
                        msg.sender_id,
                        msg.message,
                        msg.timestamp,
                        msg.message_type.to_string(),
                        msg.reply_to_message_id.and_then(|v| i64::try_from(v).ok()),
                        mentions_to_json(&msg.mentions),
                    ],
                )?;
            }
            if let Some(last) = store
                .messages
                .iter()
                .max_by_key(|m| (m.timestamp, m.message_id))
            {
                tx.execute(
                    "INSERT INTO conversations (peer_id, is_group, last_message, last_ts)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(peer_id, is_group) DO UPDATE SET
                       last_message = CASE WHEN excluded.last_ts >= conversations.last_ts
                                           THEN excluded.last_message ELSE conversations.last_message END,
                       last_ts = MAX(conversations.last_ts, excluded.last_ts)",
                    params![peer_id, is_group as i32, last.message, last.timestamp],
                )?;
            }
        }

        tx.execute(
            "INSERT INTO sync_meta (key, value) VALUES ('legacy_json_migrated', '1')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }
}

struct ReplaceReactionsTx;

impl ReplaceReactionsTx {
    fn exec(
        conn: &rusqlite::Connection,
        message_id: u64,
        is_group: bool,
        reactions: &[ReactionGroup],
    ) -> anyhow::Result<()> {
        conn.execute(
            "DELETE FROM message_reactions WHERE message_id = ?1 AND is_group = ?2",
            params![message_id as i64, is_group as i32],
        )?;
        for group in reactions {
            if group.emoji.trim().is_empty() || group.user_ids.is_empty() {
                continue;
            }
            let users_json = serde_json::to_string(&group.user_ids)?;
            conn.execute(
                "INSERT OR REPLACE INTO message_reactions
                    (is_group, message_id, emoji, user_ids)
                 VALUES (?1, ?2, ?3, ?4)",
                params![is_group as i32, message_id as i64, group.emoji, users_json],
            )?;
        }
        Ok(())
    }
}

fn upsert_contacts_exec(conn: &Connection, contacts: &ContactList) -> anyhow::Result<()> {
    for friend in &contacts.friends {
        conn.execute(
            "INSERT INTO users (user_id, username, avatar_url) VALUES (?1, ?2, ?3)
             ON CONFLICT(user_id) DO UPDATE SET
               username = excluded.username,
               avatar_url = excluded.avatar_url",
            params![friend.user_id, friend.username, friend.avatar_url],
        )?;
    }
    for group in &contacts.groups {
        conn.execute(
            "INSERT INTO groups (group_id, title) VALUES (?1, ?2)
             ON CONFLICT(group_id) DO UPDATE SET title = excluded.title",
            params![group.group_id, group.title],
        )?;
    }
    Ok(())
}

fn prune_avatar_cache(dir: &Path, max_bytes: u64) -> anyhow::Result<()> {
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
    let mut total = 0u64;
    for entry in std::fs::read_dir(dir)? {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(m) if m.is_file() => m,
            _ => continue,
        };
        total += meta.len();
        files.push((
            meta.modified().unwrap_or(std::time::UNIX_EPOCH),
            meta.len(),
            path,
        ));
    }
    if total <= max_bytes {
        return Ok(());
    }
    files.sort_by_key(|(modified, _, _)| *modified);
    for (_, len, path) in files {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
    Ok(())
}

fn map_message_row(row: &rusqlite::Row) -> rusqlite::Result<SessionMessage> {
    let message_type_str: String = row.get(4)?;
    let message_type = message_type_str.parse().unwrap_or(MessageType::Text);
    let mentions_json: String = row.get(6)?;
    Ok(SessionMessage {
        message_id: row.get::<_, i64>(0)? as u64,
        sender_id: row.get(1)?,
        message: row.get(2)?,
        timestamp: row.get(3)?,
        message_type,
        reply_to_message_id: row
            .get::<_, Option<i64>>(5)?
            .and_then(|v| u64::try_from(v).ok()),
        mentions: mentions_from_json(&mentions_json),
    })
}

fn map_search_row(row: &rusqlite::Row) -> rusqlite::Result<MessageSearchHit> {
    let message_type_str: String = row.get(6)?;
    let mentions_json: String = row.get(8)?;
    Ok(MessageSearchHit {
        peer_id: row.get(0)?,
        is_group: row.get::<_, i32>(1)? != 0,
        message: SessionMessage {
            message_id: row.get::<_, i64>(2)? as u64,
            sender_id: row.get(3)?,
            message: row.get(4)?,
            timestamp: row.get(5)?,
            message_type: message_type_str.parse().unwrap_or(MessageType::Text),
            reply_to_message_id: row
                .get::<_, Option<i64>>(7)?
                .and_then(|v| u64::try_from(v).ok()),
            mentions: mentions_from_json(&mentions_json),
        },
    })
}

fn mentions_to_json(mentions: &[u32]) -> String {
    serde_json::to_string(mentions).unwrap_or_else(|_| "[]".to_string())
}

fn mentions_from_json(value: &str) -> Vec<u32> {
    serde_json::from_str(value).unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use uchat_model::{IdMessagePair, MessageType};

    fn temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "uchat-client-{}-{}-{}",
            prefix,
            std::process::id(),
            nanos
        ))
    }

    async fn temp_storage() -> (Storage, PathBuf) {
        let dir = temp_dir("test");
        let storage = Storage::new(dir.to_string_lossy().as_ref()).unwrap();
        (storage, dir)
    }

    fn msg(id: u64, timestamp: i64, text: &str) -> SessionMessage {
        SessionMessage {
            message_id: id,
            message_type: MessageType::Text,
            sender_id: 1,
            message: text.to_string(),
            timestamp,
            reply_to_message_id: None,
            mentions: Vec::new(),
        }
    }

    #[tokio::test]
    async fn new_sets_schema_user_version() {
        let (storage, dir) = temp_storage().await;
        let version = storage
            .run_blocking(|conn| {
                Ok(conn.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))?)
            })
            .await
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn upsert_messages_does_not_advance_sync_cursor() {
        let (storage, dir) = temp_storage().await;
        storage
            .set_sync_meta_i64("last_message_ts", 42)
            .await
            .unwrap();
        storage
            .upsert_messages(7, false, &[msg(1, 1_700_000_000_000, "hi")])
            .await
            .unwrap();
        assert_eq!(
            storage.get_sync_meta_i64("last_message_ts").await.unwrap(),
            42
        );
        assert_eq!(
            storage
                .query_messages(7, false, None, None, 10)
                .await
                .unwrap()
                .len(),
            1
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn same_timestamp_pagination_uses_message_id_tiebreaker() {
        let (storage, dir) = temp_storage().await;
        let ts = 1_700_000_000_000;
        storage
            .upsert_messages(
                1,
                false,
                &[msg(1, ts, "a"), msg(2, ts, "b"), msg(3, ts, "c")],
            )
            .await
            .unwrap();

        let latest = storage
            .query_messages(1, false, None, None, 2)
            .await
            .unwrap();
        assert_eq!(
            latest.iter().map(|m| m.message_id).collect::<Vec<_>>(),
            vec![2, 3]
        );
        let older = storage
            .query_messages(1, false, Some(ts), Some(2), 10)
            .await
            .unwrap();
        assert_eq!(
            older.iter().map(|m| m.message_id).collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(
            storage.get_latest_message_cursor(1, false).await.unwrap(),
            (ts, 3)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn private_and_group_message_ids_do_not_collide() {
        let (storage, dir) = temp_storage().await;
        let ts = 1_700_000_000_000;
        storage
            .upsert_messages(1, false, &[msg(5, ts, "private")])
            .await
            .unwrap();
        storage
            .upsert_messages(2, true, &[msg(5, ts, "group")])
            .await
            .unwrap();

        let private = storage
            .query_messages(1, false, None, None, 10)
            .await
            .unwrap();
        let group = storage
            .query_messages(2, true, None, None, 10)
            .await
            .unwrap();
        assert_eq!(private[0].message, "private");
        assert_eq!(group[0].message, "group");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn legacy_single_column_primary_key_is_migrated() {
        let dir = temp_dir("legacy");
        std::fs::create_dir_all(&dir).unwrap();
        {
            let conn = Connection::open(dir.join("uchat.db")).unwrap();
            conn.execute_batch(
                "CREATE TABLE messages (
                    message_id INTEGER PRIMARY KEY,
                    peer_id INTEGER NOT NULL,
                    is_group INTEGER NOT NULL,
                    sender_id INTEGER NOT NULL,
                    content TEXT NOT NULL,
                    timestamp INTEGER NOT NULL,
                    message_type TEXT NOT NULL DEFAULT 'text'
                );
                INSERT INTO messages VALUES (9, 1, 0, 1, 'legacy', 1000, 'text');",
            )
            .unwrap();
        }

        let storage = Storage::new(dir.to_string_lossy().as_ref()).unwrap();
        let messages = storage
            .query_messages(1, false, None, None, 10)
            .await
            .unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].message, "legacy");
        storage
            .upsert_messages(2, true, &[msg(9, 1000, "group")])
            .await
            .unwrap();
        assert_eq!(
            storage
                .query_messages(2, true, None, None, 10)
                .await
                .unwrap()[0]
                .message,
            "group"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn apply_sync_batch_commits_messages_and_cursor_together() {
        let (storage, dir) = temp_storage().await;
        let ts = 1_700_000_000_000;
        let pairs = vec![
            IdMessagePair {
                id: 10,
                message: msg(21, ts, "from 10"),
            },
            IdMessagePair {
                id: 11,
                message: msg(22, ts + 1, "from 11"),
            },
        ];
        storage
            .apply_sync_batch(
                false,
                &pairs,
                "last_message_ts",
                "last_message_id",
                (ts + 1, 22),
            )
            .await
            .unwrap();

        assert_eq!(
            storage.get_sync_meta_i64("last_message_ts").await.unwrap(),
            ts + 1
        );
        assert_eq!(
            storage
                .get_sync_meta("last_message_id")
                .await
                .unwrap()
                .as_deref(),
            Some("22")
        );
        assert_eq!(
            storage
                .query_messages(10, false, None, None, 10)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            storage
                .query_messages(11, false, None, None, 10)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            storage.get_latest_message_cursor(11, false).await.unwrap(),
            (ts + 1, 22)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn json_migration_runs_once_and_preserves_files() {
        let dir = temp_dir("json");
        std::fs::create_dir_all(&dir).unwrap();
        let contacts = ContactList {
            friends: vec![UserSimpleInfo {
                user_id: 7,
                username: "alice".to_string(),
                avatar_url: "http://127.0.0.1/a.png".to_string(),
            }],
            groups: vec![],
        };
        std::fs::write(
            dir.join("contacts.json"),
            serde_json::to_string(&contacts).unwrap(),
        )
        .unwrap();
        std::fs::write(
            dir.join("msg_u_7.json"),
            serde_json::to_string(&serde_json::json!({
                "messages": [msg(1, 1000, "first")]
            }))
            .unwrap(),
        )
        .unwrap();

        {
            let storage = Storage::new(dir.to_string_lossy().as_ref()).unwrap();
            assert_eq!(storage.load_contacts().await.unwrap().friends.len(), 1);
            assert_eq!(
                storage
                    .query_messages(7, false, None, None, 10)
                    .await
                    .unwrap()
                    .len(),
                1
            );
        }
        // 第二次启动不应再次导入新增的 JSON 内容。
        std::fs::write(
            dir.join("msg_u_7.json"),
            serde_json::to_string(&serde_json::json!({
                "messages": [msg(1, 1000, "first"), msg(2, 2000, "late")]
            }))
            .unwrap(),
        )
        .unwrap();
        {
            let storage = Storage::new(dir.to_string_lossy().as_ref()).unwrap();
            let messages = storage
                .query_messages(7, false, None, None, 10)
                .await
                .unwrap();
            assert_eq!(messages.len(), 1);
            assert!(dir.join("contacts.json").exists());
            assert!(dir.join("msg_u_7.json").exists());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn invalid_json_migration_keeps_file_and_can_retry() {
        let dir = temp_dir("json-retry");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("msg_u_7.json");
        std::fs::write(&path, "{ not-json").unwrap();
        assert!(Storage::new(dir.to_string_lossy().as_ref()).is_err());
        assert!(path.exists());
        // 修正文件后再次启动能够完成迁移。
        std::fs::write(
            &path,
            serde_json::to_string(&serde_json::json!({
                "messages": [msg(1, 1000, "retry")]
            }))
            .unwrap(),
        )
        .unwrap();
        let storage = Storage::new(dir.to_string_lossy().as_ref()).unwrap();
        assert_eq!(
            storage
                .query_messages(7, false, None, None, 10)
                .await
                .unwrap()[0]
                .message,
            "retry"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn avatar_save_rejects_bad_ext_and_caps_cache() {
        let (storage, dir) = temp_storage().await;
        assert!(storage.save_avatar(1, b"data", "exe").await.is_err());
        let path = storage.save_avatar(1, b"png-data", "png").await.unwrap();
        assert!(Path::new(&path).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn outbox_roundtrip_and_schema_v2() {
        let (storage, dir) = temp_storage().await;
        let version = storage
            .run_blocking(|conn| {
                Ok(conn.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))?)
            })
            .await
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        storage
            .enqueue_outbox(42, 7, false, "offline", 123)
            .await
            .unwrap();
        let list = storage.list_outbox().await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].client_id, 42);
        assert_eq!(list[0].content, "offline");
        storage.increment_outbox_attempts(42).await.unwrap();
        assert_eq!(storage.list_outbox().await.unwrap()[0].attempts, 1);
        storage.remove_outbox(42).await.unwrap();
        storage
            .enqueue_media_outbox(43, 8, true, "a.png", b"png-bytes", 124)
            .await
            .unwrap();
        let media = storage.list_outbox().await.unwrap();
        assert_eq!(media.len(), 1);
        assert_eq!(media[0].message_type, "media");
        assert_eq!(media[0].file_name.as_deref(), Some("a.png"));
        assert_eq!(media[0].payload.as_deref(), Some(b"png-bytes".as_slice()));
        storage.remove_outbox(43).await.unwrap();
        assert!(storage.list_outbox().await.unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn reply_and_mentions_roundtrip_and_search() {
        let (storage, dir) = temp_storage().await;
        let mut first = msg(1, 1000, "hello 100% world");
        first.reply_to_message_id = Some(99);
        first.mentions = vec![2, 3];
        let mut second = msg(2, 2000, "second msg");
        second.sender_id = 2;
        storage
            .upsert_messages(7, true, &[first.clone(), second])
            .await
            .unwrap();
        let loaded = storage
            .query_messages(7, true, None, None, 10)
            .await
            .unwrap();
        assert_eq!(loaded[0].reply_to_message_id, Some(99));
        assert_eq!(loaded[0].mentions, vec![2, 3]);

        // 编辑内容后保留回复/提及元数据。
        let updated = storage
            .update_message_content(7, true, 1, "edited 100% world")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.reply_to_message_id, Some(99));
        assert_eq!(updated.mentions, vec![2, 3]);

        // 关键字搜索需转义 LIKE 通配符，并支持会话过滤与分页。
        let hit = storage
            .search_messages("100%", Some(7), Some(true), None, None, 10)
            .await
            .unwrap();
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].message.message_id, 1);
        assert!(
            storage
                .search_messages("100%", Some(8), Some(true), None, None, 10)
                .await
                .unwrap()
                .is_empty()
        );
        let page1 = storage
            .search_messages("msg", None, None, None, None, 1)
            .await
            .unwrap();
        assert_eq!(page1.len(), 1);
        assert_eq!(page1[0].message.message_id, 2);
        let page2 = storage
            .search_messages(
                "msg",
                None,
                None,
                Some(page1[0].message.timestamp),
                Some(page1[0].message.message_id),
                10,
            )
            .await
            .unwrap();
        assert!(page2.is_empty());
        assert!(
            storage
                .search_messages("   ", None, None, None, None, 10)
                .await
                .unwrap()
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn outbox_persists_reply_and_mentions() {
        let (storage, dir) = temp_storage().await;
        storage
            .enqueue_message_outbox(77, 9, true, "hi @bob", 456, Some(12), &[3, 4])
            .await
            .unwrap();
        let list = storage.list_outbox().await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].reply_to_message_id, Some(12));
        assert_eq!(list[0].mentions, vec![3, 4]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn message_reactions_roundtrip_and_schema_v5() {
        let (storage, dir) = temp_storage().await;
        let version = storage
            .run_blocking(|conn| {
                Ok(conn.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))?)
            })
            .await
            .unwrap();
        assert_eq!(version, 5);
        storage
            .upsert_messages(7, true, &[msg(1, 1000, "hi")])
            .await
            .unwrap();
        storage
            .replace_message_reactions(
                1,
                true,
                &[ReactionGroup {
                    emoji: "👍".to_string(),
                    user_ids: vec![2, 3],
                }],
            )
            .await
            .unwrap();
        let loaded = storage.load_conversation_reactions(7, true).await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].message_id, 1);
        assert_eq!(loaded[0].reactions[0].emoji, "👍");
        assert_eq!(loaded[0].reactions[0].user_ids, vec![2, 3]);
        storage
            .replace_message_reactions(1, true, &[])
            .await
            .unwrap();
        assert!(
            storage
                .load_conversation_reactions(7, true)
                .await
                .unwrap()
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
