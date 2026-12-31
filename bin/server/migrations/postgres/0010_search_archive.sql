-- 服务端全文搜索：pg_trgm 三元组索引加速 ILIKE / 会话内与全局搜索
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX IF NOT EXISTS idx_messages_message_trgm
    ON messages USING gin (message gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_group_messages_message_trgm
    ON ugroup_messages USING gin (message gin_trgm_ops);

-- 消息归档表（与主表字段一致，用于保留策略迁移）
CREATE TABLE IF NOT EXISTS messages_archive (
    id BIGINT PRIMARY KEY,
    sender_id INTEGER NOT NULL,
    receiver_id INTEGER NOT NULL,
    message_type message_type NOT NULL,
    message TEXT NOT NULL,
    timestamp BIGINT NOT NULL DEFAULT 0,
    updated_at BIGINT NOT NULL DEFAULT 0,
    edited_at BIGINT,
    recalled BOOLEAN NOT NULL DEFAULT FALSE,
    reply_to_message_id BIGINT,
    mentions INTEGER[] NOT NULL DEFAULT '{}',
    archived_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_messages_archive_time
    ON messages_archive(timestamp, id);
CREATE INDEX IF NOT EXISTS idx_messages_archive_sender_time
    ON messages_archive(sender_id, timestamp, id);
CREATE INDEX IF NOT EXISTS idx_messages_archive_receiver_time
    ON messages_archive(receiver_id, timestamp, id);

CREATE TABLE IF NOT EXISTS ugroup_messages_archive (
    id BIGINT PRIMARY KEY,
    group_id INTEGER NOT NULL,
    sender_id INTEGER NOT NULL,
    message_type message_type NOT NULL,
    message TEXT NOT NULL,
    timestamp BIGINT NOT NULL DEFAULT 0,
    updated_at BIGINT NOT NULL DEFAULT 0,
    edited_at BIGINT,
    recalled BOOLEAN NOT NULL DEFAULT FALSE,
    reply_to_message_id BIGINT,
    mentions INTEGER[] NOT NULL DEFAULT '{}',
    archived_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_ugroup_messages_archive_group_time
    ON ugroup_messages_archive(group_id, timestamp, id);
