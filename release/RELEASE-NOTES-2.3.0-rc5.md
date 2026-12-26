# v2.3.0-rc5（2026-12-25）—— 预发布：20 系 all-gates 12 写默认 payload、volatile TPC 解锁/锁回、GPC 拓扑诊断与 ssdiag 0.9.0

**本版是 v2.3.0-rc4 之后的增量预发布（GitHub 标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。本版以 rc4 替换构建（L2 `guard` 取代 `_PRx` 电源契约门）为基线，合入 2026-12-25 的 20 系解锁升级与诊断改进；发布准备零 GPU 写入、零真实硬件事务。

## 一、今日升级内容

- **20 系 TU10x 默认切换为 12 写 all-gates 金标 payload**：`v67-tu10x-four-plm.bin` 默认镜像 SHA-256 `91065d95…`（FNV-1a32 `0xa3e49685`，fill `0xCBD`），包含 `FEAT_PLM`、`SS0`、`SS1`、`DEBUGCTRL_PLM`、`XVE_B_PLM`、`XP3G_PLM0`、`FLOORSWEEP_PLM`、`PMGR_E5C8_E2B0_E2B4_PLM` 共 8 扇 PLM 门以及 WPR2 HI/LO 清零；历史 2 写 `ss` 金标 `b0ec9029…` 保留，可通过 `-Tu10xPayload ss` / `--tu10x-payload ss` 选择。`assets-x86_64-{windows.exe,linux}` 已按当前源重建，支持 `generate-tu10x --golden all-gates|ss`；制盘脚本默认 all-gates 并记录 `tu10x_payload`，选择 `ss` 且同时启用 TPC 阶段时 loader 会在任何 GPU 事务前拒绝该卡。
- **Turing volatile TPC 解锁/锁回（`tpc_unlock` / `tpc_lock`）**：Row-0/1 re-sense + fuse-shadow 路径，支持 `all-off`（只解锁非缺陷 `[OFF]`，保护 `[DEF]`）、`all-off-def`（显式风险，连 DEF 一起解锁）、显式 `GPCx.TPCy` 列表与 `tpc_lock` 锁回（显式 lock 优先于自动模式）。无 PCI ID gate，按 `PMC_BOOT_0` 选择 TU102/TU104/TU106/TU116/TU117 几何；要求 TX 构建与 all-gates 12 写 payload；读回验证、Row-0 sense 恢复与失败回滚，绝不写 `FUSE_WDATA`/`CMD_WRITE`。易失（FLR 后存活、断电丢失）。已验证读回：TU106 2070 36→34 SM（CUDA `driver_sm_count=34`、34 个不同 `%smid`）；TU102 T10 `tpc_unlock = all-off` 28→29/29/30 TPC（56→58/58/60 SM，三卡实测；旧 T10 两活动缺口均 DEF 则 0 收益；早期旧耦合 `gpc_unlock` 读回的 28→33 TPC 因拓扑锁存陈旧被 Code 43 否决，不计作可用结果）；issue #342 的 RTX 2060 Mobile 30 SM 属同一 clean case（`STATUS_OPT_TPC_GPC 1/1/1`、`DEFECTIVE=0`、`DISABLE_CP=0`），且已由 @avada-z 通过 Windows 自签名宿主驱动移植实测 30→36 SM（`OPT/STATUS` 1/1/1→0/0/0，CUDA 36 SM/36 个 `%smid`，无需 UEFI 阶段）；详见第四节。DEF 位不是可用 SM：T10 打开 2 个 DEF TPC 后读回 30 TPC / 60 SM，但 CUDA 首核即 `CUDA_ERROR_ILLEGAL_ADDRESS`。2026-12-25 追加三张独立 T10 实测：`tpc_unlock = all-off` 分别回收 1/1/2 个健康 `[OFF]` TPC（28→29/29/30 TPC，56→58/58/60 SM），全部 `[DEF]` 保持保护、整 GPC 禁用行（GPC4/GPC5/GPC0）与 `STAT_GPC` 不变，操作者实测解锁后 CUDA 负载可以运行；读回矩阵见 `docs/evidence/tu102-t10-tpc-unlock-samples-1225/`。 2026-12-26 第 5 张 T10（双 DEF、零收益）的补充实验：逐点强开 GPC3.TPC2 后 58 SM / 58/58 `%smid`、INT32 通过，但 FP16 NaN/Inf、FP32 误差 51.74 并触发 Xid 31；强开 GPC4.TPC2 后在 `GSP_RM_ALLOC`（0xc597）触发 PRI 超时 `0xbadf2025` → Xid 120/119/154 → BMC watchdog 硬重启；原厂 `READOUT_1=0x00000000` 已全速，56/72 SM 为物理可用上限。证据见 `docs/evidence/tu102-t10-1226-def-tpc/`。
- **整 GPC 可用性与拓扑诊断（实验臂，带 fail-closed 守卫）**：`gpc_unlock` 仅清 GPC 级 fuse-shadow、绝不写 TPC 影子；`ring_enum` 做有界 PRI `RING_COMMAND` 重枚举探针。T10 负结果：`GR_TOPO 0x409604` 与 `RING_ENUM_GPC 0x120078` 是复位/DevInit 锁存只读结果字，host PL0 写、PRI ring 重枚举和 heavy-secure L3 payload 直写均无法改写（不是权限问题）；因此 EFI 阶段无法把一个被熔丝屏蔽的整 GPC 加入拓扑。新增 `GpcWithoutTpc`（拒绝零活 TPC 的 GPC 交棒）与 `RingCountStale`（拓扑锁存与期望活动 GPC 数不符则失败回滚）守卫。详见 `docs/cmp-fuse-shadow.md` §11 与 `docs/evidence/tu102-t10-{def-tpc,gpc0-topology}-1225/`。
- **ssdiag 0.9.0**：按 `PMC_BOOT_0` die 感知的 GPC×TPC 矩阵（TU102/104/106/116/117、GA100/102/103/104/106/107、AD102/103/104/106/107），`[ ON]`/`[OFF]`/`[DEF]`/`[?? ]` 分类，原始 `STATUS/OPT/CTRL/DEFECTIVE/DISABLE_CP`、`STAT_GPC`、`OPT_GPC_*`、`TPC_RECFG_G100/ADA`、`GA100_SM_OVR_RGN`、`PES_GPC`，以及拓扑块（`GR_TOPO`/`PTOP`/`RING_ENUM_GPC`/`GR_GPC_WINDOW` 与 `TOPO WARN`）；新增 `layers: STATUS = OPT | (RECONF & ~OVR)` 说明行，避免把 RECONF cut 与 OPT cut 混读。`tools/diag-unlock.py` 已同步同一套拓扑/TPC 扫描逻辑。发布后源码修正：Turing GPC fuse mask 地址改为 `0x00021350`/`0x000215c4`（原 `0x00020350`/`0x000205c4` 为未映射误读），`GR_GPC_WINDOW` unit 按活动 GPC 稠密编号并经 `STATUS_OPT_GPC` active mask 映射物理 GPC（如 `unit4->GPC5`，越界 unit 不再误报）；TPC 矩阵与 cut 统计不受影响，已补回归测试。rc5 附件二进制仍是修正前构建，需从 main 重新构建 ssdiag 获取该显示修复。
- **文档与证据**：新增/更新 T10 DEF TPC 压测证据、T10 GPC0 拓扑锁存负结果、三张 T10 `all-off` 多卡样本（`docs/evidence/tu102-t10-tpc-unlock-samples-1225/`）、AD104 4070S 56-SM 样本（`docs/evidence/ada-trim-layers/`）以及 `docs/tx-ini.md` / `docs/cmp-fuse-shadow.md` / `docs/gate-inventory.md`，并新增 `docs/turing-tpc-unlock-matrix.md`（T10 / 工作站 / 企业级 / 移动端 TPC 解锁潜力表）。

## 二、验证与构建产物

- **主机测试**：`cargo xt --offline` → **567 passed / 0 failed / 1 ignored**，编译零 warning（本版同时清除了 workspace、sim 测试共享核心模块与 read-only loader 的全部 warning）。
- **EFI 构建**：`cargo efi --locked`（read-only）与 `cargo efi-tx --locked`（TX）均成功且零 warning；`check_efi.py` 分别返回 2（read-only）与 0（TX）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **资产工具**：Windows 与 Linux `assets` 均已重建并通过 `generate-tu10x --golden all-gates`（`91065d95…`）与 `--golden ss`（`b0ec9029…`）双向验证；`cargo build --release -p assets` 零 warning。
- **canary 确认**：12 写 Turing payload 路径仍会写入 reset canary。`loader/src/tx.rs:2044` 在 FLR/no-FLR 分支之后无条件调用 `canary_arm(gpu)`；`canary_arm`（同文件 156–175 行）写 `CANARY_A 0x1480 = 0x0164c0de`、`CANARY_B 0x1484 = 0x0165cafe` 并读回。TPC 阶段仅在失败时提前返回；成功路径不会跳过。rc5 TX EFI 内含 `CANARY-PRE:`/`CANARY-SET:` 字符串；现有 T10 12 写实机日志 `docs/evidence/tu102-t10-gpc0-topology-1225/loader-2045-coupled-gpc0-code43.log` 记录 `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok` 与 `HANDOFF-OUT ... canary=intact(0x0164c0de/0x0165cafe)`（payload FNV `0xa3e49685` = all-gates 12 写）。
- **T10 多卡现场验证**：三张原厂 28/36 TPC 的 Tesla T10（TU102）执行 `tpc_unlock = all-off` 后读回 29/29/30 TPC（58/58/60 SM），与原厂健康 `[OFF]` 1/1/2 个逐位吻合；旧 T10（2 DEF、0 OFF）对照 `all-off` 无收益。开核后现场 CUDA stressor 截图：GPU0–GPU3 四卡并行 FP16 GEMM 2048×2048，`inst≈52–57 TFLOPS(eqv)`，L2 resident verify 与 FP16 validate 全 `OK`；操作者确认打开 `[DEF]` 会很快暴死（与 `CUDA_ERROR_ILLEGAL_ADDRESS` 证据一致）。证据：`docs/evidence/tu102-t10-tpc-unlock-samples-1225/`。
- **ssdiag 回归**：`cargo test --manifest-path tools/ssdiag/Cargo.toml --offline` → **109 passed / 0 failed**，零 warning；`python -m unittest tools.tests.test_diag_unlock_{topology,tpc_scan}` → **17 passed**。
- **产物**：

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc5` | TX 门控事务版（1,627,648 B） | `67fb9bec0985f20994f1c3d9cb2b74237523416db57f1e443d6e430b4bc7f670` |
| `BOOTX64.EFI.readonly.2.3.0-rc5` | 只读负控版（638,976 B） | `d0e2dcdce4ff7ecbe1a3f318c78fd2e453f7a62c4444d0c7d32bfc163410bea3` |
| `nv-uefi-unlocker-v2.3.0-rc5.zip` | 全家桶（8 成员；`EFI/BOOT/BOOTX64.EFI` 为上述 TX 版；1,660,791 B） | `4456ffb4526dbe35a93a926cc3ee9695808239876ef16f52a493c64b561517fd` |
| `ssdiag-x86_64-windows-0.9.0.exe` | 系统内诊断（749,568 B；按 rc5 workspace 重建） | `88a01c7e63f941c50b7112afa089ccd191fe160dd361cddfe7d16fe8c5dfef11` |
| `SHA256SUMS.2.3.0-rc5` | 上述四项的校验和（381 B） | `7afddd04ab2e97352f672c4bd9ac89b6197aca6f1b0948e4093d385085e8ac97` |

zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全部通过。

## 三、使用方式、issue #342 建议与边界

- **20 系新制盘/升级**：直接使用 rc5 zip 中的 `make-usbroot.ps1` / `make-usbroot.sh`（默认 `-Tu10xPayload all-gates`），或只替换 U 盘/内部 ESP 的 `EFI/BOOT/BOOTX64.EFI` 为 `BOOTX64.EFI.2.3.0-rc5` 并确保 payload 是 all-gates 12 写金标（旧 `ss` 盘会在 TPC 阶段前被拒绝）。Secure Boot 开启时需重新签名 EFI。确认已有 `\tx.ini` 正常（`i_know_what_i_am_doing` 可留空以保留手动确认；无人值守才设为 `5`）。
- **针对 issue #342（RTX 2060 Mobile `10de:1f11`，30 SM）**：若可走 UEFI 预驱动启动（U 盘或一次性启动项），在 `tx.ini` 增加 `tpc_unlock = all-off`（或显式 `tpc_unlock = GPC0.TPC0,GPC1.TPC0,GPC2.TPC0`），保持默认 `i_know_what_i_am_doing` 手动确认或按需设 5。该卡 `DEFECTIVE=0`、`DISABLE_CP=0`，`all-off` 不会碰 DEF；期望读回 `STATUS_OPT_TPC_GPC 1/1/1 -> 0/0/0`、活动 **15→18 TPC（30→36 SM）**，并以 CUDA `%smid` 与驱动报告为最终判据。该机 VeraCrypt 系统盘/无 U 盘约束若仍阻止预驱动 UEFI 启动，可用同一 rc5 中的 ssdiag 0.9.0 做基线/回读，并把 `docs/cmp-fuse-shadow.md` §10–§11 的 Row-0 re-sense 序列移植到其 Windows 宿主工具中；不需要烧写 RIR/OTP。
- **边界**：TPC 解锁只作用于已激活 GPC 内的 TPC；整 GPC 拓扑锁存无法在 EFI/运行时刷新，`gpc_unlock`/`ring_enum` 仅用于诊断与带守卫的负控实验。DEF 位实际不可用（打开会导致 CUDA 错误 / 驱动事件），`all-off-def` 仅诊断用。所有状态易失，每次引导重放；STOP/异常/未验证 FLR 后同会话绝不重试，需完整断电。回滚：换回 `BOOTX64.EFI.2.3.0-rc4`，或删除 `tx.ini` 的 `tpc_unlock`/`gpc_unlock`/`ring_enum`。
- 本版为 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。

## 四、Turing TPC 解锁潜力表（T10 / 工作站 / 企业级 / 移动端，2026-12-26 补充）

> 只评估 `tpc_unlock` / `tpc_lock` 可回收的 TPC；满 die 不代表没有 SS 速率锁。逐卡先读 `STATUS_OPT_TPC_GPC` / `OPT_TPC_GPCx_DISABLE` / `DEFECTIVE` / `DISABLE_CP` 与 `STATUS_OPT_GPC`；`all-off` 只回收活动 GPC 内 `DEF=CP=0` 的 `[OFF]`，整 GPC 禁用行不可恢复。完整规则、设备 ID 与证据见 `docs/turing-tpc-unlock-matrix.md`。

| 类别 | 型号（device ID） | Die | SM（标称 / 满 die） | 缺失 TPC | 结论 |
| --- | --- | --- | --- | --- | --- |
| 消费 RTX 20 桌面 | Titan RTX（`1e02`） | TU102 | 72 / 72 | 0 | 满 die，无 TPC 可解 |
| 消费 RTX 20 桌面 | RTX 2080 Ti（`1e07/1e04/1e06/1e03`） | TU102 | 68 / 72 | 2 TPC（4 SM） | 消费 20 系中公开样本可回收比例较高，但**不是每卡都干净，必须逐卡读回**。公开 6 份 dump 全部至少有一个非缺陷禁用 TPC：`GPC0.TPC0` 的 `DEFECTIVE=0 / DISABLE_CP=0`，只清 SKU/OPT 位可 68→70 SM；其中 3 份第二个禁用 TPC 也 `DEF=CP=0`，理论可到 72 SM。另 3 份的第二个 TPC 带 DEF/CP，`all-off` 会自动保留。**2026-12-26 实机个例（不代表所有 2080 Ti 都是缺陷屏蔽）**：`GPC1.TPC3` + `GPC4.TPC3` 均为 `[DEF]`，34/36 TPC = 68/72 SM，`all-off` 无回收；证据：`docs/evidence/tu102-2080ti-def-tpc-1226/` |
| 消费 RTX 20 桌面 | RTX 2080 Super（`1e81`） | TU104 | 48 / 48 | 0 | 满 die，无 TPC 可解 |
| 消费 RTX 20 桌面 | RTX 2080（`1e82/1e87`） | TU104 | 46 / 48 | 1 TPC（2 SM） | 取决于缺失 TPC 是否有 DEF/CP；公开 TU104 dump 不足，需要本卡 ssdiag 读回确认 |
| 消费 RTX 20 桌面 | RTX 2070 Super（`1e84/1ec2/1ec7`） | TU104 | 40 / 48 | 4 TPC（8 SM） | 40 SM = 20 TPC，典型是 5 个完整 GPC（整 GPC 被裁）。当前 `tpc_unlock` 不处理整 GPC 关闭（`all-off` 跳过 GPC-off 行，显式目标会被拒绝），因此目前基本无法补回；若实测发现是活 GPC 内 4 个分散 TPC OFF，则可按 OFF/DEF 规则处理 |
| 消费 RTX 20 桌面 | RTX 2070（`1f07/1f02`） | TU106 | 36 / 36 | 0 | 满 die，无 TPC 可解 |
| 消费 RTX 20 桌面 | RTX 2060 Super（`1f06`） | TU106 | 34 / 36 | 1 TPC（2 SM） | 混合。公开 3 份 dump：1 份 `GPC0.TPC0` 为 `DEF=CP=0`（34→36 可解）；2 份分别关 `GPC1.TPC3`、`GPC2.TPC3` 且带 DEF/CP（属缺陷，`all-off` 会跳过） |
| 消费 RTX 20 桌面 | RTX 2060 12GB（`1f03/1f42/1f47`） | TU106 | 34 / 36 | 1 TPC（2 SM） | 与 2060 Super 同 die/同形态，按卡读回为准 |
| 消费 RTX 20 桌面 | RTX 2060 6GB（`1f08`） | TU106 | 30 / 36 | 3 TPC（6 SM） | 理论最高 36 SM；3 个缺口都在活动 GPC 内，通常为良率切割，DEF 概率较高，必须逐卡看 OFF/DEF |
| 消费 RTX 20 桌面 | RTX 2060 KO（TU104-150，`1e89`） | TU104 | 30 / 48 | 9 TPC（18 SM） | 已有只读熔丝图：GPC3 整 GPC 关闭 + 其余 5 个活 GPC 各关 TPC0。当前阶段最多只能尝试恢复 5 个活 GPC 的 TPC0（若 `DEF/CP=0`，约 30→40 SM）；GPC3 的 4 个 TPC 当前路径无法恢复 |
| 工作站/企业级 | **Tesla T10 / T10-2/T10-4/T10-8**（`1e35/1e37`） | TU102 | 56 / 72（28/36 TPC） | 8 TPC（16 SM） | **五卡实测**：五张均为 28/36 TPC；每张恰好 1 个整 GPC 被 GPC 级熔丝禁用（位置为 GPC0/0/4/5/2）+ 2 个活动 GPC 内缺口。`all-off` 跳过整 GPC 行，只回收活动内健康 OFF：三张分别回收 1/1/2 TPC（28→29/29/30 TPC；56→58/58/60 SM，CUDA 负载可运行），旧 T10 与 2026-12-26 第 5 张（GPC3.TPC2/GPC4.TPC2 双 DEF）两活动缺口均 DEF → 0 收益；第 5 张后续 Linux 单点强开证实两处 DEF 均为真实硅缺陷（GPC3.TPC2 算术/MMU 坏块：FP16 NaN/Inf、FP32 误差 51.74、Xid 31；GPC4.TPC2 PRI 死锁：`0xbadf2025` → Xid 120/119/154 → BMC watchdog 硬重启），原厂 `READOUT_1=0x00000000` 已全速、56 SM 为物理可用上限；DEF 始终保留，强开 DEF 会 CUDA 错误/驱动崩溃。整 GPC 无法补回；前四卡见 `docs/evidence/tu102-t10-tpc-unlock-samples-1225/`，第 5 张及补充实验见 `docs/evidence/tu102-t10-1226-def-tpc/` |
| 工作站/企业级 | Tesla T40 24GB（`1e38`） | TU102 | 72 / 72 | 0 | 满 die（4608 CUDA），无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 8000（`1e30/1e78`） | TU102 | 72 / 72 | 0 | 满 die，无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 6000（`1e30/1e36/1e78/1e3c`） | TU102 | 72 / 72 | 0 | 满 die，无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 5000（`1eb0/1ef5`） | TU104 | 48 / 48 | 0 | 满 die，无 TPC 可解 |
| 工作站/企业级 | Quadro RTX 4000（`1eb1`） | TU104 | 36 / 48 | 6 TPC（12 SM） | 6 TPC 缺口；公开资料不足以判断是整 GPC 裁切还是活 GPC 内分散 OFF，必须逐卡 ssdiag；若为整 GPC 禁用，当前路径无法恢复 |
| 工作站/企业级 | Tesla T4 / T4G（`1eb8/1eb4`） | TU104 | 40 / 48 | 4 TPC（8 SM） | 与 RTX 2070 Super 同为 40 SM（20 TPC）；典型可能是 5 GPC 整 GPC 裁切，也可能活 GPC 内 4 个分散 TPC OFF；以 `STATUS_OPT_GPC` 与 TPC 矩阵为准，整 GPC 禁用不可恢复 |
| 移动端 RTX 20 | RTX 2080 Super Mobile / Max-Q | TU104 | 48 / 48 | 0 | 满 die，无 TPC 可解 |
| 移动端 RTX 20 | RTX 2080 Mobile / Max-Q | TU104 | 46 / 48 | 1 TPC（2 SM） | 同桌面 RTX 2080；单 TPC 缺口，取决于 DEF/CP；公开移动端 dump 不足，逐卡读回 |
| 移动端 RTX 20 | RTX 2070 Super Mobile / Max-Q | TU104 | 40 / 48 | 4 TPC（8 SM） | 同桌面 RTX 2070 Super：典型整 GPC 裁切当前不可恢复；活 GPC 内分散 OFF 才可 `all-off` |
| 移动端 RTX 20 | RTX 2070 Mobile / Max-Q | TU106 | 36 / 36 | 0 | 满 die，无 TPC 可解 |
| 移动端 RTX 20 | RTX 2060 Mobile / Max-Q | TU106 | 30 / 36 | 3 TPC（6 SM） | 与桌面 2060 6GB 同 30 SM；3 个缺口在活动 GPC 内，逐卡 OFF/DEF。**issue #342 的 `1f11` 已在 Windows 内实测成功**：@avada-z 用自签名宿主驱动移植（legacy CPU-RM 592.00 + 12 写 all-gates payload，无需 UEFI 阶段）首次即达成 `OPT/STATUS 1/1/1 → 0/0/0`、**30→36 SM**；驱动 `nvlddmkm` 启动后读回不变，CUDA 报告 36 SM、36 个不同 `%smid`，FP16/INT/FP32 校验一致。细节与 Optimus D3 注意事项见下文“Windows 宿主工具成功样本” |
| 移动端工作站 | Quadro RTX 6000 Mobile | TU102 | 72 / 72 | 0 | 满 die（4608 CUDA），无 TPC 可解 |
| 移动端工作站 | Quadro RTX 5000 Mobile / Max-Q | TU104 | 48 / 48 | 0 | 满 die（3072 CUDA），无 TPC 可解 |
| 移动端工作站 | Quadro RTX 4000 Mobile / Max-Q | TU104 | 40 / 48 | 4 TPC（8 SM） | 同 RTX 2070 Super Mobile 形态；先确认是否整 GPC 裁切，整 GPC 不可恢复 |
| 移动端工作站 | Quadro RTX 3000 Mobile / Max-Q | TU106 | 36 / 36 | 0 | 满 die（2304 CUDA = 36 SM），无 TPC 可解 |
| 移动端工作站 | Quadro T2000 Mobile / Max-Q、Quadro T1200 Laptop、Quadro T550 Laptop、GeForce MX550、GTX 1650 Mobile / Max-Q、GTX 1650 Ti Mobile（TU117 版） | TU117 | 16 / 16 | 0 | 满 die（1024 CUDA = 16 SM），无 TPC 可解 |
| 移动端工作站 | Quadro T1000 Mobile / Max-Q | TU117 | 12 / 16 | 2 TPC（4 SM） | 768 CUDA = 12 SM；2 个 TPC 缺口，按 OFF/DEF 逐卡（注意不是桌面 NVIDIA T1000 的 14 SM） |
| 移动端工作站 | Quadro T600 Mobile / T600 Laptop、Quadro T500 Mobile / NVIDIA T500、GeForce MX450 | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口，若 `DEF=CP=0` 则 `all-off` 可回收（14→16 SM），逐卡读回 |
| 移动端 GTX 16 | GTX 1660 Ti Mobile / Max-Q | TU116 | 24 / 24 | 0 | 满 die，无 TPC 可解（TU11x 驱动接受问题另论） |
| 移动端 GTX 16 | GTX 1660 Laptop | TU116 | 22 / 24 | 1 TPC（2 SM） | 1 TPC 缺口；TU11x 需 4 写 TPC payload 且驱动接受未解，先读回 OFF/DEF |
| 移动端 GTX 16 | GTX 1650 Ti Mobile（TU116 版，`2192`） | TU116 | 16 / 24 | 4 TPC（8 SM） | 4 TPC 缺口；TU11x 需新 payload/驱动接受未解，逐卡读回 |
| GTX 16 桌面 | GTX 1660 Ti（`2182`） | TU116 | 24 / 24 | 0 | 满 die，无 TPC 可解（TU11x 驱动接受问题另论） |
| GTX 16 桌面 | GTX 1660（`2184`）/ GTX 1660 Super（`21c4`） | TU116 | 22 / 24 | 1 TPC（2 SM） | 1 TPC 缺口；1660 Super `21c4` 冷读已见 GPC0 OFF 候选，但 TU11x 尚缺 TPC 门 payload、Windows Code 43 未解；逐卡读回 OFF/DEF |
| GTX 16 桌面 | GTX 1650 Super（`2187`） | TU116 | 20 / 24 | 2 TPC（4 SM） | 2 TPC 缺口；TU11x 需新 payload/驱动接受未解，逐卡读回 |
| GTX 16 桌面 | GTX 1650（TU116 版，`2188`） | TU116 | 14 / 24 | 5 TPC（10 SM） | 5 TPC 缺口（896 CUDA）；TU11x 需新 payload/驱动接受未解，逐卡读回 |
| GTX 16 桌面 | GTX 1650（TU117 版，`1f82`） | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口，若 DEF/CP=0 可 `all-off` 回收；TU11x 需新 payload/驱动接受未解 |
| GTX 16 桌面 | GTX 1630（`1f83`） | TU117 | 8 / 16 | 4 TPC（8 SM） | 512 CUDA = 8 SM；4 个缺口，低端切割，逐卡读回 |
| 桌面低功耗工作站 | NVIDIA T1000 / T1000 8GB（`1fb0/1ff0`） | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口，若 `DEF=CP=0` 可 `all-off` 回收 |
| 桌面低功耗工作站 | NVIDIA T600（`1fb1`） | TU117 | 10 / 16 | 3 TPC（6 SM） | 640 CUDA = 10 SM；3 TPC 缺口，逐卡读回 |
| 桌面低功耗工作站 | NVIDIA T400 / T400 4GB / T400E（`1fb2/1ff2`） | TU117 | 6 / 16 | 5 TPC（10 SM） | 384 CUDA = 6 SM；低端切割，DEF/整 GPC 概率高，逐卡读回，不保证可补满 |
| CMP 矿卡 | CMP 40HX（`1f0b`） | TU106 | 34 / 36 | 1 TPC（2 SM） | 上游已有实机证据：14/16 dump 为 `GPC0.TPC0` SKU binning（`DEF=CP=0`），34→36 SM 且 CUDA `%smid` 36/36 验证通过；本仓通用 `tpc_unlock` 适用于该形态，但本仓尚未完成 `1f0b` 实机门控验证 |
| CMP 矿卡 | CMP 30HX（`2189`） | TU116 | 22 / 24 | 1 TPC（2 SM） | 按 1408 CUDA = 22 SM 折算；TU11x 需 4 写 TPC payload 且驱动接受未解；Gen3 解锁另属独立项目 |
| CMP 矿卡 | CMP 50HX（`1e09`） | TU102 | 56 / 72 | 8 TPC（16 SM） | 与 T10 同 56 SM（28/36 TPC）档；公开熔丝/拓扑资料不足，逐卡读回缺口构成；整 GPC 禁用行当前无法恢复，勿假设 `all-off` 一定能补满 |

**Windows 宿主工具成功样本（2026-12-25，issue #342）**：RTX 2060 Mobile `10de:1f11`（TU106，30/36 SM）由 @avada-z 用自签名宿主驱动移植（legacy CPU-RM 592.00 + 12 写 all-gates payload `91065d95…`）在 Windows 内直接成功，无需 UEFI 阶段：`OPT/STATUS 1/1/1→0/0/0`、**30→36 SM**；`nvlddmkm` 启动后读回不变，CUDA 报告 36 SM / 36 个不同 `%smid`，FP16/INT/FP32 校验一致。Optimus 空闲 D3 可能回退 30 SM，工具用 CUDA context 保活；退出恢复路径未测。详见 issue #342 comment `8072066354`、`docs/evidence/tu106-1f11-windows-tpc-1225/` 与 `docs/turing-tpc-unlock-matrix.md`。

**TU116/TU117（GTX 16 / CMP 30HX）**：几何已进 loader，但当前 rc5 `v67-tu11x-four-plm.bin`（`a09fd699…`）缺 `DEBUGCTRL_PLM 0x210e0` / `FLOORSWEEP_PLM 0x210dc`，需新 4 写 TPC payload 并钉 hash；16 系 FWSEC/booter 后 Windows Code 43 仍未解。表内 TU11x 行是硬件/几何评估，不是已可用结论。
