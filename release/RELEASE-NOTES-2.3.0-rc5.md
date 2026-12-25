# v2.3.0-rc5（2026-12-25）—— 预发布：20 系 all-gates 12 写默认 payload、volatile TPC 解锁/锁回、GPC 拓扑诊断与 ssdiag 0.9.0

**本版是 v2.3.0-rc4 之后的增量预发布（GitHub 标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。本版以 rc4 替换构建（L2 `guard` 取代 `_PRx` 电源契约门）为基线，合入 2026-12-25 的 20 系解锁升级与诊断改进；发布准备零 GPU 写入、零真实硬件事务。

## 一、今日升级内容

- **20 系 TU10x 默认切换为 12 写 all-gates 金标 payload**：`v67-tu10x-four-plm.bin` 默认镜像 SHA-256 `91065d95…`（FNV-1a32 `0xa3e49685`，fill `0xCBD`），包含 `FEAT_PLM`、`SS0`、`SS1`、`DEBUGCTRL_PLM`、`XVE_B_PLM`、`XP3G_PLM0`、`FLOORSWEEP_PLM`、`PMGR_E5C8_E2B0_E2B4_PLM` 共 8 扇 PLM 门以及 WPR2 HI/LO 清零；历史 2 写 `ss` 金标 `b0ec9029…` 保留，可通过 `-Tu10xPayload ss` / `--tu10x-payload ss` 选择。`assets-x86_64-{windows.exe,linux}` 已按当前源重建，支持 `generate-tu10x --golden all-gates|ss`；制盘脚本默认 all-gates 并记录 `tu10x_payload`，选择 `ss` 且同时启用 TPC 阶段时 loader 会在任何 GPU 事务前拒绝该卡。
- **Turing volatile TPC 解锁/锁回（`tpc_unlock` / `tpc_lock`）**：Row-0/1 re-sense + fuse-shadow 路径，支持 `all-off`（只解锁非缺陷 `[OFF]`，保护 `[DEF]`）、`all-off-def`（显式风险，连 DEF 一起解锁）、显式 `GPCx.TPCy` 列表与 `tpc_lock` 锁回（显式 lock 优先于自动模式）。无 PCI ID gate，按 `PMC_BOOT_0` 选择 TU102/TU104/TU106/TU116/TU117 几何；要求 TX 构建与 all-gates 12 写 payload；读回验证、Row-0 sense 恢复与失败回滚，绝不写 `FUSE_WDATA`/`CMD_WRITE`。易失（FLR 后存活、断电丢失）。已验证读回：TU106 2070 36→34 SM（CUDA `driver_sm_count=34`、34 个不同 `%smid`）；TU102 T10 28→33 TPC / 56→66 SM；issue #342 的 RTX 2060 Mobile 30 SM 属同一 clean case（`STATUS_OPT_TPC_GPC 1/1/1`、`DEFECTIVE=0`、`DISABLE_CP=0`），预期 15→18 TPC / 30→36 SM，仍需真机读回与 CUDA `%smid` 判定。DEF 位不是可用 SM：T10 打开 2 个 DEF TPC 后读回 30 TPC / 60 SM，但 CUDA 首核即 `CUDA_ERROR_ILLEGAL_ADDRESS`。2026-12-25 追加三张独立 T10 实测：`tpc_unlock = all-off` 分别回收 1/1/2 个健康 `[OFF]` TPC（28→29/29/30 TPC，56→58/58/60 SM），全部 `[DEF]` 保持保护、整 GPC 禁用行（GPC4/GPC5/GPC0）与 `STAT_GPC` 不变，操作者实测解锁后 CUDA 负载可以运行；读回矩阵见 `docs/evidence/tu102-t10-tpc-unlock-samples-1225/`。
- **整 GPC 可用性与拓扑诊断（实验臂，带 fail-closed 守卫）**：`gpc_unlock` 仅清 GPC 级 fuse-shadow、绝不写 TPC 影子；`ring_enum` 做有界 PRI `RING_COMMAND` 重枚举探针。T10 负结果：`GR_TOPO 0x409604` 与 `RING_ENUM_GPC 0x120078` 是复位/DevInit 锁存只读结果字，host PL0 写、PRI ring 重枚举和 heavy-secure L3 payload 直写均无法改写（不是权限问题）；因此 EFI 阶段无法把一个被熔丝屏蔽的整 GPC 加入拓扑。新增 `GpcWithoutTpc`（拒绝零活 TPC 的 GPC 交棒）与 `RingCountStale`（拓扑锁存与期望活动 GPC 数不符则失败回滚）守卫。详见 `docs/cmp-fuse-shadow.md` §11 与 `docs/evidence/tu102-t10-{def-tpc,gpc0-topology}-1225/`。
- **ssdiag 0.9.0**：按 `PMC_BOOT_0` die 感知的 GPC×TPC 矩阵（TU102/104/106/116/117、GA100/102/103/104/106/107、AD102/103/104/106/107），`[ ON]`/`[OFF]`/`[DEF]`/`[?? ]` 分类，原始 `STATUS/OPT/CTRL/DEFECTIVE/DISABLE_CP`、`STAT_GPC`、`OPT_GPC_*`、`TPC_RECFG_G100/ADA`、`GA100_SM_OVR_RGN`、`PES_GPC`，以及拓扑块（`GR_TOPO`/`PTOP`/`RING_ENUM_GPC`/`GR_GPC_WINDOW` 与 `TOPO WARN`）；新增 `layers: STATUS = OPT | (RECONF & ~OVR)` 说明行，避免把 RECONF cut 与 OPT cut 混读。`tools/diag-unlock.py` 已同步同一套拓扑/TPC 扫描逻辑。发布后源码修正：Turing GPC fuse mask 地址改为 `0x00021350`/`0x000215c4`（原 `0x00020350`/`0x000205c4` 为未映射误读），`GR_GPC_WINDOW` unit 按活动 GPC 稠密编号并经 `STATUS_OPT_GPC` active mask 映射物理 GPC（如 `unit4->GPC5`，越界 unit 不再误报）；TPC 矩阵与 cut 统计不受影响，已补回归测试。rc5 附件二进制仍是修正前构建，需从 main 重新构建 ssdiag 获取该显示修复。
- **文档与证据**：新增/更新 T10 DEF TPC 压测证据、T10 GPC0 拓扑锁存负结果、三张 T10 `all-off` 多卡样本（`docs/evidence/tu102-t10-tpc-unlock-samples-1225/`）、AD104 4070S 56-SM 样本（`docs/evidence/ada-trim-layers/`）以及 `docs/tx-ini.md` / `docs/cmp-fuse-shadow.md` / `docs/gate-inventory.md`。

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
