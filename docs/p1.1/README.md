# 影见 · P1.0 与 P1.1 离线片库

**从空库记下第一场电影，到重启后翻到那张票，两端全程可以断网。** Android 用 Kotlin、Compose 和 Navigation 3，HarmonyOS NEXT 用 ArkTS、ArkUI 和 Stage。首页、票根、表单各按平台渲染，记录和同步格式继续由 Rust 维护。

[Android 构建说明](https://github.com/Cinema-Journal-App/cinema-journal-android) · [鸿蒙构建说明](https://github.com/Cinema-Journal-App/cinema-journal-arkui) · [共享接口](../bindings.md) · [原版对照方案](../p1/README.md) · [性能数据](performance.json)

## 从第一张票开始

1. 打开影见，点「新增记录」。只需填写片名。日期默认今天，可选「只记得是哪个月」。票价留空表示未知，填 0 表示免费。用「保存并记下一张」连续录入。同片同日可返回修改或仍要添加。
2. 右上角切换海报墙和横票，更多菜单切换外观。点左上角日历跳到年份。超过 12 行的片库滚动时会出现时间轴，拖动可定位到月份。推荐区按日选片，支持手动换一批。
3. 点海报进入场次，左右翻页，竖向查看票根。修改日期后仍留在原页。系统返回、左上角返回或在顶部下拉都会回到当前场次附近。
4. 长按卡片或在详情底部删除。确认后首页保留 6 秒撤销入口。撤销恢复原 ID，删除标记同步解除。存档失败保留表单。存档损坏或来自较新版本时，启动页提供重读入口并保留文件。

## 两个工程与一个共享核心

| 工程 | P1.0 接入 | P1.1 离线片库 |
| --- | --- | --- |
| `yingjian-core` | 45 个双端入口，复用现有 schema 3–5、49 个 Logo、双主题和 V2 图标 | `buildLibrary` 产生分年列表、全库与年内序号、文字海报、推荐、影院和历史建议。`prepareRecord` 规范化表单并匹配候选。`applyRecordChange` 统一增改、删除和撤销 |
| `yingjian-android` | API 24 起，目标 36。AAR + JNA，ViewModel / StateFlow，协程后台处理 | LazyColumn、HorizontalPager、Canvas 与原生日期选择器。独立 `uitest` 变体隔离样本 |
| `yingjian-harmony` | API 23 起。N-API 与类型包，V2 状态、NavPathStack、TaskPool | List / Repeat 虚拟滚动、Swiper、PathShape 与 Canvas。验证包用独立的 `.uitest` 沙箱 |

主应用以私有目录的 `snapshot.json` 为片库，布局和外观单独保存。两端先准备下一份快照和展示数据，原子写入成功后更新界面。滚动与绘制直接访问当前展示数据。主应用使用离线文字海报。网络、识票、地图服务在独立的设备验证包中运行。

## 交互与协议回归

| 范围 | 实测结果 |
| --- | --- |
| iOS 原版 | [`8f732e6` 的片库逻辑](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/Library.swift) 在 2026.12.22 导出 [36 张票与四批推荐](../../fixtures/library_ios.json)，与 Rust 逐项匹配 |
| 共享核心 | Rust Workspace 59 项通过，`cargo fmt --all -- --check` 和 `cargo clippy --workspace --all-targets -- -D warnings` 通过。两个 ABI 均有绑定产物。Kotlin/JVM 冒烟通过 |
| iOS / Web 互通 | Swift Testing 140 项、Vitest 167 项通过。加密快照、备份和两组影院校正在隔离目录交换，Rust 读回一致。复测见[互通说明](../interop.md) |
| Android | 7 项 Compose 设备测试通过。覆盖连续录入、0 元、同日重复、跨年定位、重建后保留草稿、编辑翻页、原 ID 撤销、校正保留、存档失败和重试。飞行模式下从空库新增、强停、重开后保留 `2026.12.?` |
| 鸿蒙 | 8 项 UiTest 通过。覆盖连续录入及重启、同日重复、年份与布局定位、编辑翻页、删除撤销、校正保留、存档失败和重试。TaskPool 内可加载并调用 N-API |
| 设备形态 | Android 411 dp 手机、360 dp 加 1.35 倍字号、834 dp 宽窗。鸿蒙 Mate 90 Pro、Mate X7、MatePad Pro 13 模拟器。折叠前后保留第二场及只记月份草稿，平板可并排显示海报和票根 |

[样例](../p1/sample.json) 在首页显示 36 场、11 家影院、8 座城市。2026 年 16 场，约 ¥914。《雾港来信》是第 2 / 36 页，累计第 35 场、当年第 15 场，票号 `73745453`。删除 `p01` 后为 35 场，撤销回到 36 场。损坏的 JSON 和 schema 6 在重试前后保持原文。运行设备测试会加载合成样例，主应用首次启动保持空库。

## 长列表

每档执行三次进程冷启动，保留系统缓存。Android API 36 ARM64 模拟器使用宿主 GPU，release 构建配本机调试签名，按 `ActivityTaskManager` 的 Fully drawn 记录。鸿蒙 7.0.0 API 26 ARM64 手机模拟器使用 release 测量包，从启动命令发出到 UiTest 首次找到合成海报，含界面树读取开销。下表的 PSS 依次为启动后、海报墙滚动后、横票滚动后。

| 平台与片库 | 冷启动三次，ms | 中位数，ms | PSS 三次采样，MiB |
| --- | --- | ---: | --- |
| Android 1,000 场 | 920 / 507 / 367 | 507 | 95.2 / 100.4 / 104.6 |
| Android 5,000 场 | 784 / 347 / 428 | 428 | 136.6 / 102.0 / 114.0 |
| 鸿蒙 1,000 场 | 1037 / 993 / 999 | 999 | 69.2 / 80.0 / 100.5 |
| 鸿蒙 5,000 场 | 898 / 910 / 974 | 910 | 121.5 / 88.4 / 111.9 |

每种布局快速上滑六次。Android 用 `dumpsys gfxinfo` 的帧耗时和 Janky frames。鸿蒙在每次滚动开始和停止之间采样窗口 `frameMetricsMeasured`，用相邻重绘帧的 VSYNC 间隔和布局耗时。两种测量反映的阶段不同。

| 平台与片库 | 海报墙 | 横票 |
| --- | --- | --- |
| Android 1,000 场 | P95 18 ms，卡顿 3 / 212 | P95 19 ms，卡顿 2 / 213 |
| Android 5,000 场 | P95 24 ms，卡顿 5 / 211 | P95 19 ms，卡顿 3 / 215 |
| 鸿蒙 1,000 场 | 间隔 P95 15.54 ms，布局 P95 1.27 ms | 间隔 P95 15.58 ms，布局 P95 3.46 ms |
| 鸿蒙 5,000 场 | 间隔 P95 15.54 ms，布局 P95 0.68 ms | 间隔 P95 15.54 ms，布局 P95 2.27 ms |

从核心目录执行 `python3 scripts/make-test-library.py 1000 > /tmp/yingjian-1000.json` 生成测试片库，参数也可用 `5000`。用专用测试设备的调试沙箱写入 `files/snapshot.json`，同包名同签名覆盖安装 release 版后测量。三次冷启动之间强停应用。Android 在两种布局前分别清零 gfxinfo，鸿蒙采样文件由 `scripts/test-project.py uitest --release` 对应的应用写出。

## 平台接入验证

[同一张合成样票](controls/ticket.png) 上带一维码与二维码。两个平台各使用发送包和接收包，经过系统分享面板传递图片。

- **Android**　飞行模式下 ML Kit 检出两个码框。在本地副本遮去码区后得到五行文本，Rust 解析为《星海归途》、2026.12.22、示例影城（测试广场店）、3 号厅、6 排 9 座、2D、¥68。片名保留待确认标记。MapLibre 的本地 GeoJSON 和联网演示底图都能查询到 4 个已渲染点。
- **鸿蒙**　冷启动 `onCreate` 和热启动 `onNewWant` 均可读取分享图片。Scan Kit 检出两个码框。其余服务的设备要求见下文。

### 坐标口径

校正记录按来源保留原值，地图显示时再按来源和目标图层决定是否转换。两端编辑场次后，[四条 Web 和三条 Swift 校正](../../fixtures/library_coordinates.json) 的名称、地址、经纬度、更新时间保持不变。旧 schema 中无来源标记的历史点保留原值，交给用户在地图上确认。

[观测数据](controls/cinemas.json) 使用 [Photon](https://photon.komoot.io/) 返回的 [OpenStreetMap 地点](https://www.openstreetmap.org/copyright) 和按 iOS 查询条件在 macOS 运行的 MapKit 结果。表中距离是两组返回点的球面距离。Android 通过公共接口仅转换中国大陆点一次。

| 城市与影院 | 原始点间距 | 大陆点转换后 |
| --- | ---: | ---: |
| 北京 · 中国电影资料馆艺术影院 | 575.1 m | 25.1 m |
| 香港 · 百老匯電影中心 | 591.2 m | 591.2 m |
| 台北 · 信義威秀影城 | 533.8 m | 533.8 m |
| 东京 · TOHO シネマズ新宿 | 本次 MapKit 无候选 | — |

## 后续安排

P1.2 保留原估计，Android 和鸿蒙各 6 人日，共享核心 1 人日。片库写入和鸿蒙 TaskPool 调用已可复用。优先完成导入预览、原子替换和安全存储，再将同步结果接入同一个串行写入路径。首轮真机复测安排在平台接入时，识票与地图的设备条件分别影响 P1.4 和 P1.5。

## 已知限制

- Android Lint 为 0 错误、11 条警告，涉及 SDK 和依赖版本、备份属性与启动图标边缘。

- 环境只有模拟器。Android APK 使用调试签名，鸿蒙 HAP 未签名，可装在模拟器。两端真机安装、持续滚动和峰值内存仍待实测。三次 PSS 只代表采样时刻。Android 1,000 场的帧耗时 P95 高于 16.7 ms。两种布局均未报告慢 UI 线程或慢位图上传，GPU 耗时 P95 均为 17 ms。下一轮以真机渲染跟踪定位开销。
- 鸿蒙自动化通过 ArkUI 文本控制器输入片名，软键盘输入待验证。模拟器调用 Core Vision Kit 返回 200 超时，Map Kit 返回 1002600003 认证失败。识别需[支持该能力的真机](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/core-vision-introduction)，服务需[开通 Map Kit 并配置应用](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-config-agc)。
- 地图已验证坐标保存、转换和点位渲染。香港与台北存在超过 500 米的候选差异，精确到同一影院入口的四端实机对照仍需补做。地图演示底图只用于设备验证。
