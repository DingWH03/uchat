ALTER TABLE push_tokens ADD COLUMN IF NOT EXISTS provider VARCHAR(32) NOT NULL DEFAULT 'webhook';
CREATE INDEX IF NOT EXISTS idx_push_tokens_provider ON push_tokens(user_id, provider);
