ALTER TABLE messages ADD COLUMN updated_at BIGINT NOT NULL DEFAULT 0;
ALTER TABLE ugroup_messages ADD COLUMN updated_at BIGINT NOT NULL DEFAULT 0;
UPDATE messages SET updated_at = timestamp WHERE updated_at = 0;
UPDATE ugroup_messages SET updated_at = timestamp WHERE updated_at = 0;
ALTER TABLE messages ADD COLUMN edited_at BIGINT NULL;
ALTER TABLE ugroup_messages ADD COLUMN edited_at BIGINT NULL;
ALTER TABLE messages ADD COLUMN recalled TINYINT(1) NOT NULL DEFAULT 0;
ALTER TABLE ugroup_messages ADD COLUMN recalled TINYINT(1) NOT NULL DEFAULT 0;
ALTER TABLE messages ADD INDEX idx_messages_updated (updated_at, id);
ALTER TABLE ugroup_messages ADD INDEX idx_group_messages_updated (updated_at, id);

CREATE TABLE IF NOT EXISTS message_idempotency (
    sender_id INT UNSIGNED NOT NULL,
    client_id BIGINT NOT NULL,
    is_group TINYINT(1) NOT NULL,
    message_id BIGINT UNSIGNED NOT NULL,
    timestamp BIGINT NOT NULL,
    created_at DATETIME(3) DEFAULT CURRENT_TIMESTAMP(3),
    PRIMARY KEY (sender_id, client_id)
);
