### 工具版本 / Tool version

v2.3.0-rc7, official release binary (`BOOTX64.EFI.2.3.0-rc7`, SHA-256 `c1530ce3…f47`) with **only a `.sbat` section appended** so that shim accepts it. No code changes. `ssdiag` 0.9.14.

**Summary:** RTX 2070 SUPER, 4 `[OFF]` / 0 `[DEF]` TPCs, 40 → 48 SM (2560 → 3072 CUDA cores) with **Secure Boot ON** through shim 15.8 + MOK hash enrollment. Driver in LEGACY mode, no Code 43. Time Spy graphics score +9.6% at the stock 215 W limit (cores + ReBAR combined).

### GPU 与平台 / GPU and platform

| Item | Value |
|---|---|
| GPU | Gigabyte GeForce RTX 2070 SUPER Gaming OC 8G, TU104 `10de:1e84`, SUBSYS `3FEB1458`, `PMC_BOOT_0=0x164000a1`, Micron GDDR6 |
| VBIOS | `90.04.76.40.49` (default limit 215 W, max 240 W) |
| CPU / board | Ryzen 7 5800X3D / Gigabyte B550 AORUS ELITE V2, BIOS F20a |
| OS / driver | Windows 11 26H2 build 26300.10251 / 621.47 (`32.0.16.2147`), `EnableGpuFirmware` unset (**LEGACY mode**) |
| Displays | two monitors |
| Secure Boot / CSM | **ON** / off |
| ReBAR | provided by NvStrapsReBar (DXE module in the board BIOS), **not** by this loader. Off for the first unlock boot, 8 GiB afterwards |

### 操作过程 / Procedure

1. Layout built with `make-usbroot.ps1 -Family tu10x -AutoRun off -ChainTarget off -NoInstallPrompt` (default all-gates payload, GSP firmware taken from the local driver store).
2. `tx.ini`:
   ```ini
   tpc_unlock = all-off
   quadro = false
   ```
   No `gpc_unlock`, no loader `rebar` arm.
3. Secure Boot, route B, hash-enrollment variant:
   - `.sbat` appended following the `tools/pe-sbat` algorithm (reimplemented in a small script, because no prebuilt `pe-sbat` was at hand): sections 5 → 6, `SizeOfImage` `0x1bf000` → `0x1c0000`, section RVA `0x1bf000`. PE image hash `1f76a197cfe2732bc9386fa78999ceba2eddd71cf7da072c5a49ad96165d4c01`.
   - Debian `shim-signed 1.44~1+deb11u1+15.8-1~deb11u1` as `BOOTX64.EFI`, `mmx64.efi` from `shim-helpers-amd64-signed 1+15.8+1~deb11u1`, patched loader as `grubx64.efi`.
   - shim 15.8 was chosen on purpose: rc7 does not contain the shim ≥ 16 GOP fix from #408.
   - First boot: MokManager → `Enroll hash from disk` → `grubx64.efi`. PK/KEK/db were not touched.
4. **Boot A:** unlock with ReBAR off, then `ssdiag`.
5. **Boot B:** NvStrapsReBar re-enabled, restart, unlock again, benchmarks.

### EFI 执行结果 / EFI execution result

Both boots finished with the same result:

```text
TPC-EDIT: PLAN auto=all-off resolved_unlock=[0x1,0x1,0x1,0x1,0x0,0x0,0x0]
TPC-EDIT: STATUS before=[0x31,0x31,0x31,0x31,0x30,0x30,0x0] after=[0x30,0x30,0x30,0x30,0x30,0x30,0x0]
TPC-EDIT: RESULT OK - active TPC 20 -> 24, SM 40 -> 48
```

- The harvested cuts are one TPC each in GPC0–GPC3; `DEFECTIVE` and `DISABLE_CP` are all zero.
- Chainload into Windows worked both times. `CHAIN-MEMMAP` descriptors: 925 in boot A, 409 in boot B.

### 系统内验证 / In-OS verification

**Boot A (ReBAR off), `ssdiag` 0.9.14, loaded with Secure Boot ON:**

```text
PLATFORM: Secure Boot = ON
total: 24/24 TPC active = 48/48 SM
GR_UNIT_TPC sum=24 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=24/24 (MATCH)
SS0=0x88888888  SS1=0x00000008  READOUT=0x00000000 [full speed]  PLM=0xffffffff (OPEN)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

PCIe link Gen3 x16. The `[FAIL] ReBAR` line in that output is expected, as ReBAR was off.

**Boot B (ReBAR on):** `nvidia-smi` reports BAR1 8192 MiB. `ssdiag` was **not** captured on this boot; the evidence is `loader.log` and the benchmark results.

Device status OK, and no nvlddmkm, WHEA or Display warnings/errors in the System log in about 40 minutes after boot B, including the benchmark runs.

### 原始证据 / Raw evidence

Full logs: https://gist.github.com/Retried/1c53dca66e9c6e66c9a954f42403e894

- `loader-rebar-boot.log`: complete `loader.log` from boot B
- `ssdiag-first-unlock-boot.txt`: complete `ssdiag` output from boot A

The boot A `loader.log` was overwritten by boot B, so only the boot B log is complete. Disk and partition identifiers are redacted.

### 性能对比 / Performance comparison

3DMark Time Spy v1.2, one run per configuration, same driver, no core or memory overclock reported:

| | Stock, 100% PL | Unlocked, 100% PL | Unlocked, 111% PL |
|---|---:|---:|---:|
| SM / ReBAR | 40 / off | 48 / 8 GiB | 48 / 8 GiB |
| **Graphics score** | 10,309 | **11,294 (+9.6%)** | 11,542 (+12.0%) |
| Graphics test 1 | 66.19 fps | 72.14 fps (+9.0%) | 73.63 fps (+11.2%) |
| Graphics test 2 | 59.91 fps | 65.93 fps (+10.0%) | 67.46 fps (+12.6%) |
| CPU score | 8,223 | 8,585 | 8,229 |
| GPU clock (read from graph) | ~1900 MHz | ~1850 MHz | ~1900 MHz |
| Peak GPU temperature (read from graph) | ~64 °C | ~67 °C | ~67 °C |

The two unlocked runs belong to boot B.

### 限制条件与相关记录 / Limitations and related reports

- ReBAR changed together with the core count, so the gain from the cores alone was **not** isolated.
- Single runs, no repeat statistics.
- A longer stability run at 100% PL is still in progress; I may add the result in a comment.
- **Not verified:** long-term stability, hotspot and VRM temperatures, tensor throughput, S3/S4, anti-cheat software.

What this adds:
- A full 48 SM result on `1e84` with Secure Boot ON via shim + MOK hash. The FAQ's route B cases that I found are 30-series cards.
- `tpc_unlock` together with NvStrapsReBar at 8 GiB on B550, without the loader's own `rebar` arm. The black-screen reports #495, #508 and #550 involve that arm.
- Another LEGACY-mode data point for Turing.

Related: #495, #508, #550 (same GPU), #524 (TU104 with Secure Boot via `db`), #474 (Turing + NvStrapsReBar).

*The stick, log analysis and this text were prepared with the help of Claude Code; the hardware runs were done by me.*

