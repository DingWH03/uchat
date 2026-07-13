pub mod api;
pub mod ws;
pub mod state;
pub mod storage;
pub mod ffi;

use std::sync::Arc;
use tokio::sync::Mutex;

use api::ApiClient;
use state::AppState;
use storage::Storage;
use ws::WsClient;

pub struct UchatClient {
    pub api: ApiClient,
    pub ws: Arc<Mutex<Option<WsClient>>>,
    pub state: Arc<Mutex<AppState>>,
    pub storage: Storage,
}

impl UchatClient {
    pub fn new(server_url: &str, data_dir: &str) -> anyhow::Result<Self> {
        let api = ApiClient::new(server_url)?;
        let storage = Storage::new(data_dir)?;
        let state = AppState::from_storage(&storage);
        Ok(Self {
            api,
            ws: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(state)),
            storage,
        })
    }

    pub async fn login(&self, userid: u32, password: &str) -> anyhow::Result<String> {
        let session_id = self.api.login(userid, password).await?;
        let user_info = self.api.get_me().await?;
        let mut state = self.state.lock().await;
        state.set_logged_in(userid, &session_id, user_info);
        self.storage.save_session(userid, &session_id)?;
        Ok(session_id)
    }

    pub async fn logout(&self) -> anyhow::Result<()> {
        self.api.logout().await?;
        let mut state = self.state.lock().await;
        let user_id = state.user_id;
        state.set_logged_out();
        if let Some(uid) = user_id {
            self.storage.clear_session(uid)?;
        }
        let mut ws = self.ws.lock().await;
        if let Some(ref mut w) = *ws {
            w.close().await;
        }
        *ws = None;
        Ok(())
    }

    pub async fn connect_ws(&self) -> anyhow::Result<()> {
        let state = self.state.lock().await;
        let session_id = state.session_id.clone()
            .ok_or_else(|| anyhow::anyhow!("not logged in"))?;
        drop(state);
        let ws_url = self.api.ws_url();
        let ws_client = WsClient::connect(&ws_url, &session_id).await?;
        let state_clone = self.state.clone();
        let storage_clone = self.storage.clone_handle();
        ws_client.start(state_clone, storage_clone).await;
        let mut ws = self.ws.lock().await;
        *ws = Some(ws_client);
        Ok(())
    }

    pub async fn send_message(&self, receiver: u32, message: &str) -> anyhow::Result<()> {
        let ws = self.ws.lock().await;
        let ws = ws.as_ref().ok_or_else(|| anyhow::anyhow!("websocket not connected"))?;
        ws.send_private_message(receiver, message).await
    }

    pub async fn send_group_message(&self, group_id: u32, message: &str) -> anyhow::Result<()> {
        let ws = self.ws.lock().await;
        let ws = ws.as_ref().ok_or_else(|| anyhow::anyhow!("websocket not connected"))?;
        ws.send_group_message(group_id, message).await
    }

    pub async fn refresh_contacts(&self) -> anyhow::Result<()> {
        let contacts = self.api.get_contact_list().await?;
        let mut state = self.state.lock().await;
        self.storage.save_contacts(&contacts)?;
        state.update_contacts(contacts);
        Ok(())
    }

    pub async fn refresh_friends(&self) -> anyhow::Result<()> {
        let friends = self.api.list_friends().await?;
        let mut state = self.state.lock().await;
        state.friends = friends;
        Ok(())
    }

    pub async fn refresh_groups(&self) -> anyhow::Result<()> {
        let groups = self.api.list_groups().await?;
        let mut state = self.state.lock().await;
        state.groups = groups;
        Ok(())
    }

    pub async fn get_state_snapshot(&self) -> state::StateSnapshot {
        let state = self.state.lock().await;
        state.snapshot()
    }
}
