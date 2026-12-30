# D#358 评论 20851640 — RTX 4070 SUPER（AD104 `2783`）只读厂态基线：1 fuse/OPT + 1 plain RECONF，0 DEF（2026-12-28）

来源：[Discussion #358 评论 20851640](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20851640)（报告者 `MonaziteC`，2026-12-28T22:58:06Z；归档日期 2026-12-30）

## 结论先行

- **GPU/平台**：NVIDIA GeForce RTX 4070 SUPER（AD104，`PMC_BOOT_0=0x194000a1`），`10de:2783`，SUBSYS `A07E1B4C`，REV_A1，BDF `01:00.0`，VBIOS `95.04.69.40.a8`；驱动 621.24（`32.0.16.2124`，LEGACY，`EnableGpuFirmware` unset）；Windows 11 24H2 `26100.10251`；MSI MPG Z790I EDGE WIFI，Secure Boot OFF，ReBAR 16384 MiB；`ssdiag v0.9.12 --no-rir` 只读、stock、未解锁。
- **拓扑**：5/5 GPC，**28/30 TPC = 56/60 SM**，6/6 LTC（各 4/4 L2 slices）；`cuts: 1 fuse/OFF (GPC0.TPC0), 1 RECONF (GPC1.TPC0), 0 DEF/DISABLE_CP`。
- **矩阵与关键寄存器**：
  - `STATUS=[0x1,0x1,0,0,0]`；`OPT=[0x1,0,0,0,0]`（GPC0.TPC0 fuse/OFF）；`RECONF=[0,0x1,0,0,0]`（GPC1.TPC0 plain RECONF）；`CTRL=[0…]`、`DEFECTIVE=[0…]`、`DISABLE_CP=[0…]`、`OVR=[0…]`；
  - `TPC_DIS 0x820760=0x1`；`TPC_RECFG_G100 0x820788=[0,1,0,0,0]`；`TPC_RECFG_ADA 0x822800` 全 0；
  - `FEAT_PLM 0x823804=0xffffff8f`、`SS0=0x30612042`、`SS1=0x2`、`READOUT_1=0x00410080`；
  - `RECONFIG_PLM 0x8200d8=0xffffff8f`、`FUSE_EN_SW_OVERRIDE 0x820040=1`、`DISABLE_SW_OVR_STAT 0x820084=1`、`SECURE_FUSE_RESENSE_DIS 0x821058=1`；
  - `FUSECTRL_PLM 0x8200f8=0xffffffff`、`FUSEOPT_PLM 0x8200fc=0xffffffff`；APP08 写门 CLOSED（`0x823b24=0xffffff0f`, `0x823b28=0xffffff8f`, helper `0x944c=BLOCK`）；
  - LTC[0..5]=0x44（4/4 slices），L2_CP_FBP / L2_DEF_FBP 全 0；`VERDICT [ada]: NOT_UNLOCKED`。
- 报告者说明 AD104 的 `GA100_SM_OVR_RGN 0x820a40..0x820aa0` 全 0（可读岛）；`bank A` 与 `bank B` 原始行见评论原文。

## 判读与限制

1. **干净的 AD104 Form B（0 DEF）厂态只读基线**：GPC0.TPC0 为 fuse/OPT 层（OVR 不可回收），GPC1.TPC0 为纯 RECONF 层（OVR 可回收）；与 #406/#414/#419 的 `2783` 现场样本互为对照。
2. 仅只读 `ssdiag --no-rir`，无解锁/OVR/写操作，无性能或稳定性测试；ReBAR 16 GiB 是平台 BIOS 状态。
3. 无原始 ssdiag 附件/完整 dump，本档按评论内联数据整理；`ssdiag 0.9.12` 为较旧版本，后续复测建议 `0.9.13`。

## 关联

- 文档：`docs/community-reports{,.en}.md`
- 同卡型样本：#406、#414、#419、[D#358 评论 20888568](../d358-2783-relaynoir-ovr-1229/README.md)（`relaynoir`，同 #414）
