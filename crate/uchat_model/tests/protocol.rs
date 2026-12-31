use uchat_model::ReactionGroup;
use uchat_model::event::ActorKind;
use uchat_model::event::content::private::ProfileInfo;
use uchat_model::event::content::public::{PublicEvent, PublicEventContent, PublicLoginStatus};
use uchat_model::frame::{
    Direction, FrameCodec, FrameError, MAX_FRAME_PAYLOAD, decode_raw, encode_raw,
};
use uchat_model::message::{ClientMessage, MAX_MESSAGE_BYTES, ServerMessage};

#[test]
fn frame_roundtrip_and_boundaries() {
    let payload = b"hello";
    let encoded = encode_raw(Direction::C2S, 3, payload, 0).unwrap();
    let raw = decode_raw(&encoded).unwrap();
    assert_eq!(raw.header.dir, Direction::C2S);
    assert_eq!(raw.header.kind_u8, 3);
    assert_eq!(raw.payload, payload);

    // 尾随字节与截断都必须被拒绝。
    let mut trailing = encoded.clone();
    trailing.push(0xff);
    assert!(matches!(
        decode_raw(&trailing),
        Err(FrameError::TrailingBytes(1))
    ));
    assert!(matches!(
        decode_raw(&encoded[..encoded.len() - 1]),
        Err(FrameError::Truncated)
    ));

    // 超过帧负载上限的编码/解码应被拒绝，且不应根据声明长度分配内存。
    let oversized = vec![0u8; MAX_FRAME_PAYLOAD + 1];
    assert!(matches!(
        encode_raw(Direction::C2S, 0, &oversized, 0),
        Err(FrameError::PayloadTooLarge(_))
    ));
    let mut raw_header = Vec::new();
    raw_header.extend_from_slice(b"IM");
    raw_header.push(uchat_model::frame::VERSION); // current version
    raw_header.push(0); // direction
    raw_header.push(0); // kind
    raw_header.extend_from_slice(&0u16.to_be_bytes());
    raw_header.extend_from_slice(&((MAX_FRAME_PAYLOAD + 1) as u32).to_be_bytes());
    assert!(matches!(
        decode_raw(&raw_header),
        Err(FrameError::PayloadTooLarge(_))
    ));

    // 错误方向与魔数。
    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    assert!(matches!(
        decode_raw(&bad_magic),
        Err(FrameError::InvalidMagic(_))
    ));
    let mut bad_version = encoded.clone();
    bad_version[2] = uchat_model::frame::VERSION.wrapping_add(1);
    assert!(matches!(
        decode_raw(&bad_version),
        Err(FrameError::InvalidVersion(_))
    ));
    let server_frame = encode_raw(Direction::S2C, 0, b"", 0).unwrap();
    assert!(matches!(
        ClientMessage::from_frame(&server_frame),
        Err(FrameError::InvalidDirection(_))
    ));
}

#[test]
fn client_message_roundtrip_and_limits() {
    let private = ClientMessage::SendMessage {
        client_id: 1001,
        receiver: 42,
        message: "hello 世界".to_string(),
        reply_to_message_id: Some(77),
    };
    let frame = private.to_frame().unwrap();
    match ClientMessage::from_frame(&frame).unwrap() {
        ClientMessage::SendMessage {
            client_id,
            receiver,
            message,
            reply_to_message_id,
        } => {
            assert_eq!(client_id, 1001);
            assert_eq!(receiver, 42);
            assert_eq!(message, "hello 世界");
            assert_eq!(reply_to_message_id, Some(77));
        }
        other => panic!("unexpected message: {other:?}"),
    }

    let group = ClientMessage::SendGroupMessage {
        client_id: 1002,
        group_id: 9,
        message: "group".to_string(),
        reply_to_message_id: None,
        mentions: vec![1, 2],
    };
    let frame = group.to_frame().unwrap();
    match ClientMessage::from_frame(&frame).unwrap() {
        ClientMessage::SendGroupMessage {
            client_id,
            group_id,
            message,
            reply_to_message_id,
            mentions,
        } => {
            assert_eq!(client_id, 1002);
            assert_eq!(group_id, 9);
            assert_eq!(message, "group");
            assert_eq!(reply_to_message_id, None);
            assert_eq!(mentions, vec![1, 2]);
        }
        other => panic!("unexpected message: {other:?}"),
    }

    let edit = ClientMessage::EditMessage {
        message_id: 77,
        is_group: true,
        message: "edited".to_string(),
    };
    match ClientMessage::from_frame(&edit.to_frame().unwrap()).unwrap() {
        ClientMessage::EditMessage {
            message_id,
            is_group,
            message,
        } => {
            assert_eq!(message_id, 77);
            assert!(is_group);
            assert_eq!(message, "edited");
        }
        other => panic!("unexpected edit message: {other:?}"),
    }
    let recall = ClientMessage::RecallMessage {
        message_id: 88,
        is_group: false,
    };
    assert!(matches!(
        ClientMessage::from_frame(&recall.to_frame().unwrap()).unwrap(),
        ClientMessage::RecallMessage {
            message_id: 88,
            is_group: false
        }
    ));
    let typing = ClientMessage::Typing {
        peer_id: 9,
        is_group: true,
    };
    assert!(matches!(
        ClientMessage::from_frame(&typing.to_frame().unwrap()).unwrap(),
        ClientMessage::Typing {
            peer_id: 9,
            is_group: true
        }
    ));

    // 声明长度超过上限时在分配前拒绝。
    let mut payload = Vec::new();
    payload.extend_from_slice(&1u64.to_be_bytes()); // client_id
    payload.extend_from_slice(&1u32.to_be_bytes()); // receiver
    payload.extend_from_slice(&((MAX_MESSAGE_BYTES + 1) as u32).to_be_bytes());
    let oversized_claim = encode_raw(Direction::C2S, 0, &payload, 0).unwrap();
    assert!(matches!(
        ClientMessage::from_frame(&oversized_claim),
        Err(FrameError::PayloadTooLarge(_))
    ));

    // 多余字节应被拒绝。
    let mut with_trailing = frame.clone();
    with_trailing.push(0);
    assert!(matches!(
        ClientMessage::from_frame(&with_trailing),
        Err(FrameError::TrailingBytes(_))
    ));
}

#[test]
fn server_message_roundtrip_and_limits() {
    let private = ServerMessage::SendMessage {
        message_id: 123,
        sender: 1,
        receiver: 2,
        message: "hi".to_string(),
        timestamp: 1_700_000_000_000,
        reply_to_message_id: Some(55),
    };
    let frame = private.to_frame().unwrap();
    match ServerMessage::from_frame(&frame).unwrap() {
        ServerMessage::SendMessage {
            message_id,
            sender,
            receiver,
            message,
            timestamp,
            reply_to_message_id,
        } => {
            assert_eq!(message_id, 123);
            assert_eq!(sender, 1);
            assert_eq!(receiver, 2);
            assert_eq!(message, "hi");
            assert_eq!(timestamp, 1_700_000_000_000);
            assert_eq!(reply_to_message_id, Some(55));
        }
        other => panic!("unexpected message: {other:?}"),
    }

    let group = ServerMessage::SendGroupMessage {
        message_id: 5,
        sender: 2,
        group_id: 3,
        message: "group".to_string(),
        timestamp: 10,
        reply_to_message_id: Some(1),
        mentions: vec![9, 10],
    };
    let frame = group.to_frame().unwrap();
    match ServerMessage::from_frame(&frame).unwrap() {
        ServerMessage::SendGroupMessage {
            message_id,
            group_id,
            reply_to_message_id,
            mentions,
            ..
        } => {
            assert_eq!(message_id, 5);
            assert_eq!(group_id, 3);
            assert_eq!(reply_to_message_id, Some(1));
            assert_eq!(mentions, vec![9, 10]);
        }
        other => panic!("unexpected message: {other:?}"),
    }

    let media = ServerMessage::MediaMessage {
        message_id: 8,
        sender: 1,
        receiver: 2,
        message_type: uchat_model::MessageType::Image,
        message: "https://cdn.example.com/a.png".to_string(),
        timestamp: 1234,
    };
    let frame = media.to_frame().unwrap();
    match ServerMessage::from_frame(&frame).unwrap() {
        ServerMessage::MediaMessage {
            message_id,
            message_type,
            message,
            ..
        } => {
            assert_eq!(message_id, 8);
            assert_eq!(message_type, uchat_model::MessageType::Image);
            assert_eq!(message, "https://cdn.example.com/a.png");
        }
        other => panic!("unexpected media message: {other:?}"),
    }
    let group_media = ServerMessage::GroupMediaMessage {
        message_id: 9,
        sender: 1,
        group_id: 3,
        message_type: uchat_model::MessageType::File,
        message: "https://cdn.example.com/a.pdf".to_string(),
        timestamp: 1235,
    };
    let frame = group_media.to_frame().unwrap();
    match ServerMessage::from_frame(&frame).unwrap() {
        ServerMessage::GroupMediaMessage {
            group_id,
            message_type,
            ..
        } => {
            assert_eq!(group_id, 3);
            assert_eq!(message_type, uchat_model::MessageType::File);
        }
        other => panic!("unexpected group media message: {other:?}"),
    }

    let ack = ServerMessage::Ack {
        client_id: 42,
        message_id: 99,
        timestamp: 1234,
        peer_id: 7,
        is_group: true,
    };
    assert!(matches!(
        ServerMessage::from_frame(&ack.to_frame().unwrap()).unwrap(),
        ServerMessage::Ack {
            client_id: 42,
            message_id: 99,
            timestamp: 1234,
            peer_id: 7,
            is_group: true
        }
    ));
    let updated = ServerMessage::MessageUpdated {
        message_id: 99,
        sender: 7,
        peer_id: 8,
        is_group: false,
        message: "updated".to_string(),
        timestamp: 1234,
    };
    assert!(matches!(
        ServerMessage::from_frame(&updated.to_frame().unwrap()).unwrap(),
        ServerMessage::MessageUpdated { message_id: 99, message, .. } if message == "updated"
    ));
    let typing = ServerMessage::Typing {
        user_id: 7,
        peer_id: 8,
        is_group: true,
    };
    assert!(matches!(
        ServerMessage::from_frame(&typing.to_frame().unwrap()).unwrap(),
        ServerMessage::Typing {
            user_id: 7,
            peer_id: 8,
            is_group: true
        }
    ));
    let reactions = ServerMessage::MessageReactionsUpdated {
        message_id: 123,
        is_group: true,
        reactions: vec![ReactionGroup {
            emoji: "👍".to_string(),
            user_ids: vec![1, 2],
        }],
    };
    match ServerMessage::from_frame(&reactions.to_frame().unwrap()).unwrap() {
        ServerMessage::MessageReactionsUpdated {
            message_id,
            is_group,
            reactions,
        } => {
            assert_eq!(message_id, 123);
            assert!(is_group);
            assert_eq!(reactions.len(), 1);
            assert_eq!(reactions[0].emoji, "👍");
            assert_eq!(reactions[0].user_ids, vec![1, 2]);
        }
        other => panic!("unexpected reactions message: {other:?}"),
    }
    let error = ServerMessage::Error {
        client_id: 5,
        code: 400,
        message: "bad".to_string(),
    };
    assert!(matches!(
        ServerMessage::from_frame(&error.to_frame().unwrap()).unwrap(),
        ServerMessage::Error { client_id: 5, code: 400, message } if message == "bad"
    ));

    let event = PublicEvent {
        event_id: 7,
        timestamp: 99,
        actor: ActorKind::User,
        actor_user_id: Some(42),
        event_name: PublicEventContent::LoginOut,
    };
    let frame = ServerMessage::Event(event).to_frame().unwrap();
    match ServerMessage::from_frame(&frame).unwrap() {
        ServerMessage::Event(PublicEvent {
            event_id,
            timestamp,
            actor,
            actor_user_id,
            event_name,
        }) => {
            assert_eq!(event_id, 7);
            assert_eq!(timestamp, 99);
            assert_eq!(actor, ActorKind::User);
            assert_eq!(actor_user_id, Some(42));
            assert_eq!(event_name, PublicEventContent::LoginOut);
        }
        other => panic!("unexpected message: {other:?}"),
    }

    // 声明超大消息长度时拒绝，不分配对应大缓冲区。
    let mut payload = Vec::new();
    payload.extend_from_slice(&1u64.to_be_bytes()); // message_id
    payload.extend_from_slice(&1u32.to_be_bytes()); // sender
    payload.extend_from_slice(&2u32.to_be_bytes()); // receiver
    payload.extend_from_slice(&0i64.to_be_bytes()); // timestamp
    payload.extend_from_slice(&((MAX_MESSAGE_BYTES + 1) as u32).to_be_bytes());
    let oversized = encode_raw(Direction::S2C, 0, &payload, 0).unwrap();
    assert!(matches!(
        ServerMessage::from_frame(&oversized),
        Err(FrameError::PayloadTooLarge(_))
    ));
}

#[test]
fn public_event_roundtrip_and_bounds() {
    let events = [
        PublicEvent {
            event_id: 1,
            timestamp: 10,
            actor: ActorKind::User,
            actor_user_id: Some(1),
            event_name: PublicEventContent::LoginIn {
                status: PublicLoginStatus::Success,
                ip_prefix: "203.0.113.0/24".to_string(),
            },
        },
        PublicEvent {
            event_id: 2,
            timestamp: 11,
            actor: ActorKind::User,
            actor_user_id: Some(1),
            event_name: PublicEventContent::LoginOut,
        },
        PublicEvent {
            event_id: 3,
            timestamp: 12,
            actor: ActorKind::User,
            actor_user_id: Some(1),
            event_name: PublicEventContent::UpdateProfile {
                profile_info: ProfileInfo {
                    user_id: Some(3),
                    group_id: None,
                },
            },
        },
        PublicEvent {
            event_id: 4,
            timestamp: 13,
            actor: ActorKind::Group,
            actor_user_id: Some(1),
            event_name: PublicEventContent::NoContent,
        },
    ];
    for ev in events {
        let bytes = ev.to_bytes();
        let decoded = PublicEvent::from_bytes(&bytes).unwrap();
        assert_eq!(decoded.event_id, ev.event_id);
        assert_eq!(decoded.timestamp, ev.timestamp);
        assert_eq!(decoded.actor, ev.actor);
        assert_eq!(decoded.actor_user_id, ev.actor_user_id);
        assert_eq!(decoded.event_name, ev.event_name);
    }

    let base = PublicEvent {
        event_id: 1,
        timestamp: 10,
        actor: ActorKind::User,
        actor_user_id: Some(1),
        event_name: PublicEventContent::LoginIn {
            status: PublicLoginStatus::Success,
            ip_prefix: "203.0.113.0/24".to_string(),
        },
    }
    .to_bytes();

    // 尾随字节。
    let mut trailing = base.clone();
    trailing.push(0);
    assert!(matches!(
        PublicEvent::from_bytes(&trailing),
        Err(FrameError::TrailingBytes(1))
    ));

    // 声明超长字符串长度：actor_user_id 存在时 content 起始偏移 26，tag(1)+status(1) 后是 string_len。
    let mut huge_string = base.clone();
    huge_string[28..32].copy_from_slice(&10_000u32.to_be_bytes());
    assert!(matches!(
        PublicEvent::from_bytes(&huge_string),
        Err(FrameError::PayloadTooLarge(_))
    ));

    // 声明超长 content_len：event_id(8)+timestamp(8)+actor(1)+opt_u32(5) 后为 clen。
    let mut huge_content = base.clone();
    huge_content[22..26].copy_from_slice(&10_000u32.to_be_bytes());
    assert!(matches!(
        PublicEvent::from_bytes(&huge_content),
        Err(FrameError::PayloadTooLarge(_))
    ));

    // 截断。
    assert!(matches!(
        PublicEvent::from_bytes(&base[..base.len() - 1]),
        Err(FrameError::Truncated)
    ));
}
