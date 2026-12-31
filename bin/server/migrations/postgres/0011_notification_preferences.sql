-- 通知偏好细化：按私聊/群聊类型开关、静默时段与用户时区偏移
ALTER TABLE user_notification_settings
    ADD COLUMN IF NOT EXISTS notify_private BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS notify_group BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS quiet_start_minute INTEGER,
    ADD COLUMN IF NOT EXISTS quiet_end_minute INTEGER,
    ADD COLUMN IF NOT EXISTS timezone_offset_minutes INTEGER NOT NULL DEFAULT 0;
