//! 可选的真实服务端端到端测试。
//!
//! 仅在设置 `UCHAT_LIVE_URL`（例如 `http://127.0.0.1:25597`）时运行，
//! 需要已启动的 uchat-server 及 PostgreSQL/Redis/S3 兼容存储。
//! 默认 `cargo test` 会打印 skip 并返回，不依赖外部环境。

use std::time::Duration;

use tokio::sync::broadcast;
use tokio::time::{Instant, timeout};
use uchat_client::UchatClient;
use uchat_client::event::ClientEvent;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("uchat-live-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn wait_for_event<F>(rx: &mut broadcast::Receiver<ClientEvent>, predicate: F) -> ClientEvent
where
    F: Fn(&ClientEvent) -> bool,
{
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "等待 WebSocket 事件超时");
        match timeout(remaining, rx.recv()).await {
            Ok(Ok(event)) if predicate(&event) => return event,
            Ok(Ok(_)) => continue,
            Ok(Err(broadcast::error::RecvError::Lagged(n))) => {
                eprintln!("event receiver lagged {n}");
                continue;
            }
            Ok(Err(broadcast::error::RecvError::Closed)) => {
                panic!("event channel closed")
            }
            Err(_) => panic!("等待 WebSocket 事件超时"),
        }
    }
}

#[tokio::test]
async fn live_private_group_ws_events_and_cursor() {
    let Ok(base_url) = std::env::var("UCHAT_LIVE_URL") else {
        eprintln!("skip live e2e: UCHAT_LIVE_URL not set");
        return;
    };

    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let password = "e2e-test-password-123";

    let dir1 = temp_dir("client1");
    let dir2 = temp_dir("client2");
    let c1 = UchatClient::new(&base_url, &dir1.to_string_lossy())
        .await
        .unwrap();
    let c2 = UchatClient::new(&base_url, &dir2.to_string_lossy())
        .await
        .unwrap();

    let id1 = c1
        .api
        .register(&format!("e2e_user1_{unique}"), password)
        .await
        .unwrap();
    let id2 = c2
        .api
        .register(&format!("e2e_user2_{unique}"), password)
        .await
        .unwrap();

    c1.login(id1, password).await.unwrap();
    c2.login(id2, password).await.unwrap();

    c1.api.add_friend(id2).await.unwrap();
    let requests = c2.api.list_friend_requests().await.unwrap();
    assert!(requests.iter().any(|r| r.from_user_id == id1));
    c2.api.accept_friend_request(id1).await.unwrap();
    c1.refresh_contacts().await.unwrap();
    c2.refresh_contacts().await.unwrap();
    let group_id = c1
        .api
        .create_group(&format!("e2e_group_{unique}"), vec![id2])
        .await
        .unwrap();
    c1.refresh_contacts().await.unwrap();
    c2.refresh_contacts().await.unwrap();

    let mut events2 = c2.subscribe_events();
    c1.connect_ws().await.unwrap();
    c2.connect_ws().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    // 私聊：客户端 -> 服务端 -> 双端广播 -> 客户端本地 SQLite + 事件
    c1.send_message(id2, "hello private").await.unwrap();
    let event = wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::NewMessage {
                peer_id,
                is_group: false,
                message,
            } if *peer_id == id1 && message.message == "hello private"
        )
    })
    .await;
    let ClientEvent::NewMessage { message, .. } = event else {
        unreachable!()
    };
    assert!(
        message.timestamp > 1_000_000_000_000,
        "消息时间戳应为毫秒级: {}",
        message.timestamp
    );
    let private_message_id = message.message_id;
    let local_private = c2
        .query_local_messages(id1, false, None, None, 10)
        .await
        .unwrap();
    assert!(
        local_private
            .iter()
            .any(|m| m.message == "hello private" && m.timestamp == message.timestamp)
    );

    // 群聊
    c1.send_group_message(group_id, "hello group")
        .await
        .unwrap();
    wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::NewMessage {
                peer_id,
                is_group: true,
                message,
            } if *peer_id == group_id && message.message == "hello group"
        )
    })
    .await;
    let local_group = c2
        .query_local_messages(group_id, true, None, None, 10)
        .await
        .unwrap();
    assert!(local_group.iter().any(|m| m.message == "hello group"));

    // 编辑/撤回/输入状态
    c1.edit_message(private_message_id, false, "edited private")
        .await
        .unwrap();
    wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::MessageUpdated { peer_id, is_group: false, message }
                if *peer_id == id1 && message.message == "edited private"
        )
    })
    .await;
    let local_edited = c2
        .query_local_messages(id1, false, None, None, 20)
        .await
        .unwrap();
    assert!(
        local_edited
            .iter()
            .any(|m| m.message_id == private_message_id && m.message == "edited private")
    );
    c1.recall_message(private_message_id, false).await.unwrap();
    wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::MessageUpdated { peer_id, is_group: false, message }
                if *peer_id == id1 && message.message == uchat_model::message::RECALLED_MESSAGE_TEXT
        )
    })
    .await;
    c1.send_typing(id2, false).await.unwrap();
    wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::Typing { peer_id, is_group: false, user_id }
                if *peer_id == id1 && *user_id == id1
        )
    })
    .await;

    // 离线变更查询接口应返回编辑/撤回后的消息
    let changes = c2.api.get_message_changes(0, 0, false, 500).await.unwrap();
    assert!(changes.iter().any(|c| {
        c.message.message_id == private_message_id
            && c.message.message == uchat_model::message::RECALLED_MESSAGE_TEXT
    }));

    // 媒体消息：分块上传 + 进度事件 + 缩略图生成 + 广播到接收端并落库
    let png_bytes = vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x04, 0x00, 0x00, 0x00, 0xb5,
        0x1c, 0x0c, 0x02, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64,
        0xf8, 0x0f, 0x00, 0x01, 0x05, 0x01, 0x01, 0x27, 0x18, 0xe3, 0x66, 0x00, 0x00, 0x00, 0x00,
        0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let mut events1 = c1.subscribe_events();
    let upload_id = 999_u64;
    let queued = c1
        .send_media_with_progress(upload_id, id2, false, "test.png", png_bytes)
        .await
        .unwrap();
    assert!(!queued, "在线媒体上传不应进入 outbox");
    wait_for_event(&mut events1, |event| {
        matches!(
            event,
            ClientEvent::MediaUploadProgress { upload_id: id, total, .. }
                if *id == upload_id && *total == 68
        )
    })
    .await;
    let media_msg = c1
        .query_local_messages(id2, false, None, None, 20)
        .await
        .unwrap()
        .into_iter()
        .find(|m| m.message_type == uchat_model::MessageType::Image)
        .expect("本地应已写入媒体消息");
    assert_eq!(media_msg.message_type, uchat_model::MessageType::Image);
    let dot = media_msg.message.rfind('.').expect("媒体 URL 应带扩展名");
    let thumb_url = format!("{}_thumb.jpg", &media_msg.message[..dot]);
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut thumb_bytes = None;
    while Instant::now() < deadline {
        if let Ok(resp) = reqwest::get(&thumb_url).await
            && resp.status() == 200
        {
            thumb_bytes = Some(resp.bytes().await.unwrap());
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let thumb_bytes = thumb_bytes.expect("缩略图应可访问");
    assert_eq!(&thumb_bytes[..2], &[0xff, 0xd8], "缩略图应为 JPEG");
    wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::NewMessage {
                peer_id,
                is_group: false,
                message,
            } if *peer_id == id1
                && message.message_type == uchat_model::MessageType::Image
                && message.message_id == media_msg.message_id
        )
    })
    .await;
    let local_media = c2
        .query_local_messages(id1, false, None, None, 20)
        .await
        .unwrap();
    assert!(local_media.iter().any(|m| {
        m.message_id == media_msg.message_id && m.message_type == uchat_model::MessageType::Image
    }));

    // 打开会话时上报服务端已读游标
    let _ = c2.open_conversation(id1, false).await.unwrap();
    let read_cursor = c2
        .api
        .get_conversation_read(id1, false)
        .await
        .unwrap()
        .expect("应存在已读游标");
    assert!(read_cursor.last_read_message_id >= media_msg.message_id);

    // 群管理：改名、角色、踢人权限
    c1.api
        .update_group_name(group_id, "renamed_group")
        .await
        .unwrap();
    assert!(c2.api.update_group_name(group_id, "hack").await.is_err());
    c1.api.set_group_role(group_id, id2, "admin").await.unwrap();
    c2.api
        .update_group_name(group_id, "renamed_by_admin")
        .await
        .unwrap();
    let members = c1.api.get_group_members_detail(group_id).await.unwrap();
    assert!(
        members
            .iter()
            .any(|m| m.user_id == id1 && m.role == "owner")
    );
    assert!(
        members
            .iter()
            .any(|m| m.user_id == id2 && m.role == "admin")
    );
    c1.api.remove_group_member(group_id, id2).await.unwrap();
    assert!(c2.api.get_group_messages(group_id, 0).await.is_err());

    // HTTP 增量接口 keyset：同一时间戳下 after_id 可区分已读边界
    let pairs = c1
        .api
        .get_all_private_messages_after(0, Some(0), 500)
        .await
        .unwrap();
    let pair = pairs
        .iter()
        .find(|p| p.message.message_id == private_message_id)
        .expect("HTTP after 接口应返回私聊消息");
    let same_ts_with_zero_id = c1
        .api
        .get_all_private_messages_after(pair.message.timestamp, Some(0), 500)
        .await
        .unwrap();
    assert!(
        same_ts_with_zero_id
            .iter()
            .any(|p| p.message.message_id == pair.message.message_id)
    );
    let after_self = c1
        .api
        .get_all_private_messages_after(pair.message.timestamp, Some(pair.message.message_id), 500)
        .await
        .unwrap();
    assert!(
        !after_self
            .iter()
            .any(|p| p.message.message_id == pair.message.message_id)
    );

    // 幂等重放：同一 sender/client_id 重复发送只产生一条消息
    {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::tungstenite::Message as WsMessage;
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        use uchat_model::frame::FrameCodec;
        use uchat_model::message::ClientMessage;

        let session_id = c1.state.lock().await.session_id.clone().unwrap();
        let mut req = IntoClientRequest::into_client_request(c1.api.ws_url().as_str()).unwrap();
        req.headers_mut().insert(
            "Cookie",
            format!("session_id={session_id}").parse().unwrap(),
        );
        req.headers_mut().insert(
            "x-uchat-client-version",
            uchat_model::version::RELEASE_VERSION.parse().unwrap(),
        );
        req.headers_mut().insert(
            "x-uchat-protocol-version",
            uchat_model::frame::VERSION.to_string().parse().unwrap(),
        );
        let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
        let client_id = 987_654_321_u64;
        let frame = ClientMessage::SendMessage {
            client_id,
            receiver: id2,
            message: "idempotent replay".to_string(),
            reply_to_message_id: None,
        }
        .to_frame()
        .unwrap();
        ws.send(WsMessage::Binary(frame.clone().into()))
            .await
            .unwrap();
        ws.send(WsMessage::Binary(frame.into())).await.unwrap();
        // 读取直到收到 Ack 帧
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "等待幂等 Ack 超时");
            let msg = timeout(remaining, ws.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            if let WsMessage::Binary(bytes) = msg
                && let Ok(uchat_model::message::ServerMessage::Ack { message_id, .. }) =
                    uchat_model::message::ServerMessage::from_frame(&bytes)
            {
                assert!(message_id > 0);
                break;
            }
        }
        let mut tries = 0;
        loop {
            let pairs = c1
                .api
                .get_all_private_messages_after(0, Some(0), 500)
                .await
                .unwrap();
            let count = pairs
                .iter()
                .filter(|p| p.message.message == "idempotent replay")
                .count();
            if count == 1 {
                tokio::time::sleep(Duration::from_millis(300)).await;
                let pairs2 = c1
                    .api
                    .get_all_private_messages_after(0, Some(0), 500)
                    .await
                    .unwrap();
                assert_eq!(
                    pairs2
                        .iter()
                        .filter(|p| p.message.message == "idempotent replay")
                        .count(),
                    1
                );
                break;
            }
            tries += 1;
            assert!(tries < 10, "幂等测试消息未落库或重复");
        }
        // 旧协议版本帧应收到 426 升级提示。
        let mut legacy_frame =
            uchat_model::frame::encode_raw(uchat_model::frame::Direction::C2S, 0, &[], 0).unwrap();
        legacy_frame[2] = 3;
        ws.send(WsMessage::Binary(legacy_frame.into()))
            .await
            .unwrap();
        let mut got_426 = false;
        let deadline = Instant::now() + Duration::from_secs(10);
        while !got_426 {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "等待 426 协议升级提示超时");
            let Ok(Some(Ok(msg))) = timeout(remaining, ws.next()).await else {
                continue;
            };
            if let WsMessage::Binary(bytes) = msg
                && let Ok(uchat_model::message::ServerMessage::Error { code, .. }) =
                    uchat_model::message::ServerMessage::from_frame(&bytes)
            {
                assert_eq!(code, 426);
                got_426 = true;
            }
        }
    }

    // 资料更新应推进好友联系人时间戳，离线/重连同步后可获取新用户名
    let new_name = format!("renamed_{unique}");
    c1.update_profile(&new_name).await.unwrap();
    c2.sync_all().await.unwrap();
    let contacts = c2.get_contacts_local().await.unwrap();
    assert!(
        contacts
            .friends
            .iter()
            .any(|f| f.user_id == id1 && f.username == new_name)
    );

    // 离线发送队列：断开 WS 后发送进入本地 outbox，重连后自动补发
    c1.shutdown().await;
    c1.send_message(id2, "queued while offline").await.unwrap();
    c1.connect_ws().await.unwrap();
    wait_for_event(&mut events2, |event| match event {
        ClientEvent::NewMessage {
            peer_id,
            is_group: false,
            message,
        } => *peer_id == id1 && message.message == "queued while offline",
        _ => false,
    })
    .await;

    // 推送 token 注册/注销 + 收件人离线时写入持久推送队列
    let push_token = format!("e2e-push-token-{unique}");
    c2.api
        .register_push_token(&push_token, Some("test"), None)
        .await
        .unwrap();
    c2.shutdown().await;
    // 等待服务端处理 WebSocket 断开，确保收件人被视为离线
    tokio::time::sleep(Duration::from_millis(500)).await;
    c1.send_message(id2, "push while offline").await.unwrap();
    // 给服务端异步写入 push_outbox 与后台 worker 投递留出时间
    tokio::time::sleep(Duration::from_secs(3)).await;
    c2.connect_ws().await.unwrap();
    c2.api.unregister_push_token(&push_token).await.unwrap();

    // 退出登录广播给好友，客户端收到 ContactsUpdated 事件
    c1.logout().await.unwrap();
    wait_for_event(&mut events2, |event| {
        matches!(event, ClientEvent::ContactsUpdated)
    })
    .await;

    let _ = std::fs::remove_dir_all(dir1);
    let _ = std::fs::remove_dir_all(dir2);
}

#[tokio::test]
async fn live_reply_mentions_group_approval_announcement_and_search() {
    let Ok(base_url) = std::env::var("UCHAT_LIVE_URL") else {
        eprintln!("skip live e2e: UCHAT_LIVE_URL not set");
        return;
    };
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let password = "e2e-test-password-123";

    let dir1 = temp_dir("iter1");
    let dir2 = temp_dir("iter2");
    let dir3 = temp_dir("iter3");
    let c1 = UchatClient::new(&base_url, &dir1.to_string_lossy())
        .await
        .unwrap();
    let c2 = UchatClient::new(&base_url, &dir2.to_string_lossy())
        .await
        .unwrap();
    let c3 = UchatClient::new(&base_url, &dir3.to_string_lossy())
        .await
        .unwrap();
    let id1 = c1
        .api
        .register(&format!("iter_user1_{unique}"), password)
        .await
        .unwrap();
    let id2 = c2
        .api
        .register(&format!("iter_user2_{unique}"), password)
        .await
        .unwrap();
    let id3 = c3
        .api
        .register(&format!("iter_user3_{unique}"), password)
        .await
        .unwrap();
    c1.login(id1, password).await.unwrap();
    c2.login(id2, password).await.unwrap();
    c3.login(id3, password).await.unwrap();

    // B3: 提交入群申请 -> 管理员审批 -> 入群；拒绝则不入群。
    let group_id = c1
        .api
        .create_group(&format!("iter_group_{unique}"), vec![id3])
        .await
        .unwrap();
    c2.api.join_group(group_id).await.unwrap();
    let requests = c1.list_group_join_requests(group_id).await.unwrap();
    assert!(requests.iter().any(|r| r.user_id == id2));
    c1.review_group_join_request(group_id, id2, true)
        .await
        .unwrap();
    c2.refresh_groups().await.unwrap();
    assert!(
        c2.get_contacts_local()
            .await
            .unwrap()
            .groups
            .iter()
            .any(|g| g.group_id == group_id)
    );
    c3.api.join_group(group_id).await.unwrap_err(); // 已是成员
    // 另一个用户申请后被拒绝。
    let id4 = c1
        .api
        .register(&format!("iter_user4_{unique}"), password)
        .await
        .unwrap();
    let c4 = UchatClient::new(&base_url, &temp_dir("iter4").to_string_lossy())
        .await
        .unwrap();
    c4.login(id4, password).await.unwrap();
    c4.request_join_group(group_id).await.unwrap();
    c1.review_group_join_request(group_id, id4, false)
        .await
        .unwrap();
    assert!(
        c1.list_group_join_requests(group_id)
            .await
            .unwrap()
            .is_empty()
    );

    // B4: 群公告。
    c1.update_group_announcement(group_id, "  iteration announcement  ")
        .await
        .unwrap();
    let info1 = c1.get_group_info(group_id).await.unwrap();
    assert_eq!(info1.announcement, "iteration announcement");
    let info2 = c2.get_group_info(group_id).await.unwrap();
    assert_eq!(info2.announcement, "iteration announcement");
    c2.update_group_announcement(group_id, "hack")
        .await
        .unwrap_err(); // 普通成员无权限

    // B1/B2: 引用回复 + @提及 + 本地搜索。
    let mut events1 = c1.subscribe_events();
    let mut events2 = c2.subscribe_events();
    c1.connect_ws().await.unwrap();
    c2.connect_ws().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    c1.send_group_message(group_id, "first group message")
        .await
        .unwrap();
    let event2 = wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::NewMessage { peer_id, is_group: true, message }
                if *peer_id == group_id && message.message == "first group message"
        )
    })
    .await;
    let ClientEvent::NewMessage { message: first, .. } = event2 else {
        unreachable!()
    };

    c2.send_group_message_with_meta(
        group_id,
        "reply with mention",
        Some(first.message_id),
        &[id1],
    )
    .await
    .unwrap();
    let event1 = wait_for_event(&mut events1, |event| {
        matches!(
            event,
            ClientEvent::NewMessage { peer_id, is_group: true, message }
                if *peer_id == group_id && message.message == "reply with mention"
        )
    })
    .await;
    let ClientEvent::NewMessage { message: reply, .. } = event1 else {
        unreachable!()
    };
    assert_eq!(reply.reply_to_message_id, Some(first.message_id));
    assert_eq!(reply.mentions, vec![id1]);
    // 等待发送端自己的 WS 回显落库，避免搜索与回显竞争。
    wait_for_event(&mut events2, |event| {
        matches!(
            event,
            ClientEvent::NewMessage { message, .. }
                if message.message_id == reply.message_id
        )
    })
    .await;

    // 同步接口也返回回复/提及元数据。
    let synced = c1
        .api
        .get_group_messages_after(group_id, 0, None, 100)
        .await
        .unwrap();
    let synced_reply = synced
        .iter()
        .find(|m| m.message_id == reply.message_id)
        .expect("synced reply message");
    assert_eq!(synced_reply.reply_to_message_id, Some(first.message_id));
    assert_eq!(synced_reply.mentions, vec![id1]);

    let hits = c2
        .search_messages("mention", Some(group_id), Some(true), None, None, 20)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].message.message_id, reply.message_id);
    c1.shutdown().await;
    c2.shutdown().await;
    c3.shutdown().await;
    c4.shutdown().await;
}

#[tokio::test]
async fn live_interactions_group_controls_notifications_sessions_and_direct_upload() {
    let Ok(base_url) = std::env::var("UCHAT_LIVE_URL") else {
        eprintln!("skip live e2e: UCHAT_LIVE_URL not set");
        return;
    };
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let password = "e2e-test-password-123";

    let dir1 = temp_dir("int1");
    let dir2 = temp_dir("int2");
    let dir3 = temp_dir("int3");
    let dir4 = temp_dir("int4");
    let c1 = UchatClient::new(&base_url, &dir1.to_string_lossy())
        .await
        .unwrap();
    let c2 = UchatClient::new(&base_url, &dir2.to_string_lossy())
        .await
        .unwrap();
    let c3 = UchatClient::new(&base_url, &dir3.to_string_lossy())
        .await
        .unwrap();
    let c4 = UchatClient::new(&base_url, &dir4.to_string_lossy())
        .await
        .unwrap();
    let id1 = c1
        .api
        .register(&format!("int_user1_{unique}"), password)
        .await
        .unwrap();
    let id2 = c2
        .api
        .register(&format!("int_user2_{unique}"), password)
        .await
        .unwrap();
    c1.login(id1, password).await.unwrap();
    c2.login(id2, password).await.unwrap();
    let group_id = c1
        .api
        .create_group(&format!("int_group_{unique}"), vec![id2])
        .await
        .unwrap();
    c1.refresh_contacts().await.unwrap();
    c2.refresh_contacts().await.unwrap();

    let mut events1 = c1.subscribe_events();
    let mut events2 = c2.subscribe_events();
    c1.connect_ws().await.unwrap();
    c2.connect_ws().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    c1.send_group_message(group_id, "interaction target")
        .await
        .unwrap();
    let event = wait_for_event(&mut events2, |e| {
        matches!(e, ClientEvent::NewMessage { peer_id, is_group: true, message }
            if *peer_id == group_id && message.message == "interaction target")
    })
    .await;
    let ClientEvent::NewMessage {
        message: target_msg,
        ..
    } = event
    else {
        unreachable!()
    };

    // 表情回应 + WS 广播
    let reactions = c2
        .set_message_reaction(target_msg.message_id, true, "👍", true)
        .await
        .unwrap();
    assert_eq!(reactions[0].emoji, "👍");
    assert_eq!(reactions[0].user_ids, vec![id2]);
    wait_for_event(&mut events1, |e| {
        matches!(e, ClientEvent::MessageReactionsUpdated { message_id, is_group: true, reactions }
            if *message_id == target_msg.message_id && reactions.iter().any(|r| r.emoji == "👍" && r.user_ids.contains(&id2)))
    })
    .await;
    let listed = c1
        .list_conversation_reactions(group_id, true)
        .await
        .unwrap();
    assert!(listed.iter().any(|u| u.message_id == target_msg.message_id));
    c2.set_message_reaction(target_msg.message_id, true, "👍", false)
        .await
        .unwrap();
    wait_for_event(&mut events1, |e| {
        matches!(e, ClientEvent::MessageReactionsUpdated { message_id, reactions, .. }
            if *message_id == target_msg.message_id && reactions.is_empty())
    })
    .await;

    // 收藏 / 置顶 / 服务端搜索 / 转发
    c2.set_message_favorite(target_msg.message_id, true, true)
        .await
        .unwrap();
    let favorites = c2.list_message_favorites(None, None, 20).await.unwrap();
    assert!(
        favorites
            .iter()
            .any(|f| f.message.message_id == target_msg.message_id)
    );
    c2.set_message_favorite(target_msg.message_id, true, false)
        .await
        .unwrap();
    assert!(
        c2.list_message_favorites(None, None, 20)
            .await
            .unwrap()
            .is_empty()
    );

    c2.set_message_pin(target_msg.message_id, true, true)
        .await
        .unwrap();
    let pins = c2.list_pinned_messages(group_id, true).await.unwrap();
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].message_id, target_msg.message_id);
    c2.set_message_pin(target_msg.message_id, true, false)
        .await
        .unwrap();
    assert!(
        c2.list_pinned_messages(group_id, true)
            .await
            .unwrap()
            .is_empty()
    );

    let found = c1
        .search_conversation_messages(group_id, true, "interaction", None, None, 20)
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message_id, target_msg.message_id);
    let global = c1
        .search_global_messages("interaction", None, None, None, 20)
        .await
        .unwrap();
    assert!(global.iter().any(|h| h.is_group
        && h.peer_id == group_id
        && h.message.message_id == target_msg.message_id));
    let exported = c1
        .export_conversation_messages(group_id, true, None, None, 50)
        .await
        .unwrap();
    assert!(
        exported
            .iter()
            .any(|m| m.message_id == target_msg.message_id)
    );

    let forwarded = c1
        .forward_messages(vec![(target_msg.message_id, true)], vec![(id2, false)])
        .await
        .unwrap();
    assert_eq!(forwarded.len(), 1);
    assert_eq!(forwarded[0].message, "interaction target");
    wait_for_event(&mut events2, |e| {
        matches!(e, ClientEvent::NewMessage { peer_id, is_group: false, message }
            if *peer_id == id1 && message.message == "interaction target")
    })
    .await;

    // 群成员禁言 / 全员禁言 / 群文件
    c1.set_group_member_mute(group_id, id2, Some(3600))
        .await
        .unwrap();
    let members = c1.get_group_members_detail(group_id).await.unwrap();
    assert!(
        members
            .iter()
            .any(|m| m.user_id == id2 && m.muted_until.is_some())
    );
    c2.send_group_message(group_id, "muted attempt")
        .await
        .unwrap();
    let failed = wait_for_event(&mut events2, |e| {
        matches!(e, ClientEvent::MessageFailed { .. })
    })
    .await;
    let ClientEvent::MessageFailed { error, .. } = failed else {
        unreachable!()
    };
    assert!(
        error.contains("403") || error.contains("禁言"),
        "unexpected error: {error}"
    );
    c1.set_group_member_mute(group_id, id2, None).await.unwrap();
    c1.set_group_mute_all(group_id, true).await.unwrap();
    let info = c1.get_group_info(group_id).await.unwrap();
    assert!(info.mute_all);
    c2.send_group_message(group_id, "mute all attempt")
        .await
        .unwrap();
    let failed = wait_for_event(&mut events2, |e| {
        matches!(e, ClientEvent::MessageFailed { .. })
    })
    .await;
    let ClientEvent::MessageFailed { error, .. } = failed else {
        unreachable!()
    };
    assert!(
        error.contains("403") || error.contains("全员禁言"),
        "unexpected error: {error}"
    );
    c1.set_group_mute_all(group_id, false).await.unwrap();

    // 媒体直传/回退上传 + 群文件列表
    let png_bytes = vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x04, 0x00, 0x00, 0x00, 0xb5,
        0x1c, 0x0c, 0x02, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64,
        0xf8, 0x0f, 0x00, 0x01, 0x05, 0x01, 0x01, 0x27, 0x18, 0xe3, 0x66, 0x00, 0x00, 0x00, 0x00,
        0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let queued = c1
        .send_media_with_progress(777, group_id, true, "direct.png", png_bytes.clone())
        .await
        .unwrap();
    assert!(!queued);
    let files = c1.list_group_files(group_id, None, None, 20).await.unwrap();
    let uploaded = files
        .iter()
        .find(|f| f.file_name.ends_with(".png"))
        .unwrap()
        .clone();
    c1.delete_group_file(group_id, uploaded.message_id)
        .await
        .unwrap();
    let files = c1.list_group_files(group_id, None, None, 20).await.unwrap();
    assert!(!files.iter().any(|f| f.message_id == uploaded.message_id));

    // 预签名直传路径（MinIO/S3 环境会返回 direct=true；本地存储环境走 multipart 回退）
    let ticket = c1
        .api
        .create_media_upload_ticket(id2, false, "presign.png", png_bytes.len() as u64)
        .await
        .unwrap();
    if ticket.direct {
        let url = ticket.upload_url.clone().unwrap();
        let method =
            reqwest::Method::from_bytes(ticket.method.as_deref().unwrap_or("PUT").as_bytes())
                .unwrap();
        let mut req = reqwest::Client::new()
            .request(method, url)
            .header(reqwest::header::CONTENT_TYPE, &ticket.content_type)
            .body(png_bytes.clone());
        for h in &ticket.headers {
            if !h.name.eq_ignore_ascii_case("host")
                && !h.name.eq_ignore_ascii_case("content-length")
                && !h.name.eq_ignore_ascii_case("content-type")
            {
                req = req.header(&h.name, &h.value);
            }
        }
        let resp = req.send().await.unwrap();
        assert!(
            resp.status().is_success(),
            "presigned PUT failed: {}",
            resp.status()
        );
        let committed = c1
            .api
            .commit_media_upload(id2, false, "presign.png", &ticket.object_path)
            .await
            .unwrap();
        assert_eq!(committed.message_type, uchat_model::MessageType::Image);
    }

    // 通知设置 / 会话静音
    let settings = c2.get_notification_settings().await.unwrap();
    assert!(settings.push_enabled);
    let updated = c2
        .update_notification_settings(
            false,
            Some(chrono::Utc::now().timestamp_millis() + 3_600_000),
        )
        .await
        .unwrap();
    assert!(!updated.push_enabled);
    assert!(updated.dnd_until.is_some());
    let updated = c2
        .update_notification_settings_full(
            true,
            None,
            Some(false),
            Some(true),
            Some(1320),
            Some(420),
            Some(480),
        )
        .await
        .unwrap();
    assert!(!updated.notify_private);
    assert!(updated.notify_group);
    assert_eq!(updated.quiet_start_minute, Some(1320));
    assert_eq!(updated.quiet_end_minute, Some(420));
    assert_eq!(updated.timezone_offset_minutes, 480);
    let restored = c2
        .update_notification_settings_full(true, None, Some(true), Some(true), None, None, Some(0))
        .await
        .unwrap();
    assert!(restored.notify_private);
    let mute = c2
        .set_conversation_mute(group_id, true, true, None)
        .await
        .unwrap();
    assert!(mute.muted);
    let mute2 = c2.get_conversation_mute(group_id, true).await.unwrap();
    assert!(mute2.muted);
    c2.set_conversation_mute(group_id, true, false, None)
        .await
        .unwrap();

    // 设备/会话管理
    let sessions = c1.list_sessions().await.unwrap();
    assert!(sessions.iter().any(|s| s.current));
    let id3 = c3
        .api
        .register(&format!("int_user3_{unique}"), password)
        .await
        .unwrap();
    let _ = id3;
    // 第二个会话登录同一用户
    let id4 = c4
        .api
        .register(&format!("int_user4_{unique}"), password)
        .await
        .unwrap();
    let _ = id4;
    let other = UchatClient::new(&base_url, &temp_dir("int5").to_string_lossy())
        .await
        .unwrap();
    other.login(id1, password).await.unwrap();
    let sessions = c1.list_sessions().await.unwrap();
    assert!(sessions.iter().any(|s| !s.current));
    let other_session = sessions.iter().find(|s| !s.current).unwrap().clone();
    c1.revoke_session(&other_session.session_key).await.unwrap();
    assert!(other.api.validate_session().await.unwrap().is_none());

    c1.shutdown().await;
    c2.shutdown().await;
    c3.shutdown().await;
    c4.shutdown().await;
    other.shutdown().await;
}

#[tokio::test]
async fn live_version_metadata_and_strict_client_compatibility() {
    let Ok(base_url) = std::env::var("UCHAT_LIVE_URL") else {
        eprintln!("skip live e2e: UCHAT_LIVE_URL not set");
        return;
    };
    let endpoint = format!("{}/meta/version", base_url.trim_end_matches('/'));
    let meta: serde_json::Value = reqwest::get(&endpoint).await.unwrap().json().await.unwrap();
    assert_eq!(meta["code"], 200);
    let data = &meta["data"];
    assert_eq!(data["protocol_version"], uchat_model::frame::VERSION);
    assert_eq!(data["min_protocol_version"], uchat_model::frame::VERSION);
    assert!(data["server_version"].is_string());
    assert!(data["min_client_version"].is_string());
    assert!(data["upgrade_url"].as_str().is_some_and(|v| !v.is_empty()));
    assert!(data["db_schema_version"].as_u64().unwrap_or(0) >= 13);

    let client = reqwest::Client::new();
    // 缺少版本头应被严格拒绝（426 Upgrade Required）
    let resp = client
        .get(format!(
            "{}/auth/check_session",
            base_url.trim_end_matches('/')
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 426);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["code"], 426);
    assert!(
        body["data"]["upgrade_url"]
            .as_str()
            .is_some_and(|v| !v.is_empty())
    );

    // 旧协议版本应被拒绝，并携带最低客户端版本
    let resp = client
        .get(format!(
            "{}/auth/check_session",
            base_url.trim_end_matches('/')
        ))
        .header(
            "x-uchat-client-version",
            uchat_model::version::RELEASE_VERSION,
        )
        .header(
            "x-uchat-protocol-version",
            (uchat_model::frame::VERSION - 1).to_string(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 426);

    // 合法版本头应进入正常鉴权流程（未登录返回 401）
    let resp = client
        .get(format!(
            "{}/auth/check_session",
            base_url.trim_end_matches('/')
        ))
        .header(
            "x-uchat-client-version",
            uchat_model::version::RELEASE_VERSION,
        )
        .header(
            "x-uchat-protocol-version",
            uchat_model::frame::VERSION.to_string(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 401);

    let dir = temp_dir("compat");
    let c = UchatClient::new(&base_url, &dir.to_string_lossy())
        .await
        .unwrap();
    let info = c.check_server_compatibility().await.unwrap();
    assert_eq!(info.protocol_version, uchat_model::frame::VERSION);
    c.shutdown().await;
}
