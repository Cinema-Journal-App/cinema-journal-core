# 鸿蒙真机复测

在 HarmonyOS 6.1.0（API 23）及以上的 ARM64 手机或平板上执行。测试素材来自[36 场片库](../p1/sample.json)、[合成票](../../fixtures/tickets/)和[双端内测备份](../../fixtures/device_exchange/)。相机测试可用另一台屏幕展示合成票。

## 准备设备与签名

安装 DevEco Studio 及项目使用的 HarmonyOS SDK，在设备开启开发者模式和 USB 调试，连接电脑后在设备确认调试授权。下列命令从 `yingjian-harmony` 目录执行，三个仓库在同一父目录。

```sh
studio="${DEVECO_CLI_STUDIO_PATH:-/Applications/DevEco-Studio.app}/Contents"
export PATH="$studio/sdk/default/openharmony/toolchains:$studio/tools/ohpm/bin:$studio/tools/node/bin:$PATH"
devecocli device list
export OHOS_DEVICE='替换为本机显示的真机序列号'
hdc -t "$OHOS_DEVICE" shell bm dump -a | grep 'app.yingjian.arkui'
scripts/build.sh --build-mode release
```

选择没有个人片库的测试设备。如果已有 `app.yingjian.arkui`，保留现有应用，在工程副本中为测试设置独立的 Bundle Name，再为该包申请签名。测试华为地图时，先在 AppGallery Connect 为实际测试包名对应的应用[开通地图服务](https://developer.huawei.com/consumer/cn/doc/harmonyos-guides/map-config-agc)，再生成调试 Profile。

在 DevEco Studio 打开工程，在项目的 Signing Configs 中登录有权限的华为开发者账号，选中测试设备，为当前包名配置开发证书和包含该设备的 Profile。已有对应材料可直接选择。调试签名只供登记过的设备内测。证书、口令、Profile 与含本机签名配置的工程文件留在本机。

在 Studio 中选择 Release 构建模式，构建签名 HAP。确认产物属于目标包名，再安装。命令中的 `bundle` 跟随实际包名修改。

```sh
bundle=app.yingjian.arkui
hap="$PWD/entry/build/default/outputs/default/entry-default-signed.hap"
devecocli device app install --device "$OHOS_DEVICE" "$hap"
hdc -t "$OHOS_DEVICE" shell aa start -a EntryAbility -b "$bundle"
```

## 从旧备份到重启

内测压缩包的 `samples` 目录含 `ios-v1.json` 和 `web-v1.json`，都取自[旧版完整备份](../../fixtures/backup_transfer_cases.json)。

1. 经系统文件管理器导入 `web-v1.json`。确认仅一场《流浪地球 2 🎬》，将场次改成「只记得是哪个月」，保存为 `2026.01.?`。在设置里确认票根卡片、跟随系统和两个影片服务 Key 的已配置状态。
2. 使用专用 WebDAV 目录。两端填相同地址、账号和加密口令，关闭自动同步和 Key 同步。断网后点同步，确认有未上传修改，杀进程重开后片库仍可读。恢复网络，在 Android 导入 `ios-v1.json`，给《花样年华》填 65 港币后同步。鸿蒙同步后再从 Android 拉取，双方应有 3 场、3 条海报、2 条校正、1 条删除标记。
3. 强制停止再打开，两端分别导出完整备份。与 [鸿蒙导出样本](../../fixtures/device_exchange/harmony.release.json)对照。除编辑时间与导出时间外，核对记录内容、未知日期、币种、墓碑、海报空匹配和校正。同步口令不进入备份。两个服务 Key 只出现在 `settings`，测试结束清理含明文测试 Key 的文件。
4. 从场次详情分享竖票，确认系统面板可预览。选一个自有的离线接收应用，查看完整 PNG。再从统计选 2026 年，保存年度长图到相册，核对最底部票尾。

## 设备能力

| 项目 | 实际操作与预期 |
| --- | --- |
| 相机、相册、扫码与 OCR | 首次授权和取消都应回到原草稿。拍摄 `camera.jpg`，从相册选 `turned.jpg`，再分享 `month.jpg`。检查文字行的方向、日期、座位、金额及影院别名。首张样票应为「示例影城（测试广场店）」，修正误读后再导入一次确认别名。断网使用本机规则。用测试服务验证云端照片的票码已遮盖。 |
| 密钥 | 使用测试账号保存配置，锁屏、解锁、退出再进，确认可手动同步。更换口令后旧数据仍可读，改回正确口令再拉取。开启 Key 同步、主动清空和切换账号时分别核对远端。 |
| 地图 | 在有 Map Kit 资质的签名包上导入 36 场，从「8 座城市」进入。联网查看街道、同名异地分店和手动落点，断网保留列表与离线图。分别确认北京、香港、台北、东京的坐标。 |
| 折叠和分屏 | 在《雾港来信》编辑页勾选只记月份，折叠、展开、横放、进入分屏再退出，草稿保留。试用系统键盘、切换大字号和深色，再从年份标题选 7 月，打开第 9 场。 |
| 屏幕朗读 | 依次聚焦年份、月份、场次、返回和分享。第 9 场应播报日期与票价未记录，第 11 场读作 0 元。确认首页推荐不自动切换，放映可用按钮暂停、前进、后退、翻面。 |

## 性能采样

在主工程先构建独立的测量工程，再用 Studio 打开 `build/benchmark`。为 `app.yingjian.arkui.benchmark` 单独配置真机签名，按 Release 构建。测量脚本会安装这个包，写入两组合成片库，结束后卸载。若设备已有同名包，脚本会停止。测量期间保持前台亮屏。

```sh
python3 scripts/test-project.py benchmark --release
# 在 Studio 为 build/benchmark 配置签名并重新构建后执行
python3 scripts/measure.py \
  --hap build/benchmark/entry/build/default/outputs/default/entry-default-signed.hap \
  --output build/device-results.json
```

确认输出有型号、系统 API、1,000 和 5,000 场两组数据。每组包含三次冷启动、两种布局各六次滚动、切换布局、五次「北京 万达」搜索及 2026 年报。搜索结果应为 251 和 1,251 场。记录刷新率、首屏和筛选中位数、窗口帧间隔和 PSS 峰值。用 5,000 场片库连续生成深浅两种年报，返回首页后再看内存是否回落。模拟器单次生成时的进程 PSS 峰值为 421.4 MiB。若系统限制读取测量应用的 HiLog，使用 DevEco Studio 连接同一个包查看 `YJBench` 的输出。记录读屏、相机、定位、相册和签名服务的实际结果及设备系统版本。
