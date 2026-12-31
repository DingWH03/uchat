# ADR-0007: Windows 代码签名与桌面端更新校验

- 状态：Accepted（流水线可选签名步骤，证书未配置时自动跳过）
- 日期：2026-12-31
- 相关文档/代码：`.github/workflows/release.yml`、`packaging/windows/build-windows.ps1`、`docs/release-process.md`

## 背景

v1.0.4 Windows 产物（安装器/便携版）未做 Authenticode 签名，用户首次运行会遇到 SmartScreen 警告，也无法通过签名验证发布者。桌面自动更新需要可信的版本清单与签名校验，避免下载被替换。

## 决策

- 流水线在 Windows 打包前执行可选签名步骤：仅当仓库 secrets 配置 `WINDOWS_SIGN_PFX_BASE64`（PFX 证书 base64）、`WINDOWS_SIGN_PFX_PASSWORD` 时导入证书并用 `signtool` 对 `uchat_app.exe` 与 `uchat_app_native.dll` 签名（时间戳使用 `WINDOWS_SIGN_TIMESTAMP_URL` 或默认 DigiCert 时间戳）；未配置时输出 warning 并继续构建未签名产物。
- 安装器与便携 SFX 基于已签名二进制打包，签名结果随产物分发；发布仍生成 `SHA256SUMS` 与 GPG 签名用于完整性校验。
- 桌面更新首版不做静默自动下载执行：客户端展示更新提示与发布页链接，由用户手动下载安装；后续若启用自动更新，必须校验更新清单签名（Ed25519，与发布 GPG 密钥分离）与安装包哈希。
- 真实证书、密码保存在 GitHub Actions secrets / 私有 keys 仓库，不进入仓库。

## 后果

- 配置证书后 Windows 安装体验改善、可追踪发布者；未配置证书不阻塞发布。
- 签名证书需按年续期与保管；缺失证书时产物仍可用但显示未知发布者。
- 手动更新路径简单可控，代价是用户体验不如自动更新顺滑。

## 备选方案

| 方案 | 放弃原因 |
|------|----------|
| 自签名证书 | 用户机器仍不信任，无法解决 SmartScreen |
| 立即实现静默自动更新 | 需要独立更新服务与签名清单，当前阶段投入产出比低 |

## 验证

- 自动测试/检查：流水线在配置 secrets 时签名并可在 Windows 用 `Get-AuthenticodeSignature` 校验 `Valid`；未配置时流水线成功。
- 手工/跨平台待验证项：配置真实 EV/OV 证书后首次发布验证、SmartScreen 信誉积累。
