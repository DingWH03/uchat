use super::ApiClient;
use uchat_model::{
    ContactList, UpdateTimestamps, UserDetailedInfo,
    request::{PatchUserRequest, UpdateUserRequest},
};

impl ApiClient {
    pub async fn get_me(&self) -> anyhow::Result<UserDetailedInfo> {
        let resp = self.client
            .get(self.url("/user/me"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn update_me(&self, username: &str) -> anyhow::Result<()> {
        let body = UpdateUserRequest {
            username: username.to_string(),
        };
        let resp = self.client
            .put(self.url("/user/me"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn patch_me(&self, username: Option<String>) -> anyhow::Result<()> {
        let body = PatchUserRequest { username };
        let resp = self.client
            .patch(self.url("/user/me"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn delete_me(&self) -> anyhow::Result<()> {
        let resp = self.client
            .delete(self.url("/user/me"))
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn upload_avatar(&self, file_name: &str, data: Vec<u8>) -> anyhow::Result<String> {
        let part = reqwest::multipart::Part::bytes(data)
            .file_name(file_name.to_string())
            .mime_str("application/octet-stream")?;
        let form = reqwest::multipart::Form::new()
            .part("file", part);
        let resp = self.client
            .post(self.url("/user/avatar"))
            .multipart(form)
            .send()
            .await?;
        let url: String = self.handle_response(resp).await?;
        Ok(url)
    }

    pub async fn get_contact_list(&self) -> anyhow::Result<ContactList> {
        let resp = self.client
            .get(self.url("/user/contact/list"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_contact_timestamps(&self) -> anyhow::Result<UpdateTimestamps> {
        let resp = self.client
            .get(self.url("/user/contact/timestamps"))
            .send()
            .await?;
        self.handle_response(resp).await
    }
}
