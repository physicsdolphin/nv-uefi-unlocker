# v2.3.0-rc7（2026-12-30）—— 预发布：Turing 整组 GPC 两段式 PCIe FLR 解锁（issue #415）

**本版是 v2.3.0-rc6 之后的增量预发布（GitHub 标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。本版正式把 **Turing 整组 GPC 解锁**纳入主线：`gpc_unlock` 负责整行 GPC/PES 锁存（支持显式 `GPCx` 或 `all-off` 自动选择全部非全 DEF 的整行屏蔽 GPC），`tpc_unlock` 在其后独立控制 TPC 层；标准全开配对 `gpc_unlock = all-off` + `tpc_unlock = all-off`。支持 PCIe FLR 的 Turing 卡以“原厂签名复原 → PCIe FLR → post-FLR 拓扑复核”正式提交，TU10x 随后执行 Pass 2 二次点火，恢复被 FLR 清掉的 `FEAT_PLM/SS0/SS1/Quadro`，并在 Pass 2 后**回写 ReBAR 相关寄存器**（CFG/CTL 或 XVE advertise/select）并读回验证——这不是重跑整个 ReBAR/Stage B 流程，Stage B 的 BAR/桥窗放置保持不变；任何一步不符都按 GPC/PES/TPC 全量 shadow 回滚并纠正 FLR，随后返回失败。本版同时合入 #411 多根端口 ReBAR 与 GPU-SBR sibling 断连保护、#425 零句柄 GOP 重试、#409 ACPI `_OFF` 根端口锚定、#412 `diag-unlock.py` Ampere verdict 修复，以及 ssdiag 0.9.14。发布准备零 GPU 写入、零真实硬件事务；除 #415 外部单卡实证与本机 TU106 满血 die 负控外，其余 Turing 整 GPC 解锁仍为逐卡候选。

**致谢（issue #415，2026-12-30）**：整组 GPC 两段式 PCIe FLR 解锁方法由 **[@Tamat21](https://github.com/Tamat21)** 在 Palit GeForce RTX 2060 GamingPro OC 6 GB（TU104-150-A1，`10de:1e89`，VBIOS `90.04.63.00.F7`）上首次报告并实机验证（外部仓库：[Tamat21/tu104-gpc0-software-unlock](https://github.com/Tamat21/tu104-gpc0-software-unlock)，GPL-2.0）。报告者将原厂整行禁用的 **GPC0** 易失复活：**30 SM / 1,920 CUDA / 5/6 GPC → 44 SM / 2,816 CUDA / 6/6 GPC**，并给出逐阶段寄存器读回、失败边界与可复现实验记录。感谢报告、完整读回证据与开放贡献。主线按其行为独立实现并泛化到通用 `GPCx` / `all-off` 与 GPC/PES/TPC 正交层，未复制其代码或固件资产。

## 一、核心更新

- **Turing 整组 GPC 两段式解锁正式化（GPC/TPC 两层正交，TU102/TU104/TU106/TU116/TU117）**：
  - `gpc_unlock` 接受显式 `GPCx` 列表或 `all-off`（两者可混写取并集）；`+def`/`:def` 等后缀拒收。`all-off` 在运行时自动选中所有 `STATUS_OPT_GPC` 关闭且 TPC 行不是全 DEF（至少一个健康 `[OFF]` TPC 可恢复）的整行屏蔽 GPC；全 DEF 整行保持关闭。GPC 层只清选中 GPC 的 `OPT_GPC_DISABLE`/`OPT_GPC_DISABLE_CP`/`OPT_GPC_DEFECTIVE`/`CTRL_OPT_GPC` 目标位与目标 PES shadow（`OPT_PES_DISABLE`/`OPT_PES_DISABLE_CP`/`CTRL_OPT_PES_GPCx`；字段宽度按 TPC 几何推导：4 TPC/GPC = 2 PES，6 TPC/GPC = 3 PES，保留 `[DEF]`/CP），**绝不写 TPC shadow**。
  - TPC 层在其后独立解析：`tpc_unlock`/`tpc_lock` 只作用于活动 GPC 和本层解析出的 GPC target mask；显式 `GPCx.TPCy` 只能在已选中整 GPC 内选择。标准配对 `gpc_unlock = all-off` + `tpc_unlock = all-off` 会解锁活动 GPC 与新选中整 GPC 内全部健康 `[OFF]` TPC（保留工厂 `[DEF]`/CP）；`tpc_lock` 优先于自动模式；只给 `gpc_unlock` 不给 TPC 层时目标 GPC 零活 TPC → `GpcWithoutTpc` 回滚。
  - **提交链路（TU10x）**：GPC/PES/TPC 编辑完成并经 `STAT_*`/`OPT_*`/`DEF`/`CP`/`CTRL` 读回 → 原厂签名复原 → **PCIe FLR**（`EN_SW_OVERRIDE` 与 fuse-shadow 存活，VBIOS GFW/DevInit 重新执行并按新 shadow 锁存拓扑）→ post-FLR 复核 `EN_SW/STAT_GPC/OPT/CP/DEF/CTRL/STATUS_TPC/PES/GR_TOPO/RING_ENUM_GPC` + 最后活动 GPC 的 `GR_GPC_UNIT`（接受 `0xbadf1200`，拒绝 `0xbadf2025`；跨 `STAT_GPC`/`RING_ENUM_GPC` 失配不读）→ **Pass 2**：重新置 BME、按需重新 FWSEC 点火 WPR2、用全新 DMA 缓冲重建 WprMeta/radix/boot、重新点火 Booter/V67、执行校验、写 `SS0/SS1`、恢复原厂签名 → 回写 ReBAR 相关寄存器（`CFG/CTL` 或 XVE advertise/select；保留已完成的 Stage B 放置，不重跑 ReBAR 流程）并重放 Quadro override，二者均读回验证 → 交棒。
  - **提交链路（TU11x）**：沿用标准 clean post-Gen3 FLR，不需要 Pass 2；GPC 编辑复合同一核心与 `GpcWithoutTpc` 守卫，FLR 后按 `post_flr_verify` 复核拓扑与 shadow，失败恢复 pre-edit shadow + 纠正 FLR。
  - **失败回滚**：post-FLR 复核或 Pass 2 任一项不符 → 恢复全部 pre-edit GPC/PES/TPC shadow → 纠正 FLR → 复核回原活动 GPC 数 → 返回 `ETpcEdit`；不带着半生效状态交棒，也不在同会话重试。`TPC-EDIT` 在 detach+claim 后与任何 MMIO 写/FLR 前两次从原始 `PMC_BOOT_0` 校验 die 与 unlock 模式；未知/不支持 die 走 `ETpcUnsupported`（skip 类、零写），不再误读 Turing 门表。
  - **资产不变**：TU10x 继续使用默认 all-gates 12 写 `v67-tu10x-four-plm.bin`（64,000 B，SHA-256 `91065d9543d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123`，FNV-1a32 `0xa3e49685`）；TU11x 使用四门金标 `v67-tu11x-four-plm.bin`（SHA-256 `56e5addb…`）。不需要自定义两段式载荷；`FUSE_WDATA`/`CMD_WRITE` 永不触碰。
- **证据与边界（#415 + 本机负控）**：
  - **#415 外部首证**：TU104 RTX 2060 `10de:1e89`，30 → 44 SM、5 → 6 GPC；`STAT_GPC 0x1→0x0`、`RING_ENUM_GPC 5→6`、`GR_TOPO 0x06030005→0x06030006`、`PPRIV_GPC5 0xbadf2025→0x0`；保留工厂 `[DEF]` 的 `GPC4.TPC0`/`GPC5.TPC1`，44 SM 为该卡健康上限；WMMA FP16→FP32 29.76 → 77.83 TFLOPS。FLR 前恢复原厂签名、Pass 2 后恢复原厂签名；完整断电约 5 s 后回 30 SM（易失）。
  - **本机负控（TU106 RTX 2070 `10de:1f07`，满血 3 GPC × 6 TPC = 18 TPC / 36 SM）**：零目标 shadow 写跑通完整 `TPC-EDIT → FLR → post-FLR 复核 → Pass 2 → ReBAR 寄存器回写/Quadro 重放 → Windows 交棒`；FLR 后 `EN_SW=0x1`、`STAT_GPC=0x38`、全部 shadow 保留，`GR_TOPO 0x08040003`/`RING_ENUM_GPC 0x3` 保持一致，`FEAT_PLM/SS0/SS1` 被 FLR 清零后由 Pass 2 恢复为 `0xffffffff/0x88888888/0x8`；日志显示两段式 reset 后 XVE `CFG 0x88dcc`/`CAP 0x88bbc` 回到 stock、`CTL 0x88bc0` 保留 `0xd01`，随后 loader 回写 CFG/CTL 并读回 OK；Windows 正常启动、PnP ProblemCode 0。该负控只验证两段式机制本身（拓扑保持 3 GPC / 18 TPC / 36 SM），不验证整 GPC 真实解锁。
  - **T10 / 非 FLR 卡边界**：#415 报告与主线复核确认 T10（`10de:1e37`）`PCIe DEVCAP = 0x00648de1`，bit28=0（不宣告 FLR）；PVE VFIO 下 guest 写 FLR 不会触发真实 reset。默认关闭的实验 marker `\tx-gpc-sbr-test.txt` 在 T10 上以父桥 SBR 替换 FLR：SBR 虽能复位，但清掉 `EN_SW_OVERRIDE`/fuse shadow 且不会重跑 DevInit 刷新 `GR_TOPO`/`RING_ENUM_GPC`，随后 fail-closed 回滚并返回失败。因此 T10 等无 FLR 卡目前不能走整 GPC 两段式；SBR 不是 FLR 替代品。
- **rc6 之后的其他合入**：
  - **#411（ReBAR/SBR 多根端口与 sibling 保护）**：按 `PciRootBridgeIo` Bus 资源描述符隔离多根复合体（支持非 bus-0 Root Port，禁止同 segment 跨根共享 pool/config）；GPU-SBR 前只对同一 `(seg,bus,dev)` 的 sibling PCI functions（如 VirtualLink xHCI fn2）执行 `DisconnectController` 并用 `OpenProtocol(Exclusive)` 探测确认脱离，失败则 `Failed` 且不执行 SBR，避免 ExitBootServices 后 xHCI 回调黑屏挂起；PCI capability 遍历统一为带环/边界检查的共享实现并新增 10 个 host tests。
  - **#425（GOP 零句柄重试）**：`LocateHandleBuffer` 在无 iGPU 单卡机上 detach 后返回 `EFI_NOT_FOUND` 不再首轮直接失败；按 8 × 250 ms 有界等待重试，并区分“全系统 0 个 GOP handle”与“有 GOP 但无目标 child”。
  - **#409（ACPI `_OFF` 根端口锚定）**：优先精确 `_ADR == bus<<16`；仅当无精确匹配时按设备号回退，且要求唯一、带 GPU marker 的单 `_ADR` scope；歧义/无 marker/多 `_ADR` 一律 fail closed；Rust loader 与 Python `acpi_autoscan` 行为对齐并有回归测试。
  - **#412 / #392 / #435（Linux 侧 `diag-unlock.py`）**：补全 Ampere `_goldilocks_verdict` / `_goldilocks_verdict_ga10x` 及窗口/burn 检查，修复 Linux Ampere 在报告阶段 NameError；修复已解绑设备 `_bound_driver_name()` 误报 `"driver"`；对 Secure Boot lockdown 下 BAR0 `mmap` EPERM 给出明确诊断；`tools/tests` 回归同步。
  - **ssdiag 0.9.14**：#418 SDEV+VBS WMI fallback（仅 registry 缺失且 SDEV 存在时查询 `Win32_DeviceGuard.VirtualizationBasedSecurityStatus`，绝对路径 PowerShell、4 s 超时、进程内缓存；0/1 放行，2/异常/失败 fail-closed，正常路径不查询）；#388 失败 pmxdrv 部署清理（首次临时写/SCM touch 前即置 `DRIVER_TOUCHED`，删除 `%TEMP%\ssdiag-pmxdrv-<pid>.sys`，复用已打开的独占句柄避免二次 open 失败）；`StartService` 常见错误码（1450/31/577/1275/1084 等）可读提示；#429 修正 OVR-race BAR0 teardown 说明（headless/hybrid/OCuLink/eGPU 禁用后 BAR0 可能被拆除）；#423 FINAL 行按真实事务状态输出；文档与证据归档（#169 ZOTAC 3080 整 GPC6、#432 GB203 只读拓扑等）。

## 二、专题机理与边界

### 2.1 为什么两段式 FLR 能刷新拓扑，而原地写不行

此前 T10 负结果（`docs/evidence/tu102-t10-gpc0-topology-1225/`）证明：`GR_TOPO` / `RING_ENUM_GPC` 是复位/DevInit 锁存只读结果字，host PL0 写、PRI ring 重枚举命令、heavy-secure L3 payload 直写都不能原地改写。issue #415 的关键修正是：**FLR 会保留软件覆盖态（`EN_SW_OVERRIDE=1` + fuse shadow 覆盖值），同时让 VBIOS GFW/DevInit 重新执行**；DevInit 读取已经改好的 fuse shadow，重新枚举/上电整组 GPC 并锁存 `RING_ENUM_GPC` / `GR_TOPO` / `PPRIV` / `THERM` / `GR_UNIT`。

必须保留的边界：
- **不手写 PLM 保护的 `THERM_206F0`**：报告者实测手写会触发 `RING_INTR0=0x100`；让 FLR 后的 DevInit 自动更新 `THERM` 即可。
- **跨 `STAT_GPC` / `RING_ENUM_GPC` 失配时不读 `GR_GPC_UNIT`**：否则 PRI ring 可能卡死报 `0xbad00100`；主线读回与 post-FLR 复核都遵守此限制。
- **DEF TPC 不是可用 SM**：#415 单独强开该卡两个 `[DEF]` TPC 的 46/48 SM 测试分别在 5–6 s 崩（`nvlddmkm #153`）或 15 s 5,224 错误；主线只回收健康 `[OFF]`，保留工厂 `[DEF]`/CP。
- **完整断电才是真正回滚**：状态 100% 易失；热重启会保留 `EN_SW_OVERRIDE`，但完整断电约 5 s 回原厂状态；`FUSE_WDATA`/`CMD_WRITE` 从未写、VBIOS 未改。

### 2.2 TU10x Pass 2 的顺序与必要性

Turing 的 `FEAT_PLM`/`SS0`/`SS1` 会被 FLR 清掉（#415 POST-FLR 读回 `RING_PLM=0xffffff8f`、`SS0=SS1=0x0`），所以必须第二次点火恢复：
1. 重新置位 PCI BME（`cmd 0x0003 → 0x0007`）；
2. 重新 FWSEC 点火（`WPR2_HI=0 → WPR2` 重建；若 WPR2 已存在则跳过）；
3. 用全新 DMA 缓冲重建 WprMeta/radix/boot descriptor，重新点火同一 Booter/V67 载荷 → `FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`；
4. 在 Pass 2 meta 页恢复原厂签名；回写 ReBAR 相关寄存器（CFG/CTL 或 XVE advertise/select）并读回，再重放 Quadro override 并验证；
5. 无论 post-FLR 复核是否通过都先跑完 Pass 2 再判定——因为 FLR 同时关闭 fuse PLM 门，Pass 2 是失败回滚能够写回 shadow 的前提；该路径不会触发后续“FLR skipped”分支的第二次 reset。

### 2.3 TU11x：沿用 clean post-Gen3 FLR，不需要 Pass 2

GTX 16 / CMP 30HX（TU116/TU117）在 rc6 已走四门 64 KB 金标 payload + Row-0/1 re-sense + clean post-Gen3 FLR；其 FEAT 不承担解锁载体，因此 `gpc_unlock` 编辑后直接以 post-Gen3 FLR + `post_flr_verify` 提交并复核拓扑，不执行 TU10x Pass 2。`gpc_unlock = all-off` + `tpc_unlock = all-off` 的层级语义在 TU11x 上一致；`GpcWithoutTpc` 与失败回滚同样生效。

### 2.4 T10 / SBR 负结果：FLR 不可替代

- Tesla T10（TU102 `10de:1e37`）的 PCIe DevCap 为 `0x00648de1`，bit28=0，不宣告 FLR；同机 TU102 RTX 2080 Ti 为 `0x10008de1`（bit28=1）。这是函数/VBIOS 能力差异，不是 PVE/BIOS/内核屏蔽。
- Linux VFIO 只在 `DEVCAP_FLR` 置位时才调用 `pci_try_reset_function()`；guest “强制 FLR” 对 T10 是 no-op。
- 默认关闭的 `\tx-gpc-sbr-test.txt` 仅用于验证 SBR 是否可能替代：T10 实测 SBR 成功但清掉 `EN_SW_OVERRIDE`/fuse shadow，且未刷新 `GR_TOPO`/`RING_ENUM_GPC`；随后 fail-closed 回滚、Pass 2 恢复基础 FEAT/SS、事务返回 `ETpcEdit`。**SBR ≠ FLR**，不要用 SBR 或 D3hot 替代 FLR 路径；正常用户请勿放置该 marker。
- 支持 FLR 的 TU102/TU106/TU116/TU117 才是有两段式路径的候选；先读 `STATUS_OPT_GPC` 与 `DEVCAP bit28`，逐卡验证。TU106/TU102 为 6 TPC/GPC（3 PES），其 PES 字段宽度是几何推导，尚未在真机整 GPC 解锁样本中验证（TU104 4 TPC/GPC = 2 PES 已由 #415 验证）。

### 2.5 运行时与回滚

- 所有解锁状态（PLM 门、fuse-shadow 覆盖、拓扑/TPC/Gen3 策略）均为易失，每次引导由 loader 重放；完全断电恢复原状。
- S3 热唤醒不经过 loader/UEFI，GPU 会按熔丝回原拓扑而驱动仍记录解锁后的 SM 数（#359 同族失配）；整 GPC / `tpc_unlock` 用户应使用 S4（经 loader 重放）或冷启，不要依赖 S3。
- STOP/异常/未验证 FLR 后同会话绝不重试；必须完整断电后走正常 Windows 引导恢复。
- 主线不写 ESP/VBIOS/NVRAM；恢复旧版只需换回上一版 `BOOTX64.EFI`（如 rc6）并移除/调整 `tx.ini` 的 `gpc_unlock`/`tpc_unlock` 项。

## 三、Turing 整组 GPC 解锁状态与证据

| Die / 型号（设备 ID） | 观察 / 配置 | 状态与证据 |
|---|---|---|
| TU104 RTX 2060 6 GB（`10de:1e89`，Palit GamingPro OC） | 原厂整行禁用 GPC0；#415 报告者实机 | **已实证（外部单卡 n=1）**：30→44 SM / 5→6 GPC；健康上限 44 SM（保留 2 个 DEF TPC）；WMMA 29.76→77.83 TFLOPS；完整断电回 30 SM。主线未复制其代码，按行为独立实现通用 `GPCx` 路径 |
| TU106 RTX 2070（`10de:1f07`，满血 die） | 3 GPC × 6 TPC = 18 TPC / 36 SM；本机负控 | **机制负控通过**：零目标 shadow 写跑通 FLR + post-FLR 复核 + Pass 2 + ReBAR 寄存器回写/Quadro 重放，拓扑保持 3 GPC / 18 TPC / 36 SM，Windows 正常；不验证整 GPC 真实解锁 |
| TU102 Tesla T10（`10de:1e37`） | 原厂整行禁用 GPC0；`DEVCAP bit28=0` | **不适用**：无 FLR；PVE VFIO 强制 FLR 为 no-op；SBR 负结果（清 shadow、不刷新拓扑）。需完整断电恢复，不能走两段式 |
| 其他 FLR-capable TU102/TU106/TU116/TU117 | 有整 GPC 禁用位、`GpcWithoutTpc` 可解析出健康 OFF TPC | **候选，逐卡验证**：先读 `STATUS_OPT_GPC` / `DEVCAP bit28` / TPC 矩阵；TU102/TU106 的 3-PES 字段宽度与 TU116/TU117 的整 GPC 路径尚无真机解锁样本；本版不宣称已全族验证 |
| GA10x / Ada / Blackwell | 不适用 | GA10x `SECURE_FUSE_RESENSE_DISABLE=1` 阻断 Row-0/1 re-sense；Ada/Blackwell 架构不同；本方法仅限支持 FLR 的 Turing |

**推荐配置（TX 构建）**：

```ini
i_know_what_i_am_doing = 5
gpc_unlock = all-off
tpc_unlock = all-off
```

只设 `gpc_unlock = all-off` 而不设 `tpc_unlock`/`tpc_lock` 时，目标 GPC 零活 TPC 会触发 `GpcWithoutTpc` 并回滚；可用显式 `gpc_unlock = GPCx` 或 `gpc_unlock = GPCx` + `tpc_unlock = GPCx.TPCy` 做最小解锁。Turing 整 GPC 路径要求 TX 构建与对应金标 payload；`quadro` 仍默认开启，可用 `quadro = false` / `\tx-no-quadro.txt` 关闭。

## 四、验证与构建产物

- **主机测试**：`cargo xt --offline` → **669 passed / 0 failed / 1 ignored**（含两段式 GPC/PES/TPC 编辑与回滚、post-FLR 正向/逐项 mismatch、`GpcWithoutTpc`、PES 保留 DEF、TU11x 标准流及新 PCI cap/SBR host tests）。
- **EFI 构建**：`cargo efi --locked` 与 `cargo efi-tx --locked` 均成功且零 warning；`check_efi.py` 返回 2（read-only，`VERDICT: read-only build`）与 0（TX，`VERDICT: TX build (gated artifact)`）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **ssdiag 回归**：`cargo test --manifest-path tools/ssdiag/Cargo.toml --locked` → **166 passed / 0 failed**；`cargo build --release --manifest-path tools/ssdiag/Cargo.toml --locked` 成功（0.9.14）。
- **Python 回归**：`python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **205 tests OK**。
- **资产工具**：Windows（`cargo build --release -p assets --locked`）与 Linux（WSL `--target x86_64-unknown-linux-gnu`）均重建；`generate-tu11x` → 64,000 B / `56e5addb…`、`generate-ad102` → 64,000 B / `4964b490…`、`generate-tu10x --golden all-gates` → 64,000 B / `91065d95…` 全部与 pinned 金标一致。
- **Maker 脚本**：`bash -n release/make-usbroot.sh` 通过；PowerShell AST parser 返回 `PS_OK`。
- **发布准备**：零 GPU 写入、零真实硬件事务；所有硬件事实来自已归档的 #415 外部报告、本机 TU106 负控和 T10 负结果。

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc7` | TX gated transaction build（1,816,576 B；含两段式整 GPC、GPC/PES/TPC 回滚、SBR 实验 marker 默认 OFF） | `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47` |
| `BOOTX64.EFI.readonly.2.3.0-rc7` | Read-only negative-control build（675,840 B） | `4a59debb786d200e9c9dc1c08d2ea789c35420da859de26cef0e5a47de89677f` |
| `nv-uefi-unlocker-v2.3.0-rc7.zip` | Bundle（8 members；`EFI/BOOT/BOOTX64.EFI` 为上面的 TX build；1,736,399 B） | `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f` |
| `ssdiag-x86_64-windows-0.9.14.exe` | 系统内诊断（968,192 B；#418 WMI fallback、#388 清理、StartService hints） | `28173cceedc35a68b2794d0096aad07b82b058e2dc90e999d8de49c0429a7c0c` |
| `diag-unlock.py` | Linux 系统内诊断脚本（418,027 B；含 #412 Ampere verdict 修复；`python3 diag-unlock.py`） | `812145cba0a58a540679ab4c50decaaac087447de4399e8a63a8c18642cf5d83` |
| `SHA256SUMS.2.3.0-rc7` | 上述五个资产的校验和（463 B） | `2f475ea394c76d6d8f2f6173f687f2381f944f5d28a47db401a32f5bee250e77` |

zip 的八个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余七个成员，解压后 `sha256sum -c SHA256SUMS.txt` 通过。zip 内 `assets-x86_64-windows.exe` 与 `assets-x86_64-linux` 均已按 rc7 源重新构建（与 rc6 分配不同 hash）；README 内版本徽章已更新为 rc7。

## 五、使用方式与边界

- **Turing 整组 GPC 用户**：使用 rc7 zip 的 `make-usbroot.ps1` / `make-usbroot.sh` 生成 U 盘，确认使用 TX 构建（`BOOTX64.EFI.2.3.0-rc7`）与对应金标 payload（TU10x 默认 all-gates 12 写 `v67-tu10x-four-plm.bin`，SHA-256 `91065d95…`；TU11x 四门 `v67-tu11x-four-plm.bin`，SHA-256 `56e5addb…`），`tx.ini` 配置 `gpc_unlock = all-off` + `tpc_unlock = all-off`（或显式 `GPCx`/`GPCx.TPCy`）。先确认卡支持 FLR（`DEVCAP bit28=1`）且有可回收的整行 `STATUS_OPT_GPC`；T10 等无 FLR 卡会拒绝/失败回滚，不要使用 `\tx-gpc-sbr-test.txt` 正常路径。
- **rc6 既有功能不变**：16 系标准解锁、20/30/40 系 Quadro 默认开启、40 系默认六写 payload 与 OVR/ReBAR 反序路径、ReBAR 双路径与 ACPI `guard` 等均保留；详见 `v2.3.0-rc6` 说明与 `docs/tx-ini.md` / `docs/faq.md`。
- **系统内验证**：Windows 使用 `ssdiag-x86_64-windows-0.9.14.exe`，Linux 使用 release 附件 `diag-unlock.py`（`python3 diag-unlock.py`，只读需 root）。整 GPC 解锁后应看到新增活动 GPC/TPC 数、`STATUS_OPT_GPC`/`RING_ENUM_GPC`/`GR_TOPO` 与 post-FLR 记录一致，并在 CUDA/驱动侧确认 SM 数与 `%smid`；不要仅凭 `RESULT OK` 判定成功，读回与系统内复核才是判据。GPU-Z 在 #415 的 TU104 上只统计部分 GPC 的 TPC（显示 2304 CUDA/144 TMU），而 nvapi64/nvcuda/ssdiag/3D 报 44 SM/2816 CUDA；以驱动/CUDA/ssdiag 为准。
- **已知限制**：
  - 整 GPC 真实解锁仅 #415 TU104 RTX 2060 外部单卡 n=1；本机 TU106 RTX 2070 是满血 die 负控，不代表 TU106/TU102/TU116/TU117 已实证解锁。TU102/TU106 3-PES 几何与 TU11x 整 GPC 路径需逐卡读回验证。
  - 仅回收健康 `[OFF]` TPC；`[DEF]`/CP 保留，强开 DEF 会导致驱动崩溃或非法地址错误；#415 该卡健康上限为 44 SM。
  - T10（`10de:1e37`）无 FLR，PVE VFIO 强制 FLR 无效；SBR 不清/不保 shadow 且不刷新拓扑，不能替代；`\tx-gpc-sbr-test.txt` 仅实验用、默认关闭，失败/跳过会回滚。
  - 所有状态易失；S3 不与拓扑刷新兼容（用 S4/冷启）；STOP/异常/未验证 FLR 后同会话不重试，完整断电后正常进 Windows。
  - 回滚：换回上一版 `BOOTX64.EFI`（rc6/rc5），删除 `tx.ini` 中 `gpc_unlock`/`tpc_unlock`（及 `tpc_lock`），移除 `\tx-gpc-sbr-test.txt`；无 ESP/VBIOS/NVRAM 持久修改。
- 本版为 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。
