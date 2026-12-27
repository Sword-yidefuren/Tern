# Tern · Android 0.1.0 试用版

这版优先解决出门时查看 AI 投稿和收到额度提醒的问题，支持 Android 8.0 及以上。应用独立联网，不依赖 Windows 常开。它不读取 B 站账号、浏览记录、手机文件或电脑端的 TernData。

## 第一次使用

1. 从 [GitHub Releases](https://github.com/Sword-yidefuren/Tern/releases/tag/android-v0.1.0) 下载并安装 APK，打开 Tern，允许通知。
2. 点右上角铃铛，检查渐近自由JJZY 的突发快讯、AI 日报和黑鸦Heya 的 AI 日报是否显示同步时间。
3. 点「测试通知」，再点收到的消息。应打开最近一条视频。也可以直接点整张投稿卡片，长按复制链接。
4. 若普通更新太多，关闭「普通新投稿提醒」即可单独保留额度提醒。

点击视频会依次尝试指定客户端的原生视频地址和 HTTPS 原链接。没有可用的 B 站客户端时，交给系统处理网页。三个合集按北京时间显示，各保留最近 20 条。首次同步不补发旧消息。按 BV 号去重，同产品、同推定目标日的额度线索只提醒一次，投稿仍分别展示。仅对新发现且发布不超过 6 小时的视频发送通知。

自动查看时，前台每 5 分钟检查一次，后台用 JobScheduler 请求每 15 分钟在有网络时执行。系统可能推迟任务。两项提醒都关闭时取消后台任务。两个设备独立记已读、独立提醒。未移植 Windows 的校园文件、官方订阅、付费晨报或视频章节。标题只是线索，到账以个人用量和官方说明为准。

## 本地构建

使用 JDK 17、Android SDK 36 和 Build Tools 36.0.0，从 android 目录运行。Gradle 包装器版本 9.3.1。Windows 上若项目路径含中文，测试产物可使用下面的纯英文路径。省略 TERN_TEST_PUBLIC_FEEDS 可只做离线测试。

```powershell
$env:ANDROID_HOME = "$env:USERPROFILE\AppData\Local\Android\Sdk"
.\gradlew.bat :app:assembleDebug
$env:TERN_TEST_PUBLIC_FEEDS = "1"
.\gradlew.bat "-PternBuildDir=$env:TEMP\TernAndroidTests\build" :app:testDebugUnitTest
```

## 签名与升级

公开预发布包使用项目专用的 Android 发布证书，应用 ID 为 `com.tern.app`。签名证书 SHA-256 指纹为 `9354F02E819C6643CE8165C5B3338AA09E8C3EEAFF3343BF2F8A15F9AF88A480`。在本地构建调试包使用的是 `com.tern.app.debug`，不会覆盖预发布版。

早期个人试用包 `com.tern.mobile` 可以与预发布包并存，已读与提醒设置各自独立。如果两个版本同时启用，可能收到重复通知。

运行 `gradlew.bat :app:assembleRelease` 生成未签名 APK。自行分发需要使用自己的证书签名，后续升级请妥善保留同一签名密钥。
