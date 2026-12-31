# Issue #410 — Gigabyte RTX 4070 Ti SUPER（AD103 `2705`，SUBSYS `1458:413C`）：rc6 SS + 同 boot OVR `GPC1.TPC0` 66→68 SM / 8448→8704 CUDA；追评补原始附件、A/B、正确性长稳与 S3/S4

来源：[Issue #410](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/410)（报告者 `fritolays`，2026-12-29T17:28:35Z 提交；2026-12-30T17:49:42Z 追评 comment `8229580128` 补附件与测试；归档日期 2026-12-30，追评归档 2026-12-31）

## 结论先行

- 报告者在 **Gigabyte RTX 4070 Ti SUPER 16 GB（AD103 A1 `10DE:2705`，SUBSYS `1458:413C`，VBIOS `95.03.45.40.0A`）** + Gigabyte X570 Aorus Master（BIOS F39d）/ Ryzen 9 5900X / Windows 11 22H2 `22621.4317` / 驱动 621.47 DCH LEGACY 上，用官方 **v2.3.0-rc6** 完成：
  - **Part 1（默认六写载荷，FEAT+XVE+RECONFIG 三 PLM 门）**：SS 速率解锁 + Quadro override 生效，读回 `FEAT_PLM 0x823804 0xffffff8f→0xffffffff`、`SS0 0x82381c 0x20413044→0x88888888`、`SS1 0x823820 0x2→0x8`、`READOUT_1 0x823818 0x00410080→0x00000000`、`QUADRO 0x823808 0x283→0x03900888`、`READOUT_0 0x823814 0x233→0x300`；`VERDICT [ada]: UNLOCKED`、canary intact；
  - **Part 2（同 boot `ssdiag 0.9.13 --ovr-race --sync-wpr --gpc 1 --select 10de:2705`）**：本卡唯一 plain `[REC]` 切口 `GPC1.TPC0` 被 OVR 取消（`GPC0.TPC0` fuse/OPT、`GPC2.TPC1 [DEF]` 保持关闭），**33→34 TPC / 66→68 SM / 8448→8704 CUDA cores / 264→272 TMU**；`RESULT=RACE-OK`；`ssdiag` 后读 `active=34/40 (MATCH)`、`[PASS] TPC scan: active=34/40 TPC = 68/80 SM`；PyTorch `multi_processor_count=68`；GPU-Z 截图显示 `8704 Unified Shaders / 96 ROPs / 272 TMUs / Resizable BAR Enabled`；设备状态 OK、无 Code 43。
  - 同一流程在驱动 **591.86** 也成功（621.47 与 591.86 双驱动数据点；正文报告，未单独附 591.86 原始日志）。
- **2026-12-30 追评（comment `8229580128`）补齐原始附件 `issue410-attachments.zip`（23 文件）**：
  - **性能 A/B（PyTorch 2.13.0+cu130，8192×8192，8 轮交错中位，319 W 功耗墙）**：`FP16 90.4→155.2 TFLOPS (+72%)`、`BF16 90.3→159.3 (+76%)`、`TF32 45.3→75.6 (+67%)`，`FP32` 与显存拷贝对照基本持平；285 W 默认墙下仅 SS 解锁即 `+56%/+61%/+50%`；**66→68 SM 单独贡献仅 +1–2%（319 W），285 W 下无增益（噪声内）**。
  - **正确性/长稳（68 SM）**：15 min（285 W）与 60 min（319 W）均 `68/68 SMs`、`0 bad`，19,456 / 28,668 次 8192² matmul 检查 `0 mismatches`，峰值 65/72 °C、平均/最大功耗 206/231 W 与 283/321 W；报告者称 NVIDIA 驱动/WHEA 事件 0。
  - **S3@68 SM 不安全**：唤醒后两处解锁均丢失（`NOT_UNLOCKED`、canary cleared、33/40 TPC）；`nvlddmkm` 约 1 s 后报 GPC1 TPC0–3 的 `MMU NACK Errors`，约 10 s 后 TDR；报告者称 CUDA 仍报 68 SM。**S4@66 SM（仅 tensor 解锁）可工作**：经 USB loader 重放，Windows 会话保留，`loader.log` 写前 `SS0=0x20413044`，`ssdiag` 后读 `UNLOCKED`/canary intact；S4@68 SM 与仅 tensor 解锁的 S3 未测。
  - **未测**：图形负载（TMU/RT core）、游戏、LLM 推理。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `fritolays` |
| Issue | [#410](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/410)（2026-12-29，open；标签 `documentation`/`report`/`ada`/`desktop`） |
| GPU | Gigabyte RTX 4070 Ti SUPER 16 GB，AD103 A1 `10DE:2705`，SUBSYS `1458:413C`，VBIOS `95.03.45.40.0A`，原厂未刷 |
| CPU / 主板 / BIOS | Ryzen 9 5900X / Gigabyte X570 Aorus Master r1.0 / BIOS F39d |
| OS / 驱动 | Windows 11 22H2 x64 `22621.4317`；NVIDIA 621.47 DCH LEGACY（同一过程也在 591.86 成功） |
| 显示 / 平台 | 单卡直连显示（卡带显示器）；Secure Boot/CSM 关；ReBAR enabled（BAR1 16,384 MiB）；RTD3 键 absent（驱动默认 runtime D3 allowed，见 `ssdiag`） |
| 工具 | 官方 v2.3.0-rc6（`loader.log`：built Tue 2026-12-29 19:08:06 +08:00）；payload `v67-ad102-four-plm.bin` 64,000 B `fnv1a32=0x88990799` 匹配钉值（ad102）；`ssdiag-x86_64-windows-0.9.13.exe` |
| `tx.ini` / 闸门 | `loader.log`：`INI: \tx.ini present and honored`、`TX-ROOT-DIR: tx.ini size=152`；**文件内容未附**；未武装 `i_know_what_i_am_doing` 自动运行，实际为 `CONFIRM: Space pressed`（30 s 超时语义）；Quadro 默认 ON 并写入 `0x03900888` |
| 命令行 | `ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --gpc 1 --select 10de:2705` |

## 证据（issue 内联读回）

### Part 1 — SS / Quadro（rc6 默认载荷）

| 寄存器 | 解锁前 | 解锁后 |
|---|---|---|
| `FEAT_PLM 0x823804` | `0xffffff8f` | `0xffffffff` (OPEN) |
| `SS0 0x82381c` | `0x20413044` | `0x88888888` |
| `SS1 0x823820` | `0x00000002` | `0x00000008` |
| `READOUT_1 0x823818` | `0x00410080` | `0x00000000` (full speed) |
| `QUADRO 0x823808` | `0x00000283` | `0x03900888` |
| `READOUT_0 0x823814` | `0x00000233` | `0x00000300` |

`ssdiag`：`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact + SS live`。

### Part 2 — OVR race（同 boot）

- 厂态切口（报告者说明）：`GPC1.TPC0` 为唯一 plain `[REC]` 候选；另一 off TPC `GPC0.TPC0` 为 fuse/OPT；`GPC2.TPC1` 为受保护 `[DEF]`——后两者保持关闭。
- 卡当时 live 在显示上，`ssdiag` 自动 `pnputil /disable-device` → arm OVR → `pnputil /enable-device` 触发；`--sync-wpr` 默认时序在 621.47 与 591.86 均成功。
- 621.47（括号内为 591.86，自 trigger spawn 起）：`T_gsp` `+689.5 ms`（`+784 ms`）；Phase 2 drop `T_gsp+90 ms` / `+779.5 ms`；WPR1 lock `+804.5 ms`（drop→lock margin 25 ms）[+898 ms, 24 ms]；Phase 3 restore `lock+1 ms` / `+805.5 ms`；`RESULT=RACE-OK`。
- race 后 readback：`GPC1 OVR=0x1`、RECONF cut 取消、GPC1 全 6/6 TPC；tensor 解锁存活（仍 `UNLOCKED`、canary intact）。
- 结果：**TPCs 33→34、SMs 66→68、CUDA cores 8448→8704、TMUs 264→272**；`ssdiag` 后读 `active=34/40 (MATCH)`、`[PASS] TPC scan: active=34/40 TPC = 68/80 SM`；PyTorch `multi_processor_count=68`；GPU-Z 8704 shaders / 272 TMUs / ReBAR Enabled；Device Manager OK、无 Code 43。

### 附件截图（归档原件）

[`gpuz-after-sm.gif`](gpuz-after-sm.gif)（源附件名为 `gpuz-after-sm`；内容为 GIF89a 582×827，非 PNG）：

- TechPowerUp GPU-Z 2.72.0；Name `NVIDIA GeForce RTX 4070 Ti SUPER`，GPU AD103 / A1 / 5 nm / 379 mm² / 45900M / Release Jan 8, 2024；BIOS `95.03.45.40.0A`；Subvendor Gigabyte，Device ID `10DE 2705 - 1458 413C`；ROPs/TMUs `96 / 272`；Shaders `8704 Unified`；Pixel/Texture Fillrate `254.9 GPixel/s / 722.2 GTexel/s`；Memory `16384 MB GDDR6X (Micron) / 256 bit / 672.3 GB/s`；Driver `32.0.16.2147 (NVIDIA 621.47) DCH / Win11 64`，2026-11-28，WHQL；GPU 2340 MHz / Memory 1313 MHz / Boost 2655 MHz；Resizable BAR `Enabled`；OpenCL/CUDA/DirectCompute/DirectML/Vulkan/Ray Tracing/PhysX/OpenGL 4.6 勾选。

## 2026-12-30 追评：原始日志、A/B、正确性长稳与 S3/S4

追评正文快照见 [`comment-8229580128.md`](comment-8229580128.md)；原始附件为 [`issue410-attachments.zip`](issue410-attachments.zip)（23 文件，解压内容表见文末）。下文区分**日志实测**与**报告者自述**。

### EFI 事务（`loader.log`，72,516 B；S4 重放 `1230-loader-s4-resume.log`，72,518 B）

- 主 `loader.log`：`nv-uefi-unlocker v2.3.0-rc6 (built Tue 2026-12-29 19:08:06 +08:00)`；`PCI 0000:0b:00.0 10de:2705`；`PMC_BOOT_0 chip-id = 0x193000a1 [ok]`；`TX: payload fnv1a32=0x88990799 matches the pinned image (ad102)`；Space 确认；`LoadImage ok` / `StartImage enter` 链回 Windows。
- 写前读回：`FEAT_PLM 0x823804 = 0xffffff8f`、`FEAT 0x823808 = 0x00000083`、`FEAT_READOUT_0 0x823814 = 0x00000233`、`FEAT_READOUT_1 0x823818 = 0x00410080`、`SS0 0x82381c = 0x20513045`、`SS1 0x823820 = 0x00000002`（注意：本次 boot 的 SS0 写前值为 `0x20513045`，issue 正文首报为 `0x20413044`；写后目标值一致）。
- 写后读回：`POST-BOOT FEAT_PLM=0xffffffff SS0=0x20513045 SS1=0x2` → `SELECTOR RESULT: SS0=0x88888888 SS1=0x8` → `QUADRO 0x823808=0x03900888 (was 0x00000083) READOUT_0 0x823814=0x00000233->0x00000300` → `POST-FLR: verified (selectors survive AON)` → `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok` → `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact` → `FINAL: transaction complete, all DMA released, bridge BME restored` → `HANDOFF-OUT` 三布尔全真 → `CHAIN-BOUNDARY: StartImage enter`。
- S4 重放日志 `1230-loader-s4-resume.log`（同为 v2.3.0-rc6）：写前 `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x20413044 SS1=0x2`；随后写 `SS0=0x88888888 SS1=0x8`，`POST-FLR verified`，canary intact，`POST-GOP` 完整，链回 Windows。

### OVR race 原始输出

- `ovr-race-stdout.txt`（与 issue 正文 621.47 数值一致）：`RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)`；GPC scan `GPC0 OPT_DIS=1 / STATUS=1`、`GPC1 RECONF=1 / STATUS=1`、`GPC2 OPT_DIS=2 / STATUS=2`、`GPC3 STATUS=0x3f`；plan `GPC1 mask=0x1`；Phase 1 arm OVR=1/STATUS=0；`T_gsp +689.488 ms`（`WPR sync 0x08000000→0x08000800`）；Phase 2 drop `+779.490 ms`（`T_gsp+90.002 ms`）OVR=0/STATUS=1；WPR1 lock `+804.488 ms`（WPR1_LO `0x1ffffe00→0x03fafe00`，**margin 25.000 ms**）；Phase 3 restore `+805.490 ms`（`lock+1.002 ms`）OVR=1/STATUS=0；final `OVR=1 STATUS=0 PMC_BOOT_0=0x193000a1 OK`；PnP after `status=0x0180200a problem=0`；**`RESULT=RACE-OK`**。
- `1230-ovr-race.txt`（Dec 30 的另一次同形态输出）：`T_gsp +673.706 ms`，drop `+763.708 ms`（`T_gsp+90.002 ms`），WPR1 lock `+788.206 ms`（`WPR1_LO→0x03fafe00`，**margin 24.500 ms**），restore `+789.208 ms`（`lock+1.002 ms`），final OVR=1/STATUS=0，PnP problem=0，**`RESULT=RACE-OK`**。
- 注：issue 正文给出的 591.86 括号时序（`T_gsp +784 ms`、WPR1 lock `+898 ms`、margin 24 ms）没有单独的 591.86 原始文件；`1230-ovr-race.txt` 的时间与该括号值不同，不能直接等同。

### ssdiag 各状态读回（0.9.13，621.47 Legacy）

| 文件 | VERDICT / CANARY | SS0 / SS1 / READOUT_1 | 拓扑 | 其他关键读回 |
|---|---|---|---|---|
| `1230-ssdiag-stock-66.txt` | `NOT_UNLOCKED` / cleared | `0x20513045` / `0x2` / `0x00410080` | 33/40 TPC = 66/80 SM | `FEAT_PLM=0xffffff8f`；`RECONF=[0,1,0,…]` `OVR=0`；GPC1 `[REC]`；GPC0.TPC0 `[OFF]`（fuse/OPT）、GPC2.TPC1 `[DEF]`；GPC3 整组禁用 |
| `1230-ssdiag-unlocked-66.txt` | `UNLOCKED` / intact | `0x88888888` / `0x8` / `0` | 33/40 TPC = 66/80 SM | Quadro `0x03900888`、READOUT_0 `0x300`；GPC1 仍 `[REC]` |
| `1230-ssdiag-unlocked-68.txt` | `UNLOCKED` / intact | `0x88888888` / `0x8` / `0` | **34/40 TPC = 68/80 SM** | `RECONF=[0,1,…]` `OVR=[0,1,…]`；`GPC1 6 TPC/12 SM`；cuts `1 fuse/OFF, 0 RECONF, 1 DEF` |
| `ssdiag-after-sm.txt` | `UNLOCKED` / intact | `0x88888888` / `0x8` / `0` | **34/40 TPC = 68/80 SM** | 另一份 68 SM 快照；与上一文件仅部分易失计数器/时钟样值不同，判定与拓扑一致 |
| `1230-ssdiag-post-s3.txt` | `NOT_UNLOCKED` / cleared | `0x20413045` / `0x2` / `0x00410080` | 33/40 TPC = 66/80 SM | SS 回厂态、OVR=0、GPC1 恢复 `[REC]` |
| `1230-ssdiag-post-s4.txt` | `UNLOCKED` / intact | `0x88888888` / `0x8` / `0` | 33/40 TPC = 66/80 SM | S4 重放后 SS 在线、canary intact；OVR 未重放，GPC1 仍 `[REC]` |

### 性能 A/B（报告者提供，原始 JSON 在 zip 内）

方法（报告者）：PyTorch `2.13.0+cu130`，8192×8192 matmul，8 轮交错取中位；所有 319 W 列在 319 W 功耗墙（+12%）下；两个 66 SM 列为 pre-warmed 第二次运行，68 SM 列也 warm；时钟未锁，每状态单次 boot，桌面常驻应用开启。

| Test | Stock, 66 SM | Unlocked, 66 SM | Unlocked, 68 SM |
|---|---:|---:|---:|
| FP16 | 90.4 TFLOPS | 153.0 (+69%) | 155.2 (+72%) |
| BF16 | 90.3 TFLOPS | 156.3 (+73%) | 159.3 (+76%) |
| TF32 | 45.3 TFLOPS | 74.8 (+65%) | 75.6 (+67%) |
| FP32 (control) | 30.4 TFLOPS | 30.0 (-1%) | 30.5 (+0.5%) |
| VRAM copy (control) | 588.6 GB/s | 588.1 | 588.2 |

- 原始 JSON 中位与上表一致：`bench-stock-66-319w-warm.json`（FP16 90.37 / BF16 90.33 / TF32 45.35 / FP32 30.39 / memcopy 588.60）、`bench-unlocked-66-319w-warm.json`（152.99 / 156.35 / 74.84 / 30.03 / 588.08）、`bench-unlocked-68-319w.json`（155.15 / 159.28 / 75.65 / 30.55 / 588.16）。
- 285 W 默认墙（无 `319w` 后缀三份 JSON）：`stock-66` FP16 89.99 / BF16 90.45 / TF32 44.94 / FP32 27.54 / 587.41；`unlocked-66` 140.21 / 145.92 / 67.46 / 27.60 / 588.11；`unlocked-68` 139.28 / 144.89 / 67.34 / 27.61 / 587.32。即仅 SS 解锁即约 `+56%/+61%/+50%`（FP16/BF16/TF32），**68 SM 在 285 W 下没有额外增益**。
- 报告者判读：66→68 SM 在 319 W 下 +1–2%，285 W 下无增益；FP32 对照跨 boot 约 1% 波动，属噪声级；TF32/FP32 撞功耗墙，增 SM 主要换时钟下降。

### 正确性 / 长稳（68 SM）

- `validate_sm-68sm.log`（15 min，285 W）：`NVIDIA GeForce RTX 4070 Ti SUPER: 68 SM`；per-SM kernel 3264 blocks，`68/68 SMs hit, bad blocks 0, migrated 0`；自检注入单比特错误可检出；`15.0 min, 4863 loops, peak 65C, mean 206W, max 231W`；`SM coverage: 68/68, blocks per SM min 78319 max 78351`；`matmuls checked: 19456`；`RESULT: PASS`。
- `1230-soak-68sm-319w.log`（60 min，319 W）：同一 68 SM 检查框架；`60.0 min, 7166 loops, peak 72C, mean 283W, max 321W`；`SM coverage: 68/68, blocks per SM min 115194 max 115206`；`matmuls checked: 28668`；`RESULT: PASS`。
- 报告者补充：NVIDIA 驱动 / WHEA 事件 0（zip 内无对应事件日志，属报告者自述）；脚本 `validate_sm.py`、`bench_sm.py` 已随 zip 归档。

### S3 / S4

- **S3@68 SM：不安全（报告者结论）**。
  - `1230-s3-wake-events.txt`：唤醒（Kernel-Power 42/107）后约 1 s，`nvlddmkm 13` 记录 `Graphics SM Warp Exception on (GPC 1, TPC 0/1/2/3, SM 1): MMU NACK Errors`（另有 ESR 行），随后 `Error occurred on GPUID: b00`、约 10 s 后 `Resetting TDR occurred` / `Restarting TDR occurred`；报告中所有带位置信息的异常均在 GPC1。
  - `1230-ssdiag-post-s3.txt`：`VERDICT [ada]: NOT_UNLOCKED`、`CANARY: cleared + SS gone`、33/40 TPC、`RECONF` 回到 `[0,1,…]`、SS0/SS1 回厂态。
  - 报告者补充：CUDA 在 66 SM 硬件上仍报 68 SM（zip 内无 CUDA 输出来源，属报告者自述）；仅 tensor 解锁的 S3 未测。
- **S4@66 SM（仅 tensor 解锁）：可用（报告者结论）**。
  - 经 USB loader 重放，Windows 会话保留；`1230-loader-s4-resume.log` 写前读到厂态 `SS0=0x20413044 SS1=0x2`，写入 `0x88888888/0x8` 后 `POST-FLR verified`、canary intact、POST-GOP 完整。
  - `1230-ssdiag-post-s4.txt`：`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact + SS live`、33/40 TPC；报告者称无驱动错误（zip 内无事件日志）。
  - S4@68 SM 未试，因为 loader 不重放 OVR reclaim。
- **未测**：图形负载（纹理单元/RT core）、游戏、LLM 推理。

## 判读与限制

1. **`2705` 的新 SUBSYS/切口数据点**：此前 `2705` 的 Windows OVR 现场是 #237 评论 8149908866（MSI `1462:513e`，`GPC2.TPC0` 66→68 SM）与 #390（SUBSYS `18CE`，`GPC2.TPC0`）等；本机为 Gigabyte `1458:413C` 的 `GPC1.TPC0` plain RECONF，说明同 SKU 的切口位置逐卡不同。
2. **读回证据链现已补齐并自洽**：追评 zip 提供 `loader.log`（rc6、payload `fnv1a32=0x88990799` 匹配钉值）、两份 race 输出（均 `RESULT=RACE-OK`）、stock/66 SM/68 SM/post-S3/post-S4 五态 `ssdiag`、8 份 bench JSON 与 15/60 min validate 日志；`0x88888888/0x8`、`FEAT_PLM=0xffffffff`、`QUADRO 0x03900888`、`READOUT_0=0x300`、canary intact、34/40 TPC = 68/80 SM 均有原始文本/JSON 支撑。
3. **两处小差异如实记录**：主 `loader.log` 写前 `SS0=0x20513045`（issue 正文写 `0x20413044`；S4 日志写前为 `0x20413044`），写后目标值一致，应为不同 boot 的厂态 selector 镜像差异；issue 正文 591.86 括号时序没有单独文件对应，`1230-ovr-race.txt` 是另一组不同的成功时序。`ssdiag` 中 `XVE_D0/D4/D8_PLM` 读 `0xffffffcf` 是 ssdiag 自身注明的 non-standard/closed 读法，不作为失败判据。
4. **性能结论边界**：A/B 为报告者单次 boot/状态、时钟未锁、桌面应用开启；319 W 下 SS 解锁贡献 +65%～+76%，而 **66→68 SM 仅 +1–2%，285 W 下在噪声内**；FP32 对照跨 boot 约 1%，不得把 +2 SM 当作显著性能收益。缺少受控锁频/多轮/多 boot 与图形负载测试。
5. **稳定性边界**：68 SM 下 15 min + 60 min 正确性/长稳 PASS（68/68 SM、0 mismatch、0 bad block）；但 **S3@68 SM 丢锁并触发 GPC1 异常/TDR**，S4@68 SM 未测；S4@66 SM tensor-only 可重放；这是当前最重要的限制，不能把 68 SM 状态称为睡眠安全。
6. **`--gpc 1` 显式指定**：本卡只有一个可回收 plain `[REC]`，报告者显式指定 GPC1；不是 `--all-rec` 自动选择，仍与 `--sync-wpr` 默认时序兼容；`GPC0.TPC0`（OPT）与 `GPC2.TPC1`（DEF）不可由 OVR 回收。
7. **附件脱敏**：报告者说明其删除 ssdiag 的 system inventory/platform 段与非 GPU PCI 设备，并脱敏分区 GUID、GPU PDI 与 PnP instance 后缀；GPU 数据未改，12-29 race 输出由控制台抄录（raw 字节仍按原样归档）。
8. **驱动版本**：621.47 DCH Legacy 与 591.86 双驱动均成功，但 591.86 仅正文描述，未做驱动 A/B 统计；`ssdiag` 显示 RTD3 键 absent（runtime D3 allowed）。

## 附件与校验

| 文件 | 说明 | 字节 | SHA-256 |
|---|---|---:|---|
| [`comment-8229580128.md`](comment-8229580128.md) | 报告者 2026-12-30 追评正文快照（API 原文） | 2,853 | `9b5bb8b76bb325784e15c78f695ef3918c03108ec337d00b88cafc3ae1f1858b` |
| [`gpuz-after-sm.gif`](gpuz-after-sm.gif) | GPU-Z 2.72.0 截图（582×827，GIF89a，原始字节） | 41,593 | `6983374acb9a661b5f43c54e9e59993fa6d145590aa6330c38b30004cc85c4f4` |
| [`issue410-attachments.zip`](issue410-attachments.zip) | 追评原始附件 zip（23 文件，解压 513,297 B） | 126,464 | `4e5de493ebf3b7e7987f6471501707cdf328932e5d69abcc7c161413007ecae1` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单（不含 README/SHA256SUMS） | — | — |

原始链接：截图 <https://github.com/user-attachments/assets/414e6008-4204-465b-9250-e2616f4058cf>（issue 正文内嵌；未给原文件名，alt 为 `gpuz-after-sm`）；追评 zip <https://github.com/user-attachments/files/37021116/issue410-attachments.zip>。未发现重复附件，zip 只归档一份。

### `issue410-attachments.zip` 内容（23 文件，按路径）

| 路径 | 字节 | SHA-256 |
|---|---:|---|
| `1230-loader-s4-resume.log` | 72,518 | `6b3938d1ba3093852f200210a4419a3ef95df9b77cf3fcc200d17141fa24bd07` |
| `1230-ovr-race.txt` | 3,117 | `8ecb4b955bb3b06dff736d52a28220231283ec7b829020b40e3e1e898b1faa75` |
| `1230-s3-wake-events.txt` | 2,408 | `c0ff61abcdafe12f919a4bebde75775dfe01016a86083edb1cb436ebfd41cf5f` |
| `1230-soak-68sm-319w.log` | 5,558 | `46d493b5a781c0a0ec47bfc8cc7423b84cf0c73bebfc92f542209307b19388b6` |
| `1230-ssdiag-post-s3.txt` | 48,960 | `8e573f87cadca8de31db53f544fc7ce6ed6f20f31d39ca03de1db79f2d7b7f09` |
| `1230-ssdiag-post-s4.txt` | 48,958 | `ad4d001294e6483276867d3c08fa60d3b88d44324596cce77d10bd6e0381cf0b` |
| `1230-ssdiag-stock-66.txt` | 48,960 | `a802a9b5e11e06b9d6f344a2a96877d95c227e7bd8a1aa2b336232165da554bc` |
| `1230-ssdiag-unlocked-66.txt` | 48,958 | `7e34ac5843411cc671de319c8fe8c87ef6520493987a7f2fa8d5103e57ff49c9` |
| `1230-ssdiag-unlocked-68.txt` | 48,958 | `e4a263168b4446a4bbda0eb7a67d0900d44d3818b4a9a17041a3245bd22dc596` |
| `bench/bench-stock-66-319w-warm.json` | 5,168 | `1d2b80ec0a2c64b5cf276203dd8602efb7e5f626ddb7caab55f77db5471f5e3a` |
| `bench/bench-stock-66-319w.json` | 5,216 | `e31d006549ed747237be4e00a406c2acb0e4bca23639b980174305c2f6087152` |
| `bench/bench-stock-66.json` | 5,170 | `71b18eed26b01e22c03207a38d7b7cd1e79dcf0fac3963bc3e9ec5321edba27e` |
| `bench/bench-unlocked-66-319w-warm.json` | 4,938 | `e90e8738e56c46882cbb52de34ad8ac9b2407bf84759fa5ea552455b2d206603` |
| `bench/bench-unlocked-66-319w.json` | 5,122 | `5b869f48ba1df6d0c41a133fd93d0730c6abfbaf397c3d624f159242ac5791a6` |
| `bench/bench-unlocked-66.json` | 5,211 | `f326349affa74b94ee831a54e0d3877f9648ccfb1267347a7fc15e02712f1d90` |
| `bench/bench-unlocked-68-319w.json` | 5,105 | `4203ea051743040c3ea66e0bb7c2498d8bfb7abc5595ea946a378a8750c9543d` |
| `bench/bench-unlocked-68.json` | 4,992 | `25661567359c5ec4fe24097171f0306b0181c42c03ee6542187cb049d1bb1f80` |
| `bench_sm.py` | 6,960 | `d844af79899c48ebfca39058004fd39dd75f3313aebb65b2fa836b09c64b1378` |
| `loader.log` | 72,516 | `8be88e853c2abce72cdbb22e706d291ab0a2f26717ca569e31d5248a65f6d2fa` |
| `ovr-race-stdout.txt` | 3,079 | `e5f65c6dabff6c55ce5a9e3346fd021c2976f7ace7284d95b29ef35c0ff4d60c` |
| `ssdiag-after-sm.txt` | 48,958 | `a52dadd2dc7ff3b2a194e8e4e5143f8ed544ab49d02a9acd6c11e7a49245c211` |
| `validate_sm-68sm.log` | 1,821 | `3b251fc3a8da6ba0c8d050843ae6198dbba4a139d7c46126ec0da12625de8fd3` |
| `validate_sm.py` | 10,646 | `5bf5513f6d4b0926735833e78d7f6e8a53e9bcbfe9060087d154ee4d0c79c682` |

## 关联

- AD103 OVR 现场：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)、[d358-2704-4080-ovr-2cut-1228](../d358-2704-4080-ovr-2cut-1228/README.md)、[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)
- 相关 issue：#390、#394（4070 Ti SUPER 2705 OVR）、#237（OVR 机制）、#401（B650/26H2）
