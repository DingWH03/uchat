use super::ApiClient;
use uchat_model::{
    GroupAnnouncementUpdate, GroupDetailedInfo, GroupFileInfo, GroupJoinRequestInfo,
    GroupJoinRequestReview, GroupMemberInfo, GroupMemberRemoval, GroupMuteAllRequest,
    GroupMuteMemberRequest, GroupNameUpdate, GroupRoleUpdate, GroupSimpleInfo, UserSimpleInfo,
    request::{CreateGroupRequest, GroupFileDeleteRequest, GroupFilesQuery, GroupRequest},
};

impl ApiClient {
    pub async fn create_group(&self, group_name: &str, members: Vec<u32>) -> anyhow::Result<u32> {
        let body = CreateGroupRequest {
            group_name: group_name.to_string(),
            members,
        };
        let resp = self
            .client
            .post(self.url("/group/new"))
            .json(&body)
            .send()
            .await?;
        let group_id: u32 = self.handle_response(resp).await?;
        Ok(group_id)
    }

    pub async fn get_group_info(&self, group_id: u32) -> anyhow::Result<GroupDetailedInfo> {
        let resp = self
            .client
            .get(self.url("/group/info"))
            .query(&GroupRequest { id: group_id })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn join_group(&self, group_id: u32) -> anyhow::Result<()> {
        let body = GroupRequest { id: group_id };
        let resp = self
            .client
            .post(self.url("/group/join"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn get_group_join_requests(
        &self,
        group_id: u32,
    ) -> anyhow::Result<Vec<GroupJoinRequestInfo>> {
        let resp = self
            .client
            .get(self.url("/group/join/requests"))
            .query(&GroupRequest { id: group_id })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn review_group_join_request(
        &self,
        group_id: u32,
        user_id: u32,
        approve: bool,
    ) -> anyhow::Result<()> {
        let body = GroupJoinRequestReview {
            group_id,
            user_id,
            approve,
        };
        let resp = self
            .client
            .post(self.url("/group/join/review"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn update_group_announcement(
        &self,
        group_id: u32,
        announcement: &str,
    ) -> anyhow::Result<()> {
        let body = GroupAnnouncementUpdate {
            group_id,
            announcement: announcement.to_string(),
        };
        let resp = self
            .client
            .patch(self.url("/group/announcement"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn leave_group(&self, group_id: u32) -> anyhow::Result<()> {
        let body = GroupRequest { id: group_id };
        let resp = self
            .client
            .post(self.url("/group/leave"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn list_groups(&self) -> anyhow::Result<Vec<GroupSimpleInfo>> {
        let resp = self.client.get(self.url("/group/list")).send().await?;
        self.handle_response(resp).await
    }

    pub async fn get_group_members(&self, group_id: u32) -> anyhow::Result<Vec<UserSimpleInfo>> {
        let resp = self
            .client
            .get(self.url("/group/members"))
            .query(&GroupRequest { id: group_id })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_group_members_detail(
        &self,
        group_id: u32,
    ) -> anyhow::Result<Vec<GroupMemberInfo>> {
        let resp = self
            .client
            .get(self.url("/group/members/detail"))
            .query(&GroupRequest { id: group_id })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn update_group_name(&self, group_id: u32, title: &str) -> anyhow::Result<()> {
        let body = GroupNameUpdate {
            group_id,
            title: title.to_string(),
        };
        let resp = self
            .client
            .patch(self.url("/group/info"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn remove_group_member(&self, group_id: u32, user_id: u32) -> anyhow::Result<()> {
        let body = GroupMemberRemoval { group_id, user_id };
        let resp = self
            .client
            .post(self.url("/group/member/remove"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn set_group_role(
        &self,
        group_id: u32,
        user_id: u32,
        role: &str,
    ) -> anyhow::Result<()> {
        let body = GroupRoleUpdate {
            group_id,
            user_id,
            role: role.to_string(),
        };
        let resp = self
            .client
            .post(self.url("/group/role"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn set_group_member_mute(
        &self,
        group_id: u32,
        user_id: u32,
        mute_seconds: Option<u64>,
    ) -> anyhow::Result<()> {
        let body = GroupMuteMemberRequest {
            group_id,
            user_id,
            mute_seconds,
        };
        let resp = self
            .client
            .post(self.url("/group/mute/member"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn set_group_mute_all(&self, group_id: u32, muted: bool) -> anyhow::Result<()> {
        let body = GroupMuteAllRequest { group_id, muted };
        let resp = self
            .client
            .post(self.url("/group/mute/all"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn get_group_files(
        &self,
        group_id: u32,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<GroupFileInfo>> {
        let resp = self
            .client
            .get(self.url("/group/files"))
            .query(&GroupFilesQuery {
                id: group_id,
                before_ts,
                before_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn delete_group_file(&self, group_id: u32, message_id: u64) -> anyhow::Result<()> {
        let resp = self
            .client
            .delete(self.url("/group/files"))
            .json(&GroupFileDeleteRequest {
                group_id,
                message_id,
            })
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }
}
