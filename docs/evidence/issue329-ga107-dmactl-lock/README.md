# Yeston RTX 3050 6GB（GA107，`2584`）/ Dell OptiPlex 5060（Q370）：v2.2.0 裸机 GSP 复位 EIO 根因与修复（issue #329）

来源：[issue #329](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/329)，
2026-12-07，作者 flash114。报告者构建自报 **v2.2.0 TX**（commit
`0c6980219874a0f5febe0befa95fd569ab4e4ac9`，仅本地确认 UI 改动、事务逻辑不变）。
硬件：GA107 `10de:2584`（subsys `10de:1846`），6GB Micron GDDR6 96-bit，
VBIOS `94.07.91.00.52`；Dell OptiPlex 5060 / Q370 / i5-8500 / BIOS 1.32.0；
Windows 11 Pro，驱动 610.47；iGPU UHD 630 持 console，dGPU 纯计算；
UEFI U 盘启动，Secure Boot 关，ReBAR 关，VBIOS 未改。

**结论：v2.2.0 回归（DMACTL scrub 轮询顺序），不是 GA107/Q370 平台不兼容。**
修复 commit `c560b5e`；复测构建 `2.2.1-329fix-diag.efi` 附于
[v2.1.10-diag.1 pre-release](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.1.10-diag.1)。
**2026-12-07 报告者用官方 v2.2.1 复测成功**（见“现场确认”）。

## 原始文件

| 文件 | 行数 | SHA-256 |
|---|---:|---|
| [`loader_20261206-174123.log`](loader_20261206-174123.log) | 391 | `61191eef7c95b2c078878efa053a0090f183f4723cef72e968fd26799b7227cd` |
| [`comment-rootcause.md`](comment-rootcause.md) | 30 | `d070f85e4879fa724c8bceb22a9bcc4f1d1267d26d38836da943f191beebe3af` |
| [`comment-success.md`](comment-success.md) | 22 | `5d420e04d1d03bb85ca62a049ab58cacc6c0131617a57d7db1b11504c5fd8a81` |
| [`comment-secureboot-package.md`](comment-secureboot-package.md) | 37 | `cc42586fab8e7edbf99121fe361ec9edfb994f006cac7578ba3e5a0f5c4f5457` |

日志为 issue 附件原件（GitHub user-attachments files/35956106）；评论正文为
2026-12-07 根因回复逐字存档（[#issuecomment-7469551652](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/329#issuecomment-7469551652)，
含修正后的 gpu-unlock PR #294 跨仓库链接）。

## 根因机制

`0xbadf5620` = Falcon PRI 块**特权锁定**毒值：GA10x 引擎复位把 BCR 抹回
`0x110`（RISC-V 核选中），RISC-V 选中期间 Falcon 寄存器块读回锁定；
**BCR→Falcon 切换才释放锁定**——上游 `kflcnSwitchToFalcon_GA102` 注释原文
"Switch the core to FALCON. **Releases priv lockdown.** Should not be called
while in reset. See bug 200586493"
（`reference/open-gpu-kernel-modules/.../arch/ampere/kernel_falcon_ga102.c` L122-124）。

v2.2.0 携带 2026-12-01 为 Turing scrub 竞态加的 DMACTL 轮询
（gpu-unlock PR #294 借件，本仓 commit `6c1d36b`/`8eced5c`），位置在
**BCR 切换之前**。GA107 复位后 Falcon 块上锁 → 轮询读 `0xbadf5620` →
`poll_us` 把 badf 判成**硬 EIO（不可读）而非可容忍超时** → `falcon_reset`
在"释放锁定的 BCR 切换"执行前中止。SEC2 scrubber 路径同样 EIO 但被调用方
容忍；GSP/FWSEC 路径致命。

### 日志证据链（行号对归档原件）

| 行 | 事实 |
|---:|---|
| 209-240 | AUTH-SCAN：SEC2 大部分 falcon 偏移 badf5620（冷态 RISC-V 选中锁定，MBOX/HWCFG/CAPS/ENG_RESET/BCR 例外可读）；GSP 全可读 |
| 240 | **BCR：gsp=`0x1`（Falcon 选中+VALID）/ sec2=`0x110`（RISC-V 选中）** |
| 214/217 | 复位前 GSP CPUCTL=`0x10`（halted）、DMACTL=`0x80`——全可读 |
| 246-250 | SEC2 复位 → `poll inaccessible: reg=0x84010c last=0xbadf5620` → scrubber EIO（容忍，"community chain shape"） |
| 303-308 | GSP 复位 → HWCFG2 bit12 等待静默通过（scrub 已完成、引擎已出复位）→ `poll inaccessible: reg=0x11010c last=0xbadf5620` → **致命 EIO** |
| 319 | HANDOFF-OUT：feat_plm=`0xffffff8f`，选择子未写，卡保持锁定，Windows 正常接管 |

### 为什么"以前 30 系没遇到过"

- **#195**（v2.1.10）与 **#277**（v2.1.12-rc4，GA107 OVMF/vfio）都在 DMACTL
  轮询存在之前——旧顺序里 HWCFG2 等待（锁定下仍可读）通过后直接 BCR 切换解锁。
- **复位后是否上锁是 die 相关**：本仓 [#323 归档](../2216-z690-323/)
  （GA102 `2216`/Z690，**同为 v2.2.0**）复位后同样 `BCR before=0x110`，但
  DMACTL 轮询静默通过、切换后全链绿
  （`followup-s3-s4/loader-boot3-cold-before-s3.log` L296-300）。
  GA102 不上锁、GA107 上锁——同版本只有这张 3050 炸。
- 内核 GA102 的 scrub 等待（`kflcnWaitForResetToFinish_GA102`，同文件
  L243-264）**只轮询 HWCFG2**；DMACTL 轮询是 `kflcnWaitForResetToFinish_TU102`
  的 Turing 专属 workaround，不该无条件套到 GA10x。`6c1d36b` 提交信息
  "GA10x unchanged" 的假设漏掉了 badf→EIO 这条路。

## 修复（commit `c560b5e`）

`loader/src/tx.rs` `falcon_reset`：DMACTL scrub 轮询整体挪到 BCR 切换块
**之后**。安全性：HWCFG2 bit12 等待已确认复位完成才进切换（bug 200586493
"不可在复位中切 BCR" 满足）；Turing 语义保留——BCR park 的 10ms stall 已覆盖
~20µs scrub 窗口，轮询仍在首次 ucode 写入前。GA102/AD10x 行为不变
（复位后 DMACTL 本就可读，挪序无副作用）。

sim 因果对（`sim/src/transaction.rs` + `scenarios2.rs`）：
- 新故障 `ga107_dmactl_priv_lock`（复位后 Falcon 块锁定至 BCR 切换）+
  消融臂 `dmactl_poll_before_bcr`（v2.2.0 旧顺序）；
- **t47**：修复顺序 → 切换解锁 → 轮询读到真值 → 全链绿；
- **t48**：旧顺序 → `poll inaccessible reg=0x84010c last=0xbadf5620` → booter 阶段 EIO。

验证：`cargo xt` 全工作区绿（sim 175 项含 t47/t48）；`cargo efi-tx` 编译绿。

## 复测构建 provenance

| 项 | 值 |
|---|---|
| 源码 | `main@c560b5e`（本归档同轮提交） |
| 构建 | `cargo efi-tx`（TX 门控事务构建），workspace 版本临时自报 `2.2.1-329fix-diag`（构建后还原，不入库；沿 `2.2.1-nousbroot-diag` 先例） |
| 资产 | `2.2.1-329fix-diag.efi`，SHA-256 `45fadd4ee0497c99dd7de0ce1c3264c7447c24ace60b7f6824224098586d9c9c` |
| 发布 | 附加到 [v2.1.10-diag.1 pre-release](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.1.10-diag.1)（该 release 的 diag 追加资产位；**本资产是 TX 解锁构建**，与同页挂死族只读 diag 构建不同） |
| 安装 | 保留 2.2.0 资产集（含 `v67-ga102-four-plm.bin`），只替换 `EFI/BOOT/BOOTX64.EFI`；确认门照常 |

二进制不入 git（`release/` 二进制 gitignored）；banner 自报
`nv-uefi-unlocker v2.2.1-329fix-diag`，日志可证跑的是哪个二进制。

## 正式发布（2026-12-08）

本修复由 **v2.2.1** 正式承载：`BOOTX64.EFI.2.2.1` SHA-256
`3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976`
（校验和见 `SHA256SUMS.2.2.1`）。`2.2.1-329fix-diag.efi` 是同一 loader 代码的
预发布构建（仅版本 banner/构建时间不同），现场可直接改用正式版。

### 理论确认：v2.1.11 为什么能工作

1. **v2.1.11 没有 DMACTL 轮询**：`git grep -A95 "pub fn falcon_reset" v2.1.11 -- loader/src/tx.rs`
   显示顺序为 复位脉冲 → HWCFG2 bit12 scrub 等待 → 读 hwcfg → BCR 切换/park →
   chip id，全文无 `base+0x10c` 轮询。轮询由 `6c1d36b`（2026-12-01）引入，`8eced5c`
   修正偏移；#195（v2.1.10）与 #277（v2.1.12-rc4，2026-11-18）都早于它。
2. **上游把 GA107 映射到 GA102 的切换 HAL**：
   `reference/open-gpu-kernel-modules/src/nvidia/generated/g_kernel_falcon_nvoc.c`
   的 `kflcnSwitchToFalcon` 表把 GA107 列入 `kflcnSwitchToFalcon_GA102`；
   `kernel_falcon_ga102.c:123-127` 原文 “Switch the core to FALCON.
   **Releases priv lockdown.** Should not be called while in reset.
   See bug 200586493.”
3. **内核复位顺序就是 等待→切换**：`kernel_falcon_tu102.c:174-192`
   `kflcnReset_TU102` = PreResetWait → ResetHw → WaitForResetToFinish →
   `kflcnSwitchToFalcon_HAL` → 写 FALCON_RM；GA102 的 scrub 等待只读 HWCFG2
   （`kernel_falcon_ga102.c:254-269`），DMACTL 轮询是 Turing 专属附加件。
4. **切换后 DMACTL 可读已被 2.1.11 在 GA107 上证明**：v2.1.11 的
   `falcon_dma_unblock` 在 `falcon_reset` 之后写并读回 `base+0x10c`
   （v2.1.11 `tx.rs:267-286`）；#277 的 GA107 在同一代码上全链成功。
5. `c560b5e` 只把轮询整体移到 BCR 切换块之后；切换前的 HWCFG2 等待、`hwcfg`
   读取与 BCR 读写都在锁定态下可读（#329 日志已证）；Turing 的 BCR park
   10 ms stall 已覆盖 ~20 µs scrub 窗口。结论：2.2.0 的失败是“轮询早于唯一
   释放锁定的操作”造成的确定性回归，2.2.1 恢复的正是 2.1.11 的切换前序列。

## 现场确认：官方 v2.2.1 成功（2026-12-07）

报告者 flash114 在同一台 Yeston RTX 3050 6GB（GA107）/ Dell OptiPlex 5060 / Q370 上用官方 **v2.2.1** 复测成功：

- 两次 Falcon reset 均通过，FWSEC 通过、WPR2 verified，选择子过 PCIe FLR 与 Windows 驱动 init；
- FP16 14.25 → 23.61 TFLOPS（+65.7%）、BF16 13.13 → 24.52（+86.7%）、TF32 6.08 → 11.80（+94.0%）、INT8 11.11 → 13.66 TOPS（+23.0%，归因于持续频率差）；数值精度与 stock 一致；无超频、驱动改动、VBIOS 修改或功耗墙提升；最大采样功耗 69.53 W；
- `SEC2 scrubber` 超时非致命，事务继续（与 #277/#323 同形）；
- 原始评论逐字存档 [`comment-success.md`](comment-success.md)；官方资产 SHA-256 `3aa2b2c3…deba976`。

## Secure Boot 复现包：路线 B（MOK + shim，key enrollment）

报告者另附一份保留 Secure Boot + BitLocker 的复现包（`GitHub-Release-GA107-v2.2.1-SecureBoot.zip`，GitHub user-attachments files/36009396；原始评论存档 [`comment-secureboot-package.md`](comment-secureboot-package.md)，完整包不 vendor 入库）：

- **路线 B（MOK + shim）**：固件 `db` 只验微软签名 shim → shim 用 `MokList` 里的用户 MOK 验 loader → loader 解锁；`MOK.der` 经 MokManager **`Enroll key from disk`** 登记（**不是** hash enrollment）；固件 `PK/KEK/db/dbx` 全程 byte-identical，Secure Boot 保持 True，BitLocker 保持 On/100%/XTS-AES-128，验证轮无 suspend、无 recovery。
- **构建/签名**：tag `v2.2.1`（`e19a254`）+ 本地 GOP 可见确认 UI 补丁 → `cargo efi-tx` → 补 `.sbat`（shim ≥15.3 必需，否则 `0x1A` 且 MokManager 不出现）→ `sbsign` + `sbverify` + 独立 Authenticode 摘要复核。
- **U 盘布局**：`EFI/BOOT/BOOTX64.EFI` = 微软签名 shim；`grubx64.efi` = 用户 MOK 签名的 loader；`mmx64.efi` = MokManager；`MOK.der` = 用户证书；资产仍在卷根。
- **注意**：签的是 v2.2.1 源码 + 本地确认 UI 补丁的重建，不是官方二进制；官方 `BOOTX64.EFI.2.2.1` 未签名，每个用户需用自己的 MOK 重签（或 hash enrollment，重建即需重登记）。这与 FAQ 路线 B 的 #162/#210/#241/D#287 先例一致；本机是首个 GA107 + 活性 BitLocker 的路线 B 数据点。

## 报告者侧状态

2026-12-07：官方 v2.2.1 复测成功（见上），#329 闭环。原始失败轮发生在任何选择子写之前；HANDOFF-OUT 证实卡保持锁定、Windows 正常接管，无半写状态——报告者按规则断电重来，没有同会话重试。早期 `scrubber did not complete` 行在 GA10x 上非致命（社区链形态；gpu-unlock："GA102 has no scrubber"），成功轮同样出现。