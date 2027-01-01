### 工具版本 / Tool version

v2.3.0-rc7

### GPU 与平台 / GPU and platform

• GPU：NVIDIA GeForce RTX 4070（台式机，AD104），PCI 10de:2786，SUBSYS 180010DE，BDF 02:00.0，VBIOS 95.04.3e.08.b7，12 GB，功耗墙 200 W，非改卡
• CPU / 主板 / BIOS：Intel Core Ultra 7 270K Plus（24C/24T）；MSI MPG Z890 EDGE TI WIFI（MS-7E19）；BIOS 2.AB0（2026-07-16）；48 GiB RAM
• OS / 驱动：Windows 11 26H2 build 26300.10253；NVIDIA 621.47（32.0.16.2147，2026-11-28），EnableGpuFirmware 未设置 = LEGACY 模式；EnableRuntimePowerManagement 未设置（驱动默认允许 runtime D3）
• 显示 / 多卡：仅一张受支持的 NVIDIA 卡；Intel 核显存在但未接显示器；显示器接 RTX 4070，Windows 下 2560×1600 @165 Hz；非 eGPU、非混合输出
• 启动设置：纯 UEFI（未检测到 CSM），Secure Boot 关闭（UEFISecureBootEnabled=0）；ReBAR 已启用，BAR1 16 GiB（非 loader 所改，原本生效）
• 启动方式：F11 一次性启动菜单 → UEFI: lanKxin HighSpeed?USB 3.20, Partition 1（U 盘为首个启动项）

### 操作过程 / Procedure

1. 制盘（目标机）：解压官方 v2.3.0-rc7 release，运行 .\make-usbroot.ps1 -NoMarkerPrompt；自动识别 10de:2786 -> ad102，生成 9 个文件 / 19.3 MB，无 tx.ini、无 i_know_what_i_am_doing.txt 等 marker（未武装，保持 30 秒内按空格/回车确认）。
2. 第一次尝试（失败，Ventoy 链式加载）：U 盘原本是 Ventoy 布局（数据区 I: 31.4 GB FAT32 + 32 MB VTOYEFI 分区 type 0xEF）。通过 Ventoy 菜单链式加载 BOOTX64.EFI。loader v2.3.0-rc7 跑到 TX: BEGIN → DETACH → DIAG PCIIO-OPENERS（3 个 opener）后停住；最后一行完整日志为 [36798ms] ... DIAG PCIIO-OPENERS: Handle(0x51cd6118) ... image=0x57048000+0x45000，其后有 158 字节未写完的残留数据，日志结束；没有 DIAG GOP-TOPOLOGY、没有 disconnect / claim / scrub / FWSEC / booter / selector 行。强制重启进 Windows，系统正常；EFI 未进入任何 GPU 写入阶段。日志：loader-fail-ventoy.log（21,372 字节，SHA-256 ffdec661df693530dc7beac0ef6ef9fbeca1715aedd9c6c40d5af54579845abd）。
3. 第二次尝试（成功，直接 UEFI 启动）：清空 Ventoy（删除两个分区）并把 U 盘重新格式化为单个 MBR FAT32 分区（卷标 NVUU）；重新运行 make-usbroot.ps1 -NoMarkerPrompt -InstallTo I:\ 写入 9 个文件并做 SHA-256 回读校验。F11 选择 UEFI: lanKxin HighSpeed?USB 3.20, Partition 1 直接启动（不经任何第三方引导管理器）。
4. loader 在 ~14.1 s 收到 Enter，完整运行到 CHAIN: StartImage（125.2 s，较慢主要因为逐行 console 输出；无 WARN/ERROR/FAIL 行）。固件 BootOrder 中本 U 盘（Boot0001，self）排第一，Windows Boot Manager（Boot0000）排第二；loader 按分区 GUID 匹配到 Windows ESP 并链回 \EFI\Microsoft\Boot\bootmgfw.efi

### EFI 执行结果 / EFI execution result

完整成功日志：loader.log（658 行，67,699 字节，SHA-256 a01f9a8e95e71db480cec6cc3eb65593789f7d81318187ac01ff75c116970ad4）。关键读回摘录：

[31584ms] DETACH: staged console/driver detach begin (TOTORONG craft)
[33973ms] DIAG GOP-TOPOLOGY: Handle(0x51b4aa98) devpath_len=Some(36) on_target=true protocols=7
[36031ms] DETACH: GOP disconnect status Ok(()) protocols 7 -> 4
[42908ms] DETACH: PCI disconnect status Ok(()) protocols 5 -> 4
[49438ms] DETACH: PciIo EXCLUSIVE claimed
[50091ms] DETACH: config baseline (vendor=0x10de dev=0x2786 cmd=0x0007 - MEM=true BME=true)
[50419ms] TX: detach+claim ok
[53396ms] SCRUB: handoff DONE - SEC2/GSP domains un-gated
[63068ms] FWSEC: WPR2 verified
[63394ms] TX: fwsec ok (WPR2 verified)
[67986ms] POST-BOOT: FEAT_PLM=0xffffffff SS0=0x2313146 SS1=0x4
[70942ms] SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[71616ms] SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x00100381) READOUT_0 0x823814=0x00000233->0x00000300
[72599ms] FLR: PCIe cap @0x78 DEVCAP=0x112c8de1 advertises FLR
[75328ms] POST-FLR: verified (selectors survive AON)
[87572ms] NATIVE-GOP: verified GOP child Handle(0x53c71e98) (2560x1600) after 0 probe(s)
[93853ms] POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
[94203ms] POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff
[94544ms] POST-GOP: unlock intact after the console rebuild
[95227ms] FINAL: transaction complete, all DMA released, bridge BME restored
[95902ms] HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true


### 系统内验证 / In-OS verification

进入 Windows 正常；桌面 2560×1600 @165 Hz；设备管理器 NVIDIA GeForce RTX 4070 状态 OK（CM_PROB_NONE）；nvidia-smi：驱动 621.47，P0，200 W 功耗墙。

备注：第一次运行完整 ssdiag 时被火绒（HipsDaemon）的漏洞驱动拦截挡住，报 StartService failed for SSDIAG_PMXDRV: win32 1450 (ERROR_NO_SYSTEM_RESOURCES)（FAQ 已记录的已知原因）；关闭火绒防护后重跑成功，临时驱动服务已清理。

标准解锁后（OVR 前）ssdiag --select 2786：

[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
TPC: 23/30 TPC active = 46/60 SM
  GPC0  [REC] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC1–GPC4 各 6 TPC / 12 SM；GPC2 整组禁用
cuts: 0 fuse/OFF, 1 RECONF, 1 protected defect DEF, 5 TPC in GPC-disabled rows
[PASS] ReBAR: BAR1 aperture=16384 MiB live_idx=14
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff

OVR race：管理员执行

ssdiag-x86_64-windows-0.9.14-fix492-522.exe --ovr-race --sync-wpr --select 2786 --gpc 0

退出码 0，关键输出：

ovr-race: ... RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC 0  OPT_DIS=0x00000000 RECONF=0x00000001 CTRL=0x00000000 OVR=0x00000000 STATUS=0x00000001
  plan: GPC0 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0
  device PnP: live (status=0x0180200a problem=0); disabling at stock OVR=0 ...
  device PnP before trigger: disabled (status=0x01802400 problem=22) - default trigger is pnputil /enable-device
  PHASE 1 arm: GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
  [+1047.802ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
  [+1137.811ms] PHASE 2 drop (T_gsp+90.009ms): GPC0 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
  [+1161.802ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 24.000ms)
  [+1162.811ms] PHASE 3 restore (WPR1-lock+1.009ms): GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
  final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 BAR0=8c000000 OK
  device PnP after trigger: status=0x0180200a problem=0
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
driver service removed (remove-when-done)

OVR 后再次 ssdiag --select 2786：

[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
RECONF=[0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000000] OVR=[0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000000]
GPC0  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC1  [ ON]x6  6 TPC / 12 SM
GPC2  [DEF] [OFF] x5   0 TPC / 0 SM (GPC disabled)
GPC3  [ ON]x6  6 TPC / 12 SM
GPC4  [ ON]x6  6 TPC / 12 SM
total: 24/30 TPC active = 48/60 SM (AD104)
cuts: 0 fuse/OFF, 0 RECONF, 1 protected defect DEF, 5 TPC in GPC-disabled rows
[PASS] TPC scan: active=24/30 TPC = 48/60 SM
[PASS] ReBAR: BAR1 aperture=16384 MiB live_idx=14
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
driver service removed (remove-when-done)

驱动验收：设备管理器 NVIDIA GeForce RTX 4070 OK / CM_PROB_NONE；显示仍为 2560×1600 @165 Hz；nvidia-smi P0、200 W 限制、温度约 40 °C（空闲）。CUDA %smid/应用级 SM 计数未单独验证。

### 原始证据 / Raw evidence

见附件 attachments.zip：

• loader.log — 成功的直接 UEFI 启动轮，完整 658 行，67,699 字节，SHA-256 a01f9a8e95e71db480cec6cc3eb65593789f7d81318187ac01ff75c116970ad4
• ssdiag-after-ovr.txt — OVR 后完整 ssdiag --select 2786 输出（部分中文设备名因 PowerShell 捕获编码显示为乱码，ASCII 读回行完整）
• ssdiag-after-standard.txt — OVR 前完整 ssdiag --select 2786 输出
• ssdiag-ovr-race.txt — OVR race 完整输出
• loader-fail-ventoy.log — 第一次 Ventoy 链式加载失败轮日志，21,372 字节，SHA-256 ffdec661df693530dc7beac0ef6ef9fbeca1715aedd9c6c40d5af54579845abd
• ssdiag-inventory.txt — ssdiag --inventory 采集块（解锁前）
• compat-profile.json — 由 tools/collect_compat.py --redact-local 从以上日志生成（可选分诊附件）

说明：原始 ssdiag 输出中可能包含磁盘/分区 GUID 等本机信息；compat-profile.json 已用 --redact-local 去除 DISK/PART 行。贴出前可按需自行脱敏。

[attachments.zip](https://github.com/user-attachments/files/37084594/attachments.zip)

### 性能对比 / Performance comparison

• 负载：Anima，分辨率 1920×1600，多 LoRA 生图
• 锁定态（原厂）：约 1 min 30 s（90 s）
• 解锁态（标准 Tensor+Quadro + OVR 48 SM，本次会话）：约 57 s
• 变化：节省 33 s；耗时 −36.7%；吞吐约 90/57 ≈ 1.58×（+57.9%）
• 测量性质：单次/user 计时，不是严格同 seed、同条件重复 A/B；性能提升来自组合解锁状态（48 SM + Tensor 全速 + Quadro），不能全部归因于 OVR 的 +2 SM。按项目已有报告，AD10x OVR +2 SM 单独收益通常约 1–3%（#440 在 2786 上 fp16bench 约 +1–2%）；本卡的 Anima 提升主要应来自 Tensor 速率解锁，但未做分项消融验证。

### 限制条件与相关记录 / Limitations and related reports

• 相关记录：同型号 2786 的 OVR 46→48 SM 记录 #396、#440；2786 成功解锁记录 #305、#334、#339；RTX 4070 只读/性能数据 #543、#525、#545；本报告新增了 MSI Z890 / Core Ultra 7 270K Plus / Win11 26H2 / 621.47 LEGACY 平台上的 rc7 标准 + OVR 闭环，以及真实 Anima 多 LoRA 工作负载的 90s→57s 数据。
• 未验证：长稳/浸泡测试；S3/S4（OVR 后按文档禁止 S3，本次未使用睡眠）；CUDA 应用级 SM/%smid 计数；驱动更新/重装后的行为；OVR 的独立性能贡献；多次重复的性能方差。
• Ventoy 兼容性观察（可能值得单独开 Bug 或补充到 FAQ）：通过 Ventoy 菜单链式加载同一 v2.3.0-rc7 TX BOOTX64.EFI 时，loader 在 DETACH 的 DIAG GOP-TOPOLOGY 之前停住（DIAG PCIIO-OPENERS 只列出 3 个 opener，日志尾部 158 字节非文本残留），未执行任何 GPU 写入；同一 U 盘清空 Ventoy、变为单分区 FAT32 并由主板 UEFI 直接启动后，同一位置正常列出 6 个 opener，GOP-TOPOLOGY ... on_target=true，随后全链成功。失败日志见 loader-fail-ventoy.log。建议 FAQ/部署说明补充：Ventoy 链式加载不在支持路径内，优先纯 FAT32 U 盘 UEFI 直连。
• 火绒备注（已知）：ssdiag 的临时驱动被火绒“漏洞驱动拦截”导致 win32 1450；关闭防护后正常，非 GPU/解锁问题。
• OVR 运行时注意：成功后 GPC_OVR=RECONF 保持置位；不得普通禁用/启用设备、pnputil /restart-device 或重装/更新驱动，否则 Code 43；需要重初始化时必须重跑同一条 ssdiag --ovr-race --sync-wpr --select 2786 --gpc 0。重启/断电后 OVR 状态消失，需重新走 loader + OVR race；+2 SM 不会自动重放。