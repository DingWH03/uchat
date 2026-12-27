ALTER TABLE group_members ADD COLUMN IF NOT EXISTS role VARCHAR(16) NOT NULL DEFAULT 'member';
UPDATE group_members gm SET role = 'owner'
FROM ugroups g WHERE gm.group_id = g.id AND gm.user_id = g.creator_id AND gm.role = 'member';

CREATE TABLE IF NOT EXISTS friend_requests (
    from_user_id INTEGER NOT NULL,
    to_user_id INTEGER NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (from_user_id, to_user_id),
    FOREIGN KEY (from_user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (to_user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_friend_requests_to ON friend_requests (to_user_id, created_at);

CREATE TABLE IF NOT EXISTS group_join_requests (
    group_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (group_id, user_id),
    FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS conversation_read_cursors (
    user_id INTEGER NOT NULL,
    peer_id INTEGER NOT NULL,
    is_group BOOLEAN NOT NULL DEFAULT FALSE,
    last_read_message_id BIGINT NOT NULL DEFAULT 0,
    last_read_timestamp BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, peer_id, is_group),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
