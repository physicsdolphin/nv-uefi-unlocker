# [Report] GTX 1650 TU106 build (10de:1f0a) / Gigabyte H310M S2H 2.0 + i5-9400F / Gentoo Linux — v2.3.0-rc7 gpc_unlock+tpc_unlock: 14→36 SM, Tensor Core path live, in-OS UNLOCKED

### Tool version / 工具版本
- `v2.3.0-rc7` official release (`nv-uefi-unlocker-v2.3.0-rc7.zip`, unmodified binaries; `BOOTX64.EFI` SHA-256 `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`).
- Stick config `\tx.ini` (added manually to the maker output):
  ```ini
  gpc_unlock = all-off
  tpc_unlock = all-off
  ```
  No other arms; no ReBAR arm; default confirm gate (Space/Enter), no auto-run.

### GPU and platform / GPU 与平台
- GPU: **NVIDIA GeForce GTX 1650, TU106 build, `10de:1f0a`, subsystem `1462:8121`, 4 GB, VBIOS `90.06.6F.00.13`** (stock, unmodified card)
- Board: Gigabyte H310M S2H 2.0, BIOS F14 (11/10/2021); CPU i5-9400F (no iGPU — the 1650 is the only display adapter)
- OS: Gentoo Linux, kernel `7.4.0-gentoo-x86_64` (cmdline includes `iomem=relaxed` for the BAR0 read-back); driver `620.85.02` (GSP firmware active, `gsp_tu10x.bin`); KDE Plasma Wayland
- Boot: UEFI, Secure Boot OFF, CSM OFF; BIOS ReBAR already active (`BAR1 = 4096 MiB`), no tool-side rebar arm
- Other: `NVreg_DynamicPowerManagement=3`, but the display adapter stays `D0` / `power/control=on`
- Inventory block (disk GUID / RAM part lines redacted):
  ```text
  OS:      'Gentoo Linux' (kernel 7.4.0-gentoo-x86_64, x86_64)
  CPU:     Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz (6 cores / 6 threads)
  BOARD:   Gigabyte Technology Co., Ltd. H310M S2H 2.0
  BIOS:    F14 (11/10/2021)
  CHASSIS: desktop/tower (SMBIOS chassis type 3)
  RAM:     15938 MiB physical, 4 SMBIOS slots
  PCI DEV: 10de:1f0a class 0x030000 BDF 0000:01:00.0
  PLATFORM: GSP firmware = active (nvidia-smi)
  GPU 1: NVIDIA GeForce GTX 1650
  GPU 1 PCI: 10de:1f0a SUBSYS 81211462 BDF 01:00.0
  GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
  GPU 1 VBIOS: 90.06.6F.00.13 (nvidia-smi)
  GPU 1 driver: 620.85.02 (nvidia-smi); GSP firmware = active
  GPU 1 RTD3: Linux power/control = on (runtime PM disabled - unlock-retaining shape)
  ```

### Procedure / 操作过程
1. Built the rc7 stick on the target machine: `bash make-usbroot.sh --family tu10x --no-install-prompt --no-marker-prompt --auto-run off --chain-target off` (default `all-gates` 12-write payload, SHA-256 `91065d95…`), copied `usbroot/` contents to a FAT32 USB stick root, added the `tx.ini` above.
2. Disabled Secure Boot in BIOS (CSM already off), booted via the firmware one-time boot menu (`UEFI: USB DISK 3.2`).
3. Pressed Space at the loader confirm screen; the loader ran the transaction and chain-loaded `\EFI\GENTOO\GRUBX64.EFI` into the normal Gentoo install.
4. Same OS/driver/kernel for the locked baseline (normal boot without the stick) and the unlocked runs (stick boot). Run 1 (17:10 UTC+5) and run 2 (17:22, after adding `iomem=relaxed` to the kernel cmdline) both produced identical loader results; run 2 was used for the in-OS `diag-unlock.py` read-back below.

### EFI execution result / EFI 执行结果
Full log: gist link in Raw evidence. Key read-backs (run 2):
```text
loader::config: INI: \tx.ini present and honored
loader: TX: payload fnv1a32=0xa3e49685 matches the pinned image (tu10x all-gates 12-write)
TPC-EDIT: ARMED for 10de:1f0a: auto=Some("all-off") ...
TPC-EDIT: DIE TU106 (die_id=0x166 PMC_BOOT_0=0x166000a1) 3 GPC x 6 TPC = 18 TPC / 36 SM full-die
TPC-EDIT: PLAN auto=all-off ... resolved_unlock=[0x3f,0x15,0x5,0x0,0x0,0x0,0x0]
TPC-EDIT: GPC-UNLOCK ... all_off=true resolved=[true,false,false,false,false,false,false]
TPC-EDIT: GPC-LEVEL DISABLE before=0x1 after=0x0 CP before=0x0 after=0x0 DEF before=0x0 after=0x0 CTRL before=0x0 after=0x0 touched=true
TPC-EDIT: PES OPT before=0x7 after=0x0 ... STATUS0..6=[0x7,0,0,0,0,0,0]->[0,0,0,0,0,0,0]
TPC-EDIT: STATUS before=[0x3f,0x15,0x5,0x0,0x0,0x0,0x0] after=[0,0,0,0,0,0,0] active_tpcs=7->18 active_sms=14->36 STAT_GPC before=0x39 after=0x38
TPC-EDIT: TOPOLOGY expected_active_gpcs=3 GR_TOPO=0x4020002 RING_ENUM_GPC=0x2 ... refresh_pending=true
TPC-EDIT: RESULT OK - active TPC 7 -> 18, SM 14 -> 36; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
TX: stock signature restored
GPC-FLR: ... issuing PCIe FLR
POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=3 (GR_TOPO=0x4020003 RING_ENUM_GPC=0x3 STAT_GPC=0x38 shadows preserved across reset)
GPC-FLR: post-reset topology verified under POST-FLR-TU10X - Pass 2 FWSEC+Booter re-ignition required ...
TU10X-PASS2: POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 (Booter verified & SS0/SS1 restored; stock signature restored on the Pass 2 meta page)
SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x01100080) READOUT_0 0x409660=0x000000f3->0x000003c0
GPC-FLR: two-pass whole-GPC commit complete (active GPCs=3 verified after FLR; FEAT selectors restored by Pass 2; stock signature restored)
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ... canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
```
POST-GOP (after native-GOP rebuild): `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`.

### In-OS verification / 系统内验证
- Booted normally into Gentoo (GRUB → KDE Wayland), no black screen, no `Xid`/TDR/NVRM errors in `dmesg`; driver `620.85.02` (GSP) initialized the unlocked adapter and the unlock persisted through driver init.
- CUDA `cudaGetDeviceProperties`: **`multiProcessorCount = 36`** (was 14 on the stock boot) on the same `10de:1f0a` device.
- Full in-OS read-back: `sudo python3 diag-unlock.py` (run 2, Secure Boot OFF, kernel cmdline `iomem=relaxed`; output in the gist). Key lines:
  ```text
  turing 0x4096xx  PLM     0x00409650= 0xffffffff (OPEN)
  turing 0x4096xx  SS0     0x00409664= 0x88888888 [full* full* full* full* full* full* full* full*]
  turing 0x4096xx  READOUT 0x00409668= 0x00000000 [full speed]
  turing 0x4096xx  SS1     0x0040966c= 0x00000008 [full*]
  ...
  [PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000
  [PASS] PLM gates (8/8 OPEN, 0 UNREADABLE, 0 CLOSED):
      FEAT_PLM=0xffffffff [OPEN] DEBUGCTRL_PLM=0xffffffff [OPEN] XVE_B_PLM=0xffffffff [OPEN]
      XP3G_PLM0=0xffffffff [OPEN] FLOORSWEEP_PLM=0xffffffff [OPEN]
      PMGR_E5C8_PLM=0xffffffff [OPEN] PMGR_E2B0_PLM=0xffffffff [OPEN] PMGR_E2B4_PLM=0xffffffff [OPEN]
  --- topology ---
  GR_TOPO_409604 = 0x04020003 (gpc_count=3, rop_partitions=2)
  PTOP topology: GPC=3, TPC/GPC=6
  STATUS_OPT_GPC = 0x00000038 disabled_mask=0x0 active_mask=0x7 active_gpc=3/3
  OPT_GPC_DISABLE = 0x00000000   OPT_GPC_DEFECTIVE = 0x00000000
  RING_ENUM_GPC = 0x00000003 count=3   RING_START_RESULTS connectivity=1 (PASS)
  GR_UNIT_TPC sum=18 ... STATUS_OPT_TPC_GPC active=18/18 (MATCH)
  TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent
  TPC die: TU106 (PMC_BOOT_0=0x166000a1 die=0x166; 3 GPC x 6 TPC x 2 SM = 18 TPC / 36 SM full die)
  GPC0  [ON][ON][ON][ON][ON][ON]  6 TPC / 12 SM
  GPC1  [ON][ON][ON][ON][ON][ON]  6 TPC / 12 SM
  GPC2  [ON][ON][ON][ON][ON][ON]  6 TPC / 12 SM
  total: 18/18 TPC active = 36/36 SM; cuts: 0 fuse/OFF, 0 RECONF, 0 protected defect DEF
  ...
  VERDICT: UNLOCKED (override values live)
  CANARY: partial - narrow-domain reset, or a devinit rewrote one of the two words
  ```
- Two `[FAIL]` lines in the same output are diagnostic-threshold artifacts, not unlock failures:
  - `[FAIL] TPC reverse shadow: active_tpcs=18 active_sms=36 ...`: the check's predicate is `0 < active_sms < full_sms` for die `0x166` (it assumes any `1f0a` is factory-cut below 36 SM). This card now runs the full-die 36/36 SM, so the "reverse shadow" predicate is false, while all masks are consistent (`EN_SW_OVERRIDE=1`, `STATUS == OPT|CTRL == 0` on all 3 GPCs, 18/18 TPC ON, cuts 0).
  - `[FAIL] ReBAR: BAR1 base=0x2000000000 aperture=4096 MiB live_idx=12 ...`: the check requires `ap_mib >= 8192`; this is a 4 GB card with BIOS ReBAR at 4096 MiB and no ReBAR arm was requested/used. (Same result would show on a stock boot.)
- `CANARY: partial`: loader wrote `A=0x0164c0de / B=0x0165cafe`; OS read-back finds A intact and B = `0x016640c1`. FEAT/SS are live, so no reset occurred; this looks like the driver/GSP init reusing scratch word `0x1484` after handoff. Loader-side `POST-GOP` and `HANDOFF-OUT` both had `CANARY=intact(0x0164c0de/0x0165cafe)`.
- Sleep/S3/S4 not tested (deliberately avoided with `tpc_unlock` active, per FAQ).

### Raw evidence / 原始证据
Public gist with all raw files (public posting; disk/RAM inventory lines redacted): **https://gist.github.com/ZuzeTt/55a1bbbaf8a2c0fc9fd3b62063327002**
- `loader.log` — full 682-line loader log (run 2, SHA-256 `1e91d81341f198b3ed9268aef174bdbe601b47c3a0e49ec960cca894197c48f5`; run 1 `a69dc068…` had identical results)
- `diag-readback.txt` — full `diag-unlock.py` output (753 lines)
- `compat-profile.json` — generated with `python3 tools/collect_compat.py --log loader.log --log diag-readback.txt` (76 fields, 22 verdicts, 10 platform keys)
- `results.txt` — before/after benchmark logs

### Performance comparison / 性能对比
Same machine, same OS/kernel/driver; locked numbers from a normal (no stick) boot, unlocked numbers from the rc7 stick boot. Raw benchmarks compiled locally with CUDA 13.4 for `sm_75` (`-O3`): `mma_bench` = raw PTX `mma.sync.aligned.m16n8k8`, `gemm_bench` = `cublasGemmEx`/`cublasSgemm`.

| Metric | Stock (locked) | Unlocked (rc7, gpc+tpc all-off) | Ratio |
|---|---|---|---|
| CUDA SMs | 14 | **36** | ×2.57 |
| MMA m16n8k8 f32 accumulate | 0.79 TFLOPS | **44.75–45.41 TFLOPS** | ×57 |
| MMA m16n8k8 f16 accumulate | 0.79 TFLOPS | **47.61–48.25 TFLOPS** | ×60 |
| cuBLAS FP16×FP16→FP32, N=4096 | 0.41 TFLOPS | **16.33 TFLOPS** | ×40 |
| cuBLAS FP32 SIMT, N=4096 | 1.89 TFLOPS | 2.49 TFLOPS | ×1.32 |
| FP32 FFMA control (raw) | 3.24 TFLOPS | **5.94–6.66 TFLOPS** | ×1.8–2.1 |
| Soak: 30× cuBLAS 8192³ | — | FP16 12.61 / FP32 4.66 TFLOPS, 88–92 W (90 W cap), ~52 °C | no Xid/TDR |

Notes: on the stock 1650 the HMMA paths were ~0.8 TFLOPS (effectively dead — Tensor Cores sat in the disabled GPC0). After `gpc_unlock = all-off` + `tpc_unlock = all-off` they became live (f32acc ≈ f16acc, so the SS clamp is gone too). Power is pegged at the 90 W board limit, clocks bounce 1.6–2.0 GHz under GEMM; the memory side is still 4 GB VRAM (this is the GDDR6 SKU — `nvidia-smi` reports memory clock 7500 MHz — so capacity, not bus bandwidth, is the remaining limit).

### Limitations and related reports / 限制条件与相关记录
- `10de:1f0a` was listed under TU106 "others 🟢" with no field reports in `compatibility`; this is (to my knowledge) the first reported `1f0a` run and the first TU106 whole-GPC/TPC unlock result.
- Important new evidence: on the **TU106-based** GTX 1650 the Tensor Cores are **not** physically fused off — they are locked off together with GPC0 / the 11 disabled TPCs and come back with `gpc_unlock=all-off` + `tpc_unlock=all-off` (14→36 SM, 7→18 TPC, 3/3 GPC active, HMMA 0.79→45+ TFLOPS). This differs from the "GTX 16 has no Tensor Cores" generalization (which may still hold for TU116/TU117).
- Related reports: #415 (TU104 whole-GPC two-pass, Palit RTX 2060), #413 (GTX 1650 Super TU116), #151/#246 (GTX 1650 TU117 `1f82`).
- Unverified / open: stability beyond the short soak, other OSes, S3/S4 behavior (avoided), whether the unlock survives long AI workloads on this 90 W / 4 GB card, and whether the 'full-die' 36-SM state keeps working after driver re-init/power management.
- ReBAR was already enabled in BIOS (BAR1 4096 MiB); no `rebar` arm was used and the unlock did not touch it.
