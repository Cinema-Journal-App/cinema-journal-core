# 基准与跨端互通

## 0.2 自定义栏

[iOS 样本](../fixtures/custom_fields.ios.json)包含一条旧记录和一条有重名、引号、换行的记录。[互通测试](../crates/yingjian-core/tests/custom_fields.rs)覆盖原生录入、搜索、存档和备份。

`customFields` 是按录入顺序排列的 `{name, value}` 数组。两项均为字符串，去掉首尾空白后保留内部换行。同名栏独立保存。整行空白时忽略，只填一项时提示补全。无自定义栏的记录省略该属性。CSV 有数据时追加「自定义栏」列，单元格为 JSON 数组或留空。

有任一非空自定义栏时，本机存档、加密快照和完整备份使用 schema 6。清空最后一栏后按剩余数据回退。分享图片时的选择仅在预览页生效。

## 可复现环境

| 项目 | 版本 |
| --- | --- |
| iOS | `cinema-journal-swiftui` · `61806a3c12e63f564223d1e92f107ede65b8b464` |
| Web | `movie-tracker` · `de8654780dd2880c79885879577a30b29cb8b0d5` |
| 主机 | macOS，Rust 1.100.0、Swift 6.4.4、Node 26.15.0、JDK 21 |
| Android | UniFFI 0.33、cargo-ndk 4.1.2、NDK 28.2.13676358、AGP 9.4.1 |
| HarmonyOS NEXT | napi-ohos 1.2、ohrs 1.5.0、DevEco Studio、DevEco CLI |

默认从两个相邻的 Git 仓库读取固定提交。仓库在其他位置时，使用环境变量指定。Swift 测试需要 macOS 的 Swift 工具链。Web 端优先复用对应锁文件的本地依赖，也可在隔离目录中运行 `npm ci`。

```sh
export IOS_REPO=/path/to/cinema-journal-swiftui
export WEB_REPO=/path/to/movie-tracker
scripts/test-interop.sh
```

脚本将源文件解包到 `target/interop/`，复制 Swift 和 Vitest 的测试采集代码。本次交换使用独立的 `exchange.*` 目录。全部用例使用测试专用口令和样例 Key。

- Rust 生成带非 ASCII 字符、未知日期、手动和空海报、影院校正、墓碑、已填写及已清空凭据的快照，同时生成完整备份与 CSV。
- Swift 和 Web 使用各自的正式协议实现解密 Rust 信封，逐字节核对明文并各自解析快照和备份，校验记录、海报、影院校正、墓碑及完整设置。
- 同一个 `correctCinemaLocation` 入口写入四处 Photon 点位和三处 Apple 地图点位，分成两份 schema 4 快照。Swift 和 Web 各自解析再序列化，Rust 检查名称、地址、经纬度与时间戳。两端原生界面测试还用 `fixtures/library_coordinates.json` 验证编辑场次不改变校正项。
- 两个基准分别生成新的加密信封和 `yingjian-backup`。Rust 解密并比对明文，检查 schema、设置与所有快照分区。

`scripts/test-interop.sh --devices` 只运行 Swift 的数据互通用例，并执行 Web 测试与 Rust 回读。两端设备样本由 [P1.2 文件与同步测试](p1.2/README.md) 采集。Swift 读取两份备份并修改鸿蒙快照中《沙丘2》的备注，Vitest 合并后修改《花样年华》的备注。结果分别写入 `ios.edit.json.enc` 和 `web.edit.json.enc`。设备样本的合成口令是 `journal-test`，`--refresh` 只重建 iOS 和 Web 基准向量。

[P1.7 双端内测](p1.7/README.md)使用 `fixtures/device_exchange` 的 `android.create.enc`、`harmony.merge.enc`、`android.release.json` 和 `harmony.release.json`。前两份是 Android 创建与鸿蒙条件更新后的真实密文，测试口令为 `journal-test`。后两份由两端重启后通过系统文件选择器导出。Rust 以 iOS 和 Web 的旧版完整备份为输入，分别替换其中的票价和日期，核对重建的两份快照与本机偏好。Swift 与 Vitest 逐项比较解密结果与导出内容。

[P1.5 影院校正](p1.5/README.md)使用 `fixtures/device_exchange` 中的 `android.venues.json` 和 `harmony.venues.json` 两份完整备份，另有 Android 首次上传的 `android.venues.enc` 和鸿蒙恢复北京自动匹配后上传的 `harmony.reset.enc`。Swift 与 Web 分别解密、合并，比较四个地点的原始数值和清除时间。其余三处保留手动校正。文件仅含合成记录，测试口令同为 `journal-test`。

`ios.map.json` 和 `web.map.json` 来自原版界面在四个参考点附近手动选点并保存后的本地存档。双端通过 `JournalTest.editingPreservesMapCorrections`、`Journal.test_preserve_corrections` 用它们启动应用，编辑观影日期并重写快照，核对点位和时间戳。

`scripts/export-library.sh` 另从 iOS 应用 `8f732e6` 读取 `Library.swift`、`CleanupReport.swift` 和 `RecordFormatting.swift`。在临时 Swift 包里将当地日历日固定为 2026.12.22，生成 `fixtures/library_ios.json`。这份样本包含 36 张票的序号、日期、场所、票号和四批推荐。运行 `cargo test -p yingjian-core --test library` 对照。

更新 Golden 样本时执行下列命令。加密使用新随机盐和 IV，密文随每次导出变化。仓库内的样本可离线重放。

```sh
scripts/test-interop.sh --refresh
cargo test --workspace
```

## 样本和断言

| 样本 | 主要比较对象 |
| --- | --- |
| [device_exchange/](../fixtures/device_exchange/) | 双端完整备份、初始上传、只记月份、跨端删除与撤销、四城校正和单城恢复自动匹配。Rust 使用同一组密文验证冲突重试保留本机新增场次 |
| [crypto_envelopes.json](../fixtures/crypto_envelopes.json) | iOS 和 Web 的实际密文、口令与明文，错误口令和正文损坏 |
| [sync_merge_cases.json](../fixtures/sync_merge_cases.json) | 8 组 schema 3–5 合并与请求期间的并发编辑、墓碑、空缓存、校正、密钥与 Swift 比较串 |
| [webdav_cases.json](../fixtures/webdav_cases.json) | Swift 首次开启 Key 同步时遇到并发写入的最终快照，Web 的 3 组条件写入序列与 13 组只读场景 |
| [backup_transfer_cases.json](../fixtures/backup_transfer_cases.json) | 双向备份、本地密钥元数据、Swift 的 UTF-8 BOM CSV 字节、Web 偏好和网关归属 |
| [rules_brands_stats.json](../fixtures/rules_brands_stats.json) | 31 个影片制式输入、30 个特殊厅输入、39 个院线关键词、切标日期、筛选、清理、统计、城市分组与首页回顾 |
| [cinema_matching.json](../fixtures/cinema_matching.json) | 20 个 Swift 候选组，含港澳台、海外、同名分店和地址缺省 |
| [place_search.json](../fixtures/place_search.json) | 地点查询 URL、经纬度顺序、城市过滤和地址去重 |
| [ticket_ocr_grounding.json](../fixtures/ticket_ocr_grounding.json) | 93 个 Swift 和 16 个 Web 文本样本、渲染票面、历史接地、模型列表、提示词及 7 个服务商请求 |
| [film_info.json](../fixtures/film_info.json) | TMDB 搜索与详情、OMDb 评分、Web 组合评分和海报缓存 |

Swift 采集保留原始 OCR 输入和同一用例的参考日期。Web 票面比较将非补零日期转换为统一格式，影厅、特效厅、城市和不确定字段用相同输入的 Swift 样本校验。纯文本缺少行框时，含日期或座位的影院名留空。金额和坐标按数值比较，记录 ID、文本、排序、协议字段和数组逐项比较。

## 兼容性取舍

- Swift 与 Web 在同时间戳且影院校正一方为空时保留远端。Rust 按 P0 契约优先非空，双方状态相同再保留远端。记录平局固定采用 Web `sanitizeRecord` 的字段顺序。WebDAV 在排序后比较完整内容，避免遗漏同时间戳的获胜值。
- Web v1/v2 快照中的旧数字 ID 重新分配 UUID，普通文件导入按 Swift 规则保留数字的文本值。
- 重叠城市名优先完整匹配，`New Taipei` 与 `Taipei`、`東京都` 与 `京都` 分别处理。无城市信息的同名候选只在唯一且地址没有其他地区指示时采用。

## 原生冒烟验证

JVM 验证 UniFFI 调用、错口令、合并、完整备份、统计、切换账号、本地文件、影片回调、取消与 OkHttp。Android 16 的 ARM64 虚拟设备使用 16 KB 内存页。HarmonyOS 7.0 手机模拟器运行 ARM64 HAP 并通过 ArkTS Promise 调用 N-API。

两个模拟器分别通过端口转发访问[本地测试服务](../scripts/smoke_server.py)。首次创建由 `If-None-Match: *` 保护。编辑片名时使用带引号的强 ETag，开启 Key 同步时使用坚果云的裸版本号。两次更新都先返回 412，客户端重新 GET 后须原样回传新版本号，再从空快照拉取并核对实际上传内容。坚果云场景仅在测试传输回调中把请求转到本机，使用样例 Key。

## 地理数据

`crates/yingjian-core/data/mainland.json` 取自 [Natural Earth 1:10m Admin 0](https://www.naturalearthdata.com/downloads/10m-cultural-vectors/10m-admin-0-countries/)，数据采用[公有领域条款](https://www.naturalearthdata.com/about/terms-of-use/)。重建边界时在含 `pyshp` 和 `shapely` 2.x 的 Python 环境运行。

```sh
mkdir -p target
curl -fL https://naturalearth.s3.amazonaws.com/5.1.1/10m_cultural/ne_10m_admin_0_countries.zip -o target/countries.zip
python3 scripts/export-boundary.py target/countries.zip
cargo test -p yingjian-core --test geo
```
