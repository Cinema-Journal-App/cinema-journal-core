<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Cinema-Journal-App/cinema-journal-core/main/assets/icon/AppIcon-Dark.png">
    <img src="assets/icon/AppIcon.png" width="76" alt="影见">
  </picture>
</p>
<h1 align="center">影见 · Cinema Journal Core</h1>
<p align="center"><em>Shared Rust library for Android and HarmonyOS NEXT.</em></p>
<p align="center">
  <a href="https://github.com/Cinema-Journal-App">影见</a> ·
  <a href="docs/bindings.md">接口契约</a> ·
  <a href="docs/interop.md">跨端互通</a> ·
  <a href="https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/main/docs/sync-protocol.md">同步协议</a>
</p>

一份在 Android 导出的片库，可以在鸿蒙恢复，再通过 WebDAV 与 iOS 或网页同步。这里维护观影记录、同步与备份的共同规则，并用四端生成的样本验证读写结果。

| 使用方 | 接入方式 | 负责的工作 |
| --- | --- | --- |
| [Android](https://github.com/Cinema-Journal-App/cinema-journal-android) | [UniFFI](crates/yingjian-uniffi) → Kotlin / AAR | Compose 界面、OkHttp、Keystore、ML Kit |
| [HarmonyOS NEXT](https://github.com/Cinema-Journal-App/cinema-journal-arkui) | [N-API](crates/yingjian-ohos) → ArkTS / 动态库 | ArkUI 界面、系统网络、Asset Store Kit、Core Vision Kit |
| [iOS](https://github.com/Cinema-Journal-App/cinema-journal-swiftui) · [Web](https://github.com/Cinema-Journal-App/cinema-journal-web) | Swift 和 TypeScript 独立实现 | 互相生成并读取加密快照、完整备份与导出文件 |

## 从源码运行

使用支持 Rust 2024 的 stable 工具链。仓库包含 [Cargo.lock](Cargo.lock) 和 [固定样本](fixtures)，运行 Rust 测试只需要本仓库。

```sh
git clone https://github.com/Cinema-Journal-App/cinema-journal-core.git yingjian-core
cd yingjian-core
cargo test --workspace --locked
cargo clippy --workspace --locked -- -D warnings
cargo fmt --all -- --check
```

Android 和鸿蒙的构建脚本都从同级目录 `yingjian-core` 读取绑定和共享资源。上面的命令已指定本地目录名。

## 找到对应代码

| 入口 | 内容 |
| --- | --- |
| [业务核心](crates/yingjian-core/src) | 观影记录、制式与院线规则、统计、地图、票根解析、影片服务和同步 |
| [共享接口](crates/exports.rs) | Kotlin 和 ArkTS 共用的函数签名 |
| [互通样本](fixtures/device_exchange) | 设备导出的合成片库、加密快照和完整备份 |
| [设计资产](assets) | 双主题色板、图标、院线与制式标志、离线地图 |
| [原生示例](demos) | JVM、Android 和 HarmonyOS 调用示例 |

## 四端互通

当前最高支持 schema 6。含自定义栏的记录使用有序的 `customFields` 数组，可在 Android 和鸿蒙的录入页直接填写。无自定义栏的快照仍使用 schema 3–5。同步默认不包含影片服务密钥。完整备份是明文文件，可能包含 TMDB 和 OMDb 密钥。测试请使用合成片库。

在 `yingjian-core` 中运行下列命令。脚本从两侧的 Git 历史读取[固定基准版本](docs/interop.md)，需要 macOS、Swift、Node.js 和 npm。已有相邻仓库时可以直接运行最后一行。

```sh
git clone https://github.com/Cinema-Journal-App/cinema-journal-swiftui.git ../cinema-journal-swiftui
git clone https://github.com/Cinema-Journal-App/cinema-journal-web.git ../movie-tracker
scripts/test-interop.sh
```

WebDAV 更新使用强 ETag。坚果云返回的单个无引号版本号可直接用于 `If-Match`。并发修改导致 412 时，重新下载、合并并重试。

## Android 绑定

准备 JDK 21、Android SDK Platform 36、Build Tools 36 和 NDK。默认 SDK 路径为 `$HOME/Library/Android/sdk`，可设置 `ANDROID_HOME` 和 `ANDROID_NDK_HOME`。脚本优先使用 NDK `28.2.13676358`，编译目标为 API 24 及以上。

```sh
scripts/build-android.sh
```

脚本使用 cargo-ndk 和 UniFFI 构建两种 ABI，生成 AAR 和测试 APK，并在 JVM 上运行 [Kotlin 示例](demos/android/src/main/kotlin/Smoke.kt)。

| `dist/android/` 下的文件 | 用途 |
| --- | --- |
| `yingjian-core.aar` | 包含 Kotlin 绑定与两种 ABI 的 Rust 库 |
| `kotlin/app/yingjian/core/yingjian_uniffi.kt` | 可直接放入宿主 Kotlin 源集的绑定 |
| `jniLibs/{arm64-v8a,x86_64}/libyingjian_uniffi.so` | 与 Kotlin 源文件配套使用 |
| `yingjian-smoke.apk` | 无界面的设备测试 APK |

接入时可引入 `demos/android/bindings` 模块。直接使用本地 AAR 的宿主需声明 `implementation("net.java.dev.jna:jna:5.17.0@aar")`，并按 [OkHttp 示例](demos/android/common/OkHttpTransport.kt) 提供传输实现。

设备测试需要显式选择模拟器或测试设备。设置 `ANDROID_AVD` 使用本机已配置的虚拟设备，脚本负责启动和关闭它。已有设备使用 `ANDROID_SERIAL`。若模拟器与编译 SDK 分开安装，可用 `ANDROID_EMULATOR_SDK` 指定含 emulator、system-images、platform-tools 的 SDK 路径，并用 `ANDROID_AVD_HOME` 指定虚拟设备目录。

```sh
ANDROID_AVD=YingjianApi36 scripts/build-android.sh --device
# 或使用已启动的模拟器
ANDROID_SERIAL=emulator-5554 scripts/build-android.sh --device
```

## HarmonyOS NEXT 绑定

准备 DevEco Studio、OpenHarmony Native SDK、`devecocli`、Python 3 和可用的手机模拟器。Studio 默认路径为 `/Applications/DevEco-Studio.app`。自定义安装位置可设置 `DEVECO_CLI_STUDIO_PATH`，`OHOS_NDK_HOME` 应指向含 `native/` 和 `toolchains/` 的 `openharmony/` 目录。

```sh
scripts/build-harmony.sh
```

脚本通过 `ohrs build` 构建 N-API 模块和声明文件，在 `target/harmony-smoke/` 创建 API 23 示例工程，打包、安装、运行并核对本次应用进程的测试结果。默认优先使用运行中的手机模拟器。可用 `OHOS_EMULATOR` 指定名称，或用 `OHOS_DEVICE` 指定已连接的模拟器 HDC 地址。脚本只停止自身启动的模拟器。

```sh
OHOS_EMULATOR="Mate 90 Pro" scripts/build-harmony.sh
# 只构建原生库、声明与测试包
scripts/build-harmony.sh --build-only
```

将 `dist/harmony/libs/{arm64-v8a,x86_64}/libyingjian_ohos.so` 放在宿主模块的对应 `libs/` 子目录。将声明文件 `dist/harmony/index.d.ts` 和 `dist/harmony/oh-package.json5` 放在 `src/main/cpp/types/libyingjian_ohos/`，按 [模块依赖](demos/harmony/entry-package.json5) 和 [ArkTS 示例](demos/harmony/Smoke.ets) 引用。

## 资产与基准

[设计变量](assets/tokens.json) 的色板、字体设计、字距与分隔线透明度来自 `Theme.swift`。字号与圆角同时取自 `Badges.swift`、`Ticket.swift` 和 `TicketCard.swift`。应用应按 Rust 返回的资源名匹配同名 PNG 或 SVG。万达和杜比按观影日期切换标志。

默认三个仓库位于同一父目录。重新提取资产或做双向互通测试时，脚本从指定提交创建临时副本，原工作树保持不变。

```sh
scripts/export-assets.sh ../cinema-journal-swiftui
scripts/test-interop.sh
```

## 适用范围

- 设备验证使用 ARM64 模拟器。x86_64 提供交叉编译的动态库。`dist/harmony/yingjian-smoke.hap` 为模拟器用未签名包。
- 系统安全存储、拍照、底层 OCR、条码遮盖和地图展示由宿主负责。设备测试的 WebDAV 服务仅监听本机回环地址。TMDB、OMDb、地点检索及云端识票通过测试响应验证协议。Android 街道图与地点查询还使用 [P1.5 四城样本](docs/p1.5/README.md)做设备验证。
- iOS 的院线规则含 39 个关键词，对应 38 个品牌。资源目录中有 30 个品牌的 31 张院线标志，万达提供新旧两版。奥斯卡、华夏、苏宁、文投、海岸、银兴、嘉华、飞扬保留品牌名，`chainLogo` 返回 `null`，宿主可显示文字。
- 大陆坐标判定使用 [Natural Earth 1:10m 国界数据](https://www.naturalearthdata.com/downloads/10m-cultural-vectors/10m-admin-0-countries/) v5.1.1。海岸线经过简化，在临海地段向海侧容纳一次坐标偏移，陆界扣除邻接区域。边界附近的结果适用于影院定位。港澳台与海外坐标保持原值。

## 设计与验证记录

- [双端架构](docs/p1/engineering.md) · [页面对照](docs/p1/screens.md) · [示例片库](docs/p1/sample.json)
- [离线片库](docs/p1.1/README.md) · [数据互通](docs/p1.2/README.md) · [查找与资料](docs/p1.3/README.md) · [票根识别](docs/p1.4/README.md)
- [影院地图](docs/p1.5/README.md) · [统计与放映](docs/p1.6/README.md) · [双端验收](docs/p1.7/README.md)
- [界面与交互](docs/p2.0/README.md) · [转场设计](docs/p2.1/README.md) · [鸿蒙精修计划](docs/p2.2/README.md)

## 素材与许可

影见名称和应用图标归项目权利人所有。院线、制式和服务商的商标与图形标志归各自权利人所有，用于识别观影记录中的品牌和服务。离线地图使用 [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) 数据。第三方依赖遵循各自的许可。

本仓库未附通用代码许可证。详见[影见项目的素材说明](https://github.com/Cinema-Journal-App/.github/blob/main/ASSETS.md)。
