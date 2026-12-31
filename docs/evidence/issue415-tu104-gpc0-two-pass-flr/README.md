# Issue #415 — TU104 RTX 2060 `10de:1e89`：两段式 PCIe FLR 复活整组禁用 GPC0（30 → 44 SM）

来源：[issue #415](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/415)（2026-12-29 报，报告者 `Tamat21`）
外部证据仓库：[Tamat21/tu104-gpc0-software-unlock](https://github.com/Tamat21/tu104-gpc0-software-unlock)（GPL-2.0；patch 基准 `physicsdolphin/nv-uefi-unlocker@2b2b841`）
归档日期：2026-12-30

## 结论先行

- 报告者在 **Palit GeForce RTX 2060 GamingPro OC 6 GB**（TU104-150-A1，`10DE:1E89`，VBIOS `90.04.63.00.F7`，ASRock B460M Pro4 + i3-10105F，Win11 25H2，驱动 621.47）上，用 **UEFI 预驱动阶段 + 两段式 PCIe FLR** 把原厂整组禁用的 **GPC0** 易失复活：
  - **30 SM / 1,920 CUDA / 5/6 GPC** → **44 SM / 2,816 CUDA / 6/6 GPC**（+46.7%，超过 RTX 2070 SUPER 的 40 SM）；
  - `STAT_GPC 0x1 → 0x0`、`RING_ENUM_GPC 5 → 6`、`GR_TOPO 0x06030005 → 0x06030006`、`PPRIV_GPC5 0xbadf2025 → 0x00000000`、`THERM_206F0 0x3e → 0x3f`、`THERM_206E4 0xc98 → 0xe48`；
  - 工厂 `[DEF]` 的 `GPC4.TPC0` 与 `GPC5.TPC1` 保持关闭，只回收 22/22 健康 TPC；单独强开这两个 DEF TPC 的 46/48 SM 测试分别 5–6 s 崩（`nvlddmkm #153`）或 15 s 5,224 错误，故 **44 SM 是该卡健康上限**；
  - WMMA FP16→FP32 29.76 → **77.83 TFLOPS**（2.62×）；Superposition 1080p Medium 14,912 → 17,494（44 SM stock）/18,889（OC PL115%）；OCCT 3D Adaptive Extreme 04:27 @218.5 W，0 errors。
- **100% 易失**：`FUSE_WDATA (0x2100c)` 从未写、`CMD_WRITE` 从未发、VBIOS 未改；**完整断电 ~5 s** 后回 30 SM；热重启会保留 `EN_SW_OVERRIDE`。所有成功判据均为读回 + Windows 内 CUDA/ssdiag/benchmark 复核。

## 机制（对既有认知的修正）

1. **FLR 后保留的不是“Row-0/1 re-sense 状态”本身，而是软件覆盖态**：
   - `EN_SW_OVERRIDE (0x21040)` 在 FLR 前后均为 `0x1`；
   - 全部 fuse-shadow 覆盖值跨 FLR 保留：`STAT_GPC=0x0`、`OPT_GPC=0x0`、`STAT_PES0=0x4`、`OPT_PES0=0x0`、`PTOP_FS=0x1d`、`STAT_TPC0..5=[0x30,0x30,0x30,0x30,0x31,0x32]`；
   - 因此 Pass 1 的 Row-0/1 re-sense + `EN_SW_OVERRIDE=1` + shadow 改写只需做一次。
2. **FLR 让 VBIOS GFW/DevInit 重新执行**：DevInit 读取已覆盖的 fuse shadow，重新枚举/上电 6-GPC 拓扑并锁存 `RING_ENUM_GPC` / `GR_TOPO` / `PPRIV` / `THERM` / `GR_UNIT`。这解释了此前“主题拓扑字在 EFI 阶段无写入口”的负结果——**原地写 `GR_TOPO` / `RING_ENUM_GPC` 和 PRI ring 命令确实无效，但 FLR 后的 DevInit 重算可以刷新它们**。
3. **Turing 的 `FEAT_PLM` / `SS0` / `SS1` 确实会被 FLR 清掉**：POST-FLR 读回 `RING_PLM=0xffffff8f`、`SS0=0x0`、`SS1=0x0`。所以需要 **Pass 2 第二次点火**：
   - 重新置位 PCI BME（`cmd 0x0003 → 0x0007`）；
   - 重新 FWSEC 点火（`WPR2_HI=0` → WPR2 重建，`WPR2 lo=0x17fe000 hi=0x17fee00`）；
   - 重新挂载并点火 Booter（同 V67 载荷）→ `FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`；
   - 恢复原厂签名后交棒。此后 `TX-tu10x` 的 “FLR skipped” 分支不再执行第二次 reset。
4. **不要手写 PLM 保护的 `THERM_206F0`**：报告者实测手写会触发 `RING_INTR0=0x100`；让 FLR 后的 DevInit 自动更新 `0x3e→0x3f` 与 `THERM_206E4 0xc98→0xe48`，`INTR=0`。
5. **不要跨 `STAT_GPC` / `RING_ENUM_GPC` 失配读 `GR_UNIT0..5`**：在 fuse 改写后、FLR 前 `STAT_GPC=0` 而 `RING_ENUM_GPC=5` 时读 `GR_UNIT0..5` 会让 PRI ring 卡死报 `0xbad00100`。POST-FLR 则全部 `GR_UNIT0..5=0xbadf1200`（PGRAPH 复位态，预 OS 正常；不是 `0xbadf2025` 的未连接）。

## 关键寄存器变化（sanitized log 摘录）

| 寄存器 | PRE（冷启） | AFTER-FUSE（Pass 1） | POST-FLR | POST-PASS2 |
|---|---|---|---|---|
| `EN_SW_OVERRIDE (0x21040)` | `0x1` | `0x1` | `0x1` | `0x1` |
| `STAT_GPC` / `OPT_GPC` | `0x1` / `0x1` | `0x0` / `0x0` | `0x0` / `0x0` | `0x0` / `0x0` |
| `STAT_PES0` / `OPT_PES0` | `0x7` / `0x3` | `0x4` / `0x0` | `0x4` / `0x0` | `0x4` / `0x0` |
| `PTOP_FS (0x22470)` | `0x3f` | `0x1d` | `0x1d` | `0x1d` |
| `THERM_206F0 / THERM_206E4` | `0x3e` / `0xc98` | `0x3e` / `0xc98` | `0x3f` / `0xe48` | `0x3f` / `0xe48` |
| `RING_ENUM_GPC (0x120078)` | `0x5` | `0x5` | `0x6` | `0x6` |
| `GR_TOPO (0x409604)` | `0x06030005` | `0x06030005` | `0x06030006` | `0x06030006` |
| `PPRIV_GPC5 (0x12a800)` | `0xbadf2025` | `0xbadf2025` | `0x00000000` | `0x00000000` |
| `STAT_TPC0..5` | `[3f,31,31,31,31,32]` | `[30,30,30,30,31,32]` | `[30,30,30,30,31,32]` | `[30,30,30,30,31,32]` |
| `SS0 / SS1` | `0x88888888 / 0x8` | `0x88888888 / 0x8` | `0x0 / 0x0` | `0x88888888 / 0x8` |
| `PDISP / INTR` | `0xc5700400 / 0x0` | 同 | 同 | 同 |

Pass 1 核心编辑（`src/exp_gpc0.rs`）：
- Row-0/1 re-sense：`DEBUGCTRL |= 0x20` → `FUSE_CTRL=3` → 轮询 IDLE → 恢复 `DEBUGCTRL`；`EN_SW_OVERRIDE=1`；恢复 960-shadow 中所有非目标影子（`SHADOWS restored=10`），检查 `OPT_PRIV_SEC_EN=1`、`OPT_GSP_DEBUG_DIS=1`；
- 清 `OPT_GPC_DISABLE & ~1`、`CTRL_OPT_GPC & ~1`、`OPT_PES_GPC0_DIS & ~0x3`、`CTRL_OPT_PES_GPC0 & ~0x3`；
- 按 `TPC_EDIT_DEFECTIVE | TPC_EDIT_DISABLE_CP` 的 keep-mask 清 GPC0..5 的健康 TPC 位（`GPC0..5 def masks=[0,0,0,0,1,2]`）；保留 DEF/CP；
- 恢复原厂签名 → FLR → 读回 6-GPC 拓扑 → Pass 2。

## 重要边界与未决

- **单卡 n=1**：仅 `10de:1e89` TU104-150-A1 一张；TU102/TU106 的 `die_id` 分支（`0x162`/`0x166`）只是代码路径，**未在真机验证**；TU104 其他整 GPC 禁用位（非 GPC0）需要改 mask/偏移，也未验证。
- **GPC0 硬编码**：外部 patch 的 `exp_gpc0.rs` 固定目标 `GPC0`（`OPT_GPC_DISABLE & ~1`、`OPT_PES_GPC0_DIS`、`GR_GPC5_UNIT` 等）；不只是“改个常量”，需要按目标 GPC 重新推导 PES 字段/GR 索引并验证。主线移植应做成通用 `GPCx`，不能照抄常量。
- **PES 覆写**：报告者清 `OPT_PES_GPC0` / `CTRL_OPT_PES_GPC0` 低 2 位后 `STAT_PES0 0x7→0x4`；TU104 4 TPC/GPC 只实现 2 PES。TU102/TU106（6 TPC/GPC，3 PES）的字段宽度/位置是推导，需真机读回确认。
- **未解释的日志**：`PX BAR_GPC5` 仍 `0xbadf1201`（报告者未把它作为判据）；`GR_UNIT0..5` 全部 `0xbadf1200` 是预 OS PGRAPH IN_RESET，应等 OS 驱动起来后由 `%smid`/ssdiag 验证。GPU-Z 2.72.0 在该卡只统计 GPC1..5 的 TPC（显示 2304 CUDA/144 TMU），而 nvapi64/nvcuda/ssdiag/DX/3D 都报 44 SM/2816 CUDA/176 TMU——这是 GPU-Z 读法怪癖，不是硬件缺 GPC0。
- **T10 不适用**：`docs/evidence/tu102-t10-gpc0-topology-1225` 的 T10 卡 `PCIe DEVCAP bit28=0`（不支持 FLR），无法走该路径。支持 FLR 的 TU102/TU106 卡才是候选；先读 `STATUS_OPT_GPC` 确认是否存在整 GPC 禁用位。
- **RTX 2070（TU106 满 die 36 SM）没有整 GPC 可回收**；该方法是给有整 GPC 禁用位的 Turing 卡（如 2060 KO TU104-150、T10 以外的整 GPC 禁用卡）用的，不改变 full-die 或仅 TPC 缺口卡的标准 `tpc_unlock` 流程。
- **GA10x/Ada/Blackwell 不适用**：GA10x 的 `SECURE_FUSE_RESENSE_DISABLE (0x821058)=1` 阻断 Row-0/1 re-sense；Ada/Blackwell 架构不同。
- **S3 风险**：这是易失拓扑刷新；S3 热唤醒不经过 loader/UEFI，GPU 按熔丝回原拓扑而驱动记录 44 SM ↔ 原 30 SM 失配（同族 #359 的 `tpc_unlock` S3 `0x133` 机制）。应使用 S4（经 loader 重放）或冷启；不能依赖 S3。
- **S3/S4、长稳**：仅 OCCT 3D Adaptive 04:27 @218.5 W、Superposition 和 CUDA %smid（44 个 0..43）验证；无长时 soak/游戏/AI 负载；报告者标为 experimental、自担 VRM/功耗风险（PL 115% 已到 218.5 W，单 8-pin + PCIe 225 W 上限附近）。
- **patch 基准**：`patches/tu104-gpc0-flr.patch` 对齐 `2b2b841`（2026-12-29 提交），当前主线 HEAD 已在其后（含 `gpc_unlock`/`ring_enum`/TU11x 标准流/RU 等）；patch 无法直接合并，且其 `exp_gpc0.rs` 是独立复制而非复用 `cmp_fuse_core` 的 TPC/GPC 框架。主线集成需用核心层改写 + tx 两段式 FLR + sim 测试，而不是照搬 patch。
- **资产**：外部仓库不包含 NVIDIA 专有固件；用主线 `make-usbroot` 默认 all-gates `v67-tu10x-four-plm.bin` 64000 B 即可（`fnv1a32=0xa3e49685` / SHA-256 `91065d95…`），不需要自定义 doors328 载荷。本档只归档 sanitized log + 本 README；patch/源码/证据 JSON/截图见外部仓库，SHA-256 见下。

## 归档文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`flr_run3_loader.sanitized.log`](flr_run3_loader.sanitized.log) | 完整 UEFI loader 日志（700 行，脱敏） | `4c8a9a86727b0f423a0ed3e6ae7f91cfe07b2d9d4edd84db394e6783bb461945` |
| （外部）`src/exp_gpc0.rs` | 独立两段式 FLR 模块（694 行） | `1ccbeef9347036b79a7774113967372818627323e6be37e29ce2f99f002f0bb2` |
| （外部）`patches/tu104-gpc0-flr.patch` | 相对 `2b2b841` 的 patch（780 行） | `bee43dc033efd1894ac5ed69c839eb3d391414b68de0d764aa09e0333acb4c1c` |
| （外部）`README.md` | 报告者 README（244 行） | `96e3af076115d491abee72c774f2c889b3bc6b25cf2afd08efaa0a63f29abd81` |

## 对既有文档结论的修正

- `docs/evidence/tu102-t10-gpc0-topology-1225/README.md`：原地写拓扑/ring 命令/P2 L3 直写的负结果仍成立；但“EFI 预驱动阶段无法让整 GPC 加入拓扑”需限定为**未走两段式 FLR**。FLR 会触发 DevInit 重算并刷新拓扑（TU104 已证实）；T10 自身因无 FLR 仍不可行。
- `docs/turing-tpc-unlock-matrix.md` / `docs/cmp-fuse-shadow.md`：整 GPC 禁用行的“当前路径无法恢复/不可补回”改为“原地路径不可恢复；支持 FLR 的 Turing 卡可走两段式 FLR（TU104 首证；TU102/TU106 待逐卡验证）”。TU104 2060 KO 30→44 SM 的单卡样本另见本档。
- 主线 `gpc_unlock` / `ring_enum`：`ring_enum` 的原地 PRI 命令被证明无效（与 #415 的 T10 旧负结果一致）；主线需要把 `gpc_unlock` 的拓扑验收从“原地核对”改为“编辑 → FLR → 复核（+ TU10x Pass 2 点火）”。

## 主线集成（2026-12-30，当前工作树）

- `cmp_fuse_core`：`gpc_unlock` 通用 `GPCx` 选择，清 GPC 级 `OPT/CP/DEF/CTRL` +
  目标 GPC 的 PES 影子（`OPT_PES_DISABLE/CP`、`CTRL_OPT_PES_GPCx`；字段宽度按
  TPC 几何推导 `tpcs_per_gpc/2` clamp 1..3，保留 `DEF|CP`）；无 `ring_enum` 时
  stale 拓扑不再 `RingCountStale`，而是 Ok + `topology_refresh_pending=true`
  （仍执行 `GpcWithoutTpc` 守卫）；失败回滚覆盖 GPC/PES/TPC 影子。
- 防 PRI ring 卡死：`GR_GPC_UNIT` 只在 `STATUS_OPT_GPC` / `GR_TOPO` /
  `RING_ENUM_GPC` 一致时读取；读回路径与 post-FLR 复核均遵守 #415 的
  `GR_UNIT` 跨失配读取限制（`0xbad00100`）。
- TU10x (`tx.rs`)：`TPC-EDIT` pending → 原厂签名复原 → PCIe FLR（保留
  `EN_SW_OVERRIDE`/shadow，DevInit 重锁拓扑）→ post-FLR 复核
  `EN_SW/STAT_GPC/OPT/CTRL/STATUS_TPC/PES/GR_TOPO/RING_ENUM_GPC` + 最后
  `GR_GPC_UNIT`（接受 `0xbadf1200`，拒绝 `0xbadf2025`）→ Pass 2（BME 重臂、
  FWSEC 重点火、fresh DMA、Booter/V67 点火、verify、SS0/SS1、原厂签名复原、
  Quadro 重放）→ 跳过后续 “FLR skipped” 分支。复核或 Pass 2 失败：在 Pass 2
  重开 PLM 门后恢复 pre-edit GPC/PES/TPC shadow → 纠正 FLR → 复核回原活动 GPC
  数 → 返回失败（主线通用 unwind 仍会再发一次 emergency FLR）。
- TU11x (`tu11x` 标准四门流)：无需 Pass 2；其 clean post-Gen3 FLR +
  `post_flr_verify` 后复核 `GR_TOPO`/`RING_ENUM_GPC`/shadow/PES 拓扑，失败则
  恢复 pre-edit shadow + 纠正 FLR + `post_flr_verify` 并返回失败。16 系
  `gpc_unlock` + `tpc_unlock` 与 `tpc_unlock` 共用同一解析/编辑核心。
- `sim/tests/cmp_fuse.rs`：更新 stale 拓扑语义测试，新增 PES 清除/保留 DEF、
  PES+GPC+TPC 失败回滚、`turing_post_flr_check` 正向与逐项 mismatch 拒绝
  （含 `GR_GPC_UNIT` sentinel 判定）测试；`cargo test -p sim` 全绿。
- 真机负控（2026-12-30，本机 RTX 2070 TU106 `10de:1f07` 满血 die）：
  `\tx-gpc-two-pass-nc.txt` 零目标 shadow 写跑通完整 FLR + post-FLR 复核 +
  Pass 2 + ReBAR 寄存器回写/Quadro 重放 + 链载，拓扑保持 3 GPC / 18 TPC / 36 SM；
  FLR 保留 `EN_SW=0x1`/`STAT_GPC=0x38` 等 shadow，DevInit 重锁
  `GR_TOPO=0x08040003`/`RING_ENUM_GPC=0x3`，Pass 2 恢复 FEAT/SS。
  证据见 `docs/evidence/tu106-1f07-two-pass-nc-20261230/`。
- 限制不变：TU102/TU106/TU116/TU117 的 `gpc_unlock` 路径尚无真机样本；
  TU104 仅 #415 单卡 n=1；上述 TU106 负控只验证两段式机制，不验证整 GPC
  真实解锁；主线改动需按 §6 门控在真机验证后另行归档日志。
## 报告者 patch 审阅（2026-12-30，`Tamat21/tu104-gpc0-software-unlock`）

审阅对象：`patches/tu104-gpc0-flr.patch`（780 行，相对 `2b2b841`）与
`src/exp_gpc0.rs`（694 行，GPL-2.0）。其核心贡献（Pass 1 改 shadow → 原厂
签名复原 → PCIe FLR → post-FLR 读回 → Pass 2 重新 FWSEC/Booter → 交棒）与
issue 的寄存器表自洽，主线已按行为独立实现并泛化，未复制其代码/资产。

采纳的设计要点：
- FLR 前恢复原厂签名；FLR 后重新 BME、按需重点火 FWSEC、使用全新 DMA
  缓冲区重建 WprMeta/radix/boot 并重新点火 Booter；Pass 2 后恢复原厂签名。
- 不写 PLM 保护的 `THERM_206F0`，让 DevInit 跨 FLR 自然更新；
- 在 `STATUS_OPT_GPC` 与 `RING_ENUM_GPC` 失配时不读 `GR_UNIT0..5`，避免
  `0xbad00100` PRI ring 卡死；
- 失败路径回滚 GPC/PES/TPC shadow 后再 FLR，禁止同会话重试。

主线补齐/修正的边界（patch 原实现的风险点）：
1. **PES 掩码按几何推导**：patch 硬编码清低 2 位（`& !0x3`），对 TU104
   4 TPC/GPC（2 PES）正确；TU102/TU106 6 TPC/GPC 为 3 PES，需清 `0x7`。
2. **回滚不完整且返回成功**：patch 在 `SURVIVED-RESET-BUT-NOT-AWAKE` 分支只
   恢复 GPC0 的 TPC `OPT/CTRL`，但它已把 GPC0..5 的健康 TPC 位全清；且恢复
   后 `return Ok(())`。主线保存并恢复全部 GPC/PES/TPC shadow，失败返回错误。
3. **Pass 2 失败仍可能判成功**：patch 的 `gpc0_is_awake` 在 `pass2_ok=false`
   时仍会被检查并可能返回 `Ok`；且 awake 判定只查部分状态字，未逐一核对
   shadow/PES/TPC。主线要求 `post_flr` 与 `pass2` 均成功，并逐项核对。
4. **POST-FLR 的 `log_snap` 跨失配读全部 GR_UNIT**：未成功时 `STAT_GPC` 与
   `RING_ENUM_GPC` 可能不一致，POST-FLR/POST-PASS2 的 `log_snap` 仍读
   `GR_UNIT0..5`，有 `0xbad00100` 风险；主线只在拓扑一致时读取。
5. **硬编码 GPC0 / 仅 TU102/104/106**：主线做通用 `GPCx`，并覆盖 TU116/TU117
   的标准 TU11x clean post-Gen3 FLR 路径；TU10x 另补 ReBAR 相关寄存器在 Pass 2
   后的回写与 Quadro 重放、selector 写失败检查。

## v2.3.0-rc7 Official Mainline Field Validation (2026-12-30)

Live cold-boot field validation of the official unmodified **`v2.3.0-rc7`** release on the same retail **Palit GeForce RTX 2060 GamingPro OC 6 GB** (`TU104-150-A1`, `10de:1e89`, VBIOS `90.04.63.00.F7`, `PCIe DEVCAP = 0x112c8de1` `FLReset+`, ASRock B460M Pro4 `P1.60` + `NvStrapsReBar` 8 GiB, Windows 11 25H2 `26200.9974`, NVIDIA `621.47` Legacy CPU-RM):

- **Verified official binaries (`SHA256SUMS.2.3.0-rc7`):**
  - `BOOTX64.EFI.2.3.0-rc7`: `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`
  - `v67-tu10x-four-plm.bin` (`all-gates` 12-write via `assets-x86_64-windows.exe generate-tu10x --golden all-gates`): `91065d9543d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123`
  - `ssdiag-x86_64-windows-0.9.14.exe`: `28173cceedc35a68b2794d0096aad07b82b058e2dc90e999d8de49c0429a7c0c`
- **Config (`tx.ini`):** `i_know_what_i_am_doing = 5`, `gpc_unlock = all-off`, `tpc_unlock = all-off`, `output = normal`, `preserve_log = true` (tested from full cold power-off via dedicated FAT32 USB stick chaining directly to `\EFI\Microsoft\Boot\bootmgfw.efi`).
- **EFI readback (`rc7_official_loader.sanitized.log`):**
  - `gpc_unlock = all-off` auto-resolved `GPC0` (`resolved=[true,false,false,false,false,false,false]`); orthogonal `tpc_unlock = all-off` resolved `[0xf,0x1,0x1,0x1,0x0,0x0,0x0]` (`15 -> 22 TPC`, `30 -> 44 SM`, both factory `[DEF]` TPCs `GPC4.TPC0` and `GPC5.TPC1` protected).
  - `POST-FLR-TU10X`: `EN_SW=0x1`, `STAT_GPC=0x0`, `OPT_GPC=0x0`, `GR_TOPO=0x6030006`, `RING_ENUM_GPC=0x6`, `PES_OPT=0x0`, `PES_STATUS=[0x4,0x4,0x4,0x4,0x4,0x4,0x0]`, `GR_GPC_UNIT[5]@0x52a608=0xbadf1200 (present=true)`.
  - `TU10X-PASS2`: BME `0x0003 -> 0x0007`, FWSEC `WPR2 UP` in `3 ms`, `FEAT_PLM=0xffffffff`, `SS0=0x88888888`, `SS1=0x8`, all 8 PLM gates `0xffffffff`, `QUADRO=0x03900888` (`READOUT_0=0x000003c0`, `ok=true`), `CANARY=intact(0x0164c0de/0x0165cafe)`, `NATIVE-GOP 1920x1080` complete.
- **Windows readback (`rc7_official_ssdiag_0.9.14.sanitized.txt`) & live compute verification:**
  - `ssdiag 0.9.14`: `VERDICT [turing]: UNLOCKED`, `CANARY: intact + SS live`, `TOPO CHECK` consistent, `22/24 TPC active = 44/48 SM`, `STAT_GPC=0x0`, `ReBAR 8192 MiB (live_idx=13)`.
  - `ssdiag` gate readback: `7/8 OPEN, 1 UNREADABLE`, `XP3G_PLM0=0xbadf1100 [UNREADABLE:UNDECODED]`. `badf1100` is OS-readback poison, not a closed gate; the EFI handoff readback above confirms all 8 gates `0xffffffff`.
  - `GPU-Z 2.72.0`: `2816 Unified` / `48 / 176` ROPs/TMUs / `Resizable BAR Enabled`.
  - CUDA (`nvcuda.dll`): `44 SM (2816 CUDA)`, `44/44` distinct `%smid` (`0..43`), `0` FP32 errs, `0.0` WMMA max_err, `0` NaN; FP32 `11.48 TFLOPS` (`+45.7%` vs stock `7.88`), WMMA FP16→FP32 `88.98 TFLOPS` (`+180.3%` vs stock OC `31.74`); `0` `nvlddmkm` events since boot.
  - GPU-Z and CUDA figures are quoted from the [#415 field-validation reply](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/415) (live CUDA summary); they are not part of the two archived logs.
- **Archived files:** `rc7_official_loader.sanitized.log`, `rc7_official_ssdiag_0.9.14.sanitized.txt`, `SHA256SUMS.txt`.
