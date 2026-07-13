pub mod model;

use uchat_model::{
    ContactList, GroupSimpleInfo, UserDetailedInfo, UserSimpleInfo,
};
use crate::storage::Storage;

pub struct AppState {
    pub logged_in: bool,
    pub user_id: Option<u32>,
    pub session_id: Option<String>,
    pub user_info: Option<UserDetailedInfo>,
    pub friends: Vec<UserSimpleInfo>,
    pub groups: Vec<GroupSimpleInfo>,
    pub contacts: Option<ContactList>,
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
        }
    }

    pub fn from_storage(storage: &Storage) -> Self {
        let mut state = Self::new();
        if let Ok(contacts) = storage.load_contacts() {
            state.contacts = Some(contacts);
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
