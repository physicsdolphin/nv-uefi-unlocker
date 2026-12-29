# v2.3.0-rc6（2026-12-29）—— 预发布：GTX 16 / CMP 30HX 标准 TU11x 解锁流程正式入主线，ssdiag 0.9.13 修正 16 系判据

**本版是 v2.3.0-rc5 之后的增量预发布（GitHub 标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。本版正式把 16 系（GTX 16 / CMP 30HX，TU116/TU117）纳入主线标准流程：四门 64 KB 金标 payload + 易失 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR，四扇 PLM 门保持 OPEN；同时合入 2026-12-25 之后 main 的 slow-GOP 自适应静音、ReBAR 修正与 ssdiag 0.9.13；**20/30/40 系 Quadro override 在本版改为默认开启（门控反向）**。发布准备零 GPU 写入、零真实硬事务。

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
- **Quadro override 默认开启（rc6 门控反向，20/30/40 系）**：
  - 20 系 Turing（非 TU11x）与 30/40 系 Ampere/Ada 默认自动执行硬件 Quadro override，无需再写 `quadro = true` 或放 `\tx-quadro.txt`。Turing 写 `FEAT_OVR_QUADRO 0x409654 = 0x03900888` 并读回 `FECS_FEATURE_READOUT 0x409660`（掩码 `0x33f == 0x300`）；Ampere/Ada 写 `NV_FUSE_FEATURE_OVERRIDE_QUADRO 0x823808 = 0x03900888` 并读回 `FEAT_READOUT_0 0x823814`（同掩码），FLR 后验证 AON 存活；Turing 保持默认 no-FLR 交棒并在交棒前再次读回。
  - 显式关闭：`tx.ini` 写 `quadro = false`，或 U 盘根放 `\tx-no-quadro.txt`。旧 `\tx-quadro.txt` 保留为显式开启别名（与默认相同）；`quadro` 键与任一 marker 同设、或两个 marker 同在 = `INI-REFUSED`（拒绝引导、GPU 零写）。
  - 主开关熔丝非 0 时仍零写跳过（Ampere/Ada `0x8203f0`；Turing 移位 bank `0x213f0`，`0x8203f0` 在 TU10x 被 PLM 挡）。
  - **16 系（GTX 16 / CMP 30HX）不执行 Quadro override**：标准 TU11x 流程仍显式跳过并写日志。金标四门不开 `FEAT_PLM 0x409650`；`FEAT_OVR_QUADRO 0x409654` 是 FEAT 块寄存器而非 `0x21xxx` fuse shadow 行，当前没有已映射的 fuserow 等价物（移位 bank 的 `0x2138c` 是 `SECURE_FEAT_OVR_QUADRO_WR` 写安全别名，不是 override 数据）；且 Turing FEAT 不活过 TU11x 必需的 clean post-Gen3 FLR。`quadro = false` / `\tx-no-quadro.txt` 在 16 系上无额外效果。
- **main 自 rc5 以来的其他合入**：
  - Quadro override（**rc6 起默认开启**，见上条）：Turing `0x409654`、Ampere/Ada `0x823808`，ssdiag 默认转储补齐 Ampere/Ada FEAT tail 并解码原始 override 请求位。
  - `console = on|auto|off`：慢 GOP 自动静音（超时/中位检测，仅关屏显镜像，文件日志保留），修复慢 iGPU GOP 挂起类报告。
  - ReBAR：`cya_cfg` 激活路线（CFG selector 随 advertise 字段推导）、优先 DXE GCD 空闲 MMIO 上限回退 `_CRS`；`DLLLA` 位 13 与 32-bit LnkCap 修正。
  - ssdiag 0.9.1–0.9.13 合入：OVR race 多 GPC/全 RECONF 选择与 `--all-cards` 批处理、Hopper GH100 只读扫描、Blackwell GB20x die 表/密集槽位/TPC 矩阵修复、若干 Windows Legacy 触发与 driver 未加载时 `diag-unlock.py` 修复；文档与证据归档（issue #370 等）。

## 二、验证与构建产物

- **主机测试**：`cargo xt --offline` → **641 passed / 0 failed / 1 ignored**（含 Quadro 默认开启/显式关闭回归）。
- **EFI 构建**：`cargo efi --locked` 与 `cargo efi-tx --locked` 均零 warning；`check_efi.py` 返回 2（read-only，`VERDICT: read-only build`）与 0（TX，`VERDICT: TX build (gated artifact)`）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **ssdiag 回归**：`cargo test --manifest-path tools/ssdiag/Cargo.toml --locked` → **162 passed / 0 failed**；`cargo build --release --manifest-path tools/ssdiag/Cargo.toml --locked` 成功。
- **Python 回归**：`python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **191 passed**（含新增 TU11x 判据回归）。
- **资产工具**：Windows（`cargo build --release -p assets --locked`）与 Linux（WSL `--target x86_64-unknown-linux-gnu`）均重建；`generate-tu11x` 生成 64,000 B 文件并自校验 SHA-256 `56e5addb…`。
- **制盘脚本**：`bash -n release/make-usbroot.sh` 通过；PowerShell AST 解析 `PS_OK`。

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc6` | TX 门控事务版（1,702,400 B；Quadro 默认开启） | `b9637ef19b936973194ea1954fec11bc3081b18d22d1c56f805ab7e7e1e2f98e` |
| `BOOTX64.EFI.readonly.2.3.0-rc6` | 只读负控版（647,680 B） | `dd054c1d00f0f1702b723c851ef5331b067f703dc00134fb2f01b52400126551` |
| `nv-uefi-unlocker-v2.3.0-rc6.zip` | 全家桶（8 成员；`EFI/BOOT/BOOTX64.EFI` 为上述 TX 版；1,691,307 B） | `74222347cd92143918d725618789bc1cdd71950b0cf0be016837c6ba50789841` |
| `ssdiag-x86_64-windows-0.9.13.exe` | 系统内诊断（933,376 B；TU11x 新判据） | `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea` |
| `SHA256SUMS.2.3.0-rc6` | 上述四项的校验和（382 B） | `d419a3ca9149f10056ce03a8d1e27c2b875fd5babf0352a7a61cc70ea52c95c2` |

zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全部通过。

## 三、使用方式与边界

- **16 系用户**：使用 rc6 zip 中的 `make-usbroot.ps1` / `make-usbroot.sh`，默认 `-Family all` 已包含 `tu11x`（或显式 `-Family 16`）。载荷由 `assets` 本地生成或从钉版驱动资产抽取；`v67-tu11x-four-plm.bin` 的 SHA-256 必须为 `56e5addb…`。Secure Boot 开启时需重新签名 EFI。`tpc_unlock = all-off` 为可选，按逐卡 TPC 矩阵决定收益；`rebar = auto` / `rebar_then_tx` 可用，FLR 后会重新应用已验证的 ReBAR pair。
- **20/30/40 系 Quadro 默认行为**：默认自动写 Quadro override（`0x409654` / `0x823808`），无需 `quadro` 键或 `\tx-quadro.txt`；如不希望启用，在 `tx.ini` 写 `quadro = false` 或放 `\tx-no-quadro.txt`。16 系标准流程不包含 Quadro（见上）。
- **系统内验证**：使用 `ssdiag-x86_64-windows-0.9.13.exe`；TU11x 应看到 `[PASS] TU11x fuse-shadow:`、`[PASS] TU11x Gen3 policy:` 与 TPC 矩阵；`VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; ...)`。若 TPC 未启用但 fuse-shadow 状态正常，整体 verdict 仍成立；`VERDICT` 不再要求 FEAT SS0/SS1 或 8 门全开。
- **已知限制**：
  - issue #382 机器上默认 `bootmgfw.efi` 链载在 `CHAIN-BOUNDARY: StartImage enter` 后黑屏挂起，使用 `exit_fw = true` 交回固件可正常进 Windows；`exit_fw` 需要 persistent `BootOrder` 中 Windows Boot Manager 在 loader 前，`BootNext` 自动重放属于本机定制。该链载问题另行排查。
  - `OPT_SM_SPEED_SELECT_*` 影子行改写的实际 SM 速率提升尚未在本仓做基准量化；ssdiag 只验证影子/策略状态，不替代频率/吞吐基准。
  - 所有状态（PLM 门变化、fuse-shadow 覆盖、TPC/Gen3 策略）均为易失，每次引导由 loader 重放；完全断电恢复原状。STOP/异常/未验证 FLR 后同会话绝不重试，需完全断电后正常进 Windows。
  - 回滚：换回上一版 `BOOTX64.EFI`（或 rc5）并删除/恢复 `tx.ini` 中 `tpc_unlock`/`rebar` 项；如需保持旧 rc6 行为可在 `tx.ini` 写 `quadro = false`（或放 `\tx-no-quadro.txt`）；未改 ESP/VBIOS/NVRAM 任何持久配置。
- 本版为 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。
