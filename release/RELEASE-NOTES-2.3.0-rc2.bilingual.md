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

## 四、MMIO 机制对比：B550I 与 Z170-A 是否构成代际区别

先给结论：**从 ACPI/PCIe 资源契约看，两者不是两种 MMIO 机制；从固件实现代际看，确实有代际/厂商风格差异。** 两者都是“EFI 当前已分配窗口很小，而固件通过 ACPI `_CRS` 的 QWordMemory 报告更大的 host bridge 可编程高窗”，Stage B 都必须求值 `_CRS` 才能拿到真正的 ceiling；差别主要在于 `_CRS` 的动态值从哪里来、AML 方言复杂度、窗口大小和平台原生 ReBAR 支持。

| 维度 | Z170-A（Skylake / ASUS，BIOS 3802） | B550I AORUS PRO AX（B550 / Gigabyte，FHd/FHa） | 是否构成代际差异 |
|---|---|---|---|
| `_CRS` 基本形态 | `PCI0._CRS` 是 Method，按 `OSYS` 选 `BUF0`/`XBUF`，在 `BUF0` 内填 QWordMemory 高窗 | `PCI0._CRS` 是 Method，按 `CPRB` 选 `CRS1`/`CRS2`，`If (MAL)` 填 QWordMemory 高窗 | **同一种 ACPI 契约**：Method + 模板 + QWordMemory；只是分支结构不同 |
| 运行时窗口值来源 | 来自 SSDT-01 的 `SANV` OperationRegion（SystemMemory `0x3E43C358`）字段 `M64B/M64L`；固件写 NVS 内存 | 来自 DSDT 内 `PCI0` 下的 `MBB/MBL/MAB/MAL/MAM/BRB/BRL/CPRB` 等 Name；flash 里是 `0x0001000000000000`/`0x00010000` 占位值，由 `PciRootBridge` DXE 在运行时回写 DSDT Name 并修校验和 | **是，明显的固件代际/厂商差异**：老 ASUS/AMI 用 NVS 字段；新 Gigabyte/AMI Aptio 用 DSDT 动态 patch |
| EFI 阶段求值前提 | 需要 `OSYS >= 0x07D9` 选择 `BUF0`；EFI 阶段 OSYS 还是旧值，所以 loader 必须做只读的 `OSYS=0x07DF` 覆盖（不写 NVS），并读取 SANV SystemMemory 字段 | 无 OSYS 分支；DSDT 中 Name 已被固件 patch 为运行时值，直接用 `CPRB/MAL` 等即可；但 `_CRS` 使用 `CreateWordField`/`CreateDWordField`/`CreateQWordField` 和 `Local0--` | **是**：loader 求值器必须同时兼容两代固件方言；这次 B550I 就是被 `Decrement` opcode `0x76` 挡住 |
| AML 复杂度 / 失败模式 | 需要 SystemMemory OperationRegion 读取、Create*Field、OSYS 分支、Method 调用（如 `GPCL`）、NVS 地址可读性/memmap 校验；任一不满足回退静态模板 | 需要 Create*Field、If/Else、算术/位操作、`Decrement(0x76)`；无 NVS 读取和 OSYS 覆盖 | **实现复杂度有代际差异**；但失败后的 loader 路径相同：evaluated 失败 → static fallback `pool=None` → 只剩 EFI 288 MiB → Stage B 拒绝 |
| `_CRS` 宣称的高窗形状 | 本机实测 `M64B=128 GiB`、`M64L=64 GiB`：`[0x2000000000, 0x2fffffffff]`（64 GiB @ 128 GiB） | 实机 Linux dmesg（32 GB RAM + Above 4G）：`[0x840000000, 0xffffffffff]`（33 GiB 到 1 TiB-1，约 991 GiB）；窗口起点随物理内存顶端变化，顶端到 40-bit 物理地址上限 1 TiB-1 | **是，窗口规模和拓扑代际差异明显**：B550I 的 host bridge 高窗远比 Z170-A 大 |
| 描述符类型 / 置信度 | QWordMemory 为非 prefetchable（`reswin` 解析为 `NonPrefetch`）→ Medium 自动 ceiling 候选 | 同样是 `AddressRangeMemory` / `TypeStatic`，非 prefetchable → Medium 自动 ceiling 候选 | **不是本质差异**：两者同属 Medium 置信度候选；都需要 shape/RAM/OSYS 信任校验 |
| EFI root bridge 描述符 | 只有当前 firmware 分配的窄窗口（实机约 288 MiB） | 同样只有当前分配态 288 MiB（`0x7fe0000000-0x7ff1ffffff`） | **相同机制**：EFI descriptors 是 allocations，不是 capacity；不能只靠它做 Stage B ceiling |
| 平台原生 ReBAR/Above4G 支持 | 老 Skylake 固件无原生 ReBAR 选项/PciBus 0x15 cap 生成；需要 loader 的 XVE override 与 Stage B 扩展父桥窗口补足 | B550/2026 固件原生 Above4G/ReBAR 支持；GPU cap 经 `0x610` 覆盖后 advertise 10 档；但 EFI 初始父口窗口仍只有 288 MiB，Stage B 仍负责 relocate/expand | **是平台能力代际差异**；但 loader Stage B 的操作模型相同 |
| 对 Stage B 的依赖 | 必须拿到可信 `_CRS` ceiling 或手工 `rebar_place_at` pin，才能把 BAR1/父桥窗口搬到高区 | 修复后同样从 `_CRS` 高窗取 ceiling；rc1 因为 `_CRS` 求值失败，只剩 288 MiB ceiling 而拒绝 32 GiB | **同一 Stage B 逻辑**；差异只在 ACPI 求值器能否读懂该代 `_CRS` |

**一句话概括**：两家在“host bridge 通过 ACPI `_CRS` 声明高 MMIO 窗、loader 求值后作为 Stage B ceiling”这件事上是同一代机制；在“固件如何生成/回填 `_CRS` 的值、AML 方言、窗口规模以及原生 ReBAR 支持”上，B550I 相对 Z170-A 确实体现了一个固件代际差。rc2 修的是 loader 对这种新一代 AML 方言的兼容性；它能否在 B550I 真机上把 32 GiB BAR1 实际放下，还需要 reporter 用新二进制回传日志确认。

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

## 4. MMIO mechanism comparison: is B550I a generational difference from Z170-A?

Short answer: **from the ACPI/PCIe resource-contract point of view they are the same MMIO mechanism; from the firmware-implementation point of view there is a real generational/vendor difference.** In both systems the EFI-assigned window is small while the firmware reports a larger programmable host-bridge high window through the ACPI `_CRS` QWordMemory descriptor; Stage B must evaluate `_CRS` to obtain the real ceiling. The differences are where `_CRS` gets its runtime values, how complex the AML dialect is, the size of the window, and native ReBAR support.

| Aspect | Z170-A (Skylake / ASUS, BIOS 3802) | B550I AORUS PRO AX (B550 / Gigabyte, FHd/FHa) | Generational difference? |
|---|---|---|---|
| `_CRS` shape | `PCI0._CRS` is a Method; selects `BUF0`/`XBUF` by `OSYS`, fills the QWordMemory high window in `BUF0` | `PCI0._CRS` is a Method; selects `CRS1`/`CRS2` by `CPRB`, fills the QWordMemory high window under `If (MAL)` | **Same ACPI contract** (Method + template + QWordMemory); only the branches differ |
| Runtime window-value source | SSDT-01 `SANV` OperationRegion (SystemMemory `0x3E43C358`) fields `M64B/M64L`; firmware populates NVS memory | DSDT `PCI0` Name objects `MBB/MBL/MAB/MAL/MAM/BRB/BRL/CPRB`; flash contains placeholders (`0x0001000000000000`/`0x00010000`) and the `PciRootBridge` DXE driver writes the runtime values into the DSDT names and fixes the checksum | **Yes, clear firmware-generation/vendor difference**: older ASUS/AMI uses NVS fields; newer Gigabyte/AMI Aptio uses runtime DSDT patching |
| EFI-stage evaluation prerequisites | Needs `OSYS >= 0x07D9` to pick `BUF0`; EFI still has an old OSYS, so the loader must apply a read-only `OSYS=0x07DF` overlay (without writing NVS) and read the SANV SystemMemory fields | No OSYS branch; DSDT names are already patched to runtime values, so `CPRB/MAL` etc. suffice; however `_CRS` uses `CreateWordField`/`CreateDWordField`/`CreateQWordField` and `Local0--` | **Yes**: the loader evaluator must support both firmware dialects; B550I rc1 tripped on the `Decrement` opcode `0x76` |
| AML complexity / failure mode | Needs SystemMemory OperationRegion reads, Create*Field, OSYS branch, Method calls (e.g. `GPCL`), NVS address readability/memmap validation; any failure falls back to the static template | Needs Create*Field, If/Else, arithmetic/bit ops, `Decrement(0x76)`; no NVS reads or OSYS overlay | **Implementation complexity differs by generation**; but the loader path after failure is identical: evaluated fails -> static fallback `pool=None` -> only 288 MiB EFI window -> Stage B refuses |
| Declared high-window shape | Bench measurement: `M64B=128 GiB`, `M64L=64 GiB` -> `[0x2000000000, 0x2fffffffff]` (64 GiB @ 128 GiB) | Linux dmesg on the same board (32 GB RAM + Above 4G): `[0x840000000, 0xffffffffff]` (33 GiB through 1 TiB-1, ~991 GiB); the base moves with the top of RAM and the max is the 40-bit physical limit 1 TiB-1 | **Yes, large window-size/topology difference**: B550I's host-bridge high window is much larger than Z170-A's |
| Descriptor type / confidence | QWordMemory is non-prefetchable (`reswin` reports `NonPrefetch`) -> Medium automatic ceiling candidate | Also `AddressRangeMemory` / `TypeStatic`, non-prefetchable -> Medium automatic ceiling candidate | **Not an essential difference**: both are Medium-confidence candidates and require shape/RAM/OSYS trust checks |
| EFI root-bridge descriptors | Only the narrow currently firmware-assigned window (~288 MiB on the bench) | Also only the current 288 MiB allocation (`0x7fe0000000-0x7ff1ffffff`) | **Same mechanism**: EFI descriptors are allocations, not capacity; they cannot be the Stage B ceiling by themselves |
| Native ReBAR/Above4G support | Old Skylake firmware has no native ReBAR option/PciBus 0x15 cap generation; relies on the loader's XVE override plus Stage B parent-window expansion | B550/2026 firmware natively supports Above4G/ReBAR; after the `0x610` override the GPU cap advertises 10 sizes; the initial EFI root-port window is still only 288 MiB, so Stage B still relocates/expands it | **Platform-capability generational difference**, but the loader's Stage B operation model is the same |
| Dependence on Stage B | Needs a trusted `_CRS` ceiling or a manual `rebar_place_at` pin before BAR1/parent windows can move high | After the fix it likewise takes the ceiling from the `_CRS` high window; rc1 failed `_CRS` evaluation and had only the 288 MiB ceiling, so it refused 32 GiB | **Same Stage B logic**; the difference is only whether the ACPI evaluator can parse that generation's `_CRS` |

**In one sentence**: both boards are the same mechanism for "the host bridge declares a high-MMIO window through ACPI `_CRS`, and the loader evaluates it as the Stage B ceiling"; they differ by firmware generation in how `_CRS` values are generated/patched, the AML dialect, the window size, and native ReBAR support. rc2 fixes the loader's compatibility with that newer AML dialect; whether it can actually place a 32 GiB BAR1 on B550I still needs the reporter's hardware log.
