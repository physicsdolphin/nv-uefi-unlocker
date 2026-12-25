# v2.3.0-rc5（2026-12-25）—— 预发布：20 系 all-gates 12 写默认 payload、volatile TPC 解锁/锁回、GPC 拓扑诊断与 ssdiag 0.8.40

**本版是 v2.3.0-rc4 之后的增量预发布（GitHub 标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。本版以 rc4 替换构建（L2 `guard` 取代 `_PRx` 电源契约门）为基线，合入 2026-12-25 的 20 系解锁升级与诊断改进；发布准备零 GPU 写入、零真实硬件事务。

## 一、今日升级内容

- **20 系 TU10x 默认切换为 12 写 all-gates 金标 payload**：`v67-tu10x-four-plm.bin` 默认镜像 SHA-256 `91065d95…`（FNV-1a32 `0xa3e49685`，fill `0xCBD`），包含 `FEAT_PLM`、`SS0`、`SS1`、`DEBUGCTRL_PLM`、`XVE_B_PLM`、`XP3G_PLM0`、`FLOORSWEEP_PLM`、`PMGR_E5C8_E2B0_E2B4_PLM` 共 8 扇 PLM 门以及 WPR2 HI/LO 清零；历史 2 写 `ss` 金标 `b0ec9029…` 保留，可通过 `-Tu10xPayload ss` / `--tu10x-payload ss` 选择。`assets-x86_64-{windows.exe,linux}` 已按当前源重建，支持 `generate-tu10x --golden all-gates|ss`；制盘脚本默认 all-gates 并记录 `tu10x_payload`，选择 `ss` 且同时启用 TPC 阶段时 loader 会在任何 GPU 事务前拒绝该卡。
- **Turing volatile TPC 解锁/锁回（`tpc_unlock` / `tpc_lock`）**：Row-0/1 re-sense + fuse-shadow 路径，支持 `all-off`（只解锁非缺陷 `[OFF]`，保护 `[DEF]`）、`all-off-def`（显式风险，连 DEF 一起解锁）、显式 `GPCx.TPCy` 列表与 `tpc_lock` 锁回（显式 lock 优先于自动模式）。无 PCI ID gate，按 `PMC_BOOT_0` 选择 TU102/TU104/TU106/TU116/TU117 几何；要求 TX 构建与 all-gates 12 写 payload；读回验证、Row-0 sense 恢复与失败回滚，绝不写 `FUSE_WDATA`/`CMD_WRITE`。易失（FLR 后存活、断电丢失）。已验证读回：TU106 2070 36→34 SM（CUDA `driver_sm_count=34`、34 个不同 `%smid`）；TU102 T10 28→33 TPC / 56→66 SM；issue #342 的 RTX 2060 Mobile 30 SM 属同一 clean case（`STATUS_OPT_TPC_GPC 1/1/1`、`DEFECTIVE=0`、`DISABLE_CP=0`），预期 15→18 TPC / 30→36 SM，仍需真机读回与 CUDA `%smid` 判定。DEF 位不是可用 SM：T10 打开 2 个 DEF TPC 后读回 30 TPC / 60 SM，但 CUDA 首核即 `CUDA_ERROR_ILLEGAL_ADDRESS`。
- **整 GPC 可用性与拓扑诊断（实验臂，带 fail-closed 守卫）**：`gpc_unlock` 仅清 GPC 级 fuse-shadow、绝不写 TPC 影子；`ring_enum` 做有界 PRI `RING_COMMAND` 重枚举探针。T10 负结果：`GR_TOPO 0x409604` 与 `RING_ENUM_GPC 0x120078` 是复位/DevInit 锁存只读结果字，host PL0 写、PRI ring 重枚举和 heavy-secure L3 payload 直写均无法改写（不是权限问题）；因此 EFI 阶段无法把一个被熔丝屏蔽的整 GPC 加入拓扑。新增 `GpcWithoutTpc`（拒绝零活 TPC 的 GPC 交棒）与 `RingCountStale`（拓扑锁存与期望活动 GPC 数不符则失败回滚）守卫。详见 `docs/cmp-fuse-shadow.md` §11 与 `docs/evidence/tu102-t10-{def-tpc,gpc0-topology}-1225/`。
- **ssdiag 0.8.40**：按 `PMC_BOOT_0` die 感知的 GPC×TPC 矩阵（TU102/104/106/116/117、GA100/102/103/104/106/107、AD102/103/104/106/107），`[ ON]`/`[OFF]`/`[DEF]`/`[?? ]` 分类，原始 `STATUS/OPT/CTRL/DEFECTIVE/DISABLE_CP`、`STAT_GPC`、`OPT_GPC_*`、`TPC_RECFG_G100/ADA`、`GA100_SM_OVR_RGN`、`PES_GPC`，以及拓扑块（`GR_TOPO`/`PTOP`/`RING_ENUM_GPC`/`GR_GPC_WINDOW` 与 `TOPO WARN`）；新增 `layers: STATUS = OPT | (RECONF & ~OVR)` 说明行，避免把 RECONF cut 与 OPT cut 混读。`tools/diag-unlock.py` 已同步同一套拓扑/TPC 扫描逻辑。
- **文档与证据**：新增/更新 T10 DEF TPC 压测证据、T10 GPC0 拓扑锁存负结果、AD104 4070S 56-SM 样本（`docs/evidence/ada-trim-layers/`）以及 `docs/tx-ini.md` / `docs/cmp-fuse-shadow.md` / `docs/gate-inventory.md`。

## 二、验证与构建产物

- **主机测试**：`cargo xt --offline` → **567 passed / 0 failed / 1 ignored**，编译零 warning（本版同时清除了 workspace、sim 测试共享核心模块与 read-only loader 的全部 warning）。
- **EFI 构建**：`cargo efi --locked`（read-only）与 `cargo efi-tx --locked`（TX）均成功且零 warning；`check_efi.py` 分别返回 2（read-only）与 0（TX）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **资产工具**：Windows 与 Linux `assets` 均已重建并通过 `generate-tu10x --golden all-gates`（`91065d95…`）与 `--golden ss`（`b0ec9029…`）双向验证；`cargo build --release -p assets` 零 warning。
- **canary 确认**：12 写 Turing payload 路径仍会写入 reset canary。`loader/src/tx.rs:2044` 在 FLR/no-FLR 分支之后无条件调用 `canary_arm(gpu)`；`canary_arm`（同文件 156–175 行）写 `CANARY_A 0x1480 = 0x0164c0de`、`CANARY_B 0x1484 = 0x0165cafe` 并读回。TPC 阶段仅在失败时提前返回；成功路径不会跳过。rc5 TX EFI 内含 `CANARY-PRE:`/`CANARY-SET:` 字符串；现有 T10 12 写实机日志 `docs/evidence/tu102-t10-gpc0-topology-1225/loader-2045-coupled-gpc0-code43.log` 记录 `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok` 与 `HANDOFF-OUT ... canary=intact(0x0164c0de/0x0165cafe)`（payload FNV `0xa3e49685` = all-gates 12 写）。
- **产物**：

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc5` | TX 门控事务版（1,627,648 B） | `67fb9bec0985f20994f1c3d9cb2b74237523416db57f1e443d6e430b4bc7f670` |
| `BOOTX64.EFI.readonly.2.3.0-rc5` | 只读负控版（638,976 B） | `d0e2dcdce4ff7ecbe1a3f318c78fd2e453f7a62c4444d0c7d32bfc163410bea3` |
| `nv-uefi-unlocker-v2.3.0-rc5.zip` | 全家桶（8 成员；`EFI/BOOT/BOOTX64.EFI` 为上述 TX 版；1,660,791 B） | `4456ffb4526dbe35a93a926cc3ee9695808239876ef16f52a493c64b561517fd` |
| `ssdiag-x86_64-windows-0.8.40.exe` | 系统内诊断（749,568 B；按 rc5 workspace 重建） | `e05e72a122a8ba41a3e5209180e0a52de70208f6f03cd74fa0dc9c11a7374a1c` |
| `SHA256SUMS.2.3.0-rc5` | 上述四项的校验和（414 B） | `91c7cdc44879c36a9a93da03ab2b13dd725007f43f6915995996c9f252e57ab3` |

zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全部通过。

## 三、使用方式、issue #342 建议与边界

- **20 系新制盘/升级**：直接使用 rc5 zip 中的 `make-usbroot.ps1` / `make-usbroot.sh`（默认 `-Tu10xPayload all-gates`），或只替换 U 盘/内部 ESP 的 `EFI/BOOT/BOOTX64.EFI` 为 `BOOTX64.EFI.2.3.0-rc5` 并确保 payload 是 all-gates 12 写金标（旧 `ss` 盘会在 TPC 阶段前被拒绝）。Secure Boot 开启时需重新签名 EFI。确认已有 `\tx.ini` 正常（`i_know_what_i_am_doing` 可留空以保留手动确认；无人值守才设为 `5`）。
- **针对 issue #342（RTX 2060 Mobile `10de:1f11`，30 SM）**：若可走 UEFI 预驱动启动（U 盘或一次性启动项），在 `tx.ini` 增加 `tpc_unlock = all-off`（或显式 `tpc_unlock = GPC0.TPC0,GPC1.TPC0,GPC2.TPC0`），保持默认 `i_know_what_i_am_doing` 手动确认或按需设 5。该卡 `DEFECTIVE=0`、`DISABLE_CP=0`，`all-off` 不会碰 DEF；期望读回 `STATUS_OPT_TPC_GPC 1/1/1 -> 0/0/0`、活动 **15→18 TPC（30→36 SM）**，并以 CUDA `%smid` 与驱动报告为最终判据。该机 VeraCrypt 系统盘/无 U 盘约束若仍阻止预驱动 UEFI 启动，可用同一 rc5 中的 ssdiag 0.8.40 做基线/回读，并把 `docs/cmp-fuse-shadow.md` §10–§11 的 Row-0 re-sense 序列移植到其 Windows 宿主工具中；不需要烧写 RIR/OTP。
- **边界**：TPC 解锁只作用于已激活 GPC 内的 TPC；整 GPC 拓扑锁存无法在 EFI/运行时刷新，`gpc_unlock`/`ring_enum` 仅用于诊断与带守卫的负控实验。DEF 位实际不可用（打开会导致 CUDA 错误 / 驱动事件），`all-off-def` 仅诊断用。所有状态易失，每次引导重放；STOP/异常/未验证 FLR 后同会话绝不重试，需完整断电。回滚：换回 `BOOTX64.EFI.2.3.0-rc4`，或删除 `tx.ini` 的 `tpc_unlock`/`gpc_unlock`/`ring_enum`。
- 本版为 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。


---

# v2.3.0-rc5 (2026-12-25) — pre-release: 20-series all-gates 12-write default payload, volatile TPC unlock/lock-back, GPC topology diagnostics, and ssdiag 0.8.40

**This is an incremental pre-release on top of v2.3.0-rc4 (GitHub marks it Pre-release)**; **the latest stable release remains v2.2.1**. It is based on the rc4 replacement build (L2 `guard` replacing the `_PRx` power-contract gate) and folds in the 2026-12-25 20-series unlock upgrade and diagnostic work. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. What changed

- **20-series TU10x defaults to the 12-write all-gates golden payload**: `v67-tu10x-four-plm.bin` defaults to SHA-256 `91065d95…` (FNV-1a32 `0xa3e49685`, fill `0xCBD`), which opens `FEAT_PLM`, `SS0`, `SS1`, `DEBUGCTRL_PLM`, `XVE_B_PLM`, `XP3G_PLM0`, `FLOORSWEEP_PLM`, `PMGR_E5C8_E2B0_E2B4_PLM` (8 PLM gates) and clears WPR2 HI/LO. The historical 2-write `ss` golden `b0ec9029…` is retained and selectable via `-Tu10xPayload ss` / `--tu10x-payload ss`. `assets-x86_64-{windows.exe,linux}` were rebuilt from current source and support `generate-tu10x --golden all-gates|ss`; the maker defaults to all-gates and records `tu10x_payload`, and a TPC stage armed with the `ss` golden is refused before any GPU transaction.
- **Turing volatile TPC unlock/lock-back (`tpc_unlock` / `tpc_lock`)**: Row-0/1 re-sense + fuse-shadow path supporting `all-off` (unlock non-defect `[OFF]` cuts only; protects `[DEF]`), `all-off-def` (explicit risk, includes DEF), explicit `GPCx.TPCy` lists, and explicit lock-back (lock wins over auto mode). No PCI ID gate; geometry from `PMC_BOOT_0` for TU102/TU104/TU106/TU116/TU117; TX build and all-gates 12-write payload required; readback verification, Row-0 sense restore and failure rollback; `FUSE_WDATA`/`CMD_WRITE` are never touched. Volatile: survives FLR, lost on power cycle. Verified readbacks: TU106 2070 36→34 SM (CUDA `driver_sm_count=34`, 34 distinct `%smid`); TU102 T10 28→33 TPC / 56→66 SM; issue #342's RTX 2060 Mobile 30-SM card is the same clean case (`STATUS_OPT_TPC_GPC 1/1/1`, `DEFECTIVE=0`, `DISABLE_CP=0`) and should reach 15→18 TPC / 30→36 SM, subject to real readback and CUDA `%smid` as the verdict. DEF bits are not usable SMs: opening 2 DEF TPCs on T10 read back 30 TPC / 60 SM but CUDA failed the first kernel with `CUDA_ERROR_ILLEGAL_ADDRESS`.
- **Whole-GPC availability and topology diagnostics (experimental arms with fail-closed guards)**: `gpc_unlock` clears GPC-level fuse shadow only and never writes TPC shadows; `ring_enum` is a bounded one-shot PRI `RING_COMMAND` re-enumeration probe. T10 negative result: `GR_TOPO 0x409604` and `RING_ENUM_GPC 0x120078` are reset/DevInit-latched read-only result words; host PL0 writes, PRI ring re-enumeration, and heavy-secure L3 payload direct writes all bounce (not a privilege issue), so EFI cannot add a fuse-disabled whole GPC to the topology. New guards: `GpcWithoutTpc` (refuse a GPC-with-no-live-TPC handoff) and `RingCountStale` (fail/rollback when topology latches do not match expected active GPC count). See `docs/cmp-fuse-shadow.md` §11 and `docs/evidence/tu102-t10-{def-tpc,gpc0-topology}-1225/`.
- **ssdiag 0.8.40**: `PMC_BOOT_0`-driven die-aware GPC×TPC matrix (TU102/104/106/116/117, GA100/102/103/104/106/107, AD102/103/104/106/107), `[ ON]`/`[OFF]`/`[DEF]`/`[?? ]` classification, raw `STATUS/OPT/CTRL/DEFECTIVE/DISABLE_CP`, `STAT_GPC`, `OPT_GPC_*`, `TPC_RECFG_G100/ADA`, `GA100_SM_OVR_RGN`, `PES_GPC`, and a topology block (`GR_TOPO`/`PTOP`/`RING_ENUM_GPC`/`GR_GPC_WINDOW` with `TOPO WARN`); the new `layers: STATUS = OPT | (RECONF & ~OVR)` note keeps RECONF and OPT cuts distinct. `tools/diag-unlock.py` mirrors the same topology/TPC scan.
- **Docs/evidence**: T10 DEF TPC stress failure, T10 GPC0 topology-latch negative result, AD104 4070S 56-SM sample (`docs/evidence/ada-trim-layers/`), and updates to `docs/tx-ini.md` / `docs/cmp-fuse-shadow.md` / `docs/gate-inventory.md`.

## 2. Verification and build artifacts

- **Host tests**: `cargo xt --offline` -> **567 passed / 0 failed / 1 ignored**, zero compiler warnings (this release also clears all warnings in the workspace, the sim shared-core test modules, and the read-only loader).
- **EFI builds**: `cargo efi --locked` (read-only) and `cargo efi-tx --locked` (TX) both succeed with zero warnings; `check_efi.py` returns 2 (read-only) and 0 (TX); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **Asset tools**: Windows and Linux `assets` were rebuilt and verified in both directions with `generate-tu10x --golden all-gates` (`91065d95…`) and `--golden ss` (`b0ec9029…`); release build has zero warnings.
- **Canary confirmation**: the 12-write Turing payload path still writes the reset canary. `loader/src/tx.rs:2044` calls `canary_arm(gpu)` unconditionally after the FLR/no-FLR branch; `canary_arm` (lines 156–175) writes `CANARY_A 0x1480 = 0x0164c0de`, `CANARY_B 0x1484 = 0x0165cafe` and reads them back. The TPC stage returns early only on failure; the success path cannot skip the canary. The rc5 TX EFI contains `CANARY-PRE:`/`CANARY-SET:` strings, and the existing T10 12-write field log `docs/evidence/tu102-t10-gpc0-topology-1225/loader-2045-coupled-gpc0-code43.log` records `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok` and `HANDOFF-OUT ... canary=intact(0x0164c0de/0x0165cafe)` (payload FNV `0xa3e49685` = all-gates 12-write).
- **Artifacts**:

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc5` | TX gated transaction build (1,627,648 B) | `67fb9bec0985f20994f1c3d9cb2b74237523416db57f1e443d6e430b4bc7f670` |
| `BOOTX64.EFI.readonly.2.3.0-rc5` | Read-only negative-control build (638,976 B) | `d0e2dcdce4ff7ecbe1a3f318c78fd2e453f7a62c4444d0c7d32bfc163410bea3` |
| `nv-uefi-unlocker-v2.3.0-rc5.zip` | Bundle (8 members; `EFI/BOOT/BOOTX64.EFI` is the TX build above; 1,660,791 B) | `4456ffb4526dbe35a93a926cc3ee9695808239876ef16f52a493c64b561517fd` |
| `ssdiag-x86_64-windows-0.8.40.exe` | In-OS diagnostic (749,568 B; rebuilt with the rc5 workspace) | `e05e72a122a8ba41a3e5209180e0a52de70208f6f03cd74fa0dc9c11a7374a1c` |
| `SHA256SUMS.2.3.0-rc5` | Checksums for the four assets above (414 B) | `91c7cdc44879c36a9a93da03ab2b13dd725007f43f6915995996c9f252e57ab3` |

The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and `sha256sum -c SHA256SUMS.txt` passes after extraction.

## 3. Usage, issue #342 note, and boundaries

- **20-series maker/upgrade**: use the rc5 zip's `make-usbroot.ps1` / `make-usbroot.sh` (default `-Tu10xPayload all-gates`), or replace only the USB/internal ESP `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.3.0-rc5` and ensure the payload is the all-gates 12-write golden (an old `ss` stick is refused before the TPC stage). Secure Boot requires re-signing the EFI. Keep your existing `\tx.ini` valid (`i_know_what_i_am_doing` may stay unset for manual confirm; use `5` only for unattended runs).
- **For issue #342 (RTX 2060 Mobile `10de:1f11`, 30 SM)**: where a UEFI pre-driver boot is possible (USB or one-time boot entry), add `tpc_unlock = all-off` to `tx.ini` (or explicit `tpc_unlock = GPC0.TPC0,GPC1.TPC0,GPC2.TPC0`), with manual confirm as default or `i_know_what_i_am_doing = 5` if desired. On that card `DEFECTIVE=0` and `DISABLE_CP=0`, so `all-off` does not touch DEF; expected readback `STATUS_OPT_TPC_GPC 1/1/1 -> 0/0/0` and active **15→18 TPC (30→36 SM)**, with CUDA `%smid` and driver-reported SM count as the verdict. If the VeraCrypt/no-USB constraint still blocks a pre-driver UEFI boot, use ssdiag 0.8.40 from rc5 for baseline/readback and port the Row-0 re-sense sequence in `docs/cmp-fuse-shadow.md` §10–§11 to their Windows host tool; no RIR/OTP burn is needed.
- **Boundaries**: TPC unlock only operates on TPCs inside already-active GPCs; whole-GPC topology latches cannot be refreshed from EFI/runtime, so `gpc_unlock`/`ring_enum` are diagnostic and guarded negative-control arms. DEF bits are real defects (opening them gives CUDA errors / driver events), and `all-off-def` is diagnostic only. All state is volatile and replayed every boot; after STOP/fault/unverified FLR never retry in the same session and fully power off. Rollback: restore `BOOTX64.EFI.2.3.0-rc4`, or remove `tpc_unlock`/`gpc_unlock`/`ring_enum` from `tx.ini`.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
