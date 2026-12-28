# Tern

在电脑和手机上看 AI 动态、校园日报，接收新投稿与额度线索。两个客户端独立运行，手机端无需电脑在线。

## 下载预发布版

| 平台 | 版本与下载 | 环境 |
| --- | --- | --- |
| Windows | [0.2.8 · 安装程序](https://github.com/Sword-yidefuren/Tern/releases/tag/windows-v0.2.8) | Windows 10/11 x64 和 WebView2 |
| Android | [0.2.1 · APK](https://github.com/Sword-yidefuren/Tern/releases/tag/android-v0.2.1) | Android 8.0 或更高版本 |

请在对应发布页的 Assets 中下载安装文件。两个版本均附 SHA-256 校验文件。Windows 安装程序暂未进行代码签名，请保留系统安全保护。Android APK 已使用项目专用证书签名。真机通知与第三方客户端跳转仍在试用验证中。

## 先看哪些消息

两端订阅黑鸦Heya 的 AI 日报、渐近自由JJZY 的 AI 日报和突发快讯。每个合集保留最近 20 条，显示原标题、来源、发布时间与时长。首次同步静默，之后只提醒新发现且发布不超过 6 小时的投稿。普通投稿和额度线索可以分别开关。

同一额度事件可能有多个投稿，列表保留各自的视频，提醒按产品和推定日期去重。标题可能误判或漏判，请结合官方公告与个人用量页核实。应用不会代替你查询账号剩余额度。

## Windows

- 托盘运行时继续更新。突发快讯每 5 分钟检查一次，两份 AI 日报各 10 分钟。点击视频用 Chrome 打开，支持按需读取公开章节。
- 保留官方动态、收藏和本地编程练习。可选的智能晨报需要自行配置 DeepSeek API 密钥，可能产生费用，自动生成默认关闭。
- 校园公文通适用于已有深圳技术大学本地日报的用户。选择存放 `gongwentong_daily_YYYY-MM-DD.json` 的目录即可阅读。采集程序和真实日报未随包提供。格式见[日报约定](docs/版本/0.2.4.md)。

## Android

「今日」聚合当天投稿、校园新增、官方消息和编程练习。「AI 情报」支持浏览官方更新、按章节打开视频。「公文通」可手动检查学校列表，或从手机导入本地日报。只在学校允许时开启低频自动检查。「我的」保存本机收藏和学习进度。

安装后允许 Tern 发送通知。右上角铃铛可检查三个合集的同步状态，点击「测试通知」后点消息可试跳 B 站。支持按额度线索或未读状态查看，长按投稿复制链接。后台任务申请约 15 分钟一次，受网络和系统省电影响，可能延后。详见[手机端说明](android/README.md)。

## 数据与隐私

两端分别保存订阅缓存、阅读记录和偏好，不做跨端同步。两端使用公开 B 站接口，不读取 B 站登录凭据，不下载视频做 OCR 或音频分析。Windows 读取本地目录，Android 提供手动导入和在线查看，校园自动检查默认关闭。登录状态由手机内置浏览器管理。主动打开原文时由浏览器访问外部站点。

Windows 的可选智能晨报使用系统凭据管理器保存密钥，生成时会向 DeepSeek 发送关注词、公开 AI 资讯与相关事件摘要，不发送校园文件。请勿在关注词或问题反馈中填写敏感信息。提交问题时请遮挡个人路径、账号、密钥和通知正文。

## 从源码构建

Windows 需要 Node.js 22.18+、Rust MSVC stable、Visual Studio C++ 构建工具和 Windows SDK。

```powershell
npm ci
npm test
npm run build
cargo test --locked --release --features tauri/custom-protocol --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --ci --bundles nsis
```

默认安装包位于 `src-tauri/target/release/bundle/nsis/`。Android 使用 JDK 17 和 Android SDK 36，见[构建步骤](android/README.md)。发布证书私钥、调试凭据和本地报告不在仓库中。

[Windows 更新记录](docs/版本/0.2.8.md) · [情报来源说明](docs/情报采集与可信度方案.md) · [需求记录](docs/需求池.md)
