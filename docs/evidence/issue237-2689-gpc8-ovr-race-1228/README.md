# Issue #237 评论 8155594357 — AD102 RTX 4070 Ti SUPER（`2689`）Gigabyte：高位 GPC8.TPC0 OVR 三明治首次实机成功（66→68 SM / 33→34 TPC）

来源：[Issue #237 评论 8155594357](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-8155594357)（报告者 `rishi438`，2026-12-28T15:43:01Z）
归档日期：2026-12-28

## 结论先行

- **Gigabyte RTX 4070 Ti SUPER 16 GB（AD102 `10de:2689`，SUBSYS `41621458`，BDF `01:00.0`，VBIOS `95.02.6c.00.32`）** 在 Windows 11 26H2 `26300.10251` + 驱动 `32.0.16.2147`（621.47，LEGACY）上，按 rc5 双门载荷 + `ssdiag 0.9.5` 路线执行 `--ovr-race --sync-wpr --select 2689 --gpc 8`，**`RESULT=RACE-OK`**，设备 PnP **`problem=0`**，回收高位槽位 **`GPC8.TPC0`**（`RECONF 0x82121C=1`、`OVR 0x820A60=0→1`、`DEF 0x8210A4=0`、`DISABLE_CP 0x821264=0`），**33→34 TPC / 66→68 SM**。
- **首个高位 GPC（GPC6..11）OVR 写入实机成功记录**：`ssdiag 0.9.5` 的 12 槽高 GPC 地址表此前仅由公开 dump 交叉验证（[rc5 发布说明](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc5) 明确标注高槽 OVR 写入无真机样本）；本条以 `GPC8.TPC0` 的 arm/drop/restore 全过程、post-race 寄存器读回与 GPU-Z 8704 shader 验证该地址表在写路径上成立。
- **厂态切割完整形态**：GPC0–GPC5 为整 GPC 禁用（`OPT_DISABLE=0x3f` × 6，共 36 TPC 关闭，OVR 不可回收）；`GPC6.TPC0` 与 `GPC7.TPC0` 为 OPT 切口（`OPT_DISABLE=0x1`，OVR 不可回收）；**`GPC8.TPC0` 为唯一 plain `[REC]` 切口**（`RECONF=1, OVR=0, STATUS=1`）。解锁后矩阵合计 **34/72 TPC = 68/144 SM**，仍有 2 个 OPT OFF、0 个 DEF、0 个 RECONF、36 TPC 在整 GPC 禁用行。
- **时序**：Windows Legacy 默认 `WPR_ALLOW_WRITE (0x1fa818)` anchor → `T_gsp` 为 `+822.542 ms`；drop 在 `T_gsp+90.002 ms`（`+912.544 ms`）；WPR1 lock 为 `+934.542 ms`（**drop→lock margin 22.000 ms**）；restore 在 `WPR1-lock+1.002 ms`（`+935.544 ms`）；最后 `problem=0`、driver service removed。
- **post-unlock 读回**：`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`；`RECONFIG_PLM (0x8200d8)=0xffffffff (OPEN)`；`GPC8` `STATUS_OPT_TPC_GPC[8]=0`、`OVR[8]=1`；`GR_UNIT_TPC sum=34` 与 `STATUS` sum 一致；`CANARY intact`；`VERDICT [ada]: UNLOCKED`；GPU-Z 显示 **8704 shaders / 272 TMUs / 96 ROPs**（stock 66 SM = 8448）。
- 报告者明确：**卡运行在 stock clocks；计算正确性与长期稳定性测试待做**。本条只有单卡、单次解锁读回与 GPU-Z，无性能 A/B、无锁定态完整 `ssdiag`、无 `loader.log`、无 S3/S4/长稳数据。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `rishi438` |
| GPU | Gigabyte NVIDIA GeForce RTX 4070 Ti SUPER 16 GB；日志 die 判定 **AD102** `10de:2689`，SUBSYS `41621458`，BDF `01:00.0`，REV A1 |
| VBIOS / 驱动 | VBIOS `95.02.6c.00.32`（GPU-Z 显示 `95.02.6C.00.32`，UEFI）；驱动 `32.0.16.2147`（621.47，dated 2026-11-28），`EnableGpuFirmware` unset = **LEGACY**；GPU-Z 标注 DCH / Win11 64 |
| 主机 | MSI MS-7E24（B650M GAMING PLUS WIFI），BIOS `1.E4`（2026-12-02）；AMD Ryzen 7 9700X（8C/16T）；32 GB（2×16 GB DDR5-6000） |
| OS | Windows 11 26H2 build `26300.10251`；AMD iGPU `1002:13c0` 同时在场 |
| 平台状态 | Secure Boot **OFF**；HVCI ON（runtime CodeIntegrity clear）；vulnerable-driver blocklist ON；VBS unverified；Secure Launch not provisioned；SDEV absent；`EnableRuntimePowerManagement = absent`（默认允许 runtime D3） |
| ReBAR / BAR1 | BIOS ReBAR 16384 MiB（`size_idx 14`，GPU-Z `Resizable BAR Enabled`）；`usable FB 16376 MiB`、`needs_rebar=no`；`[PASS] ReBAR` |
| 工具 | 官方 rc5 路线：`v67-ad102-feat-reconf-open.bin`（改名 `\v67-ad102-four-plm.bin`，64,000 B，SHA-256 `70ccc1cee0ab39667b08c031c1ae72f3847b74039de277d13fcfb7bbf6241560`）+ 空文件 `\tx-ada-feat-only.txt`（报告者按维护者给出的 `make-usbroot.ps1 -Family ad102` 流程操作）；`ssdiag-x86_64-windows-0.9.5.exe` |
| 卡状态/样本 | 单卡、单次解锁；stock clocks；`ssdiag` 读回后 `driver service removed (remove-when-done)`（pmxdrv 已卸载） |

## 操作过程

1. 按 issue #237 评论中的 rc5 双门载荷流程制盘并引导：loader 仅打开 `FEAT_PLM (0x823804)=0xffffffff` 和 `RECONFIG_PLM (0x8200d8)=0xffffffff`，交棒时 `OVR=0`、WPRCFG/WPR 保持 stock。
2. Windows Legacy 管理员终端执行 `ssdiag 0.9.5 --select 2689` 只读核对 `RECONFIG_PLM` OPEN、`GPC8.TPC0 [REC]` 与 `GPC6/GPC7.TPC0 [OFF]`。
3. 执行 `.\ssdiag-x86_64-windows-0.9.5.exe --ovr-race --sync-wpr --select 2689 --gpc 8`：工具自动 `pnputil /disable-device`（`problem=22`）→ Phase 1 arm → `pnputil /enable-device` → Phase 2 drop → WPR1 lock 后 Phase 3 restore → 校验 `problem=0`。
4. 再跑只读 `ssdiag 0.9.5` 存 post-unlock 读回文件，并截图 GPU-Z 2.72.0。

## 附件

| 文件 | 说明 | 大小 / 行数 | SHA-256 | 原 URL |
| --- | --- | --- | --- | --- |
| [AD102_ovr_race.txt](AD102_ovr_race.txt) | `ssdiag 0.9.5 --ovr-race --sync-wpr --select 2689 --gpc 8` 完整输出（PCI instance 后缀已由报告者脱敏） | 3,292 B / 42 行 | `1bb7f189e51d62ec5ad27822459c8e5cf532ed0a1dade5a9294d1ee12bc80421` | [GitHub attachment](https://github.com/user-attachments/files/36934910/AD102_ovr_race.txt) |
| [AD102_post_unlock.txt](AD102_post_unlock.txt) | 解锁后只读 `ssdiag 0.9.5` 完整输出（PDI 与 PCI instance 已由报告者脱敏，其余诊断值保留） | 51,173 B / 660 行 | `22397b291e05cccc6a9f54d0625dfbc0800d9d0dedd26de4143d902d3b872bb4` | [GitHub attachment](https://github.com/user-attachments/files/36934911/AD102_post_unlock.txt) |
| [gpu-z.png](gpu-z.png) | GPU-Z 2.72.0 截图（Graphics Card 页） | 73,177 B / 560×675 RGBA PNG | `de0a16bd68aedb5ec19572268826a96ead2bda10094c4a8160249921e07302f6` | [GitHub asset](https://github.com/user-attachments/assets/85573e86-32c1-4fc3-a2d1-876c604f508e) |

## 解锁前扫描（`AD102_ovr_race.txt` 前半）

```text
.\ssdiag-x86_64-windows-0.9.5.exe --ovr-race --sync-wpr --select 2689 --gpc 8
ovr-race: PCI\VEN_10DE&DEV_2689&SUBSYS_41621458&REV_A1\[REDACTED_INSTANCE_ID] BAR0=0xde000000 PMC_BOOT_0=0x192000a1 family=ada RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     [OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]
  GPC 0  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 1  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 2  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 3  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 4  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 5  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 6  0x00000001 0x00000000 0x00000000 0x00000000 0x00000001
  GPC 7  0x00000001 0x00000000 0x00000000 0x00000000 0x00000001
  GPC 8  0x00000000 0x00000001 0x00000000 0x00000000 0x00000001
  GPC 9  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC10  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC11  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  plan: GPC8 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0
```

- 槽位对应：GPC0–GPC5 整 GPC 禁用；`GPC6`/`GPC7` TPC0 为 OPT cut（`OPT_DIS=1`、`STATUS=1`、`RECONF=0`，OVR 不能回收）；**`GPC8` TPC0 为 plain RECONF cut**（`RECONF=1`、`OVR=0`、`STATUS=1`）；GPC9–GPC11 全开（6 TPC 各）。
- 解锁前合计 33 TPC / 66 SM（GPC6 5 + GPC7 5 + GPC8 5 + GPC9–11 18 = 33）；GPC8.TPC0 为唯一可执行 OVR 的目标。

## OVR race 日志（`AD102_ovr_race.txt` 全文）

```text
Public sharing copy of the race output pasted into chat. PCI instance suffix redacted; command and diagnostic values preserved.
.\ssdiag-x86_64-windows-0.9.5.exe --ovr-race --sync-wpr --select 2689 --gpc 8
ovr-race: PCI\VEN_10DE&DEV_2689&SUBSYS_41621458&REV_A1\[REDACTED_INSTANCE_ID] BAR0=0xde000000 PMC_BOOT_0=0x192000a1 family=ada RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     [OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]
  GPC 0  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 1  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 2  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 3  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 4  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 5  0x0000003f 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 6  0x00000001 0x00000000 0x00000000 0x00000000 0x00000001
  GPC 7  0x00000001 0x00000000 0x00000000 0x00000000 0x00000001
  GPC 8  0x00000000 0x00000001 0x00000000 0x00000000 0x00000001
  GPC 9  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC10  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC11  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  plan: GPC8 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0
  device PnP: live (status=0x0180200a problem=0); disabling at stock OVR=0 with pnputil /disable-device ...
Microsoft PnP Utility

Disabling device:          PCI\VEN_10DE&DEV_2689&SUBSYS_41621458&REV_A1\[REDACTED_INSTANCE_ID]
Device disabled successfully.

  device PnP before trigger: disabled (status=0x01802400 problem=22) - default trigger is pnputil /enable-device
  PHASE 1 arm: GPC8 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
  timing: WPR-SYNC T_gsp+90ms -> drop, WPR1-lock+1ms -> restore (offset 0x1fa818, value 0x08000800, lock_mask 0x80, timeout 15000ms)
  priority: process=HIGH_PRIORITY_CLASS thread=TIME_CRITICAL (Windows quantum/preemption can still interrupt user-mode polling)
  trigger: pnputil /enable-device PCI\VEN_10DE&DEV_2689&SUBSYS_41621458&REV_A1\[REDACTED_INSTANCE_ID]
  [+0.000ms] trigger spawned: pnputil /enable-device PCI\VEN_10DE&DEV_2689&SUBSYS_41621458&REV_A1\[REDACTED_INSTANCE_ID]
  [+0.000ms] WPR baseline: sync(0x1fa818)=0x08000000 WPR1_LO=0x1ffffe00
  [+822.542ms] WPR sync reg(0x1fa818) 0x08000000 -> 0x08000800
  [+822.542ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
  [+912.544ms] PHASE 2 drop (T_gsp+90.002ms): GPC8 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
  [+934.542ms] WPR sync reg(0x1fa818) 0x08000800 -> 0x08000880
  [+934.542ms] WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x03fafe00
  [+934.542ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 22.000ms)
  [+935.544ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC8 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
  [+935.556ms] trigger exit: Some(0)
  final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x192000a1 OK
  device PnP after trigger: status=0x0180200a problem=0
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
driver service removed (remove-when-done)
```

- Phase 1 arm `GPC8 OVR=1` → `STATUS=0`；Phase 2 drop at `T_gsp+90.002 ms` → `OVR=0` / `STATUS=1`；WPR1 lock 后 drop→lock margin **22.000 ms**（2705 Windows Legacy 为 24.5 ms、4080 Windows Legacy 为 21.0 ms）；Phase 3 restore at lock+1.002 ms → `OVR=1` / `STATUS=0`；触发后 PnP `problem=0`、`RESULT=RACE-OK`。
- 时间线（从触发 spawn 起）：`T_gsp` 822.542 ms → drop 912.544 ms（+90.002）→ WPR1 lock 934.542 ms（margin 22.000）→ restore 935.544 ms（+1.002）；`trigger exit Some(0)` 935.556 ms。

## 解锁后读回（`AD102_post_unlock.txt` 关键摘录）

```text
===== GPU 1/1: PCI\VEN_10DE&DEV_2689&SUBSYS_41621458&REV_A1\[REDACTED_INSTANCE_ID] =====
GPU 1 VBIOS: 95.02.6c.00.32 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI) = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot = OFF
PLATFORM-REBAR: GPU 01:00.0 usable FB 16376 MiB (FB_SIZE_MIB 0x00003ff8) needs_rebar=no (live BAR1 16384 MiB vs usable FB 16376 MiB; target pair 14/8 = 16384 MiB)
0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffffff (OPEN)
0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [0*]
0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
0x008200d8=0xffffffff (OPEN)
...
STATUS=[0x0000003f, 0x0000003f, 0x0000003f, 0x0000003f, 0x0000003f, 0x0000003f, 0x00000001, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000000]
OPT=[0x0000003f, 0x0000003f, 0x0000003f, 0x0000003f, 0x0000003f, 0x0000003f, 0x00000001, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000000]
...
RECONF=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
OVR=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
...
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  ...
  GPC5  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC6  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC7  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC8  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC9  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC10 [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC11 [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 34/72 TPC active = 68/144 SM (AD102: 12 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 2 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF, 36 TPC in GPC-disabled rows
...
  GR_UNIT_TPC sum=34 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=34/72 (MATCH)
...
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

补充逐值：

- `TPC_RECFG_MAP`（GPC6..11 @ `0x820B94,0x821218,0x82121C,0x821238,0x82123C,0x82125C`）：`0x00000000 0x00000000 0x00000001 0x00000000 0x00000000 0x00000000`，即 **`GPC8 RECONF 0x82121C=1`**。
- `STATUS`/`OPT` 数组第 8 槽（GPC8）均为 `0`；`TPC_GPC 0x00820c58 = 0x00000000`（改前扫描为 STATUS `0x00000001`）。
- `GR_GPC_WINDOW` dense unit2→GPC8：`UNITS 0x00512608=0x00440006 tpc=6`（改前应为 tpc=5；见 `gr_plan` 段）；`GR_UNIT_TPC sum=34` 与 STATUS sum 一致。
- `RECONFIG_PLM (0x8200d8)=0xffffffff`，`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`；`FUSE state: EN_SW_OVERRIDE=1 OPT_FEATURE_FUSES_OVERRIDE_DISABLE=0`。
- 注意原始层中 `RECONF[8]=1` 与 `OVR[8]=1` 同时存在（OVR 抵消 RECONF），所以有效矩阵显示 `GPC8` 全 `[ON]`、`cuts: 0 RECONF`；`OVR=1` 是运行中的解锁状态，断电即恢复。
- `CANARY_A/B (loader-written) = 0x0164c0de/0x0165cafe -> intact`；`ssdiag` 结论 `VERDICT [ada]: UNLOCKED`。
- `BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14`；`[PASS] ReBAR`。

## GPU-Z 截图（`gpu-z.png`）

GPU-Z 2.72.0（Graphics Card 页，560×675）显示：

- Name `NVIDIA GeForce RTX 4070 Ti SUPER`，GPU **AD102**，Revision A1，5 nm，Die Size 609 mm²，Release Date Jun 10, 2024，Transistors 76300M；
- BIOS Version `95.02.6C.00.32`，Subvendor **Gigabyte**，Device ID `10DE 2689 - 1458 4162`；
- **ROPs/TMUs 96 / 272**，**Shaders 8704 Unified**（= 68 SM × 128；stock 66 SM = 8448），Bus Width 256-bit，Memory Size 16384 MB，Bandwidth 672.3 GB/s；
- Driver `32.0.16.2147 (NVIDIA 621.47) DCH / Win11 64`，GPU Clock 2340 MHz / Boost 2655 MHz（Default 相同，未超频）；
- `Resizable BAR` 显示 **Enabled**；Computing OpenCL/CUDA/DirectCompute/DirectML 勾选；Vulkan/Ray Tracing/PhysX/OpenGL 4.6 勾选。

## 判读与限制

1. **高 GPC 槽位的首次 OVR 实机证实**：本条是 `GPC8.TPC0 [REC]`（`RECONF 0x82121C`、`OVR 0x820A60`、`DEF 0x8210A4`、`DISABLE_CP 0x821264`）在 Windows Legacy 下完成 arm/drop/restore 并通过 post-race 读回与 GPU-Z 的独立验证；与 4080（`2704`，GPC1.TPC0）、4070 Ti SUPER（`2705`，GPC2.TPC0）的低位 GPC 形成对照。rc5 发布说明对 GPC6..11 高槽写路径的“无真机 OVR 写入验证”限制已被本条解除至少对 GPC8 的部分。
2. **回收上限符合公式**：`GPC0–5` 整 GPC 禁用（36 TPC）和 `GPC6/7.TPC0` 的 OPT 切口（2 TPC）均不受 OVR 影响；OVR 只取消 `GPC8.TPC0` 的 plain RECONF 项，所以停在 **34/72 TPC = 68/144 SM**，而不是 72 SM；`cuts: 2 fuse/OFF, 0 RECONF, 0 DEF, 36 TPC in GPC-disabled rows` 与 `STATUS = OPT | (RECONF & ~OVR) | CTRL` 一致。
3. **无性能与正确性数据**：报告者明说卡在 stock clocks，计算正确性/长期稳定性待测；本档没有 CUDA 精度校验、CUDA SM/%smid 枚举、GEMM/应用 A/B、功耗/温度/风扇、Xid/WHEA 或长稳记录。GPU-Z 8704 shaders 是显示驱动枚举读数，不是 CUDA 正确性证明。
4. **无 loader/EFI 日志与完整前态 dump**：附件只有 race 输出、post-unlock `ssdiag` 与 GPU-Z；没有 policy 标记文件、`loader.log`、`tx.ini`、锁定态完整 `ssdiag`。解锁前状态仅由 race 自带 12 槽 GPC scan 与 post-unlock 反推；报告者按维护者先前的 rc5 双门载荷指令操作，但 `PROVENANCE MISMATCH`/`FEAT-ONLY arm` 等 loader 行未附。
5. **平台与持久性边界**：`EnableRuntimePowerManagement = absent`（默认允许 runtime D3），采样时 canary intact、双 PMCSR D0；**S3/S4/热重启/冷启重放、RTD3 回锁、Linux 均未测**；`driver service removed (remove-when-done)` 表明驱动已卸载，无运行中服务残留验证。HVCI ON（runtime clear）、blocklist ON、Secure Boot OFF，VBS unverified，Secure Launch not provisioned。
6. **样本量与来源**：单卡、单次；报告者下载附件为公开分享副本（PCI instance 后缀和 PDI 脱敏），其余原始哈希/大小已对上；无额外原始日志。`ssdiag 0.9.5` 内部平台校验全部跑完，`driver service removed` 正常退出。

## 原文（评论 8155594357 新内容；评论开头引用了维护者先前的操作说明）

> Success! GPC8.TPC0 OVR unlock worked on my Gigabyte AD102 RTX 4070 Ti SUPER (10DE:2689) using your instructions.
>
> - RESULT=RACE-OK
> - Device PnP problem=0
> - Drop-to-lock margin: 22 ms
> - GPC8 OVR=1, STATUS=0
> - GR_UNIT_TPC sum=34, matching STATUS
> - CANARY intact
> - GPU-Z confirms 8,704 shaders and 272 TMUs
>
> The card is running at stock clocks. Attached are the race log, post-unlock readback and GPU-Z screenshot.
>
> Computational accuracy and long-term stability testing are pending.
>
> Thank you for the detailed instructions!
>
> [AD102_post_unlock.txt](https://github.com/user-attachments/files/36934911/AD102_post_unlock.txt)
> [AD102_ovr_race.txt](https://github.com/user-attachments/files/36934910/AD102_ovr_race.txt)

## 关联

- 同 issue 低位 GPC OVR 记录：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)（AD103 `2705`，GPC2.TPC0，66→68 SM）；[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)（AD103 `2704`，GPC1.TPC0，76→78 SM）
- OVR 双平面机制与高 GPC 地址表：[cmp-fuse-shadow.md](../../cmp-fuse-shadow.md) §13；[rc5 release notes](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc5)（0.9.5 高 GPC 地址补全与 `v67-ad102-feat-reconf-open.bin`）
- 文档更新：`docs/community-reports{,.en}.md`（新增 #237 评论 8155594357 行）、`docs/compatibility{,.en}.md`（AD102 节）、`docs/cmp-fuse-shadow.md` §13
