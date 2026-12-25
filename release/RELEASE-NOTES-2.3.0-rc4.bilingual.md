# v2.3.0-rc4（2026-12-25 替换构建）—— 预发布：L2 `guard` 取代已撤销的 `_PRx` 契约门（修复 #331 rc4 GPU 消失）

**本页是 v2.3.0-rc4 的替换预发布构建（GitHub 仍标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。2026-12-25 用 L2 `guard` 实现重新构建并替换了原 rc4 资产：原 rc4 清空 `_PR0.._PR3` 的 L1.5 电源契约门已被现场证明会让 GPU 掉总线（issue #331：`Present: False`、`CM_PROB_PHANTOM`），该路线整体撤销。本版 `acpi_patch_method = arm_seg+pr3` 仅兼容映射到 `guard`；`_PR0.._PR3`、`_ON`、`_STA` 保持原厂不动。发布准备全程零 GPU 写入、零真实硬件事务。

## 一、修复内容与现场依据

- **rc4 现场现象（issue #331，Y9000K 2022 82TD / RTX 3080 Ti Laptop `10de:2460`）**：`v2.3.0-rc4` 旧构建上 loader 显示 15 条 edit / 4 张表 / `FINAL 4/4`，`PEG1._PR0` 与 `PEG1._PR3` 均被改写为 `Return(Package(0))`；进入 Windows 后独显未枚举（`Present: False`、`CM_PROB_PHANTOM`、`no NVIDIA display adapter memory ranges found`），事件日志无 `nvlddmkm` 错误。
- **旧 rc4 根因**：`_PR0.._PR3` 不是单纯的“隐式触发清单”，而是 ACPI PowerResource 引用协议。把 `PEG1._PR0`/`_PR3` 同时清空后，`PowerResource.PXP_` 不再被任何电源状态引用，引用计数归零；OS 的未使用电源资源清理或缺少 `_ON` 上电路径使 GPU 从总线掉线。rc3 只清 `_PR3` 时 GPU 仍在但解锁回锁；rc4 清空全部 `_PRx` 后连设备都消失。
- **新方案 L2 `guard`**：
  - 分类靶的**公开方法体**等长改为 `Return(0)+NoOp`：Y9000K 上为 `PXP_._OFF`、`PEG1.POFF`、`GC6I` 三个靶。ACPI 核心隐式 D3/`_PRx`、ambient `_OS`/`_PS3`、驱动 GC6 等所有走公开靶的入口都被拦住。
  - **`_PR0.._PR3`、`_ON`、`_STA` 保持原厂字节不动**：PowerResource 引用协议不断开，GPU 不再因引用计数归零而掉总线。
  - **显式 `_EJ*` 路径保留原厂实现**：从 GPU 锚定 `_EJ*` 根反向可达性收集路径上的非根方法，把它们原体复制为同 ACPI scope 的私有 helper（`G000`..）；非根原方法体绝不改写，只有显式根调用点等长改名到私有副本；私有副本内部调用也重定向到其他私有副本。Y9000K 上 `_EJ0 -> G000(PXP_._OFF) -> G001(POFF)/G002(GC6I)`，4 处内部重定向，helper AML 954 B。
  - **静态允许路径，无 runtime token**：AML 没有 try/finally，提前 `Return` 不会泄漏权限；只有显式根能进入私有副本，ambient 调用共享中间方法仍走公开 no-op 路径。
  - **UEFI 注入**：把 XSDT 中最后一张有效 SSDT 复制到 `ACPI_RECLAIM` 内存，在副本上应用该表编辑并追加 helper AML，再同长改写 XSDT 条目指向副本；原表不覆写，整表读回校验，失败逆序回滚。RSDT-only、无宿主 SSDT、目标为 `_EJ*` 根、解析/名称冲突等一律 fail-closed 零写。

## 二、验证与构建产物

- **主机测试**：`cargo xt --offline` → **547 passed / 0 failed / 1 ignored**；其中 guard 定向测试 8/8，包括 Y9000K 19 表金标 `real_y9000k_guard`（4 条源 edit、3 helper/G000-G002、4 处内部重定向、`_PR0/_PR3` 原样保留、954 B helper AML）。
- **EFI 门禁**：`cargo efi --locked`（read-only，1 个既有 `marker_bytes` dead_code warning）与 `cargo efi-tx --locked`（TX）构建成功；`check_efi.py` 分别返回 2（read-only）与 0（TX）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **资产（替换后）**：

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc4` | TX 门控事务版（1,584,128 B） | `25708038dfc9acf7d6749aded1b5d83ff67f85182963934be83392a16e3571ad` |
| `BOOTX64.EFI.readonly.2.3.0-rc4` | 只读负控版（637,952 B） | `90fd99b6b2e2f646b5c9ad3e922166ce00fc19f94edd46e7d3a6ab29209411a0` |
| `nv-uefi-unlocker-v2.3.0-rc4.zip` | 全家桶（8 成员；`EFI/BOOT/BOOTX64.EFI` 为上述 TX 版；1,635,613 B） | `d4730625a9b75e1208596209a32cfb8d43594e4e1eb6d13806d55249bc5430d3` |
| `ssdiag-x86_64-windows-0.8.33.exe` | 系统内诊断（未变更；654,336 B） | `12b62fb526d64ef4647ab4d5d2ed5f691a4edec81b86dd183fb05a0c0d29a087` |
| `SHA256SUMS.2.3.0-rc4` | 上述四项的校验和（386 B） | `c4e120c7b6e1b767826f89df7d69bcb51a3169a98d2afe45dc7bb079fd1fa40e` |

zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 已验证全通过。

## 三、使用、issue #331 预期效果与边界

- **升级/复测（#331）**：只换 U 盘或内部 ESP 里的 `EFI/BOOT/BOOTX64.EFI` 为新的 `BOOTX64.EFI.2.3.0-rc4`，或使用新 zip 内同一文件；`tx.ini` 配置保持不变（`i_know_what_i_am_doing = 5`、`acpi_patch = all`、`acpi_patch_method = arm_seg+pr3`，旧值会自动映射到 `guard`）。Secure Boot 开启时需重新签名。
- **新版本日志验收点**：
  - `tier armed (... method guard ...)`；
  - `NOTE GUARD:` 汇总应显示 **3 个公开靶、3 个私有 helper、1 个显式根重定向、954 B helper AML**；应有 G000/G001/G002 三条 `GUARD HELPER`；
  - 4 条源 edit：`PXP_._OFF`、`POFF`、`GC6I` 三个公开体变 `Return(0)+NoOp`，以及 `_EJ0` 调用点 `_OFF`→`G000`；
  - 必须有 `PASS ... copied to ACPI_RECLAIM`、`PASS XSDT entry[...]` 与 `FINAL ... 1 host SSDT helper copy + 1 XSDT repoint`；
  - 不应再出现 `PR GATE`，也不应改写 `_PR0`/`_PR3`。
- **该 #331 机器上的预期效果**：
  - **GPU 应重新正常枚举**（修复 rc4 的 `CM_PROB_PHANTOM`）：`_PR0`/`_PR3`/`_ON` 原厂完整，`PowerResource.PXP_` 引用协议未断。
  - **ambient 回锁路径应被阻断**：`PXP_._OFF`、`POFF`、`GC6I` 公开体为 no-op，ACPI 核心 D3/隐式入口和驱动/ambient 调用无法通过它们执行断轨；目标是在混合模式下保住解锁（`UNLOCKED` + canary intact）。
  - **显式热切换仍可用**：`_EJ0` 走私有 `G000`/`G001`/`G002` 原厂副本链，不再像 `full_nop` 那样把热切换一起打掉（含 `M239`/`HTPL` 原副作用）。
  - **边界**：`_EJ*` 闭包之外的非标准断电入口（直接 EC/SMI/WMI）、`_DSD` 的 `FundamentalDeviceResetTriggeredOnD3ToD0`/驱动 RTD3 复位等不在本次拦截范围；若 GPU 已回来但仍回锁，请回传 loader.log、ssdiag 与 `nvlddmkm` 事件，下一步查这些路径。全新的 ACPI_RECLAIM 副本 + XSDT 重指向注入尚未在真机验证 Windows 接受度，本次仅在宿主/模拟器与 QEMU 无 GPU 负控上验证；真机效果待 #331 复测确认，不预先声称成功。
- **回滚**：换回 `BOOTX64.EFI.2.3.0-rc3` 即可；ACPI 补丁仅作用于运行期内核表内存，易失、每引导重放，不写固件、不改 NVRAM；写档保持 verify-all-before-write / read-back / rollback；STOP/异常后同会话绝不重试。
- 本版是 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。

---

# v2.3.0-rc4 (replacement build, 2026-12-25) — pre-release: L2 `guard` replaces the retired `_PRx` contract gate (fixes #331 rc4 GPU disappearance)

**This is a replacement pre-release build for v2.3.0-rc4 (GitHub still marks it Pre-release)**; **the latest stable release remains v2.2.1**. On 2026-12-25 the rc4 assets were rebuilt and replaced with the L2 `guard` implementation: the original rc4 L1.5 power-contract gate that cleared `_PR0.._PR3` was proven in the field to make the GPU drop off the bus (issue #331: `Present: False`, `CM_PROB_PHANTOM`), so that route is retired. `acpi_patch_method = arm_seg+pr3` now only aliases `guard`; `_PR0.._PR3`, `_ON`, and `_STA` remain factory-intact. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. Fix and field evidence

- **rc4 field symptom (issue #331, Y9000K 2022 82TD / RTX 3080 Ti Laptop `10de:2460`)**: on the old `v2.3.0-rc4` build the loader reported 15 edits / 4 tables / `FINAL 4/4`, with both `PEG1._PR0` and `PEG1._PR3` rewritten to `Return(Package(0))`; once Windows booted the discrete GPU did not enumerate (`Present: False`, `CM_PROB_PHANTOM`, `no NVIDIA display adapter memory ranges found`), with no `nvlddmkm` error in the event log.
- **Old rc4 root cause**: `_PR0.._PR3` is not merely an "implicit trigger list"; it is the ACPI PowerResource reference protocol. Clearing both `PEG1._PR0`/`_PR3` left `PowerResource.PXP_` unreferenced by any power state, dropping its reference count to zero; OS cleanup of unused power resources or the missing `_ON` power-up path then made the GPU disappear from the bus. rc3 cleared only `_PR3` and kept the GPU present but still relocked; rc4 cleared all `_PRx` and lost the device entirely.
- **New L2 `guard` design**:
  - Every classified target's **public method body** becomes same-length `Return(0)+NoOp`: on Y9000K these are `PXP_._OFF`, `PEG1.POFF`, and `GC6I`. Ambient/implicit ACPI-core D3/`_PRx`, `_OS`/`_PS3`, and driver GC6 entries through public targets are all blocked.
  - **`_PR0.._PR3`, `_ON`, and `_STA` remain factory-intact**: the PowerResource reference protocol stays intact, so the GPU no longer falls off the bus due to a zero reference count.
  - **Explicit `_EJ*` paths keep the original implementation**: reverse reachability from GPU-anchored `_EJ*` roots collects non-root methods on paths to selected targets and copies their original bodies into same-scope private helpers (`G000`..); non-root original bodies are never mutated, only explicit-root call sites are same-length renamed to the private copies, and private copies redirect internal calls to other private copies. On Y9000K: `_EJ0 -> G000(PXP_._OFF) -> G001(POFF)/G002(GC6I)`, 4 internal redirects, 954 B helper AML.
  - **Static allowlist, no runtime token**: AML has no try/finally and an early `Return` cannot leak permission; only explicit roots can reach private copies, while ambient callers of a shared intermediate stay on the public no-op path.
  - **UEFI injection**: copy the last valid SSDT referenced by XSDT into `ACPI_RECLAIM`, apply that table's edits and append helper AML to the copy, then same-length rewrite the XSDT entry to point at the copy; the original table is never overwritten, the whole copy is read back, and failures roll back in reverse order. RSDT-only, no host SSDT, target itself an `_EJ*` root, parse/name conflicts, etc. fail closed with zero writes.

## 2. Verification and build artifacts

- **Host tests**: `cargo xt --offline` -> **547 passed / 0 failed / 1 ignored**; guard-focused tests 8/8, including the Y9000K 19-table golden `real_y9000k_guard` (4 source edits, 3 helpers/G000-G002, 4 internal redirects, `_PR0`/`_PR3` untouched, 954 B helper AML).
- **EFI gates**: `cargo efi --locked` (read-only, one pre-existing `marker_bytes` dead-code warning) and `cargo efi-tx --locked` (TX) both build; `check_efi.py` returns 2 (read-only) and 0 (TX); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **Assets (after replacement)**:

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc4` | TX gated transaction build (1,584,128 B) | `25708038dfc9acf7d6749aded1b5d83ff67f85182963934be83392a16e3571ad` |
| `BOOTX64.EFI.readonly.2.3.0-rc4` | Read-only negative-control build (637,952 B) | `90fd99b6b2e2f646b5c9ad3e922166ce00fc19f94edd46e7d3a6ab29209411a0` |
| `nv-uefi-unlocker-v2.3.0-rc4.zip` | Bundle (8 members; `EFI/BOOT/BOOTX64.EFI` is the TX build above; 1,635,613 B) | `d4730625a9b75e1208596209a32cfb8d43594e4e1eb6d13806d55249bc5430d3` |
| `ssdiag-x86_64-windows-0.8.33.exe` | In-OS diagnostic (unchanged; 654,336 B) | `12b62fb526d64ef4647ab4d5d2ed5f691a4edec81b86dd183fb05a0c0d29a087` |
| `SHA256SUMS.2.3.0-rc4` | Checksums for the four assets above (386 B) | `c4e120c7b6e1b767826f89df7d69bcb51a3169a98d2afe45dc7bb079fd1fa40e` |

The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and `sha256sum -c SHA256SUMS.txt` passes after extraction.

## 3. Usage, expected #331 effect, and boundaries

- **Upgrade / retest (#331)**: replace only the USB stick's (or internal ESP's) `EFI/BOOT/BOOTX64.EFI` with the new `BOOTX64.EFI.2.3.0-rc4`, or use the same file inside the new zip; keep `tx.ini` unchanged (`i_know_what_i_am_doing = 5`, `acpi_patch = all`, `acpi_patch_method = arm_seg+pr3`, legacy value maps to `guard` automatically). Secure Boot must re-sign the new EFI.
- **Expected log check**:
  - `tier armed (... method guard ...)`;
  - `NOTE GUARD:` summary should show **3 public targets, 3 private helpers, 1 explicit-root redirect, 954 B helper AML**, plus three `GUARD HELPER` lines for G000/G001/G002;
  - 4 source edits: the public bodies of `PXP_._OFF`, `POFF`, `GC6I` become `Return(0)+NoOp`, and the `_EJ0` call site `_OFF` -> `G000`;
  - must show `PASS ... copied to ACPI_RECLAIM`, `PASS XSDT entry[...]`, and `FINAL ... 1 host SSDT helper copy + 1 XSDT repoint`;
  - no `PR GATE` should appear, and `_PR0`/`_PR3` must not be rewritten.
- **Expected effect on the #331 machine**:
  - **The GPU should enumerate normally again** (fixing rc4's `CM_PROB_PHANTOM`): `_PR0`/`_PR3`/`_ON` are factory-intact and the `PowerResource.PXP_` reference protocol is unbroken.
  - **Ambient relock paths should be blocked**: the public bodies of `PXP_._OFF`, `POFF`, and `GC6I` are no-ops, so ACPI-core D3/implicit entries and driver/ambient calls cannot cut the rail through them; the goal is to retain the unlock in hybrid mode (`UNLOCKED` + canary intact).
  - **Explicit hot-switch remains usable**: `_EJ0` traverses the private `G000`/`G001`/`G002` stock-copy chain instead of losing hot-switch to `full_nop` (including the original `M239`/`HTPL` side effects).
  - **Boundaries**: non-standard power-cut entries outside the `_EJ*` closure (direct EC/SMI/WMI), `_DSD` `FundamentalDeviceResetTriggeredOnD3ToD0` / driver RTD3 resets, etc. are not intercepted by this build; if the GPU is back but the unlock still relocks, please supply `loader.log`, `ssdiag`, and `nvlddmkm` events so the next step can target those paths. The new ACPI_RECLAIM copy + XSDT repoint injection has not yet been verified for Windows acceptance on real hardware — it is validated only on host/simulator and the QEMU no-GPU negative control; real-hardware effect awaits the #331 retest and is not claimed in advance.
- **Rollback**: switch back to `BOOTX64.EFI.2.3.0-rc3`; the ACPI patch is volatile runtime in-memory table repair, replayed every boot, writes neither firmware nor NVRAM; write tiers keep verify-all-before-write / read-back / rollback; after a STOP or fault never retry in the same session.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
