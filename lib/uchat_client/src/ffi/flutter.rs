use std::sync::Arc;
use tokio::sync::Mutex;
use once_cell::sync::OnceCell;

use crate::UchatClient;
use crate::state::StateSnapshot;

static CLIENT: OnceCell<Arc<Mutex<UchatClient>>> = OnceCell::new();

fn get_client() -> anyhow::Result<Arc<Mutex<UchatClient>>> {
    CLIENT.get().ok_or_else(|| anyhow::anyhow!("client not initialized")).map(|c| c.clone())
}

pub fn init(server_url: &str, data_dir: &str) -> anyhow::Result<()> {
    let client = UchatClient::new(server_url, data_dir)?;
    CLIENT.set(Arc::new(Mutex::new(client)))
        .map_err(|_| anyhow::anyhow!("client already initialized"))?;
    Ok(())
}

pub async fn login(userid: u32, password: &str) -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    client.login(userid, password).await
}

pub async fn register(username: &str, password: &str) -> anyhow::Result<u32> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.register(username, password).await
}

pub async fn logout() -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.logout().await
}

pub async fn connect_ws() -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.connect_ws().await
}

pub async fn send_message(receiver: u32, message: &str) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.send_message(receiver, message).await
}

pub async fn send_group_message(group_id: u32, message: &str) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.send_group_message(group_id, message).await
}

pub async fn get_state() -> anyhow::Result<StateSnapshot> {
    let client = get_client()?;
    let client = client.lock().await;
    Ok(client.get_state_snapshot().await)
}

pub async fn refresh_contacts() -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.refresh_contacts().await
}

pub async fn get_private_messages(friend_id: u32, offset: u32) -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let msgs = client.api.get_private_messages(friend_id, offset).await?;
    Ok(serde_json::to_string(&msgs)?)
}

pub async fn get_group_messages(group_id: u32, offset: u32) -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let msgs = client.api.get_group_messages(group_id, offset).await?;
    Ok(serde_json::to_string(&msgs)?)
}

pub async fn get_local_messages(peer_id: u32, is_group: bool, limit: u32, offset: u32) -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let msgs = client.storage.load_messages(peer_id, is_group, limit, offset)?;
    Ok(serde_json::to_string(&msgs)?)
}

pub async fn add_friend(user_id: u32) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.add_friend(user_id).await
}

pub async fn list_friends() -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let friends = client.api.list_friends().await?;
    Ok(serde_json::to_string(&friends)?)
}

pub async fn create_group(name: &str, members: Vec<u32>) -> anyhow::Result<u32> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.create_group(name, members).await
}

pub async fn list_groups() -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let groups = client.api.list_groups().await?;
    Ok(serde_json::to_string(&groups)?)
}

pub async fn get_me() -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let info = client.api.get_me().await?;
    Ok(serde_json::to_string(&info)?)
}

pub async fn update_profile(username: &str) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.update_me(username).await
}

pub async fn change_password(user_id: u32, old_password: &str, new_password: &str) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.change_password(user_id, old_password, new_password).await
}
