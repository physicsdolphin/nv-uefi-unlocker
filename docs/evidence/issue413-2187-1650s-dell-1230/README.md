# Issue #413 — Dell OEM GTX 1650 SUPER（TU116 `2187`）/ ASRock B560M-ITX/ac：rc6 标准 TU11x 路径 10→12 TPC / 20→24 SM / 1536 CUDA + 4 GB ReBAR（2026-12-30 附件补齐，已验证）

来源：[Issue #413](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/413)（报告者 `hobert03`，2026-12-29T18:20:26Z 提交；2026-12-30 补附件；归档日期 2026-12-30）
原始附件：`loader.log`、`ssdiag.txt`、`ssdiag_inventory.txt`、`tx_and_markers.zip`（`tx.ini`/`nvuu-stick.json`/`gsp-gate.txt`）、GPU-Z 照片；正文另附两张 3DMark Time Spy 照片。

## 结论先行

- **首个有完整原始事务日志的 `2187`（Dell OEM GTX 1650 SUPER 4 GB，TU116 `10DE:2187`）成功记录**：官方 **v2.3.0-rc6** 在 ASRock B560M-ITX/ac（BIOS `P2.10`）+ i5-11400 + Windows 11 26H2 `26300.10251` / 驱动 `610.60`（GSP 模式）上完成标准 TU11x 解锁。
- **核心读回（`loader.log`，非仅状态码）**：
  - `TPC-EDIT: DIE TU116 (die_id=0x168) 3 GPC x 4 TPC = 12 TPC / 24 SM full-die`；
  - `PLAN auto=all-off ... resolved_unlock=[0x1,0x1,0x0,0x0,0x0,0x0,0x0]`（回收 GPC0.TPC0 + GPC1.TPC0 两个健康 `[OFF]` 切口）；
  - `STATUS before=[0x31,0x31,0x30,...] after=[0x30,0x30,0x30,...]`，`OPT before=[0x1,0x1,0,...] after=[0x0,...]`，`DEFECTIVE`/`DISABLE_CP` 全 0；
  - **`TPC-EDIT: RESULT OK - active TPC 10 -> 12, SM 20 -> 24`**（+2 TPC / +4 SM / 1280→1536 CUDA）。
- **TU11x 标准路径的全链读回**：四门 64 KB 金标 `v67-tu11x-four-plm.bin`（64000 B，`fnv1a32=0xe85c5bef` 匹配钉值）→ 易失 fuse-shadow Row-0/1 re-sense（`EN_SW=0x1`、Gen3 disable 影子 `g3/g23/bg3=0`、`sm_speed_or=0`、`FUSE_WDATA=0`）→ 原厂签名复原 → clean post-Gen3 FLR → `POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`；ReBAR pair 在 FLR 后重放并逐项读回验证；canary `intact(0x0164c0de/0x0165cafe)`；`LoadImage ok` / `StartImage enter` 链回 Windows。
- **系统内旁证**：`ssdiag_inventory.txt` 实测 `SUBSYS 13651028`、VBIOS `90.16.46.40.26`、驱动 `32.0.16.1060 (610.60)`、`EnableGpuFirmware=1 (GSP firmware mode)`、`EnableRuntimePowerManagement=0 (suppressed)`、`BAR1 current 4096 MiB (size_idx 12)`；GPU-Z 2.72.0 照片显示 **1536 Shaders / 96 TMU / ReBAR Enabled / 4 GB BAR1**、Dell SUBSYS `1028 1365`、TU116 A1、VBIOS `90.16.46.40.26`。
- **旧版 `ssdiag.txt` 的假阴性**：报告者上传的 `ssdiag.txt` 是 **v0.8.24**（不是 rc6 附带的最新 `0.9.13`）。v0.8.24 早于 TU11x 标准路径，仍按旧 Turing FEAT/SS selector 判 `VERDICT [turing]: NOT_UNLOCKED` / `SS gone`，但 TU11x 标准路径**不写 FEAT_PLM、不写 SS0/SS1**（走 fuse-shadow + clean FLR），因此该 verdict 是过期工具的假阴性；`ssdiag 0.9.13` 已专门修复 TU11x verdict（`tools/ssdiag/README.md` 0.9.13 条目）。旧输出自身仍读到 `EN_SW_OVERRIDE=0x1`、`TPC_GPC=[0x30,0x30,0x30]`、`CANARY_A/B intact`、ReBAR 4096 MiB，与 loader 读回一致。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `hobert03` |
| Issue | [#413](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/413)（2026-12-29，open；2026-12-30 补日志） |
| GPU | Dell OEM GeForce GTX 1650 SUPER 4 GB，TU116 `10DE:2187`，SUBSYS `13651028`，REV A1，BDF `01:00.0`，`PMC_BOOT_0=0x168000a1`（die_id `0x168`）；Micron GDDR6，100 W TGP，原厂未改 |
| VBIOS | `90.16.46.40.26`（nvapi；与 GPU-Z 照片一致） |
| CPU / 主板 / BIOS | Intel Core i5-11400（6C/12T）/ ASRock B560M-ITX/ac / `P2.10`（2025-12-31） |
| RAM / 存储 | 16,165 MiB（2×8 GiB DDR4-3200）/ Samsung SSD 990 PRO 1TB |
| OS / 驱动 | Windows 11 26H2 build `26300.10251`；NVIDIA `32.0.16.1060`（610.60，2026-06-09），`EnableGpuFirmware=1`（GSP firmware mode）；RTD3 `EnableRuntimePowerManagement=0`（suppressed） |
| 安全状态 | Secure Boot OFF；HVCI ON（runtime clear）；vulnerable-driver blocklist ON；VBS unverified；Secure Launch not provisioned |
| PCIe / ReBAR | Gen3 x16；BAR1 支持 [256M/128M/64M]，解锁后 current **4096 MiB**（`size_idx 12`；配置空间直接读回） |
| 启动介质 | 内部 SSD 专用 2 GiB FAT32 分区 `D: "EFI"`（disk 0 @ 927.1 GiB）承载 UEFI loader；链回 Windows 11 26H2 |
| 工具 / 配置 | 官方 **v2.3.0-rc6** TX loader（`built Tue 2026-12-29 19:08:06 +08:00`）；`tx.ini`：`i_know_what_i_am_doing = 5`、`tpc_unlock = all-off`、`rebar = auto`、`rebar_realloc = best-effort`；`nvuu-stick.json` families `tu11x`，maker `make-usbroot.ps1`；`gsp-gate.txt` 记 `legacy-mode`（制盘时 `EnableGpuFirmware=` 为空，进 Windows 后 inventory 读 `=1`，见限制） |
| 显示 | 双显示器 `2560×1440` + `1920×1080`，正常启动，无 Code 12/43 或花屏 |

## EFI 事务读回（`loader.log`，89,389 B）

- 身份/能力：`PCI 0000:01:00.0 10de:2187`；`PMC_BOOT_0 chip-id = 0x168000a1 [ok]`；`DEVCAP 0x112c8de1 (FLR yes)`；BAR1 `supported [256M/128M/64M] current 256 MiB (size_idx 8)`；GOP 2560×1440。
- ReBAR：`REBAR-AUTO: usable FB 4096 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 12`；`REBAR: mmio 0x88bbc BAR1 supported mask 0x0001fc00 (7 sizes advertised)`；`0x88bc0 <- 0x00000c01`（readback OK）；FLR 后再次 `REBAR pair re-applied and readback-verified`。
- 载荷/流程：`V67 present - unlock mode ... payload 64000 bytes fnv1a32=0xe85c5bef`；`payload fnv1a32=0xe85c5bef matches the pinned image (tu11x)`；`TX-TU11X: standard unlock flow ... four-gate golden payload -> volatile fuse-shadow Gen3 host stage ... -> stock signature restore -> clean post-Gen3 FLR ... NO FEAT/SS selector writes, NO gate-close writes, NO FEAT relock`。
- `POST-BOOT: FEAT_PLM=0xffffff8f SS0=0x10526000 SS1=0x6 (Turing 0x4096xx block)`（工厂 selector 值；本路径不写它们）；`TU11X-GEN3 four-gate payload verified (all four PLM gates open)`。
- `TU11X-GEN3: BEGIN standard volatile fuse-shadow unlock ... FUSE_WDATA=0; no OTP write; no TTU write; four PLM gates stay OPEN` → `SUCCESS - volatile PCIe Gen3 x16 capability active`。
- TPC-EDIT：
  - `DIE TU116 (die_id=0x168) 3 GPC x 4 TPC = 12 TPC / 24 SM full-die`；
  - `PLAN auto=all-off ... resolved_unlock=[0x1,0x1,0,0,0,0,0]`；
  - `GPC-LEVEL DISABLE before=0x0 after=0x0 ... touched=false`（无整 GPC 禁用）；
  - `STATUS before=[0x31,0x31,0x30,0,0,0,0] after=[0x30,0x30,0x30,0,0,0,0]`，`active_tpcs=10->12 active_sms=20->24 STAT_GPC before=0x38 after=0x38 PTOP_FS before=0x1d after=0x1c`；
  - `OPT before=[0x1,0x1,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0]`；`CTRL`、`DEFECTIVE`、`DISABLE_CP` 全 0；
  - `SENSE DEBUGCTRL ... used=0x00000020 ... shadows_changed=15 ...`；`SHADOWS restored=8 failed=0 ... EN_SW 0x1 -> 0x1`；
  - `TPC-EDIT: RESULT OK - active TPC 10 -> 12, SM 20 -> 24; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`。
- Clean FLR：`PCIe FLR triggered` → `FLR: pci state restored and readback verified (cmd=0x0003)` → `POST-FLR: TU11X-GEN3 SHADOWS en=0x1 g23=0x0 bg3=0x0 sm_speed_or=0x0 ... wdata=0` → `POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`。
- 交棒：`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`；`POST-GOP: TU11X-GEN3 unlock intact after the console rebuild`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ... canary=intact`；`CHAIN-BOUNDARY: LoadImage ok` / `StartImage enter`。

> 说明：`POST-GOP` 的 `gates=[0xffffffff,0xffffff8f,...] open=false (informational)` 是 TU11x 路径的日志措辞——clean post-Gen3 FLR 后门状态只作信息记录，判据是 clean FLR + fuse-shadow/Gen3 读回；loader 明写 `gate state informational; clean FLR + shadow/Gen3 readback is the verdict`。

## 系统内验证与旧 ssdiag 假阴性

- `ssdiag_inventory.txt`（v0.8.24）：`GPU 1 PCI: 10de:2187 SUBSYS 13651028 BDF 01:00.0`；`VBIOS 90.16.46.40.26 (nvapi)`；`driver 32.0.16.1060 (610.60)`；`EnableGpuFirmware = 1 (GSP firmware mode)`；`RTD3 EnableRuntimePowerManagement = 0 (suppressed)`；`PLATFORM Secure Boot = OFF / HVCI = ON / HVCI runtime clear`。
- `ssdiag.txt`（**v0.8.24**，旧版）：`config-space ReBAR ... BAR1 supported [256M/128M/64M] current 4096 MiB (size_idx 12)`；`CANARY_A/B (loader-written) = 0x0164c0de/0x0165cafe -> intact`；Turing fuse bank `EN_SW_OVERRIDE 0x00021040=0x1`、`FUSEWDATA_PLM 0x000210f4=0xffffff8f`、`STATUS_OPT_GPC 0x00021c1c=0x38`、`TPC_GPC 0x00021c38` 前三项 `0x00000030`、`GR_TOPO_409604=0x04020003`（3 活动 GPC）。
- **假阴性**：`ssdiag.txt` 输出 `VERDICT [turing]: NOT_UNLOCKED`、`CANARY: intact + SS gone - no reset; something WROTE the FEAT block`。原因是 v0.8.24 尚未实现 TU11x 标准路径 verdict，只按旧 `FEAT_PLM`/SS selector 判断；`tools/ssdiag/README.md` 0.9.13 条目明确写 “fixes the TU11x (GTX 16 / CMP 30HX) unlock verdict ... SS0/SS1 stay at factory values ... verdict now checks the shifted fuse-shadow readback ... FEAT SS and PLM-gate states print as informational on TU11x, the canary text no longer claims SS gone”。因此旧版 verdict 不构成失败证据，**应使用 rc6 release 的 `ssdiag-x86_64-windows-0.9.13.exe` 复跑**。
- GPU-Z 2.72.0 照片（`gpuz-1650s.jpg`，3024×4032 手机屏摄）：GTX 1650 SUPER、TU116 A1、**1536 Unified Shaders**、96 TMU、32 ROP、3936 MB GDDR6 Micron 128-bit、VBIOS `90.16.46.40.26`、Device ID `10DE 2187 - 1028 1365`、驱动 `32.0.16.1060 (NVIDIA 610.60) DCH / Win11 64`、**Resizable BAR Enabled**、PCIe x16 3.0。

## 性能（报告者自测，仅解锁态）

3DMark Time Spy v1.2（SystemInfo v5.93.1517），两轮均在解锁态（1536 CUDA + 4 GB ReBAR）；**无解锁前 1280 CUDA 基线**：

| Run | 条件 | Overall | Graphics | CPU | Rating | 时间 |
|---|---|---:|---:|---:|---|---|
| Run 1 | 默认 V/F，100 W OEM TDP 限制 | **5,033** | **4,981** | 5,350 | Excellent | 2026-12-29 21:27 +08:00 |
| Run 2 | Afterburner UV/OC：900 mV @ 1900 MHz，VRAM +500 MHz | **5,216** | **5,191** | 5,363 | Legendary | 2026-12-29 21:51 +08:00 |

- 同硬件 3DMark 平均 4,883 / 最佳 5,390（报告者提供，仅参考）；报告者解释 Run 1 撞 100 W 墙、Run 2 降压绕过；未附功耗/频率/温度原始日志。
- 原始屏摄 `IMG_2568.jpg`（1017×399）与 `IMG_2569.jpg`（1204×909）已归档；照片只显示 GPU 名称、双屏与分数，不能独立验证拓扑或 BAR1。

## 判读与限制

1. **已验证部分**：EFI 全链 `loader.log`、`tx.ini`、`nvuu-stick.json`、`gsp-gate.txt`、`ssdiag_inventory.txt`、`ssdiag.txt`（旧版）、GPU-Z 照片齐全；10→12 TPC / 20→24 SM 有 `TPC-EDIT` 前后 STATUS/OPT 逐位读回，4 GB BAR1 有 loader 与 ssdiag 双读回，GPU-Z 1536 shaders 旁证。
2. **旧 ssdiag 0.8.24 不可作 verdict**：报告者未使用最新 0.9.13；旧版的 `NOT_UNLOCKED` 是工具过期的假阴性（上面已说明），建议后续用 0.9.13 重跑并在 issue 贴出；当前证据链以 EFI 读回 + GPU-Z + 旧版原始寄存器（`EN_SW_OVERRIDE=1`、TPC_GPC 0x30）交叉支撑。
3. **无锁定态基线**：pre-unlock 1280 CUDA 3DMark / ssdiag 未测（报告者仍标 pending）；Run 2 含 UV/OC 变量，不能当作解锁增益倍数；无 CUDA 数值校验/长稳/S3/S4/macOS OpenCore。
4. **GSP 模式记录差异**：制盘时 `gsp-gate.txt` 记 `legacy-mode` 且 `EnableGpuFirmware=` 为空；Windows inventory 读 `EnableGpuFirmware=1`（GSP firmware mode）。两文件非同一时点；TU11x 标准路径不依赖该键，但报告归档时保留原始差异。
5. **报告者环境细节**：启动介质是内部 SSD 的 2 GiB FAT32 分区而非 U 盘；仍是 UEFI loader 链载 Windows；Windows 驱动 `610.60`、SB OFF、HVCI ON。单卡 n=1；不同 OEM VBIOS/板卡仍需逐卡读回。
6. **与 D#358 全 DEF 1650 SUPER 的对照**：本卡两处切口 `GPC0.TPC0`/`GPC1.TPC0` 的 `OPT` 为 1、`DEFECTIVE`/`DISABLE_CP` 为 0，属健康 `[OFF]`，故 `all-off` 回收成功；D#358 那张两个切口均为 `[DEF]`，不在 `all-off` 可回收集合内，两者不矛盾。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| [`issue-413-body.md`](issue-413-body.md) | issue 正文快照（2026-12-29 初始报告） | 4,194 | `a66a829e5a80a91b023f27f137f1bc4d480eee00607010b4bc7554c6af424bb5` |
| [`comment-8214034368.md`](comment-8214034368.md) | 报告者 2026-12-30 补附件评论快照 | 1,455 | `bb996eabff47d7e3aba813430676b41c172dd8fccfb315df75feb574e8d837c6` |
| [`loader.log`](loader.log) | EFI 事务完整日志 | 89,389 | `6320e53e734b807be96d3b1a05bc017d692feb3f874471b6fde11ba1b0ac5b38` |
| [`ssdiag.txt`](ssdiag.txt) | 系统内 ssdiag 输出（**v0.8.24 旧版**） | 45,174 | `d927c9e7bfb55c883c83ba223d6931a3a87b45273f707e9e5203b1e12abaadbf` |
| [`ssdiag_inventory.txt`](ssdiag_inventory.txt) | ssdiag `--inventory` 输出（v0.8.24） | 3,928 | `cea985bc6a05f68980f43eae58b64d454d64e935f0e0175413b301057e0e14e6` |
| [`tx_and_markers.zip`](tx_and_markers.zip) | `tx.ini` + `nvuu-stick.json` + `gsp-gate.txt` 原始压缩包 | 969 | `380bf7fe5b09dc2b06daae2ffa424d4ffe6721a60cb2fe526cf56966f43af911` |
| [`gpuz-1650s.jpg`](gpuz-1650s.jpg) | GPU-Z 2.72.0 屏摄（3024×4032） | 6,566,928 | `a101cf7f5d6c0d13252539f74fb66bd49a79fc77a8d3c788d02ec5ff236ecb3e` |
| [`IMG_2568.jpg`](IMG_2568.jpg) | 3DMark Time Spy 分数照片（1017×399） | 85,466 | `54f25530ec9d1d26eddaa3301c3f4083e2917b3fa55045dbfe5e2c9d327ec957` |
| [`IMG_2569.jpg`](IMG_2569.jpg) | 3DMark Time Spy 分数照片（1204×909） | 218,200 | `dc714b1879493bd40ab77f54432fb970ac5af45fb190ac6f17d8d20a4f58c44a` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上 9 个文件 SHA-256 清单（不含 README/SHA256SUMS） | — | — |

附件均为报告者公开 issue 原文，未重编码/未修改字节；`gpuz-1650s.jpg` 为手机屏摄，EXIF 无 GPS/序列号；`IMG_2568/2569` 仅日期/分辨率 EXIF。

## 关联

- TU116 / GTX 16 标准路径：`docs/compatibility.md` TU116/TU117 行（2026-12-29 更新）、`docs/credits.md` §3c（cmp30hx-unlocker）、`tools/ssdiag/README.md` 0.9.13 TU11x verdict 修复
- 同 TU116 早期历史记录：#151（1f82）、#246、#280（21c4）、#286（1f83）
- 同卡型全 DEF 对照：D#358 评论 20831450（`d358-tu116-1650s-all-def-1228`）
- #415（TU104 整 GPC 两段式 FLR，另线）
