-- 推送死信存储：worker 达到最大重试次数后归档，便于排查与告警
CREATE TABLE IF NOT EXISTS push_dead_letters (
    id BIGSERIAL PRIMARY KEY,
    original_id BIGINT NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    payload TEXT NOT NULL,
    attempts INTEGER NOT NULL,
    last_error TEXT,
    failed_at BIGINT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_push_dead_letters_failed_at
    ON push_dead_letters(failed_at DESC);
CREATE INDEX IF NOT EXISTS idx_push_dead_letters_user
    ON push_dead_letters(user_id, failed_at DESC);
