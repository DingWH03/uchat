ALTER TABLE group_members ADD COLUMN role VARCHAR(16) NOT NULL DEFAULT 'member';
UPDATE group_members gm JOIN ugroups g ON gm.group_id = g.id
SET gm.role = 'owner' WHERE gm.user_id = g.creator_id AND gm.role = 'member';

CREATE TABLE IF NOT EXISTS friend_requests (
    from_user_id INT UNSIGNED NOT NULL,
    to_user_id INT UNSIGNED NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (from_user_id, to_user_id),
    FOREIGN KEY (from_user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (to_user_id) REFERENCES users(id) ON DELETE CASCADE,
    INDEX idx_friend_requests_to (to_user_id, created_at)
);
CREATE TABLE IF NOT EXISTS group_join_requests (
    group_id INT UNSIGNED NOT NULL,
    user_id INT UNSIGNED NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (group_id, user_id),
    FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS conversation_read_cursors (
    user_id INT UNSIGNED NOT NULL,
    peer_id INT UNSIGNED NOT NULL,
    is_group TINYINT(1) NOT NULL DEFAULT 0,
    last_read_message_id BIGINT UNSIGNED NOT NULL DEFAULT 0,
    last_read_timestamp BIGINT NOT NULL DEFAULT 0,
    updated_at DATETIME DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, peer_id, is_group),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
