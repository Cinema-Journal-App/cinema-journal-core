# 工程分工与接口

[开发方案](README.md) · [页面与交互](screens.md) · [双端验收](acceptance.md)

**共享业务判断，原生渲染和调用系统能力。** 建议在现有工程旁分别建立 `yingjian-android` 与 `yingjian-harmony`。每端先用一个应用模块，按首页、详情、录入、设置、查找、影院、回顾划分目录。`yingjian-core` 继续独立构建。每轮内测记录三仓对应的提交版本，两端取同一批 P0 产物。

## 应用结构与交付边界

从 `yingjian-core` 运行 `scripts/build-android.sh` 和 `scripts/build-harmony.sh --build-only` 取得本地依赖。Android 以 `demos/android/device` 验证依赖声明，鸿蒙以 `demos/harmony/entry-package.json5` 验证类型包引用。正式应用各用独立包名、签名和数据目录，调试样例由测试代码加载。

| 关注点 | Android | HarmonyOS NEXT |
| --- | --- | --- |
| 工程起点 | Kotlin、Compose、Material 3。先沿用 P0 的 minSdk 24 和 compile / target 36 | ArkTS、ArkUI、Stage，先沿用 P0 的 HarmonyOS 6.1.0（API 23）配置 |
| 接入 Rust | `dist/android/yingjian-core.aar` + `net.java.dev.jna:jna:5.17.0@aar`。AAR 已带 Kotlin 和两种 ABI 的 so，避免再打入一份 | `dist/harmony/libs/{arm64-v8a,x86_64}` 放入 entry 模块的 libs，类型目录 `src/main/cpp/types/libyingjian_ohos/` 同时引入 `index.d.ts` 与 `oh-package.json5` |
| 路由 | [Navigation 3](https://developer.android.com/guide/navigation/navigation-3) 管理返回栈。表单与选择器用 Sheet 或全屏页面 | [Navigation + NavPathStack](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/arkts-navigation-jump) 管理 NavDestination，选择器用 bindSheet |
| 状态 | [ViewModel、StateFlow 和生命周期感知收集](https://developer.android.com/topic/architecture/recommendations)。屏幕只提交动作与渲染状态 | `@ComponentV2`，局部交互用 `@Local`，页面参数用 `@Param`，可观察模型用 `@ObservedV2` 和 `@Trace` |
| 高密度视图 | LazyColumn 按行虚拟化，HorizontalPager 翻页，Canvas / Path 绘票根，[共享元素转场](https://developer.android.com/develop/ui/compose/animation/shared-elements) | List 与 [Repeat 虚拟滚动](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/arkts-new-rendering-control-repeat)，Swiper、Canvas / Path、同 ID 组件转场 |
| 网络 | 复用 `demos/android/common/OkHttpTransport.kt`，同步回调在工作线程执行 | 复用 `demos/harmony/RemoteTransport.ets` 和 RemoteCommunicationKit。`webdavSync`、`serviceRequest` 等待 Promise |
| 密钥与文件 | [Android Keystore](https://developer.android.com/privacy-and-security/keystore) 保护 Tink 密钥，凭据加密保存在私有目录。[系统文件选择器](https://developer.android.com/training/data-storage/shared/documents-files) 负责导入和另存 | [Asset Store Kit](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/asset-js-add) 保存敏感项。私有 filesDir 保存数据，[DocumentViewPicker](https://developer.huawei.com/consumer/cn/doc/harmonyos-references/js-apis-file-picker) 读写用户选择的文件 |
| 验证 | Compose UI Test、设备测试、帧耗时与启动跟踪 | Hypium、UiTest、DevEco Profiler、模拟器和真机 |

**页面分工。** 片库状态提供有序场次 ID、按 ID 访问的记录和海报索引。首页与搜索复用同一套海报格、横票和详情翻页。页面持有查询、日期选择和草稿。窗口持有当前路由、返回锚点与未处理的分享。正在编辑时收到新图片，先保留草稿再排队。所有相机、文件、地图、分享和授权请求由对应平台处理。

**窗口适配。** 依据[可用窗口宽度](https://developer.android.com/develop/ui/compose/layouts/adaptive/use-window-size-classes)选列数和并排形式。展开、分屏、旋转只改变布局，保留路由、当前场次、表单草稿、筛选和滚动锚点。跨铰链时左右内容各占一个连续区域。返回优先关闭最上层弹窗、图片查看器和键盘。状态中只存需要恢复的选择与 ID。

**线程。** 一个应用级片库负责串行提交写操作。网络请求在队列外执行，结果回到队列后对最新快照应用。Android 的读写、解析和统计进协程后台调度器。鸿蒙其余 40 个同步方法中，大数据操作先实测在 TaskPool 工作线程加载 N-API 的可行性。若模块无法跨运行环境加载，给耗时入口增加 N-API 异步任务。P1.0 用长列表验证这项选择。页面构建、滚动回调和每张卡片的绘制都不调用全库 FFI。

## 接口增量与复用

现成契约在 `yingjian-core/docs/bindings.md`，导出清单在 `crates/exports.rs`。两个宿主均用 lowerCamelCase，嵌套数据走 JSON，时间戳为 Unix 毫秒。保留现有 42 项入口和 schema。下表后两列分别列出现状与**拟新增**的四个用例。新增输出只供界面使用。

| 交付点 | 已有能力与缺口 | 建议增量及返回 |
| --- | --- | --- |
| P1.0 首页 | `filterRecords`、`featured`、`resolveBrandsAndFormat` 可用。现有推荐随机补位，缺少 iOS 当日批次、全库序号、票号和跨年海报展示规则 | `buildLibrary(records, posters, today, seed)` 一次返回分年有序 ID、年头金额、刊头计数、场次展示字段、推荐 ID、影院摘要及历史建议。票号复用 Rust 的 `ticket_number`。窗口列数由宿主算 |
| P1.1 表单 | `recordOptions` 提供枚举，`applyTicketDraft` 可补字段。手填重复、识票补全与文件去重使用不同条件 | `prepareRecord(records, draft, editingId)` 返回规范化草稿、重复候选与补全目标 ID，包含日期、座位、地区和票价处理。确认提示由宿主决定 |
| P1.1 保存 | `stampChanges` 接收完整数组。撤销还要处理墓碑与原 ID | `applyRecordChange(payload, action, now)` 支持新增、编辑、删除、撤销。返回下一快照、涉及 ID、是否有变化和可撤销的删除信息。撤销时间取 `max(deletedAt + 1, now)` |
| P1.4 识票 | `parseTicketOcr`、`serviceRequest`、`groundTicketDraft` 已有，Rust 的 `fill_missing_core_fields` 尚未跨绑定暴露 | `resolveTicketDraft(localDraft, cloudDraft, records, aliases)` 选取有效来源，只用本机数据补齐云端遗漏的片名、日期、影院，标记待核对后接历史别名。复用已有接地结果结构 |

以 [Library](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/Library.swift) 和 [MovieStore](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/MovieStore.swift) 作参考。年份用日期前四位，解析失败才回退记录年份。序号从按日期排序后的末尾起算。年头有外币时用约合人民币，统计中的花费按原币种展示。海报先查「片名|年份」，命中空匹配也应停止，缺键才查同名最接近年份，同距取较早者。只在记录、海报或推荐日期及批次变化时重新计算相应展示数据。统计、整理报告和地图分别在需要时计算。

## 数据流与失败恢复

### 本机存档

1. 先读取安全存储，再调用 `localStoreLoad(directory, syncApiKeys, tmdbKey, omdbKey)`。文件不存在时开始空片库。文件损坏、schema 过新或安全存储暂时不可读时，保留存档与重试入口，暂停自动写入。
2. 页面将操作交给片库。Rust 生成下一快照，`localStoreSave` 原子替换成功后才更新界面。失败保留旧片库与表单内容。安全存储和快照均需更新时，后一步失败就恢复前一步原值并提示用户。
3. `snapshot.json` 只保留 `localTMDB`、`localOMDb` 的更新时间和清空标志。凭据丢失不产生清空操作。用户明确清空才调用 `updateApiKeys` 写空字符串。同步配置、模型 Key 和远端比较串不进入日志、普通偏好或路由。
4. 原图按记录 ID 存在私有目录。海报图片、影片资料、评分与影院自动定位分开缓存。布局、外观和用户偏好用本地存储。片库只由快照持久化，无需在两端另建一套数据库。

### 同步与完整备份

- 开启自动同步后，前台拉取间隔至少 60 秒，本机变更后等待 5 秒再推送。同一时刻只运行一轮。配置保存交给 `applySyncConfig`。切换地址、用户名、端到端口令或 Key 开关时按 `invalidateSync` 取消旧轮次并丢弃迟到结果。切账号或重新开启同步密钥时从本机值重建槽位。
- `webdavSync` 处理 MKCOL、GET、解密合并、条件 PUT 和 412 最多三轮。宿主透传状态码，保留 ETag 引号，多行用逗号合并。坚果云 `dav.jianguoyun.com` 的合法裸版本号按 P0 规则透传。无可用版本且需要写入时展示 `MissingVersion`，禁止覆盖。每次 PUT 前回调读取最新取消状态。
- 同步中允许继续编辑。返回时以 `mergeSyncPayloads(returned, current)` 合并最新本机内容，成功保存后将 `syncPayloadKey(returned)` 作为内存中的上次同步状态。若与最终快照不同，保留待上传状态。Key 开关关闭时保留远端槽位，本机不接收也不上传凭据。
- `parseImport` 预览后明确选择 `mergeImport` 或 `replacePayload`。合并按片名、日期、影院、座位去重，替换为移除项补墓碑。完整备份用 `applyPreferences` 处理设置，已有自定义网关密钥时遵守 `keepGateway`。完整备份的合并与替换都会恢复非空 TMDB / OMDb Key，空值不会抹掉本机凭据。
- `exportFullBackup` 的 v1 文件 schema 为 3 或 4，无顶层 `apiKeys`。导出前说明 `settings` 含已配置的明文 TMDB / OMDb Key。同步密码、端到端口令、云端识票密钥和票根原图不随备份导出。`exportJson` 和 `exportCsv` 仅导出记录。

### 图片、影片与识票

| 步骤 | Android | HarmonyOS NEXT |
| --- | --- | --- |
| 相册与拍摄 | [Photo Picker](https://developer.android.com/training/data-storage/shared/photo-picker) 选一张，[CameraX](https://developer.android.com/media/camera/camerax) 拍纸票 | PhotoViewPicker 与[系统相机 CameraPicker](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/camera-picker) |
| 接收图片 | [系统分享接收](https://developer.android.com/develop/ui/compose/sharing/receive)，从 Intent 读取图片 URI | [系统分享](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/share-launch-param) 统一接收 onCreate 和 onNewWant 的 Want |
| 文字与码框 | 优先随包集成 [ML Kit 中文识别](https://developers.google.com/ml-kit/vision/text-recognition/v2/android)和[条码扫描](https://developers.google.com/ml-kit/vision/barcode-scanning/android)，冷启动断网测试 | [Core Vision Kit](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/core-vision-text-recognition) 取行级角点，[Scan Kit](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/scan-detectbarcode) 识别静态图片中的多码。按[设备限制](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/core-vision-introduction)在真机串行验证 OCR |

**图片处理。** 只在用户点击「粘贴」后取剪贴板图片。分享到达时趁读取授权有效将图片复制到临时目录。方向归一后长边最多 3000 px。OCR 行框与码框共用左上角像素坐标，按行框传 `parseTicketOcr`。云端模式下，所有识别到的码框按各自长边的 8% 向外扩展后遮黑，再压到长边 1600 px、JPEG 质量 92，附 OCR 文本调用 `serviceRequest(readTicket)`。检测报错或遮盖失败就回退本机。归档从原图独立生成，长边最多 2000 px、JPEG 质量 82。保存成功才调用 `learnTicketAliases`。

**资料服务。** 用 `recordOptions` 取 DeepSeek、Kimi、通义、火山方舟、Gemini、OpenAI 和自定义服务配置，用 `checkVision`、`checkTmdb`、`checkOmdb` 检查接入。`postersToMatch` 出队，最多 3 个并行任务。`setPosterMatches` 自动补缺，手动选择优先。网络失败不写未命中的缓存。`details` 的资料缓存 14 天，`ratings` 的评分缓存 3 天，过期先展示旧值再刷新。详见 [FilmInfoStore](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/FilmInfoStore.swift)。

### 地图与坐标验收方法

Android 选 [MapLibre Native](https://maplibre.org/maplibre-native/android/examples/) 加明确可用的样式、字形与瓦片源，地点查询先接 P0 `serviceRequest(places)`。鸿蒙先[启用 Map Kit](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-config-agc)，使用[地点搜索](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-site-search)。两端都把候选传给 `matchCinemaLocation`。`viewingMap` 决定列表与访问量。自动匹配只在本机缓存，手动校正通过 `correctCinemaLocation` 记入「城市 + 换行 + 影院」键，传 `null` 加时间戳恢复自动匹配。

**首周必须定下坐标口径。** [iOS 自动定位](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/CinemaLocator.swift) 直接保留 MapKit 数值，现有同步对象没有坐标系字段。选北京、香港、台北、东京各一处可辨认的影院入口，在 iOS 和 Web 分别校正并回读同一地点。记录来源数值、两种底图要求和落点。鸿蒙大陆底图使用 GCJ-02，台湾和海外使用 WGS-84。按[鸿蒙地图坐标说明](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-convert-coordinate)与实际底图，在有来源依据时调用 `wgs84ToGcj02` 或 `gcj02ToWgs84` 一次。对照原值与转换结果，检查标记是否落到正确建筑，再由两端反向写入供 iOS / Web 回读。未确认前保留历史原值，若来源无法区分，提供手动确认，禁止批量重写。

## 设计资产与输出

构建时从 `assets/tokens.json` 生成两端主题常量。31 个院线标志与 18 个制式标志合计 37 个 PNG 和 12 个 SVG，用 Android assets 和鸿蒙 rawfile 保留原始连字符文件名。无图形的品牌回退为文字。V2 浅、深、着色图标分别检查系统遮罩和安全边距。

| 语义 | 浅色 | 深色 |
| --- | --- | --- |
| 纸张 / 表面 | `#F3EEE5` / `#FFFDF8` | `#0D0C0B` / `#1A1816` |
| 正文 / 次要文字 | `#1C1917` / `#78716C` | `#F4F1EA` / `#A8A29E` |
| 强调 / 琥珀 | `#B45309` / `#F59E0B` | `#F59E0B` / `#F59E0B` |
| 细线 | `#1C1917` × 10% | `#FFFFFF` × 10% |

数字用轻衬线，日期和票号用等宽。小标题 10.5、字距 2，筛选 13，票面标题 19、字段 15。普通卡、竖票、横票圆角为 18、20、16。文本使用 sp / fp，系统大字号下允许换行。

分享采用独立离屏排版。Android 用 Bitmap / Canvas，鸿蒙用离屏画布输出 PixelMap。竖票和年报宽 400、3 倍绘制，横票 600 × 315、2 倍绘制。先测量长片名、备注和海报行再分配画布。固定输出宽 1200 px，竖向高度随实际内容变化。系统分享和保存读取同一 PNG。
