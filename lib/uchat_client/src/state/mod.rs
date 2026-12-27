use crate::storage::Storage;
use std::collections::HashMap;
use uchat_model::{ContactList, GroupSimpleInfo, UserDetailedInfo, UserSimpleInfo};

pub struct AppState {
    pub logged_in: bool,
    pub user_id: Option<u32>,
    pub session_id: Option<String>,
    pub user_info: Option<UserDetailedInfo>,
    pub friends: Vec<UserSimpleInfo>,
    pub groups: Vec<GroupSimpleInfo>,
    pub contacts: Option<ContactList>,
    pub online_friends: HashMap<u32, bool>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            logged_in: false,
            user_id: None,
            session_id: None,
            user_info: None,
            friends: Vec::new(),
            groups: Vec::new(),
            contacts: None,
            online_friends: HashMap::new(),
        }
    }

    pub async fn from_storage(storage: &Storage) -> Self {
        let mut state = Self::new();
        if let Ok(contacts) = storage.load_contacts().await {
            state.update_contacts(contacts);
        }
        state
    }

    pub fn set_logged_in(&mut self, user_id: u32, session_id: &str, user_info: UserDetailedInfo) {
        self.logged_in = true;
        self.user_id = Some(user_id);
        self.session_id = Some(session_id.to_string());
        self.user_info = Some(user_info);
    }

    pub fn set_logged_out(&mut self) {
        self.logged_in = false;
        self.user_id = None;
        self.session_id = None;
        self.user_info = None;
    }

    pub fn update_contacts(&mut self, contacts: ContactList) {
        self.friends = contacts.friends.clone();
        self.groups = contacts.groups.clone();
        self.contacts = Some(contacts);
    }

    /// 更新好友在线状态，返回是否有变化（用于事件去重）。
    pub fn set_online(&mut self, user_id: u32, online: bool) -> bool {
        let previous = self.online_friends.insert(user_id, online);
        previous != Some(online)
    }

    pub fn snapshot(&self) -> StateSnapshot {
        StateSnapshot {
            logged_in: self.logged_in,
            user_id: self.user_id,
            user_info: self.user_info.clone(),
            friends: self.friends.clone(),
            groups: self.groups.clone(),
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct StateSnapshot {
    pub logged_in: bool,
    pub user_id: Option<u32>,
    pub user_info: Option<UserDetailedInfo>,
    pub friends: Vec<UserSimpleInfo>,
    pub groups: Vec<GroupSimpleInfo>,
}
