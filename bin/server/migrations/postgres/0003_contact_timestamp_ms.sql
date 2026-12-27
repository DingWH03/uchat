ALTER TABLE users
    ALTER COLUMN friends_updated_at TYPE TIMESTAMP(3) USING friends_updated_at,
    ALTER COLUMN groups_updated_at TYPE TIMESTAMP(3) USING groups_updated_at;
