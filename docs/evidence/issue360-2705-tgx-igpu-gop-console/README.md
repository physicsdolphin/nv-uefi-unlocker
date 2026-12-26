# Issue #360 — Lenovo ThinkBook 14 (2024) + TGX eGPU（RTX 4070 Ti SUPER 16 GB，AD103 `2705`）：iGPU GOP 文本回显极端挂死

来源：[issue #360](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/360)（2026-12-26 报，报告者 `dingdingnaidangdang`）
归档日期：2026-12-26

## 结论先行

- **不是 GPU 事务 / selector / 载荷失败**。首轮默认 console 回显的日志里，WPR2、booter marker、POST-BOOT 四写回读全部正常；停在 `TX: execution verified` 之后的 console 镜像路径。第二轮只改 `tx.ini` 加 `no_console = true`（其余配置、构建、U 盘、机器不变），同一事务完整走完：`SELECTOR RESULT: SS0=0x88888888 SS1=0x8` → 原厂签名复原 → FLR → `POST-FLR: verified` → `POST-GOP` 读回全对/canary intact → `HANDOFF-OUT` 三布尔真 → `StartImage enter`，报告者称约 50 s 到桌面。
- **慢/停的根因是已知慢速 iGPU GOP 文本 console 家族的极端形态**（#38 / #331 / #356）：3072×1920 面板大约 100 行填满屏幕后，每次换行触发整屏重绘，日志行间隔中位 422 ms（476 行、203 s）；这次最终不再返回，停在 selector 块或其未 flush 的 console 镜像中。`no_console = true` 只是关闭 ConOut 镜像，不卸载/不 `Stop` GOP；留盘 `loader.log` 仍完整。
- **本机应保留 `no_console = true`**（搭配 armed marker / `i_know_what_i_am_doing = 5`，因为屏幕不可见；倒计时内按键仍可中止）。默认 flush cadence 即可，不要为此加 `flush_lines = 1`（FAT 元数据逐行刷写风险另见 #349/FAQ）。
- 附带确认的几个「看起来异常」读数都不是故障：DEVCAP 差异仅为 TGX 上游端口上报的 Captured Slot Power Limit（25 W vs 桌面 75 W）；SAMPLE 全 `0xffffffff` 是 pre-claim `COMMAND=0` 导致的未解码假读数；6 条 `get_location status UNSUPPORTED` 是固件 PciIo quirk；`PORT-DIAG ... LA=0` 是**我们的解码 bug**（`main` 已在 `60e83d42` 修复，v2.2.1 二进制不含该修复）。
- **系统内 `ssdiag` 证据仍缺**：报告者两次 elevated 运行均 `StartService failed: win32 1450`（`ERROR_NO_SYSTEM_RESOURCES`）。不改变本轮 EFI 全链读回的结论，但 in-OS `UNLOCKED` 与性能 A/B 待补。

## 平台与报告信息

| 项 | 值 |
| --- | --- |
| 报告者 | `dingdingnaidangdang` |
| 机器 | Lenovo ThinkBook 14 (2024) 笔记本 + TGX 外置显卡坞（直连 PCIe，非 USB4：系统无 `Usb4HostRouter`/`Usb4DeviceRouter`） |
| 固件说明 | 自定义/修改过的 BIOS；SMBIOS/DMI 故意伪装为 `HUAWEI HKD-WXX`，`BIOS 7.5 (10/12/2026)` 为伪装后的 SMBIOS 版本，软件不显示 Lenovo 身份 |
| CPU / 显示 | Intel Core Ultra 9 185H（iGPU Intel Arc）+ RTX 4070 Ti SUPER；混合输出拓扑；报告者未记录尝试时显示线接在哪一侧（GOP-PROBE 显示两个 GOP 句柄都为 3072×1920，目标卡句柄在 DETACH 时未被触碰，console 保持由非目标句柄输出） |
| GPU | NVIDIA GeForce RTX 4070 Ti SUPER 16 GB，`10de:2705`，SUBSYS `18CE1B4C`，BDF `02:00.0`，VBIOS `95.03.45.40.52` |
| 工具 / 资产 | 官方 **v2.2.1**（banner build `2026-12-08 00:24:41 +08:00`）；`make-usbroot.ps1 -Family 40 -NoInstallPrompt`，由本机 DriverStore 的驱动 `32.0.15.9174`（591.74，2025-12-30）生成 `ad102` 资产；`nvuu-stick.json`：`markers: []`、`families: ad102`、`built 2026-12-26T13:56:32+08:00` |
| OS / 驱动 | Windows 10 22H2，UEFI 启动，驱动 `32.0.15.9174`（591.74，LEGACY，`EnableGpuFirmware` 未设）；CSM/ReBAR 状态未记录 |
| 安全 / 电源 | Secure Boot OFF、HVCI OFF、vulnerable-driver blocklist OFF、VBS 未验证、Secure Launch 未配置、SDEV 表缺失；已用仓库 `tools/disable-rtd3.ps1` 设 `EnableRuntimePowerManagement=0`，重启后 `make-usbroot.ps1` 报告 `RTD3 suppressed` |
| 进入方式 | 新格式化的 FAT32 U 盘，固件一次性启动菜单进入 |
| 第一轮 | 无 `tx.ini`、无 marker；banner `PRESS SPACE or ENTER TO CONTINUE`，按 Space 确认；默认 `normal` 输出档；默认 flush cadence |
| 第二轮 | 同一 U 盘/构建/机器，满电重启；根目录 `tx.ini`：`i_know_what_i_am_doing = 5`、`no_console = true`；无其他 markers、`normal` 输出档、默认 flush cadence；不按键等 5 s armed 倒计时；屏幕全程黑 |

## 两轮日志对照与根因

### 第一轮：`loader.log`（默认 console 回显）

| 项 | 值 |
| --- | --- |
| 文件 | 476 行，48,416 B，SHA-256 `eaf0aecf5f9c12718c54d5c37e8af2f90da3011aed942c2582d42873f13c0e00` |
| 关键时间点 | 10,001 ms 提示确认；28,844 ms Space 确认；80,632 ms `TX: BEGIN`；176,408 ms `FWSEC: WPR2 verified`；198,663 ms `BOOTER fire`；200,578 ms `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x66302104 SS1=0x3`；201,056 ms `FEAT_READOUT_1=0x00410080`；201,533 ms `SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x3ff6e00`；202,490 ms `WPRCFG=0xfffff0ff FBPA=0xffffff0f WPR=0xffffffff`；**202,967 ms 最后一行 `TX: execution verified`** |
| 缺失阶段 | 无 `selector read`、`SELECTOR RESULT`、`TX: stock signature restored`、`POST-FLR`、`POST-GOP`、`HANDOFF`、`CHAIN`；等待观察日志不再增长后断电 |
| 文本回显耗时 | 第 ~100 行（3072×1920 面板约 100 行可见）之后每行中位间隔 **422 ms**；475 个间隔中 377 个 > 400 ms；从第 108 行起 16 间隔滚动中位 > 100 ms（33,199 ms），比 `TX: BEGIN`（80,632 ms）早约 47 s |
| 事务状态 | `FEAT_PLM=0xffffffff`、booter marker `0x67b00001`、四写回读 `WPRCFG/FBPA/WPR=0xfffff0ff/0xffffff0f/0xffffffff` 与基线 `2705` 一致；四写 payload **已执行** |

为什么停在 `TX: execution verified` 之后的判断：`selector read/write` 行不是 flush marker，且 476 行不在 16 行 flush 边界，因此文件尾只能说明最后落盘的是 `TX: execution verified`；下一处必然落盘的是 `SELECTOR RESULT`（或错误路径的 `TX: transaction failed`），两者都没出现，说明卡在 selector 块（`SS0` 0x82381c / `SS1` 0x823820 读→写→读回）或镜像未 flush 的 selector 行到 console 时。第二轮证明 selector 块与后续阶段全正常。

### 第二轮：`loader-after-no-console.log`（仅 `no_console = true`）

| 项 | 值 |
| --- | --- |
| 文件 | 605 行，62,754 B，SHA-256 `5c5b1536554830a1c9662c085cc30f856e051fae3e81609cc7c5d095def1c5a7` |
| 配置确认 | 第 3 行 `CONSOLE: \tx-no-console.txt present - console mirror off`；第 5 行 `INI: \tx.ini present and honored`；第 31 行 5 s armed 倒计时 |
| 事务时间线 | TX BEGIN 17,795 ms；detach+claim ok 22,266 ms；WPR2 verified 24,900 ms；booter fired 25,743 ms（marker `0x67b00001`）；execution verified 26,131 ms；selector read/write SS0 `0x66312104→0x88888888`（26,186 ms）、SS1 `0x3→0x8`（26,241 ms）；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；原厂签名复原 26,296 ms；FLR 26,430 ms；`POST-FLR: verified (selectors survive AON)` 27,150 ms；POST-GOP 28,220 ms：`FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete, all DMA released, bridge BME restored` 28,421 ms；`HANDOFF-OUT: ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true` 28,531 ms；`PHASE: CHAIN` 28,642 ms；`LoadImage ok` 33,812 ms；`StartImage enter` 33,867 ms |
| 结果 | 自动链入 Windows，无需断电；报告者称 U 盘启动到桌面约 50 s |
| 回显耗时 | 全程 console 关闭；日志行间隔中位 21 ms（475→604 行，无每行 ~420 ms 的 GOP 滚动成本） |

两轮唯一改变 = console 回显。首轮慢、最终不返回；次轮同一事务 26.1 s 完成验证、28.5 s 完成 FLR/交棒读回。故定位为 **host console GOP 文本回显路径** 的极端形态（慢到某次调用不返回/死锁），不是 GPU 事务失败，也不是 `#360` 独有的 40 系/eGPU 事务问题。

## 附带读数的定性（非故障，勿追）

- **`DEVCAP 0x17e88de1` vs 桌面 `2705` 的 `0x112c8de1`**：XOR 仅 `0x06c40000`，即 PCIe Device Capabilities 的 Captured Slot Power Limit Value `[25:18]` 与 Scale `[27:26]`。报告机为 value `250` × 0.1 = **25 W**，桌面为 `75` × 1.0 = **75 W**；FLR、MPS、ExtTag、Latency、RBER 等功能位完全一致。这是上游 TGX 端口/平台固件上报值（与 4070 Laptop `2820` 的 25 W 形态相同），不是 GPU/VBIOS 异常。
- **SAMPLE 块全 `0xffffffff`**：pre-claim 时 dGPU PCI `COMMAND=0x0000`（MEM decode 关闭），日志有 `Attributes(Enable) no-op (cmd=0x0000)` 与随后 raw COMMAND 写 `0x0007`；`BAR0 not decoding at sample time (all-ones)` 已自报。claim 后所有寄存器读正常（POST-BOOT/POST-GOP 值）。这是假读数，不是冷态值。
- **`get_location status UNSUPPORTED` ×6**：枚举两轮各 3 次，落在 3 个 `PciIo` 句柄（如 `0x6203da18`、`0x6203cf18`、`0x6203cd98`），loader 跳过这些无路径句柄；GPU `02:00.0/.1` 正常枚举并通过事务。固件 PciIo quirk，不是停顿点。
- **`PORT-DIAG ... LA=0`**：v2.2.1 的解码 bug，不是报告者固件的 PCIe 能力位异常。首轮 `LnkSta=0x3044`（`12356`）：Current Link Speed=4（Gen4）、Negotiated Width=`0x40`（x4）、Slot Clock Config=bit12、**DLLLA=bit13=1**；旧实现算了 bit14（LBMS）且 `LnkCap` 只读 u16（丢掉 bit20 DLLLARC 等高位）。`main` 提交 `60e83d42` 已修复：`LnkCap` 读完整 32 位，`decode_port_state` 在 DLLLARC=1 时用 bit13，DLLLARC=0 时回退 `width != 0 && Link Training == 0`。sim 回归 `issue360_live_port_is_active`、`dlllarc_port_uses_dllla_bit13_not_lbms`、`bench_capture_d101_is_link_active_via_fallback` 覆盖。v2.2.1 二进制早于该修复，故日志仍显示 `LA=0`；对事务无影响。
- **两轮冷 SS0 差 bit20**：首轮 `0x66302104`，次轮 `0x66312104`，差 `0x00100000`。与此前 `#323` 记录的同一 `2216` 冷 SS0 bit20 strap 采样噪声同型，不是回锁或写入差异。
- **系统内 `ssdiag` 1450**：报告者两次 elevated 运行 `ssdiag-x86_64-windows-0.8.24.exe` 均以 `StartService failed: win32 1450` 结束，未拿到 in-OS `UNLOCKED`。win32 1450 = `ERROR_NO_SYSTEM_RESOURCES`；同型先例 `#292` 是残留临时 `ssdiag` 驱动，清理后重试成功。建议冷重启后确认无残留临时服务/驱动，再单独运行一次 `ssdiag`（或 `--inventory`）；仍然 1450 则回传完整输出。EFI 侧本轮已给出完整全链读回（selector/FLR/POST-GOP/HANDOFF），系统侧读回待补。

## 证据文件

| 文件 | 行数 / 大小 | SHA-256 | 说明 |
| --- | --- | --- | --- |
| `loader.log` | 476 行 / 48,416 B | `eaf0aecf5f9c12718c54d5c37e8af2f90da3011aed942c2582d42873f13c0e00` | 首轮默认 console 日志，停在 `TX: execution verified`（202,967 ms） |
| `loader-after-no-console.log` | 605 行 / 62,754 B | `5c5b1536554830a1c9662c085cc30f856e051fae3e81609cc7c5d095def1c5a7` | 第二轮仅加 `i_know_what_i_am_doing = 5` + `no_console = true`，全链绿 |
| `nvuu-stick.json` | 679 B | `f9e67d7ab114585f741f362002a9c661dea78e86594c25e28b1db86d0843489b` | 制盘元数据：`markers: []`、`families: ad102`、DriverStore 591.74 (`32.0.15.9174`)、`built 2026-12-26T13:56:32+08:00` |

## 目前定级与后续

- `2705` 既有支持结论不变（此前已有多个桌面/笔记本平台与性能点）；本条新增 **首个 ThinkBook 14 + TGX eGPU 形态** 与 **慢速 iGPU GOP console 的挂死型极端案例**。
- 本轮 EFI 侧为单轮完整全链绿 + 完整日志（含事务前后读回），但**无系统内 `ssdiag` 读回、无锁态基线、无性能 A/B、无 S3/S4/长稳**。按「EFI 全链证据 + 系统侧待补」收录，不计作新的性能/双证样本。
- 运行建议：该机保留 `tx.ini` 的 `no_console = true` + armed marker（或 `i_know_what_i_am_doing = 5`）；不需要设 `flush_lines = 1`；保留 `loader.log`。若只是需要更少日志细节，可在已确认机器上加 `output = ultrafast`，但诊断轮不要加（selector 行会消失）。
- 根因修复：`60e83d42`（PORT-DIAG/DLLLA 解码）已合入 `main`；GOP 回显性能阈值自动降级尚未实现（见本 issue 后续讨论/待立项）。

## 原始信息

- Issue: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/360
- 首次分析回复（慢 GOP / `no_console` 隔离步骤）: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/360#issuecomment-8086728596
- 报告者第二轮成功回复（含 `loader-after-no-console.log` 附件）: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/360#issuecomment-8091189217
- 首轮附件 `loader.log`: https://github.com/user-attachments/files/36857836/loader.log
- 首轮附件 `nvuu-stick.json`: https://github.com/user-attachments/files/36857841/nvuu-stick.json
- 第二轮附件 `loader-after-no-console.log`: https://github.com/user-attachments/files/36862978/loader-after-no-console.log
- 解码修复提交: `60e83d42` (`fix(pci): decode DLLLA from LnkSta bit 13 and read full 32-bit LnkCap`)
