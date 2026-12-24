# 页面与交互

[开发方案](README.md) · [工程与接口](engineering.md) · [双端验收](acceptance.md)

首页承载日常浏览和快速记录。详情以场次 ID 连接搜索、影院、统计与放映。两端沿用相同的信息顺序和默认值，触控区、系统栏、弹层和返回动作各自适配。

## 01　首页与时间轴 · P1.1

对照 [ContentView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/ContentView.swift)、[HomeView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/HomeView.swift)、[HomeFeed](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/HomeFeed.swift)、[TimeScrubber](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/TimeScrubber.swift) 和 [HeroCarousel](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/HeroCarousel.swift)。

| 状态或入口 | 显示与操作 |
| --- | --- |
| 启动 | 先还原本地数据。读取失败保留原文件并提供重试，版本过新提示升级。只有确认片库为空才能显示空态 |
| 空片库 | 「还没有观影记录」下提供「新增记录」「设置同步」，顶栏保留同步和更多，设置内可从文件恢复 |
| 有记录 | 左上统计，右上搜索、同步、更多。首次用海报墙，更多里切换票根卡片，选择全部放映、随机放映、统计或设置。布局选择只保存在本机 |
| 刊头 | 「影见」和 CINEMA JOURNAL。场次总数进片名纠错，去过的影院数进影院总览，城市数进观影地图。先排除空白和问号影院，再统计不同影院和非空地区 |
| 同步 | 未配置时打开设置。已配置时轻点或下拉同步，长按看状态和设置。进行中显示进度，错误可点开查看 |
| 新增 | 右下悬浮按钮，直径 56。轻点打开新增，长按选择从相册识票、扫描纸质票或手动录入。表单内也保留相同入口 |

**推荐区。** 轮播最多 5 项，优先今日和未来待看（最近的一场标「下一场」），再按往年同日、邻近日期、同月、备注、初次与随机候选补齐。当天同一批次保持顺序，手动换一批或跨日再算。7 秒轮播，触摸或减少动态效果时暂停。宽屏把序号与年内序号移到右上。点卡片进对应场次。

**年份与滚动。** 年份取观影日期，年内按日期降序、同日按片名升序。年头显示年份、场数、花费和当年放映。把年头和内容行放进同一个虚拟列表，年头按年份、行按首条 ID 定位。年头与内容行合计超过 12 行时启用右侧时间轴。拖动定位最近的可用月份，最新端回刊头，其他年份的首月对齐年头，底端能到最早一年。底部预留约 104，避开新增按钮。重排列数前记住可见场次 ID。长按卡片可编辑、从这部开始当年放映或删除。

### 布局尺寸

下面是 iOS 点值与拟用的自适应规则。安卓按可用 dp，鸿蒙按可用 vp。宽度扣除系统安全边距，网格横向内边距各 16，刊头和年头在窄窗用 20、宽窗用 24。600 起切换宽版控件，详情在 768 起并排。阈值按可用窗口判断，可在真机首轮复核。

| 区域 | 窄窗 | 宽窗 |
| --- | --- | --- |
| 刊头与轮播 | 标题、计数上下两行。轮播高 214，圆角 22 | 标题和计数同一行。轮播高 320，圆角 24 |
| 海报墙 | 最小列宽 104，列距 14，行距 22 | 最小列宽 150，列距 18，行距 22 |
| 票根卡片 | 单列，高 180，行距 18 | 最小列宽 380，高 196，列距与行距 18 |
| 详情 | 海报宽 210，片名与票根依次向下 | 海报宽 320，间隔 48，信息区最大 520，整体最大 1000。空间不足时恢复上下排列 |
| 核对票根 | 表单内缩略图，点开放大，可边看边填 | 原图在左，宽度为窗口的 42%，上限 440，表单在右。两侧可独立操作 |

列数用 `max(1, floor((内容宽 + 列距) / (最小列宽 + 列距)))`。360 宽海报墙排 2 列，402 宽排 3 列，834 宽排 4 列或 2 列票根。大字号优先保证片名、日期、场所可读，减少列数或增加卡片高度。

### 共用视觉组件

- [文字海报](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Design/PosterArt.swift) 维持 2∶3。片名去空白后为 1–6 个汉字或数字时竖排，色相取片名票号对 360 的余数。图下用一行显示片名，下一行优先保留短日期，制式超长时滚动。未配置海报、无匹配、加载中和断网都能读到片名。列表优先 w342，详情优先 w500，小图可过渡到大图。
- [横票](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Design/TicketCard.swift) 左侧海报宽约为高度的三分之二，票尾宽约为高度的 34%，缺口半径 9，圆角 16，撕线实段 4、空段 5。[竖票](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Design/Ticket.swift) 的票尾高 100，圆角 20。票号由场次 ID 生成，保留前导零。装饰条码与真实票根的取票码独立。
- [徽标](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Design/Badges.swift) 将院线、影厅、拷贝和 2D / 3D 分开展示。以观影日期选择万达和杜比的新旧图，缺少图形的品牌使用文字。未来场次标「待看」。

## 02　场次详情与返回 · P1.1 / P1.6

对照 [MovieDetailView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/MovieDetailView.swift)、[TicketTransition](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Design/TicketTransition.swift)、[FilmInfoSection](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/FilmInfoSection.swift)。

1. 点开时保存来源、当前 ID 和这次浏览的有序 ID。首页用全库，影院用该影院，搜索和重看榜使用各自的结果。页内始终按 ID 取最新内容。编辑日期后保留原页位，记录消失时跳过已删除项，集合为空就退出。
2. 背景铺模糊海报，顶部放返回、页码、放映、分享和编辑。票面展示片名、日期、影院与地区、影厅与座位、制式、票价、备注。下方按可用性展示留档原图、影片资料、评分和删除。海报可进入更换流程。
3. 横滑切换场次，竖向滚动内容。在滚动顶部下拉才接管退出，系统返回与手势走同一出口。回到当前页对应的卡片。来源已不可见时淡出，避免跳回打开时的旧卡片。
4. 海报墙用共享元素，横票过渡到竖票时呈现撕开与展开。iOS 入场参考约 610 / 680 ms，返回约 450 ms，回退淡变约 270 ms。先交付可中断的基本转场，再调动效。减少动态效果时禁用大幅位移和翻转。
5. 删除先确认并收起详情，再移除记录。6 秒内可撤销最近一条，撤销恢复原 ID、解除墓碑并使更新时间晚于删除时间。撤销过期、关闭提示或被下一条删除替换后，再清理对应照片。

## 03　新增、编辑与补全 · P1.1 / P1.4

对照 [RecordFormView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/RecordFormView.swift)、[Library](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/Library.swift) 和 [TicketImageViewer](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/TicketImageViewer.swift)。

| 字段 | 规则与操作 |
| --- | --- |
| 片名与日期 | 去空白后的片名为唯一必填项。默认今天。选择「只记得是哪个月」保存为 `YYYY.MM.?`，日期控件的占位日不得进入日历 |
| 影院、影厅、座位、地区 | 历史高频建议最多 8 个，影厅随影院变化，地区可从历史带出。编辑排除本条自学习，用户可手动覆盖 |
| 特效厅与制式 | 厅型和拷贝分开填写。提供现有候选也可自由输入。普通拷贝默认 2D |
| 票价、币种、备注 | 票价留空为未知，0 为免费。处理全角数字和常见小数分隔符，选项沿用 8 币种，默认 CNY。备注支持多行 |
| 保存 | 新 ID 用小写 UUID，年份由日期派生。编辑无变化保留原时间。新增可「保存并记下一张」，成功后清空表单，保留上一张的成功反馈 |

**重复与补全。** 手填同片同日给出「返回修改」和「仍要添加」。识票先找精确匹配，再找同月缺日的记录。「补全那条」只填缺项，保留已有值和 ID，「改成新增」恢复识票草稿。更换、移除或留档原图随保存生效。记录已保存但照片写入失败时，允许只重试原图或跳过，不重复新增。

## 04　设置、同步与备份 · P1.2

对照 [SettingsView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/SettingsView.swift)、[SyncSettingsView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/SyncSettingsView.swift) 和 [AppBackupBridge](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/AppBackupBridge.swift)。

设置按同步、数据备份与导入、识别电影票、海报、评分、外观、关于排列。同步设置含地址、用户名、应用密码、端到端口令和两个默认关闭的开关。服务器密码和端到端口令分别填写，提示口令遗失无法解密。保存后可手动同步。状态区区分上次成功、只读、凭据无效、口令或数据错误、版本过新和网络失败。切换账号保留本机片库，停止旧连接写入。

文件导入先显示类型、有效和跳过条数。合并保留本机数据，替换须明确范围并确认。完整备份另提示设置与密钥范围，允许取消。提供完整备份、仅记录 JSON、带 BOM 的 CSV，另列本机票根留档用量。外观支持跟随系统、浅色、深色，弹层随主窗口立即切换。关于页显示记录数和版本。

## 05　查找、资料与纠错 · P1.3

对照 [SearchResultsView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/SearchResultsView.swift)、[PosterPickerSheet](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/PosterPickerSheet.swift) 和 [TitleFixView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/TitleFixView.swift)。

- 打开搜索自动聚焦，未输入时提供候选。空格分词同时命中，可跨片名、影院、城市、制式、备注等字段。叠加年份、地区、制式与特效厅、影院。有留档时再显示「有原图」条件。纯文本匹配时可直接进影院。
- 排序提供最新、最早、票价从高到低、票价从低到高、片名 A–Z。结果共享首页布局偏好，可切换。零结果时提供重置。详情返回后保留原查询、滚动位置和筛选条件。
- 海报支持自动匹配、手动搜索和换图。资料展示 TMDB 影片详情及可用的 IMDb、烂番茄、Metacritic 评分与豆瓣跳转。资料请求失败仍可看票、编辑和重试。
- 片名纠错按可疑组确认，支持统一名称、手动改名、重选海报、忽略和恢复。确认前展示涉及场数及合并后数量，改名时一起迁移海报关联。

## 06　识票与核对 · P1.4

对照 [TicketScanner](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/TicketScanner.swift)、[VisionSettingsView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/VisionSettingsView.swift) 和 [TicketRecognizer](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Store/TicketRecognizer.swift)。

相册、相机、粘贴和系统分享进入同一核对流程。单张分享在冷启动和运行中都能接收。已有表单时排队，当前任务完成或取消再处理下一张。识别过程可取消。局部标记机器填写、待核对、票面原名及历史影院建议，允许「用票上的」。用户确认保存才学习别名。

默认本机识别，云端由用户选择服务商、填写密钥并选择或手输模型。自定义服务另填地址，检查成功后区分推荐模型与账号可用模型。上传前遮盖票码，遮盖失败或云端不可用时保留本机结果，说明原因。原图支持缩放和拖动，留档开关默认开启，明确只存本机。无识别结果或拒绝权限时可直接手填。

## 07　影院与观影地图 · P1.5

对照 [CinemaOverviewView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/CinemaOverviewView.swift)、[CinemaDetailView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/CinemaDetailView.swift)、[CinemaMergeView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/CinemaMergeView.swift)、[ViewingMapView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/ViewingMapView.swift) 和 [CinemaLocationSheet](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/CinemaLocationSheet.swift)。

- 总览默认按城市看，可按到访次数、最近去过、名称排序，显示常去影院和待确认项。详情呈现首次与最近、花费、常看厅型与制式、历史场次、所在城市和定位入口。缺少地区时可批量补齐。
- 合并先选保留名称或手输新名，再显示受影响的场次。支持忽略与恢复。改名、改城市连带迁移影院校正。影院和城市分别参与匹配，跨城同名分店不得自动合并。
- 地图先显示按城市聚合的场次气泡。选中城市再找影院，点标记与列表相互定位。底部面板在收起（68 加底部安全区）、中间（约 46%）、展开之间切换，展开后优先滚动列表。查看观影足迹无需当前位置权限。
- 自动候选不可靠时可选择地址、手动落点或恢复自动匹配。地图不可用仍可看城市、影院和场次列表。网络恢复后再发起定位。

## 08　统计、分享与放映 · P1.6

对照 [StatsView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/StatsView.swift)、[SharePreviewSheet](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/SharePreviewSheet.swift)、[ShareCards](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Design/ShareCards.swift) 和 [ScreeningView](https://github.com/Cinema-Journal-App/cinema-journal-swiftui/blob/8f732e6f91d0eba492a2eb9c37c7ac5aa3b36e41/YingJian/Views/ScreeningView.swift)。

| 页面 | 必须保留的体验 |
| --- | --- |
| 全部统计 | 年份标签与横滑联动。分开显示场次、影片、影院和城市，按币种显示合计、计价场次和均价。趋势可切场次与人民币花费，含制式、影院榜、历年月份分布和重看榜。影院、重看片名可下钻 |
| 某年统计 | 年度同比、最常观影月份与日历热力图。点具体日期查看场次，只有月份的记录不进具体日期。可进入该年报告 |
| 分享预览 | 单票竖版、横版，年度报告可选年份。各有纸色与暗色，独立于应用外观。年报最多取 8 张去重海报。预览、保存、系统分享复用同一份渲染结果 |
| 放映 | 全部、随机、某年、从当前场次进入。暗场、侧面透视、倒影、中央翻票。滑动或点侧票切换，进度条可拖动，可随机和暂停。6 秒自动切换，翻面和拖动期间暂停。约 3.5 秒隐藏控件。仅前台放映保持常亮，支持键盘和系统返回 |
