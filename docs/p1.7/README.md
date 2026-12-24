# 影见 · P1.7 双端内测

**0.1.7（7）** 提供 Android 内测 APK 和 HarmonyOS NEXT 模拟器 HAP。两端可以从旧备份恢复片库、离线编辑、通过 WebDAV 合并，再从系统分享面板发送票根。首页点年份选择月份，点右侧播放键开始年度放映。

[Android 构建与安装](https://github.com/Cinema-Journal-App/cinema-journal-android) · [鸿蒙构建与安装](https://github.com/Cinema-Journal-App/cinema-journal-arkui) · [鸿蒙真机复测](harmony-device.md) · [验收样例](../p1/acceptance.md) · [协议与互通](../interop.md)

## 安装范围

| 项目 | Android | HarmonyOS NEXT |
| --- | --- | --- |
| 应用 | `app.yingjian.android` | `app.yingjian.harmony` |
| 系统 | Android 7.0 起，最低 API 24，目标 API 36 | HarmonyOS 6.1.0 起，最低与目标 API 23 |
| 架构 | arm64-v8a、x86_64 | arm64-v8a、x86_64 |
| 内测文件 | `yingjian-android-internal.apk`，Release，R8 与资源压缩，本机调试证书签名 | `yingjian-harmony-release-unsigned.hap`，Release，模拟器可直接安装 |
| 运行环境 | PKJ110，Android 17（API 37）ARM64。Android 16（API 36）ARM64 手机及折叠屏模拟器，16 KiB 内存页 | HarmonyOS 7.0.0（API 26）ARM64 手机和折叠屏模拟器 |

Android 可覆盖安装同包名、同证书的旧版。模拟器上从 0.1.6 升级后，36 场样例完整保留。换证书时先在原版导出完整备份，保留原安装直至恢复验证完成。鸿蒙真机需按目标设备与包名另行签名。

## 跨设备合并

用[旧版完整备份](../../fixtures/backup_transfer_cases.json)中的 iOS 和 Web 数据，在两个独立片库中分别导入。两个样本都含测试用的影片服务 Key。同步使用本机独立 WebDAV 目录，自动同步和 Key 同步均关闭。

| 操作 | 设备结果 |
| --- | --- |
| Android 从 iOS 备份恢复 | 2 场，《花样年华》票价改为 HK$65。保留仅记月份的 `2025.02.?` |
| 鸿蒙从 Web 备份恢复 | 1 场，《流浪地球 2 🎬》改为只记月份。保存为 `2026.01.?`，票价 ¥59 |
| 服务不可达 | 两端保留本机更改并提示待同步。重启后仍可用已保存的配置重试 |
| Android 首次创建 | `MKCOL 201 → GET 404 → PUT 412 → GET 404 → PUT 201`。两次创建都带 `If-None-Match: *` |
| 鸿蒙读取并合并 | `MKCOL 405 → GET 200 → PUT 204`。写入带原始强 ETag 的 `If-Match` |
| Android 再次同步 | `MKCOL 405 → GET 200`，合并结果与服务端相同，省去重复上传 |
| 强退、重开、分享、导出 | 两端各 3 场、3 条海报匹配记录（含 2 条空匹配）、2 条影院校正、1 条删除标记。系统分享面板各接收一张竖票 |

[Android 创建密文](../../fixtures/device_exchange/android.create.enc)与[鸿蒙合并密文](../../fixtures/device_exchange/harmony.merge.enc)使用合成样本口令 `journal-test`。两端导出的 [Android 备份](../../fixtures/device_exchange/android.release.json)和[鸿蒙备份](../../fixtures/device_exchange/harmony.release.json)均为 `yingjian-backup` v1、schema 4。Rust、Swift 和 Web 解密并回读，记录、时间戳、墓碑、海报与影院校正一致。导出保留各端的主题与识票偏好，影片服务 Key 只在 `settings` 中。备份文件含明文设置，请妥善存放。

## 窗口与无障碍

| 操作 | 观察结果 |
| --- | --- |
| 调整窗口宽度 | 两端标准字号，360 宽排 2 列海报，402 与 600 宽排 3 列，834 宽排 4 列海报或 2 列票根。Android 用 dp，鸿蒙用 vp |
| 折叠及展开 | 从《雾港来信》进入编辑，勾选只记月份。内外屏切换时保留草稿，保存后回到同一场次 |
| 分屏与横屏 | Android 旋转后由左右分屏转成上下分屏。鸿蒙在系统全景多窗内拖动分隔条。横屏宽窗可以并排看海报与票根 |
| 大字号 | Android 1.45 倍、鸿蒙系统「特大」。在 296 dp 和 293 vp 的窄窗中，5,000 场样本显示整段日期和八位票号，放映、分享、编辑均有独立入口 |
| 月份与票价 | 选择 2026 年 7 月进入第 9 场《晚风吹过》。无障碍标签为「2026年7月，日期未记录」和「票价，未记录」。第 11 场《无声列车》为「票价，0元」 |
| 焦点 | Android 通过系统无障碍服务接口聚焦《雾港来信》，点击进入详情，再聚焦日期。鸿蒙从 ArkUI 窗口树读取详情标签。读屏状态下首页停止自动轮播，年份菜单提供按月定位 |


## 真机表现

PKJ110 的 1,000 场片库达到[首轮目标](../p1/acceptance.md)。冷启动到可操作的中位数为 **232 ms**，搜索「北京 万达」为 **138 ms**。在 16.67 ms 内完成的帧占海报墙的 **98.07%**、票根列表的 **100%**。用 5,000 场重复相同操作，搜索中位数为 164 ms。

使用独立的 `app.yingjian.android.benchmark`，与 0.1.7 Release 采用相同的 R8 与资源压缩设置。包内只有[合成片库](../../scripts/make-test-library.py)和[样票](../../fixtures/tickets/camera.jpg)，无网络、相机权限。两档均通过系统密钥库存取测试配置，测量结束已卸载。手机中原有影见未改动。窄窗排版调整后在两端模拟器复测。

### 启动、搜索与分享

耗时单位为 ms，内存为应用进程的 PSS，单位 MiB。每档冷启动 3 次、搜索 5 次，取中位数。切换一次海报墙到票根，生成一张 2026 年度长图。

| 环境 | 场次 | 冷启动 | 搜索 | 命中 | 切换布局 | 生成年报 | 搜索峰值 | 年报峰值 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| PKJ110 | 1,000 | 232 | 138 | 251 | 119 | 223 | 160.4 | 181.9 |
| PKJ110 | 5,000 | 306 | 164 | 1,251 | 92 | 262 | 192.2 | 217.7 |
| 鸿蒙模拟器 | 1,000 | 290 | 92 | 251 | 26 | 328 | 144.8 | 398.6 |
| 鸿蒙模拟器 | 5,000 | 389 | 102 | 1,251 | 58 | 213 | 200.0 | 421.4 |
| Android 模拟器 | 1,000 | 175 | 109 | 251 | 64 | 144 | 111.2 | 120.3 |
| Android 模拟器 | 5,000 | 194 | 120 | 1,251 | 64 | 166 | 122.8 | 129.6 |

- 冷启动每次先停止进程。Android 读取 `ApplicationStartInfo` 的启动与 `FULLY_DRAWN` 时间，鸿蒙从设备发起 `aa start` 到片库就绪后首个窗口帧回调。测量前已写入样本。
- 搜索交替使用日期升序、降序，计入 80 ms 输入等待，到结果列表发布为止。年报在 Android 计到 PNG 关闭写入，成图 1200 × 3127 像素。鸿蒙计到 PNG 写入完成并更新预览路径。每 100 ms 采样进程内存，阶段结束时补采一次。
- 另用两个 0.1.7 Release 应用从系统文件选择器合并导入 5,000 场。两端重启后都保留 5,003 场。点合并后各读取 8 次内存，Android 模拟器最高 130.2 MiB，鸿蒙模拟器最高 184.5 MiB。

### 两种布局各滚动六次

每格依次列出 16.67 ms 内的样本数 / 总数、占比和 P95 耗时。Android 统计 `FrameMetrics.TOTAL_DURATION`，合并六次滚动的帧。鸿蒙统计 `frameMetricsMeasured` 的相邻重绘时间戳间隔，按六段合计占比，P95 列六段中最高值。两种指标各自与本平台基准对照。

| 环境 | 场次 | 海报墙 | 票根列表 | 进程峰值（海报 / 票根，MiB） |
| --- | ---: | --- | --- | ---: |
| PKJ110 | 1,000 | 203 / 207 · 98.07% · 13.48 ms | 171 / 171 · 100% · 13.21 ms | 125.2 / 139.3 |
| PKJ110 | 5,000 | 204 / 206 · 99.03% · 12.58 ms | 171 / 172 · 99.42% · 12.43 ms | 151.6 / 147.0 |
| 鸿蒙模拟器 | 1,000 | 495 / 499 · 99.20% · 15.96 ms | 512 / 515 · 99.42% · 15.96 ms | 112.4 / 124.8 |
| 鸿蒙模拟器 | 5,000 | 475 / 479 · 99.16% · 15.96 ms | 494 / 496 · 99.60% · 15.96 ms | 149.0 / 140.6 |
| Android 模拟器 | 1,000 | 0 / 163 · 0% · 18.12 ms | 0 / 166 · 0% · 18.15 ms | 79.0 / 93.0 |
| Android 模拟器 | 5,000 | 0 / 169 · 0% · 17.66 ms | 0 / 166 · 0% · 18.58 ms | 119.3 / 98.8 |

Android 模拟器的 GPU 耗时 P95 为 15.75–16.04 ms，布局 P95 为 0.02–0.03 ms，单帧总耗时超出 60 Hz 的一个周期。PKJ110 的 GPU 耗时 P95 为 2.38–2.60 ms，布局 P95 为 0.04–0.05 ms。片库不带远端海报，滚动使用本地文字封面。


## 复现

内测包的 `source/` 保留三个工程并列，`yingjian-core/dist` 含 AAR、ArkTS 声明和两个架构的鸿蒙动态库。从解压目录重新构建的 APK 和 HAP 均为 0.1.7（7），包含 arm64-v8a 与 x86_64，Android 签名和 16 KiB 对齐检查通过。命令从三个工程的父目录执行，设备参数换成各自的测试设备。

```sh
(cd yingjian-android && scripts/build-internal.sh)
(cd yingjian-harmony && scripts/build.sh --build-mode release)

export ANDROID_SERIAL='Android 测试设备序列号'
export OHOS_DEVICE='鸿蒙模拟器序列号'
(cd yingjian-android && python3 scripts/measure.py "$ANDROID_SERIAL")
(cd yingjian-harmony && python3 scripts/measure.py)
```

测量时保持应用在前台。Android 12 起可测帧耗时，Android 15 起可读取完整启动时间。鸿蒙真机的独立测量工程需另行签名。测量脚本只操作各自的 `.benchmark` 包，结果写入对应仓库的 `build/measure.json`。

### 重放本机网盘

在两个空白的模拟器片库中导入内测包 `samples/ios-v1.json` 与 `samples/web-v1.json`。转发到同一台电脑，关闭自动同步和 Key 同步，填入 `http://127.0.0.1:19782/dav`、用户 `u`、密码 `p` 和测试口令 `journal-test`。此处使用的回环地址和合成凭据仅用于本机测试。

```sh
adb -s "$ANDROID_SERIAL" reverse tcp:19782 tcp:19782
hdc -t "$OHOS_DEVICE" rport tcp:19782 tcp:19782
```

按[跨设备合并](#跨设备合并)编辑和保存，在服务启动前点一次同步，然后重开应用。在核心工程用空目录启动网盘。

```sh
cd yingjian-core
python3 scripts/device_dav.py "$(mktemp -d)" --port 19782 --conflicts 1
```

先在 Android 点同步，再从鸿蒙同步，最后回到 Android 拉取。在网盘终端输入 `events` 查看请求序列，输入 `quit` 停止服务。移除本次端口转发。

```sh
adb -s "$ANDROID_SERIAL" reverse --remove tcp:19782
hdc -t "$OHOS_DEVICE" fport rm tcp:19782 tcp:19782
```


## 回归结果

| 工程 | 结果 | 验证范围 |
| --- | --- | --- |
| Rust | 74 项通过，格式检查、Clippy 通过 | 字段、业务规则、读模型、加密与合并、备份、旧版本与异常分支 |
| Swift | 140 项通过 | `6d2dc9a` 源码及互通用例，含两端实测的密文和导出备份 |
| Web | 170 项通过 | `de86547` 源码及互通用例，14 个测试文件 |
| Android | 55 项通过 | 片库 9、数据 6、同步 7、查找 8、识票 11、影院 6、回顾 8 |
| 鸿蒙 | 47 项通过 | 片库 10、数据与同步 7、查找 7、识票 9、影院 7、回顾 7 |

在 `yingjian-core` 执行 `cargo test --locked --workspace`、`cargo clippy --locked --workspace -- -D warnings` 和 `scripts/test-interop.sh`。互通脚本通过 `IOS_REPO` 与 `WEB_REPO` 定位包含上述提交的本地 Git 仓库。设备用例和运行环境见 [Android](https://github.com/Cinema-Journal-App/cinema-journal-android) 和 [鸿蒙](https://github.com/Cinema-Journal-App/cinema-journal-arkui)。两端界面测试使用独立包，系统文件选择、加密同步与分享面板另外使用交付的 Release 包验证。

## 已知问题与实测范围

- **Android。** PKJ110 在离线样票中读出《月光邮局》、2026.10.08、3 号厅、6 排 9 座、68 元。影院「示例影城（测试广场店）」多识别一个「測」。核对时改正影院名并保存，相同读数可复用已学别名。真机只运行独立测量包，系统相机实拍、接收分享和朗读语音仍需实机复核。
- **鸿蒙。** 本次交付未签名模拟器 HAP。真机签名、Core Vision、Map Kit、相机、锁屏后的安全存储、系统读屏和性能按[真机复测说明](harmony-device.md)验收。模拟器识票用固定行框和实际 Scan Kit，年度长图生成时进程 PSS 最高 421.4 MiB，真机重点观察连续换样式和返回后的内存。
- **静态检查。** Android Lint 的 Debug / Release 分别为 0 错误、19 / 20 条提示，涉及依赖版本、目标 API、备份规则、图标与 Kotlin 用法。ArkTS 主工程 51 个文件，0 错误、4 条权限提示。两处网络调用已声明 `INTERNET`，保存到相册和粘贴通过系统安全控件授权。
- **构建提示。** Android Gradle Plugin 9.4.1 内部调用了 Gradle 9.8.2 标记为弃用的 `Configuration.setVisible`。Hvigor 提示查找页与二刷场次页使用相同的 `resultCount` 和 `results` 标识。两者为独立路由，分别通过了查找和回顾测试。鸿蒙模拟器包不启用混淆和签名。

