# Tern · Windows 0.1.12 试用版

Tern 是一个放在 Windows 托盘里的个人信息中心。目标是让你少翻几个入口，尽早知道哪些事值得看、哪些事需要行动。

**当前可用：0.1.12 · AI 情报。** 查看官方动态与社区线索、阅读通俗解读、打开原文。应用运行时约每 15 分钟检查公开来源，可关闭额度相关消息提醒。这里提醒的是公开消息，不查询个人账号额度。

**下一轮：0.2.0 · 规划中。** 试着在「今日」同时读到 AI 动态和深圳技术大学公文通日报。校园频道和应用内反馈尚未发布。

## 项目导航

- [产品约定与迭代流程](docs/产品约定.md) · 做什么、怎么设计、谁来确认解决
- [需求池](docs/需求池.md) · 从反馈查到处理决定和版本
- [0.2.0 体验计划与复盘](docs/版本/0.2.0.md) · 这一版怎样算好用
- [AI 情报采集与可信度方案](docs/情报采集与可信度方案.md) · 频道专项设计

## 运行

Windows 10/11 x64，需要 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。已有本地构建时，打开 `release/0.1.12/Tern.exe`。源码仓库不含安装包。关闭窗口默认收到托盘，左键托盘图标恢复，右键可退出；完全退出后停止检查。

试用版未配置代码签名，请核对文件来源，不要关闭系统保护。不要转发含个人数据的运行目录。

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
