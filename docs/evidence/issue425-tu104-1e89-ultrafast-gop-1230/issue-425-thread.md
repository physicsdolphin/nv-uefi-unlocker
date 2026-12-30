# Issue #425 公开正文与评论快照

来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/425  
作者：@z9nnne  
创建时间：2026-12-30T00:55:56Z

## 正文

### 工具版本 / Tool version

`v2.3.0-rc5` (commit `e61374b539697a1318bcec2dc5966ce155b5388e`; confirmed identical in `main` / `v2.3.0-rc6` at `loader/src/gop_native.rs:453-460`) + `ssdiag v0.9.12`

### 问题组件 / Affected component

GOP 重连或系统交接 / GOP reconnect or OS handoff

### 实际与预期行为 / Actual and expected behavior

**简述 / Summary**:
On a single-GPU desktop with **no iGPU** (`Intel Core i5-9600KF` + `RTX 2060` TU104 `10de:1e89`), enabling `output = ultrafast` in `\tx.ini` causes `NATIVE-GOP` recovery to fail 4/4 times with `TX: native-GOP recovery failed: no gop handles after start`, handing off to `bootmgfw.efi` with zero `GraphicsOutput` handles and resulting in a black screen (no monitor signal while Windows boots headless in the background). Disabling `output = ultrafast` (default `normal` output) on the exact same machine and firmware config succeeds (`NATIVE-GOP: verified GOP child ... (2560x1440) after 0 probe(s)`).

- **实际观察 / Observed**:
  - Under `output = ultrafast`, `NATIVE-GOP` logs `PciIo RomImage slots raw` and fails 41 ms later (pure UEFI cold boot) or ~2037 ms later (CSM warm boot) with `TX: native-GOP recovery failed: no gop handles after start - console left to bootmgfw`.
  - Windows (`bootmgfw.efi` -> Win11 26H2 `610.88` GSP mode) boots in the background (System Event 6013 boot time increases from 14 s to 42–55 s), with no signal on the physical DisplayPort monitor.
- **预期行为 / Expected**:
  - `verify_gop_child` in `loader/src/gop_native.rs` should execute its intended `250 ms` settle retry loop even when total `GraphicsOutput` handles in the system is temporarily `0` (`EFI_NOT_FOUND` on single-GPU no-iGPU hosts) right after `DriverBinding.Start()` returns `EFI_SUCCESS`.

**代码定位与机制分析 / Code root-cause analysis** (`loader/src/gop_native.rs:413-460`):
1. In `bind_explicitly` (`gop_native.rs:413-414`), `((*binding).start)(binding, pci_handle, null_mut())` returns `Status::SUCCESS`, followed by `detail_log!("NATIVE-GOP: binding Start={start:?}");`.
   - In `normal` mode, `"NATIVE-GOP"` is in `FLUSH_MARKERS` (`loader/src/logging.rs:126`), so `detail_log!` performs synchronous FAT32 writes/flushes to the USB 2.0 stick before `verify_gop_child` runs `attempt = 0`, giving NVIDIA's GOP driver (`version=0x5000d`) time to finish installing its `GraphicsOutput` child handle via UEFI timer/notification callbacks.
   - In `output = ultrafast`, `detail_log!` is skipped (`0 ms` delay between `Start()` return and `verify_gop_child` `attempt = 0`).
2. In `verify_gop_child` (`gop_native.rs:455-460`):
   ```rust
   for attempt in 0..3u32 {
       if attempt > 0 {
           boot::stall(core::time::Duration::from_millis(250));
       }
       let handles = boot::locate_handle_buffer(SearchType::ByProtocol(&GraphicsOutput::GUID))
           .map_err(|_| "no gop handles after start")?;
   ```
   - On hybrid / iGPU machines, at least 1 `GraphicsOutput` handle (the iGPU's) always exists, so `locate_handle_buffer` returns `Ok(...)` and reaches `attempt = 1..2` (`boot::stall(250ms)`).
   - On **no-iGPU single-GPU hosts**, after `tx_detach` disconnects the target GPU's original GOP, there are **`0` `GraphicsOutput` handles** on the entire system until the new child handle is installed. Per UEFI spec, `LocateHandleBuffer` returns `EFI_NOT_FOUND` when 0 handles match, so `.map_err(|_| "no gop handles after start")?` **immediately aborts on `attempt = 0` (`0 ms` settle)** without ever reaching `attempt = 1` (`boot::stall(250ms)`).

### 运行环境 / Environment

- **GPU 型号、PCI ID、显存、改卡情况 / GPU model, PCI ID, VRAM, modifications**: NVIDIA GeForce RTX 2060 6GB (`10de:1e89`, SUBSYS `87451043`, BDF `01:00.0`, TU104 die `PMC_BOOT_0 = 0x164000a1`, retail unmodified)
- **VBIOS**: `90.04.63.00.e7` (UEFI GOP driver `version=0x5000d`)
- **CPU、主板或整机型号、BIOS / CPU, board or system model, BIOS**: Intel Core i5-9600KF (**no iGPU**), ASUS PRIME Z390-P, BIOS `2606 (10/24/2019)` (AMI Aptio V)
- **OS、驱动版本 / OS, driver version**: Windows 11 26H2 build `26300.9818`; reproduced on both `616.56` (`EnableGpuFirmware` unset / LEGACY) and `610.88` (`EnableGpuFirmware = 1` / GSP `610.57.01`)
- **显示连接、混合输出、多卡或 eGPU / Display connections, hybrid graphics, multiple GPUs or eGPU**: Single dGPU, no iGPU, single 2560x1440 monitor via DisplayPort
- **启动方式、Secure Boot、CSM、ReBAR / Boot entry method, Secure Boot, CSM, ReBAR**: USB 2.0 FAT32 boot stick (`Route B` Ubuntu single-signed shim 15.8 + MOK-signed `grubx64.efi`), `Secure Boot = ON`, reproduced with both `CSM = ON` and `CSM = OFF` (pure UEFI), `ReBAR` unsupported (`BAR1 256 MiB`)

### 复现步骤 / Reproduction steps

1. Stage `v2.3.0-rc5` TX USB stick (Route B MOK-signed `grubx64.efi` under `Secure Boot = ON`, pure UEFI `CSM = OFF`).
2. Set `\tx.ini` to:
   ```ini
   i_know_what_i_am_doing = 2
   output = ultrafast
   tpc_unlock = all-off
   ```
3. Boot from the USB stick (`Boot0006` -> chains `Boot0000` `\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI`).
4. **最后完成的阶段 / Last completed phase**: `CHAIN-BOUNDARY: StartImage enter` (`tu10x:unlock=true`, `TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40`, but `TX: native-GOP recovery failed: no gop handles after start`).
5. **恢复后状态 / State after recovery**: Removing `output = ultrafast` from `\tx.ini` (or booting without the USB stick) immediately restores normal `2560x1440` display output.

### 原始日志与证据 / Raw logs and evidence

<details>
<summary>Run 4 (FAIL — pure UEFI, Secure Boot ON, <code>output = ultrafast</code>, <code>2s</code> auto-run): <code>loader.log</code> (redacted partition GUID)</summary>

```text
[   2168ms] INFO : loader::logging: log file \loader.log opened on boot volume
[   2703ms] INFO : loader::logging: nv-uefi-unlocker v2.3.0-rc5 (tx builds carry the gated transaction; readonly = console output only)
[   2706ms] INFO : loader: ULTRAFAST: \tx-ultrafast.txt present - diagnostic probes skipped; quiet + no-canary + marker-only flush folded in; verdict readbacks unchanged
[   2708ms] INFO : loader::config: INI: \tx.ini present and honored; marker files remain valid for every arm not set here (docs/tx-ini.md)
[   3232ms] INFO : loader::preflight: PREFLIGHT: CSM not detected (pure UEFI boot)
[   3232ms] INFO : loader: CONFIRM: armed mode (i_know_what_i_am_doing, marker or tx.ini) - 2s countdown auto-runs, ANY key aborts
[   5889ms] INFO : loader::tx_prep: CONFIRM: 2s armed countdown elapsed - PROCEED (marker file opted in)
[   5979ms] INFO : loader::tx_detach: PM: entry PMCSR=0x0008 state=D0 (cap@0x60)
[   5985ms] INFO : loader::tx_detach: DETACH: console mirror MUTED until reconnect
[   5988ms] INFO : loader::tx_detach: DETACH: PciIo EXCLUSIVE claimed
[   7465ms] INFO : loader::tx: TX: fwsec ok (WPR2 verified)
[   7552ms] INFO : loader::tx_booter: BOOTER: mailbox0 verdict: 0x0 - secure-stage success status (replay chains also end here)
[   7621ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[   7649ms] INFO : loader::gop_native: NATIVE-GOP: recovery begin (default console rebuild)
[   7655ms] INFO : loader::tx: TX-ASSET-DIAG: \tx-native-gop.txt absent
[   8421ms] INFO : loader::pci: NATIVE-GOP: PciIo RomImage slots raw: ptr=0x89690018 RomSize=130048 (0x1fc00)
[   8462ms] INFO : loader::tx: TX: native-GOP recovery failed: no gop handles after start - console left to bootmgfw (a wrong reconnect is worse than none)
[   8462ms] INFO : loader::tx: TX: BME cleared for handoff (0x0007 -> 0x0003)
[   8493ms] INFO : loader::tx: HANDOFF-OUT: ss0=0xbadf5040 ss1=0xbadf5040 readout1=0xbadf5040 feat_plm=0xbadf5040 wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true ga/ada:ss0_unlock=false ss1_unlock=false plm_open=false
[   8677ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```
</details>

<details>
<summary>Run 3 (PASS — pure UEFI, Secure Boot ON, default <code>normal</code> output, manual Enter): <code>NATIVE-GOP</code> excerpt from <code>loader.log</code></summary>

```text
[   2363ms] INFO : loader::preflight: PREFLIGHT: CSM not detected (pure UEFI boot)
[   9616ms] INFO : loader::gop: GOP-PROBE: 1 GOP handles
[   9619ms] INFO : loader::gop: GOP handle Handle(0x87c8cf18): 2560x1440 Bgr
[  16692ms] INFO : loader::gop_native: NATIVE-GOP: recovery begin (default console rebuild)
[  16755ms] INFO : loader::pci: NATIVE-GOP: PciIo RomImage slots raw: ptr=0x89690018 RomSize=130048 (0x1fc00)
[  16914ms] INFO : loader::gop_native: NATIVE-GOP: LoadImage (132752 bytes PE32+)
[  16929ms] INFO : loader::gop_native: NATIVE-GOP: LoadImage ok (Handle(0x877c7498)) - StartImage next
[  16946ms] INFO : loader::gop_native: NATIVE-GOP: GOP driver started
[  16961ms] INFO : loader::gop_native: NATIVE-GOP: unique binding Handle(0x877c7498) version=0x5000d - Supported next
[  16977ms] INFO : loader::gop_native: NATIVE-GOP: binding Supported=SUCCESS
[  17243ms] INFO : loader::gop_native: NATIVE-GOP: binding Start=SUCCESS
[  17964ms] INFO : loader::gop_native: NATIVE-GOP: probe 0: GOP handle Handle(0x87981018) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  17979ms] INFO : loader::gop_native: NATIVE-GOP: verified GOP child Handle(0x87981018) (2560x1440) after 0 probe(s)
[  18291ms] INFO : loader::gop_native: NATIVE-GOP: console rebound to the native GOP child
[  19010ms] INFO : loader::gop_native: NATIVE-GOP: complete (display path verified)
```
</details>

### 系统侧诊断 / In-OS diagnostics

In-OS `ssdiag v0.9.12` after normal-mode boot confirms clean 40 SM unlock on this TU104 RTX 2060 (`VERDICT [turing]: UNLOCKED (override values live)`, `total: 20/24 TPC active = 40/48 SM`, `CANARY: intact + SS live`). Under the failed `output = ultrafast` runs, Windows System Event Log records no bugcheck under pure UEFI + GSP (`610.88`), but `Event 6013` boot uptime at logon jumps from `14 s` (normal GOP handoff) to `42–43 s` (headless handoff with 0 GOP handles).

### 已尝试措施与相关记录 / Attempts and related reports

**4-run matrix on this machine (`v2.3.0-rc5`)**:
1. **Run 1 (`Secure Boot = OFF`, `CSM = ON`, `output = normal`, manual Enter)**: `NATIVE-GOP` succeeded (`Start` `32417 -> 34681 ms`, `probe 0` at `35376 ms` verified `2560x1440`, `edid=yes(384B)`) -> Windows lit + 40 SM.
2. **Run 2 (`Secure Boot = ON` Route B, `CSM = ON`, `output = ultrafast`, `i_know_what_i_am_doing = 2`)**: `NATIVE-GOP` failed (`RomImage` at `4946 ms` -> `no gop handles after start` at `6983 ms`) -> black screen.
3. **Run 3 (`Secure Boot = ON` Route B, `CSM = OFF` pure UEFI, `output = normal`, manual Enter, `610.88` GSP)**: `NATIVE-GOP` succeeded (`Start` `16977 -> 17243 ms`, `probe 0` at `17964 ms` verified `2560x1440`, `edid=yes(384B)`) -> Windows lit + 40 SM stable for 4.5 hours.
4. **Run 4 (`Secure Boot = ON` Route B, `CSM = OFF` pure UEFI, `output = ultrafast`, `i_know_what_i_am_doing = 2`, `610.88` GSP)**: `NATIVE-GOP` failed (`RomImage` at `8421 ms` -> `no gop handles after start` at `8462 ms`, 41 ms total) -> black screen (reproduced twice consecutively).

**Related issues**: `#107` (native GOP rebuild), `#228` / `#239` (GOP handle enumeration & order after rebuild), `#290` (`\tx.ini` `output = ultrafast`).

**Suggested minimal fix**:
In `loader/src/gop_native.rs` (`verify_gop_child`), catch `Err(_)` (`Status::NOT_FOUND` when 0 `GraphicsOutput` handles exist on the system) and `continue` into the `250 ms` `boot::stall` retry loop instead of early-returning via `?` on `attempt = 0`, only returning `Err("no gop handles after start")` if all probes see 0 handles (we have built a local test binary with this patch + 8-probe ceiling and will follow up with hardware verification results once reboot-tested).


## 评论

### @z9nnne — 2026-12-30T01:13:24Z

### Hardware follow-up: 8-probe (`~1750 ms`) `NOT_FOUND` retry test under `output = ultrafast`

We tested a patched `v2.3.0-rc5` TX build on the same host (`i5-9600KF` + `RTX 2060` TU104 `10de:1e89`, `Secure Boot = ON` Route B, pure UEFI `CSM = OFF`, `i_know_what_i_am_doing = 3`, `output = ultrafast`, `tpc_unlock = all-off`) where `verify_gop_child` catches `Status::NOT_FOUND` and continues across 8 probes (`7 × 250 ms = 1750 ms` total settle).

**Result**: All 8 probes still saw **0 `GraphicsOutput` handles on the system** across the entire `1750 ms` window:

```text
[   7181ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[   7209ms] INFO : loader::gop_native: NATIVE-GOP: recovery begin (default console rebuild)
[   7215ms] INFO : loader::tx: TX-ASSET-DIAG: \tx-native-gop.txt absent
[   7976ms] INFO : loader::pci: NATIVE-GOP: PciIo RomImage slots raw: ptr=0x89690018 RomSize=130048 (0x1fc00)
[   8272ms] INFO : loader::gop_native: NATIVE-GOP: probe 1: 0 GOP handles on the system (NOT_FOUND)
[   8522ms] INFO : loader::gop_native: NATIVE-GOP: probe 2: 0 GOP handles on the system (NOT_FOUND)
[   8772ms] INFO : loader::gop_native: NATIVE-GOP: probe 3: 0 GOP handles on the system (NOT_FOUND)
[   9022ms] INFO : loader::gop_native: NATIVE-GOP: probe 4: 0 GOP handles on the system (NOT_FOUND)
[   9272ms] INFO : loader::gop_native: NATIVE-GOP: probe 5: 0 GOP handles on the system (NOT_FOUND)
[   9522ms] INFO : loader::gop_native: NATIVE-GOP: probe 6: 0 GOP handles on the system (NOT_FOUND)
[   9772ms] INFO : loader::gop_native: NATIVE-GOP: probe 7: 0 GOP handles on the system (NOT_FOUND)
[   9772ms] INFO : loader::gop_native: NATIVE-GOP: no GOP handles on the system after Start (8 probes, ~1750 ms settle)
[   9772ms] INFO : loader::tx: TX: native-GOP recovery failed: no gop handles after start - console left to bootmgfw (a wrong reconnect is worse than none)
```

**Takeaway**:
1. `verify_gop_child` early-returning on `attempt = 0` when `LocateHandleBuffer` returns `EFI_NOT_FOUND` on no-iGPU hosts is still a real logic defect (it bypasses the retry loop completely on single-GPU machines), **but** extending the post-`Start()` settle delay to `1.75 s` alone is **not sufficient** when `output = ultrafast` (+ armed countdown) is active on this board/card.
2. Notice the timing: `RomImage` (`7976 ms`) through `LoadImage` + `StartImage` + `Supported` + `Start` + `probe 0` + `250 ms` stall -> `probe 1` (`8272 ms`) means `LoadImage..Start` altogether took only `~46 ms` (vs `Start` taking `266 ms` in Run 3 `normal` mode on the exact same `Boot0006` pure-UEFI path). Under `output = ultrafast` (+ armed `tx_prep`), NVIDIA's ROM GOP `DriverBinding.Start()` appears to return `EFI_SUCCESS` as a fast no-op without ever creating a child handle. We will run a normal-output armed A/B next to isolate `output = ultrafast` (skipped `GOP-PROBE` / `SAMPLE` / console output) vs `armed` (`tx_prep` / early DP sink wake timing).

### @z9nnne — 2026-12-30T01:20:19Z

### Clean 1-bit A/B confirmation: removing `output = ultrafast` fixes hands-free armed boot (`2560x1440` + 40 SM)

Restoring the unmodified `v2.3.0-rc5` TX binary and keeping armed hands-free mode while removing **only** `output = ultrafast` from `\tx.ini`:

```ini
i_know_what_i_am_doing = 5
tpc_unlock = all-off
```

On the exact same `Boot0006` direct auto-boot path (`Secure Boot = ON` Route B, `CSM = OFF` pure UEFI, armed `tx_prep`), **hands-free boot immediately succeeded (`2560x1440`, `edid=yes(384B)`, Windows `Event 6013 = 14 s`, `40 SM` live)**:

```text
[   1531ms] INFO : loader: CONFIRM: armed mode (i_know_what_i_am_doing, marker or tx.ini) - 5s countdown auto-runs, ANY key aborts
[   3880ms] INFO : loader::tx_prep: PREP: gop-probe begin
[   3898ms] INFO : loader::gop: PHASE: GOP-PROBE (read-only)
[   3917ms] INFO : loader::gop: GOP-PROBE: 1 GOP handles
[   7706ms] INFO : loader::tx_prep: CONFIRM: 5s armed countdown elapsed - PROCEED (marker file opted in)
[  12542ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[  12797ms] INFO : loader::gop_native: NATIVE-GOP: recovery begin (default console rebuild)
[  13083ms] INFO : loader::gop_native: NATIVE-GOP: binding Supported=SUCCESS
[  13351ms] INFO : loader::gop_native: NATIVE-GOP: binding Start=SUCCESS
[  14065ms] INFO : loader::gop_native: NATIVE-GOP: probe 0: GOP handle Handle(0x859aa818) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  14080ms] INFO : loader::gop_native: NATIVE-GOP: verified GOP child Handle(0x859aa818) (2560x1440) after 0 probe(s)
[  15112ms] INFO : loader::gop_native: NATIVE-GOP: complete (display path verified)
[  17609ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```

Summary across all 6 runs on this `i5-9600KF` (no-iGPU) + `ASUS PRIME Z390-P` + `RTX 2060` (TU104 `10de:1e89`, GOP `0x5000d`):
- `output = normal` (default): **3/3 PASS** (2 manual Enter + 1 armed `i_know_what_i_am_doing = 5`; `Start()` takes ~266–268 ms under pure UEFI and creates the `2560x1440` GOP child on `probe 0`).
- `output = ultrafast`: **3/3 FAIL** (including with an 8-probe `1750 ms` `NOT_FOUND` settle loop; `Start()` returns `SUCCESS` in <46 ms with 0 GOP handles created).
