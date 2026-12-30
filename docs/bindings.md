# Kotlin 与 ArkTS 接入

两个绑定共用 [入口清单](../crates/exports.rs) 和 [Rust 实现](../crates/yingjian-core/src/api.rs)。原生方法名使用 lowerCamelCase。嵌套对象和数组以 UTF-8 JSON 字符串传入和返回。口令、URL、城市、日期、图片 Base64 等标量直接传值。`now`、`updatedAt` 和 `deletedAt` 均为 Unix 毫秒，Kotlin 用 `Long`，ArkTS 用 `number`。

## 原生片库

Android 和鸿蒙共用 52 个入口。片库保留一份完整的快照字符串，页面读取展示数据。所有日期按设备当地日历生成。下面三个调用在 Kotlin 的后台协程或 ArkTS 的 TaskPool 中运行。示例见[双端离线片库](p1.1/README.md)。

| 方法 | 输入与返回 |
| --- | --- |
| `buildLibrary(input, today, seed)` | `input` 是同步快照或记录数组。`today` 传 `2026.12.22` 形式的日期。`seed` 从 0 开始，换一批时加 1，跨日归零。返回已排序的 `items`、年份 `sections`、至多 5 张 `featured`、`canShuffle`、`cinemas`、`cinemaCount`、`regionByCinema`、`regions`、`regionCount` 和按使用频次排列的 `formats` |
| `prepareRecord(input, draft, editingId)` | 新增传空 ID，编辑传原 ID。返回规范化的 `record`、同片同日已有的 `duplicate` 与识票候选 `completionId`。手填只凭 `duplicate` 提醒用户，识票允许用完整日期补全同月的缺日记录。编辑时影院名未变，手动清空的城市保持为空 |
| `applyRecordChange(input, action, now)` | `now` 是 Unix 毫秒，返回 `id`、`changed`、`deletion` 和字符串 `payloadJson`。只有 `changed` 为真才调用 `localStoreSave(directory, payloadJson)`。写盘成功后再发布新数据，写盘失败时保留原快照和草稿 |

`items[n].record` 是原记录。`ordinal` 和 `yearOrdinal` 从 1 起算，`ticketNumber` 为 8 位字符串。`print` 提供票面 Logo 和颜色，`poster` 为可空匹配，`posterText`、`vertical`、`topColor`、`bottomColor` 用于离线封面。`sections` 中的 `start` 是 `items` 零基偏移，`count` 为场数。日期、花费标签、推荐批次和列表序号仅用于显示。

`spokenDate` 与 `spokenPrice` 供读屏使用。完整日期含星期，`2026.07.?` 读作「2026年7月，日期未记录」。无票价读作「未记录」，免费票保留金额和币种，例如「0元」。两个字段仅在 `buildLibrary` 的 `items` 中返回，不写入同步快照或备份。

手填草稿示例

```json
{"title":"雾港来信","date":"2026.12.?","format":"2D","cinema":"万达影城（五角场店）","hall":"杜比影院","seat":"6排9座","priceText":"７８，５","currency":"CNY","note":"","special":"","region":""}
```

新增和编辑传 `{"action":"save","record":…}`，`record` 取准备结果。空 ID 会获得新 UUID，编辑无变化时保留更新时间。删除传 `{"action":"delete","id":"p02"}`。将返回的 `deletion` 在内存中保留 6 秒，用户撤销时传 `{"action":"undo","deletion":…}`。此操作删除对应墓碑、恢复原 ID，更新时间至少为 `deletedAt + 1`。

编辑时，`prepareRecord` 的草稿、`applyRecordChange` 的保存记录和 `stampChanges` 的记录数组都按 ID 处理自定义栏。省略 `customFields` 会保留原值，传数组会按顺序替换，传 `[]` 会清空。新增场次不会继承同片记录的栏位。宿主转交编辑结果时需保留空数组，写入快照后空栏位仍省略。

撤销时应原样传回 `deletion`。旧版 Android 回传时会省略自定义栏，核心在同一进程中仅保留最近一次删除的栏位，按 `id` 和 `deletedAt` 匹配。删除标记和同步文件中不保留这些值。

## 记录与快照

```json
{
  "schema": 3,
  "records": [
    {
      "id": "r1", "title": "花样年华", "date": "2026.07.?",
      "format": "2D", "cinema": "百老汇", "hall": "2厅", "seat": "5排13座",
      "price": 68.5, "currency": "HKD", "note": null, "special": null,
      "region": "香港", "year": 2026, "updatedAt": 1780000000000
    }
  ],
  "tombstones": [],
  "posters": {},
  "cinemaCorrections": {}
}
```

- `parseSyncPayload(input)` 读取记录数组、早期快照或 schema 3–5 对象。序列化按实际内容选择最低版本。仅记录、墓碑和海报使用 3，含校正或恢复自动定位的标记使用 4，含任一 Key 或主动清空标记使用 5。更高版本抛出 `SchemaTooNew(n)`。
- `stampChanges(previous, records, now)` 接受上一次快照和完整的新记录数组，只给新增、修改和删除项打时间戳，保留海报、校正及密钥槽。编辑时沿用原有 ID。
- `mergeSyncPayloads(remote, local)` 的第一个参数为远端。记录以 ID 合并，时间相同时按上例中 14 个字段的顺序序列化，UTF-8 字节字典序较大者胜出。`deletedAt >= updatedAt` 时保留墓碑。海报、校正和密钥槽按时间、是否非空、是否来自远端依次决胜。
- `syncPayloadKey(input)` 用于判定记录、墓碑、海报、校正和密钥槽是否变化。负缓存 `match: null` 与已匹配海报有不同标记。比较串会含明文 Key，只在内存中比较。
- `encryptText(plaintext, passphrase)` 和 `decryptText(envelope, passphrase)` 处理文本。信封使用 PBKDF2-HMAC-SHA256、210,000 轮、16 字节随机盐、12 字节随机 IV 和 AES-256-GCM。`data` 是密文与 16 字节认证标签拼接后的标准 Base64。错误口令与损坏信封均返回 `DecryptFailed`。

## 本地文件与凭据

宿主管理安全存储，Rust 负责 `directory/snapshot.json`。`localStoreSave(directory, input)` 在同一目录写临时文件后原子替换。磁盘只记录 `localTMDB` 和 `localOMDb` 的 `{updatedAt, cleared}`，绝不写入 `apiKeys`。

1. 启动时调用 `localStoreLoad(directory, syncApiKeys, tmdbKey, omdbKey)`。安全存储缺少值时传空串。磁盘没有 `cleared: true` 时，缺失值不会产生清空操作。
2. 切换配置时调用 `applySyncConfig(input, previous, config, tmdbKey, omdbKey)`。初次配置的 `previous` 为 JSON 文本 `null`。返回 `{payload, accountChanged, invalidateSync, keysChanged}`。切换 URL 或用户名、重新启用 Key 同步会从安全存储取值并以时间 0 重建槽位。关闭开关清空同步槽，保留安全存储本身。单独更改加密口令使进行中的同步失效。
3. 单独重建槽时调用 `seedApiKeys(input, tmdbKey, omdbKey)`。启用同步后，用户主动编辑凭据调用 `updateApiKeys(input, changes, now)`，例如 `{"tmdb":"new-key","omdb":""}`。缺省字段保持原值，空字符串表示主动清空。
4. 保存配置和本机凭据成功后再提交新状态。同步开启时，把合并后存在的槽同步回安全存储，空值表示删除，缺少槽表示保留原值。用 `localStoreSave` 保存相应元数据。关闭时不将本机值发到远端，也不从远端导入凭据。

配置对象使用 `url`、`username`、`password`、`passphrase`、`autoSync`、`syncAPIKeys`。两个布尔开关缺省为 `false`。配置、同步快照、比较串、含鉴权的 HTTP 请求和完整备份不应写入普通偏好文件或日志。

## 网络与取消

Rust 的 [HttpTransport](../crates/yingjian-core/src/sync/http_port.rs) 统一承载 WebDAV、TMDB、OMDb、地点搜索与识票。请求和响应按 JSON 字符串越过绑定边界，`body` 也是字符串。无正文时请求中的 `body` 为 `null`。响应缺省 `headers` 和 `body` 分别按 `{}` 和空串处理。

```json
{"method":"GET","url":"https://example.org/dav/movie-tracker/snapshot.json.enc","headers":{"Cache-Control":"no-cache"},"body":null,"timeoutSeconds":20}
```

```json
{"status":200,"headers":{"ETag":"\"v3\""},"body":"..."}
```

HTTP 非 2xx 状态照常返回，传输失败才抛异常。Android 的 [OkHttpTransport](../demos/android/common/OkHttpTransport.kt) 同步执行，调用者安排工作线程。HarmonyOS 的 [RemoteTransport](../demos/harmony/RemoteTransport.ets) 返回 `Promise<string>`，N-API 工作线程通过线程安全回调与 ArkTS 事件循环通信。两个网络入口在 ArkTS 中均需 `await`，其他入口同步返回。加解密和大批量导入也应安排到后台。

`webdavSync(config, localPayload, transport, cancelCheck)` 返回合并后的快照。取消回调返回 `true` 表示中止。宿主在配置变更时使用 `invalidateSync` 更新回调所读的状态，并丢弃已失效任务的结果。

若用户在同步期间继续编辑，收到返回快照后调用 `mergeSyncPayloads(returned, current)`，将当前编辑与同步结果合并后再落盘。记录 `syncPayloadKey(returned)` 作为上一次成功的同步状态。合并后的比较串与它不同时，仍有待上传的修改。

| 阶段 | 行为 |
| --- | --- |
| MKCOL | 在根 URL 下创建 `movie-tracker/`，接受 201、405、409 |
| GET | 读取 `movie-tracker/snapshot.json.enc`，404 时首次创建，200 时解密并合并 |
| 只读拉取 | 完整内容相同即返回，记录及墓碑的排列顺序不影响结果 |
| PUT | 首次使用 `If-None-Match: *`，更新用 `If-Match` 回传 GET 返回的单个有效 ETag。已有文件需要更新且版本号不可用时返回 `MissingVersion` |
| 取消与冲突 | 每次加密完成后、发 PUT 前调用取消检查。412 从 GET 重新开始，最多三轮，耗尽返回 `Conflict` |

所有网盘都可使用带双引号的强 ETag。仅当主机名恰为 `dav.jianguoyun.com` 时，还可使用由英文字母、数字和 `._~+/=-` 组成的单个裸版本号。核心仅去掉两端的空格和水平制表符，保留大小写和原有引号。例如 `V2._~+/=-` 对应 `If-Match: V2._~+/=-`。

版本号缺失、弱标签（含 `W/` 和 `w/`）、通配符 `*` 和多个标签均只允许拉取。宿主收到多行 ETag 时应将各值用逗号拼接传入，避免只保留其中一个。

`serviceRequest(input, transport)` 的 `input` 为含 `action` 的 JSON 对象。

| action | 其他字段 | 结果 |
| --- | --- | --- |
| `checkTmdb`、`checkOmdb` | `key` | `status` 为 `ok`、`warning` 或 `failed`，同时提供 `message` |
| `checkVision` | `config` | `check`、原始可用模型 `models`、推荐以外的视觉候选 `choices` |
| `search`、`candidates` | `key`、`title`、可选 `year` | 前者返回 `best` 和 `results`，后者含原名与简介 |
| `details` | `key`、数字 `id` | `info`、`douban`、`imdb`、`tmdb` |
| `ratings` | `key`、`imdbId` | IMDb、烂番茄与 Metacritic 评分 |
| `filmRatings` | `key`、数字 `id`、可选 `omdbKey` | Web 评分标签，OMDb 不可用时仍保留 TMDB 结果 |
| `places` | `query`、可选 `center`、`citiesOnly` | 地点数组，`center` 为 `{latitude, longitude}` |
| `readTicket` | `config`、`jpegBase64`、`today`、可选 `ocrText` | 已解析的票根草稿 |

Android 异常为 `CoreException.Failure`，读取 `reason`。ArkTS 同步调用捕获 `Error.message`，异步调用捕获被拒绝的 Promise。常用错误有 `InvalidFormat`、`SchemaTooNew(n)`、`DecryptFailed`、`MissingVersion`、`Cancelled`、`Conflict`、`HTTP n`、`MissingKey`、`NoResult` 和 `Unparsable`。

## 备份与导入

`exportJson(records)` 和 `exportCsv(records)` 只接受记录数组。CSV 使用 UTF-8 BOM，支持双引号、逗号和换行，导入识别中英文列名。`exportFullBackup(input, settings)` 接受快照和独立的本机设置。写出的 `yingjian-backup` 版本为 1，schema 为 3 或 4。它省略顶层 `apiKeys`，本机非空 TMDB、OMDb Key 以明文写入 `settings.tmdbKey`、`settings.omdbKey`。请把该文件当作含凭据的备份保管。

1. `parseImport(data, extension)` 接受文件文本和 `json`、`csv` 或空串，空串自动识别。返回 `records`、`dropped`、`isFullBackup`、`posters`、`cinemaCorrections`、`tombstones` 与 `settings`。导入前用这些字段向用户展示范围。
2. `mergeImport(input, parsed, now)` 补充记录，先从本地和导入记录中为缺城市的影院补全唯一已知城市，再按片名、归一化日期、城市、影院和座位判重。同城同场任一侧缺座位时按重复处理。同名异地的场次分别保留。`replacePayload(input, parsed, now)` 替换记录并为被移除的记录补墓碑。两者都保留已有密钥槽，合并海报与影院校正，恢复不与存活 ID 冲突的备份墓碑。结果为 `{payload, settings, added, skipped}`。
3. 若选择恢复设置，将返回的非空设置传给 `applyPreferences(current, imported, hasCustomKey)`。它合并忽略列表、票根别名和各服务商模型。已保存自定义网关密钥且导入地址不同时，保留原地址并返回 `keepGateway: true`。通过 `keyChanges` 写入安全存储，开关开启时也可将该对象传给 `updateApiKeys`。空白备份值不会清除已保存的凭据。

## 查找、资料与片名纠错

| 入口 | 输入及结果 |
| --- | --- |
| `searchLibrary(input, filter)` | 快照和筛选 JSON。按 `filterRecords` 的条件排序，自动带入每场对应的海报片名。返回有序的 `ids` 和至多 6 家影院 `cinemas`，每家含名称 `name`、地区 `region`、场数 `visits` 和最近场次 `id`。同名分店按城市区分。仅有搜索词且没有附加条件时提供影院直达 |
| `titleDesk(input, query)` | `query` 传原始字符串。空查询返回片名组 `titles`、纠错建议 `fixes` 和海报复核 `reviews`。搜索时按最近观影顺序列出至多 60 个片名及场数，各组的 `id` 指向其最早场次 |
| `previewTitleChange(input, titles, target)` | `titles` 为原片名数组的 JSON 文本。返回整理后的目标名 `target`、待改场数 `affected`、已有场数 `existing`、合并后场数 `total`。确认后将目标名交给 `unifyTitles` |
| `filmCard(title, id, details, ratings)` | 传记录片名、TMDB 数字 ID，以及 `serviceRequest` 的 `details` 和 `ratings` 返回文本。无匹配时 ID 传 0，缺失的资料或评分传字符串 `"null"`。结果含基本信息、国家代码、导演、主演、标语、简介、评分及豆瓣、IMDb、TMDB 链接 |

`buildLibrary` 的 `posterCaption` 标出匹配片名和上映年。`posterUpdatedAt` 为 `null` 表示还没有条目，0 表示自动结果，正值为手动选择时间。`poster` 可以为空，手动指定文字海报保留时间戳。

用 [36 场片库](p1/sample.json) 调用 `searchLibrary`，筛选条件 `{"query":"北京 万达","year":2026}` 返回 `{"ids":["p01","p08","p12","p13"],"cinemas":[]}`。详情使用这一组 ID 翻页，编辑后的票面按 ID 从当前片库读取。

## 整理、统计与地图

| 入口 | 输入及结果 |
| --- | --- |
| `recordOptions()` | 拷贝制式、特效厅、币种、近似人民币汇率和七家识票服务商的配置 |
| `resolveBrandsAndFormat(cinema, format, special, date)` | 院线、拷贝、声音与影厅信息，包含颜色及资源名。无特效厅或日期时传空串 |
| `filterRecords(records, filter)` | 记录数组与筛选对象，空筛选用 `{}`。支持 `query`、`year`、`region`、`cinema`、`formatCategory`、`onlyWithPhoto`、`photoIDs`、`posterTitles` 和 `sort`。选中分店时同时传 `cinema` 与 `region`，未填城市传空串，省略地区则适用于全部城市 |
| `computeStats(records, year)` | 年份传 `null` 表示全部。结果含分币种统计、年度与月度趋势、制式分布、影院榜、重看榜、同比和日历数据。影院数与常去榜按城市和影院名统计，依次按场次降序、最近观影日期降序、影院名和城市排列。近似汇率只用于排序 |
| `featured(records, today)` | 输入按日期降序排列，返回最多五个 `{record, label}`。优先当天、待看和纪念日 |
| `buildCleanupReport(input)` | 同城影院合并建议 `cinemaMerges` 带原城市 `region` 和分店范围内的建议 ID，另含片名修正和海报复核 `titles` |
| `cinemaDesk(input, filter)` | 见[影院总览与变更](#影院总览与变更)。返回全库影院、院线、城市、合并建议和筛选结果 |
| `previewCinemaChange(input, edit)` | 预览将更新的场次、目标已有场次和校正迁移。传给 `applyCleanup` 的同一份变更 JSON |
| `applyCleanup(input, action, now)` | 把整理操作应用于快照，联动更新校正或海报 |
| `postersToMatch(input)` | 返回 `{key, title, year}` 任务列表，跨年重看沿用已有匹配 |
| `setPosterMatches(input, patch, manual, now)` | `patch` 的键是 `片名\|年份`，值为 `{id, poster, title, year}` 或 `null`。手动选择打时间戳，自动结果仅补缺 |
| `viewingCities(records)`、`viewingMap(records)` | 前者按城市和影院汇总访问次数与最近日期，后者含按日期倒序排列的每场记录 |
| `matchCinemaLocation(city, cinema, candidates)` | 候选项为 `{name, address, latitude, longitude}`。没有唯一可信结果时返回 JSON 文本 `null` |
| `correctCinemaLocation(input, city, cinema, location, now)` | 以城市、换行和影院名组成键，传 JSON 文本 `null` 恢复自动定位并保留时间戳 |
| `wgs84ToGcj02(latitude, longitude)`、`gcj02ToWgs84(latitude, longitude)` | 纬度在前，经度在后。返回 `{latitude, longitude}` |

筛选排序可取 `dateDesc`、`dateAsc`、`priceDesc`、`priceAsc`、`titleAsc`。整理操作使用如下 JSON 对象。

```json
[
  {"action":"changeCinema","city":"北京","names":["万达影城（CBD店）","万达影城(CBD店)"],"region":"北京","target":"万达影城（CBD店）"},
  {"action":"renameCinemas","city":"香港","names":["百老匯","百老汇影城"],"target":"百老汇"},
  {"action":"setRegion","city":"","cinema":"百老汇","region":"香港"},
  {"action":"renameTitle","old":"花樣年華","target":"花样年华"},
  {"action":"unifyTitles","titles":["雾港来信","雾港 来信"],"target":"雾港来信"},
  {"action":"setPoster","title":"花样年华","match":null},
  {"action":"matchMissing","matches":{"银河漫游|2026":{"id":7401,"poster":"/dawn.png","title":"银河漫游","year":2026}}}
]
```

`renameCinemas` 和 `setRegion` 的 `city` 指原城市，空串只匹配未填城市的记录。省略时仅接受原城市唯一的名称，存在多个可能的原城市时返回 `InvalidFormat`。同时改名和迁移城市用 `changeCinema`。

每次向 `applyCleanup` 传一个对象。跨年度统一换海报用 `setPoster`，按缓存键写入用 `setPosterMatches`。原生自动搜索完成时，将 `matchMissing` 应用到最新快照。它重算仍缺失的片名与最早年份，只写仍有效的结果。用户已手选、改名、删掉的条目均会跳过。请求失败的键不传入 `matches`，只有响应成功且无候选时才传 `null`。

### 影院总览与变更

`cinemaDesk(input, filter)` 使用快照和 JSON 文本。空筛选传 `{}`，`query` 搜影院或城市，`region` 省略表示全部，空串只看没填城市的影院。`chain` 使用 `chains` 对应的 `label`，`sort` 可取 `visits`（默认）、`recent` 或 `name`。

- `venues` 包含影院键 `key`、名称、城市、院线和标志、从新到旧的场次 `ids`、首末观影日期、花费、拷贝制式、特效厅和影厅频次、已保存的 `correction`。键由城市、换行、影院名组成。`buildLibrary` 的 `cinemas` 和 `cinemaCount` 使用相同口径。每项的 `key` 标识分店，`label` 在重名时带城市或「未填城市」，影厅建议 `halls` 仅来自本店。
- 录入时可将分店名称去重。`regionByCinema` 只收录能确定唯一已知城市的名称。遇到同名异地的影院，保留票面或手填城市，缺失时留空。
- `specials`、`formats`、`halls` 按原始 `label` 计数，`count` 为场次数。展示时用 `logo`、`tint` 和 `caption`，`caption` 为 `null` 时显示原名，空串表示只画标志。`sounds` 依次给出每个独立音效的 `logo` 和 `tint`。例如 `IMAX GT` 显示 IMAX 标志和「GT 激光」，`CINITY LED 2D` 用组合标志和「2D」。
- `count`、`chainCount` 和 `cities` 的到访统计忽略未知影院。`cities` 含 `name`、`visits`、`keys` 和可空的 `center`。`unassigned` 为未填城市的影院数。`chains` 随城市筛选变化。
- `groups` 每组返回 `label`、总场次 `visits` 和已排序的影院 `keys`。选「全部城市」时，所有匹配的影院跨城市统一排序，筛选院线后也一样。未填城市的影院参与排序，缺影院名的记录单列在末尾的「没填影院」组。空组省略。
- `proposals` 按城市列出候选名称、来源和稳定的 `id`。忽略建议存入设置 `ignoredCinemaMerges`。

`changeCinema` 用 `city` 和 `names` 指定原城市和要改的影院，用 `region` 和 `target` 指定新城市和保留名称。`previewCinemaChange` 返回 `key`、`region`、`target`、待改 `ids`、目标已有场次数 `existing`、合并后总数 `total`。`movesLocation` 说明源影院有校正，`keepsLocation` 说明目标已有校正。只在用户确认且有改动时调用 `applyCleanup`。源键留下带时间戳的清除记录，目标已有的校正优先保留。

详见[四城坐标与同步复测](p1.5/README.md)。自动匹配缓存在宿主，只有手动校正和恢复自动匹配写入快照。

## 票根识别

1. 宿主提取文字框，按左上角像素坐标传入 `parseTicketOcr(lines, regions, today)`。`lines` 为 `[{text, x, y, width, height}]`，`regions` 为已知城市名称数组，`today` 为本机 `YYYY-MM-DD` 或 `YYYY.MM.DD`。结果为 `{rows, fullText, draft}`。手机端从行框的 `y` 减去首行上沿，去掉纸票外的上方留白。码框仍在整张正向图片上定位。
2. 云端识票前由宿主遮盖票码、压缩 JPEG。`buildVlmRequest(config, jpegBase64, ocrText, today)` 接受不带 data URL 前缀的图片。`config` 示例为 `{"provider":"custom","baseURL":"https://example.org/v1","apiKey":"demo","model":"demo-vl"}`。服务商 ID 为 `deepseek`、`moonshot`、`qwen`、`ark`、`gemini`、`openai`、`custom`。
3. 通过 `serviceRequest` 的 `readTicket` 操作发送请求，可自动处理部分模型的温度限制。宿主自行发送时，用 `parseVlmResponse(response)` 解析完整的聊天响应，或用 `parseTicketDraft(content)` 解析模型文本，支持带说明与代码围栏的 JSON。
4. `resolveTicketDraft(localDraft, cloudDraft, records, aliases)` 合并本机与云端草稿，再用历史名称和别名校正。缺少任一草稿时传 JSON 字符串 `"null"`，初次使用的别名表为 `"{}"`。`records` 传记录数组。只有云端读出了有效内容才优先用它，缺少的片名、日期、影院可由本机补入。
5. 表单使用 `fields` 中的非空值更新草稿。用户选择「补全那条」时，暂存新增草稿，读取原记录并应用 `completion.fields`。保存时沿用 `completion.original.id`，允许切回新增。用户确认并成功写入记录后调用 `learnTicketAliases(aliases, recognized, saved)`，其中 `saved` 是实际保存的记录。

| 核对结果 | 语义 |
| --- | --- |
| `source`、`recognized`、`draft` | `local` 或 `cloud`、历史纠正前的识别值、纠正后的票面 |
| `fields`、`doubtful` | 表单值和待核对字段名。地区为 `region`，票价为 `priceText`，和 `currency` 一起使用。默认 2D 不作为自动填写项 |
| `cinemaNote`、`rememberedSpecial`、`region` | 影院原名或建议、是否带出历史特效厅、建议地区。票面城市优先。票面上的影院简称按城市记忆，影厅纠错和特效厅按分店记忆 |
| `completion`、`rewatch` | 排除已知城市不同的记录后，优先同片同日，再找同片同月缺日记录。无匹配时 `completion` 为 `null`，`rewatch` 表示同名片已有场数 |

可独立使用 `groundTicketDraft(draft, records, aliases)` 做历史名称校正，`applyTicketDraft(draft, record, region, fillingGaps)` 返回修改后记录和变更字段。见[识票与原图留档](p1.4/README.md)。

