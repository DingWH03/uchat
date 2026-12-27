use std::collections::HashMap;

use super::ApiClient;
use uchat_model::{
    IdMessagePair, SessionMessage,
    request::{AfterTimestampQuery, MessageRequest},
};

impl ApiClient {
    pub async fn get_private_messages(&self, friend_id: u32, offset: u32) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self.client
            .get(self.url("/message/user"))
            .query(&MessageRequest { id: friend_id, offset })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_with_user(&self, friend_id: u32) -> anyhow::Result<Option<i64>> {
        let resp = self.client
            .get(self.url(&format!("/message/user/{}/latest", friend_id)))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamps_of_all_private_chats(&self) -> anyhow::Result<HashMap<u32, i64>> {
        let resp = self.client
            .get(self.url("/message/user/latest"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_of_all_private_messages(&self) -> anyhow::Result<Option<i64>> {
        let resp = self.client
            .get(self.url("/message/user/max"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_private_messages_after(
        &self,
        friend_id: u32,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url(&format!("/message/user/{}/after", friend_id)))
            .query(&AfterTimestampQuery { timestamp, after_id, limit })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_all_private_messages_after(
        &self,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<IdMessagePair>> {
        let resp = self
            .client
            .get(self.url("/message/user/after"))
            .query(&AfterTimestampQuery { timestamp, after_id, limit })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_group_messages(&self, group_id: u32, offset: u32) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self.client
            .get(self.url("/message/group"))
            .query(&MessageRequest { id: group_id, offset })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_of_group(&self, group_id: u32) -> anyhow::Result<Option<i64>> {
        let resp = self.client
            .get(self.url(&format!("/message/group/{}/latest", group_id)))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamps_of_all_groups(&self) -> anyhow::Result<HashMap<u32, i64>> {
        let resp = self.client
            .get(self.url("/message/group/latest"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_of_all_group_messages(&self) -> anyhow::Result<Option<i64>> {
        let resp = self.client
            .get(self.url("/message/group/max"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_group_messages_after(
        &self,
        group_id: u32,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url(&format!("/message/group/{}/after", group_id)))
            .query(&AfterTimestampQuery { timestamp, after_id, limit })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_all_group_messages_after(
        &self,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<IdMessagePair>> {
        let resp = self
            .client
            .get(self.url("/message/group/after"))
            .query(&AfterTimestampQuery { timestamp, after_id, limit })
            .send()
            .await?;
        self.handle_response(resp).await
    }
}
