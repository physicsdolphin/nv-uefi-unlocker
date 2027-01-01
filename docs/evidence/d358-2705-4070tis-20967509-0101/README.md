# D#358 评论 20967509 — MSI RTX 4070 Ti SUPER（AD103 `2705`）+ rc7 + ssdiag 0.9.14：Secure Boot ON 下 33→34 TPC / 66→68 SM，cuBLAS FP16 161.3 TFLOPS（2027-01-01）

来源：[Discussion #358 评论 20967509](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20967509)（报告者 `R-Josef`，2027-01-01T01:08:34Z；0 条回复、0 个附件；归档 2027-01-02）

## 结论先行

- **材料性质**：纯文本补充数据点，评论正文已完整归档；没有随评论上传 `loader.log`、原始 `ssdiag` 输出、`tx.ini`、GPU-Z 截图或外部附件。评论正文文末明确指向同一报告者的 [D#542](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/542)（更完整的环境/安装说明），两帖的硬件、数字与运行结果一致，可互相对照；本档同时保留 D#358 的原始上下文与相对 Simpasy 只读汇总图的比较说明。
- **卡与平台**：MSI RTX 4070 Ti SUPER 16GB，AD103 `10de:2705`，SUBSYS `1462:513E`，VBIOS `95.03.45.40.80`，BDF `2d:00.0`；MSI MPG X570 GAMING PLUS（MS-7C37，BIOS A.R1）+ Ryzen 9 5950X；Windows 11 26H2 build `26300.10251`；NVIDIA `32.0.16.2147`（621.47 Legacy）；Secure Boot ON、HVCI ON、VBS 运行中、SDEV ACPI 表不存在；ReBAR ON（BAR1 16 GiB）。
- **工具与启动方式**：`nv-uefi-unlocker v2.3.0-rc7`（ad102 family，本地驱动 GSP 621.47 生成资产）+ `ssdiag 0.9.14`；D 盘 Kingston SA400S37480G 的 512 MiB ESP，`\EFI\NVUNLOCK` + Route B（MOK 签名 loader），Secure Boot 常开；`tx.ini` 的 `chain_target = \EFI\debian\shimx64.efi`。
- **原厂拓扑**：AD103 满 die 7 GPC（6/6/6/4/6/6/6 TPC/GPC）×2 SM = 40 TPC / 80 SM；本卡原厂 **33/40 TPC = 66/80 SM**，缺口为 2 个 fuse/OFF（`GPC0.TPC0`、`GPC1.TPC0`）、1 个 plain RECONF（`GPC2.TPC0`）、4 个 DEF（GPC3 整组 4 TPC，`OPT_GPC_DISABLE=0x8`、`OPT_GPC_DEFECTIVE=0x8`、`TPC_DEFECTIVE/DISABLE_CP=0xF`）；`RECONF` 仅 GPC2=`0x1`，`OVR` 全 0。报告者注明与 #237 那张 MSI `2705` 的 `GPC2.TPC0` 切口一致。
- **OVR race**：`ssdiag 0.9.14 --ovr-race --sync-wpr --select 2705`（Windows Legacy 默认时序）Phase 1 arm `GPC2 OVR=1` / `STATUS=0` OK；T_gsp+90 ms drop `OVR=0` / `STATUS=1` OK；WPR1 lock 后 +1 ms restore `OVR=1` / `STATUS=0` OK；**drop→lock margin 23.000 ms**；`RESULT=RACE-OK`、`device PnP after trigger: status=0x0180200a problem=0`、trigger exit 0。复跑只读 ssdiag：**34/40 TPC = 68/80 SM**（GPC2 变 6 TPC / 12 SM），`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact`；CUDA `MULTIPROCESSOR_COUNT=68`（cc 8.9，256-bit），`%smid` 探针实测 68 个不同 SMID（0–67）全部被调度。
- **性能/正确性（本次 68 SM 会话，非同一机器锁定态 A/B）**：自写 FP32 PTX 自校验内核 45.5 s 满载（272 blocks × 256 threads，68 SM），60 轮输出与首轮逐位一致、0 mismatch，CPU 参考校验前后通过；最高 62.3 °C、峰值 263 W（285 W 墙）、SM 频率中位 2775 MHz / 最高 2805 MHz，无降频、无 TDR/WHEA/nvlddmkm 错误。cuBLAS 13.0.2，8192³ GEMM：FP16→FP32 **161.3 TFLOPS**、BF16→FP32 **166.3 TFLOPS**、TF32 **85.7 TFLOPS**、FP32 SIMT **33.0 TFLOPS**；对照仓库同型号锁定态基线约 90 / 90 / 45 TFLOPS，报告者判读张量路径已回到全速。
- **限制**：单机、单卡、单 boot；未测 S3/S4、长时间稳定性、游戏；无同机锁定态 A/B。OVR 生效后不要用设备管理器的普通禁用/启用或重装/升级驱动（会 Code 43，FAQ #416）。本评论无原始附件，完整安装流程见同报告者的 [D#542 归档](../discussion542-2705-4070tis-68sm-0101/README.md)。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `R-Josef` |
| 评论 | [D#358 评论 20967509](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20967509)（2027-01-01T01:08:34Z；0 回复） |
| GPU | MSI RTX 4070 Ti SUPER 16GB，AD103 `10de:2705`（SUBSYS `1462:513E`，VBIOS `95.03.45.40.80`，BDF `2d:00.0`） |
| 平台/系统 | MSI MPG X570 GAMING PLUS（MS-7C37，BIOS A.R1）/ Ryzen 9 5950X；Windows 11 26H2 `26300.10251`；NVIDIA `32.0.16.2147`（621.47 Legacy）；Secure Boot ON、HVCI ON、VBS 运行、SDEV absent；ReBAR ON（BAR1 16 GiB） |
| 工具 | `nv-uefi-unlocker v2.3.0-rc7`（ad102 family，本地驱动 GSP 621.47 生成资产）；`ssdiag 0.9.14`；D 盘 Kingston SA400S37480G 512 MiB ESP `\EFI\NVUNLOCK` + Route B（MOK 签名 loader）；`tx.ini` 的 `chain_target = \EFI\debian\shimx64.efi` |
| 结果 | OVR `GPC2.TPC0` 33→34 TPC / 66→68 SM（`RESULT=RACE-OK`，margin 23.000 ms）；CUDA 68 SM / `%smid` 0–67；FP32 PTX 60 轮 0 mismatch；cuBLAS FP16 161.3 / BF16 166.3 / TF32 85.7 / FP32 33.0 TFLOPS |

## 原厂 TPC 矩阵与寄存器

报告者给出的 `ssdiag 0.9.14` 只读原厂 TPC 矩阵：

```text
GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
GPC1  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
GPC2  [REC] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
GPC3  [DEF] [DEF] [DEF] [DEF]               0 TPC / 0 SM (GPC disabled)
GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC6  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
total: 33/40 TPC = 66/80 SM (AD103 7 GPC 6/6/6/4/6/6/6)
cuts: 2 fuse/OFF (GPC0.TPC0, GPC1.TPC0), 1 plain RECONF (GPC2.TPC0), 4 DEF (GPC3 整组 4 TPC)
```

寄存器读回（评论正文）：`TPC_DIS GPC0=0x1`、`GPC1=0x1`、`GPC3=0xF`；`OPT_GPC_DISABLE=0x8`、`OPT_GPC_DEFECTIVE=0x8`；GPC3 的 `TPC_DEFECTIVE` / `DISABLE_CP` 均 `0xF`；`RECONF` 仅 GPC2=`0x1`，`OVR` 全 0。报告者注明与 #237 那张 MSI `2705` 的 `GPC2.TPC0` 切口一致。

**与 Simpasy 只读汇总图的切口差异**：评论开头称“同型号、同切口”，但逐 TPC 读回与 D#358 评论 20905257 的 [Simpasy 汇总图](../d358-2705-simpasy-66sm-1230/README.md) 并非同一缺口布局：两者同为 33/40 TPC = 66/80 SM 且各有 1 个 plain RECONF；本卡 RECONF 在 `GPC2.TPC0`，Simpasy 卡在 `GPC1.TPC0`；本卡为 2 个 fuse/OFF + GPC3 整组 4 DEF，Simpasy 卡为 1 个 fuse/OFF + GPC3 整组禁用 + `GPC5.TPC4` DEF。本档按原始读回记录，不把“同切口”扩大为同一逐位屏敝位置。

## OVR race 结果

`ssdiag 0.9.14 --ovr-race --sync-wpr --select 2705`（Windows Legacy 默认时序）：

- Phase 1 arm：`GPC2 OVR <- 0x1`，回读 `0x1`，`STATUS 0x00000000` → OK
- Phase 2 drop（T_gsp+90 ms）：`OVR <- 0x0`，回读 `0x0`，`STATUS 0x00000001` → OK
- WPR1 lock 后 +1 ms restore：`OVR <- 0x1`，回读 `0x1`，`STATUS 0x00000000` → OK；**drop→lock margin 23.000 ms**
- `RESULT=RACE-OK`；`device PnP after trigger: status=0x0180200a problem=0`；trigger exit 0

随后只读复跑 `ssdiag`：**34/40 TPC = 68/80 SM**，GPC2 变为 6 TPC / 12 SM；`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact`；CUDA driver `MULTIPROCESSOR_COUNT = 68`（cc 8.9，256-bit）；`%smid` 探针实测 68 个不同 SMID（0–67）全部被调度。

## 性能与正确性

以下均为本次 68 SM 会话内的实测，不是同一台机器的锁定态 A/B：

- **FP32 PTX 自校验内核**：45.5 s 满载（272 blocks × 256 threads，68 SM），60 轮输出与首轮逐位一致，0 mismatch；CPU 参考校验前后通过。最高 62.3 °C、峰值 263 W（285 W 墙）、SM 频率中位 2775 MHz / 最高 2805 MHz；无降频、无 TDR/WHEA/nvlddmkm 错误。
- **cuBLAS 13.0.2，8192³ GEMM**：FP16→FP32 **161.3 TFLOPS**、BF16→FP32 **166.3 TFLOPS**、TF32 **85.7 TFLOPS**、FP32 SIMT **33.0 TFLOPS**（对照）。同型号锁定态基线约 90 / 90 / 45 TFLOPS，报告者据此判断张量路径已回到全速；由于没有同机锁定态 A/B，不能把绝对值得益全部归因于 +2 SM。
- 更完整的环境/安装说明见同一报告者的 [D#542](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/542)（本仓归档：[discussion542-2705-4070tis-68sm-0101](../discussion542-2705-4070tis-68sm-0101/README.md)）。

## 判读与限制

1. **纯文本评论，无原始附件**：本评论没有 `loader.log`、原始 `ssdiag` 输出、`tx.ini`、GPU-Z 截图或外部附件；所有寄存器/矩阵/性能数字均为报告者正文汇总。本档只归档评论正文快照，不把正文数字说成独立读回件。
2. **与 D#542 的关系**：同一报告者、同一卡、同一平台、同一轮数据；D#542 提供更完整的安装说明与 Strata 不可比说明，本评论是 D#358 帖内的补充汇报，并明确把 Simpasy 的 4070 Ti SUPER 只读汇总图作为对照。两帖一致，不应当作两个独立硬件样本重复计数。
3. **单机单卡单 boot**：未测 S3/S4、长时间稳定性、游戏；无同机锁定态张量 A/B；FP32 PTX 45.5 s/60 轮只是本次会话内的短-中稳测试。
4. **OVR 切口**：本卡唯一 plain RECONF 为 `GPC2.TPC0`，OVR race 回收后 33→34 TPC / 66→68 SM；GPC0/GPC1.TPC0 为 fuse/OFF，GPC3 整组 4 TPC 为 DEF，均不是标准 OVR 可回收对象。`%smid` 0–67 与 CUDA 68 SM 一致。
5. **驱动注意事项**：OVR 生效后不要用设备管理器的普通禁用/启用或重装/升级驱动（会 Code 43，FAQ #416）；开核易失，重启后需重新走引导/OVR 流程。
6. **归档边界**：本目录只保留评论正文快照与说明文件，不含任何 NVIDIA 固件、密钥、解密产物或生成的 payload；评论无附件，故无图片/日志文件。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`comment-20967509.md`](comment-20967509.md) | 评论正文原始快照（GraphQL `body`，保留原始 CRLF，无尾随换行） | 3,552 | 见 `SHA256SUMS.txt` |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

## 关联

- 同一报告者的完整环境/安装说明：[D#542 归档](../discussion542-2705-4070tis-68sm-0101/README.md)
- 同型号只读汇总图对照：[D#358 评论 20905257 — Simpasy](../d358-2705-simpasy-66sm-1230/README.md)
- 同型号 Gigabyte 2705 OVR 样本：[issue410-2705-gigabyte-ovr-gpc1-1230](../issue410-2705-gigabyte-ovr-gpc1-1230/README.md)
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD103 节）
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20967509>
