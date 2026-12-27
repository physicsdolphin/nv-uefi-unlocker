# Issue #362 — RTX 2080 Ti 11GB（Gigabyte `1e07`）/ Win11 26H2 LEGACY：v2.3.0-rc5 `tpc_unlock = all-off` 达成 68→72 SM + SS 速率解锁

来源：[issue #362](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/362)（2026-12-27 报，报告者 `AnYu0523`）
归档日期：2026-12-28

## 结论先行

- 官方 **v2.3.0-rc5**（release zip 经 `SHA256SUMS.2.3.0-rc5` 校验；`BOOTX64.EFI` built 2026-12-25 22:54:30 +08:00；`ssdiag 0.9.0`，无本地修改）在 **Gigabyte RTX 2080 Ti 11GB 原厂卡**（TU102 `10de:1e07`，SUBSYS `37a91458`，VBIOS `90.02.30.00.13`，未改卡）上，使用默认 all-gates 金标载荷 + `tpc_unlock = all-off`，**一次冷启动成功**：EFI 侧 34→36 TPC / 68→72 SM（GPC0.TPC0 + GPC1.TPC0 两处健康 `[OFF]` 回收），同 boot Windows `ssdiag 0.9.0` 确认 36/36 TPC、72/72 SM、`VERDICT [turing]: UNLOCKED`、canary intact；CUDA driver API 报 72 SM。
- **Turing LEGACY 驱动模式成功样本**：驱动 `32.0.16.1088`（610.88，2026-07-22），`EnableGpuFirmware` unset → **LEGACY**；报告者刻意未运行 `enable-turing-unlock.ps1` / `disable-rtd3.ps1`，`EnableRuntimePowerManagement` 仍 absent；显示器接在 2080 Ti 上、单卡、无核显输出。本次同启动内 CANARY 保持 intact、无 Code 43/12，但长期稳定性未测。
- **ReBAR 仍未启用**：ssdiag `[FAIL] ReBAR`：BAR1 base `0x4000000000`、aperture **256 MiB**、live_idx 8（`0xbc0=0x00000801`, cap_idx 8/8），usable FB `11264 MiB`、`can_rebar=no`。本记录已建议报告者尝试 loader ReBAR 臂（`rebar = auto` / `rebar_realloc = best-effort` 等，见下文“ReBAR 建议”）。
- 性能只有解锁后单边短时 burst：CUDA 13 `cublasGemmEx` N=8192 FP16 输入/输出，`FP16-acc 101.48 TFLOPS`、`FP32-acc 108.18 TFLOPS`、ratio **0.94**（锁定半速形态预期约 2.0；方向与速率钳解除一致），但**无锁定态同机 A/B、无 FP32 对照、无时钟记录、无长稳**，且 `power.limit = 360 W`（default 300 / max 360，本次未改）高于 #125 的 300 W 基线，不能直接与既有倍率比较。
- 原始附件未随网页表单上传；报告者说明完整 `loader.log`（600 行 / 65,350 B，SHA-256 `d583b2f381989e8b71d8cee9afcd181b7d203685ecf03d5ae17ecb046950b969`）、`ssdiag.txt`（692 行 / 53,648 B，SHA-256 `f92118661b1a69c1d65ad38c65660c791b4b383673f1385fdefe8fa69abe7c60`）与 `compat-profile.json`（13,688 B）保存在本地并可评论补交；当前证据档只能归档 issue 内联摘录。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `AnYu0523` |
| GPU | NVIDIA GeForce RTX 2080 Ti 11 GB，TU102 `10de:1e07`，SUBSYS `37a91458`（Gigabyte），BDF `01:00.0`，REV A1；VBIOS `90.02.30.00.13`（原厂，未刷）；**原厂卡、未改显存/未改卡** |
| 主机 | ERYING Polestar H770 M-ATX D4，BIOS `5.27`（2025-09-04），i5-14450HX（10C/10T），16 GiB RAM（2×8 GiB @3700 MT/s） |
| OS / 驱动 | Windows 11 26H2 build `26300.10253`；NVIDIA `32.0.16.1088`（610.88，dated 2026-07-22），`EnableGpuFirmware` unset = **LEGACY 模式** |
| 平台设置 | UEFI；Secure Boot OFF、HVCI OFF、VBS unverified、Secure Launch not provisioned；CSM 状态未报；单卡、显示器接 2080 Ti、无核显/混合/多卡/eGPU |
| 启动 | 默认 Windows Boot Manager；本次 F7 一次性启动菜单选 `UEFI: General UDisk`；无 marker，30 s 确认画面内按 Enter |
| 功耗 | `nvidia-smi`：`power.limit = 360 W`，default `300 W`，max `360 W`；解锁工具未改动，测试期间未调；报告者不确定此前是否人为调过 |
| ReBAR / BAR1 | ssdiag：`can_rebar=no`、`usable FB 11264 MiB`、BAR1 **256 MiB** @`0x4000000000`（cap_idx 8/8）；GPU-Z/完整 ssdiag 未附 |
| 工具 | 官方 **v2.3.0-rc5**；`make-usbroot.ps1 -NoInstallPrompt -NoMarkerPrompt -Quiet -ChainTarget windows`；默认 all-gates 载荷 `v67-tu10x-four-plm.bin` 64000 B；`ssdiag 0.9.0` |

## 操作过程

1. 制盘：`make-usbroot.ps1 -NoInstallPrompt -NoMarkerPrompt -Quiet -ChainTarget windows`；未指定 `-Tu10xPayload` → 默认 **all-gates** 金标（`nvuu-stick.json`: `"tu10x_payload": "all-gates"`, `"families": "tu10x"`；载荷含 `v67-tu10x-four-plm.bin` 64000 B、`v67-cmp40hx-gen3.bin`、`booter_load_tu10x.bin`、`fwimage_tu10x.bin` 等）。
2. `usbroot/tx.ini`（脚本默认 `output = quiet` + `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi` 之上追加一行）：
   ```ini
   output = quiet
   chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
   tpc_unlock = all-off
   ```
   无 `gpc_unlock` / `ring_enum` / `rebar` / `acpi_patch` 等；无 `i_know_what_i_am_doing.txt` 等 marker（保留 30 s 确认提示）。
3. `usbroot` 复制到 3.7 GiB FAT32 U 盘根目录（`G:`），逐文件 SHA-256 比对一致；`EFI/BOOT/BOOTX64.EFI` 为生成器产物（1,627,648 B）。
4. 冷启动 → F7 → `UEFI: General UDisk` → 30 s 内按 Enter → `chain_target` 自动进 Windows，全程无黑屏/卡死/手动强启；一次成功（仅跑这一轮，无前置失败）。
5. 开机 20:25:27；约 17 分钟后（20:42）管理员运行只读 `ssdiag 0.9.0`（同一启动周期）；20:45 同启动周期做 cuBLAS 短时探测。未改 BIOS、功耗/频率/风扇或 VBIOS。

## EFI 结果（`loader.log` 600 行，全 INFO，无 WARN/ERROR/FATAL；issue 内联摘录）

- 载荷：`TX: V67 present ... payload 64000 bytes fnv1a32=0xa3e49685`（all-gates 12 写金标）。
- TX 读回：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`；`FACTORY FEAT_READOUT_1=0x00000000`；`EXTRA_PLM`：`DEBUGCTRL_PLM=0xffffffff XVE_B_PLM=0xffffffff XP3G_PLM0=0xffffffff FLOORSWEEP_PLM=0xffffffff PMGR_E5C8_PLM=0xffffffff PMGR_E2B0_PLM=0xffffffff PMGR_E2B4_PLM=0xffffffff`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`。
- **TPC-EDIT**：
  - `DIE TU102 (die_id=0x162) 6 GPC x 6 TPC = 36 TPC / 72 SM full-die`
  - `PLAN auto=all-off requested_unlock=[0x0,...] resolved_unlock=[0x1,0x1,0x0,0x0,0x0,0x0] changed=true`
  - `STATUS before=[0x1,0x1,0,0,0,0] after=[0x0,0,0,0,0,0] active_tpcs=34->36 active_sms=68->72 STAT_GPC before=0x0 after=0x0 PTOP_FS before=0x9 after=0x8`
  - `READBACK pre-rollback status=[0x0,...] GR_TOPO=0x0b060006 RING_ENUM_GPC=0x6 GPC_DISABLE=0x0 GPC_CP=0x0 GPC_DEF=0x0 GPC_CTRL=0x0`
  - `DEFECTIVE before/after=[0,...]`、`DISABLE_CP before/after=[0,...]`（全 0）
  - `SHADOWS restored=8 failed=0 non_overridable_dropped=2 non_overridable_after=[0x0,0x0] EN_SW 0x0 -> 0x1 DSOV=0xbadf5040 (forced=true) ... wdata=0x0`
  - `RESULT OK - active TPC 34 -> 36, SM 68 -> 72; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`
  - `GATE_KEEP_OPEN` ×8：`FEAT_PLM 0x00409650`、`DEBUGCTRL_PLM 0x000210e0`、`XVE_B_PLM 0x00088ab4`、`XP3G_PLM0 0x0008e1b0`、`FLOORSWEEP_PLM 0x000210dc`、`PMGR_E5C8_PLM 0x0000e5c4`、`PMGR_E2B0_PLM 0x0000e2b0`、`PMGR_E2B4_PLM 0x0000e2b4`，均 `value=0xffffffff open_bit=true`。
- 收尾：`FLR skipped (Turing FEAT PLM does not survive FLR...)`；`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ... canary=intact ... pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true`；`PHASE: CHAIN` 交棒 Windows。
- 非致命日志（报告者列明均继续完成）：`BOOTER-AUDIT: sec readback MISMATCH ... Turing secure pages return the scrub pattern on NS reads (field-proven on success machines)`；`BOOTER-DIRECT: DMEM verdict: signature DMA never landed - the 0x4a7 fill check is V67-SPECIFIC ... NOT a rejection signal (#14/#90 field-proven false negatives)`，随后 verdict deferred to POST-BOOT，POST-BOOT/selector/TPC 均 OK。

## 系统内验证（同启动周期）

- Windows 启动正常，显示正常（显示器接 2080 Ti），设备管理器无 Code 43/12；`Win32_VideoController`：Name=RTX 2080 Ti，DriverVersion `32.0.16.1088`，Status OK，`ConfigManagerErrorCode=0`；`nvidia-smi` 正常，显存 11 GiB。
- CUDA driver API（无需管理员）：devices=1，`NVIDIA GeForce RTX 2080 Ti`，**SM count = 72**，compute capability 7.5，total_memory 11 GiB。
- 管理员只读 `ssdiag 0.9.0`（20:42，同启动；issue 内联）：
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
  [PASS] TPC reverse shadow: active_tpcs=36 active_sms=72 (EN_SW_OVERRIDE=0x00000001; TU102 full-die baseline 72 SM)
  GR_UNIT_TPC sum=36 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=36/36 (MATCH)
  GPC0..GPC5: 6 TPC / 12 SM each, all [ ON]
  total: 36/36 TPC active = 72/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 0 active-disable OFF, 0 protected defect DEF
  [FAIL] ReBAR: BAR1 base=0x4000000000 aperture=256 MiB live_idx=8 (0xbc0=0x00000801 cap_idx=8/8)
  VERDICT [turing]: UNLOCKED (override values live)
  CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
  ```
- **`XP3G_PLM0` OS 读回差异**：OS 侧 `0xbadf1100 [UNREADABLE:UNDECODED]`，ssdiag 自身归类为 UNREADABLE 而非 CLOSED；EFI 侧 POST-BOOT 读回 `0xffffffff`，且 8 个门在 TPC 阶段 `GATE_KEEP_OPEN` 均开。按现有判据：OS 读不可解码 ≠ 关门/失败；该门在 OS 侧的可读性/解码路径待工具侧确认。
- **RTD3**：`EnableRuntimePowerManagement = absent`（默认允许 runtime D3）；本次启动内 CANARY intact；**S3/S4 后状态未验证，重启/第二次冷启动未验证**。
- `compat-profile.json` 节选中的 `FEAT_READOUT_1=0xbadf5040` 报告者已说明是 SAMPLE 同名键优先的加载前残留；解锁后读回以 loader `FACTORY FEAT_READOUT_1=0x00000000` 与 ssdiag `READOUT=0x00000000` 为准。

## 性能对比（仅解锁后单边短时 burst）

- 工具/时间：CUDA 13 `cublas64_13.dll`，`cublasGemmEx`（`CUBLAS_GEMM_DEFAULT_TENSOR_OP`），2026-12-27 20:45–20:46，与 ssdiag 同启动。
- 负载：N=8192 平方 GEMM，FP16 输入/输出，`CUBLAS_COMPUTE_16F` 与 `CUBLAS_COMPUTE_32F`；3 次 warmup + 40 iter，仅 `cudaDeviceSynchronize()` 后用 host `perf_counter` 计时（每次约 0.3 s）。
- 结果：
  | 模式 | 实测 |
  | --- | ---: |
  | FP16 累加（`CUBLAS_COMPUTE_16F`） | **101.48 TFLOPS** |
  | FP32 累加（`CUBLAS_COMPUTE_32F`） | **108.18 TFLOPS** |
  | FP16-acc / FP32-acc | **0.94**（半速锁定预期约 2.0） |

- 功耗/限制：未降压超频；`power.limit = 360 W`（default 300 / max 360）；短时 burst，SM 时钟未记录；未测 FP32/INT8/FP64/带宽对照、长稳、TDR/WHEA、实际推理端到端；**无锁定态同机同行 A/B**。
- 判读：FP16-acc 与 FP32-acc 接近同速（0.94）说明 FP16×FP32-accumulate 半速钳方向已解除；但 `power.limit=360 W` 高于 #125 的 300 W 基线，且无锁态基线/时钟，绝对 TFLOPS 不能直接换算倍率。

## TPC 解读与对照

- TU102 满 die = 6 GPC × 6 TPC × 2 SM = 36 TPC / 72 SM；本卡厂态 34 TPC / 68 SM，缺口 **GPC0.TPC0 + GPC1.TPC0**；EFI TPC-EDIT 的 `DEFECTIVE=0`、`DISABLE_CP=0`，`resolved_unlock=[0x1,0x1,0,0,0,0]`，成功回收 2 TPC / 4 SM 至满 die 36 TPC / 72 SM。
- 与 [tu102-2080ti-def-tpc-1226](../tu102-2080ti-def-tpc-1226/README.md) 的 2080 Ti 个例（GPC1.TPC3 + GPC4.TPC3 均为 `[DEF]`，`all-off` 无回收）形成对照：**同为 2080 Ti 11GB，缺口构成逐卡不同；`all-off` 只回收健康 OFF，DEF 必须保留**。这也补充了 `docs/turing-tpc-unlock-matrix.md` 中 2080 Ti 行的首个“EFI 现场回收 2 TPC 到 72 SM”成功样本。

## ReBAR 建议（2026-12-28 回复补充）

- 本卡 ssdiag：`[FAIL] ReBAR`，`can_rebar=no`，BAR1 **256 MiB**，usable FB `11264 MiB`；即原厂 Turing VBIOS 只广告 256M 档，平台侧尚未通过 loader 的 ReBAR 臂放大 BAR1。
- 建议在 BIOS 确认 **Above 4G Decoding** 与 **Re-Size BAR / Resizable BAR Support** 开启（若 BIOS 有隐藏项 **Above 4GB MMIO BIOS assignment**，按 D#324 经验打开）；CSM 关闭。然后在 `tx.ini` 尝试：
  ```ini
  tpc_unlock = all-off
  rebar = auto
  rebar_realloc = best-effort
  ```
  `rebar = auto` 按 usable FB 选最小 2 的幂档：11264 MiB → **16 GiB / 16 GiB（14/8）**；若该板 64-bit MMIO 窗口放不下 16 GiB demand，可退回显式 `rebar = 13/7`（8192 MiB）或依赖 `rebar_realloc = best-effort` 的 Stage B 规划（放不下时按护栏零写/回滚，不静默降档）；活动 ReBAR 臂默认 `rebar_then_tx`、`reconnect = on`。验证：同 boot `ssdiag`/GPU-Z 看 BAR1 是否到 8192/16384 MiB；若出现 Code 12/43 或放不下，先恢复 `rebar = 0/0` 保持当前已成功的 TX-only 配置。
- **S3 风险提示**：若平台并非原生大 ReBAR、8/16 GiB 来自 loader 易失 XVE 覆盖，S3 恢复不经过 UEFI/loader，无法重放 BAR 几何；同族 TU106 台架已实测 8 GiB `rebar=auto` 下 S3 恢复触发 `0x116` 挂死（[tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)）。在验证 S3 前避免 S3 睡眠，优先 S4（恢复引导经过 loader 重放）。

## 限制与待补

- 仅 **1 次冷启动、1 轮解锁**；热重启保留、S3/S4 睡眠恢复未测。
- 无锁定态同机 A/B；性能仅解锁后单边短时 burst，无时钟/温度/长稳/应用负载。
- 无原始附件入库：完整 `loader.log`（600 行 / 65,350 B，SHA-256 `d583b2f381989e8b71d8cee9afcd181b7d203685ecf03d5ae17ecb046950b969`）、`ssdiag.txt`（692 行 / 53,648 B，SHA-256 `f92118661b1a69c1d65ad38c65660c791b4b383673f1385fdefe8fa69abe7c60`）与 `compat-profile.json` 仅由报告者声明可评论补交；本档引用 issue 内联摘录。
- RTD3 仍 absent（默认允许 runtime D3）；本次启动内 canary intact，但长期/睡眠后是否回锁未验证；LEGACY 模式长期稳定性未测（报告者刻意未按 inventory 建议运行 `enable-turing-unlock.ps1`）。
- 未做 30 s 超时负控（按下 Enter 执行）；单卡；VBS unverified、SB/HVCI OFF。
- `XP3G_PLM0` OS 侧 `0xbadf1100 [UNREADABLE:UNDECODED]` 的具体原因（工具解码/读路径 vs 寄存器域）待确认；EFI 读回为 `0xffffffff`、未被 ssdiag 判 CLOSED。
