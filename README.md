# Tern · Windows 0.1.10 试用版

**直接打开 `release/0.1.10/Tern.exe`。** 这是本次实际验证的免安装版，不要再打开旧版本。关闭窗口默认收到托盘，左键托盘图标恢复，右键可退出。未配置代码签名，Windows 可能显示未知发布者；请核对文件来源，不要关闭系统保护。

仅面向 Windows 10/11 x64，需要 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。启动前优先查找已有数据库。首次启动如果无法创建用户目录，会尝试在程序旁创建 `TernData` 存放 WebView2 数据和数据库。**不要单独移动程序或删除这个目录。** 建议使用仅自己可写的文件夹，不要转发带个人数据的整个目录。便携模式下每次重新启动都需要核对并重新确认 CLI 路径，避免自动执行随目录复制来的配置。窗口位置由系统配置目录单独保存，若该目录不可写，窗口可能不记住上次位置。

## 怎么看到自己的用量

两张卡片初始都是「未连接」。Plus 与 AI Pro 是本项目预设的订阅标签，不是检测出的账户档位。点击卡片，核对命令行路径，再点「连接 → 确认并查询」。若没有检测到，先看官方说明，需要手动选择时只选本机可信的官方程序，应用只检查文件名与路径，不验证程序签名。无需把账号密钥、Cookie 或密码交给 Tern。

| 卡片 | 必需条件 | 数据含义 |
|---|---|---|
| ChatGPT | [官方 Codex CLI](https://developers.openai.com/codex/cli/) 原生 `codex.exe`，登录相同 ChatGPT 账号 | [App Server](https://developers.openai.com/codex/app-server/) 的 `account/rateLimits/read`。仅展示返回的用量组和重置机会，不能代表所有 ChatGPT 功能，也不对 DSH 消耗单独归因。 |
| Antigravity | [独立 CLI](https://antigravity.google/docs/install?tab=cli) 的 `agy.exe` ≥ 1.5.22，以 Google 账号登录 | [agy usage --json](https://antigravity.google/docs/cli/commands/usage) 返回的组，优先 Gemini。不猜测禁用窗口、付费余额或仅返回次数的限额。 |

装了桌面客户端不等于装了这两个命令行。程序不会自动安装它们。使用 npm 安装的 Codex 请选包里的原生程序而非 `.cmd` 启动脚本。登录、退出、账号切换都在官方工具中进行。切换账号前先在 Tern 中断开，避免混合本地历史。不能确认插件禁用状态或官方接口不兼容时，Codex 查询会停止并提示。

确认连接后，启动会查询；默认每 10 分钟刷新，在设置中可关闭。手动刷新有约 30 秒间隔。任一已知窗口重置、超过 15 分钟未更新或查询失败，旧值只作上次记录，不参与可用性判断。断开会清除该来源的连接和记录，不会退出官方账户。SQLite 记录来源路径和首页用量组每日最后一次周用量，最多 7 天，不记录完整响应、密钥或提示词。偏好、已读及收藏存入本地 WebView；主题默认跟随系统。托盘退出后不再刷新。

## 当前边界

- 情报为 2026 年 12 月内置选读，非实时新闻；工具与模型目录同样内置。底部推荐使用本地规则和已确认的首页额度，不向大模型发送任务。没有后台新闻抓取、推送或云同步。
- 0.1.10：增加额度刷新消息提醒。Tern 每 15 分钟检查一次公开官方和社区情报，只对新的额度、重置、用量相关消息发 Windows 通知，不查询账号额度。设置里可以关闭提醒，关闭窗口后仍在托盘运行，完全退出后停止检查。官方 RSS 与 Antigravity changelog 可以自动轮询，B 站评论区目前保留为已收录社区线索，不能保证自动抓取每条新评论。15 项 Rust 测试、4 项前端测试通过。
- 未测试安装卸载、托盘恢复或真实账号联调。若有错误，只需提供脱敏后的提示文字，不要发送凭据或完整命令行输出。

## 开发与重建

Windows x64、Node 22.18+、Rust MSVC stable、Visual Studio C++ 构建工具与 Windows SDK。构建会下载公开依赖及 NSIS 工具，依赖锁定文件已提交。首次构建先生成前端资源。

```powershell
npm ci
npm test
npm run build
cargo test --locked --release --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --ci --bundles nsis
```

默认输出为 `src-tauri/target/release/`，指定 `CARGO_TARGET_DIR` 时改用该目录。与 Git 版本分开存放二进制和构建缓存。本机初次构建的临时 Rust 工具及目标目录位于工作区 `_scratch/tern-build` 下，没修改系统 PATH。
