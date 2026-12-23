# v2.3.0-rc4 —— 预发布：L1.5 电源契约门修正（同时清 `_PR0.._PR3`，修复 #331 rc3 复测未生效）

**本版是 v2.3.0-rc3 的增量预发布版（pre-release）**，GitHub 标记为 Pre-release，**最新稳定版仍是 v2.2.1**。相对 rc3 / `4c6fea97`，本版只包含一项功能性修正：`acpi_patch_method = arm_seg+pr3` 的 L1.5 电源契约门从“只改 `_PR3`”修正为“清空所有引用该 rule-a `PowerResource._OFF` 靶的 `_PR0.._PR3` 清单”。其他 rc3 功能（多板 `_CRS` 硬化、链载卷选择 `chain_target_disk`、ssdiag 0.8.33）不变。发布准备全程零 GPU 写入、零真实硬件事务。

## 一、修复内容与现场依据

- **rc3 复测现象（issue #331，Y9000K / GA104S）**：`v2.3.0-rc3` 上 `loader.log` 显示 `PR3 GATE: \_SB_.PC00.PEG1._PR3 ...` 与 `FINAL 4/4`（14 条 edit），但约 8 分钟后的 `ssdiag` 仍为 `NOT_UNLOCKED`、`CANARY cleared + SS gone`，`POWER: card PMCSR = D3 (0x000b)`、root port D0、RTD3 absent。即 `arm_seg+pr3` 没有保住解锁。
- **根因**：Y9000K `ssdt-0a.aml` 中 `PEG1` 有两份电源资源清单引用 `PXP_`：
  - `_PR0` body `0x7d19..0x7d21` = `A4 12 06 01 50 58 50 5F`（`Return(Package(1){PXP_})`）
  - `_PR3` body `0x7d28..0x7d30` = 同上
  - rc3 只把 `_PR3` 改为 `Return(Package(0))+NoOp`，`_PR0` 仍返回 `PXP_`。
  - ACPI 电源资源模型：`_PR0` 是 D0 所需资源，`_PR3` 是 D3hot 所需资源；从 D0 进入 D3hot 时核心先 reference 目标 `_PR3`、再 dereference 旧状态 `_PR0`（Linux `acpi_power_transition` 同此语义）。原厂两者均为 `{PXP}` 时，D0→D3hot 保持引用，到 D3cold 才释放 `_PR3` 并调用 `_OFF`。rc3 清空 `_PR3` 而留下 `_PR0={PXP}`，使 D0→D3hot 释放旧 `_PR0` 仍直接调用 `PXP._OFF`，与门控意图相反。
- **修复**：`plan_pr_gate` 扫描 `_PR0`、`_PR1`、`_PR2`、`_PR3`，对每个解析到该 target PowerResource 的简单 `Return(Package(1){<NameString>})` 方法都生成同长 `Return(Package(0))+NoOp` edit（`A4 12 02 00` + `A3` 填充，`synth_pr_gate_edit`）；日志 NOTE 前缀统一为 `PR GATE`。fail-closed 保持：找不到任何匹配 `_PR0.._PR3`、任一 `_PRx` 提及该资源但形状不是简单单元素 `Return(Package)`、或同一清单方法命中多个 rule-a 靶 → 全拒零写；同作用域已空包视为已门控（其它作用域的空包不掩盖本靶）。显式 `_EJ*` 路径仍保留原厂 `PXP._OFF`/`POFF`/`GC6I` 方法体。配置键仍是 `acpi_patch_method = arm_seg+pr3`（或 `arm_seg+pr3:<list>`），无需改动。
- **Y9000K 19 表金标**：现在共 15 条 edit = 13 条 L1 调用边 + 2 条契约门 edit：`PEG1._PR0`（`0x7d19..0x7d21`）与 `PEG1._PR3`（`0x7d28..0x7d30`）均从 `A4 12 06 01 50 58 50 5F` 改为 `A4 12 02 00 A3 A3 A3 A3`。完整 patch engine 先验后写/读回通过；`_PR0`/`_PR3` 改名/变形拒收与双空包幂等测试均通过。

## 二、验证与构建产物

- **主机测试**：`cargo xt --locked` → **498 passed / 0 failed / 1 ignored**（含更新后的 Y9000K `arm_seg+pr3` 金标）。
- **EFI 门禁**：`cargo efi --locked`（read-only）与 `cargo efi-tx --locked`（TX）均 **0 warning**；`check_efi.py` 分别返回 2（read-only）与 0（TX）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **资产**：

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc4` | TX 门控事务版（1,464,320 B） | `961587d8c2f9057eedb2c90754570f21b21397950a7d8ac67b53d8e41bd249f3` |
| `BOOTX64.EFI.readonly.2.3.0-rc4` | 只读负控版（637,440 B） | `493e75a4a211c2650a498dfead4b066151174ae21412e7966633d657691f71dc` |
| `nv-uefi-unlocker-v2.3.0-rc4.zip` | maker 全家桶（8 成员，含 `EFI/BOOT/BOOTX64.EFI` 与更新后的 README；1,583,574 B） | `8c8d27845240d29063e6050adb6cc0d20995bc680ef6a854130a843c66b31278` |
| `ssdiag-x86_64-windows-0.8.33.exe` | 系统内读写诊断（与 rc3 相同，未变更；654,336 B） | `12b62fb526d64ef4647ab4d5d2ed5f691a4edec81b86dd183fb05a0c0d29a087` |
| `SHA256SUMS.2.3.0-rc4` | 上述四项的校验和（382 B） | `fa42861df712c8345693519dbf0fef34c00c02d7f9d979edb3fe43738b102593` |

本版只重构建 loader（TX 与只读负控），maker 资产可执行文件与 rc3 相同；`ssdiag 0.8.33` 未变更并继续随本页提供；其余 rc1 工具资产（`falcgen` 0.3.3、`pe-sbat` 0.1.0、Secure Boot 制证脚本）继续从 v2.3.0-rc1 release 页使用。zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全通过。

## 三、使用、issue #331 复测与边界

- **升级/复测（#331）**：只换 U 盘或内部分区布局里的 `EFI/BOOT/BOOTX64.EFI` 为 `BOOTX64.EFI.2.3.0-rc4`，或直接用 `nv-uefi-unlocker-v2.3.0-rc4.zip` 里的同一文件；`tx.ini` 配置保持不变（`i_know_what_i_am_doing = 5`、`acpi_patch = all`、`acpi_patch_method = arm_seg+pr3`）。Secure Boot 开启时需重新签名。
- **新版本日志验收点**：应看到两条 `PR GATE` NOTE，分别对应 `\_SB_.PC00.PEG1._PR0` 与 `\_SB_.PC00.PEG1._PR3`，均为 `Return(Package(1){PXP_}) -> Return(Package(0))`；Y9000K 应为 **15 条 edit、4 张表、`FINAL 4/4`**。`POWER: card PMCSR = D3` 仍可能出现（运行时 D3 本身允许），目标是 D3 切换不再隐式调用 `PXP._OFF`。
- **若 rc4 仍回锁**：说明问题不在 `_PR0/_PR3` 的 ACPI 核心释放路径；下一步优先排查 `_DSD` 的 `FundamentalDeviceResetTriggeredOnD3ToD0` / 驱动 RTD3 复位，以及 `NVJT` `_DSM` 的 GC6 能力面。请回传 rc4 `loader.log`、完整 `ssdiag` 输出与 Windows `nvlddmkm` 事件日志；可另做一轮 `EnableRuntimePowerManagement=0` 的 A/B 对照。**本版真机效果待 #331 现场复测确认，不预先声称已验证成功。**
- **回滚**：换回 `BOOTX64.EFI.2.3.0-rc3` 即可；ACPI 补丁仅作用于运行期内核表内存，易失、每引导重放，不写固件、不改 NVRAM；写档仍遵守 verify-all-before-write / read-back / rollback；STOP/异常后同会话绝不重试。
- 本版是 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。

---

# v2.3.0-rc4 — pre-release: L1.5 power-contract gate corrected (clear `_PR0.._PR3`, fixing #331 rc3 retest failure)

**This is an incremental pre-release on top of v2.3.0-rc3**; GitHub marks it Pre-release, and **the latest stable release remains v2.2.1**. Relative to rc3 / `4c6fea97`, this release contains one functional correction: the L1.5 power-contract gate of `acpi_patch_method = arm_seg+pr3` changed from "rewrite only `_PR3`" to "clear every `_PR0.._PR3` list that references the rule-a `PowerResource._OFF` target". All other rc3 features (multi-board `_CRS` hardening, chain volume selection `chain_target_disk`, ssdiag 0.8.33) are unchanged. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. Fix and field evidence

- **rc3 retest symptom (issue #331, Y9000K / GA104S)**: on `v2.3.0-rc3` the loader log showed `PR3 GATE: \_SB_.PC00.PEG1._PR3 ...` and `FINAL 4/4` (14 edits), yet the in-OS `ssdiag` about 8 minutes later still reported `NOT_UNLOCKED`, `CANARY cleared + SS gone`, `POWER: card PMCSR = D3 (0x000b)`, root port D0, RTD3 absent. The `arm_seg+pr3` gate did not retain the unlock.
- **Root cause**: in the Y9000K `ssdt-0a.aml`, `PEG1` has two power-resource lists referencing `PXP_`:
  - `_PR0` body `0x7d19..0x7d21` = `A4 12 06 01 50 58 50 5F` (`Return(Package(1){PXP_})`)
  - `_PR3` body `0x7d28..0x7d30` = the same bytes
  - rc3 rewrote only `_PR3` to `Return(Package(0))+NoOp`, leaving `_PR0` returning `PXP_`.
  - ACPI power-resource model: `_PR0` lists resources required in D0 and `_PR3` lists resources required in D3hot; on a D0→D3hot transition the core first references target `_PR3` resources and then dereferences the old-state `_PR0` resources (same semantics as Linux `acpi_power_transition`). With the stock `{PXP}` in both lists, D0→D3hot keeps the reference and only D3cold releases `_PR3` and calls `_OFF`. Clearing `_PR3` while leaving `_PR0={PXP}` made D0→D3hot release `_PR0` and still call `PXP._OFF` — the opposite of the gate's intent.
- **Fix**: `plan_pr_gate` now scans `_PR0`, `_PR1`, `_PR2`, and `_PR3` and emits a same-length `Return(Package(0))+NoOp` edit (`A4 12 02 00` + `A3` fill, `synth_pr_gate_edit`) for every simple `Return(Package(1){<NameString>})` method resolving to the target PowerResource; log NOTE prefix is now `PR GATE`. Fail-closed behavior is preserved: no matching `_PR0.._PR3` reference, any `_PRx` mentioning the resource but not shaped as a simple single-element `Return(Package)`, or one list method matching multiple rule-a targets refuses the whole plan with zero writes; a same-scope empty list counts as already gated (an empty list in another scope never masks the target). Explicit `_EJ*` paths keep the stock `PXP._OFF`/`POFF`/`GC6I` bodies. The configuration key remains `acpi_patch_method = arm_seg+pr3` (or `arm_seg+pr3:<list>`); no ini change is needed.
- **Y9000K 19-table golden**: now 15 edits = 13 L1 call-edge edits + 2 contract-gate edits: `PEG1._PR0` (`0x7d19..0x7d21`) and `PEG1._PR3` (`0x7d28..0x7d30`) both change from `A4 12 06 01 50 58 50 5F` to `A4 12 02 00 A3 A3 A3 A3`. The full patch engine verify-before-write/read-back passes; `_PR0`/`_PR3` rename/shape refusal and both-empty idempotence tests pass.

## 2. Verification and build artifacts

- **Host tests**: `cargo xt --locked` -> **498 passed / 0 failed / 1 ignored** (including the updated Y9000K `arm_seg+pr3` golden).
- **EFI gates**: `cargo efi --locked` (read-only) and `cargo efi-tx --locked` (TX) both **0 warnings**; `check_efi.py` returns 2 (read-only) and 0 (TX); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **Assets**:

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc4` | TX gated transaction build (1,464,320 B) | `961587d8c2f9057eedb2c90754570f21b21397950a7d8ac67b53d8e41bd249f3` |
| `BOOTX64.EFI.readonly.2.3.0-rc4` | Read-only negative-control build (637,440 B) | `493e75a4a211c2650a498dfead4b066151174ae21412e7966633d657691f71dc` |
| `nv-uefi-unlocker-v2.3.0-rc4.zip` | Maker bundle (8 members, includes `EFI/BOOT/BOOTX64.EFI` and the updated README; 1,583,574 B) | `8c8d27845240d29063e6050adb6cc0d20995bc680ef6a854130a843c66b31278` |
| `ssdiag-x86_64-windows-0.8.33.exe` | In-OS read/write diagnostic (unchanged from rc3; 654,336 B) | `12b62fb526d64ef4647ab4d5d2ed5f691a4edec81b86dd183fb05a0c0d29a087` |
| `SHA256SUMS.2.3.0-rc4` | Checksums for the four assets above (382 B) | `fa42861df712c8345693519dbf0fef34c00c02d7f9d979edb3fe43738b102593` |

Only the loader was rebuilt (TX and read-only control); the maker asset executables are identical to rc3. `ssdiag 0.8.33` is unchanged and remains on this page; the other rc1 tool assets (`falcgen` 0.3.3, `pe-sbat` 0.1.0, Secure Boot certificate scripts) remain on the v2.3.0-rc1 release page. The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and passes `sha256sum -c SHA256SUMS.txt` after extraction.

## 3. Usage, issue #331 retest, and boundaries

- **Upgrade / retest (#331)**: replace only the USB stick's (or internal layout's) `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.3.0-rc4`, or use the same file from `nv-uefi-unlocker-v2.3.0-rc4.zip`; keep `tx.ini` unchanged (`i_know_what_i_am_doing = 5`, `acpi_patch = all`, `acpi_patch_method = arm_seg+pr3`). Secure Boot must re-sign the new EFI.
- **Expected log check**: two `PR GATE` NOTEs for `\_SB_.PC00.PEG1._PR0` and `\_SB_.PC00.PEG1._PR3`, each `Return(Package(1){PXP_}) -> Return(Package(0))`; on Y9000K expect **15 edits, 4 tables, `FINAL 4/4`**. `POWER: card PMCSR = D3` may still appear (runtime D3 itself is allowed) — the goal is that the D3 transition no longer invokes `PXP._OFF` implicitly.
- **If rc4 still relocks**: the `_PR0/_PR3` ACPI-core release path is exonerated; next suspects are the `_DSD` `FundamentalDeviceResetTriggeredOnD3ToD0` / driver RTD3 reset and the `NVJT` `_DSM` GC6 capability surface. Please attach the rc4 `loader.log`, full `ssdiag` output, and Windows `nvlddmkm` event logs; an additional `EnableRuntimePowerManagement=0` A/B is useful. **Real-hardware effect awaits the #331 field retest and is not claimed as verified.**
- **Rollback**: switch back to `BOOTX64.EFI.2.3.0-rc3`; the ACPI patch is volatile runtime in-memory table repair, replayed every boot, writes neither firmware nor NVRAM; write tiers keep verify-all-before-write / read-back / rollback; after a STOP or fault never retry in the same session.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
