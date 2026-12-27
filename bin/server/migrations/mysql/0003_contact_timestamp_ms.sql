ALTER TABLE users
    MODIFY friends_updated_at DATETIME(3) DEFAULT CURRENT_TIMESTAMP(3),
    MODIFY groups_updated_at DATETIME(3) DEFAULT CURRENT_TIMESTAMP(3);

DROP TRIGGER IF EXISTS trg_friendships_insert;
CREATE TRIGGER trg_friendships_insert AFTER INSERT ON friendships FOR EACH ROW BEGIN
    UPDATE users SET friends_updated_at = NOW(3) WHERE id = NEW.user_id;
    UPDATE users SET friends_updated_at = NOW(3) WHERE id = NEW.friend_id;
END;
DROP TRIGGER IF EXISTS trg_friendships_delete;
CREATE TRIGGER trg_friendships_delete AFTER DELETE ON friendships FOR EACH ROW BEGIN
    UPDATE users SET friends_updated_at = NOW(3) WHERE id = OLD.user_id;
    UPDATE users SET friends_updated_at = NOW(3) WHERE id = OLD.friend_id;
END;
DROP TRIGGER IF EXISTS trg_group_members_insert;
CREATE TRIGGER trg_group_members_insert AFTER INSERT ON group_members FOR EACH ROW BEGIN
    UPDATE users SET groups_updated_at = NOW(3) WHERE id = NEW.user_id;
END;
DROP TRIGGER IF EXISTS trg_group_members_delete;
CREATE TRIGGER trg_group_members_delete AFTER DELETE ON group_members FOR EACH ROW BEGIN
    UPDATE users SET groups_updated_at = NOW(3) WHERE id = OLD.user_id;
END;
