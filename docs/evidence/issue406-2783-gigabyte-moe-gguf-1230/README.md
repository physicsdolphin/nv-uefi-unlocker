# Issue #406 — RTX 4070 SUPER（AD104 `2783`）Gigabyte B650M + 9700X / Win11 26H2：rc6 SS 解锁 + OVR `GPC1.TPC0` 56→58 SM，MoE GGUF 512K ~2.5×

来源：[Issue #406](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/406)（报告者 `jiaxinonly`，2026-12-29T16:32:25Z 提交；归档日期 2026-12-30）

## 结论先行

- 报告者在 **Gigabyte RTX 4070 SUPER 12 GB（AD104 `10de:2783`，SUBSYS `41381458`，BDF `01:00.0`，VBIOS `95.04.69.40.8d`）** 上用官方 **v2.3.0-rc6** + `ssdiag 0.9.13` 完成 **SS 解锁 + Windows 侧 OVR-race 回收 `GPC1.TPC0` plain `[REC]`**：
  - EFI 阶段放开 FEAT/SS 并留下 `RECONFIG_PLM(0x008200d8)=0xffffffff`（OPEN）、`OVR=0` 交棒，未做 TPC/OVR 写入；
  - 进 Windows 后 `ssdiag --ovr-race --sync-wpr --all-rec` 三阶段读回全 OK、`RESULT=RACE-OK`、PnP `problem=0`；复验 `VERDICT [ada]: UNLOCKED`、canary intact；
  - TPC 拓扑从 **28/30 TPC = 56/60 SM**（GPC0.TPC0 fuse/OPT + GPC1.TPC0 plain `[REC]`）变为 **29/30 TPC = 58/60 SM**（GPC1 全 6 TPC），cuts 变为 `1 fuse/OFF, 0 RECONF, 0 DEF`；
  - 报告称新增 1 TPC / 2 SM / 256 CUDA cores（GPU-Z/PS 未附，CUDA 读数未贴；ssdiag 的 `STATUS_OPT_TPC_GPC active=29/30 (MATCH)` 与 `GR_UNIT_TPC sum=29` 为读回证据）。
- **性能数据（报告者自述，非本项目复验）**：
  - 512K 长上下文（strata-poly + Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS MoE GGUF）：SS 解锁态 2 轮 TTFT `205.51 / 247.93 s`（均 226.72 s）vs 未解锁历史 4 轮 `410.1 / 420 / 758 / 686 s`（均 568.5 s）→ **约 2.5×**，但**跨 boot 且未解锁轮离散极大**；
  - 同 boot A/B（SS-only vs SS+2 SM，唯一变量 `--ovr-race`）：`205.51/247.93`（226.72 s）vs `207.51/236.92`（222.22 s），**平均仅快 ~2%，在波动内**；报告者明确写“+2 SM 在噪声内”；
  - 16K/64K 跨 boot（同 seed、同配置）TTFT `12.68→11.83 s`（−6.7%）/ `20.39→19.98 s`（−2.0%），decode `66.94→68.27` / `95.01→83.29` tok/s；SM 均值 `1511→2293` / `2751→2799 MHz`；短中上下文收益很小。
- **证据边界**：无任何原始附件。报告者说明 `loader.log` 在清理 U 盘时删除；`ssdiag_admin.txt`、`ovr_race.log`、`ssdiag_after_race.txt`、`oc_ab_results.jsonl`、`ctx_probe_results.jsonl` 仅在本机、未上传。本档只归档 issue 正文内联摘录与数字，不能替代原始文件。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `jiaxinonly` |
| Issue | [#406](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/406)（2026-12-29，open） |
| GPU | NVIDIA GeForce RTX 4070 SUPER，AD104 `10de:2783`，SUBSYS `41381458`，BDF `01:00.0`，12282 MiB VRAM，原厂未改卡 |
| VBIOS | `95.04.69.40.8d`（nvapi） |
| CPU / 主板 / BIOS | AMD Ryzen 7 9700X（8C/16T）/ Gigabyte B650M AORUS PRO AX，BIOS F34a（2025-05-05）/ 32 GiB（2×16 GiB DDR5-6000） |
| OS / 驱动 | Windows 11 26H2 build `26300.10251`；NVIDIA `32.0.16.1088`（610.88，2026-07-22），`EnableGpuFirmware` unset（LEGACY mode） |
| 显示 / 入口 | 单卡，显示器接 4070 SUPER；UEFI U 盘启动（`v2.3.0-rc6`），Enter 确认后自动交还 Windows |
| 安全 / 平台 | Secure Boot OFF；HVCI OFF；VBS kernel readback = unverified（registry absent）；RTD3 policy absent；ReBAR `[FAIL]` BAR1 256 MiB（`NoAbove4G`，与解锁无关） |
| 工具 | 官方 v2.3.0-rc6 + `ssdiag-x86_64-windows-0.9.13.exe`；无本地源码修改 |

## EFI 与系统内证据（issue 内联摘录）

EFI `loader.log`（原文件已删除，仅关键行）：

```text
CONFIRM: Enter pressed, proceeding
TX: multi-GPU pass complete (1 target(s): 1 attempted, 0 skipped)
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 canary=intact ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
```

窗口期 repo 说明：rc6 默认六写文法打开 `FEAT_PLM` + `XVE_PLM` + `RECONFIG_PLM`（`v67-ad102-four-plm.bin`，三唯一写用 `RECONFIG_PLM` + marker 补齐 6 槽），报告者称“EFI 阶段放开 FEAT/SS 锁并留下 `RECONFIG_PLM=0xffffffff`，未做 TPC/OVR 写入”。

开核命令与输出（`ovr-race.log` 内联）：

```text
ovr-race: PCI\VEN_10DE&DEV_2783&SUBSYS_41381458&REV_A1\... PMC_BOOT_0=0x194000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0 | experimental_opt=false
PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
[+575.347ms] T_gsp DETECTED
[+665.347ms] PHASE 2 drop (T_gsp+90.000ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
[+686.866ms] WPR1 LOCK DETECTED (drop->lock margin 21.519ms)
[+687.868ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 OK
device PnP after trigger: status=0x0180200a problem=0
ovr-race: RESULT=RACE-OK
```

管理员只读复验（`ssdiag_after_race.txt` 内联）：

```text
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
GR_UNIT_TPC sum=29 (readable 5/5 GPCs)  STATUS_OPT_TPC_GPC active=29/30 (MATCH)
TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent
total: 29/30 TPC active = 58/60 SM (AD104: 5 GPC x 6 TPC x 2 SM)
cuts: 1 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
[FAIL] ReBAR: BAR1 base=0xc0000000 aperture=256 MiB live_idx=8（NoAbove4G，与解锁无关）
```

解锁前基线（`ssdiag_admin.txt` 内联）：**28/30 TPC = 56/60 SM**，GPC0.TPC0 `[OFF]` fuse、GPC1.TPC0 `[REC]`；`VERDICT [ada]: NOT_UNLOCKED`。

## 性能数据（报告者表格）

负载：PolyStrata / `strata-poly.exe`，`Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS`（MoE GGUF，稀疏激活约 3B），参数 `--kv q8_0 --batch-mtp --vram-pool --vram-reserve-mib 512 --ram-experts-mib 12288 --expert-swaps 64 --conversation-cache-mib 2048`；服务端 8080；指标 TTFT 与 nvidia-smi 采样。

**A. 16K / 64K（EFI SS 解锁前后，跨 boot；同 seed 23700/71700，冷 prompt）**

| 上下文 | 未解锁 TTFT | SS 解锁后 TTFT | 变化 | decode tps | SM 均值 |
|---|---|---|---|---|---|
| 16K | 12.68 s | 11.83 s | −6.7% | 66.94 → 68.27 | 1511 → 2293 MHz |
| 64K | 20.39 s | 19.98 s | −2.0% | 95.01 → 83.29 | 2751 → 2799 MHz |

**B. 512K 满载（同 boot A/B；唯一变量 `--ovr-race` 开核 +2 SM）**

`--max-context 524288`，同 seed 20261229/20262238、同 prompt（498,044 / 498,049 encoded tokens），每轮输出 9 tokens：

| 状态 | Run 1 TTFT | Run 2 TTFT | 平均 |
|---|---:|---:|---:|
| 仅 SS 解锁 | 205.51 s | 247.93 s | 226.72 s |
| SS + 开核 (+2 SM) | 207.51 s | 236.92 s | 222.22 s |

**C. 512K（SS 解锁 vs 未解锁历史）**

未解锁 4 次：410.1 / 420 / 758 / 686 s（均值 568.5 s，报告者注明连续满载有明显退化）；SS 解锁后 2 次：205.51 / 247.93 s（均值 226.72 s），约 2.5× 且更稳定。

## 判读与限制

1. **首个 `2783` rc6 默认六写 + `ssdiag 0.9.13` 的完整 SS→OVR 闭环记录**（此前 #374 因误用 `tpc_unlock` 失败，#3 为 v0.1.4 早期数据）；但原报告未附原始文件，本档只转录内联数据。
2. **拓扑读回自洽**：`GR_UNIT_TPC sum=29` 与 `STATUS_OPT_TPC_GPC active=29/30` 一致，cuts 计数自洽；OVR 时间线（T_gsp +90 ms drop、WPR1 lock margin 21.519 ms、lock+1.002 ms restore）与既有 AD103/AD104 现场同型。
3. **性能归因限制**：
   - 512K 的 ~2.5× 是**跨 boot**（未解锁历史 vs SS 解锁），未解锁轮离散 410–758 s；报告者归因于 SS 解锁并承认连续满载退化；无同 boot 锁定基线（易失模型下难以同 boot 取得）；
   - +2 SM 的同 boot A/B 仅 2 轮/状态，平均差 ~2%，一轮快 2 s、一轮快 11 s（方向相反），**不能声称 2 SM 有可分辨收益**；
   - 16K/64K 跨 boot TTFT 收益 −6.7%/−2.0%，且 decode 在 64K 反降；与 #339/#104 的 llama.cpp prefill 量级一致，低于 #3 的 cuBLAS GEMM +42~51%；
   - 无 cuBLAS GEMM 同机对照、无温度/长稳、无 S3/S4、无多次冷启复现。
4. **ReBAR `[FAIL]` 256 MiB** 是 `NoAbove4G` 平台限制，与本次解锁/开核无关。
5. **未验证**：cuBLAS GEMM 本机对照、长时间压力/温度、S3 睡眠保持、多次冷启动稳定性；报告者已如实列为未验证。

## 归档说明

本目录仅 `README.md`（issue 正文内联文本与表格）；**无原始附件**：报告者明确说明 `loader.log` 已在清理 U 盘时删除，`ssdiag_admin.txt`、`ovr_race.log`、`ssdiag_after_race.txt`、`oc_ab_results.jsonl`、`ctx_probe_results.jsonl` 在报告者本机、当时未上传。若后续收到附件，应补入本目录并更新 SHA-256 清单。

## 关联

- 同卡型（`2783`）同日其他样本：[issue414-2783-b450-ovr-opt-1230](../issue414-2783-b450-ovr-opt-1230/README.md)、[issue419-2783-gigabyte-b650p-ovr-1230](../issue419-2783-gigabyte-b650p-ovr-1230/README.md)
- AD104 `2786` rc6 闭环：#396（[evidence](../issue237-2786-ad104-linux-ovr-1228/README.md) 为 Linux 先例）
- AD103/AD102 OVR 现场：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)、[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)
- 相关 issue：#374（AD104 `tpc_unlock` 被拒）、#390/#394（AD103 2705 OVR）、#396（AD104 2786 OVR）
