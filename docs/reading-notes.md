# 必读清单进度（任务书 §4）

> 状态补注（2026-10-28）：v0.2.0 已启用 Turing 路径，当前 proven boot 输入为 24576B，见 [Turing 前置与资产](faq.md#turing)；下文“仍门控”和 4096B boot 段是早期状态。现行装载使用 portal；host 描述符支持 V2/V3，V1 待实现，见[实现边界](faq.md#safety)。

状态截至 2026-10-26：M0–M4 已闭环（v0.1.3 已发布；28e0 1.65×、28a1 1.7~1.9× 实测）。
里程碑门控的待读分组随对应里程碑完成而失效，保留作为执行记录；Turing 考据与
上游对齐两节仍为现行参考。

## 已读（本会话）

1. **`gpu-unlock/docs/How Ampere was unlocked.md`**（193 行，全文）——引导链六步时序
   （PCI→固件取载→devinit→FWSEC-FRTS/WPR2→SEC2 Booter→GSP-RM/RPC）；攻击点=booter 无界
   DMA 栈溢出→ROP；debug 微码用公开测试密钥（key index 37）加密→可反汇编挖 gadget；
   V67 载荷=单次任意写（MEMORY[addr]=value）；PLM 模型与 SS0/SS1 语义。
2. **`cmp170hx/docs/unlock/overview.md`**（211 行，全文）——四写 PLM 表（WPR_CFG 0xfffff0ff
   注意 bits[11:8] 留空、FBPA/WPR/FEAT=0xffffffff）；SS0=0x88888888/SS1=8；成功判据
   FEAT_READOUT_1(0x823818)=0（锁定卡读 0x016db6ed）；显存几何 CFG1/LMR 编码按 SKU；
   为什么成立三事实（总熔丝未烧/GA100 载 Turing 固件/debug 与 prod 同明文码）；
   实测收益表（FP32 31x、BF16 tensor 6.4→164-192 TF/s）。
3. **`cmp170hx/docs/unlock/privilege-level-masks.md`**（§1–§4 精读）——PLM 位编码
   [3:0]读层/[7:4]写层/[23:8]源使能；**0x000000FF 不是"开"**（源使能=0 全堵）；PLM 拒绝
   越界值（暴力枚举受硬件编码域约束）；锁定基线 0xFFFFFF8F 在全系 Ampere 一致；开 PLM 循环
   逐项最多 2 次尝试、每次点火前重臂 WPR2 lo/hi、**成功=读回精确相等**（booter 恒报 0x31 无意义）。

## 待读（按里程碑归组）

### M1 前（少量）
- TOTORONG HF 模型卡 + `docs/INSTALL.en.md`/`ANALYSIS.en.md`（EFI 载具交互范式细节）

### M2 前（全部）
- `gpu-unlock/kernel/gpu_unlock/unlock_610.c` 逐段
- `gpu-unlock/tests/test_unlock_adapter.c`（mock 模式→Rust 移植蓝本）
- `cmp170hx/docs/unlock/{how-it-works,falcon-and-booter,rop-chain}.md` 剩余部分
- `gpu-unlock-ada/docs/ada-port.md` + `rtx4090-register-report.md` + `tools/*.py`
- `open-gpu-kernel-modules`: `kgspBootGspRm` / `kgspPopulateWprMeta_TU102` / `kernel_gsp_fwsec.c`
- `cmp170hx/docs/unlock/register-reference.md`（冷值表对照）

### M3 前
- `gpu-unlock-bar1/docs/bar1-64g-report.md`（若涉及 BAR1）
- gpu-unlock packaging/boot（initramfs 时序，理解"驱动前"窗口的 Linux 侧实现）

## 已有外部知识衔接

- NVOC 侧 TU106 VBIOS FWSEC 解码（`docs/reverse-engineering/vbios/tu106-fwsec-ucode-decode.md`）
  已给出 V2 描述符几何（IMEM 0x9600/DMEM 0x410/adjust 0x11600）——M2 资产管线直接复用。

## Turing 引导路径考据（2026-10-26，钉版 610.43.03 源码一手，evidence-as-commits）

TU106 资产完成度推进时把 Turing 专属源码逐文件读完（`assets/in/` 钉版包内，
文件行号引用见下）。结论与 GA10x 社区链的**四处代际差异**，全部已落进代码：

1. **BooterLoad = BOOT_DIRECT，不是 BOOT_FROM_HS**（`kernel_gsp_tu102.c:79`
   `falconConfig.bBootFromHs = NV_FALSE`；GA102 为 TRUE）。TU102 BooterLoad
   BINDATA：SIG_PROD 仅 **16 字节**（非 RSA-384 表）、NUM_SIGS=1、ucode_id=**0xd**、
   patch@0x8700、image 59136=0xE700。内核侧照常 16B 签名补丁（kernel_gsp_booter.c
   `s_patchBooterUcodeSignature`，sigSize=total/numSigs，无 384 硬编码）。
2. **点火 = 寄存器 portal 直写，无 HS bootstrap、无 Falcon DMA 队列**
   （`kernel_gsp_falcon_tu102.c` s_prepareHsFalconDirect）：IMEM NS 段
   （fields[0:2]）落在 0、**secure 段（fields[5:6]）落在 ALIGN_UP(ns,256)**、
   DMEM（fields[2:3]）落 0；BOOTVEC=0；邮箱0/1=WprMeta 物理地址 lo/hi；
   start→HALT→**mailbox0==0 即成功**。这正是我们 AD107 上实证可用的 portal
   路径（tx_portal.rs）——Turing 内核自己就是用 portal 装载 booter 的。
3. **GspRmBoot 描述符 = RM_RISCV_UCODE_DESC v4（76 字节）**（rmRiscvUcode.h；
   TU102 实测 d0=4、bootloader 0..0x488、param 0x488+0x10、monitor/data/code
   全 0）。WprMeta 的 bootloader Code/Data/Manifest 三个字段=desc d12/d10/d8
   （TU102 上即 0/0/0），verbatim 拷贝即可。GA10x 是 v5（84B）。
4. **FWSEC-FRTS = BOOT_WITH_LOADER**（kernel_gsp_frts_tu102.c:411 分支）：
   经 **generic BL**（ksec2GetBinArchiveBlUcode TU102 BINDATA）装载——
   RM_FLCN_BL_DMEM_DESC 放 DMEM 0，BL 镜像放 IMEM 顶，BOOTVEC=blStartTag<<8
   （s_setupLoader）。与 VBIOS V2 描述符 BOOT_WITH_LOADER 的 M1 结论互证。
   WPR2 建立判据=NV_PFB_PRI_MMU_WPR2_ADDR_HI.VAL≠0（同我们的 0x1fa828）。

**不变量（可复用 GA10x 机制）**：GspFwWprMeta 256B 同构同 magic
（gsp_fw_wpr_meta.h:211 `0xdc3aae21371a60b3`、revision 1）；布局算法
kgspPopulateWprMeta_TU102 与 layout_610.c 同族（vgaWorkspaceOffset 从
mmuLockLo 取 min——我们 MMU_LOCK 冷值可读正好喂它）；kgspResetHw_TU102
止于 RESET_FALSE（§9.2 已知坑一致）。

**资产管线（tu10x_610 pins 已冻结复验）**：booter_load_tu10x.bin 59224B
（BTL1，内含 59136 图像+16B 签名）、gsp_boot_tu10x.bin 4096B（RISC-V
boot 段）、gsp_boot_desc_tu10x.bin 76B、fwimage_tu10x.bin 29339080B +
fwsignature_tu10x.bin 4096B（gsp_tu10x.bin ELF 抽取）。

**TU106 事务仍门控**：main.rs tx_phase 对 family=='tu10x' 在 run_transaction
前拒绝（"Turing transaction track not enabled yet"）——GA10x HS 链
（falcon_hs/FWSEC HS 路径）在 Turing 上是错误序列；启用前需把 tx.rs 的
fwsec 段换成 WITH_LOADER/generic-BL 变体 + BSI SCRATCH_15 handoff 等待
（kernel 用 SCRATCH_14 bit BOOT_STAGE_3_HANDOFF 判 reload 完成；冷态
scrubber 状态在 SCRATCH_15 bits31:29）。booter_fire_direct 已就位待接线。

## gpu-unlock-ada 上游更新对齐（2026-10-26，仓库更新至 d28c485）

上游 AD107 实验轨全面展开：28e0（4060 Mobile）/28a0/2882（4060 桌面）/
2803/2805/28e1 等全部在 experimental_ids 表内（各自 opt-in + 精确地址），
且 **28e1 有完整实测报告**（四写链在 AD107M 真卡 2.00× 提速，含稳定性
验证与真实负载 roofline）。链代码（unlock_610.c）自我们移植基线仅设备
表路由变化，无链条逻辑改动。

**交叉验证（我们 M1 独立测量 vs 28e1 报告）**：SS0/SS1 引导漂移 ✓、
WPR2_HI=0 入口判据 ✓、FBPA 停 0xffffff0f ✓、FEAT_READOUT 字段 2/5/7=2
（0x00410080 逐位吻合）✓、VBIOS 1MiB aperture ✓、四写值
（WPR_CFG=0xfffff0ff/WPR/FEAT=0xffffffff）✓、post-FLR selector 存活 ✓、
615.78.08 驱动版本解耦 ✓。AD107M 家族可行性从"我们 M1 独家推断"升级为
"社区实测证实"——用户的 28e0 与验证的 28e1 同芯片同厂（ASUS）。

**对齐修正（f26362ee）**：
1. payload 模式 FBPA 判据：0xffffff0f（三卡实测停止值）与 0xffffffff
   均接受——原判据会在真卡上假失败；
2. scrubber 改非致命尝试：unlock_610.c 原文 "GA102 has no scrubber"，
   社区全部验证卡（含 28e1）无 scrubber 步骤即完成链——我们尝试后无论
   结果都继续（verdict 留日志），链条是否需要跨过门控态由实机裁决；
3. EALREADY 改记 skip（成功类，da96e3f 语义）且不 FLR——卡已解锁时
   FLR 会抹掉活的解锁。

## NvStrapsReBar 考据（2026-10-27，terminatorul/NvStrapsReBar @ master，已 clone 入 reference/）

ReBarUEFI（xCuri0，MIT）的 Turing 专用 fork，目标=RTX 20xx / GTX 16xx 的
ReBAR（issue #1 有社区验证卡列表）。**推翻我们此前"Turing BAR1 不可扩"的
判断**——Turing BAR1 可扩且社区量产验证，机制与 AD10x 的 CYA/CFG@SEC2 完全
不同代（再次印证"跨族移植=重抽重审"）。

**GPU 侧机制（PSTRAPS，envytools hw/io/pstraps.html 权威）**：
- 寄存器：BAR0+0x101000（PSTRAPS，nvidia 内部名 PEXTDEV）。SET0 primary
  @+0x0、SET1 primary @+0xc；bit31=override-enable（0=复位回 ROM straps；
  ROM 载荷在 VBIOS 0x58/0x5c/0x60/0x64）；写入**立即生效**（envytools 原文
  "starts being used by the card immediately"）。
- 位段（G80+，NvStrapsReBar SetupNvStraps.c 常量逐一吻合）：**BAR1 尺寸=
  SET0[15:14]+SET1[22:20] 和值**（0=64MiB，逐级倍增，10=64GiB）；
  SET1[19:17]=BAR0 尺寸（16MiB<<idx）；SET1[23]=BAR3 尺寸（0=2×BAR0）。
  出厂 2070 BAR1=256MiB 应解码为和值 2。
- 写法：改字段+置 bit31，读回确认（GpuStrapsConfirm/NoConfirm 状态变量
  ——与我们"读回是唯一判据"同款纪律）；BAR0 基址须 <4G（直接 MMIO 写）。

**平台侧机制（载具=主板 UEFI 镜像内的 DXE 驱动，需刷主板）**：hook
`EFI_PCI_HOST_BRIDGE_RESOURCE_ALLOCATION_PROTOCOL.PreprocessController`
（ReBarUEFI 机制），在**枚举期**改 BAR 尺寸掩码/ReBAR cap sizing，让枚举器
按新尺寸分窗口；无 ReBAR 主板需 Above 4G Decoding + 关 CSM；S3 有重放脚本
（S3ResumeScript.c）；改 BIOS setup 或换硬件后配置自动失效（依赖 BAR0 分配
地址），另有 CMOS 日期探保护。前提=GPU class 须为 VGA controller。

**对我们项目的意义**：
1. 只读半场立即成立：M1 读 0x101000/0x10100c 即可判断本卡 straps 可读性与
   出厂 BAR1 编码（sample.rs 已落地，2026-10-27）。
2. 写半场载具不同：他们在枚举**前**（DXE 驱动）改，PCI 窗口由枚举器分配；
   我们的 EFI app 在枚举**后**，改 straps 后需自重配 BAR1 config+root
   bridge aperture——风险/收益与解锁使命不匹配，记录不立项，用户要则单独立项。
3. Turing 工厂钳制问题重开（开放问题 #10）：Turing CMP 存在（30HX=TU116、
   40HX=TU106 马甲），任务书 §0"20 系无已知 segmentation"前提需按此修正；
   40HX 与本卡 1f07 同 die 族——M3 payload 模式的 FACTORY FEAT_READOUT_1
   采样点（tx_booter.rs 已落地）就是为此准备的窗口。

## Turing 软解锁谱系考据（2026-10-27 网络搜证，四个仓库已 clone 入 reference/）

**结论：Turing 软解锁先例存在且成谱系，TU106 上有实机证明。** 源头=
Jon Pry "A Canary in the Crypto Mine"（V67 canary 漏洞，DOI
10.5281/zenodo.20916112）→ CMP 90HX（GA102）→ **PZH1gdmu/CMP40HX-Unlock
v3.0.0（TU106，unlock40x_v70.c，MIT，仓库已删）** → 分四支：

| 仓库 | 芯片/形态 | 状态 |
|---|---|---|
| xrip/cmp50hx-unlock（含 efi-unlock/） | TU102（50HX 1e09），UEFI app + kmod | **实机闭环 2026-09-10**：FP32 0.427→13.512 TF/s（**31.7×**）、DP4A **28.4×**，stock 驱动零补丁零 Xid |
| haohervchb/Turing-unlock | TU102（ASUS 2080 Ti），GNU-EFI 载荷，v4 实测一次成功 | 结果 JSONL + VALIDATION/BOOT-STATUS 文档在库 |
| nlzy/turing-unlock | TU102（Dell 2080 Ti 22GB 1e07），Zagitta gpu-unlock 官方 Turing 改编，kmod | 驱动 575.51.03，FP16 张量 ~1.6×（白皮书峰值 88%→160%） |
| KohakuBlueleaf/KohakUnlock | Turing，boot-hook 形态 | offline tests + ROM 分析在库 |

**钳制谱按 SKU 不同**（关键认知，勿跨卡外推）：50HX=FP32-FMA+DP4A 深钳
（FP16 half2/INT32/带宽不钳）；GeForce TU102=FP16 张量半速；AD107M（我们
M1）=READOUT 字段 2/5/7=2 约 1/4；**TU106 consumer=未知，等 M3 FACTORY
READOUT 或 Windows 跑分旁证**。

**解锁协议（cmp50hx efi-unlock/unlock50x_v1.c 头注，"proved on hardware
by the 40HX project"）**：find card → BAR0 → GFW wait+PTIMER seed →
alloc >4GB → fake GSP fw image + radix3 + WPR meta（V67 载荷作签名）→
kill GFW → [FWSEC fallback] → SEC2 Booter load → canary ROP 开 FECS PLM
→ SS0=0x88888888/SS1=0x8 → SEC2 sanitize → chainload OS——与我们 tx.rs
的 claim→gfw→fwsec→booter→selectors→flr 逐段同构。

**TU106 相关硬事实**：
- 40HX/50HX 共用 **TU102 booter 归档**（kgspGetBinArchiveBooterLoadUcode_
  TU102，nv616，ucodeId=0xD，全 blob 0xE700/appCode 0x8400/osData
  0x8500/0x6200，SIG_PROD patch @0x8700）——Turing 家族单 booter 镜像，
  gadget 几何大概率族内通用（与 GA10x 的逐芯片 booter 不同）；
- FWSEC 按板自抽（V2 描述符几何 40HX/50HX 全同，仅 FRTS/WPR2 随显存尺寸
  变——印证 §7.3 V2 布局）；chipId0：TU102=0x162000A1/TU106=0x166000A1
  （与我们 M1 采样一致）；
- nlzy 文档给出 TU102 gadget/栈几何表（WprMeta@0x400、sigDMA@0x600、
  payload 0xfa00、fill 0x4a7、canary 0x6140、reg_write_indirect@0x10aa…）；
  decompil/ 还带 gsp_tu10x_610.43.03.elf.i64（TU10x GSP IDA 库，318MB LFS）。

**平台工艺可借鉴**：Windows 侧=BCD BootOrder 头插 + bootmgfw 链载（40HX
工具原样）；AGESA/AMD APU 主机要走 CF8-only 找卡路径（RootBridgeIo 会挂）；
PCIe Gen2 重训绝不在 pre-OS 做（X99/X299 挂死，OS 侧 BYOVD 做）；他们注
"OpenVolume from a loaded app hard-hangs whole firmware families"（我们
的 loader.log 用 SFS 在自己的机器上没出过事——平台相关，留档）；Windows
下装完设 EnableGpuFirmware=1 确保 GSP 路径接受 pre-OS 态。

**对我们的影响**：M3 的"无载荷链"技术不确定性大幅下降（TU106 全链已由
40HX 项目实机证明）；M2 资产清单更新——booter_load_tu10x=nv616 TU102
归档 blob（钉 610.43.03），fwsec=自 PROM 抽（M2 已计划），fwsignature
=TU10x 签名段；开放问题 #10 的关闭路径不变但风险大降。


## ReBarUEFI 考据（2026-11-01，xCuri0/ReBarUEFI @ master 9c80fdb，已 clone 入 reference/）

ReBarUEFI（0.1–0.3 tag）= NvStrapsReBar 的上游本体：同一个 DXE 载具
（hook `EFI_PCI_HOST_BRIDGE_RESOURCE_ALLOCATION_PROTOCOL.PreprocessController`，
EfiPciBeforeResourceCollection 相位里"EDK2 PciBusDxe setups Resizable BAR
twice so we will do same"），差别全部在**设备侧旋钮**：

**为什么分版本（ReBarUEFI vs NvStrapsReBar）= BAR1 尺寸旋钮随代际换位置**：

| 代际 | 旋钮 | 可达性 | 载具 |
|---|---|---|---|
| RTX 30 系+（Ampere+）/现代 AMD | PCIe ReBAR 扩展能力（cap ID 0x15）：`PCI_REBAR_CAP` 广播支持尺寸、`PCI_REBAR_CTRL` 写选定值 | 配置空间，PL0 可写，**设备自报尺寸域** | ReBarUEFI，328 行 C，完全 GPU 无关（仅一个 AMD cap dword quirk） |
| Turing（20/16 系） | PSTRAPS（PEXTDEV 0x101000，SET0[15:14]+SET1[22:20]）；**cap 0x15 存在但域小**（2026-11-01 TU106 实测修正，见下） | BAR0 MMIO + 配置空间，PL0 可写；广播域由 straps 决定、出厂顶到 256 MiB | NvStrapsReBar fork（strap 改写 + 枚举期载具不变） |
| Pascal- | straps 可写但 ReBAR cap 不存在 | 只能固定大 BAR，Windows 驱动 BSOD | 不支持 resize |
| AD10x 超广播域（64G） | CYA 0x88724 / CFG 0x88dcc | **PLM 锁死，SEC2 heavy-secure 内写** | gpu-unlock-bar1 谱系（本仓库 M5 线） |

即同一"改 BAR1"目标在四代硬件上是四种机制——旋钮从配置空间（自报域内）
→ straps（自报域外但 PL0 可达）→ PLM 锁死（必须让已签固件代写），与
PLM 模型预测严格同构，是"跨族移植=重抽重审"的又一实例。

**ReBAR 实测修正（2026-11-01，TU106 1f07 field round，ssdiag v0.5.0；完整日志
[docs/evidence/tu106-1f07/ssdiag-v050-rebar.log](evidence/tu106-1f07/ssdiag-v050-rebar.log)）**：
本机 2070 的 config space **确实有** ReBAR cap（@0x0bb0，3 个 resizable BAR）
——"Turing 无 cap"的先验错了，Turing 的限制是**广播域小**：BAR1 支持
{64M/128M/256M}（当前 256 MiB，与活窗 0xc0000000-0xcfffffff 精确吻合）、
BAR0 {16M}、BAR3 {32M}。 Ampere 同 cap 结构但域顶到 32G+——两代差异是
**域宽**，不是能力有无。随之 **PSTRAPS 之谜闭环**：straps 字段读数
（和值 0 = 64 MiB）是**上电默认尺寸**，活窗 256 MiB 来自 vBIOS/驱动在
枚举期经 cap 的 CTRL 写（size_idx 8）——"出厂 2070 = 和值 2"的旧预期
作废，straps 与活窗本就不必相等。这也解释了 NvStrapsReBar 为何必须
在枚举前改 straps：straps 决定 cap 广播域，域不放大，CTRL 写不进更
大值；枚举期是唯一窗口。解码单位两处笔误（字节数标 MiB）已修
（62c2a67，loader+ssdiag 同款）。

**对我们的增量信息**：
1. **枚举期是硬约束**：resize 必须发生在 `PreprocessController`
   （枚举相位内），PciBus 同轮分窗口；EFI **app**（我们）运行在枚举后，
   改 BAR 后需自重配 root bridge aperture——把 NvStrapsReBar 节"记录不
   立项"的裁决机制化。若未来真要做，唯一正路是 DXE 驱动载具，不是 app。
2. **M1 探测纠错（已落地，eb2bff5）**：对照 ReBarUEFI/Linux 布局发现
   M0 时代的 ext-cap ReBAR 解码（pci.rs，自初始 commit 未复核）读错了
   寄存器——BAR 数量取自 CAP bits[4:0]（那是支持尺寸位图）、尺寸取自
   下一对 CAP 低位，步进/字段全错位。已改为 {CAP,CTRL} 对链正确解码
   （首对 CTRL[7:5]=BAR 数、CTRL[2:0]=序号、CTRL[12:8]=当前尺寸
   1MiB<<n、CAP=支持位图 raw bit n=2^n MB），并新增支持域打印。**ssdiag
   v0.5.0 已跟进**（6e0521a）：pmxdrv 只有 map/unmap 物理，但 config space
   在现代 x64 本就是内存映射（MCFG/ECAM）——从注册表 LocationInformation
   取 bdf（取前三个整数 run，跨语言格式串参数序恒定）、GetSystemFirmwareTable
   读 MCFG、只映射目标函数自己的 4KB config 页、VID/DID 对 DeviceID 校验后
   再解码，不做任何总线扫描；停在 BAR0 walk 之前（停泊卡 config 仍可答）。
   diag-unlock.py（Linux sysfs config）仍未加，易做。
3. **GA10x + A4G/ReBAR 板的 BAR1 大孔径**对 `\tx-meta-in-vram` 的
   BAR1 批量拷贝是纯加速（84MB 少换窗）；与 booter 0x91 的 >4GB staging
   需求**正交**（booter 读 sysmem 走设备 DMA，不经 BAR1 孔径）——勿混。
4. ReBarState 的 NVRAM 变量 + CMOS 复位年检（before BUILD_YEAR 即静默
   禁用）是"防御性默认关"范式；我们用 U 盘 marker 文件（宪法不动
   NVRAM），两条路线互为对照。
5. UEFIPatch 补丁目录 = 平台固件大 BAR 限制分类学（<4G/<16G/<64G 上限、
   MMIO 39/36-bit 扩充、64 位 BAR 降级防护、X79 A4G fix）——#88 裁决
   "A4G 非硬前提"的用户侧补充文档：即使开了 A4G，固件处理大 BAR 的能
   力仍是独立变量。
6. Linux 免刷 BIOS 路径（4G decoding + `pci=realloc` 自动 resize）——
   RTD3/Linux 线（issue #9）的背景资料。

## 消费卡 PCIe P2P 考据（2026-11-01，四源交叉 + open-gpu-kernel-modules 一手源码）

**用户问题**：rtx-p2p（kacper-daftcode）/ forkProj open-gpu-kernel-modules-P2P /
club-3090 #70 / harrychen 5090 博文这类"消费卡 P2P 解锁"，能否在我们层级
（EFI pre-driver）打穿？EFI 是否天生优于系统内驱动？

**裁决：打不穿主体，且此处层级优势恰好反转。** 判别标准：我们的层级优势
只在"门=PLM 保护的**持久硅态**"上成立（FEAT/SM 速率：EFI 经签名固件 ROP
写入，驱动只是发现者）。P2P 的门是**运行期策略**，不是硅态：

### 门的三层解剖

1. **GSP-RM 固件 SKU 门（主体）**：GeForce feature gate + ebreak 崩溃守卫
   压住专业卡代码路径（P2P setup 是其中之一），全在闭源 `gsp_elf_*.bin` 内。
   rtx-p2p 用 Ghidra RISC-V RE 出固件内 ~850 键注册表解析器，其中
   `RMDisableFeatureDisablement=1` 一个键同时绕过 SKU 门与 ebreak 守卫——
   **该键在 open-gpu-kernel-modules 全树零命中（2026-11-01 实查）**，纯固件
   内键。kernel 侧 `p2pGetCapsStatus`（src/nvidia/src/kernel/platform/p2p/
   p2p_caps.c:804）按 C2C→NVLink→PCIe→PCIe BAR1 顺序查询、regkey 可覆盖，
   但 GSP 管理卡（Turing+ 全部）的实际 caps 出自固件。
2. **BAR1 孔径**：消费卡可行传输只有 `P2P_CONNECTIVITY_PCIE_BAR1`
   （p2p_caps.c:105/942）——peer VRAM 经 peer 的 BAR1 窗口访问。
   MAILBOXP2P/`GMMU_APERTURE_PEER` 是 pro 卡硬件（4090 缺；tinygrad fork
   550 用 `kbusEnableStaticBar1Mapping_GH100` 全 VRAM 静态 BAR1 + GMMU
   PEER→SYS_NONCOH 重写绕过；590 起固件侧一键搞定，无需补丁）。全 VRAM
   BAR1=ReBAR：4090/5090 官方支持；Turing/Ampere straps 域受限（TU106 顶
   256 MiB，见 ReBarUEFI 考据节）。
3. **平台层**：ACS/IOMMU 关闭（路由质量）+ NCCL_P2P_LEVEL。

### 为什么 EFI 打不穿

- 门在 GSP-RM **每次 bring-up 从 SKU 身份重算**，非持久寄存器。EFI 事例的
  GSP（M3 自 bring-up）与驱动事例无关——驱动 FLR 后自 bring-up（"驱动永不
  收养 EFI 阶段 GSP 镜像"已实证）。
- 旁路钥匙虽在固件手里，**递送通道是 OS 注册表→驱动→RPC→GSP**；EFI 阶段
  该通道不存在（无 OS、无驱动）。
- Windows 额外一层：WDDM 闭源前端 + CUDA runtime 自查
  （cudaDeviceCanAccessPeer）。四源全是 Linux；Windows 侧 `nvlddmkm`
  RegistryDwords 机制存在但 GSP 是否同样响应未验证（可测，非本项目杠杆）。

### Windows 侧假想攻面的工具选择（防误读，2026-11-01 追问后补）

主武器是**用户态注册表写**，非内核写原语：门是配置门不是代码门，旁路钥匙
（RMDisableFeatureDisablement）的递送通道 OS 无关——OS 注册表→RM 注册表
DB→GSP bring-up RPC→固件 ~850 键解析器（osapi.c rm_parse_option_string /
kernel_gsp.c 一手核对）。Windows 等价物=nvlddmkm 服务键 RegistryDwords
（REG_SZ）。决策树：①注册表写+重启→`nvidia-smi topo -p2p` /
cudaDeviceCanAccessPeer（Linux 590 一键已实证，Windows 未验证；3090 旧
GSP ELF 是否同吃该键未证实——club-3090 那批仍在用代码补丁 fork）；
②若 WDDM 闭源前端另有硬检查（未证实：550 时代 gate 在内核代码，590 移进
固件后 Linux 已免补丁，前端更像 caps 转发者）→才轮到 BYOVD 内核写做内存
补丁——RE 闭源驱动+per-version 偏移+每次驱动更新重做，且 pmxdrv 物理
map/unmap 原语打 VA 须先 CR3 页表翻译，工具本就不匹配；③CUDA 用户态
（nvcuda.dll）若有 gate 仍是用户态补丁。本项目 pmxdrv 纪律=只读诊断+用完
即毁，不拿去做第三方签名驱动镜像补丁。

### EFI 侧真实杠杆

- **BAR1（唯一 EFI-native 件）**：我们的 PSTRAPS/CTRL 写技术正对路，但
  4090/5090 官方 ReBAR 使其无增益；Turing/Ampere 域小仍是瓶颈；且 3090
  实测 256 MiB BAR1 也能跑（窗口化）→ 只是带宽/覆盖因子。
- ACS config space 理论可写但 OS 重管（社区直接 BIOS 关）→ 顶多 ssdiag 加
  诊断字段，不值。
- **方法论收获（真价值）**：GSP 固件内存在 ~850 键注册表解析器 +
  "feature disablement 总闸"，与 OPT_FEATURE_FUSES 哲学同构。若 M3 自
  bring-up GSP-RM，可向**自己的 GSP 事例**喂任意 registry dwords 做侦察
  （枚举专业特性可翻性）——侦察仪器，非交付机制。

### 各源速记

| 源 | 卡/平台 | 手段 | 结果 |
|---|---|---|---|
| forkProj/open-gpu-kernel-modules-P2P（tinygrad 谱系，550.54.15） | 4090×6 Linux | 内核补丁：强制 GH100 BAR1P2P + GMMU PEER→SYS_NONCOH | 24 GB/s 单向，~50 双向，NCCL 24.5 busbw |
| aikitoria fork（harrychen 8×5090，590.48.01） | 5090×8 EPYC | ~100 行补丁去检查+vtable 换 datacenter 实现；关 ACS/IOMMU、ReBAR | 48.5/97.4 GB/s，NCCL 2.8×；P2P 进程退出后利用率泄漏坑 |
| rtx-p2p（kacper-daftcode，590.48.01） | 5090 | **零补丁**：modprobe 传 RMDisableFeatureDisablement=1 + EnableResizableBar=1（固件内键） | 未给基准数 |
| club-3090 #70（3090 双卡无 NVLink） | 3090×2 | aikitoria 补丁驱动 + NCCL_P2P_LEVEL=PHB | 纯 decode +2%/+9%，spec-decode +22%/+19%（NVLink 对照 +58%） |

**结论**：不立项。与使命（PLM 硅态解锁）正交；受益场景（单机多卡推理）
本 fleet 不具备；Linux 侧方案已三线铺满，Windows 侧闭源 WDDM 是硬天花板。
"运行期策略门 vs 持久硅态门"的判别框架收进裁决工具箱（§10 判例）：拿到
任何"NVIDIA 又锁了 X"的问题，第一步先定位门在哪层——硅态门才轮到 EFI
层级出手。

## GA100 电压故障注入（VFI）考据（2026-11-11，kate.land 博客 + kate-land/ga100vfi）

来源：[Using voltage glitching to unleash the A100 in my mining
card](https://blog.kate.land/posts/using-voltage-glitching-to-unlock-the-a100/)
（2026-11-10 发布，发布前已报 NVIDIA PSIRT）+ [ga100vfi](https://github.com/kate-land/ga100vfi)
（MIT，单 commit 资源转储：KiCad P8/P9 硬件、STM32G431 固件、`driver/pwmvidctl`
主机工具、`gpu0-registers` Rust 有界采集引擎、`glitch-loop` 循环契约）。谱系：
Jon Pry《Canary in the Crypto Mine》（ROP 开 PLM——与我们同源）+ Amogh
Munikote cmpunlocker（软件侧 GA100 解锁）。本文完成度判据：博客全文通读 +
仓库 README/ALGORITHM/EXAMPLES + 672 词选项字典逐条提取（原料在本地
`.ga100vfi-notes/`，不入 git）。

### 1. 攻击链速记

- **战果**：CMP 170HX 8GB（GA100 马甲，实带 80GB HBM）→ 等效 A100-80G：
  SM 70→120-128（FP16 非张量 85.9 TF = 零售 A100 的 1.18×，因全功能 SM 多于
  零售的 108）、PCIe Gen1→Gen4、NVLink（另需 U11 封装桥接小改）、ECC/MIG 理论可用。
- **熔丝宏结构**（16,384 eFuse = 512 行×32，四区）：regular（行 0-221，含
  安全敏感控制行 row0/1）、**FF fuseless fuse（行 222-487）**、IFF、RIR（厂修）。
  FF 记录 32 位：`[4:0]`=chain、bit5=FF/IFF、`[15:6]`=block、`[31:16]`=data，
  **后写胜出**——追加 FF 行即可覆盖早前记录的有效选项字，物理熔丝不动。
  设计缺陷：吹更多熔丝可以*放松*限制（分段全在 FF 区）。
- **语义门 SBFE**：`NV_FUSE_OPT_SECURED_BURN_FEATURE_ENABLE` 量产恒 1，
  此时熔丝控制器 FSM 对非 FPF 区（行 96-221 之外）的烧写请求**行为完全相同
  但不落熔丝**（静默丢弃——与 PLM 丢弃主机写同构）。ROP 开 PLM 只解决
  "寄存器可达"，SBFE 挡的是"块愿意执行"；HS 上下文也绕不过，纯软件至今无解。
- **Goldilocks 故障态**：三脉冲（900mV 背景 + 三次 2ms 低脉冲 @ ~980ms）精确
  打断 row0/1 控制行*锁存*（原始行 `0x53557c3d` 完好，17 个派生安全别名全零）。
  此时 EFP=0 疑似 NV 的 glitch canary（控制行损坏 → 烧熔丝自动禁用）。突破口
  =`SENSE_CTRL` 重锁存命令的不对称：所有控制行派生字回熔丝值，**唯独
  DISABLE_SW_OVERRIDE 保持 0**（重初始化命令的状态保留漏洞）。DSOV=0 →
  `EN_SW_OVERRIDE` 软件影子机制（CTRL_OPT_*→STATUS_OPT_*）可用 → SBFE
  影子成 0、EFP 回 1、清 `OPT_SECURE_FUSE_WDATA_WR_SECURE` 的 PLM →
  任意 FF 烧写开闸 → 按 die 定制 `_DISABLE` 掩码（对齐 `_DEFECTIVE`）。
- **硬件载体**：STM32G4 板拦截 PWMVID（NV 私有 VRM 数字协议），拔 0402
  0Ω 电阻隔离 die 原始 PWM，让卡自己的 MP2888B VRM 执行攻击波形；NVVDD
  过 225mV 触发 DMA 紧循环；S0→S3→S0 当电源循环（RTC ~3s 唤醒），SBC
  保姆机 GPIO 顶电源键救挂死宿主。战役时长 1-48 小时/卡。
- **UEFI 判定**：VFI 写入面在 PWMVID/NVVDD 物理层、判定面在熔丝控制器上电
  锁存 FSM，两者先于且独立于任何 CPU 代码——**UEFI 既不能发起也防不了**。
  EFI 预驱动窗在 VFI 战役里的角色只有"冷态读出臂"（无驱动竞争的选项字判定），
  现实分工 = 系统内 ssdiag 当每循环读出器 + EFI 冷读做终确认。

### 2. 分层门槛阶梯（本节的核心架构学产出）

| 层 | 门 | 破法 | 例 |
|---|---|---|---|
| L0 | 运行期策略（GSP-RM 固件内键） | 系统内工具 | RMDisableFeatureDisablement（P2P 考据） |
| L1 | 接口门 PLM + 运行期覆盖字 | **EFI 预驱动窗 + ROP（本项目）** | FEAT_OVR_SM_SPD / PLM |
| L2 | 语义门（FSM 拒绝执行） | 仅 VFI | SBFE（本次 GA100VFI） |
| L3 | regular fuse / RIR | 物理层 + 不可逆 | 签名槽选择 |

NV 把消费卡钳制放 L1（运行期字），数据中心卡放 L2/L3（熔丝）——两个市场
反作弊威胁模型的分野。推论：**我们的"易失+每引导重放"不是权宜，而是软件
路线的必然终态**（SBFE 未破前持久化在软件域是死路）；FF 追加语义是唯一
"逻辑可逆的持久"存储（行预算 265 条），修正了"烧熔丝必不可逆"的直觉。

### 3. 跨族寄存器块：GA100 词典即罗塞塔石碑

决定性发现（§11 修订后仍成立但加一层）：`NV_FUSE_OPT_FEATURE_FUSES_OVERRIDE_DISABLE`
在 GA100 词典里 = **0x008203f0**，与任务书为 TU106 记载的
`OPT_FEATURE_FUSES_OVERRIDE_DISABLE` 同址（**文档性同址**——TU106 在该址
从未读出过值，恒 badf5040；Turing 真值面在 −0x7FF000，见 §11）。SM_SPEED_SELECT
九词偏移与 ssdiag BLACKWELL_ROWS 的 FUSE_SS_* 逐位一致（GB20x 消费 die 用
同一布局）。结论（修订）：**熔丝控制器/选项字块是跨族共享 IP，但 bank 基址
分家——GA10x/AD10x/GB20x=0x820xxx、TU10x=0x021xxx（−0x7FF000）**，0x820xxx
在 TU106 上另有解码面（控制词一致、选项词空槽）；FEAT_OVR 运行期块照样
逐族换位（TU106=0x4096xx、GA10x/AD10x=0x823xxx）。词典里另有两族词
有直接解释力：`SM_SPEED_SELECT_{FFMA,FMLA16,FMLA32,DP,IMLA0-4}` 是我们
SS0/SS1 的熔丝级兄弟（同一分段语义两层实现）；130 个 `_WR_SECURE` 词 =
用熔丝定义其它寄存器 PLM 的元配置（FEAT_OVR_PLM 的熔丝版祖先）。

注意反面先例：AD10x 的熔丝 PLM 在 0x8200d0..fc 而 GA100 社区图在
0x820050/54（ssdiag ADA_FUSE_ROWS 注释）——块内布局允许逐族微调，所以
消费 die 上某个词读 badf ≠ 块不存在，可能只是挪了位。

### 4. 实验纪律同构（物理注入与软件 ROP 收敛到同一认识论）

`glitch-loop/ALGORITHM.md` vs 我们的安全宪法，逐条对应：

| 他们的规矩 | 我们的宪法 |
|---|---|
| never replay the uncertain physical issue | #2 STOP 后同会话绝不重试 |
| two matching, independent read-only baselines | #5 每卡钉死身份 |
| never infers a fuse write route from alias values alone | #1 读回是唯一成功判据 |
| classify from validated evidence, preserving partial observations | badf 三桶，垃圾分桶不报"不可读" |
| a reset / new specimen begins a new decision context | 断电→正常引导→再来 |

`gpu0-registers` 的 contract crate 把纪律做进了类型系统：
`AttemptState::permits(next)` 重放门禁、`Eligibility` 枚举**只有 `Unproven`
一个变体**（分析层结构性禁止自动宣布"可烧"）、全链 content-addressed
Digest 收据 + pinned map digest 校验、`NegativeRebootIntent` 负控类型、
capture 收尾恢复熔丝地址与 PCI command（devres 契约的用户态投影）。
Goldilocks 成功判据是纯读回合取（FUSECTRL=IDLE ∧ CRC_STATUS=0x55 ∧
17 别名全零 ∧ DSOV=0 ∧ SBFE=0 ∧ EN_SW_OVERRIDE=1 ∧ 三 PLM 全开 ∧
WDATA_WR_SECURE=0）——我们 FINAL 报告"多寄存器合取、单值永不构成证据"
的范本。SENSE_CTRL 不刷新 DSOV 的重初始化不对称，进 booter/FWSEC 审计
checklist：任何"重新加载/复位"命令逐字段核对哪些状态真被刷新。

### 5. 借鉴与不借鉴

- **借鉴（已落地 ssdiag v0.7.4）**：GA100 词典驱动的跨族只读探测（§6 表），
  一轮回答 TU106/GA106 上这些词的存在性。
- **借鉴（方法论）**：跨 SKU 差分比对 FF 值 vs 有效选项字反推映射（无官方
  映射时的唯一可行建法）；badf20xx 双掩码意识——GA100 实证 floorsweep 分
  `_DISABLE`（分段）与 `_DEFECTIVE`（良率），我们的 badf20xx 桶可能混着
  两者，同 SKU 多卡 A/B 可切分。
- **不借鉴**：物理攻击本身——出圈（宪法 #7 写操作分级）、不可逆风险面、
  与软件交付物定位不符。硬件战役若单独立项，工程参考 = PWMVID 拦截式
  glitcher + S3 循环 + SBC 保姆 + 有界采集引擎。

### 6. 进 ssdiag sweep 的寄存器全表（v0.7.4 实验面）

GA100 名 → 偏移（BAR0）；`NV_FUSE_OPT_` 前缀统一省略。判读法见 §7。

**熔丝控制器核心（GA100 core map）**

| 词 | 偏移 | 语义 |
|---|---|---|
| FUSECTRL | 0x00820000 | FSM 状态（GA100 判 IDLE=0xe0040000） |
| FUSEADDR | 0x00820004 | 行寻址 |
| EN_SW_OVERRIDE | 0x00820040 | 选项字影子总开关（漏洞链支点；GB20x 同位） |
| FUSEDEBUG | 0x00820060 | bit1 切 RIR 宏视图（AD10x 注释同位） |
| CRC_STATUS | 0x00820070 | FF 链解析状态（GA100 判 0x55=双半无误） |
| ENABLE_FUSE_PROGRAM_STATUS | 0x00820078 | EFP 状态（疑似 glitch canary） |
| DISABLE_FUSE_PROGRAM_STATUS | 0x0082007C | （AD10x 表已有 DISABLE_FUSE_PROG 同位） |
| DISABLE_SW_OVERRIDE_STATUS | 0x00820084 | DSOV 状态（SENSE_CTRL 不对称的观察点） |
| FUSEWDATA_PLM / FUSECTRL_PLM / FUSEOPT_PLM | 0x008200F4/F8/FC | 熔丝域自己的 PLM 三件套 |
| RING_GLOBAL_CTL / RING_RESET_PLM | 0x00120060 / 0x001200A0 | PRI 环（GA100 判 RING_GLOBAL_CTL=0） |

**17 个 row0/1 安全别名（goldilocks 清单）+ 2 关键词**

| 词 | 偏移 |
|---|---|
| DEBUG_FEATURE_SW_OVERRIDE_ENABLE | 0x00820148 |
| IST_DEBUG_FA | 0x00820158 |
| PRIV_SEC_EN | 0x00820434 |
| SECURE_PRI_SOURCE_ISOLATION_EN | 0x00820410 |
| PRIVKEY_ACC_DIS | 0x00820324 |
| SFK_ACC_DIS | 0x008205A8 |
| SECURE_PMU_DEBUG_DIS | 0x00820640 |
| SECURE_SECENGINE_DEBUG_DIS | 0x0082063C |
| SECURE_NVDEC_DEBUG_DIS | 0x00820644 |
| SECURE_MINION_DEBUG_DIS | 0x008206FC |
| SECURE_GSP_DEBUG_DIS | 0x0082074C |
| HDCP_RAM_ACCESS_DIS | 0x008207F4 |
| DEBUG_SW_OVERRIDE_ENABLE | 0x00820E20 |
| XV2CLK_RESET_RETIME_DISABLE | 0x00821064 |
| SECURE_FUSE_RESENSE_DISABLE | 0x00821058 |
| SECURED_BURN_FEATURE_ENABLE | 0x00821108 |
| SECURE_XUSB_DEBUG_DIS | 0x00820B98 |
| SECURE_FUSE_WDATA_WR_SECURE | 0x0082048C |
| DEVID_SW_OVERRIDE_DIS | 0x00820584 |

（`FEATURE_FUSES_OVERRIDE_DISABLE` 0x008203F0 已在 PRIV_ROWS，不重复。）

**SM_SPEED_SELECT 熔丝族（SS0/SS1 的熔丝级兄弟；= BLACKWELL_ROWS 同偏移）**

| 词 | 偏移 |
|---|---|
| SM_SPEED_SELECT_DP | 0x00820224 |
| SM_SPEED_SELECT_FFMA | 0x0082059C |
| SM_SPEED_SELECT_FMLA16 | 0x008207D4 |
| SM_SPEED_SELECT_FMLA32 | 0x008207D8 |
| SM_SPEED_SELECT_IMLA0..4 | 0x008207DC/E0/E4/E8/EC |

**STATUS_OPT_\* 有效值读出（20 标量 + 3 数组）**

| 词 | 偏移 | | 词 | 偏移 |
|---|---|---|---|---|
| HALF_FBPA | 0x00820C00 | | FB_CONFIG | 0x00820C34 |
| DISPLAY | 0x00820C04 | | FBP | 0x00820D38 |
| DISP_HEAD | 0x00820C08 | | NVENC | 0x00820D68 |
| NVJPG | 0x00820C0C | | GC6_ISLAND | 0x00820D6C |
| HALF_LTC | 0x00820C10 | | NVLINK | 0x00820DB8 |
| FBIO | 0x00820C14 | | SYS_PIPE | 0x00820E30 |
| FBPA | 0x00820C18 | | OFA | 0x00820E34 |
| GPC | 0x00820C1C | | PES_GPC[0..15] | 0x00820DBC+4n |
| PERLINK | 0x00820C20 | | ROP_L2_FBP[0..15] | 0x00820D70+4n |
| NVDEC | 0x00820C24 | | TPC_GPC[0..31] | 0x00820C38+4n |
| SEC / PCIE_LANE / SPARE_FS | 0x00820C28/2C/30 | | | |

（TPC_GPC[0..7] 与 dump_tpc 的 STATUS 基址同位——那边只对 ampere/ada 打，
本表全族打印即是补齐。）

### 6b. 词典覆盖核算（2026-11-12 全仓复核）

ga100vfi 仓库的寄存器数据 = 恰好三张图（data/README 自证）：options 672 +
status 84 + core 15；baseline/linux/maps/waveform/leaf-api 五个源文件 grep
无额外偏移。覆盖核算：**status 84/84 ✓、core 15/15 ✓、options 首轮仅 29/672**
——缺口是本节 §6 之外的全部选项词。同日补齐（同钉 0.7.4，同名重建）：

- **`_DISABLE/_DEFECTIVE` 对**（34 词）：FBIO/FBPA/FBP/PES/ROP_L2/NVDEC/
  NVENC/NVJPG/OFA/NVLINK/SYS_PIPE/DISPLAY/PCIE_LANE 各自的熔丝侧禁用与
  缺陷掩码（STATUS_OPT_* 的投影源、GA100VFI FF 烧写目标族）+ DISP_HEAD/
  PERLINK/SEC/GC6/HALF_FBPA/HALF_LTC(_ENABLE 极性)/FB_CONFIG/
  GEN3_SPEED_DISABLE。
- **PCIE_DEVIDA/DEVIDB + MAGIC_A-D**（6 词）：设备 ID 与 Gen4 魔术位。
- **TPC 逐 GPC 三族**：DISABLE 连续 0x820760+4g、RECONFIG 连续 0x820788+4g
  （各 8）、DEFECTIVE 散布 8 词。
- **_CP 影子族全量 24 词**：EN_SW_OVERRIDE 后面的软禁用副本——GA100
  170hx-rir-tool 先例里**可易失改写回启用切断单元**的层（OQ#13 Ada 臂的
  消费卡候选；本轮只读）。

补后 options 覆盖 ≈120/672；**其余 ~550 词有意排除**（XUSB/AZA 音频/ADCS/
时钟树/Tegra 遗产/FPF 备用熔丝 0x8242xx——GA100 专属块，跨 die 信息价值
低），排除理由已注进两张表的源码注释。另记：capture crate 的 512 行
CMD_READ 原始行读出是**写驱动**的操作（FUSEADDR/FUSECTRL 命令），不入
只读 sweep；TU106 解锁态 FUSECTRL_PLM/FUSEOPT_PLM=OPEN 使其成为候选
实验（单独立项）。

### 6c. 覆盖表 TU106 首轮（2026-11-12，ssdiag-v074-ga100vfi-cover.log）

新 72 读在两个面上各跑一遍，五个硬结果：

1. **PCIE_DEVIDA（真 bank 0x214D8）= 0x00001f07——本卡自己的设备 ID**。
   熔丝 bank 自报身份，shifted bank=熔丝身份的**最终确证**（DEVIDB=0x1f47
   =同 die 姊妹 SKU 槽）。
2. **NVLINK_DISABLE（0x21684）= 1 ↔ STAT_NVLINK=1**——熔丝词与状态词跨层
   互证（NVLink 关是分段不是缺陷：DEFECTIVE=0）。
3. **除 NVLink 外全部 _DISABLE 掩码=0**：FBIO/FBPA/FBP/PES/ROP_L2/NVDEC/
   NVENC/NVJPG/DISPLAY/PCIE_LANE/SEC/GC6 全 0——**2070 的 GPC 3/4/5 切割
   不在 _DISABLE 掩码里承载**（OPT_GPC_DISABLE=0 早有此象，现在整族确认）；
   floorsweep 状态只经 STATUS 线表达，TPC_DISABLE/RECONFIG 真bank 上
   badf5040（PL0 不可读）。
4. **_CP 影子层在 Turing 存在且全零**：16 个主 CP 词明文可读、全 0（OFA_CP/
   SYS_PIPE_CP/TPC6-7_CP 不可读=对应块缺位——又一 GPC 数佐证）。OQ#13
   消费臂的数据点：影子层在、无活动覆盖。
5. **平铺面选项词对本 die 非权威**：GEN3_SPEED_DISABLE 平铺=3 vs 真 bank=0
   vs 卡实际训练 Gen3（LnkCap max Gen3）——真 bank 与硬件一致，平铺面
   的非零值是另一套解码的巧合内容；PCIE_LANE_CP=3/DISPLAY_CP=1 同理。
   平铺面新可读词（ROP_L2_DIS/OFA_DIS+DEF/FB_CONFIG=0）与真 bank 同值，
   但以真 bank 为准。附注：PCIE_MAGIC_D=0x16480000 与 XP3G_STATUS3 逐位
   同值——同源寄存器双孔径嫌疑，记录不裁决。

### 6d. GA102（2204，3090 级）词典轮（2026-11-12，diag-unlock-v074-ga102-dict.log）

Linux 侧 diag-unlock.py（0.7.4 面）首张 Ampere 词典，UNLOCKED 态（熔丝
boot-static=出厂值）。0x820xxx = Ampere 真 bank（AD10x/GA10x 惯例）：
**全别名集明文、零 badf1100 缺槽**——Ampere bank 覆盖比 Turing 全。

1. **PCIE_DEVIDA=0x2204=3090 自报身份**（DEVIDB=0x2244 姊妹槽）——bank
   自识别 2/2 跨族（TU106=0x1f07）。
2. **SECURED_BURN_FEAT_EN=0 + EN_SW_OVERRIDE=1 + ENABLE_FUSE_PROG_STAT=1**
   （对照组：GA100 量产 SBFE=1；TU106 槽缺）。两读：①消费 Ampere 出厂
   SBFE=0（L2 语义门在 GA102 **默认开**）；②读数被 EN_SW_OVERRIDE=1 的
   影子污染（但 DSOV_STATUS=1 应挡影子，且其余安全词全是量产 1 姿态——
   SBFE=0 夹在 1 里反常突出）。无论哪种，**本卡剩余的熔丝写阻断只剩
   WDATA 端口**：FUSEWDATA_PLM=0xffffff8f 关 + WDATA_WR_SECURE=1 +
   DSOV=1（挡 kate 影子路线）。判别器=任意 stock GA10x 样本（我方链
   不写 0x820xxx，stock 机同样带驱动，一词即可定）。
3. **熔丝速度选择签名与 TU106 完全相同**（FMLA32=1、IMLA4=1、余 0），而
   3090 的 FP32=市场规格=满公式——**selector 1 ≠ 钳制**。OQ#10 的
   "2070 stock FP32 半速"推测**作废**；selector 是档位码非钳制深度。
   30 系 TF32 钳（#80/#194 ×0.5）不经这九词承载。
4. **跨层互证再添两对**：NVDEC_DISABLE=2 ↔ STAT_NVDEC=2（NVDEC1 关）；
   TPC_DIS[0]=1 ↔ TPC_GPC STATUS[0]=1 ↔ GA100_SM_STAT[0]=1 三方一致，
   84 SM − 2 = 82 ✓ 3090。GA102=7 GPC（TPC_DIS[7]/TPC7_CP/TPC7_DEF
   badf、余可读）。
5. **_CP 影子层 Ampere 活跃**：SYS_PIPE_DISABLE_CP=1——首个非零 CP 覆盖
   （消费卡无 MIG，经 CP 层表达）。CP 层不只是存在，是**活的覆盖状态**，
   OQ#13 易失回启假设加权。
6. **镜像三列改写**：−0x800000 列在 GA102 读出与 TU106 **逐位相同**的值
   （0x22582245、0xff000000）——该列 die 无关，根本不是 per-die 选项
   bank（共块/未解码读），假说③"两库并存"对 −0x800000 死刑。−0x7FF000
   列在 GA102 **解码**（预期 badf 落空）——第三张面：PLM 形值
   0xffffffcf、新毒值码 **badf1002**（#3 词典未载）、WDATA=0x39、
   SBFE=badf1100。三面各表。
7. **Ampere FEAT 簇扩展词首次活读**（TU106 永远 badf 的 0x8238xx）：
   0x823808=0x380、0x82380c=0x00888888、0x823810=0x002aaaaa、
   0x823814=0x233、0x823b00=0x4b8f——0x823xxx 块布局新窗口（0x888888/
   0x2aaaaa 的字段模式疑与逐类速率掩码有关，下一轮分析）。
8. 杂项：FUSECTRL=0xe0040000=GA100 IDLE 同码（TU106 0xc0040000 异码）；
   CRC_STATUS=0x4555（GA100 判 0x55+bit14）；FUSE_VER=3 可读；
   WPR/WPR_CFG_PLM=0xcb8f 族（=OQ#8 AD107 原厂重锁模式跨族确认）；
   GSP_CPUCTL=badf5720（0x56 码族）；MAGIC_D=0x10a80000≡XP3G_STATUS3
   ≡OPT_MAGIC（0x820520=MAGIC_D 同址——三词一源，2/2 跨族）；
   LnkCap2=0x1e 含 bit4=Gen4 能力、LnkCtl2 TLS=Gen3（当前目标）；ReBAR
   BAR1 cap 支持至 1G 档（0x0460）。

**四层阶梯按族修订**：L2（SBFE）GA100=1 锁、GA102=0 开（待 stock 样本
钉死）、TU106=槽缺——门槛阶梯是**逐族结构**，不是统一深度。

### 6e. GA106 stock 对照轮（2026-11-12，2504/3060 12GB，ssdiag-v074-ga106-stock-dict.log）

**对照判别闭合**：stock（PLM=8f 关、SS0=厂值、canary cleared、从未过链）
下 `SECURED_BURN_FEAT_EN=0` 与 `EN_SW_OVERRIDE=1` **原样复现**——§6d 的
"解锁/我方驱动侧产物"假说死刑，**stock Ampere 姿态=SBFE 0 + ENSWO 1**
（GA102=GA106 两 die 一致）。L2 门 GA102/GA106 消费线默认开升格为定论
（判别器一词闭合）；剩余熔丝写阻断=WDATA 端口（8f+WR_SECURE=1+DSOV=1）
不变。附带价值：这是**首个 legacy 驱动模式（EnableGpuFirmware 未设）的
Ampere 词典样本**（3090 那张是 GSP 模式），WPR2_LO/HI=0x1ffffe00/0 =
OQ#7 冷窗口默认态 ✓（无 GSP-RM 在跑）。

**stock GA106 FEAT 簇首读**（#70/#71 那批解锁时没有厂值）：FEAT_SS0=
**0x10210040**（[. r4 . . r1 r2 . r1]，无 override 位）、SS1=0x3（DP=r3）、
READOUT_1=0x00400080（gapped 解码：imla0=0 fmla16=0 fmla32=1 ffma=0
imla1..3=0 imla4=1 DP=0；field 3 bits 10-12 全 0，仅 fmla32/imla4=1）。熔丝
speed-sel 与 READOUT 互证（fmla32=1↔1、imla4=1↔1）。**#70/#71 的 FP16 1.80×
算术候选闭合**：SS0 nibble1=r4（fmla16 位域，视字段序）→ 解锁清 0，
1/1.80≈0.556=code-4 速率——厂值钳制签名与实测增益首次对上（需 theoretical-uplift
交叉核对）。SS0 字段序存疑：nibble1=4 而 READOUT 仅 fmla32=1/imla4=1（ffma=0）
——nibble 序或与 READOUT 错位（fmla16/ffma 互换），待 GA10x 解码口径核。

**TPC 双掩码首次同卡齐现**：TPC_GPC0_DEFECTIVE=**0x08**（本轮全套数据
唯一非零 defect 词）——GPC0 的 TPC3=真缺陷；STATUS=0x28（TPC3+TPC5）；
TPC_GPC0_DISABLE=0x08（熔丝禁用词承载缺陷位）、TPC_GPC0_DISABLE_CP=
0x08（CP 影子同步镜像）。结构：**TPC3/GPC0=缺陷（disable 词+defect 位
双载），TPC5/GPC0-2 与整 GPC3-6=纯分段（无 disable 词载体，STATUS 独载）**
——kate 博客的 _DISABLE/_DEFECTIVE 双掩码结构在消费硅首次实证，且分段
切法（同 TPC5 跨 GPC+整 GPC）与 TU104 KO 的"配置切割"形态同族。

**几何极性疑问（新开）**：28 TPC 活 × bit=off 读法 ≠ 28 SM（3060），
bit=on 恰=28——但 GA102 的 82 SM 强制 bit=off（41 TPC×2）；同族两 die
极性矛盾，或 GA106 的 TPC:SM 映射/缺席编码不同（GA106 GPC6=0x3f/GPC7=
0x00 vs GA102 GPC7=badf）。判别器=GR 拓扑锚（0x409604 现为 turing 门，
下轮放全族）+第二张 GA106。显存侧同疑：STAT_FBIO=STAT_FBP=**0x38**、
ROP_L2_FBP[3..5]=3——FBP 掩码↔ROP 数组内部自洽（3/4/5），192-bit 的
3060 需要 FBP 字段宽/恒置位假设再核（GA106 若 3-FBP die：bit0-2 字段+
bit3-5 恒置=TU104 模式，但恒置段只有 3 位与 TU106 的 4 位不同宽）。

**新活值**：L2_CANDIDATE(0x821200)=**0x81**（GA102=0、TU106=badf）——
aajax L2 禁用掩码层在 GA106 承载真实切片切割（L2_EFF=0x81、SW=0）。
FEAT 扩展词跨 die 分类：0x82380c=0x888888/0x823810=0x2aaaaa/0x823814=
0x233 三 die 恒同=常量非速率掩码；**0x823808（GA106=0x281/GA102=0x380）
与 0x823824（1/0）=逐 die 字段**——真正的 SKU 状态候选。镜像 −0x800000
列的"die 无关"要弱化：SM_SPEED_DP=0x22582245 3/3 恒同，但 CRC（0x14710
vs 0x4001ad50）与 DEBUG_FEAT（GA106=badf5720!）逐 die 异——混合面。
−0x7FF000 第三面：WDATA=0x39、0xffffffcf 与 GA102 同值，SBFE=badf1100
三 die 恒同。杂项：XP3G_PLM0=0xffffff8f（TU106 OPEN 仍是孤例✓）；
0x9a0168=0x82006bcf（含 0x8200 的怪值，GA102/TU106=0xffffffcf，记录）；
GFW_PLM=0x8b8f=Ampere 形（Turing=0xffffff8f）。

### 6f. GR 拓扑字全解码 + 4×3090 抽奖轮（2026-11-12，0.7.5 三读）

证据：`tu106-1f07/ssdiag-v075-gr-anchor.log`、`ga102-2204/gr-anchor-round/
diag-unlock-v075-4x3090.log`、`ga106-2504/ssdiag-v075-gr-anchor.log`。

**GR_TOPO_409604 编码定谳（四点定标）**：byte3=**FBIO 数（bus/32）**、
byte2=**ROP 分区数（×16）**、byte0=**活 GPC 计数**、byte1 恒 0——

| die | GR | bus/32 | ROP/16 | 活 GPC | SM 校验 |
|---|---|---|---|---|---|
| TU104 KO | 0x06030005 | 6=192-bit | 3=48 | 5 | 30 ✓ |
| TU106 2070 | 0x08040003 | 8=256 | 4=64 | 3 | 36 ✓ |
| GA102 3090 | 0x0c060007 | 12=384 | 6=96 | 7 | 82 ✓ |
| GA106 3060 | 0x06030003 | 6=192 | 3=48 | 3 | 28 ✓ |

（TU106 1e93 的 0x08040006=6 活 GPC 亦合：3080 Ti mobile 12 GPC 活槽。）
早期"byte3=die GPC 槽位"解读**作废**（GA102 的 12 无法是 GPC 数）。

**OQ#19 ①关闭**：GA106 活 GPC={0,1,2}（4+5+5 TPC）× 2 SM = 28 ✓——
bit=off 极性全族统一，bit=on 的"28 TPC"是数字巧合；GA106 die GPC 槽=7
（TPC_GPC7_DEFECTIVE 越界 badf），GPC3-6 整关、GPC0 缺 TPC3（缺陷）+
TPC5（分段）。**③ L2 切片假说自洽**：L2_CANDIDATE=0x81 = 8×512KB 片关
bit0/7 → 6 片 = 3MB ✓ 3060（GA102 12 片全开 6MB ✓）——L2 掩码 = 512KB
粒度切片禁用（待 aajax 布局复核）。②显存掩码收窄：FBP 侧 3 活 ×64-bit=
192-bit ✓（GA106 die 疑同 GA102 的 6-FBP 系统）；STAT_FBIO 与 FBP 同值
（0x38）待解释——残项。

**4×3090 抽奖**（WS-C621E-SAGE，全部解锁态保持）：四卡 GR 逐位同值、
TPC 抽签各不同——3b/86=GPC0.TPC0（无缺陷位）、**5e=GPC4.TPC1
（DEFECTIVE=0x02 真缺陷）**、**af=GPC6.TPC2（DEFECTIVE=0x04）**；84−2=
82 SM 全对。CP 影子随缺陷位镜像（5e/af 的 TPCn_CP=缺陷位）。0x823808/
0x823824 = **逐卡状态**非逐 die（3b: 0x380/0 与 86: 0x01100382/1 同切
不同值——同族内还漂，归属未明）；0x9a0bfc 计数器每卡不同（0x0a030b37 /
0x2b252e1c / 0x38333b27 / 0x1b141f08）。四卡同时保持解锁 = 多卡解锁态
共存 4 点实证。GA106 镜像 −0x800000 列的 DEBUG_FEAT=badf5720（0x56 码
族）与 GA102 的 0xff000000 不同——该列逐 die 异质性再+1。

### 6g. #237 拆解轮：AD103 六页捕获 + 595.44.15 绑定表（2026-11-13）

来源：issue #237（JeusChrit）两附件（`docs/evidence/ad103-2704/`，GPL-2.0
署名归档）——RTX 4080（AD103-300，2704）stock 引导的 6 页被动 BAR0 捕获 +
150 条 OBJFUSE+0x118 查询描述符/64 对 VBIOS app08 override/50 条 RPR v2
目标/FWSEC 五芯位图。**出处核验三层**：①内部一致（描述符 Saved word 列与
其 dump 逐值互证：c1c=0xf80=七 GPC、c24=0x0e、d38=0x30=4 FBP）；②外部一致
（与我们五 die 实测零冲突，且 0x82380c=0x00888888 恒同性=app08 写入、
0x82382c 分族 8/a、0x820d80/84=3 **顺解 TU106 ROP_L2_FBP[4..7]=3 悬念**
=缺席单元惯例）；③限定（dump 只覆盖页 0+3-5，**0x821000-0x822fff 未捕获**
——ROP per-GPC/RECONFIG/override 对/trims 只有拆解出处；HAL 槽位主张无法
本地复验，按社区 RE 分层收录）。

**两悬案当场告破**：①stock `EN_SW_OVERRIDE=1` = **VBIOS app08 0x6ae4 例行
写**（PL2，先验 0x823b24/28 bit6）——非异常非我方痕迹；②GB206 PES_GPC 全
badf = **GB20x HAL 67-71 把 PES 搬到 0x822a78+4g**（0x820dbc 仅 GA100/
Ampere/Ada），0x822a68=GB20x OFA。另：OBJSEC2+0x3a0 非启动门（0x56 查询
错被吞成 0 输出）——#3 词典"安全 PLM"读码语义旁证；TU102/116 的 OBJBSP
writer 0x215ca0 验 0x8200f8 **bit4=PL0 写使能**、app08 验 0x823b24/28
**bit6=PL2 写使能**——PLM 位义首批一手语义。

**探测面落地（ssdiag/py 0.7.9）**：GPC 数组全族 0..11（AD102 十二槽）；
Ada RECONFIG 0x822800+4g（**我方旧表 0x820788 是 GA100 布局猜错**）；
per-GPC ROP 0x822880+4g（≠per-FBP 组掩码 0x820d70）；时钟 trims
0x8213a0-3ac（10 位=s6 温度+s4 电压，#147 UV 线相关）；override 对区
0x822148-1fc/0x822300-444（非零对打印）；PLM 位注记；GB20x PES/OFA 搬家
面。待实机：我们的 4060L/X99/3090 一轮即得 Ada/GB20x 侧首采。

**遗留解析缺口**：PES 掩码=~低16位(STATUS)&((1<<LITTER_NUM_PES_PER_GPC)-1)
补码裁剪语义未入解码（现印裸值）；NVDEC 五槽读法（AD103 0x0e=NVDEC0+4 活
=2 ✓、GA106 0x02=1 ✓、**GA102 0x02 vs 3090 双 NVDEC 仍不合**——待其
LITTER 宏表）；0x823808/0x823824 逐卡语义未明（AD103 新样本 0x00100380）。

### 6h. 四 die 0.7.9 轮（2026-11-14，TU106/GB206/AD107/GA106，four-die-079/）

四机回归 + 新面首采，全部只读。**GB20X_PES 0x822a78+4g 在 GB206 解码**
（首批 GB20x PES 数据）：`08,08,08,0f×9`——补码裁剪语义（(~w)&clip）确认：
GPC0-2 = 3 活 PES × 4 SM = 12 SM/GPC × 3 = **36 SM ✓**，GPC3-11 = 0x0f
缺席全关。**FBP_LTC 0x822900 的 0xff 对逐位命中 #237 预测**（GB206 2 活
FBP + 6 缺席=0xff）。

**LTC_FBP absent=3 跨五 die 完美按位宽分布**：TU106[4..7]=3（4 FBP）/
GB206[2..7]=3（2 FBP）/AD107[2..5]=3（2 FBP）/GA106[3..5]=3（3 FBP）/
GA102 全 0（6 FBP）——缺席惯例定谳，可作为 die 的 FBP 数读出器。

**PES_GPC 补码裁剪全族确认**：AD107 `4,4,4,7×5`（~4&7=3 → PES2 关 →
2 PES × 4 SM = 8/GPC × 3 = **24 SM ✓**）；GA106 GPC3-6=7 缺席 ✓；
GB206 搬家址同语义。**ROP_GPC_ADA 0x822880+4g** 在 GA106/GB206/AD107
解码：缺席 GPC=3（GA106 [3..6]、GB206/AD107 [3..11]——缺席惯例延到数组
边界外，越界不 badf）。

**PLM 位义判别器首采**：`PLM_PL0_WE bit4`（=FUSECTRL_PLM bit4 投影）：
TU106 解锁=1 / AD107 stock=1（其 FUSECTRL_PLM 亦 OPEN）/ GB206 stock=0
（fb8f PL0 关）——bit4 即 PL0 写使能的实际状态位。**PLM_PL2_WE
0x823b24 bit6**：GB206=**1**（PL2 写使能开着！）vs AD107 stock=0 / 
TU106 badf——GB206 的 app08 门默认开，Ada/Turing 不可读，新判别器挂
OQ#19 族。**CLK_TRIMS**：GB206/AD107/GA106 全 0（trim 未设）、TU106
badf（PLM 挡）——TU106 轮暴露 badf 进解码的 bug（印出假 +0/+1），当日
修（badf 行印桶标不解码），py 同步对齐。

**AD107 SS0 跨引导漂移（OQ#12 数据点）**：同卡同驱动（610.74 LEGACY）
两日 stock 读数 `0x05100071` → `0x05110071`，nibble4 0→r1——厂值字段
也有 boot 间漂移，OQ#12 的"回锁值方差"再+1 例（此前只记录了解锁后回锁
方差）。

**GB206 其余**：CLK_TRIMS 全 0、OVR_PAIRS 首现部分可读（一对 d=0x0），
TPC_RECFG GA100 布局 0x820788 在 GB206 尾部有活值（0x10301@6）——
"GA100 布局猜错"的结论要再细分：0x822800 是 Ada 布局，但 0x820788 在
GB206 非全 badf。

### 6i. #237 三轮：L2 切片位置修正——平面 BAR0 可达（2026-11-17）

JeusChrit 追溯了 MemorySystem+0x87a0 记录区的构造器：所谓"per-LTC 映射孔径
+0x2c"实为**平面 BAR0 地址**——记录 K 的读 thunk 就是根 BAR0 映射加
`NV_LTC_PRI_BASE 0x00140000 + 0x2000*K + 0x2c`（stride=NV_LTC_PRI_STRIDE
0x2000；广播字 `0x0017e02c` = NV_PLTCG_LTCS）。即 4090 的 3/4 LTS L2 切片
切口可直接只读探得：**切片掩码 = (~(val>>10)) & 0xf**（4 切片/LTC）。同寄
存器另有 readers 读 bits 9:8 与 bits 15:10&0x3f；app01/07/08 与 595/610
GSP 全扫描**零写者**（boot-static；app08 只写 0x1417e000/0x1417e27c 的
广播对）。ssdiag/py 0.7.9 已加 `LTS_L2SLICE` 面（12 LTC 槽逐槽解码
active slices N/4 + 广播行）。此前"映射孔径路径不可达"的口头结论作废。

### 6j. #237 四轮：AD102 4090 首采 LTS + per-FBP packing 恒等式定谳（2026-11-20）

JeusChrit 用 0.8.2 跑出 **AD102 4090（2684/19da:4675）首份 LTS_L2SLICE 实测**：
12 LTC 全 3/4（72MiB/96MiB），disabled 切片索引呈回文模板
`[0,3,1,2 | 2,1,3,0 | 0,3,1,2]`（每条 slice lane 恰关 3/12，48 片关 12）。
**并钉死 packing 恒等式**：MemorySystem+0x940 在 AD102/AD103（0x4ab728）逐
FBP 打包 `(LTC[2f+1]<<4)|LTC[2f]` 的**原始 disable nibble**（bits[13:10] 原值，
补码才是 active 掩码）→ 正是 `0x821200`/`0x822900` 上的字节（FBP0=(8<<4)|1=
0x81 ✓）；GH100/GB20x（0x4ac6ec）则直读 `0x822900+4*fbp`。由此三组 per-FBP
数组定谳（sw/eff 相距 +0x880 = **Page-2 偏移规则**，平行 Page-0 的 +0x400）：

- `0x821200+4f`（f=0..5）= OPT_ROP_L2_DISABLE_FBP[0..5]（stage-1 熔丝禁用；
  GA100 词典的 0x8202c4 在 Ada 搬到这里）
- `0x822080+4f` = CTRL_OPT_ROP_L2_FBP[0..5]（stage-2 SW/RPR 控制掩码，RPR
  记录 37-42；OBJFUSE +0x228 = 0x557b54）
- `0x822900+4f` = STATUS_OPT_ROP_L2_FBP[0..5]（生效 8-bit disable；OBJFUSE
  +0x270 = 0x557c5c；**缺席 FBP 读 0xff = 8 片全关**——AD103/GB203 256-bit
  的 0xff 对由此得解）

预测 4090 全序列 `0x81,0x42,0x24,0x18,0x81,0x42`（=单测锚
`l2_pack_matches_ad102_4090_capture`）。per-GPC ROP 同规则：0x822000+4g →
0x822880+4g（GPC0 禁 → ROP_GPC_ADA[0]=0x3，176/192 ROP 活）。

**ssdiag/py 0.8.2 同名轮新增面**：`L2_FBP`（三数组 6 词 + packing 交叉验证
`cand=pack`/`!=pack` 标记）、`L2_DEF_SCAN`（0x8211c0..0x821240——Ada 的
OPT_ROP_L2_DEFECTIVE_FBP 猎场：595 caller 0x6c7334 读 OBJFUSE +0x228 后紧读
+0x248 取伴掩码 AND 入）、`APP08_SRC_A/B`（0x821480-584/0x822a48-2c44，
app08 0x6ae4 的源表——验证带不带 4090 切片模式还是 AD103 值）、app08 完整
写门（helper 0x944c：`(0x8203f4&1)!=0 || (0x8204e4&1)==0`，retail q1=0/q5=1
→ BLOCK；加 PL2 对 bit6 → `APP08_WRITE_GATE`；DMEM 0x646/0x64d ROM 内部）、
`LTCNT_LO/HI/SRC`（0x17e000/0x17e27c 广播对 + 0x12006c 低 5 位源——app08
65b1..6647 拷贝；GSP MS+0x740/+0x638 亦读写 0x17e27c bits[4:0]）、以及
**Ada 老 GA100 标签修正**（SM_OVR/STAT 注记 0x820838、TPC_RECFG_G100 更名、
SYS_PIPE 行注记 TPC disable bank A 0x8203a0-bc、GPC7 对 GA100-only、
0x8203f0 双印去重）。app08 四门补充：0x6ae4 写 64 对前还查
`DMEM8[0x64d]!=0` + 0x944c + 两处 PL2 bit6，并先写 0x820040=1
（EN_SW_OVERRIDE）与 0x820410=1（SECURE_PRI_SRC_ISO_EN）；0x73a4 XVE 例程在
`0x820148&1`（DEBUG_FEAT_SW_OVR_EN）时写 0x820520 bit21。

### 6k. #237 四轮首验：0.8.2 双 die stock 轮——packing 恒等式第二 die 实证 + app08 门预测命中（2026-11-20）

2070（1f07 stock）+ 3060（2504 stock）先跑（`ssdiag-082-round4-stock-*.log`；
exe sha f8f4291a）：

- **GA106 packing 恒等式现场验证（第二 die）**：LTS_L2SLICE 6 活 LTC
  （0444/2044/0844/1044/1044/0844，切口 [0,3,1,2,2,1]，LTC6..11 badf2036-3b），
  L2_FBP 三活 FBP 全 `cand=pack eff=pack`（0x81/0x42/0x24）——**OQ#19 ③ 旧模型
  作废**：`L2_CANDIDATE=0x81` 不是"8×512KB 片关 2 片"，而是 FBP0 两 LTC 各关
  一片（LTC0 切片 0、LTC1 切片 3 → (8<<4)|1）；GA106 = 3 活 FBP × 2 LTC ×
  3 切片。FBP[3..5] cand=0x00 而 eff=0xff → **eff ≠ cand|sw，缺席 FBP 有
  强制项**（新模型细节，待 0x4ab728 侧核对）。
- **app08 门 retail 预测逐位命中**：GA106 `Q1=0x00000000`（bit0=0）、
  `Q5=0x00000001`（bit0=1）→ `HELPER=BLOCK` → `WRITE_GATE=CLOSED`——
  0x8203f4/0x8204e4 的 query 映射与 retail 值在 Ampere 上实证（此前是
  〔JC-反汇编〕单源推断）。
- **LTCNT 恒等式跨族实证**：GA106 ltcnt=6（LO/HI/SRC 三源一致 = 6 活 LTC 槽）、
  TU106 ltcnt=8（8 槽全 4/4）。
- TU106 stock：round-4 全窗口（per-FBP L2 数组、DEF 扫描、SRC 表、gate query）
  **全部 badf5040 = PL0 挡**（存在性答案：Turing 上这些词在锁态不可读）；
  SS0=0x00021000（冷态不稳词第三次独立复现，READOUT 仍 0x00400080）。
- GA106 L2_DEF_SCAN **非零词**：0x8211d4/d8=0x1、0x8211e0=0x800、
  0x8211e8=0x1、0x8211ec/f0=0x41×2——语义未定（窗口内相邻 option 词），
  已录数待 4090 对照；窗口内 badf 岛 0x821218-1c / 0x821238-3c（**逐词 PLM
  粒度**，非整段）。
- 工具勘误（本轮抓到）：`PLM_PL2_WE` 行在 badf 词上印的 bit6=1 是毒值
  0xbadf5040 自己的位；gate 逻辑改为 badf→bit6=?、毒值永不参与 OPEN 判定
  （exe 换 sha 37afb795，同名 0.8.2）。

**AD107 4060L（28e0，G614JV stock）补跑**（`ssdiag-082-round4-stock-4060l.log`）：

- **packing 恒等式第三 die**：4 活 LTC 全 4/4（raw 0x44，槽 4..11 badf2034-3b），
  FBP[0]/[1] 全零掩码 `cand=pack eff=pack`（两 LTC 无切口）；FBP[2..5]
  cand=0x00 而 eff=0xff——**缺席 FBP 强制项第二 die 确认**（AD107 = 2 FBP）。
- **app08 门第三族（Ada）预测命中**：Q1=0/Q5=1 → BLOCK → CLOSED；且
  **PLM_PL2_WE 两词在 AD107 可读真值**（0xffffff0f/0xffffff8f，bit6=0）——
  毒值 bit6 修复后首个真值样本，gate CLOSED 由真 bit6=0 判出（非毒值）。
  完整链条自洽：app08 跑了前奏（EN_SW_OVERRIDE=1 + SECURE_PRI_SRC_ISO_EN=1）
  但 helper 0x944c 拦下 64 对写入——retail 上 OVR_PAIRS 目标区从未被写的
  原因链闭合。
- **APP08_SRC_A 在 AD107 可读且结构化**（GA106 全 badf 的同一区域）：
  66 词 = 8×0x100、8×0x8、~34×0x80、8×0x8 的**8 词一组**结构，值词表
  {0x100, 0x8, 0x80}；组内两个孤立 badf 岛（0x8214e8、0x821544）。
- **APP08_SRC_B 可读且呈 data/badf 交替**：128 词 = 64 对（Data 可读、
  Control PL0 挡）——data 序列 0x100×8、0x80×8、0x8×8、0x80×32、0x8×8，
  词表与 SRC_A 同。0x6ae4 的"读源对→写目标对"链路第一次有了可读侧样本；
  与 AD103 的 0x822148 值（0x0044/0x0840/0x0080）及 4090 切片模式
  （0444/2044/0844/1044）均不同——逐 die 表内容。
- **DEF 扫描共 trio**：0x8211d4=1、0x8211d8=1、0x8211e0=0x800 在两块 Ada die
  （无 L2 缺陷）都出现 → 非 OPT_ROP_L2_DEFECTIVE（常量性相邻 option 词）；
  GA106 独有 0x41×2。AD107 窗口无 badf 岛（GA106 有）——逐 die PLM 粒度。
- LTCNT=4（第三族）；GR_TOPO **第五锚 0x04020003**（4 FBIO 槽/2 ROP 分区
  ×16=32 ROP/3 活 GPC）；STAT_GPC=0xff8（bits3..11=GPC3..11 关）——
  **STAT_GPC=禁用 GPC 位掩码三 die 自洽**（TU106 0x38/GA106 0x78/AD107 0xff8）；
  FBIO≡FBP 词相等第二例（0x3c/0x3c，bits2-5 → 2 活 FBIO + 2 活 FBP 双 ✓）；
  NVDEC=0x0e（同 AD103，LITTER 编码悬案维持）；NVJPG=0xf、PERLINK=0x5
  （新值入档）。

**GA102 3090（2204，解锁态，Ubuntu 22.04 + diag-unlock.py 最新版）Linux 侧补跑**
（`diag-unlock-082-round4-unlocked-3090.log`）——py twin 新面首次实机验证：

- **四族恒等式 4/4**：packing 恒等式第四 die（GA102 全 6 FBP 在位，六行
  `cand=pack eff=pack` 全零掩码——首个全 FBP 活的 die）；LTS 12 LTC 全 4/4
  （48 切片全活 = 6MB ✓ 128KB/片）；LTCNT=12（三源一致）；app08 门
  Q1=0/Q5=1 → BLOCK → CLOSED（第四族）。**py 侧毒值修复实机生效**：
  PLM_PL2_WE 两词 badf → `bit6=?` 印出、gate CLOSED 由 helper BLOCK 判出
  （不碰毒值位）。
- **解锁态不影响 boot-static 面**：LTS/L2_FBP/DEF/gate 与 stock die 同形
  （零写者结论第四次自洽）；FEAT 开 + SS 活 + READOUT=0；WPR2 LO/HI 双非零
  （GSP in-OS 持窗，解锁态已知形态）；canary partial（A=0x0164c0de 活、
  B=0x04d963ef 死——B 被扰，SS 对仍在故解锁判定不变）。
- **DEF 扫描新离散**：共 trio（d4=1/d8=1/e0=0x800）第四 die 复现；
  **0x8211e8 第三种值**（GA102=0x40；GA106=0x1、AD107=0x0）；**0x41 词数
  逐 die**（GA102×4、GA106×2、AD107×0）——未识别词有了逐 die 离散度，
  4090 对照价值上升。
- **SRC_A/B 在 GA102 全 badf**（AD107 可读）——逐 die 可读性差异再添一例。
- STAT_GPC=0x0（GA102 7 槽全活，禁用掩码语义**四 die 自洽**）；NVDEC=0x2
  （Ampere 已知值）；TPC_RECFG_G100 idx6=0x10301（与 GA106 同词同位）；
  0x82380c=0x00888888 **四 die 恒值**（SS0 复位默认影子，非活 SS0 镜像）。

**容量级闭合（2026-11-20，事实锚定）**：AD102 满血（RTX 6000 Ada）96MB、
4090 砍 72MB 是已知真实——LTS 读数 12 LTC × 3/4 = 36/48 活 → **48×2MB=96MB ✓、
36×2MB=72MB ✓、12×2MB=24MB 切口 ✓** 三处算术精确咬合，AD102 slice=2MB 定谳。
推论：①回文模板 = 工厂"每 LTC 均匀关一片"的**产能分割切**（非坏件——4090
全部 DEFECTIVE 位为 0）；②4090 上 cand==eff 且 sw=0 → 24MB 切口烧在熔丝层
（OPT_ROP_L2_DISABLE_FBP），三层角色分工获容量级佐证；③aajax 512KB 假说
正式作废，slice 尺寸逐 die 设计。**逐 die 容量核算全闭合（2026-11-20，CUDA L2 属性=驱动主源实测收口，
GPU-Z CUDA 页读取）**：

- **TU106 2070**：属性报 **4096KB** = 32 片 × 128KB 精确（驱动证实，此前
  仅 spec 推算）
- **GA106 3060**：属性报 **2304KB** = 18/24 × 128KB 精确——**GA106
  slice=128KB 与 GA102 同代同尺寸定谳**；TPU/Wiki 的 3MB（3072KB）是
  **die 容量**（24×128KB），非 SKU 容量——GA106 的 L2 切割此前无人知晓，
  公开 spec 对 3060 失真 25%（768KB=恰好 6 个被切切片）
- **AD107 4060L**：属性报 **32768KB** = 16 片 × **2MB** 精确——**Ada 代内
  slice 均匀（AD102/AD107 同 2MB）**；4060L 切 SM（36→24）但 L2 16/16 全活
  （无 L2 切口）——分割策略逐 die/SKU 不同（对照：AD102 4090 SM+L2 双切、
  GA106 3060 双切、AD107 只切 SM）
- **AD102 4090**：2MB × 36/48 = 72MB（96→72MB 已知 spec 事实锚定）
- **GA102 3090 ×4**：属性报 **6291456B** ×4 卡全部精确 = 48 × 128KB
  （无切，`l2probe-4x3090-linux.log`；SMs 82 亦同值——GA102 容量行从 spec
  升格为驱动实测 n=4；方法=ctypes cuDeviceGetAttribute 38，免 torch）

同代 slice 均匀性成立：**Ampere/Turing 128KB/片 vs Ada 2MB/片（代际跳变
16×）**；每一 die 的 LTS 读数 × slice 尺寸 = 驱动实测或 spec 已知容量，
**无一例外——寄存器侧与驱动侧双源收口**（TU106/GA106/GA102×4/AD107 四行
驱动实测，AD102 spec 事实锚定）。
**待采预测**：GB206 5060 Ti（若 4 LTC 槽活全 4/4 → 16×2MB=32MB=5060 Ti
spec，X99 补 LTS 首采即验）；AD103 4080（4 FBP × 8 LTC × 4 × 2MB = 64MB；
JeusChrit 的 AD103 捕获系 0.7.4 无 LTS 面，补跑即验）；4090 同探针应报
73728KB（AD102 侧唯一待补的驱动读数）。

### 6l. GA100 熔丝工具生态入库 + IFF_RECORD 反推消费级 die 熔丝行数（2026-11-20）

五仓入库（ga100-fuse-re 快进 74dfb16 / ga100-ff-tools / pico-ga100vfi /
rp2040-glitch-tool / cmp170hx-ffcalc；详 peer-landscape §2.7）。两条交叉发现：

**① IFF_RECORD（0x820050）行数解码**（ff-tools 语义 GA100 域：START[8:0] /
LAST[24:16] 含尾，222..511；**消费级捕获要求 10-bit 字段**
START[9:0]/LAST[25:16]——9-bit 读法给 GA106 (30,63)，被 FUSE_ADDR 证伪）：
回查我方已有捕获——GA106/GA102 的 FUSE_REG_50=0x023f021e →
START=542/LAST=**575**；AD107 的 0x033f02ff → START=767/LAST=**831**。
**消费级 die 的熔丝行数 > GA100 的 512 且逐 die 不同**（GA10x ≥576 行、
AD107 =832 行）。FUSE_ADDR 独立佐证：
GA106/GA102=0x23f、AD107=0x33f——与 LAST 字段精确同值（=最后行地址；
TU106 的 0x820050 是 badf/PL0 挡、FUSE_ADDR=0，Turing 读数不参与）。
GA100 行数 512 来自 kate-land 512 行 dump 与 fuse-re 的 row222..488 FF 域——
**行地址空间逐 die 配置**，未来任何行级操作/解码必须按 die 取行界。
（语义推断按 GA100 布局外推，LAST==FUSE_ADDR 三 die 一致是强旁证；
TU106 挡读防验证。）**已实现**（0.8.3：IFF_RECORD 解码行 +
MAGIC_D_BITS bit21/bit25 双位行，ssdiag+py 双 twin，单测
iff_decode_matches_real_captures 锁定两组实捕获值）。
**0.8.3 双 twin 实机首验**（ssdiag-083-stock-3060.log /
diag-unlock-083-unlocked-3090.log）：GA106（Win ssdiag）与 GA102（Linux
py）的 IFF_RECORD 均解出 rows=542..575 且 == FUSE_ADDR 标记器命中——两 die
共享 Ampere 行空间；MAGIC_D bit21=1/bit25=0 双 die 一致（并带 0.8.3 的
RTD3 policy 行：3060 = absent/driver default）。
**TU106 2070 补跑（ssdiag-083-stock-2070.log）**：扁平 0x820050/0x820520
双 badf（PL0 挡，如面内提示）——但 **-0x7FF000 移位库 MAGIC_D 可读：
PCIE_MAGIC_D(0x21520)=0x16480000 → bit25=1、bit21=0**。跨代对照：
bit25（ff-tools Gen4 限制位）Turing 出厂=1、有 Gen4 控制器的 die（GA10x/
Ada/A100）全 0——命名获跨代佐证；bit21 与 bit23/25 的分布逐代异。又一
旁证：TU106 的 XP3G_STATUS3=0x16480000 == MAGIC_D（XP3G_STATUS3 镜像
MAGIC_D 跨族成立，GA10x 已见）。TU106 移位 FUSE_ADDR=0x000000ff——
若 FUSE_ADDR==LAST 行则 TU106 行空间 256 行（无 IFF_RECORD 可交叉，
存疑标注；扁平 FUSE_ADDR=0 与移位 255 再添双面差异例）。SS0=0x00401100
（TU106 冷态不稳词又一样本，READOUT 恒 0x00400080）。

**② MAGIC_D 的两个不同位**：ff-tools/ffcalc 线：bit25（0x02000000）=
PCIe Gen4 限制位（GA100 chain2 blk47 bit3；A100 vBIOS 校验整字，
0x14680000 亦有实report）；JeusChrit 线（#237）：app08 0x73a4 在
DEBUG_FEAT_SW_OVR_EN 时写 0x00200000=**bit21**。两位不同、均涉 PCIe ——
ssdiag 的 OPT_MAGIC/PCIE_MAGIC_D 行（0x820520）读数时两个位都值得看
**【11-20 0.8.3 实测修正】GA102 0x10a80000 的 bit21=1（初稿算错为 0——
0x00200000 位在词内）。bit21=1 是消费级出厂态**（GA106/GA102/AD107 三 die
全 1；A100 报告值 0x14680000 亦含 bit21）——app08 0x73a4 写 0x00200000 的
语义改为「确保位」（出厂已 1）而非解锁置位；consumer bits{28,23,21,19} vs
A100 bits{28,26,22,21,19}，bit23↔(bit26+22) 差异、bit25 两侧全 0。

**生态状态**：fuse-re 的 NO-GO 判定被 Kate VFI 第三方烧写证据取代
（执行风险非证据风险）；GA100 熔丝写入域现有**三个独立工具实现**
（ga100-ff-tools / cmp170hx-ffcalc / 170hx-rir-tool）+ 两个 glitch 开源
形态（pico-ga100vfi I2C-only 四线 / rp2040-glitch-tool 通用基底）。
宪法 §1.6（永不烧写）立场不变；本仓只读消费级 die 不入此域。

### 6m. #237 五轮：4090 0.8.3 全量收口——DEF 窗破案 + SRC 表定谳 + Ada 行域（2026-11-20）

JeusChrit 的 4090 0.8.3 dump（`ad102-2704/ssdiag-083-4090-unlocked.txt`，
解锁态）把四轮的三条悬案一次收口：

1. **L2_DEF_SCAN 窗口身份破案**：`0x8211e8..0x8211fc` = **per-FBPA 内存/
   PHY trim 熔丝**（app08 AD103 反汇编 PC 0x3e00..0x3ffb：循环 i=0..5，以
   `~0x820c14` 的活 FBIO 位 i 门控，读 `0x8211e8+4i` 合并进
   `0x903d50+0x4000*i` = NV_PFB_FBPA_n+0x3d50）。4090 六词 = f1/20/00/10/
   e1/10——**此前 0x41 词数逐 die（0/2/4）之谜由此解**：trim 值本就逐卡。
   OPT_ROP_L2_DEFECTIVE_FBP 仍未定位（窗口排除该区；0x8211d4/d8=1、
   0x8211e0=0x800 的常量 trio 也不是 DEF——DEF 猎场退回 OBJFUSE +0x248
   指针）。L2_FBP 六 FBP 全 `cand=pack eff=pack`（AD102 3/4 切 die 的
   packing 恒等式现场确认，sw=0 同 4090）。4090 切口在熔丝层的结论不变。
2. **APP08 源表定谳**：AD102 与 AD103 **逐字节相同**（8×0x80, 8×0x44,
   8×0x840, 32×0x840, 8×0x44，同样 0x8214e8/0x821544 两个 badf 岛）——
   **app08 的 64 对是按子族常量表**（AD102/AD103 一张、AD107 一张
   {0x100,0x80,0x8}），**不带 4090 的 L2 切片**。SRC 表=B 的 Data 可读/
   Control 挡在 AD102 上也成立（AD107 唯一可读样本地位解除）。
3. **Ada 行域**：IFF_RECORD AD102=`0x033f02e5` → 741..831（832 行
   == FUSE_ADDR）；AD103（JeusChrit 转述）=`0x033f02e3` → 739..831。
   **Ada 三 die 共享 832 行、START 逐 die**（741/739/767）——START 即 FF
   记录池首行（GA100=222，ga100-fuse-re 域），行界+池首均逐 die 配置。
4. 小项收口：4090 gate Q1=0/Q5=1→BLOCK→CLOSED（第五族）；LTCNT=12；
   MAGIC_D=0x00a0000c bit21=1/bit25=0（预测命中，见 6l 跨代表）。
   TU106 移位 FUSE_ADDR=0xff 的 256 行假设仍挂（Turing 无 IFF 可验）。

**同轮新参与者 Willian-Zhang（专业 AD102）**：FEAT_OVR_PLM 写 nibble[7:4]
出厂=0（消费=0x8=L3-write only）——**连 heavy-secure L3 写位都关**：V67
载具第四写（FEAT=0xffffffff）被丢 → 载具照常 HALT 但门不开，结构性死锁
（其 payload HALT 形态+门保持闭合与此完全自洽）。GSP 镜像内无 0x823804
store = 预期（FWSEC 在 VBIOS BIT token 0x85，不在 GSP ELF；kate-land
Goldilocks——故障注入让 fuse-sense 窗口读空后 PLM 全开——证明 PLM 态来自
早期 boot 模板路径）。bit25=1 恰在无 Gen4 的 TU106、SS0 冷/热 boot 两 bit
漂移=我方 TU106 冷态不稳词第五回响。详见 #237 Willian-Zhang 11-20 帖。

**同轮兑现（0.8.4）**：双胞胎的 `L2_DEF_SCAN` 面已改名 **`FBPA_TRIM`**，
头部印破案结论（per-FBPA mem/PHY trim fuses、ex-L2_DEF_SCAN、DEF 猎场
=OBJFUSE +0x248），const 注释带消费链（app08 PC 0x3e00..0x3ffb →
NV_PFB_FBPA_n+0x3d50）。老历史日志里的 `L2_DEF_SCAN` 行按此对照。

### 6n. TPC 层组合公式五 die 验证：STATUS=OPT|(RECONF&~OVR)（2026-11-21）

CMP 90HX TUI 工具（0.8.3 note 里的候选公式）在五 die 归档日志上逐 GPC
验算。**先决发现是语义勘误**：tpc 面头原注"bit n = TPC n"（位=存在）与
同一屏的 verdict 计数（位=熔断）矛盾，SM 数核算判死——**STATUS 位置 1 =
TPC 被熔断（disabled）**：GA102 3090=82SM（GPC6=0x04 恰切 1 TPC）、
GA106 3060=28SM（8+10+10）、AD107 4060L=24SM（3 GPC×(6-2)×2）、AD102
4090=128SM（GPC0 全灭 + GPC1/2 各切 1 + GPC3-11 全供=64 TPC×2）四族全部
精确吻合；verdict 的 fused-off 计数（8/28/36/1）本就按此读法且五 die 全
对——**只有面头标签和 const 注释写反**，0.8.5 修正（verdict/判读指南不
动）。验证主体：

1. **AD102 4090：公式非平凡成立**。STATUS(GPC0..7) = OPT(0x820760+4g) |
   RECONF(0x820788+4g)，OVR(CTRL 0x820838+4g)=0 逐 GPC 全对：GPC0=
   0x3f|0、**GPC1/2=0|0x1——切位纯来自 RECONF 层（OPT=0），公式的非平凡
   形式被真卡现场行使**；GPC3-7=0|0。旁证链：OPT_GPC_DISABLE(0x820350)
   bit0=1 ↔ TPC_DIS GPC0=0x3f（整 GPC 灭）↔ 128 SM 精确。
2. **GA102 3090（公式源族，CMP 90HX 同 die）：平凡成立**。STATUS=OPT
   逐 GPC 全对（GPC6=0x04）；RECONF 两布局（G100/ADA）现役槽全 0——
   GA10x 上 RECONF/OVR 现役读 0，公式退化为 STATUS=OPT。
3. **GA106/AD107：公式不可判（缺层）**。3060 GPC0 STATUS=0x28 但 OPT=
   0x8（TPC5 的 0x20 位在所有已印 face 无源）；4060L OPT 数组全零而
   STATUS GPC0-2=0x30——**两族的禁用源寄存器不在现有 face 集**（GA100
   布局 0x820760 在 GA106/AD107 上不承担 OPT 角色）。待定向补扫
   0x8207xx-0x8208xx 找它们的真 OPT/RECONF 层。
4. **尾槽纪律（新）**：GPC 数组槽位超出 die 真实 GPC 域时读的是**别的
   寄存器类**——0x8207a0 槽（槽 6）五 die 恒 0x10301（非 GPC 数据）；
   AD102 TPC_DIS 槽 11=0x1 而 STATUS 槽 11=0（128 SM 核算证实槽 11 是
   尾槽杂音，若当真则 126≠128）。判读 GPC 数组先定 die 的 GPC 域再逐槽。
5. TU106 2070：四层全 badf，N/A（Turing fuse block 异址，FEAT 谱系）。

### 6o. #237 六轮：AD103 公式非平凡成立 + SM_OVR 现役岛 + app08 零 store 收口（2026-11-21）

JeusChrit 三连（VBIOS app01/07/08 全 55,522 条指令 byte-check + AD103 6-page
对账 + OBJFUSE +0x248 拆解）：

1. **公式矩阵更新：AD103（4080）非平凡成立**。GPC0 OPT(0x820760)=0x01→
   STATUS=0x01；**GPC1 RECONF(0x82078c)=0x01→STATUS=0x01（OPT=0）**；
   GPC2 全 0→0。GPC3 STATUS=0x30 而 OPT/RECONF=0 = 物理 4-TPC GPC 的高位
   读 off——bit=disabled 语义在非满配 GPC 的自然读法（0.8.5 勘误互证）。
   矩阵：AD102+AD103 非平凡、GA102 平凡、GA106/AD107 缺层、TU106 N/A。
2. **bank A ≠ GPC0 disable（我方旧标签证伪）**：4090 GPC0=0x3f vs 4080
   GPC0=0x01，而 bank A 两卡同读 `1,0,1,0`——0x8203a0 撞 0x01 纯巧合。
   0.8.6 起 opt-dis 面标签改 **`[Ada bank A: die-constant, NOT GPC0
   disable]`**。
3. **OVR 角色修正**：`RECONF & ~OVR` 的 OVR = **0x820a40+4g（GA100_SM_OVR）**
   per cmpunlocker PR#55/#58（GA100 写它撤 RECONF 切，+4 SM 软解锁先例），
   非 CTRL 0x820838（那是 RPR 写禁用对，OR 进 STATUS）。AD102/AD103
   6-page dump：**0x820a40..0x820abc 32 词现役解码岛（全 0）**夹在
   badf5040 带中（0x820a00..a3c 与 0x820ac0..b1c 全 badf）。0.8.6
   `GA100_SM_OVR_RGN` 面全区扫 0x820a00..0x820b1c（guard/island/tail 分
   区）。**either/or 悬案**：0x82078c/0x820790 是可被 OVR 撤销的真 RECONF
   熔丝，还是 Ada 把 OPT_TPC_DISABLE 拆在 0x820760+0x82078c 两处——只读
   数据到此为止，分辨需门控写实验（开 PLM 后写 0x820a44/0x820a48 撤切）。
   我方 0.8.5 验算用 OVR=CTRL=0，结论不变（两处 OVR 候选现读数全 0）。
4. **Willian-Zhang 案镜像侧收口**：app01/07/08 + 595/610 两代 GSP 镜像
   **零 store 到 0x00823804**（app08 写的是邻位 0x82380c/10/2c/3c）；且
   FBPA_PLM 0x9a0148 冷态即 0xffffff0f（写 nibble=0）、v67 第四写被丢而
   SEC2 照常 HALT（marker 0x67b00001）——与 FEAT 0xffffff0f 形态 1:1 同
   构。PLM 门由熔丝态/早期 GFW/BROM 在 app08/GSP 之前设（kate-land
   fuse-sense 窗图景一致）。专业模板 nibble=0 死锁从"载具侧推断"升级为
   "镜像+真卡双向证据"。
5. **OBJFUSE +0x248 拆解（0x557bd4）**：fbp 分派——一路 0x821224；fbp<2
   走 0x8220c0/c4；fbp≥2 走 0x822100+4f。AD103 全读 0。0.8.6 新
   `OBJFUSE_248` 面扫全七词，等 4090/3060 切 L2 卡分类（非零即 DEF 数组
   候补——四轮在 DEF 窗没找到的那块）。
6. **新参与者 rison1337**（桌面 4060, 10de:2882, 24MB L2）：IFF_RECORD
   `0x033f02ff` = AD107 家族表 767..831/832 行预测命中（我方 4060L 同
   die）。请求我方 4060L 行级 dump（0x2ff..0x33f 65 词）——**档案里
   4060L 三份日志全部 0.8.3 以前**（无 IFF 面），且行级读取需 fuse
   controller CMD_READ 序列（ff-tools read_rows 协议：IDLE+CRC_STATUS
   0x55+FUSEDEBUG 0 前置、FUSEADDR 保存/恢复、双 pass 比对）=**新写类**
   （宪法 §1.7 门控），ssdiag 未实现；已如实回复并索其两 pass 数据。

**6o 追记（同日用户批准写类，0.8.7 340c8e3d）**：`--fuserows[=A-B]` 行级
熔丝采集落地双胞胎——ff-tools read_rows 协议逐守卫移植（每行前 IDLE/
CRC_STATUS 0x55/FUSEDEBUG 0 三验、FUSEADDR 锁存验证后才发 CMD_READ、
FUSEDATA 拒 badf 留全 1=合法 OTP 词、双 pass 比对、原址恢复+验证永不静默），
守卫失败=零写诊断中止，Turing（FUSE_ADDR=0xff 越域）自拒。写面仅两种：
行号进 FUSEADDR、CMD_READ(0x1) 进 FUSECTRL——无编程命令路径。
cargo 21/21（mock 控制器 5 测：happy/range/precondition 零写/latch 失败
0×CMD_READ/解析器）。等 4060L 实采（命令：`ssdiag --fuserows=0x2ff-0x33f`，
先全量 `--fuserows` 亦可）回 rison1337 行对比。

**6o 追记二（2026-11-22，首采日）**：0.8.7 首跑暴露守卫的 GA100 专属假设
——GA106 实测 CRC_STATUS=`0x4555` 被全字相等拒（**全部消费 die 归档值同
为 0x4555**：GA102/AD103/AD107/AD102；GA100 才读裸 0x55，ff-tools 从未
出过 A100）；FUSEDEBUG 同理（**GA10x=0，Ada 族=0x400000 常量**，2860
locked==unlocked 同值）。守卫改：CRC 低字节==0x55、FUSEDEBUG∈{0,
0x400000}、其余不变（用户裁定不 bump、原地以 0.8.7 重发，终版
991c4690）。**负控按设计工作**：TU106 2070 跑 `--fuserows` 在 CRC_STATUS
badf 处中止、零写（`FUSEROWS ABORT: CRC_STATUS 0xbadf5040 != 0x55`）。
**GA106 3060 首采成功**（`docs/evidence/ga106-2504/fuserows-087-3060.log`
——项目第一份消费级物理行捕获；粘贴缺 banner，守卫行为指纹锁定修正版）：
- **行域表被数据边界直接确认**：IFF_RECORD `0x023f021e` → START=542/
  LAST=575（576 行）；行数据零区 `0x137..0x21d` 恰在 **0x21e=542** 截止、
  池区 542..575 31/34 非零（3 零行内插 0x21f/0x223/0x227）；FUSE_ADDR
  保存/恢复=575==LAST；**池首行 bit5=1（IFF 型记录签名，与 kate-land
  ff_boundary 判据一致）**。§6m 的 "GA10x 542..575" 从寄存器推断升级为
  数据证实。
- **配对结构（新发现）**：行 0x00..0x2d = **23/23 完全相同的奇偶对**
  （冗余方案？），0x2e 起配对终止——与 GA100 512 行无此形态不同，待
  4060L/4090 对照后判读是 GA106 专属还是 Ampere 通用。
- **区域图（初判，解码开放）**：0x34..0x4e 随机型（ECC/签名/密钥类）；
  0x4f..0x52 = `ffffffff` 空白 OTP；0x65..0xba/0xe3..0xec 结构化选项型
  （`0x00010001`/`0x00030003`/`0x00077fff`/`0x000fffff`）；0xed..0x136
  疑似 trim/VF 序列（与 CLK_TRIMS 10-bit 字段形态吻合）；0x137..0x21d
  全零。
- 协议全绿：双 pass 576 行全对、地址恢复验证通过。

**6o 追记三（2026-11-22 下午，AD107 首采+池区 PLM 破题+Turing 读法）**：
4060L 全量 832 行两 pass 全对（`docs/evidence/ad107-28e0/fuserows-087-4060l.log`，
IFF `0x033f02ff` START=767 与 rison1337 桌面 4060 同值）：
- **池区记录就是 PLM 模板的物理载体（重大）**：池行 0x300=**`0xffffff8f`**
  （FEAT_OVR_PLM 出厂默认！）、0x304=`0xffffffbf`、0x331=`0xffffffdf`——
  三个完整 PLM 掩码字烧在 FF 记录池里。FWSEC/devinit 的 PLM 编程模板第
  一次被看见实物；**Willian-Zhang 专业卡 nibble=0 案的终极答案方向**：专业
  SKU 的差异就烧在这个池的对应记录里（其池区 65 行 = 直接比对目标）。
- **跨族通用行**：行 0x1e/0x1f（`0x0be3071f`）与 0x20/0x21（`0xffe04f97`）
  在 GA106 与 AD107 **同行号同值**——通用 OTP 字段；池尾记录序列
  （0x33d/e/f ↔ GA106 0x234/5/6 的 `0x008c2c3c`/`0xff7fdffb`/`0x00802004`）
  逐词同值而行号不同——共享记录内容、池起点逐 die。
- **配对长度逐 die**：AD107 0x00..0x69（53 对）vs GA106 0x00..0x2d
  （23 对）——奇偶全同配对是通用形态，长度按 die 配置。
- 区域图：签名/ECC 型 0x6a..0xbb 与 0x8e..0xa7/0xac/0xb7..0xbb；选项型
  0xbe..0x105（0x00010001/0x007f0001/0x07ff3fff/0x7fff7fff——与 GA106
  同类）；trim/VF 型 0x144..0x1c2（比 GA106 的 0xed..0x136 长一倍）；
  长零区 0x1c3..0x2fe；池 0x2ff..0x33f 56/65 非零、首行 bit5=1。
- **Turing 读法落地（0.8.8，9fb4969d）**：envytools pfuse 证实 PFUSE 阵列
  0x021000（G80+ 恒定），2070 实测 0x21000 块 CTRL idle 语义同构
  （0xc0040000）、FUSEDEBUG=0、**块 PLM 0x210f8=OPEN**、CRC_STATUS badf
  （GA100 布局 0x820000 上 CRC/IFF 双 badf——2070 负控走此路）。
  `--fusebase`（族自动 turing→0x21000）+ 降级守卫（CRC 不可读→明示关闭；
  IFF 不可读→显式区间强制、512 帽）；cargo 25/25（新增 Turing 降级两测）、
  unittest 12/12。同写类（行号+CMD_READ）。

**6o 追记四（2026-11-22 下午，TU106 首采——三族行域全闭合）**：2070
`--fuserows=0x0-0xff`（0.8.8，turing 自动基址 0x21000）成功：
`docs/evidence/tu106-1f07/fuserows-088-2070.log`。**256 行域从 §6m 假设
升格为数据事实**（双 pass 全对、FUSE_ADDR 保存/恢复=255==LAST）。
**关键修正：Turing 移位基址的 IFF 可读**——0x21050 读纯词
`0x00ff00b1` → START=177/LAST=255（被挡的只是 GA100 布局 0x820050）；
实际降级只有 CRC 一项（明示后继续，锁存+双 pass+恢复全绿）。
池区（177..255，79/79 非零，首行 bit5=1）与 GA10x/Ada 同构：
- **PLM 模板 record 三代同值**：TU106 行 0xe2/0xe4 = **`0xffffff8f`**
  （两份，带头 0x0118fefd/0x0118fffd）↔ AD107 0x300 同值——FEAT PLM
  出厂默认烧在三代池区的同一 record 家族里；0x0122/0x0118 头部族
  38 行=与 GA10x/Ada 相同的 record 格式。
- **共享 record 内容逐词命中**：TU 0xfd/fe/ff = GA106 池 0x237/8/9
  （`0x000020fc`/`0xdffffff3`/`0x2000000c`）；record 终结符
  `0x00000008` ×6 ↔ GA106 0x18/9 ↔ AD107 0x302/0x32d；TU 0x32=
  `0x00010301` ↔ AD107 0x6c——**0x10301 的来源（§6n 尾槽神秘值）首次
  现身于真实 fuse 行**。
- 配对 0x00..0x27（20 对）；签名/ECC 区 0x2a..0x57（含全 1 OTP
  0x48..0x4a）；trim/VF 型 0x60..0x7f；零区 0x80..0xb0 恰在池首截断。
- **行域总表收口（数据级）**：TU106 177..255/256、GA10x 542..575/576、
  Ada 767..831/832——START 与 LAST 全部被行数据边界独立证实（零区
  截断+池首 bit5），寄存器解码与物理数据零冲突。
- **fuserow 三份全留档 evidence**（3060/4060L/2070，溯源头+守卫指纹）。

### 6p. SS0/SS1 语义标定（2026-11-23，TU106 2070 活体 poke 台架，owner 实测）

载具：ssdiag 0.8.9 `--target-offset/--value`，GSP 模式门开，SS1 全程 0x0
（SS1 don't-care 再证）。stressor=mixed GEMM 4096（p=FP16 与 p=FP32 两模式；
**FP16-in/FP16-acc 无工具覆盖**，未测——fp16-acc 是否与 fp32-acc 共享
selector 属工具缺口，不在本节闭合范围）。

**速率码表（四档全实测）**：0=全速（FP32 8.60 / FP16 60.08）、1=½
（4.33/32.75）、2=¼（2.20/16.89）、3=⅛（1.10/8.54）——FP32 与 FP16 两
路径独立比值互证；OQ#10 的"码 4≈0.556"（GA106 单点）仍待更多样本。

**经验 nibble 图（敲除法+组负控）**：
- **nibble3 = FP16 输入张量 selector**（敲除 `0x88889888` → p=FP16 半速；
  0x99999999 双路径同掉互证）——**20 系出厂钳制的承载 nibble**（解锁
  45→60+ 的那一位）。
- **nibble4 = plain FP32 SIMT selector**（敲除 `0x88898888` → p=FP32 半速
  ）——**推翻"FP32 不受 SS 管"的旧假设**：SS 可控、出厂设为全速，故无人
  见过。
- **nibbles 0,1,2,5,6,7 = 组负控无效果**（`0x99988999`：六 nibble 全压半
  + nibble3/4 保持 8 → FP16 与 FP32 双双满速）——三条被测路径不经过它们
  （IMLA/未覆盖域），单 nibble 敲除被组负控覆盖、无需逐跑。
- **nibble2 = 1-bit 速率字段（硬件位宽掩码）**：poke `0xaaaaaaaa` 读回
  `0xaaaaa8aa`、`0xbbbbbbbb` 读回 `0xbbbbb9bb`——bit1 被无条件清零（只
  接受全速/半速两档），且观察值严格等于"前一成功值的 bit1 清零版"。
  **poke 读回 MISMATCH 从此有两义：PLM 丢弃 / 字段宽度掩码**——读回值
  本身是判据，不能一律当 PLM。

**候选序假设证伪**：`[IMLA0, FMLA16, FMLA32, FFMA, IMLA1..4]` 预测
nibble3=FFMA=FP32，实测 nibble3=FP16 张量、nibble4=FP32——名字-位置
映射与该序不符，TU106 经验图以本节为准；跨 die 映射待 #286 TU117 扫描
对照（fmla16/ffma 错位疑点从"待核"转为"有实测工具可闭合"）。

**交付候选**：`0x99988999`（nibble3/4 全速、其余全压半）= 双被测路径
满速的最小使能集——20 系"最小 SS"配置的第一份实测模板。

记录层级：owner 聊天数据行转写（一句话确认+数据在案），完整 stressor
log 待补 docs/evidence/tu106-1f07/。

### 7. 判读指南（TU106/GA106 实验用）

- `badf5040 [PRIV_VIOLATION]` → 词在**已证实解码的块内**时=存在、PLM 挡读
  （**§9 勘误**：TU106 实测 0x8238xx 已知缺席块全域也回 badf5040——特权
  过滤器先于解码，跨块缺席同码；只有块内明文/badf 交错模式才能当存在性
  证据）。
- 正常数据 → 直接按 GA100 语义判读（如 STATUS_OPT_GPC 位掩码=GPC floorsweep
  有效值；TU106 应与已知 GPC 数自洽）。
- `0xFFFFFFFF` / `badf1100 [UNDECODED]` / 全同良性值 → 该偏移在本 die 不
  解码或挪位（AD10x PLM 挪位先例）——**null 结果 ≠ 块缺席**，如实记录。
- `badf20xx [FLOORSWEPT]` → 物理不存在；对照 `_DEFECTIVE` 语义时记得 GA100
  的双掩码教训（分段 vs 良率未切分）。
- FFDO(0x8203F0)：TU106 系统内 PL0 实测 badf5040（§9，块内=存在但不可读，
  值未知；"读 0"是 AD107/GB20x 的实测绘景——总开关未烧是解锁域前提，但
  TU106 上这是从"事务能落地"反推的，不是读出来的）。
- 预期管理：TU106 为 Turing，GSP/SEC2 布局与 GA100 不同属常态；本轮的
  产出是"词典命中率图"，逐词存在/挪位/缺席三态，喂给开放问题 #SBFE。

### 8. 开放问题（新开三条）

1. 消费 die 的 SBFE/EN_SW_OVERRIDE/SENSE_CTRL 面：§6 表在 TU106/GA106 上
   的命中率 + 有多少词可读。
2. "SBFE=1 下存在纯软件 secured burn 路径"（作者原话，语义未明的
   "secured"）——若破，持久软件解锁翻盘，挂外部突变点监控。
3. badf20xx 双掩码切分（同 SKU 多卡 A/B）——影响 22G 类几何研究的边界预期。

### 9. TU106 首轮实测（2026-11-11，ssdiag v0.7.4；Z170-A 台、解锁态、驱动 621.01/GSP 模式）

证据：`docs/evidence/tu106-1f07/ssdiag-v074-ga100vfi-dict.log`（254 行完整
log；同轮 FEAT 块 OPEN+SS 活=解锁态，canary intact）。

**命中图谱：125 读 = 13 明文 + 112 badf5040 + 0 badf1100/0xffffffff——词典
100% 落在解码空间，零"缺席"码。** 0x820000–0x821108 全段明文/badf 逐词交错
（0x820040/60 可读、0x820070-84 badf、0x8200f4/f8/fc 可读、0x820148/158
可读、0x820224 可读……）——逐词解码粒度，0x820xxx 面在 TU106 实存
（§11：控制/PLM 词真、选项词空槽——真值面在 −0x7FF000）。

明文 13 词（存在性铁证 + 值判读）：

| 词 | 值 | 判读 |
|---|---|---|
| FUSECTRL | 0x40040000 | Turing 控制器 FSM 实值（GA100 IDLE=0xe0040000，同族异代编码，记录在案） |
| FUSEADDR | 0x00000000 | 空闲 |
| EN_SW_OVERRIDE | 0x00000000 | **GA100 goldilocks 支点寄存器在 TU106 明文可读**，读 0=影子关 |
| FUSEDEBUG | 0x00000000 | 正常视图（bit1 未切 RIR 宏） |
| FUSEWDATA_PLM | 0xffffff8f | 关（stock）——与 GA100 量产行为同向（WR_SECURE 词烧 1 的投影） |
| FUSECTRL_PLM | 0xffffffff | **OPEN**（caveat：解锁态单样本，冷/锁定态基线待采） |
| FUSEOPT_PLM | 0xffffffff | 同上 |
| RING_GLOBAL_CTL | 0x00000000 | PRI 环未持复位（GA100 controller_valid 同判 0） |
| RING_RESET_PLM | 0xffffff8f | 关（stock） |
| DEBUG_FEAT_SW_OVR_EN | 0x00000000 | §11 修订：真值在 0x21148=1（GA100 量产语义）；本址读数降级为布局空槽 |
| IST_DEBUG_FA | 0x00000000 | 同上族（真值面 −0x7FF000） |
| PRIVKEY_ACC_DIS | 0x00000000 | §11 修订：真值 0x21324=4；本址空槽 |
| SM_SPEED_SELECT_DP | 0x00000000 | DP 速率选择熔丝词明文 0；FFMA/FMLA16/32/IMLA0-4 全 badf——逐词 PLM 粒度的又一证 |

badf5040 组（112）：CRC_STATUS、EFP/DFP/DSOV 三状态、SBFE(0x821108)、
SECURE_* 调试禁用族、HDCP、WDATA_WR_SECURE、DEVID_SW_OVR_DIS、8/9
speed-sel、全部 STATUS_OPT 标量+三数组。

**§7 勘误实据**：同 log 里 TU106 已知缺席的 0x8238xx 全域（FEAT_AMPADA
簇+AMPADA_SWEEP 9 词+PLM survey 3 词）无一例外回 badf5040——跨代块不可能
存在于 Turing die，故 badf5040="PL0 不可读"（过滤器先于解码），跨块缺席
同码；存在性推断仅块内有效。

**与 open-questions #13 Turing 臂的交叉（待判别）**：#13 记 TU104(1e89)
实测选项状态词落 0x021xxx（−0x7FF000：GPC status 0x21c1c、TPC 0x21c38+4g、
FBIO/FBP/ROP 0x21c14/21d38/21d70"全数命中"），推导控制器词在 0x020xxx
（−0x800000）。TU106 今在 0x820xxx 读到实值——三假说：①bit23 别名（两址
同块，PRI 解码忽略 bit23）②TU104≠TU106 布局（同族共享 IP 下可能性低）
③两库并存。**镜像探测判别**（§10，随 v0.7.4 一并交付）。

### 10. 镜像探测（0x820xxx vs −0x800000 vs −0x7FF000；v0.7.4 内置）

16 代表词（控制器核心/明文三别名/DP/GPC 掩码对/状态词/SBFE）× 三址并读。
判读：镜像列与原址**同值** → bit23 别名坐实（TU104 与 TU106 数据合流，
两址皆有效）；镜像列 badf 而原址明文 → 0x820xxx 独占（TU104 结论需修）；
镜像列出现**不同实值** → 两库并存（最有意思的形态）。GA10x/Ada 上镜像列
应 badf（对照组）。本轮同时执行 open-questions #13 Turing 臂的 ①
（0x020350/0x0205c4/0x020040 三点只读验证）。

### 11. 镜像判定（2026-11-11 TU106 实测）

证据：`docs/evidence/tu106-1f07/ssdiag-v074-ga100vfi-mirror.log`（轮内
interim 构建采集，本轮全部功能最终钉在 v0.7.4 一个版本交付）。三假说的归宿：

**①−0x7FF000（0x021xxx）= TU106 真选项库（#187/TU104 结论在本 die 复现）**。
控制面与选项面全部实值且与 GA100 语义相容：`EN_SW_OVERRIDE=0`、PLM 三件套
`8f/ff/ff`（与 0x820xxx 面逐位同）、`FUSECTRL=0xc0040000`（与 0x820xxx 的
0x40040000 低 24 位同、顶字节异——同族 FSM 的双窗差异）、
`DEBUG_FEAT_SW_OVR_EN=1`（**GA100 量产语义**：row0/1 安全词吹 1）、
`PRIVKEY_ACC_DIS=4`、`SM_SPEED_SELECT_DP=0`、`OPT_GPC_DISABLE=0`、
`OPT_GPC_DEFECTIVE=0`（全 die 2070 自洽）、`WDATA_WR_SECURE=1`
（**与 FUSEWDATA_PLM=0xffffff8f 语义锁死成对**——烧 1 → WDATA 关，跨两个
面孔径互证）、`STAT_GPC=0x38`、`STAT_TPC_GPC0=0`。SBFE 的 sub-0x1108 落在
0x22108=badf1100——0x021xxx 页不含该槽（≠词缺席，见 §11 待决）。

**②−0x800000（0x020xxx）= 非 GA10x 镜像**。多为其它解码区数据
（0x71058113、0x22582245 等），但非纯垃圾：`0x205c4=badf5108`
（**安全 PLM 主机读**，#3 词典码）= 该址实词被 secure 级挡住——
cold-values §TU104 列的三个"应重试"候选（0x020040/0x020084/0x0205c4）
今日得其二：0x20040=0x20000000（值、语义未知）、0x205c4=badf5108。
0x020xxx 区需要自己的地图，不是本轮能收的。

**③0x820xxx = 解码面但非选项真值面**。控制/PLM 词与 0x021xxx 库一致
（同值），**选项词不一致**：DEBUG_FEAT 0 vs 1、PRIVKEY 0 vs 4、OPT_GPC/
WDATA_WR badf vs 0/1。v0.7.4 的"13 明文"里，控制器核与 PLM 词的语义归属
维持，三个明文 0 的选项词（§9 表）**归属降级为布局空槽/零锁存**——真值
在 −0x7FF000。故 §3 的"0x8203f0 同位"实为文档性同址（TU106 从未在该址
读出过值），Turing 的真 FFDO 候选=0x213f0（v0.7.4 起入表）。

**遗留三问**（v0.7.4 已工具化；2026-11-11 同日事故与加固见 §12，三问全文
在本节末尾重列）：

### 12. 工具事故与加固（2026-11-11，同日）

v0.7.4 首跑 turing 移位段在 FUSEOPT_PLM 后**进程静默退出**（用户实测：exe
死掉，机器无恙，数秒后返回；重跑修复版完整走通）。根因 = 我的算术 bug：
GA100_FUSECTL_ROWS 里的两个 PRI 环词（RING_GLOBAL_CTL 0x120060 /
RING_RESET_PLM 0x1200A0）**不是 0x82xxxx bank 行**，移位减法
`0x120060 − 0x7FF000` 下溢 u32，release 构建静默回绕，读取落在 16 MiB 用户
映射之外 ~4 GiB → 未映射用户 VA → access violation → 进程终止。（初判
"master abort 冻结总线/硬关机恢复"是错的——实际是进程级 AV，机器存活；
pmxdrv 把物理页映射成用户 VA，越界读撞的是 VA 边界不是总线。）全程只读、
零写操作。教训三层，全部当日修入 v0.7.4（同名重建）：

1. **根因**：移位只对 bank 内行有定义——移位段跳过 `<0x800000` 的行（两
   RING 词已在平铺段读过）。
2. **回归网**：blackwell 测试能拦上一轮 0x800_0000 常数错（镜像段无家族
   门），但 turing 移位段有 `fam=="turing"` 门且无 turing 用例——新增
   `turing_dump_renders_without_panicking`（debug 构建对溢出 panic，正是
   拦截网）。**规矩：每个 fam 门控段必须有对应家族的 render 测试。**
3. **护栏**：主 BAR0 rd/wr 闭包加界检——偏移 ≥16 MiB（0x01000000）读返回
   全 1、写直接忽略。今后任何上游算术 bug 的最坏后果从"进程死亡"降级
   为"一个数据点"（Linux 侧 diag-unlock.py 同步加护栏）。

冻结轮的部分产出仍有效（[shifted-partial 证据](evidence/tu106-1f07/ssdiag-v074-ga100vfi-shifted-partial.log)）：
移位面 FUSECTRL=0xc0040000 / PLM 三件套 8f/ff/ff 复确认；**FUSEADDR=0xff
（平铺面读 0）**——移位面首个独有的非零内容词，语义开放（fuse 行地址寄存
器持 0xff？），挂入 §11 遗留观察。修复版重跑完整走通（[full 证据](evidence/tu106-1f07/ssdiag-v074-ga100vfi-full.log)），
完整移位面分析见 §13。

**遗留三问**（接上，完整重列）：a) `STAT_GPC=0x38` 与全 die 2070 矛盾
（TU104 同址=0x8 即"GPC3 关"；0x38=bit3/4/5）——需 GR 拓扑 0x409604 锚
交叉（TU104 KO 5 活 GPC 读 0x06030005；若 TU106 读 6 活 GPC 而 STAT_GPC
仍 0x38，则 TU106 的 0x21c1c 归属或编码另议）；b) 0x820xxx 面的本体
（第二孔径？过滤器自身寄存器？）——只读手段到此为止，记录为开放细化；
c) GA10x/Ada 上 −0x7FF000 列的行为=对照组（预期 badf，若同值则别样故事）。

### 13. 完整移位面（2026-11-11 修复版重跑，= §11 三问的答案）

证据：`docs/evidence/tu106-1f07/ssdiag-v074-ga100vfi-full.log`（284 行完整
走通；解锁态样本，但熔丝 bank 是 boot-static，读数=出厂值——OQ#10 想要的
"FACTORY 窗口"从此可以系统内侧读，不依赖 payload 的 POST-BOOT 点）。

**a) STAT_GPC=0x38 谜底：GPC 3/4/5 整体 floorsweep——五源自洽，不是矛盾。**
①STAT_GPC=0x38（bit3/4/5）②TPC_GPC[3,4,5]=0x3f（6 位宽全置=该 GPC 全部
6 TPC 关；GPC 0/1/2=0x00 全开——TU106 6 TPC/GPC 字段满宽，**无 TU104 的
恒置高位**，KO 的 bit4/5 恒置=字段上方空位读 1 的同一模式，两 die 统一）
③PES_GPC[3,4,5]=7 ④GR_TOPO=0x08040003 byte0=3 活 GPC（KO 锚 {6,3,0,5}=
5 活 GPC 的同位解读）⑤36 SM = 3 GPC × 6 TPC × 2 SM ✓ 2070。同轮修正：
OPT_GPC_DISABLE(0x21350)=0 而 3 个 GPC 确实关着——**GA10x 的"0x820350=
GPC disable"映射在 Turing 不承载 GPC floorsweep**（整 GPC 关由 TPC 掩码
0x3f 表达）；GR_TOPO byte3（TU104=6 vs TU106=8）编码仍未解，唯一悬挂位。

**b) STAT_FBP=0xf0 = 4 位字段（FBP 0-3 全开，256-bit 满配）+ 字段上方恒置
高半字节**——与 TU104 TPC 恒置位同模式；ROP_L2_FBP[4..7]=3 为同一恒置
模式的数组投影。**2070 显存侧零切割**（呼应 §9 FFDO 行的教训：读数先过
字段宽度解释再谈语义）。

**c) FFDO=0（0x213f0）——TU106 覆盖域总开关第一次是"读出来的"**，不是
"事务能落地"的反推。与 AD107（0x8203f0=0）、GB206（0x8203f0=0）三族同值：
消费线覆盖域全开。PRIV_ROWS 的 0x8203f0 平铺读 badf5040 保持文档性同址。

**d) SBFE 在 Turing 缺槽（0x21108=badf1100）**：三个最高偏移别名
（XV2CLK 0x21064、RESENSE 0x21058、SBFE 0x21108）全部 badf1100，最后解码
的别名=SECURE_XUSB_DEBUG_DIS（0x20b98）——Turing bank 解码边界落在
0x20b98 与 0x21064 之间，GA100 的 SBFE 槽位在 TU106 无载体。语义门（L2）
在消费 die 是否另有地址=开放；但 GA100 地址上确定没有。

**e) 熔丝级速度选择 = OQ#10 的出厂钳制签名**：**FMLA32=1、IMLA4=1，
DP/FFMA/FMLA16/IMLA0-3=0**。对照 AD107M stock READOUT 字段 2/5/7=2
（fmla32/imla2/imla4 钳 selector 2）——同一轴、逐 SKU 深度阶梯：桌面
2070 两类指令钳 selector 1，移动 AD107 三类钳 selector 2。selector 的
Turing 速率法则未证（运行期解码口径 1=half 不能直接平移到熔丝层——
若 1=half 且 stock 生效，2070 市场 FP32=钳后值，解锁=2×；但 50HX 的
31.7× 说明谱系里存在深得多的钳，需 50HX 词典样本来标定）。关闭路径：
①stock 态 READOUT 采样（重锁后系统内读）②FP32 microbench 前/后 A/B
（OQ#10 ③ 原案）。

**f) 特性切割清单（消费分割的熔丝证据）**：NVJPG=1（关，GeForce 无
NVJPG）、NVENC=2（bit1 关→1 个 NVENC ✓ 2070）、NVLINK=1（关 ✓）；
DISPLAY/DISP_HEAD/PCIE_LANE/SEC/FB_CONFIG 全 0（开）。安全别名姿态=
GA100 量产同向（PRIV_SEC_EN=1、PRIVKEY_ACC_DIS=4、DEBUG_DIS 族=1、
WDATA_WR_SECURE=1↔FUSEWDATA_PLM=8f 跨孔径锁死复确认）：**消费 vs
数据中心的分野不在安全熔丝，而在 FFDO=0 + 钳制走运行期层 + 速度选择值**
——§2 四层阶梯的硅证据版。

**g) 镜像三列复确认**（第三跑，逐位稳定）；FUSEADDR=0xff（真 bank）维持
开放。GA10x 对照（GA102 词典轮）随 diag-unlock.py 0.7.4 面执行。

## maker 免 U 盘一键安装 + 资产瘦身（2026-11-12，make-usbroot.ps1/.sh + assets）

**动机**：#73 裁定拒绝的是"替用户动分区表的 installer"；把布局**追加复制进用户已有的
FAT32 分区**不触碰该裁定——分区不被创建/调整/格式化，已有文件不被覆盖，一次引导菜单
选择即可用，U 盘不再每轮必插。

### 1. 安装探测（两个 maker 同构）

生成完成后枚举**现有** FAT32 卷：Windows 侧 `Get-Volume`(FAT32+DriveLetter) →
`Get-Partition`(IsBoot/IsSystem/GptType=ESP 三重排除) → `Get-Disk`(BusType；
USB=可移动、其余=内置；本机 NV-UNLOCK H: 是 SATA 附着=按内置分类——BusType 是
Windows 唯一干净的内部/外部信号，SATA 硬盘盒会算内置，属可接受偏差)。Linux 侧
`lsblk -rno KNAME,RM,TYPE,FSTYPE,MOUNTPOINT,PARTTYPENAME,LABEL`：PARTTYPENAME
"EFI System" 直接排除（宪法 #3 ESP 禁写），`/boot*/`、`/efi*`、`--out` 所在挂载点
排除；只收**已挂载且可写**的卷（udisks 桌面自动挂载覆盖主流），未挂载的打印提示不收。
空间门槛 = 布局实测字节数 + 16MB 余量。

两段式菜单：内置候选先问"持久化安装"，未装再问 U 盘候选；皆无/皆跳 → 双语指引
（内置划非 ESP 数据 FAT32 分区 / 准备够大 FAT32 的 U 盘）。自动化出口：
`-NoInstallPrompt`/`--no-install-prompt`、`-InstallTo D:\`/`--install-to <挂载点>`
（与探测同一套资格校验，不合格即 throw/die）。

### 2. 数据安全契约（读回纪律的文件域投影）

`nvuu-stick.json`（maker 每次生成写入）= 目标身份标记：无标记目标出现同名异内容文件
→ **整个目标拒绝**并逐个列出，零写入；有标记 → 视为本项目旧布局允许原地升级。
逐字节同内容 → 跳过不重写。写完全量 SHA-256 读回比对，失败即报"勿从该副本引导"。
引导路径=固件一次性菜单（`\EFI\BOOT\BOOTX64.EFI`），零 NVRAM 写入——与 #73 宪法完全
相容；对内安装明确警示"不是所有固件枚举内置 FAT 卷"。

### 3. 瘦身三件

① assets `*_raw.c`（438K 级取证转储）改 `ASSETS_DEBUG_C=1` 门控发射；② `gsp-sections`
按族过滤——`.fwimage` 是族中性的，旧默认导出 5 族=每族一份 84M/29M 重复镜像，maker
现在只传本构建的族（ga10x/ad10x/tu10x/tu11x）；③ 提取中间 ELF（gsp_ga10x.bin 84M /
gsp_tu10x.bin 29M）在 gsp-sections 消费完即从输出根删除（loader 只读卷根
`fwimage_*` 等，`tx.rs` 卷根解析从不碰这两个 ELF）。实测 tu10x-only 输出 11 文件
~16.5 MB（badge-mode GSP）。

### 4. sh↔ps1 同步（20 系不出 tu11x；tu11x 仅 16）

sh 补齐 tu11x 分支、`--family 16|rtx16` 别名、`family_of_dev` 按 ps1 范围拆分
（0x1E02-0x1F80=tu10x；0x1F81-0x1FFF+0x2182-0x21D1=tu11x——此前 Linux localhost 会把
16 系误路由 tu10x）、scrubber 排除 tu11x、TU/GA 签名族表。badge-mode 增加 Git Bash
（/c/...）与 WSL（/mnt/c/...）的 DriverStore glob。

### 5. sh 三处潜伏 bug（顺手修，均有复现）

① `resolve_utils` 的 fwdir 捕获用 `for d in …; do [ -f ] && [ -f ] && echo; done |
sort | tail`：最后一条 glob 不匹配时**循环退出码=1**，在 pipefail+set -e 下穿过命令
替换杀死赋值——脚本在 SRC1 缓存行后**静默死亡**（2026-11-01 引入 badge mode 起，
Linux 自动档必死）。修复=改 `if` 形式。经验：bash 捕获内的 for 循环体，`&&` 链失败
会成为循环退出码——捕获必须 if 化或 `|| true`。② MSYS df 无 `--output` 同一死法，
捕获全部补 `|| true`。③ `[ "$(…)" ]` 类比较照旧。

### 6. 验证与证据

assets 重建绿+门控实测；双脚本语法过；tu10x/16 双端到端干跑绿；`-InstallTo D:\`
拒绝路径、管道 stdin 越界应答→指引路径实测；Copy-UnlockRoot / install_copy harness
各 4 测（fresh/identical/拒绝不落笔/标记升级）全绿。证据
`docs/evidence/maker-install-offer/`，回归 harness `tools/maker-tests/`。
**未做**：release/assets-x86_64-windows.exe 仍旧版（发版时按三定律重建换件）。

## 平台窗口参考项目 intake（2026-12-10，ReBAR Stage A）

ReBAR 平台层补齐时通读（本地 `reference/`）：ReBarUEFI/NvStrapsReBar 已在库；
本轮新增 GpuMMIOFix、X58Above4G、x79-above4g、barfix。对照结论（决定"借用什么、
不借用什么"）：

| 项目 | 时机 | 写什么 | 搜索/放置 | 校验/回滚 | OS 假设 | 本项目 |
|---|---|---|---|---|---|---|
| ReBarUEFI | DXE 枚举期 hook `PreprocessController`（Phase ≤ BeforeResourceCollection，即 PciParseBar 前） | 仅 PCIe ReBAR control[12:8] | 无（固件 PciBus 分配） | 无读回；CMOS 年检自杀开关 | 需 4G 解码 + DSDT Large Memory | **时序不可借**（loader 在枚举后）；cap 解析/尺寸选择语义已并入 0x610/0xBC0 |
| NvStrapsReBar | 同上 + PSTRAPS | straps/control/临时 BAR0+桥窗口/S3 boot script | 固件分配 | 状态变量/掩码确认；无 strap 回滚 | 依赖已记录 BAR0 | Turing strap 路线参考；S3 boot script 记为 Stage B 备选 |
| GpuMMIOFix | ReadyToBoot app（枚举后） | 32-bit BAR + 桥 NP 窗口 + COMMAND | 0xA0000000–0xFEC00000 首适对齐空洞，PF 512M/GPU、NP≥64M | 每 BAR/桥读回；桥失败回滚、BAR 失败回滚已编 GPU | 遗留 OS/虚拟机保留既有分配 | **最接近的时机模型**；搜索/读回/回滚可借；仅 32 位、PF 桥窗口分支是死代码、不碰 ACPI → 不能承载 16G+ |
| barfix (Linux) | 运行时 | 64-bit PF 窗口 + ReBAR control + BAR1/BAR3 | `allocate_resource` 在根口 PF 父窗内探针，对齐、1M 圆整 | 恢复后读回/日志；无卸载恢复 | Linux 运行时 | Stage B 写序模板（关解码→桥→control→BAR）；探针 API 不可移植 |
| X58Above4G | pre-boot app + 手工 DSDT | QPI LMMIOH/GMMIOH | 固定 256–512G 字段值 | 无读回 | **Windows 保留既有分配、不会主动搬进新窗口**；需 DSDT 声明 | **关键 OS 行为证据**（D#324 同构）；C1/C2 参考 |
| x79-above4g | Linux 用户态 NVRAM | Setup 变量 MMIOH=64G + `pci=realloc` | 固定 64G 窗口 | 板型/长度/canary/读回/备份 | 仅 Linux/特定板；MMIOH 常 locked | Stage C0 的"隐藏项"证据来源之一；不可移植 |

硬边界（三份源码交叉）：一次 boot app 能满足"桥窗口覆盖/对齐/无重叠/尺寸已广告"，
但**不能**造出 ACPI `_CRS` 未声明或芯片组不解码的地址空间。因此 Stage A 只诊断，
Stage B 仅写"已存在窗口内的空洞"，C 才碰 DSDT/MMIOH。
