# v2.3.0-rc2 —— 预发布：根桥 `_CRS` 求值器支持 AML Increment/Decrement（B550I 高 MMIO 窗修复）

**本版是 v2.3.0-rc1 的增量预发布版（pre-release）**，GitHub 侧标记为 Pre-release，**最新稳定版仍是 v2.2.1**。功能集合与 rc1 相同（完整说明见 [`RELEASE-NOTES-2.3.0-rc1.md`](RELEASE-NOTES-2.3.0-rc1.md)）；本版只修 loader 的根桥 `_CRS` AML 求值器，解决 issue #315 中 B550I 上 `_CRS` 求值失败、Stage B 只看到 EFI 288 MiB 窗口因而拒绝 32 GiB 的问题。

## 一、修复内容

- **根因**：Gigabyte B550I AORUS PRO AX 官方固件（FHd/FHa；FHc 已下架）的 DSDT 中 `PCI0._CRS` 是 Method，计算 `_MAX = base + (len - 1)` 时使用 AML `Decrement`（opcode `0x76`）。rc1 的 `loader/src/acpi_crs_core.rs` 对 `0x75/0x76` 返回 `increment/decrement opcode unsupported`，导致 `_CRS` 求值失败后回退静态模板（`Medium`、`pool=None`）；Stage B 的 ceiling 只剩 EFI 当前分配的 288 MiB，32 GiB demand 被 `WindowTooSmall` 拒绝（零写）。
- **修复**：实现 AML `Increment`/`Decrement`（`0x75/0x76`）：读取目标当前值、加/减 1 并写回目标，返回新值（匹配 `_MAX = MIN + LEN - 1` 语义）；新增 host 回归测试 `increment_decrement_operators_return_new_value_and_update_target`。
- **验证**：官方 FHd 固件提取出的全部 5 个 DSDT 变体（填入运行时形态的 `BRB/BRL/MBB/MBL/MAB/MAL/MAM` 值）在修复后均成功求出 QWordMemory 高窗；修复前均失败于 `decrement opcode unsupported`。`cargo xt --locked` → **485 passed / 0 failed**；`cargo efi --locked` 与 `cargo efi-tx --locked` 均 **0 warning**；`check_efi.py` 分别返回 2（read-only）与 0（TX）。
- **边界**：B550I 并非没有 ACPI 高 MMIO 窗口；其静态 DSDT 中的 `MBB/MBL/MAB/MAL/MAM` 是占位值，运行时由固件 `PciRootBridge` DXE 回填。Linux 同主板 Above 4G 实机 dmesg 可见 `root bus resource [mem 0x...-0xffffffffff window]`。本版只证明求值器现在能读出 `_CRS` 高窗；**rc2 能否在该机实际放下 32 GiB BAR1 并启动 Windows，仍需真机回传日志确认**，本版不预先声称 32 GiB 成功。发布准备全程零 GPU 写入、零真实硬件事务。

## 二、资产

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc2` | TX 门控事务版（1,359,872 B） | `15860dc9cb56b15c27bf1056ddb9f023a9d9e10bde961cc02af32f7e95d20813` |
| `BOOTX64.EFI.readonly.2.3.0-rc2` | 只读负控版（607,744 B） | `50473de89b293674dd8fdfed8e243aa4a493a85b723d0c146776058a2a99e1db` |
| `nv-uefi-unlocker-v2.3.0-rc2.zip` | maker 全家桶（8 成员，含 `EFI/BOOT/BOOTX64.EFI`；1,534,072 B） | `e45bc9ba4a09285751f41eb38a250f8b1543b5e33b905739d0be9adad37df5d0` |
| `SHA256SUMS.2.3.0-rc2` | 上述三项的校验和（283 B） | `9d2f583dc8372699b3d93777284ac2fa45d000403ceb6e2cbd1c5ccb6a15e525` |

rc2 只改 loader；**rc1 的工具资产保持不变**（`ssdiag-x86_64-windows-0.8.31.exe`、`falcgen` 0.3.3、`pe-sbat` 0.1.0、Secure Boot 制证脚本），继续从 v2.3.0-rc1 release 页使用。zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全通过。

## 三、使用与边界

- 升级：只换 U 盘 `EFI/BOOT/BOOTX64.EFI` 为 `BOOTX64.EFI.2.3.0-rc2`，或直接用 `nv-uefi-unlocker-v2.3.0-rc2.zip` 里的同一文件；rc1 的资产/booter/GSP/载荷配置继续可用。Secure Boot 开启时需重新签名。
- 复测 #315 的配置不变：`i_know_what_i_am_doing = 5`、`rebar = 15/9`、`rebar_realloc = best-effort`、`rebar_then_tx`、`reconnect = off`。重点回收 loader.log 的 `PLATFORM-ACPI`、`PLATFORM-WINDOW`、`REBAR-PLACE` 行与启动后 `ssdiag` 输出。
- 回滚：换回 `BOOTX64.EFI.2.3.0-rc1` 即可；`_CRS` 求值只读，不写固件、不改 NVRAM；Stage B 写操作仍按原事务纪律执行。
- 本版是 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。

---

# v2.3.0-rc2 — pre-release: root-bridge `_CRS` evaluator supports AML Increment/Decrement (B550I high-MMIO window fix)

**This is an incremental pre-release on top of v2.3.0-rc1**; GitHub marks it Pre-release, and **the latest stable release remains v2.2.1**. The feature set is unchanged from rc1 (full notes: [`RELEASE-NOTES-2.3.0-rc1.en.md`](RELEASE-NOTES-2.3.0-rc1.en.md)); rc2 only fixes the loader's root-bridge `_CRS` AML evaluator, addressing issue #315 where `_CRS` evaluation failed on B550I, Stage B saw only the 288 MiB EFI window, and therefore refused 32 GiB.

## 1. Fix

- **Root cause**: in the Gigabyte B550I AORUS PRO AX official firmware (FHd/FHa; FHc has been removed from the download page), the DSDT's `PCI0._CRS` is a Method that builds `_MAX = base + (len - 1)` with the AML `Decrement` opcode (`0x76`). rc1's `loader/src/acpi_crs_core.rs` returned `increment/decrement opcode unsupported` for `0x75/0x76`, so `_CRS` evaluation failed and fell back to the static template (`Medium`, `pool=None`); Stage B's ceiling was then only the 288 MiB currently allocated in the EFI descriptors, and the 32 GiB demand was refused with `WindowTooSmall` (zero writes).
- **Fix**: implement AML `Increment`/`Decrement` (`0x75/0x76`): read the target's current value, add/subtract one, write it back, and return the new value (matching `_MAX = MIN + LEN - 1`). Added host regression test `increment_decrement_operators_return_new_value_and_update_target`.
- **Verification**: all five DSDT variants extracted from the official FHd firmware (filled with runtime-shaped `BRB/BRL/MBB/MBL/MAB/MAL/MAM` values) now evaluate successfully to the QWordMemory high window; before the fix all failed with `decrement opcode unsupported`. `cargo xt --locked` -> **485 passed / 0 failed**; `cargo efi --locked` and `cargo efi-tx --locked` -> **0 warnings**; `check_efi.py` returned 2 (read-only) and 0 (TX) respectively.
- **Boundary**: B550I does have a high-MMIO ACPI window; the static DSDT's `MBB/MBL/MAB/MAL/MAM` are placeholders patched at runtime by the firmware's `PciRootBridge` DXE driver. Linux dmesg on the same board with Above 4G enabled shows `root bus resource [mem 0x...-0xffffffffff window]`. This release only proves the evaluator can now read the `_CRS` high window; **whether rc2 can actually place a 32 GiB BAR1 and boot Windows on that machine still requires field logs**, so rc2 does not claim 32 GiB success in advance. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 2. Assets

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc2` | TX gated transaction build (1,359,872 B) | `15860dc9cb56b15c27bf1056ddb9f023a9d9e10bde961cc02af32f7e95d20813` |
| `BOOTX64.EFI.readonly.2.3.0-rc2` | Read-only negative-control build (607,744 B) | `50473de89b293674dd8fdfed8e243aa4a493a85b723d0c146776058a2a99e1db` |
| `nv-uefi-unlocker-v2.3.0-rc2.zip` | Maker bundle (8 members, includes `EFI/BOOT/BOOTX64.EFI`; 1,534,072 B) | `e45bc9ba4a09285751f41eb38a250f8b1543b5e33b905739d0be9adad37df5d0` |
| `SHA256SUMS.2.3.0-rc2` | Checksums for the three assets above (283 B) | `9d2f583dc8372699b3d93777284ac2fa45d000403ceb6e2cbd1c5ccb6a15e525` |

Only the loader changed in rc2; **the rc1 tool assets are unchanged** (`ssdiag-x86_64-windows-0.8.31.exe`, `falcgen` 0.3.3, `pe-sbat` 0.1.0, Secure Boot certificate scripts) and remain available on the v2.3.0-rc1 release page. The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and passes `sha256sum -c SHA256SUMS.txt` after extraction.

## 3. Usage and boundaries

- Upgrade: replace only the USB stick's `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.3.0-rc2`, or use the same file from `nv-uefi-unlocker-v2.3.0-rc2.zip`; rc1 asset/booter/GSP/payload configurations remain valid. Secure Boot must re-sign the new EFI.
- Retest #315 with the same configuration: `i_know_what_i_am_doing = 5`, `rebar = 15/9`, `rebar_realloc = best-effort`, `rebar_then_tx`, `reconnect = off`. Please capture the loader.log `PLATFORM-ACPI`, `PLATFORM-WINDOW`, `REBAR-PLACE` lines and the post-boot `ssdiag` output.
- Rollback: switch back to `BOOTX64.EFI.2.3.0-rc1`; `_CRS` evaluation is read-only and writes neither firmware nor NVRAM; Stage B writes remain under the original transaction discipline.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
