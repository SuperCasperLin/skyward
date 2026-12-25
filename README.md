# Skyward for Xiaomi 13 Pro（nuwa）& Xiaomi 9（cepheus）

[English](#english) | 简体中文

基于 [kirklin/skyward](https://github.com/kirklin/skyward) 的第三方移植，让这些机器的
recovery 变成**原生支持 data 解密**的 Skyward。两个机型各走一条分支，版本号互不影响：

| 机型 | 分支 | 当前版本 | 状态 |
|---|---|---|---|
| 小米 13 Pro（`nuwa`） | `master` | `SW-v0.2.0-nuwa-v0.2.4` | **完整可用**：解密 / Wi-Fi / 备份 / AOD / 锁屏全验证 |
| 小米 9（`cepheus`） | `cepheus` | `SW-v0.2.0-cepheus-v0.1.0`（工程中） | UI / 触摸 / AOD / 锁屏 / 解密 / 文件管理 / MTP / 备份 / 卡刷包安装 / Wi-Fi（`wlan0`）/ 震动全部真机验证 ✓（同版本优化，尚未发版） |

<p>
  <img src="docs/images/decrypt-dark.png" width="24%" alt="解密 data">
  <img src="docs/images/settings-light.png" width="24%" alt="设置">
  <img src="docs/images/aod.png" width="24%" alt="息屏显示">
  <img src="docs/images/lock.png" width="24%" alt="锁屏">
  <img src="docs/images/lock-dark.png" width="24%" alt="深色锁屏">
  <img src="docs/images/lock-charging.png" width="24%" alt="充电中的锁屏">
  <img src="docs/images/lock-low.png" width="24%" alt="低电量的锁屏">
  <img src="docs/images/lock-code.png" width="24%" alt="锁屏密码键盘">
  <img src="docs/images/lock-code-empty.png" width="24%" alt="未输入时的锁屏键盘">
  <img src="docs/images/lock-ink.png" width="24%" alt="锁屏文字">
  <img src="docs/images/keys-caps.png" width="24%" alt="大写锁定">
</p>

| | |
|---|---|
| 当前版本 | `SW-v0.2.0-nuwa-v0.2.4`（上游基线 v0.2.0，本移植第 6 版） |
| 适用机型 | 小米 13 Pro（`nuwa`），已验证 OS3.0.312.0.WMBCNXM / Android 16 / SDK 36 |
| 系统要求 | 已解锁 Bootloader；A/B 分区；独立 `recovery` 分区 |
| 移植 | Casper Lin |
| 许可 | GPL-3.0（与上游一致） |
| 更新日志 | [CHANGELOG.md](CHANGELOG.md) |
| 新机型适配 | [docs/PORTING.md](docs/PORTING.md)（交接文档：改动清单、配置采集、验收步骤） |

## 这是什么

Skyward 是从零用 Rust 写的第三方 recovery，做法很特别：**不自己驱动硬件，而是借用原厂
recovery 镜像当底座**——保留原厂的 init、adbd、SELinux 策略和硬件相关的 `.so`，只把
`system/bin/recovery` 这一个二进制换成 Skyward 自己的用户态程序，再把页面、安装、备份、
文件管理这些"前端"全部重写。

好处是显示、触摸、存储这些容易出问题的底层全部沿用原厂实现，稳定性和原厂 recovery 一致；
代价是功能边界受原厂底座能力约束（例如能否解密 data，取决于有没有把厂商的 TEE 服务链拉起来）。

本仓库做的是**移植**：为每个机型补齐配置、把 TEE 服务链拉起来、并补上几个上游没有的小功能。
nuwa 的改动清单见下；cepheus 的见 [小米 9（cepheus）](#小米-9cepheus) 一节。

## 本移植相对上游做了什么

| 改动 | 内容 | 位置 |
|---|---|---|
| **TEE 服务链** | 服务从上游的 3 个补到 8 个：新增 `qseecomd`、`keymint-service-qti`、`hwservicemanager`、`gatekeeper@1.0-service-qti`、`boot@1.2-service`。这是 data 能解密的前提——缺一个，KeyMint 就走不到 TEE | `devices/nuwa.toml` |
| **EFS 备份** | `[backup].efs` 列出 5 个分区：`modemst1`、`modemst2`、`fsg`（IMEI 所在）、`fsc`、`persist` | 同上 |
| **日志导出** | `[wipe].logs`，让「导出日志」能选内部分区 | 同上 |
| **息屏显示 AOD** | 屏幕熄灭后以 2% 背光显示时间、日期、电量，每分钟换一个位置防烧屏，轻触唤醒。电量与锁屏是同一行：电池图标 + 百分比，同一套颜色（平常蓝、插线绿带黄闪电、低于 20% 转红），「锁屏电量」开关一并管着 | `crates/skyward-ui` |
| **锁屏** | 面板熄灭即上锁，再亮起来先看到锁屏：背景是当前页面的磨砂玻璃（模糊、不压暗），先上滑；设了密码才接着输密码，没设密码滑过六成就进页面。密码圆点用解密页那支主题蓝，不跟锁屏字色走；键盘上方一行「输入密码进入 Recovery」，出错时换成错误提示；键盘上任意一颗键都给震动，十二颗圆键在浅玻璃上共用同一段绘制代码与同一层投影（解锁键只是颜色不同），未输入时左下角是圆形的「返回」（回到上滑页），输入后变「删除」。时钟下方一行是电池图标 + 电量，平常是息屏显示那支蓝（与 AOD 同一个蓝），插线时转绿并在电池里多一个黄闪电，低于 20% 且没插线时转红（可在「锁屏电量」里关掉）。字色在「锁屏文字」里选：跟随系统（按背景明暗自动）、浅色（深色字）、深色（白色字）。按键盘与解锁成功都有震动 | `crates/skyward-ui`、`crates/skyward-crypto` |
| **动态磨砂（v0.2.4）** | 底下那页若自己在动（「关于本机」的流动光晕），磨砂背景**每帧实时**重算，整帧 15.98 ms ≈ 62 fps；静止页面仍只缓存一次、零成本。为 60 fps 写了条单遍整数通路 `Canvas::glass()`（四点采样、小图上饱和、RGB 打包插值、行间复用），画质与旧通路平均差 1.30/255。字色只在上锁时判定，不随背景漂移翻转 | `crates/skyward-ui` |
| **锁屏状态机（v0.2.4）** | 首次进入 Recovery 也先上锁（设了密码就要输），不再直接进功能界面；按电源键是**上锁且保持亮屏**，停在锁屏页，由息屏超时自动进 AOD（或再按一次主动熄屏）。无触摸屏的设备会自动撤掉开机锁 | `crates/skyward-ui`、`crates/skyward` |
| **首页侧边返回** | 每一页都认从屏幕边缘划入的返回手势，包括首页：首页没有下一页可回，箭头照样浮起、拉到阈值照样震一下、松手照样缩回，但页面静止不动；竖直拖动仍照常滚动 | `crates/skyward-ui` |
| **大写锁定** | 双击 Shift 锁定大写（再双击解除），锁定态 Shift 键多一条横杠 | `crates/skyward-ui` |
| **版本号** | About 页显示 `SW-v0.2.0-nuwa-v0.2.4`；更新检查仍用上游版本号 | `crates/skyward-info` |
| **署名** | About 页在原作者之下加一行移植署名；许可页加「修改说明」（原作者版权行不改动） | `crates/skyward-ui` |
| **Windows 构建** | 两处可移植性补丁，见 [docs/PATCHES.md](docs/PATCHES.md) | `crates/skyward-bootimg`、`crates/skyward-config` |

上游 `nuwa.toml` 本来就有，但**只有 3 个服务、没有 TEE 链**，所以官方发布的 nuwa 包
能启动、能 Wi-Fi、能备份，但 `/data` 挂不上，也就解不了密。

## 小米 9（cepheus）

cepheus 分支（自 master 的 nuwa v0.2.4 定版切出，UI 层零丢失——AOD、锁屏、磨砂、大写锁定
全部继承）。它和 nuwa 是**两代完全不同的机型**，移植难点也不一样：

| 难点 | 解法 |
|---|---|
| recovery 分区只有 **64 MiB**（nuwa 是 100 MiB），塞不下 | 打包器新增 `[ramdisk] drop`（裁掉原厂 UI 资源 490 个文件）；MiSans 字体子集化（19.6 MB → 4.3 MB，繁体 + GB2312 + 空格全覆盖） |
| 老式镜像格式（header **v0–v1** + qcdt 设备树表），上游只认 v3/v4 | 打包器全世代支持：qcdt 保持**原始绝对位置**（abl 按它定位设备树），重建镜像覆盖到 stock 原字节上，stock 的 vbmeta/footer 原样保留 |
| **non-A/B** 设备，无 boot-control HAL | `mount_dynamic`：无后缀逻辑分区 + LP 元数据槽 0；super 藏在物理 `system` 分区（配置 `super_device`） |
| ROM 动态分区是 **erofs**，官方 V12.5.6 recovery 内核（4.14.180）不支持 | 换 **ROM 自带的 XTurbo 内核**（4.14.357，自带 DTB）：kernel 区尺寸缩水 + 零填充，几何不动，abl 照单全收 |
| `/data` **无元数据加密**（ROM 禁用了 FBE，裸 f2fs） | 不需要 TEE 客户端：`Encryption::of()` 返回 `None` → 原设备直挂、不建 dm 映射；`/data/unencrypted` 哨兵缺失 → 跳过共享密钥与用户密钥；无 FBE 时主动绑定 `/sdcard`（否则 MTP 连不上）。TEE 服务链虽已全线拉起，但不参与解密 |

**已验证**（真机，2026-11-13 起各版）：启动、显示、触摸、AOD、锁屏、重启、三语显示、
规格页、文件管理器、许可页。

**解密已验证**（真机，2026-11-14，`composite-plain-data4.img`）：解密页直接完成、
文件管理显示真实 `/data` 目录、`/sdcard` 可见 `DCIM`/`Download` 等、电脑文件资源管理器
连上存储。日志显示 `fsck` 状态 0、`userdata` 以 f2fs 直挂 `/data`、无待解锁用户。

**备份与卡刷已验证**（真机，2026-11-14，`composite-nonab-fix2.img`）：备份通过；
5.26 GB 的 XTurbo 卡刷包脚本完整跑完（`exit status: 0`），system/vendor/boot/dtbo/
logo/vbmeta 全部写入，recovery 日志 `install: Ran { wipe_cache: false }`。
这两项原先报 `no A/B phone` 与 `open /dev/block/by-name/super`，现已修复。

**Wi-Fi 已修好**（真机，2026-12-25，`composite-wlan-final-v20.img`）：`wlan0` 正常注册，
拿到真实 MAC，modem 不再每 40 秒 fatal，**不需要改内核或加命令行参数**，最终修复只是
在 `[[service]]` 里补上真系统 `init.target.rc` 启动的 **`rmt_storage`**（配合已有的
`qrtr-ns` / `irsc_util` / `pd-mapper` / `pm-service` / `tftp_server` / `cnss-daemon`，
以及 early-boot 的 `write /dev/ipa 1` 与 3 字节 `write /dev/wlan "ON\n"`）。

此前长期误判为「modem 冷启动不完整、用户态无解」，实际因果链是：modem 的 EFS 存在
`modemst1`/`modemst2`/`fsg`，必须经 QMI 由 `rmt_storage` 导出为 `/boot/modem_fs1`、
`modem_fs2`、`modem_fsg`；recovery 没启这个服务，modem 读不到 NV/WLAN 配置，于是不发布
`msm/modem/wlan_pd`（QMI 180），`icnss_qmi` 收不到 `WLAN FW is ready`，并在 40 秒后
`Fatal error on modem!`。真系统开机日志可看到 `rmt_storage_open_cb` → 1.6 秒后
`service-notifier: wlan_pd`。补上 `rmt_storage` 后，recovery 里 `wlan_pd` 在 8～28 秒
到达、`icnss: WLAN FW is ready: 0xd87`、`wlan0` 注册，且 300 秒以上无 modem 崩溃。

**震动已修好**（真机，2026-12-25，`SW-v0.2.0-cepheus-v0.1.0.img`，sha256 `3adf9549…`）：
cepheus 的马达是 `qti-haptics`（`/dev/input/event1`），与新版机型的 `qcom-hv-haptics`
不同——它直接播放设备树里的 6 个预定义波形，没有 sysfs 共振频率文件，且 `FF_CUSTOM`
的 `custom_data` 读 **4 个 i16**（新版驱动读 3 个）。`Haptics` 配置因此把 `resonance`
改为可选，新增 `ticks` 波形与 `custom_words`；cepheus 配 `click = 0` / `ticks = 0` /
`custom_words = 4`。真机 `haptic` 子命令播放 click 20 ms、ticks 60 ms（20 ms 波形 +
40 ms 余振静止），UI 进程也已打开 `/dev/input/event1`。屏幕软键盘
（`skyward-ui::app::type_key`，Wi-Fi 密码、搜索、重命名等）也接上了同一
`buzz()` 出口，每键轻震并遵循「触摸振动」开关与强度滑块。

**「系统更新」入口常驻**（v24）：非 A/B 机型不再隐藏入口，点击后弹出
「本机为非 A/B 分区，无系统更新可合并」提示且不渲染在线检查/合并控件；
动态分区与 A/B 槽位是两回事，cepheus 属「动态 + 非 A/B」。

**工程进展**（2026-11-14，已完成）：

- ROM 的全部动态分区（system/vendor/product/odm/system_ext）已在 recovery 内以 **erofs 挂载**；
- TEE 服务链全线拉起（qseecomd / spdaemon / sec_nvm / hwservicemanager / keymaster@4.1 /
  gatekeeper@1.0），但取证确认 `/data` 无元数据加密，解密改为不走 TEE；
- 通用修复：loop 设备旧内核 ioctl 回退（4.14 无 LOOP_CONFIGURE）、binderfs 自动
  挂载与三节点链接、`/dev/block/by-name` 缺失时链到 `bootdevice/by-name`、固件回退开关
  非致命化、无 A/B 时的优雅降级；
- 镜像合成约定：必须从 `build.sh pack` 产物出发只覆盖 kernel 区。bootimg header 的 id
  （sha1 @576）由 pack 按 kernel+ramdisk 重算，直接改 ramdisk 而沿用旧 id 会被 abl 拒绝（卡 logo）。

## 实测情况

以下都在真机（小米 13 Pro，未解密状态下刷入）上跑过：

| 功能 | 结果 |
|---|---|
| 启动 / 显示 / 触摸 | 正常 |
| **data 解密（密码）** | ✅ 通过。TEE 链 6 个服务全部起来，`/data` 以 f2fs 读写挂载，识别出 0/10/999 三个用户；密码错误时报 `the secure world does not recognise that credential`（说明确实走了 TEE，不是本地比对） |
| Wi-Fi（WPA3/SAE） | ✅ 连接成功，拿到 IPv4 + IPv6 |
| 备份 | ✅ 89 MB，`modemst1` 的 SHA-256 与清单一致 |
| 安装 zip | ⚠️ 框架正常，但试的三个包本身不适用（一个缺 `update-binary`，两个要求 `/data/adb/magisk`，本机是 KernelSU） |
| 息屏显示 | ✅ 15 s 无操作后背光 227 → 41（≈2%），轻触唤醒且不穿透点击 |
| 大写锁定 | ✅ 双击锁定/解除，锁定后连续输入仍为大写 |
| 锁屏 | ✅ 熄灭后注入轻触，背光 41 → 227，面板醒来停在锁屏；上滑手势可开锁。模糊背景、先滑后输、震动反馈、锁屏文字、三色电池、蓝密码圆点、首页侧边返回与键盘细节优化均已刷入；v0.2.4 起会动的页面每帧实时磨砂（≈62 fps），开机与电源键都先落到锁屏 |
| 双系统 / OTA 自恢复 | ⬜ 未验证 |
| 振动 / 文件管理 / 终端 | ⬜ 未单独验证 |

## 构建

完整步骤、依赖版本和 Windows 上的坑见 [docs/BUILD.md](docs/BUILD.md)。简要：

```bash
bash build.sh            # 全部：二进制 + 原厂镜像 + 打包
bash build.sh binaries   # 只编二进制
bash build.sh pack       # 只重新打包（复用已有二进制）
```

产物：`upstream/target/out/<VERSION>/<VERSION>.img` 及同名 `.sha256`——镜像与文件夹同名，
单独拷出来也知道是哪一版。

```
59e568a02be1cd2881b9cbaad582d961392c76d044519eb0361604cfd35b24e4  SW-v0.2.0-nuwa-v0.2.4.img
```

## 刷入与回退

见 [docs/FLASH.md](docs/FLASH.md)。要点：

```bash
adb reboot bootloader
fastboot flash recovery SW-v0.2.0-nuwa-v0.2.4.img
fastboot reboot recovery
```

`recovery` 是独立分区（不在 `boot`/`init_boot` 里），所以刷它**不影响系统**，
换回原厂只需刷回自己备份的 `recovery.img`。

## 版本命名

`SW-v<上游版本>-<机型>-v<本移植版本>`——每个机型一条计数线，互不影响。

nuwa（`master` 分支）：

- `SW-v0.2.0-nuwa-v0.1.0` —— 第一版：打通 TEE 链，data 可解密
- `SW-v0.2.0-nuwa-v0.2.0` —— 第二版：加 AOD、大写锁定、版本号
- `SW-v0.2.0-nuwa-v0.2.1` —— 第三版（修订）：署名与修改声明
- `SW-v0.2.0-nuwa-v0.2.2` —— 第四版：加锁屏（上滑解锁 / 数字密码）
- `SW-v0.2.0-nuwa-v0.2.3` —— 第五版：磨砂背景跟着会动的页面每 250 ms 低频刷新
- `SW-v0.2.0-nuwa-v0.2.4` —— 第六版：60 fps 实时磨砂背景，修开机与电源键的锁屏状态

cepheus（`cepheus` 分支）：

- `SW-v0.2.0-cepheus-v0.1.0` —— 第一版：打包器支持 v0–v1 + qcdt 几何保留，64 MiB 分区适配
  （字体子集化），首个能启动、UI 完整可用的版本；解密在该版本的同版本优化中完成并实测通过，
  尚未升版发版。

上游发新版后重新定基，编号随之变成 `SW-v0.3.0-nuwa-v0.1.0` 这样的形式，一眼能看出
基于哪个上游、自己改到第几轮。

## 已知限制

- **AOD 不是真正的低功耗显示**：没有用面板 LPM/doze，期间面板常亮、CPU 也不休眠
  （1 Hz 轮询）。功耗高于手机原生 AOD，但 recovery 场景下可以忽略。
- **只做了一款 AOD 样式**（时间 + 日期 + 电量），没有上游某些移植版的多种时钟样式；
  防烧屏靠每分钟的像素位移，不是靠换样式。
- **更新检查指向上游**：检查的是 `kirklin/skyward` 的 release，不是本移植的版本。

## 许可与致谢

本项目与上游同为 **GPL-3.0**，见 [LICENSE](LICENSE)。修改部分已在
[CHANGELOG.md](CHANGELOG.md) 与 [docs/PATCHES.md](docs/PATCHES.md) 中标明。

- [kirklin/skyward](https://github.com/kirklin/skyward) —— 上游，本移植的全部基础；
  Skyward © 2026 Kirk Lin
- nuwa 移植与本文档 © 2026 Casper Lin，按 GPL-3.0 发布
- MiSans 字体（小米）、KirkMono 字体，见 `upstream/resources/fonts/`

About 页的署名也按同样的顺序排列：`© 2026 Kirk Lin` 在上，`© 2026 Casper Lin` 在下，
两行形式一致——前者是原作者，后者是改动者，具体改了什么写在许可页的「修改说明」里。
原作者的版权行在任何情况下都不删除——这是 GPL-3 的保留声明要求，也是本移植唯一无法
「改」的地方。

---

## English

A third-party port of [kirklin/skyward](https://github.com/kirklin/skyward) for the
Xiaomi 13 Pro (`nuwa`) and the Xiaomi 9 (`cepheus`), one branch per device: `master`
carries nuwa at `SW-v0.2.0-nuwa-v0.2.4` (decryption, Wi-Fi, backups, an always-on clock
and a lock screen, all verified on hardware), `cepheus` carries the Mi 9 line, whose
first bootable build `SW-v0.2.0-cepheus-v0.1.0` adapts the packer to the older boot
image generations (header v0–v1 and the device tree table the bootloader reads in
place), fits a 64 MiB recovery partition and runs without A/B slots. Its `/data`
turned out to carry no metadata encryption, so the partition is mounted directly;
decryption, file management and MTP storage are all verified on hardware.

Skyward reuses the stock recovery image as a substrate — keeping its init, adbd, SELinux
policy and vendor `.so` files — and replaces only `system/bin/recovery` with a Rust program
that redraws the whole UI. This port adds the TEE service chain nuwa needs for data
decryption (upstream's `nuwa.toml` ships without it, so `/data` never mounts), plus an
always-on clock and caps-lock on the on-screen keyboard.

Build with `bash build.sh`; the image lands in `upstream/target/out/<VERSION>/`. See
[docs/BUILD.md](docs/BUILD.md) and [docs/FLASH.md](docs/FLASH.md) (Chinese).
Licensed GPL-3.0, as upstream. Skyward © 2026 Kirk Lin; the nuwa port © 2026 Casper Lin.
