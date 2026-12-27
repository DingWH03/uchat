use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PasswordRequest {
    pub user_id: u32,
    pub old_password: String,
    pub new_password: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub userid: u32,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct FriendRequest {
    pub id: u32,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct GroupRequest {
    pub id: u32,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateGroupRequest {
    pub group_name: String,
    pub members: Vec<u32>,
}

#[derive(Debug, Serialize, Deserialize, IntoParams)]
pub struct MessageRequest {
    pub id: u32,
    pub offset: u32,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateUserRequest {
    pub username: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PatchUserRequest {
    pub username: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CheckStatusRequest {
    pub user_ids: Vec<u32>,
}

#[derive(Debug, Serialize, Deserialize, IntoParams)]
pub struct AfterTimestampQuery {
    pub timestamp: i64,
    #[serde(default = "default_after_limit")]
    pub limit: u32,
}

fn default_after_limit() -> u32 {
    500
}
