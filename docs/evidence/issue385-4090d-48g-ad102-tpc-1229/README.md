# Issue #385 — RTX 4090 D 48GB（AD102 `2685`）只读 TPC 矩阵：57/72 TPC = 114/144 SM，9 个切口全为 fuse/OFF，0 RECONF（2026-12-29）

来源：[issue #385](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/385)（报告者 `sdqq1234`，2026-12-29T08:43:55Z；归档日期 2026-12-30）

## 结论先行

- **GPU/平台**：MSI GeForce RTX 4090 D 48GB 魔改（`10de:2685`，SUBSYS `169710DE`，BDF `01:00.0`，VBIOS `95.02.74.00.0c`，AD102 `PMC_BOOT_0=0x192000a1`，`FB_SIZE_MIB=0xbff4` = 49140 MiB）；MSI PRO X870-P WIFI（MS-7E47，BIOS `1.A20`）+ Ryzen 9 9950X3D + 64 GiB DDR4-6000；Windows 11 26H2 `26300.10251` + NVIDIA `32.0.16.2147`（621.47，LEGACY，`EnableGpuFirmware` 未设）；SB off、HVCI off、VBS unverified、SDEV absent；ReBAR ON（BAR1 32768 MiB，size_idx 15）。
- **只读 TPC 矩阵**（`ssdiag 0.9.12`，管理员，read-only；无 EFI loader 日志、无解锁写操作）：
  - **57/72 TPC 活动 = 114/144 SM**（AD102 12 GPC × 6 TPC × 2 SM）；
  - `STATUS = OPT = [0x3f,0x1,0x1,0x1,0x1,0x1,0x1,0x1,0x1,0x1,0,0]`，`CTRL = RECONF = OVR = 全 0`，`DEFECTIVE = DISABLE_CP = 全 0`；
  - **GPC0 整组禁用**（`STATUS=0x3f`、`STAT_GPC=0x1`、`OPT_GPC_DISABLE=0x1`、`OPT_GPC_DEFECTIVE=0x0`，6 TPC / 12 SM 缺位）；
  - **GPC1..GPC9 各缺 `TPC0`**（9 个 `[OFF]`，`OPT=0x1`），GPC10/GPC11 满 6/6 TPC（各 12 SM）；
  - **cuts: 9 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF, 6 TPC in GPC-disabled rows**；所有 9 个 OFF TPC 都是 `OPT=1/RECONF=0` 的 fuse/OPT 层，不是 OVR 可取消的 plain RECONF。
- **读回状态**：`FEAT_PLM=0xffffff8f`、SS0/SS1=`0`、`READOUT_1=0x00410080`；`VERDICT [ada]: NOT_UNLOCKED`；`CANARY: cleared + SS gone`（报告者未做 EFI 事务，本次启动前已有 reset；非解锁失败）。
- **结论**：当前 40 系 OVR race 只能取消 plain RECONF 切口，无法处理 fuses/OPT 层；`gpc_unlock` 为 Turing-only 两段式路径、不适用于 AD102。因此该卡当前没有可软件回收的 TPC 开核切口，等待后续是否出现解锁 40 系 OFF/OPT 熔丝层的机制。
- **不影响主解锁支持矩阵**：`ssdiag` 本次为只读采样，未跑 EFI 事务；`VERDICT [ada]: NOT_UNLOCKED` 仅表示本 boot 未应用主解锁（canary cleared、SS 为 0）。4090 D `2685` 仍在 Ada 主解锁（SS/算力解锁）支持范围内；本档只记录「无 plain RECONF 可回收 TPC」这一 TPC 开核负样本。

## 原始附件

- [`ssdiag-tpc-4090d-48g.png`](ssdiag-tpc-4090d-48g.png)：issue 正文内嵌截图（694×325，TPC 矩阵与 verdict）。
- [`ssdiag-tpc-20261229.txt`](ssdiag-tpc-20261229.txt)：完整 `ssdiag 0.9.12` 输出（59,112 B），含 inventory、BAR/ReBAR、TPC 矩阵、寄存器读数与 `[PASS] TPC scan` / `VERDICT [ada]: NOT_UNLOCKED`。

## 关键原文

```text
GPU 1: NVIDIA GeForce RTX 4090 D
GPU 1 PCI: 10de:2685 SUBSYS 169710DE BDF 01:00.0
GPU 1 VBIOS: 95.02.74.00.0c (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)

TPC die: AD102 (PMC_BOOT_0=0x192000a1 die=0x192; 12 GPC x 6 TPC x 2 SM = 72 TPC / 144 SM full die)
STATUS=[0x0000003f, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000000, 0x00000000]
OPT=   [0x0000003f, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000000, 0x00000000]
CTRL=[0x00000000 x 12]
STAT_GPC=0x00000001
DEFECTIVE=[0x00000000 x 12] DISABLE_CP=[0x00000000 x 12] RECONF=[0x00000000 x 12] OVR=[0x00000000 x 12]
OPT_GPC_DISABLE=0x00000001  OPT_GPC_DEFECTIVE=0x00000000

  total: 57/72 TPC active = 114/144 SM (AD102: 12 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 9 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF, 6 TPC in GPC-disabled rows
  [PASS] TPC scan: active=57/72 TPC = 114/144 SM (AD102; 12 GPC x 6 TPC x 2 SM)
  experimentability: 9 OFF candidate(s) [9 fuse/OFF yellow, 0 RECONF orange], 0 DEF protected, 6 TPC in GPC-disabled rows, 0 DEF/CP-unmapped
VERDICT [ada]: NOT_UNLOCKED
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
```

## 判读与限制

1. **干净的全 OPT/fuse 负样本**：9 个 TPC OFF 均为 `OPT=1 / RECONF=0`，OVR island 全 0，`TPC_RECFG_*` 全 0；与 #414 AD104 的 `GPC0.TPC0` OPT 层不可软清一致。GPC0 整组禁用额外被 `OPT_GPC_DISABLE` 门控，不是 plain RECONF 或 DEF。
2. **4090 D 48GB 识别**：`10de:2685`、VBIOS `95.02.74.00.0c`，`FB_SIZE_MIB=0xbff4`（49140 MiB）与 48GB 魔改一致；BAR1 32 GiB 活窗但可用显存更大（`PLATFORM-REBAR ... target 16/10 = 65536 MiB` 未在 mask 中广告）。
3. **证据边界**：仅一份 `ssdiag 0.9.12` 只读采样（附截图与完整 txt）；无 EFI loader 日志、无 `--ovr-race` 或任何写操作、无性能/长稳；报告者文字仅「没有可解锁的，都被切了」，与矩阵一致。`v0.9.12` 无新版本部分提示，核心 TPC 矩阵与 `0.9.13` 同源。
4. **不是 `NOT_UNLOCKED` 错误，也不改变主解锁支持矩阵**：ssdiag 的 `NOT_UNLOCKED` 是因为本 boot 未执行主解锁事务（canary cleared、SS 全 0）；本卡的 TPC 不可回收结论来自 9 个 OPT cut，而非事务失败。主解锁（SS/算力）支持不受影响，本档只是 TPC 开核/OVR 负样本。

## 归档文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`ssdiag-tpc-4090d-48g.png`](ssdiag-tpc-4090d-48g.png) | Issue 内嵌 TPC 矩阵截图（694×325） | `cc3f478f0c6ddb8fb805789031065b57a2ab6c30373a02ed6bccfffdca9f9136` |
| [`ssdiag-tpc-20261229.txt`](ssdiag-tpc-20261229.txt) | 完整 `ssdiag 0.9.12` 只读输出（59,112 B） | `94a459e3f1b0e1220d225eff9153b1490134b49cbe16fcb24bab2dbe39b9ac24` |

`SHA256SUMS.txt` 覆盖以上两文件。原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/385>。

## 关联

- 同 AD102 4090/4090D 记录：D#386（4090 `2684` 解锁 + LLM 负载）、#370（48GB 改装 4090 `2684`）、#237 评论 8155594357/8158901444（AD102 OVR 切口）、#367（三卡 4090 A/B）。
- Ada OVR/机制：`docs/faq.md` Ada OVR 节、`docs/compatibility{,.en}.md` AD102 节、#414（AD104 OPT 层不可软清负结果）。
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD102 节）
- 维护者回复：[#385 comment 8213499705](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/385#issuecomment-8213499705)（2026-12-30：已归档，说明全 fuse/OFF 无当前 TPC 开核路径、不影响主解锁支持、等待 40 系 OFF/OPT 机制）
