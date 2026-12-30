# Issue #400 — RTX 3070 Laptop GPU（GA104M `10de:249d`）Intel NUC X15：`VERDICT UNLOCKED` 但 4 个 TPC 仍 `[OFF]`；`tpc_unlock=all-off` 命中 `DIE unknown (die_id=0x000)` / `ETpcEdit`（2026-12-29）

来源：[Issue #400](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/400)（报告者 `intel0753`，2026-12-29T13:59:34Z 提交；归档日期 2026-12-30）

## 结论先行

- **Intel Client Systems LAPKC71F（Intel NUC X15 笔记本套件）+ i7-11800H + 32 GB + Windows 11 26H2 `26300.10251`**，GPU 为 **RTX 3070 Laptop GPU（GA104M `10de:249d`，SUBSYS `30188086`，BDF `01:00.0`，VBIOS `94.04.43.00.8d`）**，驱动 `596.49` Legacy（`EnableGpuFirmware` unset），**无独显直连/MUX**，视频输出经 **Thunderbolt（走独显）**，U 盘启动、Secure Boot off。
- 用 **v2.3.0-rc6** 运行 loader，`tx.ini`（20 B）配置 `tpc_unlock = all-off`（`TPC-EDIT: ARMED ... auto=Some("all-off")`）：
  - **SS + Quadro 事务成功**：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x30107006 SS1=0x7` → `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x00000182) READOUT_0 0x823814=0x00000233->0x00000300`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x0 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；Windows 正常启动。
  - **TPC-EDIT 在 preflight 失败**：`TPC-EDIT: DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die` → `CHECK FAILED preflight: recognised TPC die (PMC_BOOT_0), BAR ready, required PLM gates open, FUSE_CTRL IDLE+CMD=0, FUSE_WDATA=0 (Preflight)` → `ETpcEdit - NOT retrying this session`；随后 emergency FLR verified、bridge BME restored、native-GOP 重建、`CHAIN-BOUNDARY` 交棒。
  - 系统内 **`ssdiag 0.9.12`**：`VERDICT [ampere]: UNLOCKED (override values live)`，但 `CAPABILITY (fuse-domain): SM enabled=40 die-full=48 delta=8 [20 TPC on, 4 off; STATUS bit set = TPC fused off; SS unlock does not add SMs]`；`TPC die: GA104 (PMC_BOOT_0=0xb74000a1 die=0xb74; 6 GPC × 4 TPC × 2 SM = 24 TPC / 48 SM)`；矩阵 `GPC0–GPC3` 的 `TPC0` 均 `[OFF]`、`GPC4/5` 全开，**20/24 TPC = 40/48 SM**；`STATUS=[0x31,0x31,0x31,0x31,0x30,0x30]`、`OPT=[1,1,1,1,0,0]`、`DEFECTIVE/DISABLE_CP/RECONF/OVR` 全 0；`cuts: 4 fuse/OFF (yellow), 0 RECONF, 0 DEF`；`[PASS] ReBAR ... 8192 MiB`。
  - **`CANARY: 0/0 with an OPEN gate - most likely the loader never armed it ... NOT a reset`**：loader 日志 `HANDOFF-OUT ... canary=cleared(0x00000000/0x00000000)`，且该日志没有 `CANARY-PRE`/`CANARY-SET` 行；不能把它读成复位——SS0/SS1/Quadro 实际存活到系统内。
- **根因（两件事叠加）**：
  1. **GA104 die 未被 loader 的 TPC-EDIT die 表收录**：`loader/src/cmp_fuse_core.rs:2372-2374` 的 `GA10X_TPC_LAYOUTS` 只有 `GA102`（`die_id: 0xB72`）；`tpc_die_layout()`（同文件 2376–2388 行）从 `PMC_BOOT_0` 取 `(boot0 >> 20) & 0xfff`，GA104 的 `0xb74000a1` 得到 `0xb74`，查表失败返回 `None`。`TpcEditReport::new()`（约 3231 行）默认 `die_name="unknown", die_id=0`，所以日志打印 `DIE unknown (die_id=0x000)`（没有打印真实 `0xb74`），`run_tpc_edit`/`execute_tpc_edit`（约 3880/4745 行）在 preflight 返回 `TpcEditError::Preflight`，上层记为 `ETpcEdit`。代码注释明确“other GA10x dies stay refused until mapped”；这是有意的未映射状态，但错误信息对用户误导。
  2. **`auto=all-off` 在 GA10x 上也不受支持，且 4 个 OFF TPC 是 OPT/fuse 而非 RECONF**：`docs/tx-ini.md` 225–256 行写明 GA102 实验臂仅支持显式 `tpc_unlock/tpc_lock`，**不支持自动模式与 `gpc_unlock`**；即便 GA104 被映射，`all-off` 也会被零写拒绝。更根本地，`OPT=[1,1,1,1,0,0]`、`RECONF=0`，GA10x 的 `SECURE_FUSE_RESENSE_DISABLE(0x821058)=1` 拒绝 heavy-secure 清除（见 [issue404](../issue404-ga10x-resense-blocked-1229/README.md)），所以 Opt cut 不能像 Ada 的 plain RECONF 那样走 OVR；OVR 仅 Ada 有。
- **对“显示解锁但无效果”的解释**：`VERDICT [ampere]: UNLOCKED (override values live)` 判的是 **SS/Quadro 覆盖值存活**（解除 Tensor 核 FP16/BF16/TF32·FP32 累加的出厂半速钳制），**不是 SM 数量增加**；`ssdiag` 自己打印 `SS unlock does not add SMs`，且矩阵明确 4 个 `[OFF]` 是全 0 的 `OPT` cut、`RECONF=0`，不在 OVR 可回收范围。`tpc_unlock=all-off` 没有执行（GA104 die 不支持 + auto 被拒），也没有改变 40 SM 拓扑。若负载是量化 LLM/带宽受限，Tensor 速率解锁的端到端收益可能接近 0（FAQ `#quant`/`#gain`）；建议用同 boot 的 FP16/BF16→FP32acc GEMM 对照确认门确实生效，再区分“门没开”与“负载不在门内”。
- **平台注意**：机器无独显直连，Thunderbolt 输出走独显（少见的 dGPU 出线形态）；本次 SS/Quadro 活过 Windows 绑定，`CANARY` 未武装（不是复位）。若后续出现回锁，按 FAQ `#relock-winrtd3` 检查 `EnableRuntimePowerManagement=0`（本机 `ssdiag` 显示该键 absent，运行期 D3 允许）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `intel0753` |
| Issue | [#400](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/400)（open） |
| 机型/平台 | Intel(R) Client Systems LAPKC71F（Intel NUC X15 笔记本套件，BIOS `KCTGL357.0051.2024.1218.1352`，2024-12-18）+ Intel i7-11800H（8C/16T）+ 32 GB（2×16 GB DDR4-3200）+ Win11 26H2 `26300.10251` |
| GPU | NVIDIA GeForce RTX 3070 Laptop GPU，GA104M `10de:249d`，SUBSYS `30188086`，BDF `01:00.0`，VBIOS `94.04.43.00.8d`，`PMC_BOOT_0=0xb74000a1` |
| 驱动/电源 | NVIDIA `32.0.15.9649`（596.49，2026-05-05）LEGACY；`EnableRuntimePowerManagement` absent（运行期 D3 允许）；power mapping S0→D0 S3/S4/S5→D3；caps `0x0000001b` |
| 显示形态 | 无独显直连/MUX；视频输出经 Thunderbolt 扩展坞（该机 Thunderbolt 走独显）；iGPU Intel UHD 也枚举 |
| 工具 | v2.3.0-rc6；`tx.ini` 20 B（`tpc_unlock = all-off`）；payload `v67-ga102-four-plm.bin` 64000 B `fnv1a32=0x0fe485ba`（钉版）；U 盘启动（SanDisk Ultra Fit 28.6 GB），Secure Boot OFF；`ssdiag 0.9.12` |

## loader.log 关键行

- `TX-ROOT-DIR: tx.ini size=20`；`TPC-EDIT: ARMED for 10de:249d: auto=Some("all-off") unlock=[0x0...] ...`；`TX: device 10de:249d -> asset family 'ga102'`；`TX: payload fnv1a32=0x0fe485ba matches the pinned image (ga102)`。
- `TX: Quadro override enabled ...`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x00000182) READOUT_0 0x823814=0x00000233->0x00000300`。
- `TPC-EDIT: DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die`；`PLAN auto=none requested_unlock=[0x0...]`；`GPC-LEVEL DISABLE before=0x0 ... touched=false`；`STATUS before=[0x0...]`（die 未知导致全为 0 读取）；`CHECK FAILED preflight: recognised TPC die (PMC_BOOT_0), BAR ready, required PLM gates open, FUSE_CTRL IDLE+CMD=0, FUSE_WDATA=0 (Preflight)`；`TX: stock signature restored (TPC-EDIT failure unwind)`；`TX: transaction failed: ETpcEdit - NOT retrying this session`。
- `FLR: VERIFIED cmd=0x0003 devsta=0x0000 ... wpr2=0x1ffffe00/0x0`；`TX: emergency FLR readback VERIFIED`；`TX: bridge BME restored after the failure FLR`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x0 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=cleared(0x00000000/0x00000000) ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。
- 日志中无 `CANARY-PRE`/`CANARY-SET` 行；`ssdiag` 的 `CANARY: 0/0 with an OPEN gate` 注释与之一致。

## ssdiag 关键行（0.9.12，同 boot）

- `VERDICT [ampere]: UNLOCKED (override values live)`；`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`；`QUADRO 0x00823808=0x03900888 [smooth=QUADRO ...] READOUT_0 0x00823814=0x00000300`。
- `TPC die: GA104 (PMC_BOOT_0=0xb74000a1 die=0xb74; 6 GPC x 4 TPC x 2 SM = 24 TPC / 48 SM full die)`；`STATUS=[0x00000031,0x00000031,0x00000031,0x00000031,0x00000030,0x00000030]`；`OPT=[1,1,1,1,0,0]`；`CTRL=[0,...]`；`DEFECTIVE=[0,...]`；`DISABLE_CP=[0,...]`；`RECONF=[0,...]`；`OVR=[0,...]`；`OPT_GPC_DISABLE=0x0`、`OPT_GPC_DEFECTIVE=0x0`。
- 矩阵：`GPC0 TPC0 [OFF] / GPC1 TPC0 [OFF] / GPC2 TPC0 [OFF] / GPC3 TPC0 [OFF]`，其余 `[ON]`；`total: 20/24 TPC active = 40/48 SM`；`cuts: 4 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF`；`[PASS] TPC scan: active=20/24 TPC = 40/48 SM`；`CAPABILITY (fuse-domain): SM enabled=40 die-full=48 delta=8 [20 TPC on, 4 off; STATUS bit set = TPC fused off; SS unlock does not add SMs]`。
- `CANARY: 0/0 with an OPEN gate - most likely the loader never armed it (\tx-no-canary.txt / arm-skipped run), NOT a reset; check the loader log's CANARY lines`；`[PASS] ReBAR: BAR1 base=0x6000000000 aperture=8192 MiB live_idx=13`。

## 判读与边界

1. **这是“支持范围/报错信息”问题，不是 SS 解锁失败**：SS+Quadro 确实进了 Windows 并存活；`UNLOCKED` 的语义是覆盖值 live，不是 SM 解锁。用户期待的 4 个 `[OFF]` TPC → 48 SM 在当前 main 上没有路径：GA104 die 未映射（`GA10X_TPC_LAYOUTS` 仅 GA102）+ GA10x 自动模式不支持 + `0x821058=1` 阻断 OPT re-sense。
2. **日志可改进点**：`TpcEditReport::new()` 默认 `die_id=0`，即使已从 `PMC_BOOT_0` 算出 `0xb74`，错误行仍打印 `DIE unknown (die_id=0x000)`，容易误导成“完全没读到芯片”；应在 die 查表失败时打印实际 `PMC_BOOT_0`/`die_id` 并明确 `unsupported TPC die (GA10x TPC-EDIT maps GA102 only)`。同时，`tpc_unlock=all-off` 在 GA10x 上应在 SS 事务前零写拒绝（像 Ada AD107 的 `UnlockUnsupported`）。
3. **非回锁**：`CANARY 0/0` 是因为本轮 loader 未武装 canary（无 CANARY-SET 行），不是复位；SS/Quadro live 与 `ssdiag` 的 `CANARY` 注释一致。无独显直连/Thunderbolt 出线本次未导致回锁。
4. **未测**：性能 A/B、长稳、S3/S4、重复冷启；报告者未提供 `GPC` 层的 `gpc_unlock` 配置（仅有 `tpc_unlock=all-off`）；tx.ini 原文未贴（仅大小 20 B 与 ARMED 行可推知）。
5. **与 #404 的关系**：即使将 GA104 加入 die 表，`CaldurG` 的 GA104 三轮实验也证明 `0x821058=1` 会拒绝所有 OPT 清写（见 [issue404](../issue404-ga10x-resense-blocked-1229/README.md)）；因此不能把 #400 的期望当作“只需补 die 表即可”。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`loader.log`](loader.log) | 报告者附件：v2.3.0-rc6 完整 loader.log（614 行） | 66593 | `bf180b53e820e77c9ec1e85d0af211a33a0a96141437889206c5a5dc77efa011` |
| [`ssdiag.txt`](ssdiag.txt) | 报告者附件：同 boot `ssdiag 0.9.12` 完整输出（699 行） | 56390 | `cbcf99efe88178fbcf66319d8e9137982c41bc02fc0f994e5acb15ef96d1b553` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上两文件 SHA-256 清单 | — | — |

原始附件链接：[loader.log](https://github.com/user-attachments/files/36969788/loader.log)、[ssdiag.txt](https://github.com/user-attachments/files/36969743/ssdiag.txt)。

公开 issue 正文已含磁盘/分区 GUID 与 PnP 实例信息；本档保留原始字节，未进一步脱敏。日志中未见姓名/邮箱等明显 PII；如需要更严格脱敏请在发布前处理。

## 关联

- 同根因的 GA104 报告：[#395](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/395)（无附件/未建独立证据目录；见 `.issue-triage-1230/agent1/report.md`）
- GA10x `ResenseBlocked` 负证据：[issue404-ga10x-resense-blocked-1229](../issue404-ga10x-resense-blocked-1229/README.md)
- 代码位置：`loader/src/cmp_fuse_core.rs:2372-2388`（GA102-only layout / `tpc_die_layout`）、`cmp_fuse_core.rs:3231`（default report）、`cmp_fuse_core.rs:3880`/`4745`（preflight）、`cmp_fuse_host.rs:738`（`DIE ...` 日志）；`docs/tx-ini.md:225-256`
- 无提升判据：`docs/faq.md` `#gain`、`#quant`、`#relock-winrtd3`
