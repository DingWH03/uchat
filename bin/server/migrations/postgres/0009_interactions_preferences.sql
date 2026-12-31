-- 群禁言/全员禁言
ALTER TABLE group_members ADD COLUMN IF NOT EXISTS muted_until BIGINT;
ALTER TABLE ugroups ADD COLUMN IF NOT EXISTS mute_all BOOLEAN NOT NULL DEFAULT FALSE;

-- 消息表情回应
CREATE TABLE IF NOT EXISTS message_reactions (
    message_id BIGINT NOT NULL,
    is_group BOOLEAN NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    emoji VARCHAR(32) NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (message_id, is_group, user_id, emoji)
);
CREATE INDEX IF NOT EXISTS idx_message_reactions_message
    ON message_reactions(is_group, message_id);

-- 消息收藏（每用户）
CREATE TABLE IF NOT EXISTS message_favorites (
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    message_id BIGINT NOT NULL,
    is_group BOOLEAN NOT NULL,
    peer_id INTEGER NOT NULL,
    created_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, is_group, message_id)
);
CREATE INDEX IF NOT EXISTS idx_message_favorites_user
    ON message_favorites(user_id, created_at DESC);

-- 会话内置顶消息（每用户）
CREATE TABLE IF NOT EXISTS pinned_messages (
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    message_id BIGINT NOT NULL,
    is_group BOOLEAN NOT NULL,
    peer_id INTEGER NOT NULL,
    pinned_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, is_group, message_id)
);
CREATE INDEX IF NOT EXISTS idx_pinned_messages_user_conv
    ON pinned_messages(user_id, peer_id, is_group, pinned_at DESC);

-- 通知偏好（全局推送开关/免打扰）
CREATE TABLE IF NOT EXISTS user_notification_settings (
    user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    push_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    dnd_until BIGINT,
    updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- 按会话静音
CREATE TABLE IF NOT EXISTS conversation_mutes (
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    peer_id INTEGER NOT NULL,
    is_group BOOLEAN NOT NULL,
    is_muted BOOLEAN NOT NULL DEFAULT TRUE,
    muted_until BIGINT,
    updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, peer_id, is_group)
);
