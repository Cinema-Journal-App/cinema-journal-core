# 影见 · P1.6 统计、分享与放映

**Android 和 HarmonyOS NEXT 0.1.6（6）**。点首页左上角看统计，点场次详情右上角分享票根，从年度标题旁的播放键开始放映。统计与年报使用同一份 Rust 统计结果，两端各自绘制图表、票面和动效。

[Android 工程](https://github.com/Cinema-Journal-App/cinema-journal-android) · [鸿蒙工程](https://github.com/Cinema-Journal-App/cinema-journal-arkui) · [iOS 页面基准](../p1/screens.md) · [验收样例](../p1/acceptance.md) · [预期数据](../p1/expected.json)

## 从统计找到一场电影

在空白测试片库里，从「更多 → 设置」导入 [36 场样例](../p1/sample.json)。打开「观影统计」，点年份或左右滑动切换。手机上从上向下浏览各项，宽屏将趋势、排行与分布排成两列。

| 查看位置 | 样例结果 |
| --- | --- |
| 全部年份 | 36 场、30 部影片、11 家影院、8 座城市。人民币 ¥1,700.50（29 场）、港币 HK$285（3 场）、日元 JP¥4,000（2 场）、新台币 NT$330（1 场）。免费票计入均价分母，未知票价不计 |
| 制式与月份 | 选中普通 2D，图例显示 13 场，环图中心显示 36%。在月份分布中选 11 月，历年共 7 场，人民币合计 ¥405 |
| 影院榜 | 点万达影城（CBD店）进入影院详情。共 8 场、¥544，首场是 2022.11.17 |
| 二刷榜 | 点《雾港来信》查看 2026.12.22 和 08.19 的两场。进入详情后，左右翻页只在这两场之间切换 |
| 2026 年 | 16 场、15 部影片、10 家影院、8 座城市。同比多 8 场（+100%）。人民币 ¥659.50，同比多 ¥250（+61%）。切到「花费」并点 12 月，显示 3 场、¥186 |
| 年度日历 | 15 个观影日。`p09` 的 `2026.07.?` 计入七月，不占用具体日期。点 12 月 22 日只看当天。将这一场改为只记月份，返回后仍有 16 场，观影日变为 14 天 |

## 保存票根与年度报告

用原样例打开《雾港来信》`p02`，在首页顺序中是第 2 页，累计第 35 场、2026 年第 15 场，票号 `73745453`。点分享，分别选择竖版、横版。再到统计页选 2026 年，点右上角分享，可在预览中切换报告年份。每种版式都有纸质和深色两种外观，独立于应用主题。

| PNG | Android、鸿蒙和 iOS 样例尺寸 | 票面内容 |
| --- | --- | --- |
| 竖票 | 1200 × 2238 | 海报、制式、票价、备注全文、序号和票尾。备注增加时向下延长 |
| 横票 | 1200 × 630 | 保留场次和票号，备注只显示一行摘要 |
| 2026 年报 | 1200 × 3310 | 年度指标、同比、制式、日历、影院与重看排行。按新到旧的片名去重，最多取八张海报，缺图时省去相应位置 |

扩展样例的《银河漫游》有三段长备注和一张[本地海报](../../fixtures/discovery/night.png)。两端竖票均为 1200 × 2697，带一行海报的年报均为 1200 × 3853。实际高度随内容改变。

Android 使用 Canvas，鸿蒙在 TaskPool 中使用 OffscreenCanvas 和 ImagePacker。每次选择版式、纸色或年份后，预览、保存和系统分享使用同一个 PNG 文件。Android 10 起保存到 `Pictures/影见`，更早版本打开系统另存为。鸿蒙通过系统保存按钮写入相册。实测取回 Android 深色横票与鸿蒙深色竖票，文件内容分别与本机预览原件逐字节一致。

## 放映与返回

- 「更多」可选全部放映或随机放映。点年度标题旁的播放键看该年，长按首页卡片可从这一场开始看当年。详情页播放键从当前场次开始。
- 左右拖动或点侧面海报换片，拖进度条定位。点中央海报翻到票背，长备注可滚动。键盘支持左右键、空格暂停或继续、回车翻票、Esc 退出。
- 每 6 秒自动换片，播放中约 3.5 秒隐藏控件。拖动或翻到票背时停表。放映页退到后台停止计时并释放常亮，返回前台保留当前场次和暂停状态。
- 从海报墙进入详情约 610 毫秒，从横票沿虚线撕开再展开约 680 毫秒。退出时按当前场次 ID 查找可见的来源卡片，约 450 毫秒收回。卡片不可见时约 270 毫秒淡出。开启减少动态效果后仍可切换场次、拖动与翻票。

## 构建和复测

Android 在 [Android 工程](https://github.com/Cinema-Journal-App/cinema-journal-android)目录运行。设备测试使用独立的 `app.yingjian.android.uitest`。

```sh
scripts/build.sh :app:assembleDebug :app:assembleRelease :app:lintDebug
scripts/build.sh :app:connectedUitestAndroidTest \
  -Pandroid.testInstrumentationRunnerArguments.class=app.yingjian.android.ReviewTest
```

省略 `-Pandroid.testInstrumentationRunnerArguments.class` 可运行全部设备测试。[鸿蒙工程](https://github.com/Cinema-Journal-App/cinema-journal-arkui)使用中文界面的开发设备，`OHOS_DEVICE` 取自 `hdc list targets`。放映测试会读取 `hidumper` 的窗口和电源状态。`--review` 会重装独立测试包 `app.yingjian.harmony.data`，主应用片库保持不变。

```sh
export OHOS_DEVICE='127.0.0.1:15226'
scripts/build.sh --build-mode release
scripts/build.sh
scripts/test-ui.sh --review
```

| 环境 | 设备测试 | 界面与输出 |
| --- | --- | --- |
| Android 16 API 36 ARM64 模拟器 | 53 项通过，含 8 项 [ReviewTest](https://github.com/Cinema-Journal-App/cinema-journal-android/blob/main/app/src/androidTest/kotlin/app/yingjian/android/ReviewTest.kt) | 411 dp 手机、834 dp 宽窗、360 dp 窄屏和 740 × 360 dp 横屏，覆盖 130% 字号、深色、减少动态效果、相册和系统分享面板 |
| HarmonyOS 7.0 API 26 ARM64 模拟器 | 45 项通过，片库 8 项、数据 7 项、查找 7 项、识票 9 项、影院 7 项、[统计与放映](https://github.com/Cinema-Journal-App/cinema-journal-arkui/blob/main/scripts/test_review.py) 7 项 | 440 vp 手机、834 vp 平板，覆盖深色、减少动态效果、相册、系统分享面板及前后台常亮切换 |

两端 Debug 和 Release 均编译通过。交付的 APK 使用调试签名，未签名 HAP 供开发模拟器使用。

## 已知限制

- 本轮实测使用模拟器。真机、Android 10 以下的另存为、第三方应用实际接收图片尚未验证。鸿蒙真机安装需要开发签名。
- Android Lint 为 0 错误、17 条提示，涉及 SDK 和依赖版本、图标与备份声明。DevEco 检查 51 个文件，0 错误、4 条权限提示。网络权限已声明，粘贴和保存相册由系统 `PasteButton` 与 `SaveButton` 临时授权。
