pub mod api;
pub mod event;
pub mod sync;
pub mod ws;
pub mod state;
pub mod storage;
pub mod ffi;

use std::sync::Arc;

use tokio::sync::{broadcast, Mutex};

use api::ApiClient;
use event::ClientEvent;
use state::AppState;
pub use storage::Conversation;
use storage::Storage;
use sync::SyncService;
use uchat_model::SessionMessage;
use ws::WsClient;

pub struct UchatClient {
    pub api: ApiClient,
    pub ws: Arc<Mutex<Option<WsClient>>>,
    pub state: Arc<Mutex<AppState>>,
    pub storage: Storage,
    events: broadcast::Sender<ClientEvent>,
}

impl UchatClient {
    pub fn new(server_url: &str, data_dir: &str) -> anyhow::Result<Self> {
        let api = ApiClient::new(server_url)?;
        let storage = Storage::new(data_dir)?;
        let state = AppState::from_storage(&storage);
        let (events, _) = broadcast::channel(256);
        Ok(Self {
            api,
            ws: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(state)),
            storage,
            events,
        })
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<ClientEvent> {
        self.events.subscribe()
    }

    pub async fn login(&self, userid: u32, password: &str) -> anyhow::Result<String> {
        let session_id = self.api.login(userid, password).await?;
        let user_info = self.api.get_me().await?;
        let mut state = self.state.lock().await;
        state.set_logged_in(userid, &session_id, user_info);
        self.storage.save_session(userid, &session_id)?;
        drop(state);
        {
            let mut state = self.state.lock().await;
            SyncService::sync_all(
                &self.api,
                &self.storage,
                &mut state,
                &self.events,
            )
            .await?;
        }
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
        let session_id = state
            .session_id
            .clone()
            .ok_or_else(|| anyhow::anyhow!("not logged in"))?;
        drop(state);

        let ws_url = self.api.ws_url();
        let ws_client = WsClient::connect(
            &ws_url,
            &session_id,
            self.state.clone(),
            self.storage.clone_handle(),
            self.events.clone(),
        )
        .await?;

        let mut ws = self.ws.lock().await;
        if let Some(ref mut old) = *ws {
            old.close().await;
        }
        *ws = Some(ws_client);

        {
            let mut state = self.state.lock().await;
            SyncService::sync_all(
                &self.api,
                &self.storage,
                &mut state,
                &self.events,
            )
            .await?;
        }

        Ok(())
    }

    pub async fn sync_all(&self) -> anyhow::Result<()> {
        let mut state = self.state.lock().await;
        SyncService::sync_all(
            &self.api,
            &self.storage,
            &mut state,
            &self.events,
        )
        .await
    }

    pub async fn open_conversation(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        SyncService::open_conversation(
            &self.api,
            &self.storage,
            peer_id,
            is_group,
            &self.events,
        )
        .await
    }

    pub fn get_conversations(&self) -> anyhow::Result<Vec<Conversation>> {
        self.storage.load_conversations()
    }

    pub fn get_local_avatar_path(&self, user_id: u32) -> anyhow::Result<Option<String>> {
        self.storage.get_avatar_local_path(user_id)
    }

    pub async fn send_message(&self, receiver: u32, message: &str) -> anyhow::Result<()> {
        let ws = self.ws.lock().await;
        let ws = ws
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("websocket not connected"))?;
        ws.send_private_message(receiver, message).await
    }

    pub async fn send_group_message(&self, group_id: u32, message: &str) -> anyhow::Result<()> {
        let ws = self.ws.lock().await;
        let ws = ws
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("websocket not connected"))?;
        ws.send_group_message(group_id, message).await
    }

    pub async fn refresh_contacts(&self) -> anyhow::Result<()> {
        let mut state = self.state.lock().await;
        SyncService::sync_contacts(
            &self.api,
            &self.storage,
            &mut state,
            &self.events,
        )
        .await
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

    pub fn get_contacts_local(&self) -> anyhow::Result<uchat_model::ContactList> {
        self.storage.load_contacts()
    }

    pub fn query_local_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        self.storage
            .query_messages(peer_id, is_group, before_ts, before_id, limit)
    }
}
