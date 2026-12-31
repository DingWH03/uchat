use crate::{
    MessageId, ReactionGroup, Timestamp, UserId,
    event::content::public::PublicEvent,
    frame::{Direction, FrameCodec, FrameError, ensure_consumed, ensure_remaining},
};
use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};

/// 单条消息允许携带的最大 @提及数量。
pub const MAX_MENTIONS: usize = 512;
/// 单条消息允许的最大表情回应种类与用户数。
pub const MAX_REACTIONS: usize = 32;
const MAX_REACTION_USERS: usize = 512;
const MAX_EMOJI_BYTES: usize = 128;

fn write_opt_u64(out: &mut Vec<u8>, value: Option<u64>) {
    match value {
        Some(v) => {
            out.write_u8(1).unwrap();
            out.write_u64::<BigEndian>(v).unwrap();
        }
        None => out.write_u8(0).unwrap(),
    }
}

fn read_opt_u64(c: &mut Cursor<&[u8]>) -> Result<Option<u64>, FrameError> {
    match c.read_u8()? {
        0 => Ok(None),
        1 => Ok(Some(c.read_u64::<BigEndian>()?)),
        x => Err(FrameError::InvalidKind(x)),
    }
}

fn write_u32_list(out: &mut Vec<u8>, values: &[u32]) {
    out.write_u32::<BigEndian>(values.len() as u32).unwrap();
    for value in values {
        out.write_u32::<BigEndian>(*value).unwrap();
    }
}

fn read_u32_list(c: &mut Cursor<&[u8]>) -> Result<Vec<u32>, FrameError> {
    let count = c.read_u32::<BigEndian>()? as usize;
    if count > MAX_MENTIONS {
        return Err(FrameError::PayloadTooLarge(count));
    }
    ensure_remaining(c, count.saturating_mul(4))?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(c.read_u32::<BigEndian>()?);
    }
    Ok(values)
}

fn write_reactions(out: &mut Vec<u8>, reactions: &[ReactionGroup]) {
    out.write_u32::<BigEndian>(reactions.len() as u32).unwrap();
    for group in reactions {
        let emoji = group.emoji.as_bytes();
        out.write_u32::<BigEndian>(emoji.len() as u32).unwrap();
        out.extend_from_slice(emoji);
        write_u32_list(out, &group.user_ids);
    }
}

fn read_reactions(c: &mut Cursor<&[u8]>) -> Result<Vec<ReactionGroup>, FrameError> {
    let count = c.read_u32::<BigEndian>()? as usize;
    if count > MAX_REACTIONS {
        return Err(FrameError::PayloadTooLarge(count));
    }
    let mut reactions = Vec::with_capacity(count);
    for _ in 0..count {
        let len = c.read_u32::<BigEndian>()? as usize;
        if len == 0 || len > MAX_EMOJI_BYTES {
            return Err(FrameError::PayloadTooLarge(len));
        }
        ensure_remaining(c, len)?;
        let mut buf = vec![0u8; len];
        c.read_exact(&mut buf)?;
        let emoji = String::from_utf8(buf)?;
        let users = read_u32_list(c)?;
        if users.len() > MAX_REACTION_USERS {
            return Err(FrameError::PayloadTooLarge(users.len()));
        }
        reactions.push(ReactionGroup {
            emoji,
            user_ids: users,
        });
    }
    Ok(reactions)
}

/// 单条聊天消息内容上限（UTF-8 字节数）。
pub const MAX_MESSAGE_BYTES: usize = 16 * 1024;
/// 撤回消息在客户端/数据库中展示的占位内容。
pub const RECALLED_MESSAGE_TEXT: &str = "消息已撤回";

#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum ClientMessage {
    SendMessage {
        client_id: u64,
        receiver: UserId,
        message: String,
        #[serde(default)]
        reply_to_message_id: Option<MessageId>,
    },
    SendGroupMessage {
        client_id: u64,
        group_id: UserId,
        message: String,
        #[serde(default)]
        reply_to_message_id: Option<MessageId>,
        #[serde(default)]
        mentions: Vec<UserId>,
    },
    EditMessage {
        message_id: MessageId,
        is_group: bool,
        message: String,
    },
    RecallMessage {
        message_id: MessageId,
        is_group: bool,
    },
    Typing {
        peer_id: u32,
        is_group: bool,
    },
}

#[derive(Serialize, Debug)]
#[serde(tag = "type")]
pub enum ServerMessage {
    SendMessage {
        message_id: MessageId, // 消息ID
        sender: UserId,
        receiver: UserId,
        message: String,
        timestamp: Timestamp, // 毫秒级 Unix 时间戳
        #[serde(default)]
        reply_to_message_id: Option<MessageId>,
    },
    SendGroupMessage {
        message_id: MessageId, // 消息ID
        sender: UserId,
        group_id: UserId,
        message: String,
        timestamp: Timestamp, // 毫秒级 Unix 时间戳
        #[serde(default)]
        reply_to_message_id: Option<MessageId>,
        #[serde(default)]
        mentions: Vec<UserId>,
    },
    MediaMessage {
        message_id: MessageId,
        sender: UserId,
        receiver: UserId,
        message_type: crate::MessageType,
        message: String,
        timestamp: Timestamp,
    },
    GroupMediaMessage {
        message_id: MessageId,
        sender: UserId,
        group_id: UserId,
        message_type: crate::MessageType,
        message: String,
        timestamp: Timestamp,
    },
    /// 服务端确认消息已成功落库。
    Ack {
        client_id: u64,
        message_id: MessageId,
        timestamp: Timestamp,
        peer_id: u32,
        is_group: bool,
    },
    /// 消息编辑或撤回后的更新广播。
    MessageUpdated {
        message_id: MessageId,
        sender: UserId,
        peer_id: u32,
        is_group: bool,
        message: String,
        timestamp: Timestamp,
    },
    /// 对方正在输入（临时事件，不落库）。
    Typing {
        user_id: UserId,
        peer_id: u32,
        is_group: bool,
    },
    /// 发送失败/校验失败的错误回执。
    Error {
        client_id: u64,
        code: u16,
        message: String,
    },
    /// 消息表情回应更新广播。
    MessageReactionsUpdated {
        message_id: MessageId,
        is_group: bool,
        reactions: Vec<ReactionGroup>,
    },
    Event(PublicEvent),
}

/* ---------------- ClientMessage: C2S ---------------- */

impl ClientMessage {
    #[inline]
    fn kind_u8(&self) -> u8 {
        match self {
            ClientMessage::SendMessage { .. } => 0,
            ClientMessage::SendGroupMessage { .. } => 1,
            ClientMessage::EditMessage { .. } => 2,
            ClientMessage::RecallMessage { .. } => 3,
            ClientMessage::Typing { .. } => 4,
        }
    }

    fn encode_payload(&self, out: &mut Vec<u8>) {
        match self {
            ClientMessage::SendMessage {
                client_id,
                receiver,
                message,
                reply_to_message_id,
            } => {
                out.write_u64::<BigEndian>(*client_id).unwrap();
                out.write_u32::<BigEndian>(*receiver).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
                write_opt_u64(out, *reply_to_message_id);
            }
            ClientMessage::SendGroupMessage {
                client_id,
                group_id,
                message,
                reply_to_message_id,
                mentions,
            } => {
                out.write_u64::<BigEndian>(*client_id).unwrap();
                out.write_u32::<BigEndian>(*group_id).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
                write_opt_u64(out, *reply_to_message_id);
                write_u32_list(out, mentions);
            }
            ClientMessage::EditMessage {
                message_id,
                is_group,
                message,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u8(*is_group as u8).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
            }
            ClientMessage::RecallMessage {
                message_id,
                is_group,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u8(*is_group as u8).unwrap();
            }
            ClientMessage::Typing { peer_id, is_group } => {
                out.write_u32::<BigEndian>(*peer_id).unwrap();
                out.write_u8(*is_group as u8).unwrap();
            }
        }
    }

    fn decode_payload(kind: u8, mut c: Cursor<&[u8]>) -> Result<Self, FrameError> {
        fn read_string(c: &mut Cursor<&[u8]>) -> Result<String, FrameError> {
            let len = c.read_u32::<BigEndian>()? as usize;
            if len > MAX_MESSAGE_BYTES {
                return Err(FrameError::PayloadTooLarge(len));
            }
            ensure_remaining(c, len)?;
            let mut buf = vec![0u8; len];
            c.read_exact(&mut buf)?;
            Ok(String::from_utf8(buf)?)
        }
        fn read_bool(c: &mut Cursor<&[u8]>) -> Result<bool, FrameError> {
            match c.read_u8()? {
                0 => Ok(false),
                1 => Ok(true),
                x => Err(FrameError::InvalidKind(x)),
            }
        }
        match kind {
            0 => {
                let client_id = c.read_u64::<BigEndian>()?;
                let receiver = c.read_u32::<BigEndian>()?;
                let message = read_string(&mut c)?;
                let reply_to_message_id = read_opt_u64(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ClientMessage::SendMessage {
                    client_id,
                    receiver,
                    message,
                    reply_to_message_id,
                })
            }
            1 => {
                let client_id = c.read_u64::<BigEndian>()?;
                let group_id = c.read_u32::<BigEndian>()?;
                let message = read_string(&mut c)?;
                let reply_to_message_id = read_opt_u64(&mut c)?;
                let mentions = read_u32_list(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ClientMessage::SendGroupMessage {
                    client_id,
                    group_id,
                    message,
                    reply_to_message_id,
                    mentions,
                })
            }
            2 => {
                let message_id = c.read_u64::<BigEndian>()?;
                let is_group = read_bool(&mut c)?;
                let message = read_string(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ClientMessage::EditMessage {
                    message_id,
                    is_group,
                    message,
                })
            }
            3 => {
                let message_id = c.read_u64::<BigEndian>()?;
                let is_group = read_bool(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ClientMessage::RecallMessage {
                    message_id,
                    is_group,
                })
            }
            4 => {
                let peer_id = c.read_u32::<BigEndian>()?;
                let is_group = read_bool(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ClientMessage::Typing { peer_id, is_group })
            }
            x => Err(FrameError::InvalidKind(x)),
        }
    }
}

impl FrameCodec for ClientMessage {
    const DIR: Direction = Direction::C2S;
    fn kind(&self) -> u8 {
        self.kind_u8()
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        self.encode_payload(&mut out);
        out
    }

    fn from_bytes(kind: u8, payload: &[u8]) -> Result<Self, FrameError> {
        Self::decode_payload(kind, Cursor::new(payload))
    }
}

/* ---------------- ServerMessage: S2C ---------------- */

impl ServerMessage {
    #[inline]
    fn kind_u8(&self) -> u8 {
        match self {
            ServerMessage::SendMessage { .. } => 0,
            ServerMessage::SendGroupMessage { .. } => 1,
            ServerMessage::Event(_) => 2,
            ServerMessage::MediaMessage { .. } => 3,
            ServerMessage::GroupMediaMessage { .. } => 4,
            ServerMessage::Ack { .. } => 5,
            ServerMessage::MessageUpdated { .. } => 6,
            ServerMessage::Typing { .. } => 7,
            ServerMessage::Error { .. } => 8,
            ServerMessage::MessageReactionsUpdated { .. } => 9,
        }
    }

    fn encode_payload(&self, out: &mut Vec<u8>) {
        match self {
            ServerMessage::SendMessage {
                message_id,
                sender,
                receiver,
                message,
                timestamp,
                reply_to_message_id,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u32::<BigEndian>(*sender).unwrap();
                out.write_u32::<BigEndian>(*receiver).unwrap();
                out.write_i64::<BigEndian>(*timestamp).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
                write_opt_u64(out, *reply_to_message_id);
            }
            ServerMessage::SendGroupMessage {
                message_id,
                sender,
                group_id,
                message,
                timestamp,
                reply_to_message_id,
                mentions,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u32::<BigEndian>(*sender).unwrap();
                out.write_u32::<BigEndian>(*group_id).unwrap();
                out.write_i64::<BigEndian>(*timestamp).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
                write_opt_u64(out, *reply_to_message_id);
                write_u32_list(out, mentions);
            }
            ServerMessage::MediaMessage {
                message_id,
                sender,
                receiver,
                message_type,
                message,
                timestamp,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u32::<BigEndian>(*sender).unwrap();
                out.write_u32::<BigEndian>(*receiver).unwrap();
                out.write_i64::<BigEndian>(*timestamp).unwrap();
                out.write_u8(message_type.to_u8()).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
            }
            ServerMessage::GroupMediaMessage {
                message_id,
                sender,
                group_id,
                message_type,
                message,
                timestamp,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u32::<BigEndian>(*sender).unwrap();
                out.write_u32::<BigEndian>(*group_id).unwrap();
                out.write_i64::<BigEndian>(*timestamp).unwrap();
                out.write_u8(message_type.to_u8()).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
            }
            ServerMessage::Ack {
                client_id,
                message_id,
                timestamp,
                peer_id,
                is_group,
            } => {
                out.write_u64::<BigEndian>(*client_id).unwrap();
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_i64::<BigEndian>(*timestamp).unwrap();
                out.write_u32::<BigEndian>(*peer_id).unwrap();
                out.write_u8(*is_group as u8).unwrap();
            }
            ServerMessage::MessageUpdated {
                message_id,
                sender,
                peer_id,
                is_group,
                message,
                timestamp,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u32::<BigEndian>(*sender).unwrap();
                out.write_u32::<BigEndian>(*peer_id).unwrap();
                out.write_u8(*is_group as u8).unwrap();
                out.write_i64::<BigEndian>(*timestamp).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
            }
            ServerMessage::Typing {
                user_id,
                peer_id,
                is_group,
            } => {
                out.write_u32::<BigEndian>(*user_id).unwrap();
                out.write_u32::<BigEndian>(*peer_id).unwrap();
                out.write_u8(*is_group as u8).unwrap();
            }
            ServerMessage::Error {
                client_id,
                code,
                message,
            } => {
                out.write_u64::<BigEndian>(*client_id).unwrap();
                out.write_u16::<BigEndian>(*code).unwrap();
                let m = message.as_bytes();
                out.write_u32::<BigEndian>(m.len() as u32).unwrap();
                out.extend_from_slice(m);
            }
            ServerMessage::MessageReactionsUpdated {
                message_id,
                is_group,
                reactions,
            } => {
                out.write_u64::<BigEndian>(*message_id).unwrap();
                out.write_u8(*is_group as u8).unwrap();
                write_reactions(out, reactions);
            }
            ServerMessage::Event(ev) => {
                let bytes = ev.to_bytes();
                out.extend_from_slice(&bytes);
            }
        }
    }

    fn decode_payload(kind: u8, mut c: Cursor<&[u8]>) -> Result<Self, FrameError> {
        match kind {
            0 => {
                let message_id = c.read_u64::<BigEndian>()?;
                let sender = c.read_u32::<BigEndian>()?;
                let receiver = c.read_u32::<BigEndian>()?;
                let timestamp = c.read_i64::<BigEndian>()?;
                let len = c.read_u32::<BigEndian>()? as usize;
                if len > MAX_MESSAGE_BYTES {
                    return Err(FrameError::PayloadTooLarge(len));
                }
                ensure_remaining(&c, len)?;
                let mut buf = vec![0u8; len];
                c.read_exact(&mut buf)?;
                let message = String::from_utf8(buf)?;
                let reply_to_message_id = read_opt_u64(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ServerMessage::SendMessage {
                    message_id,
                    sender,
                    receiver,
                    message,
                    timestamp,
                    reply_to_message_id,
                })
            }
            1 => {
                let message_id = c.read_u64::<BigEndian>()?;
                let sender = c.read_u32::<BigEndian>()?;
                let group_id = c.read_u32::<BigEndian>()?;
                let timestamp = c.read_i64::<BigEndian>()?;
                let len = c.read_u32::<BigEndian>()? as usize;
                if len > MAX_MESSAGE_BYTES {
                    return Err(FrameError::PayloadTooLarge(len));
                }
                ensure_remaining(&c, len)?;
                let mut buf = vec![0u8; len];
                c.read_exact(&mut buf)?;
                let message = String::from_utf8(buf)?;
                let reply_to_message_id = read_opt_u64(&mut c)?;
                let mentions = read_u32_list(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ServerMessage::SendGroupMessage {
                    message_id,
                    sender,
                    group_id,
                    message,
                    timestamp,
                    reply_to_message_id,
                    mentions,
                })
            }
            3 | 4 => {
                let message_id = c.read_u64::<BigEndian>()?;
                let sender = c.read_u32::<BigEndian>()?;
                let target = c.read_u32::<BigEndian>()?;
                let timestamp = c.read_i64::<BigEndian>()?;
                let type_code = c.read_u8()?;
                let message_type = crate::MessageType::from_u8(type_code)
                    .ok_or(FrameError::InvalidKind(type_code))?;
                let len = c.read_u32::<BigEndian>()? as usize;
                if len > MAX_MESSAGE_BYTES {
                    return Err(FrameError::PayloadTooLarge(len));
                }
                ensure_remaining(&c, len)?;
                let mut buf = vec![0u8; len];
                c.read_exact(&mut buf)?;
                ensure_consumed(&c)?;
                let message = String::from_utf8(buf)?;
                if kind == 3 {
                    Ok(ServerMessage::MediaMessage {
                        message_id,
                        sender,
                        receiver: target,
                        message_type,
                        message,
                        timestamp,
                    })
                } else {
                    Ok(ServerMessage::GroupMediaMessage {
                        message_id,
                        sender,
                        group_id: target,
                        message_type,
                        message,
                        timestamp,
                    })
                }
            }
            5 => {
                let client_id = c.read_u64::<BigEndian>()?;
                let message_id = c.read_u64::<BigEndian>()?;
                let timestamp = c.read_i64::<BigEndian>()?;
                let peer_id = c.read_u32::<BigEndian>()?;
                let is_group = match c.read_u8()? {
                    0 => false,
                    1 => true,
                    x => return Err(FrameError::InvalidKind(x)),
                };
                ensure_consumed(&c)?;
                Ok(ServerMessage::Ack {
                    client_id,
                    message_id,
                    timestamp,
                    peer_id,
                    is_group,
                })
            }
            6 => {
                let message_id = c.read_u64::<BigEndian>()?;
                let sender = c.read_u32::<BigEndian>()?;
                let peer_id = c.read_u32::<BigEndian>()?;
                let is_group = match c.read_u8()? {
                    0 => false,
                    1 => true,
                    x => return Err(FrameError::InvalidKind(x)),
                };
                let timestamp = c.read_i64::<BigEndian>()?;
                let len = c.read_u32::<BigEndian>()? as usize;
                if len > MAX_MESSAGE_BYTES {
                    return Err(FrameError::PayloadTooLarge(len));
                }
                ensure_remaining(&c, len)?;
                let mut buf = vec![0u8; len];
                c.read_exact(&mut buf)?;
                ensure_consumed(&c)?;
                let message = String::from_utf8(buf)?;
                Ok(ServerMessage::MessageUpdated {
                    message_id,
                    sender,
                    peer_id,
                    is_group,
                    message,
                    timestamp,
                })
            }
            7 => {
                let user_id = c.read_u32::<BigEndian>()?;
                let peer_id = c.read_u32::<BigEndian>()?;
                let is_group = match c.read_u8()? {
                    0 => false,
                    1 => true,
                    x => return Err(FrameError::InvalidKind(x)),
                };
                ensure_consumed(&c)?;
                Ok(ServerMessage::Typing {
                    user_id,
                    peer_id,
                    is_group,
                })
            }
            8 => {
                let client_id = c.read_u64::<BigEndian>()?;
                let code = c.read_u16::<BigEndian>()?;
                let len = c.read_u32::<BigEndian>()? as usize;
                if len > MAX_MESSAGE_BYTES {
                    return Err(FrameError::PayloadTooLarge(len));
                }
                ensure_remaining(&c, len)?;
                let mut buf = vec![0u8; len];
                c.read_exact(&mut buf)?;
                ensure_consumed(&c)?;
                let message = String::from_utf8(buf)?;
                Ok(ServerMessage::Error {
                    client_id,
                    code,
                    message,
                })
            }
            9 => {
                let message_id = c.read_u64::<BigEndian>()?;
                let is_group = match c.read_u8()? {
                    0 => false,
                    1 => true,
                    x => return Err(FrameError::InvalidKind(x)),
                };
                let reactions = read_reactions(&mut c)?;
                ensure_consumed(&c)?;
                Ok(ServerMessage::MessageReactionsUpdated {
                    message_id,
                    is_group,
                    reactions,
                })
            }
            2 => {
                // 剩余 payload 全部属于 PublicEvent
                let remaining = {
                    let start = c.position() as usize;
                    &c.get_ref()[start..]
                };
                let ev = PublicEvent::from_bytes(remaining)?;
                Ok(ServerMessage::Event(ev))
            }
            x => Err(FrameError::InvalidKind(x)),
        }
    }
}

impl FrameCodec for ServerMessage {
    const DIR: Direction = Direction::S2C;
    fn kind(&self) -> u8 {
        self.kind_u8()
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(96); // 预估容量
        self.encode_payload(&mut out);
        out
    }

    fn from_bytes(kind: u8, payload: &[u8]) -> Result<Self, FrameError> {
        Self::decode_payload(kind, Cursor::new(payload))
    }
}
