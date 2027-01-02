use super::ApiClient;
use uchat_model::{
    FriendRequestInfo, FriendRequestOverview, UserDetailedInfo, UserSimpleInfo,
    UserSimpleInfoWithStatus, UserStatus,
    request::{CheckStatusRequest, FriendRequest},
};

impl ApiClient {
    pub async fn add_friend(&self, user_id: u32) -> anyhow::Result<()> {
        let body = FriendRequest { id: user_id };
        let resp = self
            .client
            .post(self.url("/friend/add"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn get_friend_info(&self, user_id: u32) -> anyhow::Result<UserDetailedInfo> {
        let resp = self
            .client
            .get(self.url("/friend/info"))
            .query(&FriendRequest { id: user_id })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn list_friends(&self) -> anyhow::Result<Vec<UserSimpleInfo>> {
        let resp = self.client.get(self.url("/friend/list")).send().await?;
        self.handle_response(resp).await
    }

    pub async fn list_friends_with_status(&self) -> anyhow::Result<Vec<UserSimpleInfoWithStatus>> {
        let resp = self.client.get(self.url("/friend/listv2")).send().await?;
        self.handle_response(resp).await
    }

    pub async fn check_friend_status(&self, user_ids: Vec<u32>) -> anyhow::Result<Vec<UserStatus>> {
        let body = CheckStatusRequest { user_ids };
        let resp = self
            .client
            .post(self.url("/friend/status"))
            .json(&body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn list_friend_requests(&self) -> anyhow::Result<Vec<FriendRequestInfo>> {
        let resp = self.client.get(self.url("/friend/requests")).send().await?;
        self.handle_response(resp).await
    }

    pub async fn get_friend_requests_overview(&self) -> anyhow::Result<FriendRequestOverview> {
        let resp = self
            .client
            .get(self.url("/friend/requests/overview"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn accept_friend_request(&self, from_user_id: u32) -> anyhow::Result<()> {
        let body = FriendRequest { id: from_user_id };
        let resp = self
            .client
            .post(self.url("/friend/request/accept"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn reject_friend_request(&self, from_user_id: u32) -> anyhow::Result<()> {
        let body = FriendRequest { id: from_user_id };
        let resp = self
            .client
            .post(self.url("/friend/request/reject"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn delete_friend(&self, friend_id: u32) -> anyhow::Result<()> {
        let body = FriendRequest { id: friend_id };
        let resp = self
            .client
            .post(self.url("/friend/remove"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }
}
