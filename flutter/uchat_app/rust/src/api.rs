use std::sync::Arc;
use tokio::sync::Mutex;
use once_cell::sync::OnceCell;
use uchat_client::UchatClient;
use serde::{Deserialize, Serialize};

static CLIENT: OnceCell<Arc<Mutex<UchatClient>>> = OnceCell::new();

fn get_client() -> anyhow::Result<Arc<Mutex<UchatClient>>> {
    CLIENT.get()
        .ok_or_else(|| anyhow::anyhow!("client not initialized"))
        .map(|c| c.clone())
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

pub fn init_client(server_url: String, data_dir: String) -> anyhow::Result<()> {
    let client = UchatClient::new(&server_url, &data_dir)?;
    CLIENT.set(Arc::new(Mutex::new(client)))
        .map_err(|_| anyhow::anyhow!("client already initialized"))?;
    Ok(())
}

pub async fn login(userid: u32, password: String) -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    client.login(userid, &password).await
}

pub async fn register(username: String, password: String) -> anyhow::Result<u32> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.register(&username, &password).await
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

pub async fn send_message(receiver: u32, message: String) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.send_message(receiver, &message).await
}

pub async fn send_group_message(group_id: u32, message: String) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.send_group_message(group_id, &message).await
}

pub async fn get_friends() -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let friends = client.api.list_friends().await?;
    Ok(serde_json::to_string(&friends)?)
}

pub async fn get_groups() -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let groups = client.api.list_groups().await?;
    Ok(serde_json::to_string(&groups)?)
}

pub async fn get_contacts() -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let contacts = client.api.get_contact_list().await?;
    Ok(serde_json::to_string(&contacts)?)
}

pub async fn refresh_contacts() -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.refresh_contacts().await
}

pub async fn add_friend(user_id: u32) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.add_friend(user_id).await
}

pub async fn create_group(name: String, members: Vec<u32>) -> anyhow::Result<u32> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.create_group(&name, members).await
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

pub async fn get_me() -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let info = client.api.get_me().await?;
    Ok(serde_json::to_string(&info)?)
}

pub async fn update_profile(username: String) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.update_me(&username).await
}

pub async fn change_password(user_id: u32, old_password: String, new_password: String) -> anyhow::Result<()> {
    let client = get_client()?;
    let client = client.lock().await;
    client.api.change_password(user_id, &old_password, &new_password).await
}

pub async fn get_local_messages(peer_id: u32, is_group: bool, limit: u32, offset: u32) -> anyhow::Result<String> {
    let client = get_client()?;
    let client = client.lock().await;
    let msgs = client.storage.load_messages(peer_id, is_group, limit, offset)?;
    Ok(serde_json::to_string(&msgs)?)
}
