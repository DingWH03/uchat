DO $$ BEGIN
    CREATE TYPE role_type AS ENUM ('admin', 'user');
EXCEPTION WHEN duplicate_object THEN NULL; END $$;
DO $$ BEGIN
    CREATE TYPE message_type AS ENUM ('text', 'image', 'file', 'video', 'audio');
EXCEPTION WHEN duplicate_object THEN NULL; END $$;

CREATE TABLE IF NOT EXISTS users (
    id SERIAL PRIMARY KEY,
    username VARCHAR(255) NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    role role_type NOT NULL DEFAULT 'user',
    bio VARCHAR(256),
    avatar_url VARCHAR(255),
    friends_updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    groups_updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS messages (
    id BIGSERIAL PRIMARY KEY,
    sender_id INTEGER NOT NULL,
    receiver_id INTEGER NOT NULL,
    message_type message_type NOT NULL,
    message TEXT NOT NULL,
    timestamp BIGINT NOT NULL DEFAULT 0,
    FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (receiver_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS friendships (
    user_id INTEGER NOT NULL,
    friend_id INTEGER NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, friend_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (friend_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS ugroups (
    id SERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    creator_id INTEGER NOT NULL,
    description VARCHAR(256),
    avatar_url VARCHAR(255),
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (creator_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS group_members (
    group_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    joined_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (group_id, user_id),
    FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS ugroup_messages (
    id BIGSERIAL PRIMARY KEY,
    group_id INTEGER NOT NULL,
    sender_id INTEGER NOT NULL,
    message_type message_type NOT NULL DEFAULT 'text',
    message TEXT NOT NULL,
    timestamp BIGINT NOT NULL DEFAULT 0,
    FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
    FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE OR REPLACE VIEW recent_private_messages_view AS
SELECT m.id, m.sender_id, sender.username AS sender_username, m.receiver_id,
       receiver.username AS receiver_username, m.message_type,
       LEFT(m.message, 100) AS message_preview, m.timestamp
FROM messages AS m
JOIN users AS sender ON m.sender_id = sender.id
JOIN users AS receiver ON m.receiver_id = receiver.id;

CREATE INDEX IF NOT EXISTS idx_sender_receiver_time ON messages (sender_id, receiver_id, timestamp, id);
CREATE INDEX IF NOT EXISTS idx_receiver_sender_time ON messages (receiver_id, sender_id, timestamp, id);
CREATE INDEX IF NOT EXISTS idx_receiver_time ON messages (receiver_id, timestamp, id);
CREATE INDEX IF NOT EXISTS idx_messages_timestamp_id ON messages (timestamp, id);
CREATE INDEX IF NOT EXISTS idx_user_id ON group_members (user_id, group_id);
CREATE INDEX IF NOT EXISTS idx_group_time ON ugroup_messages (group_id, timestamp, id);
CREATE INDEX IF NOT EXISTS idx_group_timestamp_id ON ugroup_messages (timestamp, id);
CREATE INDEX IF NOT EXISTS idx_sender_group_time ON ugroup_messages (sender_id, group_id, timestamp, id);

CREATE OR REPLACE FUNCTION trg_friendships_insert_fn() RETURNS TRIGGER AS $$
BEGIN
    UPDATE users SET friends_updated_at = NOW() WHERE id = NEW.user_id;
    UPDATE users SET friends_updated_at = NOW() WHERE id = NEW.friend_id;
    RETURN NEW;
END; $$ LANGUAGE plpgsql;
CREATE OR REPLACE FUNCTION trg_friendships_delete_fn() RETURNS TRIGGER AS $$
BEGIN
    UPDATE users SET friends_updated_at = NOW() WHERE id = OLD.user_id;
    UPDATE users SET friends_updated_at = NOW() WHERE id = OLD.friend_id;
    RETURN OLD;
END; $$ LANGUAGE plpgsql;
CREATE OR REPLACE FUNCTION trg_group_members_insert_fn() RETURNS TRIGGER AS $$
BEGIN
    UPDATE users SET groups_updated_at = NOW() WHERE id = NEW.user_id;
    RETURN NEW;
END; $$ LANGUAGE plpgsql;
CREATE OR REPLACE FUNCTION trg_group_members_delete_fn() RETURNS TRIGGER AS $$
BEGIN
    UPDATE users SET groups_updated_at = NOW() WHERE id = OLD.user_id;
    RETURN OLD;
END; $$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_friendships_insert ON friendships;
CREATE TRIGGER trg_friendships_insert AFTER INSERT ON friendships FOR EACH ROW EXECUTE FUNCTION trg_friendships_insert_fn();
DROP TRIGGER IF EXISTS trg_friendships_delete ON friendships;
CREATE TRIGGER trg_friendships_delete AFTER DELETE ON friendships FOR EACH ROW EXECUTE FUNCTION trg_friendships_delete_fn();
DROP TRIGGER IF EXISTS trg_group_members_insert ON group_members;
CREATE TRIGGER trg_group_members_insert AFTER INSERT ON group_members FOR EACH ROW EXECUTE FUNCTION trg_group_members_insert_fn();
DROP TRIGGER IF EXISTS trg_group_members_delete ON group_members;
CREATE TRIGGER trg_group_members_delete AFTER DELETE ON group_members FOR EACH ROW EXECUTE FUNCTION trg_group_members_delete_fn();
