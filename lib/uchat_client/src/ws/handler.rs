use uchat_model::message::ServerMessage;
use uchat_model::frame::FrameCodec;

pub async fn handle_binary_message(data: &[u8]) {
    match ServerMessage::from_frame(data) {
        Ok(msg) => match msg {
            ServerMessage::SendMessage {
                message_id,
                sender,
                message,
                ..
            } => {
                log::info!(
                    "recv private msg from {}: id={} msg={}",
                    sender, message_id, message
                );
            }
            ServerMessage::SendGroupMessage {
                message_id,
                sender,
                group_id,
                message,
                ..
            } => {
                log::info!(
                    "recv group msg from {} in group {}: id={} msg={}",
                    sender, group_id, message_id, message
                );
            }
            ServerMessage::Event(event) => {
                log::info!("recv event: {:?}", event);
            }
        },
        Err(e) => {
            log::error!("failed to decode server message: {}", e);
        }
    }
}
