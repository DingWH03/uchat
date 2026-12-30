ALTER TABLE push_tokens ADD COLUMN provider VARCHAR(32) NOT NULL DEFAULT 'webhook' AFTER platform;
CREATE INDEX idx_push_tokens_provider ON push_tokens(user_id, provider);
