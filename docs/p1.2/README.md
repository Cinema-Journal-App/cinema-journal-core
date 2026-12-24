# 影见 · P1.2 备份与同步

**Android 和 HarmonyOS NEXT 0.1.2（2）可以从同一份影见备份恢复片库，通过 WebDAV 与 iOS 和 Web 交替编辑。** 片库仍在本机，新增、编辑、删除、撤销和文件导入导出均可离线使用。

[Android 工程](https://github.com/Cinema-Journal-App/cinema-journal-android) · [鸿蒙工程](https://github.com/Cinema-Journal-App/cinema-journal-arkui) · [设备交换样本](../../fixtures/device_exchange/) · [基准与互通测试](../interop.md) · [P1 验收场景](../p1/acceptance.md)

## 从已有片库开始

打开「更多 → 设置 → 导入备份 / JSON / CSV」。确认文件类型、有效场次、跳过条数、海报、影院校正和删除标记。合并按片名、日期、影院和座位去重，保留已有记录。替换需二次确认，新增的删除标记会在下次同步时传到其他设备。完整备份中的非空 TMDB 和 OMDb Key 随设置恢复。已有自定义识票 Key 时保留本机网关。

| 文件 | 内容 | 建议用途 |
| --- | --- | --- |
| 完整备份 | `yingjian-backup` v1，schema 3 或 4。场次、海报匹配、删除标记、影院校正、外观、布局、识票偏好、别名和忽略项。已配置的 TMDB / OMDb Key 以明文写在 `settings` | 换机或留档。备份未加密，请保存在可信位置 |
| JSON | 场次记录数组 | 仅迁移记录 |
| CSV | 带 UTF-8 BOM 的表格，支持中英文表头、引号、逗号和多行备注 | 表格软件编辑或核对 |
| 网盘快照 | `movie-tracker/snapshot.json.enc`，加密内容按需使用 schema 3、4 或 5 | 多台设备持续同步。开启 Key 同步后，电影资料服务 Key 可以随加密快照同步 |

完整备份没有顶层 `apiKeys`。同步密码、端到端口令、识票服务 Key 和票根原图不随备份导出。首次使用可选择[两场合成备份](../../fixtures/device_exchange/android.backup.json)体验，样本中的服务 Key 只供测试。

## 设置与同步

- 空片库点「设置同步」，也可以长按首页同步按钮。填写 WebDAV 目录地址、用户名、应用密码和端到端口令。目录使用 HTTPS，本机回环地址可用 HTTP 做联调。每台设备使用相同的同步口令，遗失后无法解密已有网盘快照。
- 点「立即同步」保存并运行，或先保存，回首页轻点同步按钮、在列表顶部下拉。首页圆点代表有待同步改动，点错误标记可查看原因和上次成功时间。
- 自动同步与 Key 同步默认关闭。自动同步开启后，启动和回前台拉取至少间隔 60 秒，本机修改后等待 5 秒再上传。一次只执行一轮。网络请求期间可以编辑，回包与当时最新的本机片库合并，尚未上传的修改继续等待下一轮。
- 无可用 ETag 时只读，需上传则提示并保留本机更改。创建使用 `If-None-Match: *`，更新按服务器版本使用 `If-Match`。遇到 412 会重新拉取、合并，最多进行三轮。连续冲突、口令错误、版本过新和凭据错误各有对应提示。
- 切换账号保留本机记录，原连接在写入前检查取消状态，旧响应不会覆盖新账号。关闭 Key 同步时不接收远端 Key，也不覆盖远端槽位。开启后主动清空会传到其他设备。切账号或重新开启时从本机值重建槽位。
- 另一台设备删除了正在编辑的场次时，表单保留草稿并显示提示。选择「添加」会另存为新场次，原 ID 保持删除状态。

Android 使用 Tink 与 [Android Keystore](https://developer.android.com/privacy-and-security/keystore) 保护凭据，通过[系统文件选择器](https://developer.android.com/training/data-storage/shared/documents-files)读取和另存。鸿蒙将凭据分槽保存到 [Asset Store Kit](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/asset-js-add)，文件交给 [DocumentViewPicker](https://developer.huawei.com/consumer/cn/doc/harmonyos-references/js-apis-file-picker)。两端的 `snapshot.json` 只在 `localTMDB`、`localOMDb` 保存时间和主动清空标记。保存片库失败会恢复之前的设置与凭据，用户可以重试。

## 四端交换实测

iOS 界面参照 `8f732e6`。数据交换在隔离目录使用 `MovieTrackerCore@6d2dc9a` 和 `movie-tracker@de86547`。设备样本来自 Android API 36 ARM64 和鸿蒙 Mate 90 Pro API 26 ARM64 模拟器。测试网盘只监听本机。全部数据和账号均为合成样本。

| 步骤 | 结果 |
| --- | --- |
| iOS → Android → 鸿蒙 | 从系统下载目录选择 iOS 完整备份。Android 恢复、重启、另存。鸿蒙从系统选择器合并 Android 文件，重启后另存。两份备份包含 2 场、2 条海报匹配（含空匹配）、1 条影院校正、1 条删除标记。偏好和影片服务 Key 相同。合并导入为新增记录写入本机时间 |
| Android → 鸿蒙 → Android | 首次创建遇到 412 后重读，成功创建加密快照。鸿蒙空库拉取，将《沙丘2》从 `2024.03.08` 改为 `2024.03.?`。Android 拉回相同日期 |
| 两端 → iOS → Web → 两端 | Swift 和 Vitest 各自读取两端文件与密文。Swift 给《沙丘2》写备注，Web 合并后给《花样年华》写备注。双端读取 Web 密文后，记录、海报、影院校正、删除标记和 Key 元数据一致 |
| 删除与撤销 | 鸿蒙删除《花样年华》并上传，Android 拉取后剩 1 场、2 条删除标记。撤销后再同步，原 ID 恢复，更新时间晚于删除时间。最终两端均为 2 场、1 条删除标记 |
| 同步中录入与断网 | 阻塞 GET 后本机继续新增，第二轮补传。断开网盘后看到连接失败提示，恢复并重试成功。写入失败、弱 ETag、口令错误、切账号、连续 412 和远端删除编辑中场次均有回归用例 |

## 复测

三个工程保持同级。设备命令只写隔离的测试包。先按两端 README 准备 SDK，启动模拟器，设置 `OHOS_DEVICE`。在 `yingjian-core` 目录执行

```sh
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
scripts/test-interop.sh
(cd ../yingjian-android && scripts/build.sh :app:assembleDebug :app:assembleRelease :app:lintDebug :app:connectedUitestAndroidTest)
(cd ../yingjian-harmony && scripts/build.sh && scripts/test-ui.sh && scripts/test-ui.sh --data)
```

`scripts/test-interop.sh` 需要两个原版 Git 仓库，路径可用 `IOS_REPO` 和 `WEB_REPO` 指定。`scripts/test-interop.sh --devices` 单独选取 Swift 的互通用例，随后执行 Web 测试和 Rust 回读。[设备向量](../../fixtures/device_exchange/) 由原生应用实际输出，测试口令为 `journal-test`。`deleted.snapshot.json.enc` 与 `restored.snapshot.json.enc` 分别对应跨端删除和撤销。Rust 测试将这两个版本放入条件写入流程，校验 412 重读保留本机新增记录。

要让两个模拟器连接同一份本机快照，在空目录启动 `python3 scripts/device_dav.py target/device-dav --conflicts 1`。Android 执行 `adb reverse tcp:19764 tcp:19764`，鸿蒙执行 `hdc -t "$OHOS_DEVICE" rport tcp:19764 tcp:19764`。两端填写 `http://127.0.0.1:19764/dav`、用户名 `u`、应用密码 `p` 和口令 `journal-test`。控制台按回车可查看请求与状态码，输入 `quit` 结束。完成后分别执行 `adb reverse --remove tcp:19764` 和 `hdc -t "$OHOS_DEVICE" fport rm tcp:19764 tcp:19764` 关闭转发。

| 测试 | 结果 |
| --- | --- |
| Rust | 60 项通过。格式检查、全目标 Clippy 通过 |
| iOS / Web | Swift Testing 140 项、Vitest 168 项通过 |
| Android | 19 项设备测试通过，含 7 项片库、6 项数据与 6 项同步测试 |
| HarmonyOS NEXT | 8 项离线片库、7 项数据与同步 UiTest 通过 |
| 构建 | Android 和鸿蒙 Debug、Release 构建成功。交付的 APK / HAP 均包含 arm64-v8a、x86_64 两种 ABI。三份源码及预编译绑定在独立目录重新构建通过 |

## 已知限制

- 设备实测使用模拟器。本轮使用本机 WebDAV 和模型目录，没有使用公网网盘或真实服务 Key。硬件密钥库、各家服务的真实授权与真机输入法仍需实机复核。
- 鸿蒙系统选择器在主应用实测。专项自动化在单独的应用沙箱使用 ArkUI 输入控制器和文件样本。鸿蒙 HAP 未签名，用于模拟器，真机需开发签名。Android APK 使用调试签名。
- Android Lint 为 0 错误、13 项提示，涉及 SDK、依赖版本、系统备份规则和启动图标外形。鸿蒙 ArkTS 静态检查为 0 错误、1 项网络权限提示。主模块和 HAP 均声明 `ohos.permission.INTERNET`。
- 本期提供识票服务、模型和 Key 设置。票根图片识别与原图留档按 [P1.4](../p1/README.md) 接入。
