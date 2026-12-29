# v2.3.0-rc6（2026-12-29）—— 预发布：GTX 16 / CMP 30HX 标准 TU11x 解锁流程正式入主线，ssdiag 0.9.13 修正 16 系判据

**本版是 v2.3.0-rc5 之后的增量预发布（GitHub 标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。本版正式把 16 系（GTX 16 / CMP 30HX，TU116/TU117）纳入主线标准流程：四门 64 KB 金标 payload + 易失 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR，四扇 PLM 门保持 OPEN；同时合入 2026-12-25 之后 main 的 Quadro override、slow-GOP 自适应静音、ReBAR 修正与 ssdiag 0.9.13。发布准备零 GPU 写入、零真实硬事务。

## 一、核心更新

- **16 系（TU116/TU117）标准解锁流程（正式包含 GTX 16 / CMP 30HX）**：
  - 金标 payload 更换为下游实机验证的 `v67-tu11x-four-plm.bin`：64,000 B，SHA-256 `56e5addb843e5562db9fa7b6dade7b2badea08b4d03822bccabcd09c26ced9d8`，四写到 `DEBUGCTRL_PLM 0x0210e0` / `FLOORSWEEP_PLM 0x0210dc` / `XVE_B_PLM 0x088ab4` / `XP3G_PLM0 0x08e1b0`（均 `0xffffffff`），不关任何门。
  - 标准宿主阶段：快照 960 个 fuse shadow（`0x021100..0x021ffc`）→ `DEBUGCTRL.SENSE_ZERO` + `FUSE_CTRL=3` 触发 Row-0/1 re-sense → `EN_SW_OVERRIDE=1` → 恢复非屏蔽可读影子 → 清三条 Gen3 禁用影子（`0x021250`/`0x02157c`/`0x021580`）与七个 `OPT_SM_SPEED_SELECT_*`（`0x0217d4..0x0217ec`）→ 读回验证安全影子（`PRIV_SEC_EN=1`、`GSP_DEBUG_DIS=1`、SCP 非调试、`FUSE_WDATA=0`）→ XVE/XP Gen3 策略 + GPU/上游端口 `LnkCtl2.TLS=3` → 读回 `LNKCAP`/`LNKCAP2`。`FUSE_WDATA`/`CMD_WRITE` 永不触碰，无 OTP/NVRAM/VBIOS 写入。
  - 四扇 PLM 门保持 OPEN（keep-open，与 20/30 系一致，无 gate-close 写）；销售路径采用 **stock signature 复原 → clean post-Gen3 FLR** 作为驱动接受机制（与 30 系同构），FLR 后重新应用 XVE/XP 策略/TLS 并验证；若同时启用 `rebar_then_tx`，在 FLR 后重新应用已验证的 ReBAR pair。
  - 16 系 `tpc_unlock` 走 20 系标准 `cmp_fuse_core`/`cmp_fuse_host`，所需门仅 `DEBUGCTRL_PLM + FLOORSWEEP_PLM`（不需要 `FEAT_PLM`）；`all-off`/显式列表/`tpc_lock` 语义与 20 系一致。
  - `make-usbroot.ps1` / `make-usbroot.sh` 与 `-Family all` 已包含 `tu11x`；`-Family 16` 可单独制 16 系盘（含 CMP 30HX `10de:2189`）；`assets` 已重建并验证 `generate-tu11x` 产出上述 `56e5addb…` 金标。
  - 实机首证（issue #382，GTX 1650 `10de:1f82`，TU117，驱动 610.88 Legacy）：loader 事务全绿，`TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16`，clean post-FLR，`POST-GOP` intact，系统内 `ssdiag` 读回 8 TPC / 16 SM；`exit_fw=true` 后 Windows 正常启动（该机默认 `bootmgfw.efi` 链载黑屏挂起为独立待查问题，`exit_fw` + `BootNext` 仅为本机绕行，不是上游强制配置）。
- **ssdiag 0.9.13：修正 TU11x 解锁判据**：
  - 16 系路线不写 `FEAT_OVR_SM_SPD`（SS0/SS1），也不开 `FEAT_PLM`；SS0/SS1 在 FLR 后保持出厂值（如 `0x64245144`/`0x5`）是预期，不能再用 FEAT SS 判 16 系。
  - TU11x 判定改为检查 fuse-shadow 读回（`EN_SW_OVERRIDE=1`、三条 Gen3 disable 影子=0、七个 `OPT_SM_SPEED_SELECT_*` 影子=0、`PRIV_SEC_EN=1`、`GSP_DEBUG_DIS=1`、`FUSE_WDATA=0`）+ XVE/XP Gen3 策略/能力（`XP3G_OVR0`/`PRIV_MISC_1`/`LNKCAP`/`LNKCAP2`）+ TPC 矩阵；FEAT SS 与 8 门状态在 TU11x 上只打印为 `[INFO]`；`CANARY` 改为“FEAT SS 非载体，出厂值正常”的文案。
  - 输出明确说明：`OPT_SM_SPEED_SELECT_*` 影子行不会镜像到 SS0/SS1，读回只证明影子状态/写入生效，**实际 SM 速率效果仍需基准实测**。
  - 补齐 Turing shifted fuse dump 的 `OPT_PCIE_BOOT_GEN23_DISABLE 0x02157c` / `OPT_PCIE_BOOT_GEN3_DISABLE 0x021580` 两行。
  - `tools/diag-unlock.py`（Linux 侧）同步同一套 TU11x 判据、输出与 CANARY 文案。
- **main 自 rc5 以来的其他合入**：
  - 可选 Quadro override 臂：Turing `0x409654`、Ampere/Ada `0x823808`（默认关闭，opt-in），ssdiag 默认转储补齐 Ampere/Ada FEAT tail 并解码原始 override 请求位。
  - `console = on|auto|off`：慢 GOP 自动静音（超时/中位检测，仅关屏显镜像，文件日志保留），修复慢 iGPU GOP 挂起类报告。
  - ReBAR：`cya_cfg` 激活路线（CFG selector 随 advertise 字段推导）、优先 DXE GCD 空闲 MMIO 上限回退 `_CRS`；`DLLLA` 位 13 与 32-bit LnkCap 修正。
  - ssdiag 0.9.1–0.9.13 合入：OVR race 多 GPC/全 RECONF 选择与 `--all-cards` 批处理、Hopper GH100 只读扫描、Blackwell GB20x die 表/密集槽位/TPC 矩阵修复、若干 Windows Legacy 触发与 driver 未加载时 `diag-unlock.py` 修复；文档与证据归档（issue #370 等）。

## 二、验证与构建产物

- **主机测试**：`cargo xt --offline` → **640 passed / 0 failed / 1 ignored**。
- **EFI 构建**：`cargo efi --locked` 与 `cargo efi-tx --locked` 均零 warning；`check_efi.py` 返回 2（read-only，`VERDICT: read-only build`）与 0（TX，`VERDICT: TX build (gated artifact)`）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **ssdiag 回归**：`cargo test --manifest-path tools/ssdiag/Cargo.toml --locked` → **162 passed / 0 failed**；`cargo build --release --manifest-path tools/ssdiag/Cargo.toml --locked` 成功。
- **Python 回归**：`python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **191 passed**（含新增 TU11x 判据回归）。
- **资产工具**：Windows（`cargo build --release -p assets --locked`）与 Linux（WSL `--target x86_64-unknown-linux-gnu`）均重建；`generate-tu11x` 生成 64,000 B 文件并自校验 SHA-256 `56e5addb…`。
- **制盘脚本**：`bash -n release/make-usbroot.sh` 通过；PowerShell AST 解析 `PS_OK`。

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc6` | TX 门控事务版（1,700,352 B） | `eb0c41d12dec2595a253d0ff69042dea287f1a7f4b03f145eaefd65f5e861054` |
| `BOOTX64.EFI.readonly.2.3.0-rc6` | 只读负控版（647,680 B） | `cfc066aac926546dad62c94b71889963d735b4a2dc86c432e146641f22e29238` |
| `nv-uefi-unlocker-v2.3.0-rc6.zip` | 全家桶（8 成员；`EFI/BOOT/BOOTX64.EFI` 为上述 TX 版；1,689,365 B） | `9382d05b1bd15e66ac3c27291a9cd3dffb2f95ff20328633681256bbb7e1961a` |
| `ssdiag-x86_64-windows-0.9.13.exe` | 系统内诊断（933,376 B；TU11x 新判据） | `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea` |
| `SHA256SUMS.2.3.0-rc6` | 上述四项的校验和（382 B） | `661f01b68b9290f127e8600c6879a96cd607110ca557de951ef5613f1cda5c5e` |

zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全部通过。

## 三、使用方式与边界

- **16 系用户**：使用 rc6 zip 中的 `make-usbroot.ps1` / `make-usbroot.sh`，默认 `-Family all` 已包含 `tu11x`（或显式 `-Family 16`）。载荷由 `assets` 本地生成或从钉版驱动资产抽取；`v67-tu11x-four-plm.bin` 的 SHA-256 必须为 `56e5addb…`。Secure Boot 开启时需重新签名 EFI。`tpc_unlock = all-off` 为可选，按逐卡 TPC 矩阵决定收益；`rebar = auto` / `rebar_then_tx` 可用，FLR 后会重新应用已验证的 ReBAR pair。
- **系统内验证**：使用 `ssdiag-x86_64-windows-0.9.13.exe`；TU11x 应看到 `[PASS] TU11x fuse-shadow:`、`[PASS] TU11x Gen3 policy:` 与 TPC 矩阵；`VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; ...)`。若 TPC 未启用但 fuse-shadow 状态正常，整体 verdict 仍成立；`VERDICT` 不再要求 FEAT SS0/SS1 或 8 门全开。
- **已知限制**：
  - issue #382 机器上默认 `bootmgfw.efi` 链载在 `CHAIN-BOUNDARY: StartImage enter` 后黑屏挂起，使用 `exit_fw = true` 交回固件可正常进 Windows；`exit_fw` 需要 persistent `BootOrder` 中 Windows Boot Manager 在 loader 前，`BootNext` 自动重放属于本机定制。该链载问题另行排查。
  - `OPT_SM_SPEED_SELECT_*` 影子行改写的实际 SM 速率提升尚未在本仓做基准量化；ssdiag 只验证影子/策略状态，不替代频率/吞吐基准。
  - 所有状态（PLM 门变化、fuse-shadow 覆盖、TPC/Gen3 策略）均为易失，每次引导由 loader 重放；完全断电恢复原状。STOP/异常/未验证 FLR 后同会话绝不重试，需完全断电后正常进 Windows。
  - 回滚：换回上一版 `BOOTX64.EFI`（或 rc5）并删除/恢复 `tx.ini` 中 `tpc_unlock`/`rebar` 项；未改 ESP/VBIOS/NVRAM 任何持久配置。
- 本版为 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。

---

# v2.3.0-rc6 (2026-12-29) — pre-release: standard TU11x unlock flow for GTX 16 / CMP 30HX, ssdiag 0.9.13 fixes the 16-series verdict

**This is an incremental pre-release on top of v2.3.0-rc5 (GitHub marks it Pre-release)**; **the latest stable release remains v2.2.1**. It formally brings the 16 series (GTX 16 / CMP 30HX, TU116/TU117) into the mainline standard flow: four-gate 64 KB golden payload + volatile fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR, with all four PLM gates kept OPEN; it also folds in main work since 2026-12-25 (Quadro override, slow-GOP auto mute, ReBAR fixes) and ssdiag 0.9.13. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. What changed

- **Standard TU11x unlock flow for GTX 16 / CMP 30HX (now included in mainline)**:
  - The golden payload is the downstream-proven `v67-tu11x-four-plm.bin`: 64,000 B, SHA-256 `56e5addb843e5562db9fa7b6dade7b2badea08b4d03822bccabcd09c26ced9d8`, four writes to `DEBUGCTRL_PLM 0x0210e0` / `FLOORSWEEP_PLM 0x0210dc` / `XVE_B_PLM 0x088ab4` / `XP3G_PLM0 0x08e1b0` (all `0xffffffff`); no gate is closed.
  - Standard host stage: snapshot 960 fuse shadows (`0x021100..0x021ffc`) → `DEBUGCTRL.SENSE_ZERO` + `FUSE_CTRL=3` Row-0/1 re-sense → `EN_SW_OVERRIDE=1` → restore readable non-masked shadows → clear the three Gen3-disable shadows (`0x021250`/`0x02157c`/`0x021580`) and seven `OPT_SM_SPEED_SELECT_*` shadows (`0x0217d4..0x0217ec`) → verify safety shadows (`PRIV_SEC_EN=1`, `GSP_DEBUG_DIS=1`, SCP not in debug mode, `FUSE_WDATA=0`) → apply XVE/XP Gen3 policy + GPU/upstream-port `LnkCtl2.TLS=3` → read back `LNKCAP`/`LNKCAP2`. `FUSE_WDATA`/`CMD_WRITE` are never touched; no OTP/NVRAM/VBIOS writes.
  - All four PLM gates stay OPEN (keep-open, same as 20/30-series; no gate-close writes). The handoff acceptance mechanism is **stock-signature restore → clean post-Gen3 FLR** (same shape as 30-series), followed by re-applying XVE/XP policy/TLS and capability readback; when `rebar_then_tx` is enabled, the verified ReBAR pair is re-applied after the FLR.
  - TU11x `tpc_unlock` uses the 20-series standard `cmp_fuse_core`/`cmp_fuse_host` logic; required gates are only `DEBUGCTRL_PLM + FLOORSWEEP_PLM` (no `FEAT_PLM`), with the same `all-off`/explicit-list/`tpc_lock` semantics.
  - `make-usbroot.ps1` / `make-usbroot.sh` and `-Family all` now include `tu11x`; `-Family 16` builds a 16-series-only stick (including CMP 30HX `10de:2189`). Rebuilt `assets` verifies `generate-tu11x` produces the pinned `56e5addb…` golden.
  - First mainline field report (issue #382, GTX 1650 `10de:1f82`, TU117, driver 610.88 Legacy): the loader transaction passed (`TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16`), clean post-FLR and `POST-GOP` intact; in-OS `ssdiag` readback shows 8 TPC / 16 SM. `exit_fw=true` then let Windows boot normally (the default `bootmgfw.efi` chain-load black-screen hang on that host is a separate issue to investigate; `exit_fw` + `BootNext` is a host-specific workaround, not a mandatory upstream configuration).
- **ssdiag 0.9.13: TU11x unlock verdict fixed**:
  - The 16-series route does not write `FEAT_OVR_SM_SPD` (SS0/SS1) and does not open `FEAT_PLM`; SS0/SS1 keeping factory values after FLR (e.g. `0x64245144`/`0x5`) is expected. FEAT SS is not the carrier for TU11x.
  - The TU11x verdict now checks fuse-shadow readback (`EN_SW_OVERRIDE=1`, three Gen3-disable shadows = 0, seven `OPT_SM_SPEED_SELECT_*` shadows = 0, `PRIV_SEC_EN=1`, `GSP_DEBUG_DIS=1`, `FUSE_WDATA=0`) + XVE/XP Gen3 policy/capability (`XP3G_OVR0`/`PRIV_MISC_1`/`LNKCAP`/`LNKCAP2`) + TPC matrix; FEAT SS and 8-gate state print as `[INFO]` on TU11x; the `CANARY` line now says FEAT SS factory values are expected (not the carrier).
  - The output explicitly notes that `OPT_SM_SPEED_SELECT_*` shadows do not mirror into SS0/SS1; readback proves the shadow state/write only and the **effective SM rate still needs a benchmark**.
  - The Turing shifted fuse dump now also prints `OPT_PCIE_BOOT_GEN23_DISABLE 0x02157c` / `OPT_PCIE_BOOT_GEN3_DISABLE 0x021580`.
  - `tools/diag-unlock.py` mirrors the same TU11x verdict, output and CANARY text.
- **Other mainline changes since rc5**:
  - Opt-in Quadro override arms: Turing `0x409654`, Ampere/Ada `0x823808` (off by default); ssdiag default dump covers the full Ampere/Ada FEAT tail and decodes raw override request bits.
  - `console = on|auto|off`: slow-GOP auto mute (median/timeout detection, mutes only the screen mirror, file log continues) for slow-iGPU GOP hang reports.
  - ReBAR: `cya_cfg` activation route (CFG selector derived from advertise), prefer DXE GCD free-MMIO ceiling with `_CRS` fallback; `DLLLA` bit 13 and 32-bit LnkCap fixes.
  - ssdiag 0.9.1–0.9.13 folded in: OVR race multi-GPC/all-RECONF selection and `--all-cards` batch, Hopper GH100 read-only scan, Blackwell GB20x die table/dense slots/TPC matrix fixes, Windows Legacy trigger and `diag-unlock.py` driver-unloaded fixes; docs/evidence archives (e.g. issue #370).

## 2. Verification and build artifacts

- **Host tests**: `cargo xt --offline` → **640 passed / 0 failed / 1 ignored**.
- **EFI builds**: `cargo efi --locked` and `cargo efi-tx --locked` both succeed with zero warnings; `check_efi.py` returns 2 (read-only, `VERDICT: read-only build`) and 0 (TX, `VERDICT: TX build (gated artifact)`); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **ssdiag regression**: `cargo test --manifest-path tools/ssdiag/Cargo.toml --locked` → **162 passed / 0 failed**; `cargo build --release --manifest-path tools/ssdiag/Cargo.toml --locked` succeeds.
- **Python regression**: `python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **191 passed** (including new TU11x verdict regression tests).
- **Asset tools**: Windows (`cargo build --release -p assets --locked`) and Linux (WSL `--target x86_64-unknown-linux-gnu`) both rebuilt; `generate-tu11x` produces a 64,000 B file and self-verifies SHA-256 `56e5addb…`.
- **Maker scripts**: `bash -n release/make-usbroot.sh` passes; PowerShell AST parser returns `PS_OK`.

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc6` | TX gated transaction build (1,700,352 B) | `eb0c41d12dec2595a253d0ff69042dea287f1a7f4b03f145eaefd65f5e861054` |
| `BOOTX64.EFI.readonly.2.3.0-rc6` | Read-only negative-control build (647,680 B) | `cfc066aac926546dad62c94b71889963d735b4a2dc86c432e146641f22e29238` |
| `nv-uefi-unlocker-v2.3.0-rc6.zip` | Bundle (8 members; `EFI/BOOT/BOOTX64.EFI` is the TX build above; 1,689,365 B) | `9382d05b1bd15e66ac3c27291a9cd3dffb2f95ff20328633681256bbb7e1961a` |
| `ssdiag-x86_64-windows-0.9.13.exe` | In-OS diagnostic (933,376 B; TU11x verdict fix) | `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea` |
| `SHA256SUMS.2.3.0-rc6` | Checksums for the four assets above (382 B) | `661f01b68b9290f127e8600c6879a96cd607110ca557de951ef5613f1cda5c5e` |

The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and `sha256sum -c SHA256SUMS.txt` passes after extraction.

## 3. Usage and boundaries

- **16-series users**: use the rc6 zip's `make-usbroot.ps1` / `make-usbroot.sh`; default `-Family all` now includes `tu11x` (or use `-Family 16`). Payloads are generated locally by `assets` or extracted from the pinned driver assets; `v67-tu11x-four-plm.bin` must match SHA-256 `56e5addb…`. Secure Boot requires re-signing the EFI. `tpc_unlock = all-off` is optional and card-dependent per the TPC matrix; `rebar = auto` / `rebar_then_tx` are supported and the verified ReBAR pair is re-applied after FLR.
- **In-OS verification**: use `ssdiag-x86_64-windows-0.9.13.exe`; a TU11x card should show `[PASS] TU11x fuse-shadow:`, `[PASS] TU11x Gen3 policy:` and the TPC matrix, with `VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; ...)`. If TPC unlock was not armed but the fuse-shadow state is valid, the overall verdict still holds; `VERDICT` no longer requires FEAT SS0/SS1 or all 8 gates open.
- **Known limitations**:
  - On the issue #382 host, default `bootmgfw.efi` chain-load hung black after `CHAIN-BOUNDARY: StartImage enter`; `exit_fw = true` handed back to firmware and booted Windows normally. `exit_fw` requires Windows Boot Manager before the loader in persistent `BootOrder`; `BootNext` auto-rearm is host-specific. The chain-load hang is tracked separately.
  - The actual SM-rate effect of the `OPT_SM_SPEED_SELECT_*` shadow edits has not been quantified by a benchmark in this repo; ssdiag verifies shadow/policy state only, not clock/throughput deltas.
  - All state (PLM gate changes, fuse-shadow overrides, TPC/Gen3 policy) is volatile and replayed by the loader every boot; a full power cycle restores stock. After STOP/fault/unverified FLR never retry in the same session; fully power off and boot Windows normally.
  - Rollback: restore the previous `BOOTX64.EFI` (e.g. rc5) and remove/restore `tpc_unlock`/`rebar` entries in `tx.ini`; no ESP/VBIOS/NVRAM persistent configuration is changed.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
