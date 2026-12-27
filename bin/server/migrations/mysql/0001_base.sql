CREATE TABLE IF NOT EXISTS users (
    id INT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    username VARCHAR(255) NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    role ENUM('admin', 'user') NOT NULL DEFAULT 'user',
    bio VARCHAR(256) DEFAULT NULL,
    avatar_url VARCHAR(255) DEFAULT NULL,
    friends_updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    groups_updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS messages (
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    sender_id INT UNSIGNED NOT NULL,
    receiver_id INT UNSIGNED NOT NULL,
    message_type ENUM('text', 'image', 'file', 'video', 'audio') NOT NULL,
    message TEXT NOT NULL,
    timestamp BIGINT DEFAULT 0 NOT NULL,
    FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (receiver_id) REFERENCES users(id) ON DELETE CASCADE,
    INDEX idx_sender_receiver_time (sender_id, receiver_id, timestamp, id),
    INDEX idx_receiver_sender_time (receiver_id, sender_id, timestamp, id),
    INDEX idx_receiver_time (receiver_id, timestamp, id),
    INDEX idx_messages_timestamp_id (timestamp, id)
);
CREATE TABLE IF NOT EXISTS friendships (
    user_id INT UNSIGNED NOT NULL,
    friend_id INT UNSIGNED NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, friend_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (friend_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS ugroups (
    id INT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    name VARCHAR(255) NOT NULL,
    creator_id INT UNSIGNED NOT NULL,
    description VARCHAR(256) DEFAULT NULL,
    avatar_url VARCHAR(255) DEFAULT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (creator_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS group_members (
    group_id INT UNSIGNED NOT NULL,
    user_id INT UNSIGNED NOT NULL,
    joined_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (group_id, user_id),
    FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
    INDEX idx_user_id (user_id, group_id)
);
CREATE TABLE IF NOT EXISTS ugroup_messages (
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    group_id INT UNSIGNED NOT NULL,
    sender_id INT UNSIGNED NOT NULL,
    message_type ENUM('text', 'image', 'file', 'video', 'audio') NOT NULL,
    message TEXT NOT NULL,
    timestamp BIGINT DEFAULT 0 NOT NULL,
    FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
    FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE,
    INDEX idx_group_time (group_id, timestamp, id),
    INDEX idx_group_timestamp_id (timestamp, id),
    INDEX idx_sender_group_time (sender_id, group_id, timestamp, id)
);
CREATE OR REPLACE VIEW recent_private_messages_view AS
SELECT m.id, m.sender_id, sender.username AS sender_username, m.receiver_id,
       receiver.username AS receiver_username, m.message_type,
       LEFT(m.message, 100) AS message_preview, m.timestamp
FROM messages AS m
JOIN users AS sender ON m.sender_id = sender.id
JOIN users AS receiver ON m.receiver_id = receiver.id;

DROP TRIGGER IF EXISTS trg_friendships_insert;
CREATE TRIGGER trg_friendships_insert AFTER INSERT ON friendships FOR EACH ROW BEGIN
    UPDATE users SET friends_updated_at = NOW() WHERE id = NEW.user_id;
    UPDATE users SET friends_updated_at = NOW() WHERE id = NEW.friend_id;
END;
DROP TRIGGER IF EXISTS trg_friendships_delete;
CREATE TRIGGER trg_friendships_delete AFTER DELETE ON friendships FOR EACH ROW BEGIN
    UPDATE users SET friends_updated_at = NOW() WHERE id = OLD.user_id;
    UPDATE users SET friends_updated_at = NOW() WHERE id = OLD.friend_id;
END;
DROP TRIGGER IF EXISTS trg_group_members_insert;
CREATE TRIGGER trg_group_members_insert AFTER INSERT ON group_members FOR EACH ROW BEGIN
    UPDATE users SET groups_updated_at = NOW() WHERE id = NEW.user_id;
END;
DROP TRIGGER IF EXISTS trg_group_members_delete;
CREATE TRIGGER trg_group_members_delete AFTER DELETE ON group_members FOR EACH ROW BEGIN
    UPDATE users SET groups_updated_at = NOW() WHERE id = OLD.user_id;
END;
