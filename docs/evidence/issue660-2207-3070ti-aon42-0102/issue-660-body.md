# Issue #660 — RTX 3070 Ti GA102 (10de:2207) v2.3.0-rc8 1-write & 42-write aon-all (eac06958) silicon-verified

来源: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/660
标题: [Report] RTX 3070 Ti GA102 (10de:2207) + MSI B550 / Win11 Secure Boot ON (Route A): v2.3.0-rc8 1-write & 42-write aon-all (eac06958) silicon-verified, MSI-X (6 vecs), SRAM ECC (P8)
报告者: manumyx
创建: 2027-01-02T05:19:58Z
更新: 2027-01-02T05:25:32Z
状态: OPEN
Labels: documentation, report, ampere, desktop
评论数: 0

---

### 工具版本 / Tool version

`v2.3.0-rc8` (official release zip SHA-256 `8db401af...`, built `2027-01-02 03:40:38 +08:00`; `BOOTX64.EFI` locally self-signed for Secure Boot Route A via `Set-AuthenticodeSignature -HashAlgorithm SHA256`, `image-sha256` unchanged `4d6e5d86...0e20f`). `ssdiag-x86_64-windows-0.9.16.exe` (SHA-256 `c1f74463...`).

### GPU 与平台 / GPU and platform

- **GPU model, PCI ID, VRAM, modifications:** ASUS GeForce RTX 3070 Ti (retail GA102 variant, `GA102-150-A1`, `PG132 SKU 35`, `PMC_BOOT_0 = 0xb72000a1`, PCI `10de:2207`, `SUBSYS 88BC1043`, `REV_A1`), `8192 MiB` GDDR6X (`256-bit`, `4/6 FBP`, `8 LTC`), `320 W` default / `366 W` max power limit, unmodded.
- **VBIOS:** `94.02.b4.00.6e` (`08/30/22`).
- **CPU, board, BIOS:** AMD Ryzen 7 5700X, MSI `B550 GAMING WIFI (MS-7C56)`, BIOS `U.31 (07/17/2026)`, 16 GiB DDR4-3200.
- **OS, driver:** Windows 11 24H2 (`26100.10251`), NVIDIA driver `617.14` (`32.0.16.1714`, `LEGACY`, `EnableGpuFirmware` unset, `EnableRuntimePowerManagement` absent).
- **Display / topology:** Single desktop dGPU (`BDF 2b:00.0` behind root port `00:03.1 1022:1483`), direct display output.
- **Boot / Secure Boot / CSM / ReBAR:** Pure UEFI (CSM OFF), **Secure Boot ON** (Route A: per-machine RSA-3072 cert appended to MSI `db`, PK/KEK untouched), BitLocker OFF, HVCI OFF, ReBAR ON natively (`BAR1 = 8192 MiB`, `live_idx=13`, `cap_idx=13/13`), one-time boot menu (`F11`) from FAT32 USB stick.

### 操作过程 / Procedure

Two separate cold-boot runs were performed on the same FAT32 USB stick (`make-usbroot.ps1 -Family 30 -NoInstallPrompt`, local DriverStore `617.14` GSP `fwimage_ga102.bin` BADGE mode, manual 30 s keypress confirm, `BOOTX64.EFI` signed for Route A):

1. **Run 1 (default 1-write golden):** stock `v67-ga102-four-plm.bin` (SHA-256 `2a0aa1f8...`), no `tx.ini` (default Tensor SS + Quadro ON).
2. **Run 2 (experimental 42-write all-AON golden + MSI-X + SRAM ECC):** full cold power-off between runs; replaced `v67-ga102-four-plm.bin` with official `v2.3.0-rc8` release asset `v67-ga102-aon42.bin` (SHA-256 `136f4a1dc2e52aa314c1ddc99865258c540fae9fdc9faaf281dd2525b14e61ae`, `fnv1a32=0xeac06958`), and added `\tx.ini`:
   ```ini
   msix = true
   ecc = sram
   ```

### EFI 执行结果 / EFI execution result

Both runs passed the full UEFI chain cleanly under **Secure Boot ON (Route A)** and chained automatically into Windows Boot Manager (`\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI`):

- **Run 1 (1-write default, `loader.log` 668 lines):**
  - `PLM flip 0xffffff8f -> 0xffffffff` (~35.25 ms), `SS0 0x12630001 -> 0x88888888`, `SS1 0x2 -> 0x8`, `QUADRO 0x01100182 -> 0x03900888` (`READOUT_0 0x233 -> 0x300`), `POST-FLR` and `POST-GOP` verified (`READOUT_1 = 0x0`, `CANARY = intact`), `FINAL: transaction complete`.
- **Run 2 (`v67-ga102-aon42.bin` `fnv1a32=0xeac06958` + `msix = true` + `ecc = sram`, `loader.log` 675 lines):**
  - `payload fnv1a32=0xeac06958 matches the pinned image (ga102 aon-all optional 42-write; sha256 136f4a1d...)`
  - `PLM flip 0xffffff8f -> 0xffffffff` (~35.4 ms), clean SEC2 halt (`CPUCTL = 0x00000010`), pre-FLR witness landed (`WITNESS 0x1480 = 0xc0de7778`), confirming PR #479 tail cleanup & all 42 writes executed on silicon.
  - `POST-FLR ECC [sram]: OK ecc0=0x00989999 ecc1=0x00fffeff ecc2=0x0000000f readout0=0xed8ef300 (dram_b16=0) readout2=0x0000000e LMR=0x00000208 FBPA_CS=0x00000800 FBHUB=0x001effff`
  - `POST-FLR MSIX: OK misc1=0x20360500->0x00360500 cap_vndr=0x01140009->0x0114c809 cap_msix=0x00050011 (vecs=6)`
  - `POST-GOP` verified (`ECC`, `MSIX`, `FEAT_PLM=0xffffffff`, `SS0=0x88888888`, `SS1=0x8`, `READOUT_1=0x0`, `CANARY=intact`), `FINAL: transaction complete`.


### 系统内验证 / In-OS verification

Both runs booted cleanly into Windows 11 24H2 with normal display output, **Secure Boot = `True`** (`Confirm-SecureBootUEFI`), zero Code 12/43 errors, and all states retained through `nvlddmkm` `617.14` driver init (read via `ssdiag-x86_64-windows-0.9.16.exe --raw-io --read-offset`, zero writes):

- **Run 1 (1-write default):**
  - `CANARY_A/B = 0x0164c0de / 0x0165cafe` (intact), `FEAT_PLM (0x823804) = 0xffffffff`, `SS0 = 0x88888888`, `SS1 = 0x8`, `READOUT_1 = 0x00000000`, `QUADRO = 0x03900888`, `READOUT_0 = 0x00000300`.
- **Run 2 (`v67-ga102-aon42.bin` + `msix = true` + `ecc = sram`):**
  - **Core unlock + SRAM ECC:** `CANARY = 0x0164c0de / 0x0165cafe` (intact), `FEAT_PLM_0 (0x823800) = 0xffffffff`, `FEAT_OVR_PLM (0x823804) = 0xffffffff`, `SS0 = 0x88888888`, `SS1 = 0x8`, `READOUT_1 = 0x00000000`, `QUADRO = 0x03900888`, `ECC0 = 0x00989999`, `ECC1 = 0x00fffeff`, `ECC2 = 0x0000000f`, `READOUT_0 = 0xed8ef300`, `READOUT_2 = 0x0000000e`.
  - **Idle / VRAM check (`nvidia-smi`):** **`P8, 29.31 W, 210 MHz / 405 MHz, 8192 MiB, Idle = Active`** (0 MiB VRAM loss, no `P0` idle-power lock).
  - **MSI-X active in Windows 11:** `PRIV_MISC_1 (0x8841c) = 0x00b60500` (b29=0), `CAP_VNDR (0x880b4) = 0x0114c809`, **`CAP_MSIX (0x880c8) = 0x80050011`** (**bit 31 MSI-X Enable = 1 set by Windows `nvlddmkm`**, 6 vectors active).
  - **42-write AON PLM readback audit (40/42 exact `0xffffffff`/target, 2 silicon notes):**
    - Open (`0xffffffff`): `0x823800`, `0x823804`, `0x88ab4`, `0x88ed0`, `0x88fe4..0x88ff8` (all 6), `0x8e1b0..0x8e1d8` (11), `0x8e1e0..0x8e1ec` (4), `0x137c94/cd4/f34/f3c/f58/f68/f7c/f80` (all 8), `0x13affc`, `0x136ff0`, `0xe5c4`.
    - **Note 1 (`0x823b00` `ROW_REMAP_PLM`):** reads back **`0x00004bff`** (stock `0x00004b8f` -> PL0..PL3 write bits `[7:4]` opened to `0xf`, fixed `SOURCE_ENABLE` upper mask `0x4b` preserved).
    - **Note 2 (`0x08e1dc` `XP3G_PHY`):** reads back **`0xffffff8f` (closed)** in Windows while the other 15/16 `0x8e1b0..ec` registers stayed `0xffffffff`.


### 原始证据 / Raw evidence

Key lines from Run 2 `loader.log` (partition GUIDs / local identifiers omitted) and `ssdiag 0.9.16 --raw-io`:

```text
[  6330ms] INFO : loader: TX: payload fnv1a32=0xeac06958 matches the pinned image (ga102 aon-all optional 42-write; sha256 136f4a1d...; UNPROVEN pending silicon readback)
[ 12767ms] INFO : loader::tx_booter: BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff after ~35400us
[ 12772ms] INFO : loader::tx_booter: BOOTER forensic: CPUCTL=0x00000010 MAILBOX0=0xd86e6000 EXCI=0x00900100 TRANSCFG=0x00000114
[ 12800ms] INFO : loader::tx_booter: POST-BOOT: WITNESS 0x1480=0xc0de7778
[ 13380ms] INFO : loader::tx: POST-FLR ECC [sram]: OK ecc0=0x00989999 ecc1=0x00fffeff ecc2=0x0000000f readout0=0xed8ef300 (dram_b16=0) readout2=0x0000000e LMR=0x00000208 FBPA_CS=0x00000800 FBHUB=0x001effff
[ 13397ms] INFO : loader::tx: POST-FLR MSIX: OK misc1=0x20360500->0x00360500 cap_vndr=0x01140009->0x0114c809 cap_msix=0x00050011 (vecs=6)
[ 14134ms] INFO : loader::tx: POST-GOP: ECC plm0=0xffffffff ecc0=0x00989999 ecc1=0x00fffeff ecc2=0x0000000f readout0=0xed8ef300 (dram_b16=0) readout2=0x0000000e LMR=0x00000208 FBPA_CS=0x00000800 FBHUB=0x001effff
[ 14162ms] INFO : loader::tx: POST-GOP: MSIX misc1=0x00360500 (b29=0) cap_vndr=0x0114c809 (linked=true) cap_msix=0x00050011 (vecs=6)
[ 14228ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0
```

```text
# Windows 11 in-OS ssdiag 0.9.16 --raw-io readback (Run 2, same boot)
0x1480=0x0164c0de  0x1484=0x0165cafe  0x00e5c4=0xffffffff
0x880b4=0x0114c809 0x880c8=0x80050011 0x8841c=0x00b60500
0x88ab4=0xffffffff 0x88ed0=0xffffffff 0x88fe4..ff8=0xffffffff (6/6)
0x8e1b0..d8=0xffffffff (11/11) 0x8e1dc=0xffffff8f 0x8e1e0..ec=0xffffffff (4/4)
0x136ff0=0xffffffff 0x137c94/cd4/f34/f3c/f58/f68/f7c/f80=0xffffffff (8/8) 0x13affc=0xffffffff
0x823800=0xffffffff 0x823804=0xffffffff 0x823808=0x03900888
0x82380c=0x00989999 0x823810=0x00fffeff 0x823814=0xed8ef300
0x823818=0x00000000 0x82381c=0x88888888 0x823820=0x00000008
0x823824=0x00000001 0x823828=0x0000000e 0x82382c=0x0000000f
0x823b00=0x00004bff
```


### 性能对比 / Performance comparison

Same-boot raw PTX `sm_86` `mma.sync.aligned` microbenchmark via `nvcuda.dll` (48 SM × 8 blocks × 256 threads, 40k iters × 8 unrolled MMAs, CUDA event timing, median of 5 runs; free clocks ~1935 MHz, 366 W limit, ~48–53 °C; unlocked-state only — locked-state baseline on same script not yet run):

- **Run 1 (1-write default, same boot as readback):**
  - `FP16·FP32acc`: **91.68 TFLOPS** (max 93.75)
  - `BF16·FP32acc`: **93.15 TFLOPS** (max 93.57)
  - `TF32·FP32acc`: **45.97 TFLOPS** (max 46.86)
  - `FP16·FP16acc` (full-rate control): **92.74 TFLOPS** → parity ratio **`0.989×`** (clamped stock is ~0.50×)
  - `FP32 SIMT` (control): **21.63 TFLOPS**
- **Run 2 (`aon42` + `msix = true` + `ecc = sram`, same boot as readback):**
  - `FP16·FP32acc`: **85.54 TFLOPS** (max 93.99)
  - `BF16·FP32acc`: **93.83 TFLOPS** (max 94.37)
  - `TF32·FP32acc`: **46.64 TFLOPS** (max 47.22)
  - `FP16·FP16acc` (control): **93.61 TFLOPS**
  - `FP32 SIMT` (control): **21.77 TFLOPS**


### 限制条件与相关记录 / Limitations and related reports

- **What this report adds:**
  1. First field silicon validation of **RTX 3070 Ti GA102 (`10de:2207`)** (both default 1-write and optional 42-write `aon-all`) on Windows 11 with **Secure Boot ON (Route A on MSI B550)**.
  2. First silicon readback validation of `v2.3.0-rc8`'s optional **`v67-ga102-aon42.bin`** (`fnv1a32=0xeac06958`, SHA-256 `136f4a1d...`, previously marked `UNPROVEN on silicon`), including live Windows 11 readbacks for `ecc = sram` (`P8` idle verified), `msix = true` (active `0x80050011` in Windows 11), `0x823b00 = 0x00004bff`, and `0x08e1dc = 0xffffff8f`.
- **Related:** Read-only TPC floorsweep & Ampere barrier baseline for this same `10de:2207` card posted in `#169`; relates to `#444` (ECC/MSI-X/AON census) and `#479` (GA102 write-tail SE mutex 3 cleanup).
- **Not verified:** Same-script stock locked baseline (post-unlock parity ratio vs `FP16·FP16acc` measured instead), `ecc = full`, `sriov`, `rebar_cap`, S3/S4 sleep/hibernate resume, long soak test, and OpenGL Quadro A/B benchmark.

---
*Disclosure: Prepared with AI assistance; all UEFI logs, BAR0 readbacks, and CUDA PTX measurements were captured directly on live hardware.*
