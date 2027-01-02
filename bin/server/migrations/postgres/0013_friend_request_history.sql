-- 好友申请处理历史（同意/拒绝后保留，供“新的朋友”页面展示历史记录）
CREATE TABLE IF NOT EXISTS friend_request_history (
    id BIGSERIAL PRIMARY KEY,
    from_user_id INTEGER NOT NULL,
    to_user_id INTEGER NOT NULL,
    status VARCHAR(16) NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    handled_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (from_user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (to_user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_friend_request_history_from
    ON friend_request_history (from_user_id, handled_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_friend_request_history_to
    ON friend_request_history (to_user_id, handled_at DESC, id DESC);
