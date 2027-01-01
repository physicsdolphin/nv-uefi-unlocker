# Turing TPC 解锁潜力表（T10 / 工作站 / 企业级 / 移动端）

> 更新：2026-12-31。范围：评估 Turing `tpc_unlock` / `tpc_lock`（Row-0/1 re-sense + volatile fuse-shadow）能从熔丝缺口回收多少 TPC，并记录 #415 的整 GPC 两段式 FLR 路径；不评估 SS 速率解锁、BAR1 或 PCIe 链路解锁。
>
> **读回是唯一判据**：表中“标称 SM”是按公开规格折算。任何卡上机前，必须先用 `ssdiag ... tpc`（或 `diag-unlock.py`）读取 `STATUS_OPT_TPC_GPC`、`OPT_TPC_GPCx_DISABLE`、`CTRL_OPT_TPC_GPCx`、`DEFECTIVE`、`DISABLE_CP` 与 `STATUS_OPT_GPC`；同型号不同批次/熔丝的缺口构成可能不同，以本卡读回为准。

## 判定规则

- 满 die：TU102 = 6 GPC × 6 TPC = **36 TPC / 72 SM**；TU104 = 6 × 4 = **24 TPC / 48 SM**；TU106 = 3 × 6 = **18 TPC / 36 SM**；TU116 = 3 × 4 = **12 TPC / 24 SM**；TU117 = 2 × 4 = **8 TPC / 16 SM**。1 TPC = 2 SM，缺失 TPC = (满 die SM − 标称 SM) / 2。
- `tpc_unlock = all-off` 只清**活动 GPC 内**、`DEFECTIVE=0 && DISABLE_CP=0` 的健康 `[OFF]`；`[DEF]` 自动保留。被 `STATUS_OPT_GPC` 标记的整 GPC 禁用行会被跳过，显式目标也会被拒绝。
- **整 GPC 禁用行（2026-12-29 #415 修正）**：`GR_TOPO` / `RING_ENUM_GPC` 的**原地**写和 PRI ring 重枚举仍无效（T10 2026-12-25 负结果成立）；但 **Turing FLR 会保留 `EN_SW_OVERRIDE=1` 与全部 fuse-shadow 覆盖，并让 VBIOS GFW/DevInit 重新执行**，按新的 GPC/TPC shadow 重新锁存拓扑。故支持 FLR 的 Turing 卡（TU102/TU104/TU106/TU116/TU117）可走 **`gpc_unlock = GPCx` 或 `all-off`（GPC 层：自动选所有非全 DEF 的整行屏蔽 GPC；TPC 层随后独立配对 `tpc_unlock = all-off`）→ 原厂签名复原 → FLR 复核拓扑** 的两段式路径；TU10x 因 FLR 清掉 `FEAT_PLM`/`SS0`/`SS1` 还需 Pass 2 重新 FWSEC + Booter 点火，TU11x 标准流自带 clean post-Gen3 FLR、无需 FEAT 再点火。TU104 RTX 2060 `1e89` 已单卡实证 30→44 SM（[issue #415 证据档](evidence/issue415-tu104-gpc0-two-pass-flr/README.md)）；TU102/TU106/TU116/TU117 为候选，必须逐卡读回 `STATUS_OPT_GPC` / PES / TPC 矩阵并按 DEF/CP 保护边界验证。T10 无 FLR（`PCIe DEVCAP bit28=0`）仍不适用。
- `缺失 TPC` 是标称总缺口，不等于可回收数。若缺口来自整 GPC 禁用，需先看该卡是否支持 FLR 且 `gpc_unlock` + `tpc_unlock` 能否在 FLR 后读出预期拓扑（见上）；只有活动 GPC 内的分散 OFF/DEF 才进入标准 `all-off` 的判定。
- 满 die（缺失 0 TPC）只表示没有 TPC 可回收，不表示没有 SS 速率锁。
- **TU116/TU117（`tu11x`）标准流程（v2.3.0-rc6 起）**：`v67-tu11x-four-plm.bin`（SHA-256 `56e5addb…`，64,000 B）四写打开 `DEBUGCTRL_PLM 0x0210e0` / `FLOORSWEEP_PLM 0x0210dc` / `XVE_B_PLM 0x088ab4` / `XP3G_PLM0 0x08e1b0`（四门保持 OPEN；TPC 阶段只需前两门），宿主完成 Row-0/1 fuse-shadow re-sense 与目标影子改写后，以 `stock signature 复原 → clean post-Gen3 FLR` 交棒（与 30 系同构），不再依赖 FEAT SS / `FEAT_PLM`。**16 系同样适用 #415 的整 GPC 路径**：若 `STATUS_OPT_GPC` 有整 GPC 禁用位，`gpc_unlock = GPCx` / `all-off`（配对 `tpc_unlock = all-off`）后的标准 clean post-Gen3 FLR 会重跑 DevInit 并刷新 `RING_ENUM_GPC`/`GR_TOPO`；无需 FEAT 二次点火（16 系载具是 fuse-shadow/Gen3，不是 FEAT）。TU116/TU117 上 PES 字段宽度（4 TPC/GPC 推导为 2 PES）已由 #536 读回印证（GPC1 `PES_STATUS 0x7 -> 0x5`，PES0=TPC0/1、PES1=TPC2/3 为连续 pair）；全 DEF PES 的 shadow 不应清除，FLR 后 DevInit 会自行将其 disable，post-FLR 校验不得按旧快照精确比对。表内行是硬件/几何评估；实际回收以逐卡 `ssdiag` 读回的 OFF/DEF 与 FLR 后状态为准。
- 移动/工作站卡通常需要可进入预驱动 UEFI 窗口；也可走 Windows 宿主工具移植（Row-0/1 re-sense + 12 写 all-gates payload，已在 TU106 RTX 2060 Mobile #342 实测成功），但需独立实现并处理 Optimus 空闲 D3 / 驱动接受等平台条件。

## 完整表

| 类别 | 型号（device ID） | Die | SM（标称 / 满 die） | 缺失 TPC | 结论 |
| --- | --- | --- | --- | --- | --- |
| 消费 RTX 20 桌面 | Titan RTX（`1e02`） | TU102 | 72 / 72 | 0 | 满 die，无 TPC 可解 |
| 消费 RTX 20 桌面 | RTX 2080 Ti（`1e07/1e04/1e06/1e03`） | TU102 | 68 / 72 | 2 TPC（4 SM） | 消费 20 系中公开样本可回收比例较高，但**不是每卡都干净，必须逐卡读回**。公开 6 份 dump 全部至少有一个非缺陷禁用 TPC：`GPC0.TPC0` 的 `DEFECTIVE=0 / DISABLE_CP=0`，只清 SKU/OPT 位可 68→70 SM；其中 3 份第二个禁用 TPC 也 `DEF=CP=0`，理论可到 72 SM。另 3 份的第二个 TPC 带 DEF/CP，`all-off` 会自动保留。**2026-12-26 实机个例（不代表所有 2080 Ti 都是缺陷屏蔽）**：`GPC1.TPC3` + `GPC4.TPC3` 均为 `[DEF]`，34/36 TPC = 68/72 SM，`all-off` 无回收；证据见 [tu102-2080ti-def-tpc-1226](evidence/tu102-2080ti-def-tpc-1226/README.md)。**2026-12-27 #362 原厂 2080 Ti `1e07` + rc5 `tpc_unlock=all-off`**：GPC0.TPC0 + GPC1.TPC0 两个健康 `[OFF]` 被回收，**34→36 TPC / 68→72 SM**（`DEF=0/CP=0`），同 boot ssdiag 36/36 TPC、CUDA SM 72；证据见 [issue362-1e07-2080ti-tpc-legacy](evidence/issue362-1e07-2080ti-tpc-legacy/README.md)。**2026-12-27 D#358 评论 20801892 + #363（2080 Ti，1 OFF + 1 DEF）**：GPC0.TPC0 健康 `[OFF]` 被回收、GPC5.TPC1 `[DEF]` 保留，**34→35 TPC / 68→70 SM**（CUDA 核心 4352→4480）；另条 issue #363 补 CUDA 8192² 短测 FP16-acc 95.76 / FP32-acc 94.41 TFLOPS（ratio 98.6%，无锁定基线）；证据见 [issue363-1e07-2080ti-1off-1def](evidence/issue363-1e07-2080ti-1off-1def/README.md)。**2026-12-27 D#358 评论 20808230（`all-off-def` 强开 DEF 核测试，2×2080 Ti）**：GPU0 的 `GPC0.TPC3 [DEF]` 强开后 72 SM 通过全部测试；GPU1 的 `GPC4.TPC1 [DEF]` 强开后压测约 37 s 报 Xid 13（GPC 4, TPC 1, SM 1, PC Overflow）+ Xid 43，配置回 70 SM 后无报错；ComfyUI 136 次生图 / vLLM 711 次补全无报错。DEF 核偶尔可能可用但概率很小（出厂批量判定通常可靠），`all-off-def` 仅作诊断、不作日常解锁目标；证据见 [d358-1e07-2080ti-alloffdef-1227](evidence/d358-1e07-2080ti-alloffdef-1227/README.md)。**2026-12-29/30 新增 3 份**：D#358 评论 20887965（Gigabyte `1e07`，rc6 `tpc_unlock=all-off` + ssdiag 0.9.13，1 健康 OFF + 1 DEF → 34→35 TPC / 68→70 SM，Quadro + NvStrapsRebar 16 GiB 共存，证据 [d358-1e07-jokubasver-1off1def-1229](evidence/d358-1e07-jokubasver-1off1def-1229/README.md)）；D#428（`1e07` 22GB 魔改，rc6 `all-off` 2 OFF → 34→36 TPC / 68→72 SM + ReBAR 16 GiB + Quadro，证据 [discussion428-2080ti-22g-x570-1230](evidence/discussion428-2080ti-22g-x570-1230/README.md)）；D#358 评论 20878295（`1e04` 11GB，开核后 36/36 TPC / 72/72 SM；报告者称前 34/36，仅附开核后 ssdiag、工具版本未注明，证据 [d358-1e04-q1656016531-1229](evidence/d358-1e04-q1656016531-1229/README.md)）；**2027-01-01 #558 双机**：机位1 `1e07` 11GB rc6 `all-off`，GPC0.TPC0 + GPC1.TPC0 健康 OFF、0 DEF → 34→36 TPC / 68→72 SM；机位2 `1e04` 22GB 改卡，GPC0.TPC0 健康 OFF + GPC4.TPC4 DEF → 34→35 TPC / 68→70 SM（DEF 跳过）；均 Secure Boot ON，无原始附件。证据 [issue558-1e07-1e04-2080ti-dual-0101](evidence/issue558-1e07-1e04-2080ti-dual-0101/README.md) |
| 消费 RTX 20 桌面 | RTX 2080 Super（`1e81`） | TU104 | 48 / 48 | 0 | 满 die，无 TPC 可解 |
| 消费 RTX 20 桌面 | RTX 2080（`1e82/1e87`） | TU104 | 46 / 48 | 1 TPC（2 SM） | 取决于缺失 TPC 是否有 DEF/CP；公开 TU104 dump 不足，需要本卡 ssdiag 读回确认；**2026-12-31 #524（RTX 2080 `1e87`）：tensor-clamp 报告（报告者称本卡无被 floor-swept 的 SM），未做 TPC/SM 解锁；SS/PLM/READOUT/canary 读回与 FP16 70.1 TFLOPS 见正文** |
| 消费 RTX 20 桌面 | RTX 2070 Super（`1e84/1ec2/1ec7`） | TU104 | 40 / 48 | 4 TPC（8 SM） | 40 SM = 20 TPC。**2026-12-27 D#358 实测（MSI Gaming X `1e84`）**：6/6 GPC 全活，GPC1/2/3.TPC0 三个健康 `[OFF]` + GPC0.TPC3 一个 `[DEF]`；`all-off` 回收 3 个 OFF → **23/24 TPC = 46/48 SM**，DEF 保留，15 min 稳定 PASS，CUDA `%smid` 覆盖 0–45。说明 40 SM **并非只能整 GPC 裁切**，活 GPC 内分散 OFF 可回收；整 GPC 关闭仍不处理（`all-off` 跳过 GPC-off 行、显式目标被拒绝），必须逐卡读 `STATUS_OPT_GPC`/TPC 矩阵。证据见下文 EFI 现场样本 / [d358-1e84-2070s-tpc](evidence/d358-1e84-2070s-tpc/README.md)。**2026-12-30 D#358 评论 20905591（MSI 2070 SUPER `1e84`，rc6 `all-off`）**：4 个健康 `[OFF]`、0 DEF（GPC0–3.TPC0），6/6 GPC 活；20→24 TPC / 40→48 SM 满血，CUDA 48 SM、Time Spy 显卡 10211→11279（+10.46%），完整脱敏 loader/ssdiag gist；证据见 [d358-1e84-truelysia02-4off-1230](evidence/d358-1e84-truelysia02-4off-1230/README.md)；**2026-12-30 D#358 评论 20901887**：MSI Gaming X `1e84` 复涂 MX-7/80% 风扇下 Stock 20/40 → RC5 23/46 TPC/SM（3 健康 OFF 回收、1 DEF 保留；BAR1 256→8192 MiB 同时变化，FP16 +67.5% 不可单因归因），证据 [d358-1e84-2070s-20901887-1230](evidence/d358-1e84-2070s-20901887-1230/README.md)；**2026-12-31 #508（Palit `1e84`，rc7 `all-off` + `preload=true`）：20→23 TPC / 40→46 SM / 2944 CUDA，仍有 1 个原厂禁用 TPC；逐 TPC DEF/OPT 分类未报；ReBAR 8192 MiB 与 reconnect 黑屏绕过见正文/证据** |
| 消费 RTX 20 桌面 | RTX 2070（`1f07/1f02`） | TU106 | 36 / 36 | 0 | 满 die，无 TPC 可解 |
| 消费 RTX 20 桌面 | RTX 2060 Super（`1f06`） | TU106 | 34 / 36 | 1 TPC（2 SM） | 混合。公开 3 份 dump：1 份 `GPC0.TPC0` 为 `DEF=CP=0`（34→36 可解）；2 份分别关 `GPC1.TPC3`、`GPC2.TPC3` 且带 DEF/CP（属缺陷，`all-off` 会跳过） |
| 消费 RTX 20 桌面 | RTX 2060 12GB（`1f03/1f42/1f47`） | TU106 | 34 / 36 | 1 TPC（2 SM） | 与 2060 Super 同 die/同形态，按卡读回为准 |
| 消费 RTX 20 桌面 | RTX 2060 6GB（`1f08`） | TU106 | 30 / 36 | 3 TPC（6 SM） | 理论最高 36 SM；3 个缺口都在活动 GPC 内，通常为良率切割，DEF 概率较高，必须逐卡看 OFF/DEF；**2026-12-31 #516（`1f08`，rc6 `all-off`）：GPC0/1/2.TPC0 3 个健康 OFF、0 DEF → 15→18 TPC / 30→36 SM，in-OS UNLOCKED + canary intact + 5 min GEMM 411 checks 0 错；#523（`1f08`，rc7 默认无 `tpc_unlock`）：只写 Quadro/SS，30 SM 不变；D#502（EVGA TU106 `1f08`，2027-01-01 更新）：loader.log 确认 GPC0/1/2.TPC0 三个健康 OFF → 15→18 TPC / 30→36 SM，GPU-Z 2304 shaders + 同图 ssdiag 截图 UNLOCKED/canary intact** |
| 消费 RTX 20 桌面 | RTX 2060 KO（TU104-150，`1e89`） | TU104 | 30 / 48 | 9 TPC（18 SM） | 已有只读熔丝图（#187 EVGA）：GPC3 整 GPC 关闭 + 其余 5 个活 GPC 各关 TPC0；标准 `all-off` 最多回收 5 个活 GPC 的 TPC0（若 `DEF/CP=0`，约 30→40 SM）。**2026-12-29 #415（Palit GamingPro OC `1e89`，TU104-150-A1，GPC0 整洞）**：两段式 FLR 复活 GPC0 并回收活跃 GPC 健康 OFF，30→**44 SM / 22 TPC / 6 GPC**（28 个健康 TPC 中 22 个；`GPC4.TPC0`/`GPC5.TPC1` 工厂 DEF 保留），WMMA 29.76→77.83 TFLOPS，OCCT 0 errors；证据见 [issue415-tu104-gpc0-two-pass-flr](evidence/issue415-tu104-gpc0-two-pass-flr/README.md)。同 ID 不同卡整洞位置可能不同（GPC0 vs #187 的 GPC3），需逐卡读 `STATUS_OPT_GPC` 并选择目标 GPC。**2026-12-30 #469（ASUS RTX 2060 6GB `1e89` + Z390，rc7）**：正文内联 EFI 摘录 `active TPC 15 -> 24, SM 30 -> 48`、`GPC-TPO VERIFIED active_gpcs=6`，系统内 CUDA 48 SM，为 24/24 TPC、6/6 GPC 满回收报告（报告者称补充 #415 的不同板卡样本）；正文未给 `tx.ini`、DEF/CP 矩阵、`ssdiag`、解锁开关或 30 SM 性能基线，无法复核 9 个缺失 TPC 的回收路径（[证据档](evidence/issue469-tu104-1e89-48sm-timespy-1230/README.md)）；**2026-12-31 D#358 评论 20934856**：Galaxy `1e89`（630.20 Beta）截图 24/24 TPC = 48/48 SM、`UNLOCKED`、canary intact、ReBAR FAIL 256 MiB；仅两图、来源不可判，证据 [d358-1e89-2060-galaxy-20934856-1231](evidence/d358-1e89-2060-galaxy-20934856-1231/README.md)；**2026-12-31 #517（`1e89`，0 DEF，rc7 `gpc_unlock=all-off` + `tpc_unlock=all-off`）：GPC0 整组 + GPC1–5.TPC0 全回收，15→24 TPC / 30→48 SM（6/6 GPC、3072 CUDA），in-OS `UNLOCKED`/24 TPC 全 ON；Run 2 加 ReBAR 后 `CHAIN: reconnect pass` 挂死，`ea484587` 修复待复测** |
| 工作站/企业级 | **Tesla T10 / T10-2/T10-4/T10-8**（`1e35/1e37`） | TU102 | 56 / 72（28/36 TPC） | 8 TPC（16 SM） | **五卡实测**：五张均为 28/36 TPC；每张恰好 1 个整 GPC 被 GPC 级熔丝禁用（位置为 GPC0/0/4/5/2）+ 2 个活动 GPC 内缺口。`all-off` 跳过整 GPC 行，只回收活动内健康 OFF：三张分别回收 1/1/2 TPC（28→29/29/30 TPC；56→58/58/60 SM，CUDA 负载可运行），旧 T10 与 2026-12-26 第 5 张（GPC3.TPC2/GPC4.TPC2 双 DEF）两活动缺口均 DEF → 0 收益。第 5 张后续 Linux 单点强开证实两处 DEF 均为真实硅缺陷：GPC3.TPC2 可完成 UEFI/GSP-RM 初始化（58 SM、58/58 `%smid`、INT32 通过），但 FP16 NaN/Inf、FP32 最大误差 51.74、Xid 31 MMU Fault；GPC4.TPC2 在 `GSP_RM_ALLOC`（0xc597）触发 PRI 超时 `0xbadf2025` → Xid 120/119/154 → BMC Watchdog2 硬重启；原厂 `READOUT_1=0x00000000` 已全速，56 SM 即物理可用上限。DEF 始终保留，强开 DEF 会 CUDA 错误/驱动崩溃；整 GPC 无法补回（T10 无 FLR：`PCIe DEVCAP bit28=0`，不能走 #415 两段式 FLR；同 die 但有 FLR 的 TU102 卡另论）。前四卡详情见 [tu102-t10-tpc-unlock-samples-1225](evidence/tu102-t10-tpc-unlock-samples-1225/README.md)，第 5 张及补充实验见 [tu102-t10-1226-def-tpc](evidence/tu102-t10-1226-def-tpc/README.md) |
| 工作站/企业级 | Tesla T40 24GB（`1e38`） | TU102 | 72 / 72 | 0 | 满 die（4608 CUDA），无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 8000（`1e30/1e78`） | TU102 | 72 / 72 | 0 | 满 die，无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 6000（`1e30/1e36/1e78/1e3c`） | TU102 | 72 / 72 | 0 | 满 die，无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 5000（`1eb0/1ef5`） | TU104 | 48 / 48 | 0 | 满 die，无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 4000（`1eb1`） | TU104 | 36 / 48 | 6 TPC（12 SM） | 6 TPC 缺口；公开资料不足以判断是整 GPC 裁切还是活 GPC 内分散 OFF，必须逐卡 ssdiag；若为整 GPC 禁用且支持 FLR，可试 `gpc_unlock` + FLR（#415 机制，TU104 已证） |
| 工作站/企业级 | Tesla T4 / T4G（`1eb8/1eb4`） | TU104 | 40 / 48 | 4 TPC（8 SM） | 与 RTX 2070 Super 同为 40 SM（20 TPC）；可能是 5 GPC 整 GPC 裁切，也可能活 GPC 内 4 个分散 TPC OFF；以 `STATUS_OPT_GPC` 与 TPC 矩阵为准。活 GPC 内 OFF 走 `all-off`；有 FLR 的整 GPC 禁用卡走 `gpc_unlock` + FLR（#415 机制，TU104 已证） |
| 移动端 RTX 20 | RTX 2080 Super Mobile / Max-Q | TU104 | 48 / 48 | 0 | 满 die，无 TPC 可解 |
| 移动端 RTX 20 | RTX 2080 Mobile / Max-Q | TU104 | 46 / 48 | 1 TPC（2 SM） | 同桌面 RTX 2080；单 TPC 缺口，取决于 DEF/CP；公开移动端 dump 不足，逐卡读回 |
| 移动端 RTX 20 | RTX 2070 Super Mobile / Max-Q | TU104 | 40 / 48 | 4 TPC（8 SM） | 同桌面 RTX 2070 Super：桌面 D#358 `1e84` 已实测 6/6 GPC 活 + 3 健康 OFF + 1 DEF（40→46 SM），说明 40 SM 缺口需逐卡读矩阵；活 GPC 内分散 OFF 走 `all-off`，整 GPC 禁用候选走 `gpc_unlock` + FLR（#415 机制，TU104 已证） |
| 移动端 RTX 20 | RTX 2070 Mobile / Max-Q | TU106 | 36 / 36 | 0 | 满 die，无 TPC 可解 |
| 移动端 RTX 20 | RTX 2060 Mobile / Max-Q | TU106 | 30 / 36 | 3 TPC（6 SM） | 与桌面 2060 6GB 同 30 SM；3 个缺口在活动 GPC 内，逐卡 OFF/DEF。**issue #342 的 `1f11` 已在 Windows 内实测成功**：@avada-z 用自签名宿主驱动移植（legacy CPU-RM 592.00 + 12 写 all-gates payload，无需 UEFI 阶段）首次即达成 `OPT/STATUS 1/1/1 → 0/0/0`、**30→36 SM**；驱动 `nvlddmkm` 启动后读回不变，CUDA 报告 36 SM、36 个不同 `%smid`，FP16/INT/FP32 校验一致。细节与 Optimus D3 注意事项见下文“Windows 宿主工具成功样本”。**issue #359 同 ID 的 EFI/TX 路径现场样本（v2.3.0-rc5，Dell G7 7790）EFI 读回 15→17 TPC / 30→34 SM**，Windows `ssdiag 0.9.0` 报 17 TPC / 34 SM、BAR1 8192 MiB、`UNLOCKED`；业主判读缺口=2 个健康 `[OFF]` 回收 + 1 个 `[DEF]` 保留（公开脱敏件未含逐 GPC 矩阵）。**追评（2026-12-27）**：S4 经 loader 重放通过；S3 即使 `rebar=0/0` 256 MiB 也两次 `0x133` DPC 超时（驱动登记 34 SM vs GPU 回 30 SM）；受控 4096³ 34 SM/8192 MiB FP16 22.97 vs stock 17.70；见下文“现场样本”；**2026-12-31 #515（`1f51` Clevo P7xxTM，rc7 `all-off`）：GPC0/1/2.TPC0 健康 OFF、0 DEF → 15→18 TPC / 30→36 SM，in-OS `UNLOCKED` + canary intact 2h15m；首个公开 `1f51` 逐卡记录**；**2027-01-01 #547（`1f15` ASUS FA506IV / 617.14 + GSP）：原厂 GPC0/1/2.TPC0 健康 OFF、0 DEF，rc7 `tpc_unlock=all-off` → 15→18 TPC / 30→36 SM，loader.log 全绿 + GPU-Z 2304 CUDA/288 Tensor，无 ssdiag，证据 [issue547-1f15-2060m-36sm-0101](evidence/issue547-1f15-2060m-36sm-0101/README.md)** |
| 移动端工作站 | Quadro RTX 6000 Mobile | TU102 | 72 / 72 | 0 | 满 die（4608 CUDA），无 TPC 可解 |
| 移动端工作站 | Quadro RTX 5000 Mobile / Max-Q | TU104 | 48 / 48 | 0 | 满 die（3072 CUDA），无 TPC 可解 |
| 移动端工作站 | Quadro RTX 4000 Mobile / Max-Q | TU104 | 40 / 48 | 4 TPC（8 SM） | 同 RTX 2070 Super Mobile 形态；先确认是否整 GPC 裁切；整 GPC 禁用候选走 `gpc_unlock` + FLR（#415 机制，TU104 已证；需 FLR 支持） |
| 移动端工作站 | Quadro RTX 3000 Mobile / Max-Q | TU106 | 36 / 36 | 0 | 满 die（2304 CUDA = 36 SM），无 TPC 可解 |
| 移动端工作站 | Quadro T2000 Mobile / Max-Q、Quadro T1200 Laptop、Quadro T550 Laptop、GeForce MX550、GTX 1650 Mobile / Max-Q、GTX 1650 Ti Mobile（TU117 版） | TU117 | 16 / 16 | 0 | 满 die（1024 CUDA = 16 SM）为上限；**移动 1f9d 现场实测 14/16（`GPC0.TPC0` 健康 OFF），`all-off` 14→16 SM 成功（#478）**；**移动 1f99（Lenovo 82EY）rc7 显式 `tpc_unlock=GPC0.TPC0` 14→16 SM 成功（#557，ssdiag 0.9.14 8/8 TPC + AIDA64 计算 +14.5%）**——移动 SKU 非必然满装，逐卡读回 |
| 移动端工作站 | Quadro T1000 Mobile / Max-Q | TU117 | 12 / 16（D#501 `1fb9` 样本 14 / 16） | 2 TPC（4 SM）；D#501 样本 1 TPC | 旧表列 768 CUDA = 12 SM / 2 个 TPC 缺口，但 **D#501 的 Dell Precision 7550 `1fb9` 只读样本报告 14/16 SM、896 CUDA、1 个受保护 DEF（`GPC0.TPC2`，`OPT=DEFECTIVE=DISABLE_CP=0x4`）、0 OFF/RECONF、0 可回收 TPC**；标准 `all-off` 保留 DEF，说明不能把 12 SM 当成所有 Quadro T1000 Mobile 的固定值，按 SKU/逐卡读回（注意不是桌面 NVIDIA T1000 的 14 SM）。证据 [discussion501-1fb9-quadro-t1000-mobile-14sm-1231](evidence/discussion501-1fb9-quadro-t1000-mobile-14sm-1231/README.md) |
| 移动端工作站 | Quadro T600 Mobile / T600 Laptop、Quadro T500 Mobile / NVIDIA T500、GeForce MX450 | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口，若 `DEF=CP=0` 则 `all-off` 可回收（14→16 SM），逐卡读回 |
| 移动端 GTX 16 | GTX 1660 Ti Mobile / Max-Q | TU116 | 24 / 24 | 0 | 满 die，无 TPC 可解 |
| 移动端 GTX 16 | GTX 1660 Laptop | TU116 | 22 / 24 | 1 TPC（2 SM） | 1 TPC 缺口；标准 TU11x 流程可用，先读回 OFF/DEF |
| 移动端 GTX 16 | GTX 1650 Ti Mobile（TU116 版，`2192`） | TU116 | 16 / 24 | 4 TPC（8 SM） | 4 TPC 缺口（恰好一个 GPC 的规模）；先读 `STATUS_OPT_GPC` 区分整 GPC 禁用与活 GPC 内分散 OFF；前者走 `gpc_unlock` + 标准 FLR（#415 机制，TU11x 候选），后者走 `tpc_unlock = all-off`，逐卡读回 OFF/DEF |
| GTX 16 桌面 | GTX 1660 Ti（`2182`） | TU116 | 24 / 24 | 0 | 满 die，无 TPC 可解 |
| GTX 16 桌面 | GTX 1660（`2184`）/ GTX 1660 Super（`21c4`） | TU116 | 22 → 24 / 24 | 1 TPC（2 SM） | 1 TPC 缺口；**issue #490 实机成功**：1660 Super `21c4` 仅 `GPC0.TPC0` 健康 OFF（`STATUS=0x31`、`OPT=1`），rc7 标准 TU11x `tpc_unlock=GPC0.TPC0` 回收至 12/12 TPC = 24/24 SM，同启动 ssdiag `UNLOCKED` + CUDA `%smid` 24/24，跨启动 FurMark +6.3% / Time Spy +4.6% / FP32 GEMM +5.4–6.6%；逐卡读回 OFF/DEF；**2026-12-30 D#358 评论 20914798**：GTX 1660 `2184` 为 GPC2.TPC3 单受保护 DEF（22/24 SM），标准 rc7 保持；`all-off-def` 强开 EFI 24/24 SM 后 Windows Event 153 挂死，删 tx.ini 重启恢复；仅诊断，证据 [d358-2184-1660-def-20914798-1230](evidence/d358-2184-1660-def-20914798-1230/README.md)；**#497 第二张 1660 SUPER `21c4`（Gigabyte，Win10 + GSP 620.85.01）**：rc6 `tpc_unlock=all-off` 22→24 SM，HANDOFF/ssdiag 全绿；Time Spy Graphics +6.98% 同时提高功耗墙 125→150 W（混杂，单次跨启动） |
| GTX 16 桌面 | GTX 1650 Super（`2187`） | TU116 | 20 / 24 | 2 TPC（4 SM） | 2 TPC 缺口；标准 TU11x 流程可用，逐卡读回。**2026-12-28 D#358 评论 20831450**：报告者自述 GTX 1650 SUPER（未给 PCI ID/平台/工具版本）的只读矩阵为 10/12 TPC = 20/24 SM，GPC0.TPC3 + GPC2.TPC3 均为 `[DEF]`（`OPT=DEFECTIVE=DISABLE_CP=0x08`、`CTRL=0`），GPC1 四 TPC 全开；0 个健康 OFF/RECONF，`all-off` 不可回收。证据见 [d358-tu116-1650s-all-def-1228](evidence/d358-tu116-1650s-all-def-1228/README.md) |
| GTX 16 桌面 | GTX 1650（TU116 版，`2188`，4 GB 普通版） | TU116 | 14 → 24 / 24 | 5 TPC（10 SM） | 896 CUDA = 14 SM；**issue #487 实机成功**：原厂 `STATUS_OPT_GPC=0x39`（GPC0 整组关闭 4 TPC，`OPT_GPC_DISABLE=1`）+ `GPC1.TPC0` 健康 OPT cut（`OPT=1`），rc7 两段流程一次回收 7→12 TPC / 14→24 SM，post-FLR GR/RING=3 GPC，Windows 24 SM + 30 min CUDA 0 mismatch；其余卡仍逐卡读回 OFF/DEF |
| GTX 16 桌面 | GTX 1650（TU117 版，`1f82`） | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口；**issue #382 实机 `all-off` 14→16 SM 成功**（clean post-FLR，系统内 8 TPC / 16 SM） |
| GTX 16 桌面 | GTX 1650（TU106 版，`1f0a`） | TU106 | 14 → 24 / 36 | 5 TPC（10 SM） | 896→1536 CUDA；**issue #538 实机成功**：rc7 默认 `all-off`，原厂 `STATUS=[0x15,0x3f,0x5]`、`DEF=CP=[0x0,0x3f,0x0]`，GPC1 整组 DEF 跳过，GPC0 3→6 + GPC2 4→6 → 7→12 TPC / 14→24 SM；loader.log 读回门态全绿，GPU-Z 1536 shaders、15+ min 游戏稳定；同 SKU #449 的 14→36 SM 需 GPC 复活/两段 FLR，逐卡缺口不同；无 ssdiag/in-OS 读回。证据 [issue538-1650-tu106-24sm-1231](evidence/issue538-1650-tu106-24sm-1231/README.md) |
| GTX 16 桌面 | GTX 1630（`1f83`） | TU117 | 8 / 16 | 4 TPC（8 SM） | 512 CUDA = 8 SM；4 个缺口，低端切割，逐卡读回 |
| 桌面低功耗工作站 | NVIDIA T1000 / T1000 8GB（`1fb0/1ff0`） | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口，若 `DEF=CP=0` 可 `all-off` 回收 |
| 桌面低功耗工作站 | NVIDIA T600（`1fb1`） | TU117 | 10 / 16 | 3 TPC（6 SM） | 640 CUDA = 10 SM；3 TPC 缺口，逐卡读回 |
| 桌面低功耗工作站 | NVIDIA T400 / T400 4GB / T400E（`1fb2/1ff2`） | TU117 | 6 / 16 | 5 TPC（10 SM） | 384 CUDA = 6 SM；低端切割，DEF/整 GPC 概率高；先读 `STATUS_OPT_GPC`，整 GPC 走 `gpc_unlock` + 标准 FLR（#415 机制，TU117 候选），其余逐卡读回 OFF/DEF，不保证可补满 |
| CMP 矿卡 | CMP 40HX（`1f0b`） | TU106 | 34 / 36 | 1 TPC（2 SM） | 上游已有实机证据：14/16 dump 为 `GPC0.TPC0` SKU binning（`DEF=CP=0`），34→36 SM 且 CUDA `%smid` 36/36 验证通过；本仓通用 `tpc_unlock` 适用于该形态，但本仓尚未完成 `1f0b` 实机门控验证 |
| CMP 矿卡 | CMP 30HX（`2189`） | TU116 | 22 / 24 | 1 TPC（2 SM） | 按 1408 CUDA = 22 SM 折算；标准 TU11x 流程覆盖（含身份门）；Gen3 解锁另属独立项目，实机待回传 |
| CMP 矿卡 | CMP 50HX（`1e09`） | TU102 | 56 / 72 | 8 TPC（16 SM） | 与 T10 同 56 SM（28/36 TPC）档；**D#493 首个实机**：stock 28/36 TPC = 56 SM（GPC3 整组 `[DEF]` + GPC1.TPC5 `[DEF]` + GPC0.TPC0 `[OFF]`），两段 FLR / 12-write TU10x 回收 GPC3 整组 + GPC0.TPC0 → **70/72 SM（4,480 CUDA）**，GPC1.TPC5 保留；强开 GPC1.TPC5 后 SM62 立即 `52914 errors`/CUDA 719，**70 SM 为本卡干净物理上限**（其他 50HX 仍须逐卡读回）；勿假设 `all-off` 原地补满，整 GPC 路径需 FLR 复核；证据 [discussion493-1e09-cmp50hx-tu102-70sm-1231](evidence/discussion493-1e09-cmp50hx-tu102-70sm-1231/README.md) |

## Windows 宿主工具成功样本（2026-12-25，issue #342）

- 归档：[`docs/evidence/tu106-1f11-windows-tpc-1225/`](evidence/tu106-1f11-windows-tpc-1225/README.md)。
- 卡：RTX 2060 Mobile（TU106，`10de:1f11`，30 SM / 15 TPC，原厂 `OPT/STATUS 1/1/1`、`DEFECTIVE=0`、`DISABLE_CP=0`）。
- 操作者 @avada-z 把 Row-0/1 re-sense 序列移植进自己的 Windows 宿主工具（legacy CPU-RM 驱动 592.00），并运行 12 写 all-gates payload（SHA-256 `91065d95…`），**没有走 UEFI 阶段**：
  - 原始日志（[issue #342 comment 8072066354](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/342#issuecomment-8072066354)）：
    ```text
    [start] OPT 1/1/1 CTRL 0/0/0 STATUS 1/1/1 EN=0
      TPC windows: GPC0 TTTTT. GPC1 TTTTT. GPC2 TTTTT.  -> 15 TPC / 30 SM
    sec done: halted=1 plm=0xffffffff mailbox=0:0
    gate 409650 = ffffffff, 0210e0 = ffffffff, 0210dc = ffffffff
    sense rows 0/1: done, FUSECTRL c0040000, DEBUGCTRL 00000000, FUSEWDATA 00000000
      021324 00000004 -> 00000000  (expected, not restorable)
      0215a8 00000001 -> 00000000  (expected, not restorable)
      021410 021434 02163c 021640 021644 0216fc 02174c 021778: 1 -> 0, restored
    shadows restored: 8, failed: 0
    [after] OPT 0/0/0 CTRL 0/0/0 STATUS 0/0/0 EN=1
      TPC windows: GPC0 TTTTTT GPC1 TTTTTT GPC2 TTTTTT  -> 18 TPC / 36 SM
    ```
  - `nvlddmkm` 启动后读回相同；CUDA `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT = 36`，测得 36 个不同 `%smid`（0..35）；INT/FP32 kernel 在每个 SM 上结果一致；3.6M 个 FP16 256×256 乘积逐位一致，抽样与 CPU FP64 参考误差 ≤0.031。
  - 同 ~88 W 限制下（两列均开 tensor 解锁，36 SM 仅一轮）：transformer block training FP16 autocast 45.0–45.6→48.8 it/s，FP32 GEMM 4.0→4.5 TF，FP16 GEMM FP16acc 25.9–26.9→30.4 TF；受功耗墙影响时钟下降。
- 边界：Optimus 笔记本空闲时 dGPU 会进 D3，操作者预计在按 36 SM 配置的驱动下可能回退到 30 SM，因此工具保持一个小 CUDA context 保活，并设计为退出前恢复 cut（退出路径尚未测试）。该验证证明 **Windows 宿主工具移植可行**（至少 TU106 + legacy CPU-RM 592.00），不等于所有 16 系/移动平台已经可用；TU11x 的标准 UEFI 流程已由 v2.3.0-rc6 的四门金标 + Row-0/1 fuse-shadow re-sense + clean post-Gen3 FLR 提供（见上）。

## 现场样本（EFI / Windows 读回，2026-12-25 起）

- 归档：[`docs/evidence/issue359-1f11-dell-g7-tpc/`](evidence/issue359-1f11-dell-g7-tpc/README.md)。
- 卡：RTX 2060 Mobile（TU106，`10de:1f11`，标称 15 TPC / 30 SM，6 GiB；Dell G7 7790，BIOS 1.11.1，Windows 10 22H2，legacy 621.47）。
- 工具：官方 **v2.3.0-rc5**，EFI 预驱动路径；首轮公开件未含 `tx.ini`，追评（2026-12-27 评论 8127138746）给出配置：`tpc_unlock = all-off`、`acpi_patch = all` / `full_nop`、`EnableRuntimePowerManagement = 0`；S3/S4 时 `rebar = 0/0`（256 MiB BAR1）。
- 读回：EFI `active TPCs 15→17, SMs 30→34`；同 boot Windows `ssdiag 0.9.0` 公共摘要 `17 TPCs and 34 SMs`、BAR1 8192 MiB、`VERDICT: UNLOCKED`。EFI 回收 2 TPC / 4 SM；**业主判读缺口=2 个健康 `[OFF]` + 1 个 `[DEF]`**，`all-off` 回收两个 OFF、按设计保留 DEF，所以 15→17 / 30→34 正确；公开脱敏件未含逐 GPC 位图，具体位图不可见。
- 同 ID 对照：#342 的 Windows 宿主工具样本三处缺口均为健康 OFF（`1/1/1`、`DEF=CP=0`），可达 18 TPC / 36 SM；#359 含一个 DEF，17 TPC 是由熔丝构成决定的上限，不能把 18 TPC 视为所有 `1f11` 的必然结果。
- 边界：首轮公开日志脱敏；**2026-12-27 追评补受控性能矩阵**（4096³ GEMM，burst64 + 独立 60 s 校验）：stock 30 SM/256 MiB FP16 17.70 / FP32 3.66 / INT8 17.45；仅速率解锁 30 SM/8192 MiB FP16 22.70（+28.2%，时钟 1245→870 MHz，按钟 14.22→26.09 TF/GHz）/ FP32 3.65 / INT8 17.49；完整解锁 34 SM/8192 MiB FP16 22.97 / FP32 4.22 / INT8 18.30（相对仅速率 +1.2/+15.6/+4.6%，相对 stock +29.8/+15.3/+4.9%）；完整解锁 `rebar=0/0` 34 SM/256 MiB 23.24/4.22/18.22（大 BAR 无稳定优势）；100 W 完整解锁 31.12/5.20/22.21（+35.5/+23.2/+21.4%，`Session\vbios` 80000→100000 mW + restart-device，应用时 1 条 `nvlddmkm` Event 153，后恢复 80 W）。CUDA SM 属性与 `%smid` 探针 stock/rate-only 30 SM、完整解锁 34 SM；ssdiag 报 GPC0 5 TPC/10 SM、GPC1/2 6 TPC/12 SM，`GPC0.TPC5 [DEF]` 保留。仍无锁定态同条件基线、无长稳；附件 `01-benchmarks.txt`、`02-s3-windows-windbg.txt`、`03-s4-hibernate.txt`、`04-benchmark-raw-data.zip` 已归档。报告另称运行期 `SSDT/OptTabl` ACPI 补丁 `FINAL 1/1`（two edits），与 TPC 解锁分开记录，被改方法名在公开件中不可见。
- **混合模式判读（2026-12-26 首轮；2026-12-27 追评修正）**：i7-8750H 时代平台 + UHD 630 同机，大概率无独显直连（混合输出）；首轮曾猜 `SSDT/OptTabl` ACPI 补丁两处编辑 + `EnableRuntimePowerManagement=0` 解决了混合模式解锁保留。**追评 S0 AC 空闲 A/B/C 隔离**：A（`acpi_patch=all/full_nop` + RTD3=1）、B（省略 patch + RTD3=0）、C（省略 patch + RTD3=1）三组在 D0 时点均保留 34 SM / 8192 MiB / canary intact，故不能证明 ACPI 补丁是保留必要条件；未确认 D3 转换、电池 idle D3 未测。
- **S3/S4 警告（2026-12-27 追评实测升级）**：本机 stock BAR1 cap top 256 MiB，8 GiB 为 loader 易失 XVE/ReBAR 覆盖；无原生大 ReBAR 时 S3 恢复不经过 loader，可能触发 BAR 失配 `0x116` 恢复挂死（同族 TU106 台架实测）。**且即使 `rebar = 0/0`（256 MiB），`tpc_unlock` 的 TPC 拓扑改变仍在 S3 热唤醒下崩溃**：本机从解锁 boot 进入 S3 两次 `0x133 DPC_WATCHDOG_VIOLATION`（Cycle 1 唤醒 5–6 min 后；Cycle 2 唤醒 +10.7 s 起 `nvlddmkm` Event 153 ×10、约 126 s 后 bugcheck，WinDbg `DPC_QUEUE_EXECUTION_TIMEOUT_EXCEEDED`、`nvlddmkm+0x1084ef`、`0x133_ISR_nvlddmkm!unknown_function`），自动重启后回 15 TPC / 30 SM、canary cleared/SS gone；stock S3 对照正常。**S4 经 USB loader 重放同配置一次通过**（TPC 15→17/30→34、ACPI FINAL 1/1、Kernel-Boot Event 27 BootType 0x2、`LastBootUpTime` 不变、post-resume 17 TPC/34 SM/256 MiB/canary intact、60 s 混合验证 0 errors）。**机制（业主结论）**：S3 唤醒不经 loader，GPU 按熔丝回到 15 TPC/30 SM，而驱动仍按睡眠前内存登记的 17 TPC/34 SM 拓扑派工，任务/中断发到失配 TPC 永不完成 → ISR/DPC 超时爆炸 `0x133`；与 BAR/XVE `0x116` 并列为两类“易失硬件状态不可被热接受”。因此启用 `tpc_unlock` 或 ReBAR 时不要依赖 S3 热唤醒（`rebar=0/0` 只去 `0x116`，不修 `0x133`）；需用完整重走相同配置 loader 的 S4，或干净重启/冷启动。附件见 [issue359-1f11-dell-g7-tpc](evidence/issue359-1f11-dell-g7-tpc/README.md)（01–04）。

### issue #362（2026-12-27，Gigabyte 原厂 RTX 2080 Ti 11GB `1e07`）

- 归档：[`docs/evidence/issue362-1e07-2080ti-tpc-legacy/`](evidence/issue362-1e07-2080ti-tpc-legacy/README.md)。
- 卡：RTX 2080 Ti 11GB，TU102 `10de:1e07`（SUBSYS `37a91458`，VBIOS `90.02.30.00.13` 原厂未刷）；ERYING Polestar H770（BIOS 5.27）+ i5-14450HX，Win11 26H2 + 驱动 610.88 **LEGACY**（`EnableGpuFirmware` unset），单卡带显示、无核显。
- 工具：官方 **v2.3.0-rc5**，`tx.ini` 仅 `output = quiet` / `chain_target` / `tpc_unlock = all-off`，all-gates 12 写载荷 `fnv1a32=0xa3e49685`；U 盘 F7 一次性启动，Enter 确认。
- EFI 读回：`POST-BOOT FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT=0`；`TPC-EDIT: DIE TU102 (die_id=0x162) 6 GPC x 6 TPC = 36 TPC / 72 SM`；`resolved_unlock=[0x1,0x1,0,0,0,0]`；`active_tpcs=34→36 active_sms=68→72`（GPC0.TPC0 + GPC1.TPC0 健康 OFF，`DEFECTIVE=0`、`DISABLE_CP=0`）；`SHADOWS restored=8`、`EN_SW 0→1`；`RESULT OK`、canary intact、POST-GOP/HANDOFF-OUT `tu10x:unlock=true`。
- 同 boot ssdiag 0.9.0：`VERDICT [turing]: UNLOCKED`，`GR_UNIT_TPC sum=36`、`STATUS_OPT_TPC_GPC active=36/36 MATCH`，6 GPC 各 6 TPC/12 SM、cuts 0；`XP3G_PLM0=0xbadf1100 [UNREADABLE:UNDECODED]` 而 EFI 读回 `0xffffffff`（判 UNREADABLE 非 CLOSED）；CUDA driver API SM=72。
- 性能：仅解锁后单边 burst，CUDA 13 `cublasGemmEx` 8192² FP16 in/out：FP16-acc **101.48 TFLOPS**、FP32-acc **108.18 TFLOPS**、ratio 0.94；`power.limit=360 W`（default 300/max 360，本次未改），无锁定 A/B、无时钟/长稳。**ReBAR 仍 256 MiB**（`can_rebar=no`，usable FB 11264 MiB），已建议 `rebar = auto` / `rebar_realloc = best-effort`（目标 16 GiB 14/8，放不下退回 13/7），易失 XVE 注意 S3、优先 S4。
- 对照：`tu102-2080ti-def-tpc-1226` 的 2080 Ti（2 个 `[DEF]`，34/36 TPC 无回收）证明同型号缺口构成逐卡不同。

### D#358（2026-12-27，MSI RTX 2070 SUPER Gaming X 8GB `1e84`）

- 归档：[`docs/evidence/d358-1e84-2070s-tpc/`](evidence/d358-1e84-2070s-tpc/README.md)。
- 卡：MSI RTX 2070 SUPER Gaming X 8GB，TU104 `10DE:1E84`（SUBSYS `373E1462`，VBIOS `90.04.86.00.62`）；ASUS PRIME Z270-A + i7-7700K + 32 GB，Win11 Pro 24H2 + 驱动 621.47（GSP 620.85.01），215 W 墙、OC off。
- 工具：官方 **v2.3.0-rc5**，`tpc_unlock = all-off`，all-gates 12 写载荷；ssdiag 0.9.0。
- 厂态矩阵：**6/6 GPC 活动**，20/24 TPC = 40/48 SM；GPC0 `[ON][ON][ON][DEF]`，GPC1–3 `[OFF][ON][ON][ON]`，GPC4–5 全 `[ON]`；3 个健康 `[OFF]`（GPC1/2/3.TPC0）+ 1 个 `[DEF]`（GPC0.TPC3），`disabled_mask=0x0 active_mask=0x3f`。
- Phase 1（SS-only，40 SM）：FP16 4096² 38.271→61.403 TFLOPS（+60.4%）、8192² 38.618→62.204（+61.1%）；FP32 小幅 −1.7~−3.0%；15 min 900.9 s/862 采样/62/62 正确性 PASS，hotspot 峰值 102.5 °C（原厂硅脂）。
- Phase 2（SS+TPC，46 SM）：`all-off` 回收 3/3 健康 OFF → **23/24 TPC = 46/48 SM**，GPC0.TPC3 DEF 保留；EFI `TPC-EDIT: RESULT OK - active TPC 20 -> 23, SM 40 -> 46`、canary intact；同 boot ssdiag `GR_UNIT_TPC sum=23`、`STATUS_OPT_TPC_GPC active=23/24 MATCH`、`UNLOCKED`；CUDA SM 46，`%smid` 首轮覆盖 0–45（8 轮 0 mismatch/0 ID 变化）；60 s 6/6 PASS、15 min 900.9 s/957 采样/62/62 PASS。4096² 对 stock：FP16 **+66.5%**、FP32 **+9.9%**；对 SS-only：FP16 **+5.8%**、FP32 **+11.2%**。46-SM 耐久 HWiNFO hotspot 95 °C（100% 风扇）；更长时/AI 推理待测，n=1。
- **ReBAR 尚未启用**：BAR1 仍 256 MiB，`tx.ini` 无 `rebar`；已建议在保留 `tpc_unlock = all-off` 基础上加 `rebar = auto`、`rebar_realloc = best-effort`（usable FB 8192 MiB → 8 GiB 13/7），BIOS 开 Above 4G/Re-Size BAR，验证 BAR1 8192 MiB，失败回 `rebar = 0/0`；易失 XVE，注意 S3、优先 S4。

### D#358 评论 20905591（2026-12-30，MSI RTX 2070 SUPER `1e84` 4 OFF 0 DEF → 48 SM）

- 归档：[`docs/evidence/d358-1e84-truelysia02-4off-1230/`](evidence/d358-1e84-truelysia02-4off-1230/README.md)。
- 卡：MSI RTX 2070 SUPER 8GB，TU104 `10de:1e84`（SUBSYS `C7261462`，`PMC_BOOT_0=0x164000a1`，VBIOS `90.04.76.40.90`，PCIe Gen3 x16）；ASUS TUF GAMING B660M-PLUS WIFI D4（BIOS 4003）+ i7-12700 + 32 GB DDR4，Win11 25H2 `26200.9168` + 驱动 616.56 LEGACY（`EnableGpuFirmware` 未设），纯 UEFI，SB off（before/after 日志差异见证据档）。
- 工具：官方 **v2.3.0-rc6**（all-gates 12 写 `fnv1a32=0xa3e49685`，SHA `91065d95…`）+ `ssdiag 0.9.13`；`tx.ini`：`tpc_unlock = all-off`、`i_know_what_i_am_doing = 3`；未启用 ReBAR。
- 厂态：6/6 GPC 活动，**20/24 TPC = 40/48 SM**；`GPC0.TPC0`–`GPC3.TPC0` 四个健康 `[OFF]`（`OPT=1, CTRL=0, DEF=0, CP=0`），0 DEF/0 RECONF。
- 解锁后：`TPC-EDIT RESULT OK - active TPC 20 -> 24, SM 40 -> 48; EN_SW_OVERRIDE=1`；Windows `ssdiag 0.9.13`：`GR_UNIT_TPC sum=24 MATCH`、`VERDICT [turing]: UNLOCKED`、canary intact、6 GPC 全 `4 TPC / 8 SM`；CUDA Driver API 40→48 SM（2560→3072 CUDA）；Quadro `0x409654=0x03900888`/READOUT_0 `0x3c0`、SS `0x88888888/0x8/READOUT=0` 同 boot 生效。
- 性能（报告者自述，无原始 3DMark 文件）：受控 Time Spy A/B（215 W、默认频率）显卡 10,211→11,279（+10.46%）、总分 10,697→11,684（+9.23%）、CPU +0.16%。无 Tensor FP16 GEMM A/B、无 `%smid`、无长稳/S3/S4；两次引导保持 48 SM。
- 与 [d358-1e84-2070s-tpc](evidence/d358-1e84-2070s-tpc/README.md)（3 OFF + 1 DEF，40→46 SM）同型号但缺口构成不同，说明 40 SM 必须逐卡读回。

### D#358 评论 20801892 + issue #363（2026-12-27，RTX 2080 Ti 1 OFF + 1 DEF）

- 归档：[`docs/evidence/issue363-1e07-2080ti-1off-1def/`](evidence/issue363-1e07-2080ti-1off-1def/README.md)。
- 卡：RTX 2080 Ti 11 GB（TU102；PCI ID/VBIOS/平台未提供），显存 352-bit / 11 GB；CUDA 12.9，Windows `ssdiag 0.9.0`；工具版本/`tx.ini` 未注明（引用 v2.3.0-rc5 发布说明作分类依据）。
- 基线（D#358 评论 20801892）：`ssdiag 0.9.0` 只读、`NOT_UNLOCKED`、拓扑 36 格全可读；6/6 GPC 活动；GPC0.TPC0 健康 `[OFF]`，GPC5.TPC1 `[DEF]`；34/36 TPC = 68/72 SM。
- 解锁后：Windows ssdiag + CUDA + NVML 三方确认；SS 解除；GPC0.TPC0 OFF→ON、DEF 保持；**35/36 TPC = 70/72 SM**，CUDA 核心 4352→4480；显存位宽/容量不变（矩阵：GPC0–GPC4 全 ON，GPC5 仅 TPC1 DEF）。
- 性能（Issue #363）：CUDA 12.9/cuBLAS 8192×8192，6 轮中位 **FP16 Tensor（FP16 累加）95.76 TFLOPS**、**FP16 Tensor（FP32 累加）94.41 TFLOPS**、普通 FP32 13.50 TFLOPS；最高采样 39 °C / 303.4 W；正确性抽检通过；无锁定态同条件基线（无法算倍率），长期稳定性待验证。
- 意义：2080 Ti 第三类缺口形态——2 OFF（#362，34→36/72 SM）、1 OFF+1 DEF（本卡，34→35/70 SM）、2 DEF（`tu102-2080ti-def-tpc-1226`，无回收）；`all-off` 只回收健康 OFF。限制：无原始 `loader.log`/完整 ssdiag、无锁定 A/B/时钟/长稳、未提 ReBAR/BAR1。

### D#358 评论 20887965（2026-12-29，Gigabyte RTX 2080 Ti `1e07` 1 OFF + 1 DEF）

- 归档：[`docs/evidence/d358-1e07-jokubasver-1off1def-1229/`](evidence/d358-1e07-jokubasver-1off1def-1229/README.md)。
- 卡：Gigabyte RTX 2080 Ti `10de:1e07`（SUBSYS `37AC1458`，`PMC_BOOT_0=0x162000a1`，VBIOS `90.02.0b.40.6b`）；ASUS TUF GAMING X570-PLUS (WI-FI)（BIOS 5044，改 NvStrapsRebar）+ Ryzen 9 5950X，Win11 26H2 `26300.10251`，驱动 621.47 GSP（`EnableGpuFirmware=1`），SB/HVCI OFF。
- 工具：官方 **v2.3.0-rc6**（12 写 all-gates payload `fnv1a32=0xa3e49685`）+ `ssdiag 0.9.13`；`tx.ini`：`tpc_unlock = all-off`、`output = ultrafast`、`i_know_what_i_am_doing = 3`；SS/Quadro 默认 ON。
- 厂态：34/36 TPC = 68/72 SM；`GPC0.TPC0` 健康 `[OFF]`，`GPC1.TPC4 [DEF]`（`STATUS/OPT/DEFECTIVE/DISABLE_CP=0x10`）。
- 解锁后：`VERDICT turing UNLOCKED`、canary intact、SS `0x88888888/0x8`、READOUT 0；**35/36 TPC = 70/72 SM**，DEF 保留；Quadro `0x03900888`/READOUT_0 `0x3c0`；NvStrapsRebar 16 GiB BAR1（`base=0x7800000000`, `live_idx=14`, `0xbc0=0x00000e01`）交棒后保持；GPU-Z 4480 shaders。
- 限制：单卡单次、无性能/长稳、仅 ssdiag 文本节选；默认日志慢速 USB 每次 FAT32 flush 约 1.47 s，`output=ultrafast` 整轮 23.7 s（含 3 s 倒计时）。

### D#428（2026-12-30，RTX 2080 Ti 22GB `1e07` X570，rc6 免 U 盘）

- 归档：[`docs/evidence/discussion428-2080ti-22g-x570-1230/`](evidence/discussion428-2080ti-22g-x570-1230/README.md)。
- 卡：RTX 2080 Ti 22GB 魔改，TU102 `10de:1e07`（SUBSYS `11017377`，VBIOS `90.02.17.40.7c`，die `0x162`）；ASUS ROG CROSSHAIR VIII HERO (WI-FI) BIOS 5601 + Ryzen 9 5900X + 64 GB，Win11 Pro Insider `26320` + 驱动 621.47 GSP，SB/HVCI OFF。
- 工具：官方 v2.3.0-rc6 + 12 写 all-gates payload（SHA `91065d95…`）；内置 1 GiB FAT32 分区免 U 盘引导；`tpc_unlock = all-off`、`rebar = 14/9`、`rebar_realloc = best-effort`、`rebar_then_tx = true`。
- 结果：GPC0/GPC1 各 1 个干净 OFF → **34→36 TPC / 68→72 SM**；`SHADOWS restored=8 failed=0 non_overridable_dropped=2`、`EN_SW 0→1`；CUDA `MULTIPROCESSOR_COUNT=72`；ReBAR 16 GiB 孔径 + 32 GiB 广告顶档（`ctl 0x00000e01`，Stage B 重定位 `0x1800000000`）；Quadro `0x409654=0x03900888`/READOUT_0 `0x3c0`；canary intact。
- 限制：Windows ssdiag 报 `StartService win32 1450`，TPC 矩阵取自 EFI `loader.log`；无性能/长稳/S3/S4；报告者提醒 `rebar=15/9` 不安全（14/9 稳定）、`all-off-def` 勿用；免 U 盘为社区非官方形态。

### issue #474（2026-12-30，MSI RTX 2080 Ti Duke OC 11GB + X570）

- 归档：[`docs/evidence/issue474-1e07-x570-70sm-1230/`](evidence/issue474-1e07-x570-70sm-1230/README.md)。
- 卡：MSI GeForce RTX 2080 Ti Duke OC 11GB，TU102 `10de:1e07`（SUBSYS `37101462`，BDF `09:00.0`，VBIOS `90.02.17.00.2e`，`PMC_BOOT_0=0x162000a1`）；ASRock X570 Phantom Gaming 4（BIOS P5.60，2024-01-18）+ Ryzen 7 5800X3D + 32 GiB（2×16 GiB @3733），Win10 22H2 `19045.7943` + 驱动 621.47 LEGACY，`EnableRuntimePowerManagement=0`；主板 BIOS 经 NvStrapsReBar 魔改，ReBAR 16 GiB（`live_idx=14`）。
- 工具：官方 **v2.3.0-rc7**；`tx.ini` `i_know_what_i_am_doing=5`、`tpc_unlock=all-off`、`preserve_log`（无 `rebar` 键）；ssdiag 0.9.14。
- 结果：BEFORE 34/36 TPC = 68/72 SM（1 fuse/OFF + 1 DEF）→ AFTER **35/36 TPC = 70/72 SM**（0 fuse/OFF、0 RECONF、1 DEF 保留在 `GPC4.TPC3`，`GPC4 STATUS/OPT/DEFECTIVE/DISABLE_CP=0x8`）；`GR_UNIT_TPC sum=35`、`STATUS_OPT_TPC_GPC active=35/36 MATCH`、`EN_SW_OVERRIDE=1`；`VERDICT turing UNLOCKED`、canary intact、SS `0x88888888/0x8`/READOUT 0、Quadro `0x03900888`/READOUT_0 `0x3c0`；GPU-Z 4480 shaders、ReBAR Enabled。
- 注记：报告者 `tx.ini` 未配置 `rebar`；无 ReBAR / NvStrapsReBAR 兼容为预期行为，已有 NvStrapsReBAR 时无需再使用本项目的 ReBAR 解锁臂。限制：无 EFI `loader.log`、无性能 A/B/长稳/S3/S4；BEFORE 仅正文摘要，AFTER 为 `ssdiag_log_2.txt` 全文。

### D#358 评论 20878295（2026-12-29，RTX 2080 Ti 11GB `1e04`）

- 归档：[`docs/evidence/d358-1e04-q1656016531-1229/`](evidence/d358-1e04-q1656016531-1229/README.md)。
- 卡：RTX 2080 Ti 11GB，TU102 `10de:1e04`（SUBSYS `8550103C`，11264 MiB，VBIOS `90.02.17.00.a4`），驱动 621.47；平台未给。
- 开核后 `ssdiag 0.9.0`：`GR_TOPO=0x0b060006`、`STATUS_OPT_GPC=0`（`active_mask=0x3f`）、`GR_UNIT_TPC sum=36`、`STATUS_OPT_TPC_GPC 36/36 MATCH`、`EN_SW_OVERRIDE=1`、`VERDICT turing UNLOCKED`；`OPT_GPC_DISABLE`/`OPT_GPC_DEFECTIVE` 读回 `0xbadf…` 不可读。
- 限制：报告者称前态 34/36 TPC = 68/72 SM（2 OFF、0 DEF），但**仅附开核后 ssdiag 节选**；工具版本/`tx.ini`/原厂矩阵/原始日志缺失；无长稳/性能。

### issue #478（2026-12-31，移动 GTX 1650 `1f9d` TU117M + Lenovo 82K1 / Fedora 45）

- 归档：[`docs/evidence/issue478-1f9d-tu117m-fedora-16sm-1231/`](evidence/issue478-1f9d-tu117m-fedora-16sm-1231/README.md)。
- 卡：NVIDIA GeForce GTX 1650 Mobile / Max-Q，TU117M `10de:1f9d`（SUBSYS `17aa:3a5b`，`PMC_BOOT_0=0x167000a1`，VBIOS `90.17.7C.00.09`，4 GB GDDR6，原厂未改）；Lenovo `82K1`（`LNVNB161216`）+ i5-11300H + 24 GB DDR4 @3200，BIOS `H4CN37WW(V2.06)`（2024-06-18）；Fedora 45 / kernel `7.3.11-300.fc45` / NVIDIA Open 620.85.02（GSP active）；混合/MUXless（Intel Iris Xe 主显 + headless dGPU）；F12 U 盘启动，Secure Boot OFF，ReBAR OFF（BAR1 256 MiB）。
- 工具：官方 `v2.3.0-rc7`（zip SHA-256 `679641cc…`）；`tx.ini`：`tpc_unlock=all-off`、`preserve_log=true`、`select_bdf=0000:01:00.0`；无 ReBAR 臂。
- 读回：BEFORE 7/8 TPC = 14/16 SM（仅 `GPC0.TPC0` 健康 OFF，`OPT=0x01`，CTRL/DEF/DISABLE_CP=0；GPC1 4/4；0 RECONF/DEF；L2 4/4；无速率钳制）。EFI 两轮全绿：`STATUS [0x31,0x30]→[0x30,0x30]`、`active_tpcs 7→8`、`active_sms 14→16`、`PTOP_FS 1→0`、`EN_SW_OVERRIDE=1`；`POST-FLR verified`、`POST-GOP gates=[0xffffffff,0xffffff8f,0xffffffff,0xffffffff] open=false (informational)`、canary intact、FINAL clean。
- 系统内验证：Run #1（RTD3 ON，`NVreg_DynamicPowerManagement=3`）驱动正常但 CUDA 报 14 SM/7 TPC/896（dGPU 进 D3cold 后易失覆盖被洗）；Run #2（RTD3 OFF，`NVreg_DynamicPowerManagement=0x00` + `dracut -f`）CUDA `SM_COUNT=16, TPC_COUNT=8, CUDA_CORES=1024`；PTX `%smid` 2,048 blocks 唯一 SMID 0..15 各 128 blocks、100,000 次 LCG `MATH_MISMATCHES=0`；FP32 soak 3.67–3.68 TFLOPS @1785/6000 MHz（~33 W，peak 45.1°C，0 mismatch）。
- 观察项：post-FLR `XVE_B_PLM` 回到 `0xffffff8f` 而另三门保持 `0xffffffff`，仍通过验证且 16 SM 上线。限制：无 Windows/ssdiag、无解锁后 BAR0 dump、无 ReBAR/S3/长游戏/VRAM 压测；仅正文节选 `loader.log`（报告者愿补全）；无同会话锁定基线/Tensor Core。

### issue #487（2026-12-31，GTX 1650 4 GB TU116 `2188` 外接 + MetaCube M11）

- 归档：[`docs/evidence/issue487-2188-tu116-gpc0-24sm-1231/`](evidence/issue487-2188-tu116-gpc0-24sm-1231/README.md)。
- 卡：NVIDIA GeForce GTX 1650 4 GB（非 SUPER），TU116 A1 `10de:2188`（SUBSYS `218810DE`，BDF `01:00.0`，VBIOS `90.16.5b.00.82`，PCIe 3.0 ×4 外接）；METAPHYUNI MetaCube M11 Series-PHX + Ryzen 7 7840HS / Radeon 780M；Win11 26H2 `26300.10251` + 驱动 621.40 LEGACY。
- 工具：官方 `v2.3.0-rc7` U 盘 + `ssdiag 0.9.14`。
- 读回：stock **7/12 TPC = 14/24 SM**（`STATUS_OPT_GPC=0x39` disabled 0x1 / active 0x6；`OPT_GPC_DISABLE=0x1` 使 GPC0 整组 4 TPC 关闭；`GPC1.TPC0` `OPT=1` 健康 cut；GPC2 4/4；0 DEF/CP/RECONF；`GR_TOPO=0x04020002` gpc_count=2、`RING_ENUM_GPC=2`）。另一独立 boot 为 8/12 TPC=16/24 SM（仅 GPC1.TPC0 回收，无该次日志）。rc7 主 boot：`GPC-LEVEL DISABLE 0x1→0x0`、`STATUS [0x3f,0x31,0x30]→[0x30,0x30,0x30]`、`active_tpcs 7→12`、`active_sms 14→24`、`STAT_GPC 0x39→0x38`、`PTOP_FS 0x3f→0x1c`、`RESULT OK`；`POST-FLR-TU11X GPC-TPO VERIFIED active_gpcs=3`（`GR_TOPO=0x4020003`、`RING_ENUM_GPC=3`、`STAT_GPC=0x38`）、`FINAL complete`。
- 系统内：Windows 测试前后 `ssdiag` 均 3/3 GPC、12/12 TPC、24/24 SM、`VERDICT UNLOCKED`，CUDA 24 SM；30 分钟 CUDA 校验 2,332,687 launches / 1,791,503,616 blocks、SMID 0–23 全覆盖、整数/FP32 0 mismatch、PASS；ReBAR FAIL（BAR1 256 MiB）。
- 限制：无性能 A/B；仅脱敏摘录，无完整 `loader.log`/原始 full ssdiag/tx.ini（GPC 级清除与 `gpc_unlock` + `tpc_unlock` 两段流程一致）；单卡/单负载/外接 PCIe 3.0 ×4。

### issue #490（2026-12-31，GTX 1660 SUPER `21c4` + MSI X570 GODLIKE）

- 归档：[`docs/evidence/issue490-21c4-1660s-22to24sm-1231/`](evidence/issue490-21c4-1660s-22to24sm-1231/README.md)。
- 卡：NVIDIA GeForce GTX 1660 SUPER，TU116 A1 `10de:21c4`（SUBSYS `13D310DE`，BDF `2f:00.0`，VBIOS `90.16.42.00.01`，6144 MiB GDDR6 192-bit，125 W 墙）；AMD Ryzen 9 5950X / MSI MEG X570 GODLIKE（MS-7C34，BIOS `1.L0`）/ 32,685 MiB；Win11 26H2 `26300.10251` + 617.14 LEGACY；SB OFF / HVCI ON / ReBAR OFF（BAR1 256 MiB）。
- 工具：官方 `v2.3.0-rc7` tu11x 四门金标（fnv `0xe85c5bef`）；`tx.ini`：`quadro=false`、`tpc_unlock=GPC0.TPC0`；内部 NVMe FAT32 数据分区 `F:` + MSI F11 一次性菜单，未改 NVRAM/ESP。
- 读回：stock 11/12 TPC = 22/24 SM，仅 `GPC0.TPC0` 健康 OFF（`STATUS=0x31`、`OPT=1`、DEF/CP=0）；rc7 `STATUS [0x31,0x30,0x30]→[0x30,0x30,0x30]`、`active_tpcs 11→12`、`active_sms 22→24`、`PTOP_FS 1→0`、`GR_TOPO=0x06030003`/`RING_ENUM_GPC=3` 保持、`RESULT OK`；`POST-FLR verified`、canary intact、`POST-GOP intact`、FINAL/链载成功。同启动 Windows CUDA 24 SM / `%smid` 0–23 全覆盖；`ssdiag 0.9.14` `VERDICT UNLOCKED`、`EN_SW_OVERRIDE=1`、`GEN3_SPEED_DISABLE=0`、`XP3G_OVR0=1`、`LCAP=0x00453d03`/`LCAP2=0x0e`、12/12 MATCH、canary intact；GPU-Z 1408→1536 shaders / 88→96 TMU。
- A/B（跨启动，同驱动/BIOS/125 W）：FurMark 均值 4902.5→5212（+6.31%）；Time Spy 总分 6405→6698（+4.57%）、graphics 5970→6279（+5.18%）、CPU 对照 -1.31%；PyTorch FP32 4096³ +6.57%、8192³ +5.38%、D2D 持平；次日普通启动回 22 SM 确认易失。
- 限制：单卡/单平台/单次成功，A/B 跨启动；未测 S3/S4/长稳/逐 SM/GSP/SB ON/ReBAR/OC；完整日志/GPU-Z/3DMark/图表/`compat-profile.json` 已归档。

### issue #497（2026-12-31，Gigabyte GTX 1660 SUPER `21c4` + i5-13600KF / B760I）

- 归档：[`docs/evidence/issue497-21c4-1660s-gigabyte-win10-1231/`](evidence/issue497-21c4-1660s-gigabyte-win10-1231/README.md)。
- 卡：Gigabyte GeForce GTX 1660 SUPER，TU116 A1 `10de:21c4`（SUBSYS `1458:4012`，VBIOS `90.16.42.00.8A`，`PMC_BOOT_0=0x168000a1`，6 GB GDDR6 Micron 192-bit）；Intel Core i5-13600KF / MSI MPG B760I EDGE WIFI DDR4（MS-7D40，BIOS `1.H0`）/ 32,534 MiB；Win10 22H2 `19045.6466` + 621.47（`EnableGpuFirmware=1`，GSP 620.85.01）；Secure Boot ON（ssdiag）；ReBAR Disabled（BAR1 256 MiB）。
- 工具：官方 `v2.3.0-rc6`（未改源码）`make-usbroot.ps1 -Family 16`；`tx.ini` 22 B（`tpc_unlock = all-off`）；`v67-tu11x-four-plm.bin` 64,000 B fnv `0xe85c5bef`；一次性 UEFI USB 菜单启动，按 Enter 确认。
- 读回：stock 11/12 TPC = 22/24 SM，仅 `GPC0.TPC0` 健康 OFF（`STATUS=0x31`、`OPT=1`，DEF/CP=0）。`loader.log`（670 行）：首次 HIGH staging `MAILBOX0=0x89`、四门未落地，loader 自动 FLR+FWSEC 重新点火后 LOW band 重试成功（`MAILBOX0=0x0`，四门 PLM `0xffffffff`）；`TX execution verified`；`TPC-EDIT` `STATUS [0x31,0x30,0x30]→[0x30,0x30,0x30]`、`active_tpcs 11→12`、`active_sms 22→24`、`PTOP_FS 1→0`、`RESULT OK`；`POST-FLR verified`、canary intact、`POST-GOP intact`、FINAL complete。同 boot `ssdiag 0.9.13`：`VERDICT [turing]: UNLOCKED`、12/12 TPC = 24/24 SM、`GR_UNIT_TPC sum=12` MATCH、canary intact；`[FAIL] ReBAR 256 MiB`；GPU-Z 1408→1536 CUDA / 88→96 TMU / ROP 48。
- 性能（Time Spy v1.2，单次、跨启动；两组 621.47、无 OC）：原始 125 W 总分 6640 / Graphics 6004 / CPU 16651；解锁 +150 W 总分 7069 / Graphics 6423 / CPU 16441（**+6.46% / +6.98% / −1.26%**）；同时提高功耗墙 125→150 W，不能单归因 SM 解锁；正文报告 CUDA 24/24 SM、FP32 逐 SM 1000 轮与扩展 1800 s 0 错、OCCT 3×30 min 3D Adaptive + 60 min VRAM 0 错。
- 限制：单卡/单平台、每组单次跨启动，性能与寄存器读回同 boot 未确认；正文提到的 CUDA JSON 报告未上传（仅 3 个脚本 + loader.log + ssdiag.txt + 截图）；`tx.ini`/`gsp-gate.txt` 未附；旧版 rc6/ssdiag 0.9.13；未测 S3/S4/长稳/多游戏；Secure Boot ON（ssdiag）。

### discussion #493（2026-12-31，CMP 50HX TU102 `1e09` 首个实机）

- 归档：[`docs/evidence/discussion493-1e09-cmp50hx-tu102-70sm-1231/`](evidence/discussion493-1e09-cmp50hx-tu102-70sm-1231/README.md)。
- 卡：NVIDIA CMP 50HX，TU102-A1 `10de:1e09`（SUBSYS `10de:1554`，`PMC_BOOT_0=0x162000a1`，VBIOS `90.02.60.00.1A`，10 GB GDDR6 320-bit，PG150）；HUANANZHI X99-TF，Windows 11 x64 + 621.47（`TuringGSP=ON`）；同机 RTX 3070M（GA104）副卡/显示卡。
- 解锁路径：官方 `v2.3.0-rc7` 起步，后集成无 U 盘 `AdaUnlockDxe.efi`；12 写 TU10x all-gates `v67-tu10x-four-plm.bin`（SHA-256 正文截断 `91065d95…8b123`）+ 两段 PCIe FLR（Pass 1 fuse/GPC/TPC → FLR 拓扑重锁存 → Pass 2 FWSEC/Booter 重新点火）。
- 原厂：28/36 TPC = 56 SM（3,584 CUDA）；`STAT_GPC=0x08`（GPC3 整组 `[DEF]`，`PES3=0x7`），`STATUS_TPC`：GPC0 `0x01`（TPC0 harvested `[OFF]`）、GPC1 `0x20`（TPC5 `[DEF]`）、GPC2/4/5 `0x00`、GPC3 `0x3f`；显示熔丝仅 `DISPLAY_DISABLE=1`。
- Test 1（保留 GPC1.TPC5）：post-FLR `GR_TOPO=0xa050006`、`RING_ENUM_GPC=6`、`STAT_GPC=0`、`PES3=0`、`STATUS_TPC=[0,0x20,0,0,0,0]`，35/36 TPC = **70/72 SM（4,480 CUDA，280 TMU）**，超过桌面 RTX 2080 Ti 的 68 SM；GPU-Z/ssdiag `4480 Unified`、80 ROP/280 TMU、474.6 GTexel/s、TOPO CHECK consistent，FP16 Tensor 60–62 TFLOPS（56 SM 时 53）。`stress_70sm.cu` 两次热浸泡 P0（+150 MHz/1650 MHz cap/185 W + uncapped）：per-SM logic 70/70、WMMA 70/70；FP16→FP32 87.34/86.78 TFLOPS、INT8→INT32 33.24/32.48 TOPS、FP32 13.60/13.41 TFLOPS、GDDR6/L2 237.8/237.4 GB/s，0 errors/bit_diffs=0；Event Log 0 TDR。
- Test 2（同时打开 GPC1.TPC5）：可启动 36/36 TPC = 72 SM（4,608 CUDA，stock P0 1890 MHz/225 W），但 Phase 1 `0.4 s` 即报 `SM 62: 52914 errors`（其余 71/72 0 错）、WMMA `CUDA ERR 719`——`GPC1.TPC5` 为真缺陷，**70/72 SM 是本卡干净物理上限**，不外推到所有 50HX。
- 注意：UEFI 升 Gen3（`LNKCAP=0x453d03`/`LNKCAP2=0xe`）后 Windows 621.47 GSP 在 `gsp-ready` 回退 `PRIV_MISC_1`（`0x20342d00→0xe0b46d00`）、`FUSE_GEN23`（`0→1`）、`LNKCAP`（`0x453d03→0x453d01`）并消耗一次性 `XVE_LTSSM` latch；70 SM 整 GPC 解锁态下 OS Root Port Link Disable（Hot Reset）会报 Code 43（`CM_PROB_FAILED_POST_START`），WSL2/Hyper-V 活跃时可能触发 `Vid.sys` `0x1a (0x5100)` bugcheck，30HX / 40HX / 50HX 矿卡勿做 OS Hot Reset。
- 限制：无附件/原始 loader.log、ssdiag、Event Log、DXE 源码、stress 源码或 CUDA 结果，全部正文自述；`AdaUnlockDxe.efi`/两段 FLR 为报告者自定义集成，非主线默认流程；单卡；Gen3/GSP/Hot Reset 为单平台观察。

### D#358 评论 20914798（2026-12-30，GTX 1660 TU116 `2184` 单 DEF）

- 归档：[`docs/evidence/d358-2184-1660-def-20914798-1230/`](evidence/d358-2184-1660-def-20914798-1230/README.md)。
- 卡：GTX 1660，TU116 A1 `10de:2184`（VBIOS `90.16.25.00.5a`），Win10 22H2 + 617.42（GSP 615.78.05）。
- 读回：原厂 11/12 TPC = 22/24 SM，GPC2.TPC3 为受保护 `[DEF]`（`STATUS [0x30,0x30,0x38]`；`DEFECTIVE 0x2150c=0x8`、`DISABLE_CP 0x215f4=0x8`）；标准 rc7 TU11x 稳定保持 22/24 SM。
- 诊断 `tpc_unlock=all-off-def`：EFI 清 DEF 位得 12/12 TPC = 24/24 SM，但 Windows `nvlddmkm` Event 153 每约 5 s、黑屏挂死并强制关机；删 tx.ini 重启恢复 22/24 SM、无持久损伤。结论：`all-off-def` 仅诊断，受保护 DEF 不得作为日常目标。
- 同卡标准解锁 A/B（RTD3=0）无实测张量增益（cuBLAS FP16 GEMM 0.580 vs 0.511 TFLOPS、mma.sync f32acc 0.984 vs 0.877；SIMT FP16 11.2 / FP32 5.6）；GTX 1660/TU116 无 Tensor/RT Core，标准 Tensor 收益不适用。

### D#358 评论 20901887（2026-12-30，MSI RTX 2070 SUPER `1e84` 3 OFF + 1 DEF → 46 SM）

- 归档：[`docs/evidence/d358-1e84-2070s-20901887-1230/`](evidence/d358-1e84-2070s-20901887-1230/README.md)。
- 卡：MSI RTX 2070 SUPER Gaming X，TU104 `10de:1e84`（VBIOS `90.04.86.00.62`），驱动 621.47；MX-7 复涂、双风扇 80%。
- 读回（附件 `stock-matrix.txt` / `unlocked-matrix.txt`）：Stock 20/24 TPC = 40/48 SM（GPC0.TPC3 `[DEF]` + GPC1–3.TPC0 健康 `[OFF]`）；RC5 `all-off` 回收 3 个健康 OFF，GPC0 DEF 保留，**23/24 TPC = 46/48 SM**；BAR1 同时从 256 MiB 变为 8192 MiB。
- 性能（15 min 配对 + 独立矩阵基准）：FP32 +11.8%（9.125→10.200），FP16 +67.5%（38.639→64.702）；矩阵基准 FP32 +7.2–14.8%、FP16 +67.9–84.2%。SM +15% 但 BAR1/SM 同时变化，不能归因单一变量；stock 数据为 console 转录，仅 RC5 有逐次运行/遥测；单卡、无长稳/S3/S4/推理。
- 与 [D#358 评论 20905591](evidence/d358-1e84-truelysia02-4off-1230/README.md)（4 OFF/0 DEF→48 SM）同为 `1e84` 不同卡形。

### D#358 评论 20934856（2026-12-31，Galaxy RTX 2060 TU104 `1e89` 48/48 SM 截图）

- 归档：[`docs/evidence/d358-1e89-2060-galaxy-20934856-1231/`](evidence/d358-1e89-2060-galaxy-20934856-1231/README.md)。
- 卡：Galaxy RTX 2060，TU104 A1 `10de:1e89`（SUBSYS `1B4C:134D`，VBIOS `90.04.63.40.DE`），驱动 `32.0.16.3020` / 630.20 Beta，ReBAR Disabled。
- 截图读回：`TPC die TU104`、`PMC_BOOT_0=0x164000a1`、24/24 TPC = 48/48 SM、GPC0–5 全 `[ON]`、`STATUS=0x30`/`OPT/CTRL/DEF/CP=0`、`EN_SW_OVERRIDE=1`、`VERDICT [turing]: UNLOCKED`、canary intact；`[FAIL] ReBAR 256 MiB live_idx=8`。
- 限制：只有 GPU-Z 与 ssdiag 两张截图，无 loader.log/ssdiag 原文/tx.ini/loader 版本/解锁前矩阵/性能；无法判定 48/48 SM 的来源。与 #137/#201/#219/#415/#469 同 ID 不同板卡。

### discussion #501（2026-12-31，Quadro T1000 Mobile `1fb9` 只读 14/16 SM，单 DEF）

- 归档：[`docs/evidence/discussion501-1fb9-quadro-t1000-mobile-14sm-1231/`](evidence/discussion501-1fb9-quadro-t1000-mobile-14sm-1231/README.md)。
- 卡：NVIDIA Quadro T1000 Laptop（TU117 `10de:1fb9`，SUBSYS `1028:09c3`，VBIOS `90.17.42.00.44`，4 GB VRAM，报告拓扑 14 SM / 896 CUDA）；Dell Precision 7550 + Windows 11 25H2 + NVIDIA 596.86；`ssdiag 0.9.14` 只读（未制盘、未跑 EFI/TX、无写入、未解锁）。
- 读回：满 die 2 GPC × 4 TPC × 2 SM = 8 TPC / 16 SM；**7/8 TPC = 14/16 SM**。GPC0 `STATUS=0x34`、`OPT=DEFECTIVE=DISABLE_CP=0x4` → `GPC0.TPC2 [DEF]`（受保护缺陷），GPC1 4/4 `[ON]`；cuts 0 fuse/OFF、0 RECONF、1 DEF；`GR_UNIT_TPC sum=7` 与 `STATUS_OPT_TPC_GPC active=7/8 MATCH`；`VERDICT [turing]: NOT_UNLOCKED`；`can_rebar=no`（BAR1 256 MiB live）、TU11x Gen3 policy FAIL（只读状态记录）。截图显示 `PMC_BOOT_0=0x167000a1`、`TPC die TU117`、`TOPOLOGY CHECK ... consistent`。
- 判读：本卡无健康 OFF/RECONF，标准 `tpc_unlock=all-off` 只清活动 GPC 内 `DEF=CP=0` 的健康 OFF、保留 DEF，因此当前主线路径没有可回收 TPC；强开受保护 DEF（如 `all-off-def`）仅诊断，受保护 DEF 可能是真实缺陷，不作日常目标。该样本 14 SM / 896 CUDA 与旧表 12 SM / 768 CUDA 规格列不同，按 SKU/逐卡读回处理，不能把 12 或 14 外推到全部 `1fb9`/T1000 Mobile。
- 限制：仅正文 + 1 张 ssdiag 截图，无原始文本日志；单卡单次只读，无解锁/性能/长稳；Secure Boot/HVCI/ReBAR 开关等未记录。

### discussion #502（2026-12-31 报；2027-01-01 更新，EVGA RTX 2060 TU106 `1f08` 15→18 TPC / 30→36 SM）

- 归档：[`docs/evidence/discussion502-2060-tu106-36sm-1231/`](evidence/discussion502-2060-tu106-36sm-1231/README.md)。
- 卡：EVGA RTX 2060 6 GB，TU106 A1 `10de:1f08`（SUBSYS `3842:2062`，BDF `0a:00.0`，VBIOS `90.06.69.00.39`，`PMC_BOOT_0=0x166000a1`）；官方 v2.3.0-rc7 EFI U 盘，`tx.ini` `i_know_what_i_am_doing=5` + `tpc_unlock=all-off`；驱动 610.88 DCH。
- 读回：满 die 18 TPC/36 SM；原厂 `STATUS=OPT=[0x1,0x1,0x1]`、`DEFECTIVE=DISABLE_CP=0`（GPC0/1/2.TPC0 三个健康 OFF，0 DEF/RECONF，无整 GPC 禁用）；`PLAN auto=all-off` 解析 `resolved_unlock=[1,1,1]` → 15→18 TPC / 30→36 SM，`STATUS/OPT→0`，SS0/SS1/Quadro/8 门/FLR skipped/POST-GOP/canary/BME/FINAL complete；系统内 GPU-Z 截图 2304 Shaders/48 ROP/144 TMU，同图 ssdiag 窗口 18/18 TPC、0 cuts、`UNLOCKED`/canary intact（旧版 `TPC reverse shadow` 行前缀 FAIL，口径未核实）。
- 性能：Bright Memory 65→70 FPS（约 +7.7%，单次）；`rebar_then_tx=1` EFI 拒绝启动（无该轮日志）。
- 限制：无完整 ssdiag 文本/锁定态/长稳/S3/S4/时钟功耗温度/PROM hash；应用层游戏单次。与 #515/#516/#547 的 30→36 SM 三个健康 OFF 形态一致。

### issue #508（2026-12-31，Palit RTX 2070 SUPER `1e84` 40→46 SM + ReBAR 8192 MiB）

- 归档：[`docs/evidence/issue508-1e84-2070s-rebar-preload-1231/`](evidence/issue508-1e84-2070s-rebar-preload-1231/README.md)。
- 卡：Palit RTX 2070 SUPER 8GB，TU104 A1 `10de:1e84`（VBIOS `90.04.76.80.3B`）；ASUS TUF GAMING B660M-PLUS WIFI D4 + i9-12900K + 32GB DDR4，Win11 26H2 + 610.88（GSP 610.57.01）；官方 v2.3.0-rc7 + `ssdiag 0.9.14`，`tpc_unlock=all-off`、`quadro=true`、`rebar=auto`、`rebar_realloc=best-effort`、`preload=true`。
- 读回：20→23 TPC / 40→46 SM / 2560→2944 CUDA；Quadro `0x03900888`、READOUT_0 `0x2f3→0x3c0`、SS0/SS1、FEAT_PLM `0xffffffff`、canary intact、BAR1 8192 MiB（size_idx 13）；GPU-Z 2944 CUDA/184 TMU/ReBAR Enabled；仍有 1 个原厂禁用 TPC（逐 TPC 分类未报）。
- ReBAR 黑屏：无 `preload=true` 时 512 与 8192 MiB 均在 `CHAIN: reconnect pass` 黑屏；维护者回复定位为 rc7 SBR 只恢复 fn0、sibling BAR/ROM/COMMAND 被复位，`main@ea484587` 已加快照/恢复+settle，release 附 `eff9db65…` 测试二进制待复测。
- 限制：单卡单次、无长稳/Tensor A/B/Quadro 应用测试；未附原始 `loader.log`。

### issue #515（2026-12-31，RTX 2060 Mobile `1f51`：首个公开 30→36 SM）

- 归档：[`docs/evidence/issue515-1f51-2060m-36sm-1231/`](evidence/issue515-1f51-2060m-36sm-1231/README.md)。
- 卡：RTX 2060 Mobile 6GB，TU106BM `10DE:1F51`（die `0x166`，SUBSYS `77101558`，VBIOS `90.06.2d.00.c2`），Clevo P7xxTM(1)/i7-9700K，Win11 26H2 + 591.59（GSP 590.48.01，RTD3=0），独显直连；官方 v2.3.0-rc7 + `ssdiag 0.9.14`，`tpc_unlock=all-off`、`quadro=false`、`rebar=0/0`。
- 读回：原厂 15/18 TPC=30/36 SM（GPC0/1/2.TPC0 健康 fuse/OFF，0 DEF/RECONF）；EFI 15→18 TPC / 30→36 SM、8 门开、canary intact、handoff 绿；in-OS `UNLOCKED` + canary intact + 18/18 TPC=36/36 SM + 2h15m 保持，CUDA 36 SM、GPU-Z 2304 shaders。
- 限制：单卡单次、无性能 A/B/S3/S4/长稳/冷启重复；Quadro/ReBAR 主动关闭未测；独显直连平台。

### issue #516（2026-12-31，RTX 2060 `1f08` rc6 `all-off` 30→36 SM + 5 分钟逐位校验）

- 归档：[`docs/evidence/issue516-1f08-2060-36sm-1231/`](evidence/issue516-1f08-2060-36sm-1231/README.md)。
- 卡：RTX 2060 6GB TU106 `10de:1f08`（SUBSYS `12FD10DE`，VBIOS `90.06.30.00.75`），i3-10100F / Gigabyte H510M H / Win11 26H2 + 621.47 GSP 620.85.01（RTD3=0、SB off、BAR1 256 MiB）；官方 v2.3.0-rc6 + `ssdiag 0.9.14`。
- 读回：Run A 无 tx.ini 仅 SS 仍 30/36 SM；Run B/C `tpc_unlock=all-off` 后 GPC0/1/2.TPC0 3 健康 OFF 回收、0 DEF → 15→18 TPC / 30→36 SM；EFI `RESULT OK`、`STATUS [1,1,1]→[0,0,0]`、8 门开、canary intact；in-OS `UNLOCKED` + 18/18 TPC + PyTorch 36 SM；5 min FP16 GEMM + 2048² FP32 逐位 411 checks 0 mismatch。
- 限制：性能各状态单次跨 boot、时钟未匹配；无峰值温度/长稳/S3/S4/游戏；烧机仅一次。

### issue #517（2026-12-31，RTX 2060 TU104 `1e89` 0 DEF 30→48 SM；Run 2 ReBAR 挂死）

- 归档：[`docs/evidence/issue517-1e89-2060-tu104-48sm-1231/`](evidence/issue517-1e89-2060-tu104-48sm-1231/README.md)。
- 卡：RTX 2060 6GB TU104-150 `10de:1e89`（SUBSYS `1E8910DE`，VBIOS `90.04.63.40.28`，160 W），MSI B450M MORTAR MAX / Ryzen 5 3600 / Win10 22H2 + 580.88 LEGACY；官方 v2.3.0-rc7 + `ssdiag 0.9.14`。
- Run 1（`gpc_unlock=all-off`、`tpc_unlock=all-off`）：原厂 15/24 TPC=30/48 SM（GPC0 整组 OFF + GPC1–5.TPC0 OFF，0 DEF/CP）→ **24/24 TPC=48/48 SM（6/6 GPC、3072 CUDA）**；FLR + POST-FLR `active_gpcs=6`、Pass2/FEAT/SS/Quadro/canary/native GOP/StartImage 全绿；in-OS `UNLOCKED`、24/24 TPC 全 ON、2×60 s FurMark 51–53°C 0 异常。
- Run 2 仅加 `rebar=auto` + `rebar_realloc=best-effort`：TX/Pass2 绿，但 `GPU-SBR` 后 `CHAIN: reconnect pass` 挂死（SBR sibling xHCI `26:00.2` 被复位），复现两次；修复 `main@ea484587` + 预编译 `eff9db65…` 待复测。
- 限制：Run 1 无 ReBAR、短测无性能 A/B/长稳/S3/S4；Run 2 未进 Windows；与 #415（44 SM/2DEF）同为 TU104 独立成功样本。

### issue #523（2026-12-31，RTX 2060 `1f08` rc7 默认流程 30 SM 不变，未配 `tpc_unlock`）

- 归档：[`docs/evidence/issue523-1f08-2060-quadro-only-1231/`](evidence/issue523-1f08-2060-quadro-only-1231/README.md)。
- 卡：RTX 2060 6GB TU106 `10de:1f08`（SUBSYS `1F0810DE`，VBIOS `90.06.2e.40.a8`），i5-9600K / MSI B360M PRO-VDH / Win11 25H2 + 621.01 GSP。
- 结果：官方 v2.3.0-rc7 默认流程仅写 Quadro `0x03900888`/READOUT_0 `0x2f3→0x3c0` 与 SS0/SS1，FLR skipped，canary intact；OS 无 Code 43/12，仍 30 SM/1920 CUDA；ssdiag `STATUS_OPT_GPC=0x7`、tpc=5/slot、fuse/OPT 读 `PRIV_VIOLATION`、PCIe Gen2 x16。
- 判读：未加 `tpc_unlock=all-off` 故不改 TPC；`PRIV_VIOLATION` 是只读门限读数，不能判硬件失败；3 个缺口未分类，无性能；下一步加配置重跑。

### issue #524（2026-12-31，RTX 2080 `1e87` Secure Boot ON Tensor 解锁，无 TPC 变更）

- 归档：[`docs/evidence/issue524-1e87-2080-tensor-secureboot-1231/`](evidence/issue524-1e87-2080-tensor-secureboot-1231/README.md)。
- 卡：RTX 2080 8GB TU104 `10de:1e87`（SUBSYS `1E8710DE`，VBIOS `90.04.0b.00.95`），Ryzen 7 9800X3D / ASUS ROG STRIX B850-G / Win11 25H2 + 621.01 GSP；官方 v2.2.1 + 自签 db 证书签名 BOOTX64.EFI（Secure Boot 保持 ON）。
- 读回：PLM `0x409650` `0xffffff8f→0xffffffff`、SS0 `0x409664` 写 `0x88888888`、SS1 `0x40966c` `6→8`、READOUT `0x409668` `0x00400080→0`、CANARY `0→0x0164c0de/0x0165cafe`、`UNLOCKED`、PCIe Gen3 x16 保持；FP16/FP32acc 70.1 TFLOPS（clamped 上限约 42）、FP16/FP16acc 68.9；报告者称本卡无 floor-swept SM，无 TPC 解锁，BF16 不适用。
- 限制：无 `loader.log`、无锁定基线、单卡单轮 50 iters；无长稳/应用/S3/S4；v2.2.1 未跑 ReBAR 事务，与 #518 条件不同。

### issue #538（2026-12-31，ASUS TUF GTX 1650 GDDR6 TU106 `1f0a` 14→24 SM）

- 归档：[`docs/evidence/issue538-1650-tu106-24sm-1231/`](evidence/issue538-1650-tu106-24sm-1231/README.md)。
- 卡：ASUS TUF GTX 1650 GDDR6（TU106 版），`loader.log` 识别 `10de:1f0a` @ `0000:01:00.0`、SUBSYS `1043:879b`、`PMC_BOOT_0=0x166000a1` die `0x166`，4 GB（正文未列 VBIOS）；Windows 11 `10.0.26300`；官方 v2.3.0-rc7（built 2026-12-30）USB 默认流程，未改 `tx.ini`、未用 `all-off-def`。
- 读回：满 die 3 GPC×6 TPC=18 TPC/36 SM；原厂 `STATUS=[0x15,0x3f,0x5]`、`DEFECTIVE=DISABLE_CP=[0x0,0x3f,0x0]`；GPC1 全 DEF `0x3f` 跳过，GPC0 3→6、GPC2 4→6，`active_tpcs=7→12`、`active_sms=14→24`；`EN_SW_OVERRIDE=1`、FEAT_PLM `0xffffffff`、SS0 `0x88888888`/SS1 `0x8`/READOUT_1 0、默认 Quadro `0x03900888`、8 门 open、FLR skipped、canary intact、BME 恢复、FINAL complete。
- 限制：无 `ssdiag`/in-OS 寄存器读回、无 VBIOS/PROM hash；GPU-Z 1536 shaders + 单次 ArmA Reforger ~20→39 FPS、15+ min 游戏；规避睡眠/休眠；4 GB 显存瓶颈。

### issue #547（2027-01-01，RTX 2060 Mobile TU106 `1f15` 30→36 SM）

- 归档：[`docs/evidence/issue547-1f15-2060m-36sm-0101/`](evidence/issue547-1f15-2060m-36sm-0101/README.md)。
- 卡：NVIDIA RTX 2060 Mobile，TU106 `10de:1f15` @ `0000:01:00.0`，早期 sample PMC 全 1、early validation `0x166000a1` die `0x166`；ASUS FA506IV / Ryzen 7 4800H / Win11 Pro 26H2 / 617.14 + GSP 615.78.02 / SB off；SUBSYS/VBIOS 未记录。
- 读回：满 die 18 TPC/36 SM；原厂 `STATUS=OPT=[0x1,0x1,0x1]`、`DEFECTIVE=DISABLE_CP=0`（3 个健康 OFF，无整 GPC 禁用/0 DEF）；官方 v2.3.0-rc7 `tpc_unlock=all-off` 回收后 15→18 TPC / 30→36 SM；SS0/SS1/默认 Quadro/8 门 open、FLR skipped、canary intact、BME 恢复；OS GPU-Z 2304 CUDA / 288 Tensor / 144 TMU。
- 限制：无 `ssdiag`/in-OS 寄存器读回、无 PROM hash/性能/长稳/S3/S4；4 张图片未镜像；同 ID #467（不同平台/驱动）曾 TDR。

### issue #557（2027-01-01，GTX 1650 Mobile TU117 `1f99` 14→16 SM）

- 归档：[`docs/evidence/issue557-1f99-1650m-16sm-0101/`](evidence/issue557-1f99-1650m-16sm-0101/README.md)。
- 卡：NVIDIA GTX 1650 Mobile 4 GB，TU117 A1 `10de:1f99`（SUBSYS `17AA:3A45`，BDF `01:00.0`，VBIOS `90.17.72.00.50`，`PMC_BOOT_0=0x167000a1`）；Lenovo IdeaPad Gaming 3 15ARH05（82EY，BIOS `FCCN21WW`）/ Ryzen 5 4600H / Win10 22H2 `19045.7943` / 621.47 GSP、RTD3=0；官方 rc7 USB，`tx.ini` 单行 `tpc_unlock = GPC0.TPC0`。
- 读回：满 die 8 TPC/16 SM；原厂 `STATUS=[0x31,0x30]`、`OPT=[0x1,0]`、`DEF=CP=0`、GPC 层 0；`resolved_unlock=[0x1]` → 7→8 TPC / 14→16 SM、`PTOP_FS 1→0`；TU11x 标准 fuse-shadow 流程（selector/Quadro/FEAT skipped，SS0 0x27043040/SS1 0x6 厂值）；同 boot `ssdiag 0.9.14` `UNLOCKED` + 8/8 TPC=16/16 SM + 0 cuts + canary intact；GPU-Z 1024 Shaders；AIDA64 FP32 3189→3650（+14.5%）与核心比 1024/896=+14.3% 一致。
- 限制：锁定态只读仅正文未附；初始 sample PMC 全 1；PROM 未测无 hash；A/B 跨 boot 单轮未测钟/功耗/温度；无长稳/S3/S4/游戏。

### issue #558（2027-01-01，双机 RTX 2080 Ti `1e07` 11GB 68→72 SM + `1e04` 22GB 68→70 SM）

- 归档：[`docs/evidence/issue558-1e07-1e04-2080ti-dual-0101/`](evidence/issue558-1e07-1e04-2080ti-dual-0101/README.md)。
- 机位1：RTX 2080 Ti 11GB（`10de:1e07`，SUBSYS `37151462`，VBIOS `90.02.42.00.14`，330 W）；i9-12900K / MSI MPG Z690 EDGE TI WIFI DDR4（BIOS `A.O0`）/ Win11 26H2 `26300.10253` / 610.88 LEGACY（GSP N/A）/ Secure Boot ON Route A；`tx.ini` `tpc_unlock = all-off` + `chain_target_disk` + `i_know_what_i_am_doing = 3`；`STATUS [0x1,0x1,0,0,0,0,0]→[0×7]`，34→36 TPC / 68→72 SM（GPC0.TPC0、GPC1.TPC0 健康 OFF，0 DEF）；CUDA 72 SM / 4608，5 轮覆盖 72/72；无锁定态 `ssdiag`/loader.log/附件。
- 机位2：RTX 2080 Ti 22GB 改卡（`10de:1e04`，BDF `17:00.0`，VBIOS `90.02.30.40.50`，280 W）；MSI X299 SLI PLUS（BIOS `1.I0`）/ Ubuntu 26.04.1 / 7.0.0-56-generic / 595.112.13 GSP / Secure Boot ON Route B；`STATUS before=[0x1,0,0,0,0x10,0,0]`（GPC0.TPC0 健康 OFF、GPC4.TPC4 DEF/CP），`all-off` 跳过 DEF → 34→35 TPC / 68→70 SM（4480 CUDA），5 轮覆盖 70/70；无锁定态 `ssdiag`/loader.log/附件。
- 限制：仅正文摘要，0 附件/0 评论；无 `PMC_BOOT_0`/ROM hash；机位1 无性能，机位2 为 22GB 改卡 + 第三方 `scorpions-rebar`/`pci=realloc` 链载，BAR1 32 GiB 大于 VRAM；MSI 两机原生 ReBAR 均挂 `GPU-SBR`，与本表 TPC 解锁独立。

### issue #568（2027-01-01，RTX 2080 Ti `1e07` 34→36 TPC / 68→72 SM，2 个健康 OFF）

- 归档：[`docs/evidence/issue568-1e07-2080ti-72sm-0101/`](evidence/issue568-1e07-2080ti-72sm-0101/README.md)。
- 卡：RTX 2080 Ti 11GB，TU102 `10de:1e07`（SUBSYS `1B4C:A018`，VBIOS `90.02.17.40.15`，11264 MiB）；MSI Z790MPOWER + Intel ES 24C/24T + Win11 26H2 + 610.88 GSP 610.57.01；官方 v2.3.0-rc7 + `tx.ini` 仅 `tpc_unlock=all-off`。
- 读回：原厂 `GPC0.TPC0`、`GPC1.TPC0` 两个健康 OFF（0 DEF）→ 36/36 TPC / 72/72 SM / 4608 CUDA；同 boot `ssdiag 0.9.14` `UNLOCKED` + canary intact + `cuts 0`；`[FAIL] ReBAR` 为 ReBAR 未启用预期。
- 限制：完整 loader.log/ssdiag 留本机仅正文摘录；单次冷启、无性能/长稳/S3/S4/PROM hash。

### issue #569（2027-01-01，Gigabyte GTX 1650 TU106 `1f0a` 声称 14→36 SM，弱证据待补日志）

- 归档：[`docs/evidence/issue569-1f0a-1650-36sm-weak-0101/`](evidence/issue569-1f0a-1650-36sm-weak-0101/README.md)。
- 卡：Gigabyte GTX 1650 Windforce OC 4G GDDR6，TU106-A1 `10de:1f0a`（subvendor `1458:4126`，VBIOS `90.06.6F.00.6F`）；i5-12400F + Win11 + 621.47 GSP；rc7 `tx.ini` `relock=true`、`chain_boot=0005`、`chain_part_guid=…`。
- 声称：GPU-Z 2304 Shaders / 144 TMU / 288 Tensor / 36 RT、TPU validation `my9f`；但无 `loader.log`/`ssdiag`/TPC 矩阵/POST-FLR 读回，无法确认切口与全 36 SM 回收；与 #449 同型号先例相符但未验证，保持打开等待补日志。

### issue #571（2027-01-01，GTX 1650 TU116 `2188` Linux 14→24 SM 全 die 回收）

- 归档：[`docs/evidence/issue571-2188-1650-24sm-0101/`](evidence/issue571-2188-1650-24sm-0101/README.md)。
- 卡：MSI GTX 1650 D6 VENTUS XS OCV1 4GB GDDR6，TU116 A1 `10de:2188`（SUBSYS `1462:8d97`，VBIOS `90.16.5b.00.23`，`PMC_BOOT_0=0x168000a1`）；Athlon X4 840 + NixOS 26.11 / Linux 7.3.5 / nouveau GSP-RM 570.144 + NVK；本地 `main@36ee1616`（含 #536 修复）。
- 读回：原厂 GPC0 整行 OFF + GPC1.TPC0 OFF = 7 TPC / 14 SM / 896 CUDA（无 DEF）；`gpc_unlock=all-off` + `tpc_unlock=all-off` 后 12 TPC / 24 SM / 1536 CUDA；`POST-FLR-TU11X` verified；NVK `GRAPH_UNITS 0x702→0xc03`、逐 SM `gl_SMIDNV` 一致、10 min 负载 0 错误；热重启无 loader 回 stock；FP32 +57–59%。
- 限制：`loader.log` 591 行由评论恢复；无 diag/显示/游戏/温度/功耗；`LaneErrStat` 全 16 lanes flagged 未解释。

### issue #579（2027-01-01，ASUS GTX 1650 TU117 `1f82` 声称 896→1024 CUDA，弱证据附件 404）

- 归档：[`docs/evidence/issue579-1f82-1650-16sm-0101/`](evidence/issue579-1f82-1650-16sm-0101/README.md)。
- 卡：ASUS GTX 1650 TU117-A1 `10de:1f82`（SUBSYS `1043:86BA`，VBIOS `90.17:1c.00.cc`）；Ryzen 5 2600 + Win10 + 560.94 GSP；追加构建 `bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`，`tx.ini` `reconnect=off`、`tpc_unlock=all-off`、`gpc_unlock=all-off`。
- 声称 896→1024 CUDA（1 TPC），但正文链接的 `loader.log`/截图归档时 HTTP 404，仅存正文快照；无 ssdiag/TPC 矩阵/性能，保持打开等待重传。

### issue #582（2027-01-01，Tesla T10 `1e37` 纯只读：28/36 TPC=56/72 SM）

- 归档：[`docs/evidence/issue582-1e37-t10-readonly-0101/`](evidence/issue582-1e37-t10-readonly-0101/README.md)。
- 卡：Tesla T10 16GB，TU102GL `10de:1e37`（SUBSYS `137010DE`，VBIOS `90.02.41.00.01`）；Ryzen 5 2600 + Ubuntu 22.04.5 / Open 580.178.04 GSP；仅官方 rc7 只读 `diag-unlock.py`。
- 读回：READOUT 0 全速；GPC0.TPC0 健康 OFF（OPT=1，DEF/CP=0）；GPC2.TPC2 DEF/CP=0x4；GPC1 整组 DEF 但副本 `DISABLE_CP=0x22`（矛盾未解释）；0 RECONF、7 protected DEF；未解锁、非写入报告。

### discussion #584（2027-01-01，RTX 2060 6GB TU104 `1e89` 30→40 SM，GPC0 DEF 跳过，直连 PCIe Gen3 x4 eGPU）

- 归档：[`docs/evidence/discussion584-1e89-2060-tu104-40sm-egpu-0101/`](evidence/discussion584-1e89-2060-tu104-40sm-egpu-0101/README.md)。
- 卡：RTX 2060 6GB，TU104 `10de:1e89`（SUBSYS `134D10DE`，BDF `04:00.0`，VBIOS `90.04.63.40.b7`，160 W 默认/180 W 最大）；Lenovo ThinkPad + Ryzen 7 5700U + Win11 26H2 + 617.42 LEGACY；直连 PCIe Gen3 x4 eGPU；官方 rc7 + `tu10x` BADGE + 内置 1 GiB FAT32 数据分区。
- 读回：满 die 24 TPC/48 SM；原厂 `OPT=[0xf,1,1,1,1,1,0]`、`DEFECTIVE=DISABLE_CP=[0xf,0,0,0,0,0,0]`；GPC0 DEF 整组跳过，GPC1–5 五个健康 OFF 回收 → `OPT=[0xf,0,0,0,0,0,0]`、`STATUS [0x3f,0x31×5,0]→[0x3f,0x30×5,0]`、15→20 TPC / 30→40 SM / 1920→2560 CUDA；SS/Quadro/canary 读回正常；Gist `loader.log` 709 行。
- 限制：单卡单次；eGPU Gen3 x4；无锁定 A/B/长稳/S3/S4/PROM hash；ReBAR 未启用；Time Spy 8235 / 160 W / ~74°C。

## 读回与验证要点

- 先看 `STATUS_OPT_GPC` 的整 GPC 禁用 mask，再看每个活动 GPC 的 `STATUS_OPT_TPC_GPC` / `OPT_TPC_GPCx_DISABLE` / `DEFECTIVE` / `DISABLE_CP`；`all-off` 只对活动 GPC 内 `DEF=CP=0` 的 OFF 位生效。
- 建议顺序：先由 `ssdiag tpc` 预测可回收数 → 记录前后矩阵 → EFI `tpc_unlock = all-off` → Windows 侧 `ssdiag tpc` 与 CUDA `%smid`/驱动 SM 数复核。`all-off-def` 仅诊断：打开 DEF 通常会出 CUDA 错误（T10 风险臂），但 D#358 评论 20808230 的 2 张 2080 Ti 中出现 1 个 DEF（GPU0 `GPC0.TPC3`）72 SM 通过测试、1 个 DEF（GPU1 `GPC4.TPC1`）37 s 内 Xid 13/43——部分 DEF 可能可用但概率很小，绝不能当日常解锁目标。
- 本表是硬件潜力评估；TU11x 已于 v2.3.0-rc6 接入标准流程（具体回收以逐卡 OFF/DEF 为准），其他工作站/移动端卡仍需逐卡验证。
- **读回成功 ≠ 算力可用**：第 5 张 T10 的 GPC3.TPC2 强开后 58 SM、58/58 `%smid`、INT32 PASS，但 FP16 出 NaN/Inf、FP32 最大误差 51.74 并触发 Xid 31；GPC4.TPC2 强开后则在 `GSP_RM_ALLOC` 触发 PRI 超时 `0xbadf2025`、Xid 120/119/154 与 BMC Watchdog2 硬重启。DEF 位不能当日常解锁目标；该卡原厂 `READOUT_1=0x00000000` 已全速，56/72 SM 即物理上限。
