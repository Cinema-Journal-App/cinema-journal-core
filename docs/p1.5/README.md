# 影见 · P1.5 影院与观影地图

**Android 和 HarmonyOS NEXT 0.1.5（5）**。点首页的「家影院」整理到访过的影院，点「座城市」回看观影足迹。两端从本机片库生成城市和影院列表，无需获取设备位置。

[Android 工程](https://github.com/Cinema-Journal-App/cinema-journal-android) · [鸿蒙工程](https://github.com/Cinema-Journal-App/cinema-journal-arkui) · [接口契约](../bindings.md#影院总览与变更) · [iOS 页面基准](../p1/screens.md) · [坐标样本](../p1.1/controls/cinemas.json) · [交换文件](../../fixtures/device_exchange/)

## 把北京两条万达 CBD 店记录合到一起

1. 在空白测试片库中，从「更多 → 设置」导入 [36 场样例](../p1/sample.json)。总览有 11 家影院、8 座城市和 9 个院线。按城市选「北京」，再选「万达」，能看到全角括号的 8 场和半角括号的 1 场。再点一次「万达」取消院线筛选。
2. 打开最常去的万达影城（CBD店）。首场是 2022.11.17，最近一场是 2026.12.25，共花 ¥544。特效厅、制式和影厅按出现次数排列。点海报进入这一场，左右翻页只看这家影院。
3. 在「影院合并与纠错」里选择保留全角名称。可在下一页改写保留名称。预览中只有《河岸》需要改名，目标影院已有的 8 场保留。确认后共 9 场、¥596，全库仍有 36 场。
4. 进入合并后的详情，用右上角菜单把城市改为天津。确认页列出 9 场，保存后地图和详情跟随新城市。若原影院有手动校正，校正也一起迁移。其他城市的同名分店保持不变。
5. 缺影院的 `p09` 可从「没填影院」补名，再补城市。补全前它计入观影记录，不计入地图。要恢复原样例，请在测试片库重新导入并选择替换。

总览可搜索影院或城市，按到访次数、最近去过、影院名称排序。切换城市时仍有该院线就保留选择。手动并入只列同城其他影院。自动建议可选「不是同一家」，忽略项可在同页恢复。

## 从城市走到一场电影

原样例有 35 次有效到访。北京 14、上海 8、成都 3、深圳 3、香港 3、东京 2、广州 1、台北 1。点城市气泡或列表行展开影院，选影院定位标记，点「详情」看场次。「全屏」隐藏列表，点右上角恢复。点或拖动把手可以在收起、中间和展开三档间切换。城市总览的重新取景按钮显示全部城市。

| 情况 | 页面与数据 |
| --- | --- |
| 总览与离线 | 使用随包的陆地、湖泊、河流和城市中心。双指缩放、拖动平移。重叠气泡用细线指向原点。没有可靠位置的城市或影院仍列在列表里 |
| 进入城市 | 已校正的位置优先，其余先读本机缓存，再按需找地址。共享核心 `matchCinemaLocation` 核对城市、院线和店名。没有可靠结果时提醒确认，联网后可重试 |
| 手动校正 | 在详情点位置入口。可选择搜索结果、点图、填写经纬度和地址。仅地图新点选保留 7 位小数，输入和已有坐标保留原精度。点「保存位置」后其他设备可同步 |
| 恢复自动 | 在已校正的影院点「恢复自动」，确认后只清除该影院的校正并留下新时间戳。自动匹配结果停留在本机缓存 |
| 改名、合并、改城市 | 以城市、换行和影院名组成键。先用 `previewCinemaChange` 列出受影响的场次，确认后 `applyCleanup` 一次提交。目标已有位置时保留目标，原键留下带时间戳的清除记录 |

Android 使用 [MapLibre Native](https://maplibre.org/maplibre-native/android/examples/) 和 [OpenStreetMap 标准瓦片](https://operations.osmfoundation.org/policies/tiles/)。街道图只请求当前视图，保留地图署名和缓存。进入城市后按需向 [Photon](https://github.com/komoot/photon) 串行查询城市、影院名及中心点。鸿蒙使用 [Map Kit](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-config-agc) 与[地点搜索](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-site-search)。街道图或服务不可用时仍可用离线图、城市列表和坐标输入。

离线图来自 [Natural Earth 5.1.1 公共领域数据](https://www.naturalearthdata.com/about/terms-of-use/)，不包含在线瓦片。`assets/maps/earth.json` 使用 1:50m 地形和水系，`crates/yingjian-core/data/cities.json` 使用 1:10m 城市数据，排除指向不同坐标的同名项。日常构建直接使用仓库内的文件。更新数据时，在装有 `pyshp` 和 `shapely` 的 Python 环境运行 `python3 scripts/export-map.py`。

## 四端坐标与同步

两端新写的点用 WGS-84。Android 的 OpenStreetMap 与双端离线图直接显示原值。鸿蒙在进入和离开 [Map Kit](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-convert-coordinate) 时对大陆坐标转换一次，港澳台与海外按原值处理。快照延续 `cinemaCorrections`，带校正的样本为 schema 4，不增加坐标系字段。

| 影院 | WGS-84 纬度，经度 | 早期 Apple 搜索候选与该点相距 | 按大陆规则转换后相距 |
| --- | --- | ---: | ---: |
| 北京 · 中国电影资料馆艺术影院 | 39.9515387，116.3633499 | 575.1 米 | 25.1 米 |
| 香港 · 百老匯電影中心 | 22.3106463，114.168979 | 591.2 米 | 591.2 米 |
| 台北 · 信義威秀影城 | 25.0353443，121.5666454 | 533.8 米 | 533.8 米 |
| 东京 · TOHOシネマズ 新宿 | 35.6951537，139.7019637 | 当次查询无候选 | — |

距离来自 [P1.1 的两组候选](../p1.1/README.md#坐标口径)，衡量不同地点查询结果的差异。用户确认坐标来自大陆 GCJ-02 底图后，可勾选「坐标来自大陆地图」，在保存前预览位置和转换结果。历史值按原样保留。港澳台与海外如地点有误，按门店地址或手动标记重新确认。

### 设备之间怎样交接

1. **两端写入。** Android 与鸿蒙分别在校正表单填写四组数字并导出[Android 完整备份](../../fixtures/device_exchange/android.venues.json)和[鸿蒙完整备份](../../fixtures/device_exchange/harmony.venues.json)。四个键的名称、地址、经纬度逐项一致。时间戳分别由各设备写入。
2. **同步与清除。** Android 向本机 WebDAV 测试服务条件上传[加密快照](../../fixtures/device_exchange/android.venues.enc)。鸿蒙接收，进入北京的详情，确认恢复自动匹配，再上传[清除后的密文](../../fixtures/device_exchange/harmony.reset.enc)。Android 拉取后只清除北京原点，香港、台北、东京仍保留校正。Swift 与 Web 另行解密并合并这一对密文。合成测试口令为 `journal-test`。
3. **原版读图。** 从 Android 备份取出快照字段。在独立的 iPhone 17 Pro 模拟器上使用 `8f732e6` 的 `CinemaLocationSheet`，在本地浏览器测试页挂载 `de86547` 的 `ViewingMap`，分别查看四个已保存的点。临时入口直接进入校正页，原版绘图和写入逻辑保持原样。Web 使用样本位置作为城市中心缓存。
4. **反向写入。** 在两套原版页面上分别点选现有标记附近的新位置、保存、重开。留存 [iOS 本地快照](../../fixtures/device_exchange/ios.map.json)和 [Web 本地快照](../../fixtures/device_exchange/web.map.json)。`P15-1` 到 `P15-4` 是测试时输入的地址标记。新点专供写入回读实验，参考坐标以上表为准。Android 与鸿蒙将这两份快照分别读入，编辑 `p02` 的观影日期并保存，逐一比对四处名称、地址、经纬度和修改时间。

## 构建和复测

将三个工程放在同一父目录。修改 Rust 后先按[核心构建说明](../../README.md)更新两个绑定。`scripts/test-interop.sh` 需要相邻的 iOS 和 Web 原版仓库。应用测试只写独立测试包，使用中文界面，鸿蒙设备在运行期间保持解锁。

```sh
cd yingjian-core
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
scripts/test-interop.sh

cd ../yingjian-android
scripts/build.sh :app:assembleDebug :app:assembleRelease :app:lintDebug :app:connectedUitestAndroidTest

cd ../yingjian-harmony
scripts/build.sh
devecocli check arkts
scripts/build.sh --build-mode release
# OHOS_DEVICE 使用 hdc list targets 给出的测试设备序列号
scripts/test-ui.sh
scripts/test-ui.sh --data
scripts/test-ui.sh --discovery
scripts/test-ui.sh --tickets
scripts/test-ui.sh --cinemas
```

## 验证结果

| 范围 | 结果 |
| --- | --- |
| Rust 与绑定 | 72 项测试通过，Clippy 无警告。Kotlin 和 ArkTS 共用 52 个业务入口。Kotlin/JVM 冒烟通过 |
| 互通 | Swift Testing 140 项、Vitest 169 项通过，Rust 读回两端快照与备份。另在 iOS 模拟器执行四处手动标点的 XCUITest，在临时浏览器上下文调用 Web 的 `useMovies`、保存并刷新 |
| Android | Android 16 API 36 ARM64 模拟器 45 项通过。含 6 项影院与地图场景，以及同步套件接收鸿蒙清除校正的场景。主应用实际加载街道图和 Photon 地址，检查 360 dp 大字、411 dp 手机、834 dp 宽屏和深色外观 |
| HarmonyOS NEXT | HarmonyOS 7.0 API 26 ARM64 模拟器 38 项通过。片库 8 项、数据 7 项、查找 7 项、识票 9 项、影院 7 项。主应用验证 440 vp 手机、834 vp 平板、离线平移与重新取景、地图不可用时的回退和手动校正 |
| 安装包 | 两端 Debug、Release 均可编译。APK 和 HAP 包含 arm64-v8a、x86_64 两种架构的核心库及离线地形。地图功能没有新增设备定位权限 |

## 已知限制

- 真机尚未验收。鸿蒙主应用的 Map Kit 服务未开通，模拟器返回 `1002600004`。主包实际显示离线图，测试包用固定候选验证匹配和重试。街道图、地点检索及港澳站点的坐标口径需要在开通服务、有签名的设备上复验。
- 四城已验证数值读写和标记显示。精确到同一建筑入口仍需两台手机现场核对。选定可辨认的入口后，在两端各校正一次，另一端和 iOS、Web 打开同一条记录比对。确认恢复自动后，检查其他三处位置未变。
- [OSM 公共瓦片](https://operations.osmfoundation.org/policies/tiles/)和 [Photon 公共实例](https://github.com/komoot/photon)用于开发体验，联网可用性取决于服务与所在网络。公开发行前按实际流量选择提供方，离线图只提供地理轮廓与经纬网。
- Android Lint 为 0 错误、17 条提示，涉及 SDK、依赖版本、图标和备份声明。DevEco 独立检查 43 个文件，0 错误、3 条权限提示。HAP 已声明网络权限，粘贴使用系统 `PasteButton` 临时授权。
