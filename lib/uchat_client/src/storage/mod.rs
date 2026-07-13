use std::path::PathBuf;
use uchat_model::{ContactList, SessionMessage};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct Storage {
    data_dir: PathBuf,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct MessageStore {
    messages: Vec<SessionMessage>,
}

impl Storage {
    pub fn new(data_dir: &str) -> anyhow::Result<Self> {
        let dir = PathBuf::from(data_dir);
        std::fs::create_dir_all(&dir)?;
        Ok(Self { data_dir: dir })
    }

    fn file_path(&self, name: &str) -> PathBuf {
        self.data_dir.join(format!("{}.json", name))
    }

    fn read_json<T: for<'de> Deserialize<'de>>(&self, name: &str) -> anyhow::Result<T> {
        let path = self.file_path(name);
        if !path.exists() {
            return Err(anyhow::anyhow!("file not found: {}", path.display()));
        }
        let data = std::fs::read_to_string(&path)?;
        Ok(serde_json::from_str(&data)?)
    }

    fn write_json<T: Serialize>(&self, name: &str, value: &T) -> anyhow::Result<()> {
        let path = self.file_path(name);
        let data = serde_json::to_string_pretty(value)?;
        std::fs::write(&path, data)?;
        Ok(())
    }

    pub fn save_session(&self, user_id: u32, session_id: &str) -> anyhow::Result<()> {
        let mut sessions: std::collections::HashMap<u32, String> = self
            .read_json("sessions")
            .unwrap_or_default();
        sessions.insert(user_id, session_id.to_string());
        self.write_json("sessions", &sessions)
    }

    pub fn load_session(&self, user_id: u32) -> anyhow::Result<Option<String>> {
        let sessions: std::collections::HashMap<u32, String> = self
            .read_json("sessions")
            .unwrap_or_default();
        Ok(sessions.get(&user_id).cloned())
    }

    pub fn clear_session(&self, user_id: u32) -> anyhow::Result<()> {
        let mut sessions: std::collections::HashMap<u32, String> = self
            .read_json("sessions")
            .unwrap_or_default();
        sessions.remove(&user_id);
        self.write_json("sessions", &sessions)
    }

    pub fn save_contacts(&self, contacts: &ContactList) -> anyhow::Result<()> {
        self.write_json("contacts", contacts)
    }

    pub fn load_contacts(&self) -> anyhow::Result<ContactList> {
        self.read_json("contacts").or_else(|_| Ok(ContactList {
            friends: Vec::new(),
            groups: Vec::new(),
        }))
    }

    pub fn save_messages(&self, peer_id: u32, is_group: bool, messages: &[SessionMessage]) -> anyhow::Result<()> {
        let key = format!("msg_{}_{}", if is_group { "g" } else { "u" }, peer_id);
        let mut store: MessageStore = self.read_json(&key).unwrap_or_default();
        for msg in messages {
            if !store.messages.iter().any(|m| m.message_id == msg.message_id) {
                store.messages.push(msg.clone());
            }
        }
        store.messages.sort_by_key(|m| m.timestamp);
        self.write_json(&key, &store)
    }

    pub fn load_messages(&self, peer_id: u32, is_group: bool, limit: u32, offset: u32) -> anyhow::Result<Vec<SessionMessage>> {
        let key = format!("msg_{}_{}", if is_group { "g" } else { "u" }, peer_id);
        let store: MessageStore = self.read_json(&key).unwrap_or_default();
        let start = (offset * limit) as usize;
        let end = (start + limit as usize).min(store.messages.len());
        if start >= store.messages.len() {
            return Ok(Vec::new());
        }
        Ok(store.messages[start..end].to_vec())
    }

    pub fn clone_handle(&self) -> Self {
        Self {
            data_dir: self.data_dir.clone(),
        }
    }
}
