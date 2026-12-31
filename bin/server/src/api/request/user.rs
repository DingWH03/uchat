// api/request/user
use super::Request;
use super::utils::{MAX_AVATAR_BYTES, MAX_PASSWORD_BYTES, validate_password, validate_username};
use crate::db::error::DBError;
use crate::security::{
    generate_session_token, hash_password_blocking, password_needs_rehash, verify_password_blocking,
};
use log::{error, info, warn};
use std::net::IpAddr;
use uchat_model::{
    UpdateTimestamps, UserDetailedInfo,
    event::{
        ActorKind, Event, EventContent, EventKind,
        content::private::{LoginInfo, LoginStatus, ProfileInfo},
    },
    request::{PatchUserRequest, RequestResponse, UpdateUserRequest},
};

impl Request {
    /// 处理用户注册请求
    /// 用户名允许重复，会自动生成唯一的userid
    /// 用户名和密码不可为空
    /// 返回 'Ok(Some(user_id))' 如果注册成功
    pub async fn register(&self, username: &str, password: &str) -> RequestResponse<u32> {
        if let Err(message) = validate_username(username) {
            warn!("注册用户名校验失败: {}", message);
            return RequestResponse::bad_request(message);
        }
        if let Err(message) = validate_password(password) {
            warn!("注册密码校验失败: {}", message);
            return RequestResponse::bad_request(message);
        }
        // Hash the password（bcrypt 放到阻塞线程池，避免占用异步线程）
        let hashed_password = match hash_password_blocking(password.to_string()).await {
            Ok(hashed) => hashed,
            Err(e) => {
                error!("加密密码处理失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        let user_id = self.db.new_user(username, &hashed_password).await;
        match user_id {
            Ok(id) => {
                info!("用户 {} 注册成功", id);
                RequestResponse::ok("注册成功", id)
            }
            Err(e) => {
                error!("数据库用户注册失败: {:?}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 更改用户的密码(需验证原密码)
    pub async fn change_user_password(
        &self,
        user_id: u32,
        old_password_hashed: &str,
        new_password: &str,
    ) -> RequestResponse<()> {
        if let Err(message) = validate_password(new_password) {
            warn!("修改密码校验失败: {}", message);
            return RequestResponse::bad_request(message);
        }
        if old_password_hashed.is_empty() || old_password_hashed.len() > MAX_PASSWORD_BYTES {
            return RequestResponse::unauthorized();
        }
        let password_hash = match self.db.get_password_hash(user_id).await {
            Ok(password) => password,
            Err(e) => {
                match e {
                    // 不暴露用户是否存在，统一按认证失败处理
                    DBError::NotFound => return RequestResponse::unauthorized(),
                    _ => {
                        error!("获取密码哈希失败: {:?}", e);
                        return RequestResponse::err("服务器内部错误");
                    }
                }
            }
        };

        match verify_password_blocking(old_password_hashed.to_string(), password_hash.clone()).await
        {
            Ok(true) => {
                let new_hashed_password =
                    match hash_password_blocking(new_password.to_string()).await {
                        Ok(hashed) => hashed,
                        Err(e) => {
                            error!("新密码加密失败: {}", e);
                            return RequestResponse::err("服务器内部错误");
                        }
                    };
                match self.db.update_password(user_id, &new_hashed_password).await {
                    Ok(_) => {
                        info!("用户 {} 密码更改成功", user_id);
                        RequestResponse::ok("密码更改成功", ())
                    }
                    Err(e) => {
                        error!("更新密码数据库操作失败: {:?}", e);
                        RequestResponse::err("服务器内部错误")
                    }
                }
            }
            Ok(false) => {
                warn!("用户 {} 原密码不正确", user_id);
                RequestResponse::unauthorized()
            }
            Err(e) => {
                error!("密码验证失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 处理用户通过http请求登录
    /// 返回 'Ok(Some(session_cookie))' 如果登陆成功
    /// 返回 'Ok(None)' 如果用户不存在或密码错误
    /// 可以重复登陆，会分发不同的cookie
    pub async fn login(
        &self,
        id: u32,
        password: &str,
        ip: IpAddr,
        device: Option<String>,
    ) -> RequestResponse<String> {
        if self.login_limiter.is_limited(ip).await {
            warn!("登录被限速: userid={} ip={}", id, ip);
            return RequestResponse::too_many_requests();
        }
        if password.is_empty() || password.len() > MAX_PASSWORD_BYTES {
            self.login_limiter.record_failure(ip).await;
            warn!("登录失败: userid={} ip={} 原因=凭据无效", id, ip);
            return RequestResponse::unauthorized();
        }

        let (password_hash, role) = match self.db.get_user_password_and_role(id).await {
            Ok(tuple) => tuple,
            Err(DBError::NotFound) => {
                self.login_limiter.record_failure(ip).await;
                warn!("登录失败: userid={} ip={} 原因=凭据无效", id, ip);
                return RequestResponse::unauthorized();
            }
            Err(e) => {
                error!("登录查询数据库失败: {:?}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };

        let valid =
            match verify_password_blocking(password.to_string(), password_hash.clone()).await {
                Ok(valid) => valid,
                Err(e) => {
                    error!("密码校验失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            };
        if !valid {
            self.login_limiter.record_failure(ip).await;
            warn!("登录失败: userid={} ip={} 原因=凭据无效", id, ip);
            return RequestResponse::unauthorized();
        }
        self.login_limiter.reset(ip).await;

        // 旧低成本的密码哈希在登录成功后透明升级
        if password_needs_rehash(&password_hash) {
            match hash_password_blocking(password.to_string()).await {
                Ok(new_hash) => match self.db.update_password(id, &new_hash).await {
                    Ok(_) => info!("用户 {} 密码哈希已升级", id),
                    Err(e) => warn!("用户 {} 密码哈希升级写入失败: {:?}", id, e),
                },
                Err(e) => warn!("用户 {} 密码哈希升级失败: {}", id, e),
            }
        }

        let session_cookie = generate_session_token();
        let was_online = self
            .sessions
            .get_sessions_by_user(id)
            .await
            .is_some_and(|sessions| !sessions.is_empty());

        // 插入会话
        self.sessions
            .insert_session(id, session_cookie.clone(), Some(ip), role, device)
            .await;

        info!("用户 {} 登录成功: ip={}", id, ip);
        self.audit(
            Some(id),
            "auth.login",
            &format!("user:{id}"),
            &format!("ip={ip}"),
        )
        .await;
        // 多会话登录仅在用户首次上线时广播，避免其他客户端误判下线。
        if !was_online {
            let ev = Event {
                event_id: Event::next_id(),
                timestamp: chrono::Utc::now().timestamp_millis(),
                actor_kind: ActorKind::User,
                content: Some(EventContent::LoginIn(LoginInfo {
                    user_id: id,
                    status: LoginStatus::Success,
                    ip,
                })),
                actor_user_id: Some(id),
                actor_group_id: None,
                event_kind: EventKind::LoginIn,
            };
            if let Err(e) = self.event_broadcast(id, ev.to_public()).await {
                error!("广播用户 {} 上线事件失败: {}", id, e);
            }
        }

        RequestResponse::ok("登陆成功", session_cookie)
    }
    /// 退出该会话
    pub async fn logout(&self, session_id: &str) -> RequestResponse<()> {
        // 获取当前用户 ID（用于广播）
        if let Some(user_id) = self.sessions.check_session(session_id).await {
            // 删除会话
            self.sessions.delete_session(session_id).await;
            let still_online = self
                .sessions
                .get_sessions_by_user(user_id)
                .await
                .is_some_and(|sessions| !sessions.is_empty());
            // 仅在最后一个会话退出时广播下线事件。
            if !still_online {
                let ev = Event {
                    event_id: Event::next_id(),
                    timestamp: chrono::Utc::now().timestamp_millis(),
                    actor_kind: ActorKind::User,
                    content: Some(EventContent::LoginOut),
                    actor_user_id: Some(user_id),
                    actor_group_id: None,
                    event_kind: EventKind::LoginOut,
                };
                if let Err(e) = self.event_broadcast(user_id, ev.to_public()).await {
                    error!("广播用户 {} 下线事件失败: {}", user_id, e);
                }
            }

            info!(
                "会话 {} 已注销",
                crate::utils::session_fingerprint(session_id)
            );
            self.audit(Some(user_id), "auth.logout", &format!("user:{user_id}"), "")
                .await;
            RequestResponse::ok("注销成功", ())
        } else {
            warn!(
                "会话 {} 不存在或已过期",
                crate::utils::session_fingerprint(session_id)
            );
            RequestResponse::bad_request("会话不存在")
        }
    }

    /// 返回用户的详细信息
    pub async fn get_userinfo(&self, id: u32) -> RequestResponse<UserDetailedInfo> {
        match self.db.get_userinfo(id).await {
            Ok(Some(info)) => RequestResponse::ok("获取成功", info),
            Ok(None) => {
                warn!("数据库中无用户: {}的信息", id);
                RequestResponse::not_found()
            }
            Err(e) => {
                error!("获取用户的详细信息失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 删除用户，注销账号
    pub async fn delete_user(&self, id: u32) -> RequestResponse<()> {
        match self.db.delete_user(id).await {
            Ok(()) => RequestResponse::ok("注销成功", ()),
            Err(e) => {
                error!("注销用户账号失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 查询用户的好友和群组更新时间戳(单位：秒)
    pub async fn get_update_timestamps(&self, id: u32) -> RequestResponse<UpdateTimestamps> {
        match self.db.get_update_timestamps(id).await {
            Ok(timestamps) => RequestResponse::ok("获取成功", timestamps),
            Err(e) => {
                error!("获取用户更新时间戳失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    async fn broadcast_profile_updated(&self, user_id: u32) {
        let ev = Event {
            event_id: Event::next_id(),
            timestamp: chrono::Utc::now().timestamp_millis(),
            actor_kind: ActorKind::User,
            content: Some(EventContent::UpdateProfile(ProfileInfo {
                user_id: Some(user_id),
                group_id: None,
            })),
            actor_user_id: Some(user_id),
            actor_group_id: None,
            event_kind: EventKind::UpdateProfile,
        };
        if let Err(e) = self.event_broadcast(user_id, ev.to_public()).await {
            error!("广播用户 {} 资料更新事件失败: {}", user_id, e);
        }
    }

    /// 更新用户信息
    pub async fn update_user_info_full(
        &self,
        id: u32,
        update: UpdateUserRequest,
    ) -> RequestResponse<()> {
        if let Err(message) = validate_username(&update.username) {
            return RequestResponse::bad_request(message);
        }
        let update = UpdateUserRequest {
            username: update.username.trim().to_string(),
        };
        match self.db.update_user_info_full(id, update).await {
            Ok(_) => {
                if let Err(e) = self.db.bump_contacts_for_profile_update(id).await {
                    warn!("推进联系人更新时间戳失败: {}", e);
                }
                self.broadcast_profile_updated(id).await;
                RequestResponse::ok("更新成功", ())
            }
            Err(e) => {
                error!("更新信息失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 更新用户部分信息
    pub async fn update_user_info_partial(
        &self,
        id: u32,
        update: PatchUserRequest,
    ) -> RequestResponse<()> {
        if let Some(username) = update.username.as_deref()
            && let Err(message) = validate_username(username)
        {
            return RequestResponse::bad_request(message);
        }
        let has_update = update.username.is_some();
        let update = PatchUserRequest {
            username: update.username.map(|name| name.trim().to_string()),
        };
        match self.db.update_user_info_partial(id, update).await {
            Ok(_) => {
                if has_update {
                    if let Err(e) = self.db.bump_contacts_for_profile_update(id).await {
                        warn!("推进联系人更新时间戳失败: {}", e);
                    }
                    self.broadcast_profile_updated(id).await;
                }
                RequestResponse::ok("更新成功", ())
            }
            Err(e) => {
                error!("更新信息失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 更新用户头像
    pub async fn update_avatar(
        &self,
        user_id: u32,
        file_bytes: &[u8],
        file_name: &str,
        content_type: &str,
    ) -> RequestResponse<String> {
        if file_bytes.is_empty() || file_bytes.len() > MAX_AVATAR_BYTES {
            return RequestResponse::bad_request("头像文件大小超出限制");
        }
        if file_name.is_empty()
            || file_name.len() > 64
            || file_name.contains("..")
            || !file_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        {
            return RequestResponse::bad_request("头像文件名不合法");
        }
        // 构建路径
        let timestamp = chrono::Utc::now().timestamp();
        let new_file_name = format!("{}_{}", timestamp, file_name);

        let object_dir = format!("avatars/{}/", user_id);
        let object_path = format!("{}{}", object_dir, new_file_name);

        // 上传到 MinIO（或其他实现）
        let result = self
            .storage
            .upload(
                &object_path,
                &bytes::Bytes::copy_from_slice(file_bytes),
                content_type,
            )
            .await;

        let url = match result {
            Ok(url) => url,
            Err(e) => {
                error!("头像上传失败: {}", e);
                return RequestResponse::err("头像上传失败");
            }
        };

        let object_path = format!("{}{}", object_dir, new_file_name);

        // 删除该用户头像文件夹下除当前头像之外的其他文件
        if let Err(e) = self
            .storage
            .delete_prefix_except(&object_dir, &[&object_path])
            .await
        {
            error!("删除旧头像失败: {}", e);
        }

        // 更新数据库中头像字段
        let update_result = self.db.update_user_avatar(user_id, &url).await;

        match update_result {
            Ok(_) => {
                if let Err(e) = self.db.bump_contacts_for_profile_update(user_id).await {
                    warn!("推进联系人更新时间戳失败: {}", e);
                }
                self.broadcast_profile_updated(user_id).await;
                RequestResponse::ok("头像更新成功", url)
            }
            Err(e) => {
                error!("头像URL写入数据库失败: {}", e);
                RequestResponse::err("头像更新失败")
            }
        }
    }
}
