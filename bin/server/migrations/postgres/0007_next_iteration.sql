-- A5：消息变更同步与多实例推送队列索引/租约
ALTER TABLE messages ADD COLUMN IF NOT EXISTS reply_to_message_id BIGINT;
ALTER TABLE ugroup_messages ADD COLUMN IF NOT EXISTS reply_to_message_id BIGINT;
ALTER TABLE messages ADD COLUMN IF NOT EXISTS mentions INTEGER[] NOT NULL DEFAULT '{}';
ALTER TABLE ugroup_messages ADD COLUMN IF NOT EXISTS mentions INTEGER[] NOT NULL DEFAULT '{}';

CREATE INDEX IF NOT EXISTS idx_messages_sender_updated ON messages(sender_id, updated_at, id);
CREATE INDEX IF NOT EXISTS idx_messages_receiver_updated ON messages(receiver_id, updated_at, id);
CREATE INDEX IF NOT EXISTS idx_group_messages_group_updated ON ugroup_messages(group_id, updated_at, id);

ALTER TABLE push_outbox ADD COLUMN IF NOT EXISTS locked_by TEXT;
ALTER TABLE push_outbox ADD COLUMN IF NOT EXISTS locked_until BIGINT;
CREATE INDEX IF NOT EXISTS idx_push_outbox_lease ON push_outbox(locked_until, next_attempt_at, id);

-- B3：群加入审批索引
CREATE INDEX IF NOT EXISTS idx_group_join_requests_group_created
    ON group_join_requests(group_id, created_at);

-- B4：群公告
ALTER TABLE ugroups ADD COLUMN IF NOT EXISTS announcement TEXT NOT NULL DEFAULT '';
