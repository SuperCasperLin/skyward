# 更新日志

本项目的版本号为 `SW-v<上游基线>-<机型>-v<本移植版本>`，每个机型一条计数线。格式参考
[Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循语义化版本。

## [未发布] — cepheus 同版本优化（`SW-v0.2.0-cepheus-v0.1.0`，未升版本号）

**data 解密支持（真机四项验收全过）**。取证发现这台 ROM 禁用了 FBE，`/data` 是裸 f2fs、
无元数据加密层，因此不需要 TEE 客户端；解密走「原设备直挂」路径。

### 新增

- **无元数据加密的 `/data` 支持**（`skyward-crypto`）：`Encryption::of()` 改为返回 `Option`，
  fstab 无 `metadata_encryption` 时返回 `None`；`map()` 分叉——无加密直接返回原设备
  （`mapped_by_us=false`，不建 dm 映射、卸载时不删设备）；`/data/unencrypted` 哨兵缺失时
  跳过共享密钥与用户密钥，整个解密不碰密钥服务。
- **密钥服务可选**（`Keys` 枚举：`KeyMint` / `Unavailable`）：服务未声明或服务管理器不应答
  一律降级为 `Unavailable`；真加密设备会在取密钥时得到明确报错，而不是卡在启动探测。
- **无 FBE 时主动绑定 `/sdcard`**：`open_without_credential` 在哨兵缺失时调用
  `show_owner_storage()`，否则没有用户需要解锁 → 共享存储永远不显示 → MTP 连不上存储。
- **non-A/B 机型的备份、恢复与卡刷包安装**。`current_slot()` 本就返回
  `Option<Slot>`，但十余处调用把 `None` 当成 `not an A/B phone` 致命错误。
  现把 `skyward-vab::partitions` 的 8 个分区 API 参数改为
  `impl Into<Option<Slot>>`（`From<T> for Option<T>` 让所有 A/B 调用点原样不动），
  内部统一 `suffix=""` + metadata 槽 0；`backup.rs` / `ui.rs` / `partwork.rs` /
  `relabel.rs` / `run.rs` 的报错点改为接受 `Option<Slot>`。
- **`super` 设备按配置解析**：非 A/B 机型的逻辑分区藏在物理 `system` 分区，
  没有 `by-name/super` 链接。`skyward-vab` 增加 `set_super_device()`（crate 级
  `OnceLock`），主程序加载配置后设置一次，10 处内部调用全部生效；未配置时仍回退
  `super`。修了卡刷报 `open /dev/block/by-name/super: No such file or directory`。
- A/B 专有的「装第二系统 / OTA 更新」在无槽位设备上返回新增的
  `Refusal::NoAbPhone` 中文提示；「刷分区镜像到槽位」保持 A/B 要求。

### 修复

- 卡 logo：bootimg header 的 id（sha1 @576）由 `skyward-pack` 按 kernel+ramdisk 重算，
  合成镜像必须从 `build.sh pack` 产物出发只覆盖 kernel 区，不可在已刷镜像上换 ramdisk
  而沿用旧 id——abl 会拒绝启动。
- 字体子集缺繁体字形（「倉/專/庫/見/鏡」等显示小方框）：`collect_chars.py` 遇到 Rust 的
  `\` 行续接提前截断，许可页第二段从未收进字符集；且 `subset_font.py` 从已子集的字体
  再子集，字形二次丢失。现改为**从 git 全量字体（c11f10f）重做**，并把生成脚本
  `upstream/resources/fonts/subset_font.py` 纳入版本库（原先在 `.gitignore` 忽略的
  `refs/` 里）。逐字核对全部 6335 条 UI 字符串字面量，零缺字、空格保留。
- 修了 2 个遗留测试断言（`Encryption::of` 返回 `Option` 后未同步），补「无加密 → None」
  回归用例；`skyward-crypto` 50 个单元测试推真机全部通过，`skyward-ui` 357 通过 / 1 失败
  （`lang::tests` 需 `read_dir(CARGO_MANIFEST_DIR/src)`，设备上无源码树，属环境限制）。

### 变更

- 许可页 `MODIFIED_NOTE` 三语文案补上「本机未启用元数据加密，data 分区直接以 f2fs
  挂载，文件管理与 MTP 存储可用」，与实测行为一致。

### 实测

真机（2026-11-14，`composite-plain-data4.img` / `…data5.img`，sha256 `62ec348010d2a33a`）：
解密页直接完成、文件管理显示真实 `/data` 目录、`/sdcard` 可见 `DCIM`/`Download`、
电脑文件资源管理器连上存储；许可页简/繁/英三语文案无小方框、版式正常。
日志证据：`fsck` 状态 0 → `userdata` 以 f2fs 直挂 `/data` → 无待解锁用户；
`/data` 与 `/sdcard` 同为 `/dev/block/sda31`（无 dm 层）。

`composite-nonab-fix2.img`（sha256 `b9389a29358e2584`）：**备份通过**；
5.26 GB 的 XTurbo 卡刷包 `install: a zip with an install script` → 脚本 patch 完
system/vendor/boot/dtbo/logo/vbmeta → `exit status: 0` → `install: Ran { wipe_cache: false }`，
**卡刷完整通过**（写 system 镜像约 3 分钟，期间停在 `Patching system image...` 属正常）。
测试：vab 16/16、install 122/122、crypto 50/50，ui 357/1（已知环境限制）。

**非 A/B 机型的「系统更新」入口崩溃已根治**（2026-12-25，v21 → `SW-v0.2.0-cepheus-v0.1.0.img`，sha256 `3adf9549…`）：
`advanced` 页与搜索入口原本对无槽位机型也显示「系统更新」，点进去时
`Effect::ReadUpdate` 的 `info.slot.context(...)?` 返回错误并冒泡出 UI 主循环，
`recovery failed: only an A/B phone has an update to merge`，init 随即拉起 recovery，
表现为「一点系统更新整个 REC 重启」。v21 先隐藏入口并在 `Effect::ReadUpdate` / `Merge`
加 `None` 槽位兜底；v24 改为**保留入口、友好降级**：恢复 `advanced` 与 `State::offers`
的常驻入口，`pages.rs::update()` 在 `info.slot.is_none()` 时显示三语提示
「本机为非 A/B 分区，无系统更新可合并」且不渲染在线检查/滑动合并，
`Effect::ReadUpdate` 对该情形弹出同名 toast，`Effect::Merge` / `CheckUpdate` /
`Download` 对 `None` 槽位记 kmsg 后跳过，既不隐藏入口也不会冒泡退出。
UI 测试 **359 通过 / 1 环境失败**（新增非 A/B 更新页回归用例）。

**对外署名统一为 `Casper Lin`**（2026-12-25）：About 页、许可页三语、README、
CHANGELOG 与 `docs/PATCHES.md` 全部与 nuwa 分支一致；原作者 `© 2026 Kirk Lin`
保留不动。

**震动反馈已修好**（2026-12-25，真机 `composite-haptic-v23.img`，sha256 `fb78204a…`）：
cepheus 的马达是 `qti-haptics`（`/dev/input/event1`），与新版机型的 `qcom-hv-haptics`
不同：它从设备树加载 6 个预定义波形，通过 `FF_PERIODIC` + `FF_CUSTOM` 播放，没有 sysfs
共振频率文件；`custom_data` 读 4 个 i16（新版驱动读 3 个），`data[0]` 为波形编号，驱动
把播放时长回填到 `data[1..2]`。`skyward-config` 的 `Haptics` 将 `resonance` 改为可选，
新增 `ticks` 波形编号与 `custom_words`（默认 3）；`skyward::haptics` 相应支持无共振文件的
预定义波形与 4 字 `custom_data`。
`devices/cepheus.toml` 与 `upstream/devices/cepheus.toml` 配 `click = 0`、`ticks = 0`、
`custom_words = 4`、`strength = { lightest = 0.35, strongest = 1.0 }`。真机 `haptic`
子命令播放 click 20 ms、ticks 60 ms（20 ms 波形 + 40 ms 余振静止），UI 进程已打开
`/dev/input/event1`，`skyward-config` 26 个单元测试通过。屏幕软键盘
（`skyward-ui::app::type_key`）随后也接上同一个 `buzz()` 出口，Wi-Fi 密码等
输入页每键轻震、受「触摸振动」开关与强度滑块控制；顺带修正 v21 隐藏
`Screen::Update` 后 3 个 UI 测试仍按 A/B 机型构造 mock 的回归，真机 UI
测试 **358 通过 / 1 环境失败**（新增软键盘震动回归用例，基线 357/1）。

**Wi-Fi 已修好**（2026-12-25，真机 `composite-wlan-final-v20.img`，sha256 `2eafb143…`）：

- **根因**：recovery 少启了真系统 `init.target.rc` 里的 **`rmt_storage`**。modem 的 EFS
  位于 `modemst1`/`modemst2`/`fsg`，由 `rmt_storage` 经 QMI 导出为 `/boot/modem_fs1`、
  `/boot/modem_fs2`、`/boot/modem_fsg`；缺它 modem 读不到 NV/WLAN 配置，不发布
  `msm/modem/wlan_pd`（QMI 180），并在上电约 40 秒后 `Fatal error on modem!`。
  真系统日志时序：`rmt_storage_open_cb` → 1.6 s 后 `service-notifier: wlan_pd`。
- **修复**：`devices/cepheus.toml` 与 `upstream/devices/cepheus.toml` 增加
  `[[service]] path = "/vendor/bin/rmt_storage"`（root），保留
  `qrtr-ns` / `irsc_util` / `pd-mapper` / `pm-service` / `tftp_server` / `netmgrd`(oneshot) /
  `cnss-daemon`、`subsys_devices = ["/dev/subsys_adsp"]` 与
  `boot_writes = [/dev/ipa=1, /dev/wlan="ON\n"]`。**不需要内核补丁或命令行 quirks**。
  `/dev/wlan` 的写函数固定 `copy_from_user(buf, user_buf, 3)` 且比较前两字节与 `ON`，
  所以必须写 3 字节（含换行）；若写时 FW 未 ready，等待超时返回 EINVAL 但 probe 已启动，
  固件到达后仍会注册 `wlan0`。
- **验证**：`quirks=128`（默认）、`wlan_pd` indication、`icnss_qmi: QMI Server Connected`、
  `icnss: WLAN FW is ready: 0xd87`、`wlan0` 注册（MAC `48:fd:a3:e8:47:fa`），
  52 s 以上无 `Fatal error on modem`。Deepin VM 里 21 分钟编译出的实验内核与
  SKIP_QMI/BMI 补丁（v6～v10）已证明是弯路，不作为交付。

**以下为排错过程中的历史结论（已被上面的发现纠正，保留作证据）**：
- 拉起了真系统那条 QMI 服务链，补上 recovery 缺的 **`vndservicemanager`**
  （没有它，`pm-service`/`cnss-daemon` 每次注册都 `binder: transaction failed -22`，
  一秒一次刷屏 442 次）与 **`tftp_server`**（modem 运行时取文件的 QMI 文件服务，
  必须在 modem 之前监听）；
- **`write /dev/ipa 1` 是 IPA 的官方开关**（`/vendor/etc/init/ipa_fws.rc` 的
  `on early-boot` 正是这么写的）。此前误判为「`ipa` probe 被 defer 且不重试、只能改内核」，
  实际写这一个 1 之后，IPA 主驱动 **2.9 s 完成初始化**，并由驱动自己把 `ipa_fws`
  的固件加载起来（`Brought out of reset`，ONLINE），**不再重启整机**；
- 电源域按「打开 `/dev/subsys_*` 并保持」触发 PIL：`adsp` 与 `modem` 都稳定 ONLINE，
  QMI 74（`msm/adsp/audio_pd`）的 indication 正常到达，180（`msm/modem/wlan_pd`）也注册成功；
- **最终卡点在 modem 固件自身**：真系统的 modem 由 bootloader 启动、内核只做接管
  （dmesg 里没有 `modem: loading`）；recovery 模式下 bootloader 不启动它，只能靠
  `__subsystem_get` 冷启动，而冷启动的 modem **每 40.4 秒自己发 `SUBSYS_FATAL`**
  （`Fatal error on modem!`，SFR 读不到），于是 `wlan_pd` 的「就绪」通知从不发出 →
  `icnss_qmi` 不握手 → 无 `wlan0`。已逐项排除：`ipacm` 常驻、`disable_restart_work`、
  自己持有 subsys 引用、mcfg、`tftp_server`、`dpmQmiMgr`、`shutdown_wlan=0`、
  `fastboot boot` 路径；驱动参数 `quirks=128` / `dynamic_feature_mask=1` / `fwpath` 空 /
  `con_mode=0` 与真系统**完全相同**；
- 对照 `master` 的 nuwa（13 Pro，8 Gen 2）：那边是 `cnss2` 架构，一句
  `write /sys/kernel/cnss/fs_ready 1` 让驱动直接从文件系统读固件，**完全不碰 modem**；
  cepheus 是 `icnss` 架构，固件必须由 modem 交付。**两代 WLAN 架构不同，无法照搬**。
- `ipacm` 在 recovery 的 `radio` 身份下起不来（exit 0，补 `NET_ADMIN` 亦无效），
  已从配置移除以免每秒重启刷屏；它与 Wi-Fi 的因果关系早已排除。

## [SW-v0.2.0-cepheus-v0.1.0] — 2026-11-14

小米 9（cepheus）分支的第一个能启动版本。cepheus 与 nuwa 是两代完全不同的机型：
64 MiB recovery 分区、老式镜像格式（header v0–v1 + qcdt）、non-A/B、erofs 动态分区、
keymaster 4.1 HIDL。本版打包器全世代支持，UI 完整可用；data 解密未包含在本版，
随后在[未发布](#未发布--cepheus-同版本优化sw-v020-cepheus-v010未升版本号)的同版本优化中完成。

### 新增

- **打包器支持镜像的 older 世代**（`skyward-bootimg`）：header v0–v2 全系解析与回写，
  扩展 cmdline 布局的 recovery_dtbo（qcdt 设备树表）按**原始绝对位置**保留（零件区零填充，
  零件变大才顺延）；ramdisk 以原压缩格式重建（gzip / LZ4 legacy 自动识别）。
- **stock 几何保留的打包方式**（`skyward-pack recovery`）：v0–v2 机型把重建内容覆盖到
  stock 原字节上，stock 的 vbmeta/footer/qcdt 原样保留——这同时解决了 abl 对未签名
  vbmeta 与 qcdt 位置的拒绝。
- **`[ramdisk] drop` 配置**：按前缀剔除 stock ramdisk 里的条目（cepheus 裁掉原厂 UI 资源
  490 个文件与两个 librecovery_ui 库，省 10.9 MB）。
- **`--partition-size` 兑底**：stock 无 AVB footer 时手工指定分区大小。
- **non-A/B 支持**（`skyward-vab::mount_dynamic`）：无后缀逻辑分区 + LP 元数据槽 0 +
  配置 `[partitions] super_device`（cepheus 的 super 藏在物理 `system` 分区）；运行时无槽位
  优雅降级，`installed_props` 按后缀参数化。
- **运行时适配**：`/dev/block/by-name` 缺失时链到 `bootdevice/by-name`；binderfs 自动挂载与
  binder/hwbinder/vndbinder 三节点链接；loop 设备对 4.14 内核的 SET_FD+SET_STATUS64 回退；
  固件回退开关非致命化；面板无 HBM 属性时全范围背光回退；字体子集（三语 UI 文案 +
  GB2312 + 空格，19.6 MB → 4.3 MB）。

### 实测

启动、显示、触摸、AOD、锁屏、重启、三语显示、规格页、文件管理器、许可页——全部在真机
通过。本版未包含 data 解密（当时 TEE 服务链拉起、qseecomd 存活，但 `/data` 加密状态未定）。

## [SW-v0.2.0-nuwa-v0.2.4] — 2026-11-11

第六版。锁屏的磨砂玻璃跟着会动的页面**每帧实时**变化（约 62 fps），并修掉两处锁屏
状态机的漏洞。此前各版的行为（锁屏、三色电池、蓝圆点、键盘细节）原样保留。

### 新增

- **60 fps 实时动态模糊**：底下那页若一直在动（目前是「关于本机」页那片流动的光晕），
  每一帧都重新取一次磨砂玻璃，不再有 250 ms 的节流、也不会看出跳帧。
  - 关键是给渲染写了条专用通路 `Canvas::glass()`：以前要「模糊成一张全屏画布 →
    再全屏饱和 → 再贴到帧上」三遍浮点扫描；现在下采样只取每格四点、饱和在只有
    1/64 大的小图上做（线性变换，放大前后等价）、放大时把 RGB 打包成一个字一次
    插值，并且相邻几行复用同一份水平插值。整屏每个像素只写一次，没有中间画布。
  - 真机整帧实测 **15.98 ms/帧（约 62 fps）**，60 fps 预算是 16.67 ms；旧的
    「重画页面 + 模糊 + 饱和 + 贴」是 47.9 ms/帧（约 20 fps）。
  - 实时页把缩小比从 1/6 提到 1/8（更省 2.8 ms），画质与旧通路平均只差
    1.30/255，肉眼无块状；**静止页仍用原来的 1/6 缓存**，观感与耗电都不变。
  - 判断只在一处：`live_backdrop()`（现为 `glowing()`）。以后有别的页面学会动，
    加在这里即可。
  - **字色只在上锁那一帧判定一次**（`lock_words_set`）。每帧重取玻璃时不再读亮度，
    否则颜色漂过明暗分界，黑色时钟会突然翻成白色。充电动画铺满时不重取。

- **修复：首次进入 Recovery 会跳过锁屏**。以前 `App::new` 默认 `locked = false`，
  开机第一帧就是功能界面，等于绕过了已保存的解锁密码。现在运行时在读入设置后、
  正常进入菜单（`Work::Menu`）时调 `lock_on_boot()` 上锁；fastboot、sideload、
  wipe 这类启动项不挡。**若设备随后被判定没有触摸屏，开机锁会自动撤掉**
  （`boot_lock`），否则没有手指做上滑就再也进不去。

- **修复：按电源键直接跳到 AOD**。以前电源键直接调 `sleep()`（熄屏 + 起 AOD），
  看不到锁屏。现在第一次按是**上锁且面板保持点亮**，停在锁屏页；息屏计时到了
  自己熄屏进 AOD，或者在已锁屏时再按一次电源键主动熄屏。关掉锁屏开关或按键
  模式下仍是一按就熄屏，保持原状。

### 说明

- 旧通路的 46 ms 拆开是：`blurred()` 37.2 ms（放大回 460 万像素是大头）、
  `saturate()` 8.8 ms、`lay()` 3.6 ms；把缩小比降到 1/16 也只省 5 ms，说明瓶颈
  不在小图方框模糊，调参数救不了，得换一遍写入的算法。
- **静止页面仍是静态缓存，零成本**：首页、设置页这些锁着不动的页面与此前完全
  一样。v0.2.2 里说「实时模糊没有收益」只对这类页面成立——当时拿状态栏时钟跳一分钟
  （仅 0.0019/255）当变化源，漏看了关于本机页整片颜色流动（4 秒 12.57/255）。
- 预览工具新增 `--bench-blur`（各阶段计时、新旧通路画质差）与 `--lock-about`
  （同一把锁 0 s / 4 s 两帧 + 整帧耗时），数据可复现。

### 验证

- 全量 UI 测试在真机上跑：**357 通过 / 1 无法运行**（该用例需读取源码树）。
  新增用例：静止页 1 s 后缓存不变；关于页每帧重取、无缓存且字色不变；
  开机上锁 / 无触摸自动解锁 / 关掉开关不上锁；电源键上锁仍亮屏、由息屏计时进 AOD。
  14 条原本测「电源键熄屏」的用例显式关掉锁屏开关以隔离新语义。
- 设备分辨率 + 真字体渲染核对：`out/final60/lock-about-0.png` 与
  `lock-about-4s.png`，粉 / 蓝 / 紫分布明显不同，时钟字色一致，背景平滑无块状。
- 整帧计时 15.98 ms/帧（251 帧平均，真机），约 62 fps。
- 镜像 sha256 `59e568a02be1cd2881b9cbaad582d961392c76d044519eb0361604cfd35b24e4`
  （`SW-v0.2.0-nuwa-v0.2.4.img`，104 857 600 字节，内核 0 字节、ramdisk 48 407 968 字节）。
  图内 `system/bin/recovery` sha256 `edea501e4a947f4f13fb4292deac17bf674359b2a35cc35cd459fad769503be6`
  与本地构建一致。

## [SW-v0.2.0-nuwa-v0.2.3] — 2026-11-11

第五版。锁屏的磨砂玻璃不再永远定格在上锁那一瞬：底下那页若一直在动，玻璃会
跟着慢慢变。第四版其余行为（锁屏、三色电池、蓝圆点、键盘细节）原样保留。

### 新增

- **低频自适应动态模糊**：上锁时照旧取一次模糊背景并缓存。若底下的页面自己在动
  （目前是「关于本机」页那片缓慢流动的光晕），则每 **250 ms** 重取一次；其余帧
  复用缓存，静止页面**一次都不重算**，成本为零。
  - 判断只在一处：`live_backdrop()`，现在是 `glowing()`——光晕的时钟在锁屏期间
    照常推进，只是以前被定格的背景挡住了。以后有别的页面学会动，加在这里即可。
  - **字色只在上锁那一帧判定一次**。重取玻璃时不再读亮度，否则颜色漂过明暗分界
    时，黑色时钟会突然翻成白色。
  - 充电动画铺满屏幕时不重取（反正看不到背景）。

### 说明

- **不是每帧 60 fps 的实时模糊**。真机实测一次「重画页面 + 模糊 + 饱和」要
  **47.9 ms**（其中模糊与饱和 46.0 ms），而 60 fps 的预算是 16.7 ms；把缩小比例
  从 1/6 降到 1/16 也只降到 41.3 ms，瓶颈是放大回 460 万像素再逐像素写满 18 MB，
  不是小图上的方框模糊。真要每帧实时得换 GPU / DRM plane 缩放通路。
- **为什么 250 ms 就够**：在「关于本机」页上量两张模糊背景的像素差，100 ms 是
  0.77/255、250 ms 是 1.82/255、1 s 是 6.19/255、4 s 是 **12.57/255**（最大 99），
  肉眼看得见整片颜色挪位；而两次刷新之间 1.82/255 的变化看不出跳变。
  46 ms 摊到 250 ms 的 15 帧里约 3 ms/帧，只有刷新那一帧掉两帧。
- **静止页面仍是静态缓存**：首页、设置页这些锁着不动的页面，观感与耗电和第四版
  完全一样。上一版说「实时模糊没有收益」只对这类页面成立；当时拿状态栏时钟跳
  一分钟（仅 0.0019/255）当变化源，漏看了关于本机页的整片颜色流动。
- 预览工具新增 `--bench-blur`（真机计时与像素差复测）和 `--lock-about`
  （同一把锁在 0 s / 4 s 的两帧），数据与渲染都可复现。

### 验证

- 全量 UI 测试在真机上跑：**355 通过 / 1 无法运行**（该用例需读取源码树）。
  新增用例断言：静止页 1 s 后背景与时间戳都不变；关于本机页 240 ms 前不刷新、
  520 ms 时重取且背景内容确实变了，而 `lock_dark` 保持不变。
- 设备分辨率 + 真字体渲染核对：`out/live/lock-about-0.png` 与
  `lock-about-4s.png`，同一把锁的粉 / 蓝 / 紫分布明显不同，时钟字色一致。
- 镜像 sha256 `4035e44755cbb5fef6ea104095de867ebb9c214db1bf926056e9ae4af8e55d28`
  （`SW-v0.2.0-nuwa-v0.2.3.img`，104 857 600 字节，内核 0 字节、ramdisk 48 400 879 字节）。

## [SW-v0.2.0-nuwa-v0.2.2] — 2026-11-10

第四版。给面板加锁屏：熄灭即上锁，先上滑；设了密码再输密码，没设密码上滑就直接进页面。

### 新增

- **锁屏**：面板熄灭时上锁（息屏时间到、按电源键都算），再亮起来时先看到锁屏，
  不是页面。这一层挡在两处：手指（触摸先给锁屏）和按键（除电源键外都不透传到页面）。
  - **背景是透出来的页面**：锁屏不铺底色，也不压暗，而是把即将进入的那个页面缩到六分之一、
    做两次方框模糊再拉回全屏，颜色推回饱和、光度一点不压，像隔着磨砂玻璃看过去——底下的
    页面认得出是哪一页，也没有一层灰盖在上面。这块背景每次上锁只算一次：拉动时每帧重画的
    是锁屏本身，页面不会跟着重画。
  - **字色跟着玻璃走**：上锁时读一次这块玻璃的平均亮度（Rec.709 权重），亮玻璃上用深墨字，
    暗玻璃上用白字——盖在浅色页面上是黑字，盖在深色页面上还是白字，都不必靠压暗来让字站住。
  - **锁屏文字可以定死**：设置 →「锁屏」→「锁屏文字」有三项：跟随系统（即上面那套自动判定）、
    浅色（深色字，配浅色页面）、深色（白色字，配深色页面）。选哪一项，上锁时的玻璃就按哪一项
    取字色；改完不必重新上锁，下一眼看到的就是新颜色。
  - **锁屏上也有电量图标**：时钟下面那行原本只有一个蓝字百分比，现在左边多一个电池：
    圆角外壳、右侧极头，内部按电量填充，整体与百分比一起居中——读的是「一块电池还剩多少」，
    而不是一个孤零零的数字。设置 →「锁屏」→「锁屏电量」可以把它关掉，关掉后回到只有百分比。
  - **电量用三种颜色说话**：电池与百分比同色，平常是息屏显示那支蓝（`#5488F8`），插上
    充电器转成状态栏那支绿（`#1DCD3A`），电量低于 20% 又没插线转红（`#E64B3B`），阈值与
    状态栏的 `LOW_BATTERY` 相同。蓝是「还剩多少」，绿是「正在充」，红是「该插线了」——
    三种颜色，三种意思，不必再读数字。插线时电池里多一个闪电，用黄色（`#FFD60A`）：
    充电既不是一个电量也不是一个警告，第三种颜色不用解释；闪电只有一个形态，深浅模式
    都一样，只是把电池空出来的部分填得实一点，让黄色在只剩一丝填充时也站得住。
  - **息屏显示也有这块电池**：AOD 原来只有一个蓝字百分比，现在与锁屏同一行——电池图标在
    左、百分比在右，用同一套画法与同一套三色（平常同一个蓝、插线绿带黄闪电、低于 20% 转红），
    连「锁屏电量」开关都共用：关掉它，锁屏和 AOD 一起只剩百分比。AOD 每分钟换位置时这一行
    跟着走，防烧屏照旧。
  - **键位也是玻璃**：浅玻璃上是白色磨砂键 + 深色数字，每颗键下面一层柔和的投影把它抬离
    页面；深玻璃上是深色键 + 白字。圆钮与滑动轨同理，轨道是一道略暗的槽加一圈亮边——
    玻璃被切开的地方总会留下一条亮线。
  - **先滑后输**：锁屏永远是滑动页。设了密码，上滑之后才换成数字键盘（与手机一致：
    滑动带出键盘，不是直接开门）；没设密码，滑过六成就直接进页面。键盘上按返回回到滑动页。
  - **上滑**：竖轨 + 圆钮 + 上箭头，下方「上滑解锁」。圆钮跟手移动，拉过轨道的六成松手
    才算，不到六成弹回。
  - **密码**：键盘上方一行「输入密码进入 Recovery」，告诉这一屏要做什么；密码错误时
    这行换成「密码错误，请重试」四秒，两句话不同时出现。再往下的圆点显示已输位数，
    最多 8 位；圆点用解密页那支主题蓝（`t.pal.accent`，浅色 `#4A80F7` / 深色 `#5488F8`），
    不跟锁屏字色走——同一串密码在两处输，看得出是同一件事。输满或按「解锁」交给运行时校验。
  - **键盘十二颗都是圆键**：左下角那颗原来只有「删除」两个字、直接落在页面上（从解密页
    抄来的样子）。现在它和数字键一样有圆形键底，**解锁键与数字 0 走同一段绘制代码**
    （`widgets::keypad()` 只多收一个「键面颜色」参数，不传时它连颜色都是白键），
    十二颗键共用同一层投影（sigma 7dp、黑 `0x28`）。这套「先 copy、再加颜色」的
    做法是为了把阴影从颜色里隔离出来：先让三颗全是白键，量到阴影像素完全一致；
    再只把那颗换成蓝，阴影像素仍完全一致，可见肉眼上的差别来自色相对比，不是
    哪颗键少画了什么。也试过把十二颗阴影统一加深一档（`0x38`），但白键与蓝键
    是同步变深的，白键看上去依旧更明显，所以不采用，停在严格 copy 的版本。
    **未输入时写「返回」**，按一下回到上滑页
    （与硬件返回键一致），**有输入后写「删除」**，按一下退一格。解密页同一颗键同步改好：
    空输入也是圆形的「返回」（映射为 `Action::Back`），输入后是「删除」；设密码页沿用圆形，
    仍固定写「删除」，不去动它两步输入的流程。
  - **震动反馈**：键盘上任意一颗键都震一下，包括按到 8 位上限后继续按数字、没有数字时
    按「返回」、位数不足就按「解锁」这些「什么都没改变」的按法；上滑解锁成功那一下也震。
    设置里「触摸震动」关掉就都不震。
  - **口袋里的误触**：隔着包碰到屏幕只会亮屏并停在锁屏，不会点到「清除数据」这类操作。
- **首页也认侧边返回**：以前只有子页面能从屏幕边缘划回，回到首页再习惯性一划，手指
  会被当成上下拖页、把页面带偏。现在每页边缘都接待这道手势：首页上箭头照样浮出、拉到
  就绪照样震一下，只是松手没有下一页可回，箭头缩回边缘、页面一动不动。竖直拖动照常
  滚动，边缘上按下的按钮也照常能点。
- **设置 → 锁屏**：「锁屏」开关（默认开）+「解锁密码」行（显示「未设置，上滑解锁」或
  「已设置」）。点进去分两步输入：先打一遍按「下一步」，再打一遍按「保存」，两遍相同
  才写入；错误提示分「密码至少 4 位」「两次输入不一致」；已设密码时该页底部提供
  「取消解锁密码」。
- **密码存法**：`skyward-crypto` 新增 `pin` 模块，用 scrypt（N=2^13, r=8, p=1）把密码
  拉伸成 32 字节，盐是 `/dev/urandom` 的 16 字节，存成一行
  `s1$<位数>$<盐 hex>$<哈希 hex>` 写进 `/metadata/skyward/settings.json` 的 `lock_code`。
  位数单独存是为了让锁屏知道输够几位该校验，除此之外不泄露密码本身。
  - 校验走常量时间比较；行读不出来（格式不对、位数越界、盐/哈希长度不符）一律判为不通过。
  - 拉伸在后台线程做（`pipe2(O_CLOEXEC|O_NONBLOCK)` + `mpsc`，与解密同一个范式），
    按键不会卡住。

### 说明

- **与手机自己的锁屏密码无关**：本移植另存一个密码，不读 `locksettings.db`。系统密码
  那条路（`Gatekeeper::verify` → KeyMint）技术上通，但凭据句柄在 `/data` 里，没解密时
  用不了——锁屏要是依赖它，就等于「每次开机都得先解密」。
- **指纹没有做**：`nuwa` 的指纹是 `/vendor/app/QFingerprintService/QFingerprintService.apk`
  加 `fingerpr.b00..b05` 固件，跑在 Android 框架里；`/vendor/bin/hw`、`/odm/bin/hw` 下
  没有指纹 HAL 二进制。recovery 里没有 app_process 和那套系统服务，拉不起来。
- **开机不上锁**：只在「熄灭」时上锁。开机进来手就在机上，不必先滑一下。
- **没有触摸屏时不上锁**：按键模式（`touchscreen_missing()`）下没法做上滑，上锁等于把
  页面锁死，所以那种情况直接跳过。
- **充电屏盖在锁屏之上**：插线看到的是充电动画，划走才落到锁屏，与手机一致。
- **镜像文件名与版本对应**：产物从 `skyward-nuwa.img` 改为与文件夹同名的
  `SW-v0.2.0-nuwa-v0.2.2.img`（校验文件同步），`skyward-nuwa.img` 这个名字不再出现。
  之前两版的镜像也一并改名（`SW-v0.2.0-nuwa-v0.2.0.img`、`SW-v0.2.0-nuwa-v0.2.1.img`），
  改动的是文件名，不是内容——改名后重新算出的 sha256 与当初记录的完全一致。

### 验证

- 全量 UI 测试在真机上跑：**354 通过 / 1 无法运行**（该用例需读取源码树）。锁屏用例：
  熄灭即锁 + 上滑解锁（含不到六成不开）、设了密码时先滑后输（键盘只认密码）、按键不透传、
  返回键收起键盘、震动开关、无触摸屏不上锁；另加密码圆点在浅/深主题下都是解密页那支蓝、
  首页侧滑只出箭头不滚页不返回但会震、键盘任意按键都震且空输入按「返回」回到上滑页、
  解密页那颗键在空/非空时的命中动作、删除键有圆形键底，以及浅玻璃下十二颗键投影
  像素级一致（含蓝色解锁键）。
- 设备分辨率 + 真字体渲染核对：上滑锁屏、数字键盘锁屏（有输入 / 空输入）、错误提示锁屏、
  解密页数字键盘（有输入 / 空输入）、设密码页两步、设置页「锁屏」段。
- 真机：刷入后 AOD 状态下注入一次轻触，背光 41 → 227（面板醒来并停在锁屏）；
  再注入上滑手势，锁屏打开。
- 镜像 sha256 `5a836e7682bbec98d05224c2b2f39ea3ee31febd2fa84bb94601c9f1958a160d`
  （`SW-v0.2.0-nuwa-v0.2.2.img`，104 857 600 字节，内核 0 字节、ramdisk 48 401 071 字节）。
  同版本内重打：含三色电池、蓝密码圆点、首页侧边返回（含震动）、键盘提示语、
  任意按键震动、返回/删除圆键，以及十二颗键像素级一致的投影。
  **背景仍是上锁时缓存的模糊**：真机实测每帧重取要多 46 ms（60 fps 预算 16.7 ms）；
  静止页面上时钟跳一分钟只让背景变 0.0019/255，但「关于本机」页的光晕会整片
  流动，4 秒差 12.57/255，肉眼看得见——这条线索促成了下一版的低频自适应刷新，
  见 `SW-v0.2.0-nuwa-v0.2.3`；数据与方案见 PATCHES。

## [SW-v0.2.0-nuwa-v0.2.1] — 2026-11-10

第三版（修订）。功能与第二版相同，只把移植者写进署名，并补上 GPL-3 要求的修改声明。

### 新增

- **About 页署名**：在原作者 `© 2026 Kirk Lin` 下面新增一行 `© 2026 Casper Lin`，
  与版本行同字号、同色，随滚动一同淡出。两行形式一致：上一行是原作者，下一行是改动者。
- **许可页「修改说明」**：写明本移植基于 Skyward 0.2.0、修改部分版权归属，以及三处改动
  （TEE 服务链、息屏显示、大写锁定），中/繁/英各一份。GPL-3 第 5(a) 条要求修改过的版本
  显著声明改动，这段就是那个声明。

### 说明

- **原作者的版权行没有改动**，也没有被替换：GPL-3 要求保留原声明，本项目只在其后追加。
  许可页的「原文」段同样保持上游文本一字不改。

### 验证

- 全量 UI 测试在真机上跑：**335 通过 / 1 无法运行**（该用例需读取源码树）。
- About 页与许可页在设备分辨率下用真字体渲染核对：两行署名不重叠、不压卡片；
  许可页分为「修改说明 / 声明 / 原文」三段，层次清楚。
- 真机启动日志：`skyward: nuwa SW-v0.2.0-nuwa-v0.2.1 recovery up`。
- 镜像 sha256 `15b57bfdd76948875a3858a9d4196ad51ae0045bc3b2322235c49be82bf6df5f`。

## [SW-v0.2.0-nuwa-v0.2.0] — 2026-11-10

第二版。在第一版「能解密」的基础上补齐可用性：熄屏后不再黑屏、键盘能锁大写、
镜像开始按版本号交付。

### 新增

- **息屏显示（AOD）**：屏幕按设定的息屏时间熄灭后，面板不关断，而是把背光从熄灭瞬间的
  亮度平滑降到 2%，显示时间、日期、电量，并在底部 8 秒内提示「轻触屏幕唤醒」。
  - 位置每分钟在四个点之间轮换（±8 dp 内），避免 OLED 长时间点亮同一批像素。
  - 轻触任意位置唤醒；这一下触摸被吞掉，不会误点到页面上。
  - 设置 → 亮度 下新增「息屏显示」开关，写入 `/metadata/skyward/settings.json`。
  - 电量数字用开关/滑条同款强调蓝（`#5488F8`），其余文字为灰阶。
- **大写锁定**：屏幕键盘的 Shift 键双击（400 ms 内）锁定大写，再双击解除；锁定期间
  连续输入保持大写，Shift 键在实心箭头下多一条横杠表示锁定。三处键盘（文本框、
  文件编辑器、终端）行为一致。

### 变更

- **版本号**：About 页显示 `SW-v0.2.0-nuwa-v0.2.0`（`skyward_info::VERSION`）。
  版本号拆成两部分：`UPSTREAM` 是上游基线（`0.2.0`），`PORT` 是本移植版本（`0.2.0`）。
  更新检查仍向上游问「有没有比 `0.2.0` 更新的 release」，用的是 `UPSTREAM`，
  不受复合版本号影响。
- **构建产物**：`build.sh` 从 `VERSION` 文件读版本号，输出到
  `upstream/target/out/<VERSION>/`，并生成同名 `.sha256`。
- 息屏亮度渐变的计算方向改为「以熄灭瞬间的亮度为起点降到 AOD 亮度」，消除 f32 累加误差
  （原写法在满亮度时得到 `0.099999994` 而不是 `0.1`）。

### 修复

- 上一版引入 AOD 后，5 个既有测试用例仍按「熄屏后面板关闭」断言，已失效。现在这些用例
  显式关闭 AOD 以保留「面板真的熄灭」这条路径的覆盖，另新增
  `the_panel_holds_the_always_on_clock_after_it_goes_off` 覆盖默认 AOD 路径。

### 验证

- 全量 UI 测试在真机上跑（测试二进制交叉编译为 aarch64，`SKYWARD_FONT_DIR` 指向设备上的
  字体目录）：**335 通过 / 1 无法运行**（该用例需读取源码树扫描界面文案）。
- 真机：15 s 无操作后背光 227 → 41（≈2%），AOD 亮起；注入轻触后回到 227，页面无穿透点击。
- 镜像 sha256 `a432cb572b29355c481f2750c58091aef9060943970266f271a7c56f8aa3b213`。

## [SW-v0.2.0-nuwa-v0.1.0] — 2026-11-10

第一版。移植打通，data 可解密。

### 新增

- `devices/nuwa.toml`：在上游 152 行的基础上新增 76 行。
  - 服务从 3 个补到 8 个，新增 `qseecomd`、`keymint-service-qti`、`hwservicemanager`、
    `gatekeeper@1.0-service-qti`、`boot@1.2-service`，把 KeyMint → TEE 这条链拉起来。
  - `[backup].efs`：`modemst1`、`modemst2`、`fsg`、`fsc`、`persist` 五个分区。
  - `[wipe].logs`：日志导出可选内部分区。
- 两处 Windows 构建补丁（见 [docs/PATCHES.md](docs/PATCHES.md)），使打包器与配置校验
  能在非 Linux 主机上编译。

### 验证

- data 解密：TEE 链 6 个服务全部起来，`/data` 以 f2fs 读写挂载，识别出 0/10/999 三个用户；
  密码错误时报 `the secure world does not recognise that credential`。
- Wi-Fi：WPA3/SAE 连接成功，拿到 IPv4 与 IPv6。
- 备份：89 MB，`modemst1` 的 SHA-256 与清单一致。
- 对照实验：刷入上游官方 nuwa 包，能启动、Wi-Fi 可用，但 `/data` 不挂载、只有一个
  service description 发布（本移植是两个），确认差异确实来自配置层。
- 镜像 sha256 `a5eacd16…`（前 8 位；该文件随后被第二版构建覆盖，未归档）。

## 关于上游基线

两版都基于上游 `kirklin/skyward` **v0.2.0**（tag 与 `main` 在源码层无差异）。
上游此后若有新版本，本项目的编号会变成 `SW-v<新版本>-nuwa-v0.1.0` 重新计数。
