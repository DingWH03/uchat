ALTER TABLE messages ADD COLUMN IF NOT EXISTS updated_at BIGINT NOT NULL DEFAULT 0;
ALTER TABLE ugroup_messages ADD COLUMN IF NOT EXISTS updated_at BIGINT NOT NULL DEFAULT 0;
UPDATE messages SET updated_at = timestamp WHERE updated_at = 0;
UPDATE ugroup_messages SET updated_at = timestamp WHERE updated_at = 0;
ALTER TABLE messages ADD COLUMN IF NOT EXISTS edited_at BIGINT;
ALTER TABLE ugroup_messages ADD COLUMN IF NOT EXISTS edited_at BIGINT;
ALTER TABLE messages ADD COLUMN IF NOT EXISTS recalled BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE ugroup_messages ADD COLUMN IF NOT EXISTS recalled BOOLEAN NOT NULL DEFAULT FALSE;
CREATE INDEX IF NOT EXISTS idx_messages_updated ON messages(updated_at, id);
CREATE INDEX IF NOT EXISTS idx_group_messages_updated ON ugroup_messages(updated_at, id);

CREATE TABLE IF NOT EXISTS message_idempotency (
    sender_id INTEGER NOT NULL,
    client_id BIGINT NOT NULL,
    is_group BOOLEAN NOT NULL,
    message_id BIGINT NOT NULL,
    timestamp BIGINT NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (sender_id, client_id)
);
