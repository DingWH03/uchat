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

    // 媒体消息：REST 上传 + 广播到接收端，包含 message_type 并落库
    let png_bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 1, 2, 3];
    let media_msg = c1
        .api
        .send_media(id2, false, "test.png", png_bytes)
        .await
        .unwrap();
    assert_eq!(media_msg.message_type, uchat_model::MessageType::Image);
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
        let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
        let client_id = 987_654_321_u64;
        let frame = ClientMessage::SendMessage {
            client_id,
            receiver: id2,
            message: "idempotent replay".to_string(),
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
