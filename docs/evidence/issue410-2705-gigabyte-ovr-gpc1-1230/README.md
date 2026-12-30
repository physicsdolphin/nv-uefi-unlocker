# Issue #410 — Gigabyte RTX 4070 Ti SUPER（AD103 `2705`，SUBSYS `1458:413C`）：rc6 SS + 同 boot OVR `GPC1.TPC0` 66→68 SM / 8448→8704 CUDA

来源：[Issue #410](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/410)（报告者 `fritolays`，2026-12-29T17:28:35Z 提交；归档日期 2026-12-30）

## 结论先行

- 报告者在 **Gigabyte RTX 4070 Ti SUPER 16 GB（AD103 A1 `10DE:2705`，SUBSYS `1458:413C`，VBIOS `95.03.45.40.0A`）** + Gigabyte X570 Aorus Master（BIOS F39d）/ Ryzen 9 5900X / Windows 11 22H2 `22621.4317` / 驱动 621.47 DCH LEGACY 上，用官方 **v2.3.0-rc6** 完成：
  - **Part 1（默认六写载荷，FEAT+XVE+RECONFIG 三 PLM 门）**：SS 速率解锁 + Quadro override 生效，读回 `FEAT_PLM 0x823804 0xffffff8f→0xffffffff`、`SS0 0x82381c 0x20413044→0x88888888`、`SS1 0x823820 0x2→0x8`、`READOUT_1 0x823818 0x00410080→0x00000000`、`QUADRO 0x823808 0x283→0x03900888`、`READOUT_0 0x823814 0x233→0x300`；`VERDICT [ada]: UNLOCKED`、canary intact；
  - **Part 2（同 boot `ssdiag 0.9.13 --ovr-race --sync-wpr --gpc 1 --select 10de:2705`）**：本卡唯一 plain `[REC]` 切口 `GPC1.TPC0` 被 OVR 取消（`GPC0.TPC0` fuse/OPT、`GPC2.TPC1 [DEF]` 保持关闭），**33→34 TPC / 66→68 SM / 8448→8704 CUDA cores / 264→272 TMU**；`RESULT=RACE-OK`；`ssdiag` 后读 `active=34/40 (MATCH)`、`[PASS] TPC scan: active=34/40 TPC = 68/80 SM`；PyTorch `multi_processor_count=68`；GPU-Z 截图显示 `8704 Unified Shaders / 96 ROPs / 272 TMUs / Resizable BAR Enabled`；设备状态 OK、无 Code 43。
  - 同一流程在驱动 **591.86** 也成功（621.47 与 591.86 双驱动数据点）。
- **性能/稳定性未测**：没有性能 A/B、没有 CUDA 数值校验/长稳/S3/S4；截图是唯一附件，完整 `loader.log`/race 文本/ssdiag 原始输出未附（只有正文内联读回数字）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `fritolays` |
| Issue | [#410](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/410)（2026-12-29，open；无预标注标签） |
| GPU | Gigabyte RTX 4070 Ti SUPER 16 GB，AD103 A1 `10DE:2705`，SUBSYS `1458:413C`，VBIOS `95.03.45.40.0A` |
| CPU / 主板 / BIOS | Ryzen 9 5900X / Gigabyte X570 Aorus Master r1.0 / BIOS F39d |
| OS / 驱动 | Windows 11 22H2 x64 `22621.4317`；NVIDIA 621.47 DCH LEGACY（同一过程也在 591.86 成功） |
| 显示 / 平台 | 单卡直连显示（卡带显示器）；Secure Boot/CSM 关；ReBAR enabled（BAR1 16,384 MiB） |
| 工具 | 官方 v2.3.0-rc6（默认六写 `v67-ad102-four-plm.bin`）；`ssdiag-x86_64-windows-0.9.13.exe` |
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

## 判读与限制

1. **`2705` 的新 SUBSYS/切口数据点**：此前 `2705` 的 Windows OVR 现场是 #237 评论 8149908866（MSI `1462:513e`，`GPC2.TPC0` 66→68 SM）与 #390（SUBSYS `18CE`，`GPC2.TPC0`）等；本机为 Gigabyte `1458:413C` 的 `GPC1.TPC0` plain RECONF，说明同 SKU 的切口位置逐卡不同。
2. **仅拓扑/驱动接受证据**：`ssdiag` 后读与 GPU-Z/PyTorch 指标支持 68 SM 的拓扑/驱动上报；**无计算正确性/数值校验、无持续负载、无游戏/LLM、无 S3/S4、无长稳**；`GPC0.TPC0`（OPT）与 `GPC2.TPC1`（DEF）不可由 OVR 回收。
3. **原始附件边界**：只有 GPU-Z 截图；无 `loader.log`、无 race 完整 stdout、无 ssdiag 原始文件；Part 1/Part 2 数字均为 issue 正文/截图。
4. **驱动版本**：621.47 DCH Legacy 与 591.86 双驱动均成功，但仅报告者单次描述，未做驱动 A/B 统计；rtd3 状态未说明。
5. **`--gpc 1` 显式指定**：本卡只有一个可回收 plain `[REC]`，报告者显式指定 GPC1；不是 `--all-rec` 自动选择，仍与 `--sync-wpr` 默认时序兼容。

## 附件与校验

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`gpuz-after-sm.gif`](gpuz-after-sm.gif) | GPU-Z 2.72.0 截图（582×827，GIF89a，原始字节） | `6983374acb9a661b5f43c54e9e59993fa6d145590aa6330c38b30004cc85c4f4` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — |

原始附件 URL：<https://github.com/user-attachments/assets/414e6008-4204-465b-9250-e2616f4058cf>（issue 正文内嵌；报告未给原文件名，alt 为 `gpuz-after-sm`）。

## 关联

- AD103 OVR 现场：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)、[d358-2704-4080-ovr-2cut-1228](../d358-2704-4080-ovr-2cut-1228/README.md)、[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)
- 相关 issue：#390、#394（4070 Ti SUPER 2705 OVR）、#237（OVR 机制）、#401（B650/26H2）
