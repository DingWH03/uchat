# 备份与恢复

> 生产 Docker/复用已有 PostgreSQL/Redis/RustFS 场景的完整备份、恢复与升级流程见 [Wiki 部署手册 §9](wiki/deployment.md#9-备份恢复与升级)。

Uchat 的数据由两部分组成：

1. PostgreSQL 数据库（用户、好友/群组、消息、已读游标、推送队列/死信等）；
2. 对象存储（MinIO/S3 或 `[local].enabled=true` 时的本地目录）。

## 1. 备份

脚本：`deploy/backup.sh`（需要 `python3` 与 `pg_dump`，远程主机请安装 `postgresql-client`）。

```bash
sudo install -d -m 700 /var/backups/uchat
sudo UCHAT_CONFIG=/etc/uchat/config.toml \
     UCHAT_BACKUP_DIR=/var/backups/uchat \
     ./deploy/backup.sh
```

产物：

- `db-<UTC时间>.dump`：`pg_dump -Fc` 自定义格式（保留 schema 与数据）；
- `storage-<UTC时间>.tar.gz`：仅当本地存储启用且目录存在时生成，归档根为存储目录内容；
- `SHA256SUMS-<UTC时间>`：以上文件校验和；
- 可选 `config-<UTC时间>.toml`：仅当 `UCHAT_BACKUP_INCLUDE_CONFIG=1` 时复制（权限 0600）。

默认保留 14 天，可通过 `UCHAT_BACKUP_RETENTION_DAYS` 调整。MinIO/S3 对象存储请使用其自身的版本/快照或 `mc mirror` 单独备份。

建议 cron：

```cron
17 3 * * * root UCHAT_CONFIG=/etc/uchat/config.toml UCHAT_BACKUP_DIR=/var/backups/uchat /opt/uchat/deploy/backup.sh >> /var/log/uchat-backup.log 2>&1
```

## 2. 恢复

先停止 `uchat-server`，再执行（必须显式 `--yes`）：

```bash
sudo systemctl stop uchat-server
sudo UCHAT_CONFIG=/etc/uchat/config.toml \
     ./deploy/restore.sh --yes /var/backups/uchat/db-YYYYMMDDTHHMMSSZ.dump \
       /var/backups/uchat/storage-YYYYMMDDTHHMMSSZ.tar.gz
sudo systemctl start uchat-server
curl -fsS http://127.0.0.1:25597/readyz
```

- 恢复数据库中已有的表时使用 `pg_restore --clean --if-exists`，会覆盖同名对象；
- 可用 `--db-only` 或 `--storage-only` 单独恢复；
- 恢复本地存储前会拒绝包含绝对路径或 `../` 的归档条目；
- 可设置 `UCHAT_RESTORE_DB=<新库名>` 恢复到新数据库，适合演练或切换前检查。

## 3. 恢复演练（本地 Docker 验证）

本项目已在本地 Docker PostgreSQL 实例完成演练：

1. 新库启动当前服务端完成 v1~v13 迁移并写入用户/消息与本地存储文件；
2. 执行 `deploy/backup.sh` 生成 dump、storage 压缩包和 SHA256SUMS；
3. 在第二套空 PostgreSQL 容器执行 `deploy/restore.sh --yes <dump> <storage.tar.gz>`；
4. 校验用户/消息数据与本地存储文件恢复成功，`sha256sum -c` 通过。

建议每季度至少做一次“空环境恢复 + `/readyz` + 关键读写”演练。
