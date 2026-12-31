# D#358 评论 20905591 — MSI RTX 2070 SUPER 8GB（TU104 `1e84`）：rc6 `tpc_unlock=all-off` 回收 4 个健康 OFF → 24/24 TPC / 48/48 SM（2026-12-30）

来源：[Discussion #358 评论 20905591](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20905591)（报告者 `TruElysia02`，2026-12-30T09:42:40Z；归档日期 2026-12-30）

## 结论先行

- **GPU/平台**：MSI GeForce RTX 2070 SUPER 8GB，TU104 `10de:1e84`（SUBSYS `C7261462`，BDF `01:00.0`，`PMC_BOOT_0=0x164000a1`，VBIOS `90.04.76.40.90`，PCIe Gen3 x16）；ASUS TUF GAMING B660M-PLUS WIFI D4（BIOS 4003）+ i7-12700 + 32 GB DDR4；Windows 11 25H2 `26200.9168` + NVIDIA `616.56` **LEGACY**（`EnableGpuFirmware` 未设）；纯 UEFI（`PREFLIGHT: CSM not detected`），USB FAT32 一次引导。
- **工具/配置**：官方 **v2.3.0-rc6**（构建 `2026-12-29 19:08:06 +08:00`；all-gates 12 写载荷 `v67-tu10x-four-plm.bin`，64,000 B，`fnv1a32=0xa3e49685`，SHA-256 `91065d95…`）+ **`ssdiag 0.9.13`**（SHA-256 `12ba7dac…`）；`tx.ini`：
  ```ini
  chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
  tpc_unlock = all-off
  i_know_what_i_am_doing = 3
  ```
- **厂态拓扑**：**6/6 GPC 全部活动**（`STATUS_OPT_GPC 0x00021c1c=0x00000000`），**20/24 TPC = 40/48 SM**；4 个缺口全部为健康 `[OFF]`（`GPC0.TPC0`、`GPC1.TPC0`、`GPC2.TPC0`、`GPC3.TPC0`；`OPT=1, CTRL=0, DEF=0, DISABLE_CP=0`），**0 DEF / 0 RECONF**。
- **解锁结果**：`tpc_unlock=all-off` 回收全部 4 个健康 OFF → **24/24 TPC = 48/48 SM（3072 CUDA）**。EFI：`TPC-EDIT: RESULT OK - active TPC 20 -> 24, SM 40 -> 48; EN_SW_OVERRIDE=1`，`POST-GOP` SS/PLM/canary 读回 intact，`HANDOFF-OUT ... tu10x:unlock=true`；Windows 同 boot `ssdiag 0.9.13`：`GR_UNIT_TPC sum=24 MATCH`、`VERDICT [turing]: UNLOCKED (override values live)`、`CANARY: intact + SS live`、6 GPC 全部 `4 TPC / 8 SM [ ON]`；CUDA Driver API 由 40 → 48 SM（2560 → 3072 CUDA 核，报告者自述）。
- **同 boot 其他选择器**：SS `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000`；rc6 默认 Quadro override 生效：`QUADRO 0x409654=0x03900888`（was `0x01100080`），`READOUT_0 0x409660=0x000002f3→0x000003c0`；ReBAR 未启用（BAR1 仍 256 MiB）。
- **性能（报告者自述，无原始 3DMark 文件）**：3DMark Time Spy 受控同条件 A/B（均原厂 215 W 功耗墙、默认核心/显存频率）——显卡分 **10,211 → 11,279（+10.46%）**，总分 **10,697 → 11,684（+9.23%）**，CPU 对照 14,648 → 14,672（+0.16%）。另附 240 W（本卡 VBIOS 原生上限，经 NVML 调整）+ 超频对照表，见下文；非原厂条件，不得与受控 A/B 混算。
- **边界**：无 Tensor FP16 GEMM A/B、无 CUDA `%smid` 探针、无长稳烤机/S3/S4 实测；报告者称两次引导均保持 48 SM。完整脱敏日志已随 gist 归档到本目录。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `TruElysia02` |
| GPU | MSI GeForce RTX 2070 SUPER 8GB，TU104 `10de:1e84`（SUBSYS `C7261462`，BDF `01:00.0`，`PMC_BOOT_0=0x164000a1`），VBIOS `90.04.76.40.90`，PCIe Gen3 x16 |
| Die 满配 | TU104：6 GPC × 4 TPC × 2 SM = 24 TPC / 48 SM |
| 主机 | ASUS TUF GAMING B660M-PLUS WIFI D4（BIOS 4003，2026-05-08）+ i7-12700（12C/20T）+ 32 GB DDR4-3200（2×16 GB） |
| 系统/驱动 | Windows 11 25H2 `26200.9168`；NVIDIA `616.56`（`32.0.16.1656`，2026-08-20）**LEGACY**，`EnableGpuFirmware` 未设 |
| 引导/安全 | 纯 UEFI（CSM off），USB FAT32；`ssdiag-after` 报 `Secure Boot = OFF`（见“判读与限制”中的 before/after 差异）；HVCI runtime clear、blocklist ON、SDEV absent、RTD3 policy absent |
| 工具 | 官方 **v2.3.0-rc6**（`BOOTX64.EFI` SHA-256 `2fae1de2…`；`v67-tu10x-four-plm.bin` SHA-256 `91065d95…`，64,000 B，`fnv1a32=0xa3e49685`）；`ssdiag 0.9.13`（SHA-256 `12ba7dac…`） |
| 配置 | `tx.ini`：`chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`、`tpc_unlock = all-off`、`i_know_what_i_am_doing = 3`；SS/Quadro 按 rc6 默认 ON |
| ReBAR | 未启用；`BAR1 base=0x4000000000 aperture=256 MiB live_idx=8`（ssdiag after 报 `[FAIL] ReBAR`，符合预期） |

## 解锁前厂态矩阵（`ssdiag-before-redacted.txt`，只读基线）

```text
STATUS_OPT_GPC 0x00021c1c = 0x00000000 disabled_mask=0x0 active_mask=0x3f active_gpc=6/6 (full-die slots)
GR_UNIT_TPC sum=20 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=20/24 (MATCH)
TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent

      GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
      GPC0   0x00000031  0x00000001  0x00000000  0x00000000  0x00000000
      GPC1   0x00000031  0x00000001  0x00000000  0x00000000  0x00000000
      GPC2   0x00000031  0x00000001  0x00000000  0x00000000  0x00000000
      GPC3   0x00000031  0x00000001  0x00000000  0x00000000  0x00000000
      GPC4   0x00000030  0x00000000  0x00000000  0x00000000  0x00000000
      GPC5   0x00000030  0x00000000  0x00000000  0x00000000  0x00000000
      STAT_GPC=0x00000000
      PTOP_FS_STATUS(0x022470)=0x00000001

        TPC0  TPC1  TPC2  TPC3   active
  GPC0  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC1  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC2  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC3  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC4  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC5  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  total: 20/24 TPC active = 40/48 SM (TU104: 6 GPC x 4 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 4 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
```

- 4 处缺口均为 **活动 GPC 内的健康 OFF**：`GPC0/1/2/3.TPC0`，`OPT=1`、`DEFECTIVE=0`、`DISABLE_CP=0`；`GR_UNIT_TPC sum=20`、`STATUS_OPT_TPC_GPC active=20/24 (MATCH)`、拓扑一致。
- 6/6 GPC 活动（`active_mask=0x3f`），**无整 GPC 禁用**；按规则 `tpc_unlock=all-off` 只回收活动 GPC 内的健康 OFF，本卡正好全部命中。
- 基线 `PLATFORM: Secure Boot = ON`，`CANARY_A/B=0x00000000/0x00000000 -> cleared`、`VERDICT [turing]: NOT_UNLOCKED`（解锁前正常状态）。

## EFI 解锁日志（`loader-redacted.log`，`v2.3.0-rc6`）

关键读回：

```text
[   1622ms] INFO : loader::preflight: PREFLIGHT: CSM not detected (pure UEFI boot)
[   5087ms] INFO : loader: TX: V67 present - unlock mode (family-specific write chain), payload 64000 bytes fnv1a32=0xa3e49685
[   5102ms] INFO : loader: TX: payload fnv1a32=0xa3e49685 matches the pinned image (tu10x all-gates 12-write)
[   2830ms] INFO : loader::sample: SAMPLE FEAT_READOUT_1 = 0xbadf5040 (0 = all selectors full; nonzero = fuse mirror, see docs/blackwell-gb20x-status.md)
[   7228ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 (Turing 0x4096xx block)
[   7234ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00000000 (0 = full speed; badf5040 = PLM still closed)
[   7265ms] INFO : loader::tx_booter: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[   7272ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x01100080) READOUT_0 0x409660=0x000002f3->0x000003c0
[   8144ms] INFO : loader::cmp_fuse_host: TPC-EDIT: PLAN auto=all-off requested_unlock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] requested_lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] resolved_unlock=[0x1,0x1,0x1,0x1,0x0,0x0,0x0] resolved_lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] changed=true
[   8151ms] INFO : loader::cmp_fuse_host: TPC-EDIT: STATUS before=[0x31,0x31,0x31,0x31,0x30,0x30,0x0] after=[0x30,0x30,0x30,0x30,0x30,0x30,0x0] active_tpcs=20->24 active_sms=40->48 STAT_GPC before=0x0 after=0x0 PTOP_FS before=0x1 after=0x0
[   8151ms] INFO : loader::cmp_fuse_host: TPC-EDIT: DEFECTIVE before=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] DISABLE_CP before=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0]
[   8151ms] INFO : loader::cmp_fuse_host: TPC-EDIT: SENSE DEBUGCTRL before=0x00000000 armed_rb=0x00000020 used=0x00000020 after_rb=0x00000000 FUSE_CTRL after_cmd=0xc0060000 at_idle=0xc0040000 nonidle=true polls=6 shadows_changed=21 resense_cleared=false resense_restore_ok=None
[   8151ms] INFO : loader::cmp_fuse_host: TPC-EDIT: SHADOWS restored=8 failed=0 non_overridable_dropped=2 non_overridable_after=[0x0,0x0] EN_SW 0x0 -> 0x1 DSOV=0xbadf5040 (forced=true) ...
[   8151ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 20 -> 24, SM 40 -> 48; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[   8169ms] INFO : loader::tx: TX-tu10x: FLR skipped (Turing FEAT PLM does not survive FLR - the unlock ships as-is; booter sanitize was the cleanup)
[   8185ms] INFO : loader::tx: CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
[   8697ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[   8724ms] INFO : loader: SELECTOR RESULT: transaction complete
[   8731ms] INFO : loader::tx: HANDOFF-OUT: ... canary=intact(0x0164c0de/0x0165cafe) ... | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true ...
```

- `OPT` 数组 `before=[0x1,0x1,0x1,0x1,0,0,0]` → `after=[0,0,0,0,0,0,0]`；`CTRL`, `DEFECTIVE`, `DISABLE_CP` 前后全 0；`GR-TOPO 0x409604=0x08040006`、`RING_ENUM_GPC=6` 不变。
- `FUSE_WDATA=0`，无 OTP 写；booter 的 `signature DMA never landed` 采样提示在该日志中明确标为 `NOT a rejection signal`（false negative），执行判据是 `POST-BOOT`、selector 读回和 `TX: execution verified`。
- Turing 本次 `FLR skipped`（`FEAT_PLM` 不跨 FLR），解锁以交棒态维持；每次引导需重放（见 gist 与 README 说明）。

## Windows 同 boot `ssdiag 0.9.13` 读回

```text
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000
[PASS] PLM gates (7/8 OPEN, 1 UNREADABLE, 0 CLOSED):
    FEAT_PLM       = 0xffffffff [OPEN]
    DEBUGCTRL_PLM  = 0xffffffff [OPEN]
    XVE_B_PLM      = 0xffffffff [OPEN]
    XP3G_PLM0      = 0xbadf1100 [UNREADABLE:UNDECODED]
    FLOORSWEEP_PLM = 0xffffffff [OPEN]
    PMGR_E5C8_PLM  = 0xffffffff [OPEN]
    PMGR_E2B0_PLM  = 0xffffffff [OPEN]
    PMGR_E2B4_PLM  = 0xffffffff [OPEN]
GR_UNIT_TPC sum=24 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=24/24 (MATCH)
TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent
[PASS] TPC reverse shadow: active_tpcs=24 active_sms=48 (EN_SW_OVERRIDE=0x00000001; TU104 full-die baseline 48 SM)
  GPC0  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC1  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC2  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC3  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC4  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC5  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  total: 24/24 TPC active = 48/48 SM (TU104: 6 GPC x 4 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
[FAIL] ReBAR: BAR1 base=0x4000000000 aperture=256 MiB live_idx=8 (0xbc0=0x00000801 cap_idx=8/8)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

- `ssdiag-after` 的 `PLATFORM: Secure Boot = OFF`；同时确认 `vulnerable-driver blocklist = ON`、`HVCI runtime (CodeIntegrity) = clear`、`SDEV table absent`、`RTD3 policy absent`。
- `ssdiag-before` 为同机解锁前只读基线（`VERDICT [turing]: NOT_UNLOCKED`）；其 `PLATFORM: Secure Boot = ON` 与评论/after 的 `OFF` 不一致，见下节。
- 报告者另以 CUDA Driver API `cuDeviceGetAttribute(MULTIPROCESSOR_COUNT)` 读得 `40 → 48` SM（2560 → 3072 CUDA 核）；未附 CUDA `%smid` 探针日志。

## 性能（报告者自述）

3DMark Time Spy **受控 A/B**（同一卡、原厂 215 W 功耗墙、核心/显存默认频率、无超频）：

| 状态 | 规格 | Time Spy 显卡分 | Time Spy 总分 | CPU 分数（对照） |
| --- | --- | ---: | ---: | ---: |
| Stock（锁定态） | 40 SM / 215 W / 14.0 Gbps | 10,211 | 10,697 | 14,648 |
| **SS + TPC 解锁（无超频）** | **48 SM / 215 W / 14.0 Gbps** | **11,279（+10.46%）** | **11,684（+9.23%）** | 14,672（+0.16%） |

附加超频对照（**非原厂条件，单独标注**；未改电压；240 W 为本卡 VBIOS 原生上限，经 NVML 调整）：

| 配置 | Time Spy 显卡分 | Time Spy 总分 |
| --- | ---: | ---: |
| 48 SM + 240 W（默频） | 11,392 | 11,803 |
| 48 SM + 240 W + 显存 +750 MHz（15.5 Gbps） | 11,697 | 12,074 |
| 48 SM + 240 W + 核心 +90 MHz + 显存 +1000 MHz（16.0 Gbps） | 12,132 | 12,467 |
| 48 SM + 240 W + 核心 +120 MHz + 显存 +1150 MHz（16.3 Gbps） | 12,334 | 12,631 |

- 报告者称最后一行获 3DMark 绿勾认证，全程无报错/花屏；但无原始 3DMark 结果文件或截图随 gist 归档，只有评论内表格。
- 3DMark Time Spy 为光栅/图形基准，**不是 Tensor FP16 GEMM 的吞吐证明**；报告者也明确未做 Tensor GEMM A/B、CUDA `%smid`、长稳与 S3/S4。

## 附件与 SHA-256

Gist 来源：<https://gist.github.com/TruElysia02/33a91d1066932347c9052996fae7f42f>（报告者自行脱敏；本目录为逐字节副本）。

| 文件 | 大小 | 行数 | SHA-256 |
| --- | ---: | ---: | --- |
| [`loader-redacted.log`](loader-redacted.log) | 70,562 B | 644 | `92874c262a433d5fc7f97114261726c39874fc25fb59f91699a780b4ba33a798` |
| [`ssdiag-before-redacted.txt`](ssdiag-before-redacted.txt) | 64,153 B | 837 | `9d155250778b7188879e8f27b754f97808cb446eec53e4942169b7817b9c0c88` |
| [`ssdiag-after-redacted.txt`](ssdiag-after-redacted.txt) | 63,698 B | 832 | `5da4805025b8e7b22e8c9bb16ff9fae5fdf3a68b4c12add01d80fafc5e759526` |
| [`tx.ini`](tx.ini) | 413 B | 11 | `2569f1df221411d9cff43ed69d1509ab61e1a77fbe0a71334d1556e85cc4d858` |

`SHA256SUMS.txt` 与本表一致；日志已由报告者脱敏（磁盘 GUID/MBR 签名、卷标、启动项签名等为 `<REDACTED>`）。本目录未发现用户名、主机名、Windows 路径或密钥材料。

## 判读与限制

1. **与旧 `1e84` 样本的关键差异**：本卡为 `rc6` + `all-off`，厂态 **4 个健康 OFF、0 DEF**，全部回收为 **24/24 TPC = 48/48 SM**；旧档 [d358-1e84-2070s-tpc](../d358-1e84-2070s-tpc/README.md)（Talgitian，rc5）是 **3 健康 OFF + 1 DEF**，回收 3 个得到 **23/24 TPC = 46/48 SM**。同型号同标称 40 SM，缺口构成与可回收上限完全不同，必须逐卡读回。
2. **整 GPC / DEF 边界**：本卡 6/6 GPC 活动、无 DEF，因此 `all-off` 一次清掉全部 4 个 OFF；这不代表所有 40 SM 卡都能满血。若缺口是 `[DEF]` 或整 GPC 禁用，应按 `turing-tpc-unlock-matrix.md` 与 `all-off` 规则保留/跳过，勿强开 DEF。
3. **同 boot 的 SS/Quadro**：`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_0=0x3c0` 与 `QUADRO=0x03900888` 均在 Windows 读回保持；`VERDICT UNLOCKED` 是完整判据（SS + TPC + canary），不是只看 `RESULT OK`。`FLR skipped` 与“每次引导重放”一致，不要误读为永久解锁。
4. **Secure Boot 差异（原样记录）**：评论正文称 `Secure Boot off`，`ssdiag-after` 确认 `OFF`；但 `ssdiag-before-redacted.txt` 报 `Secure Boot = ON`（并带 SB-ON ADVISORY）。两份日志的磁盘/分区计数也不同（before 无 USB 盘，after 多出 `Teclast CoolFlash` 与 `NVUNLOCK` 分区），说明 before/after 不是同一时刻的同一固件安全设置快照；很可能是解锁前采集基线后、为 U 盘启动把 SB 关掉。该差异不影响 Turing 事务路径的判读，但应保留原始日志而不是抹平。
5. **性能证据等级**：Time Spy 受控 A/B 有 CPU 对照基本不变（+0.16%）作旁证，但只有评论内数值、无原始 3DMark 结果文件；超频表为非原厂条件且是报告者自述。82% 的 SM 增幅（40→48）只带来 +10.46% 图形分，说明该基准存在其他瓶颈，不能把 +10.46% 当作 Tensor/GEMM 增益。无 FP16 GEMM A/B、无 CUDA `%smid`、无长稳/S3/S4，只有两次引导保持 48 SM 的报告。
6. **日志完整性**：gist 的 4 个文件完整归档且 SHA-256 记录在 `SHA256SUMS.txt`；`loader-redacted.log` 中 `HANDOFF-OUT` 的 `ss0/ss1/readout1/feat_plm` 显示 `0xbadf5040` 是跨族读回占位（Turing 以 `tu10x:` 行及 `tu10x:unlock=true` 为准），不应误判为回锁。
7. **未启用 ReBAR**：both ssdiag 均显示 BAR1 256 MiB；`tx.ini` 无 `rebar`，评论明确未启用，故本样本不提供 ReBAR/TPC 共存数据。

## 关联

- 同卡型旧样本（不同卡、不同缺口）：[d358-1e84-2070s-tpc](../d358-1e84-2070s-tpc/README.md)
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（TU104 节）、`docs/turing-tpc-unlock-matrix.md`
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20905591>
