Thanks @physicsdolphin for `nv-uefi-unlocker`! Sharing a verified success report on a different GA104M PCI ID (`10de:24dd`, 16 GB VRAM-modded RTX 3070 Laptop) running on an AMD Cezanne laptop, newest driver `621.24`, and coexisting cleanly with `nvidia-windows-vbios-vix-loader` (150 W soft VBIOS).

## Setup
- **Laptop:** Lenovo Legion R9000P 2021H (`82JQ` / `LNVNB161216`), BIOS `GKCN65WW`, AMD Ryzen 7 5800H, 64 GB RAM
- **dGPU:** NVIDIA GeForce RTX 3070 Laptop GPU (**16 GB GDDR6 hardware VRAM mod**), GA104M, PCI **`10de:24dd`**, Subsystem **`17aa:3a4f`**
- **Display / MUX:** **dGPU-direct (MUX enabled)**, internal `2560x1600` panel (no hybrid-graphics RTD3)
- **VBIOS / Power:** Custom 16 GB physical VBIOS (`94.04.77.00.8d`) + `nvidia-windows-vbios-vix-loader` (`runtime_power_limit_unlock=1`, NVPCF disabled -> `150.00 W` runtime power limit)
- **OS & Driver:** Windows 11, NVIDIA Driver **`621.24`** (CUDA `13.5`)
- **Tool:** `nv-uefi-unlocker` **`v2.3.0-rc7`** (`ga102` family assets), booted from a dedicated 512 MiB FAT32 partition on the internal NVMe (no USB stick required; auto-chainloads Windows Boot Manager at ~13.8 s)

## Result — Tensor & Quadro Unlock Confirmed

### 1. cuBLAS GEMM Verification (same machine, 150 W limit, driver 621.24)
Tested on `N=4096` FP16 GEMM (FP32-accumulate vs native FP16-accumulate ceiling):

| Metric (`N=4096`) | Locked (post-S4 reset) | Unlocked (cold boot) | Notes |
| :--- | :---: | :---: | :--- |
| **FP16 Tensor (FP32-accum)** | `32.82 TFLOPS` | **`52.24 TFLOPS`** (`1830 MHz`) | **+59.2%** |
| **FP16 Tensor (FP16-accum ref)** | `61.82 TFLOPS` | `55.12 TFLOPS` (`1770 MHz`) | Native ceiling |
| **FP32-accum / FP16-accum ratio** | **~53%** (1:2 GeForce clamp) | **94.8%** (**~1:1 full rate**) | Clamp removed |

*(For reference, locked `N=8192` baseline at 150 W on the same card: FP32 SIMT `11.62 TFLOPS`, TF32 `14.84 TFLOPS`, FP16 FP32-accum `29.55 TFLOPS`.)*

### 2. Sanitized `loader.log` Key Lines (`v2.3.0-rc7`)
- **16 GB VRAM mod recognized cleanly by FWSEC:**
  `layout inputs: fb_mib=0x00004000 vga=0x00000001 mmu_plm=0x0045cb8f mmu_lo=0x00100000 mmu_hi=0x03cffff0`
- **Booter & PLM flip (~26 ms):**
  `BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff after ~25950us`
  `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x74417113 SS1=0x7`
  `POST-BOOT: FACTORY FEAT_READOUT_1=0x00400080`
- **Selectors & Quadro override (survive FLR):**
  `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`
  `SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x00000282) READOUT_0 0x823814=0x00000233->0x00000300`
  `POST-FLR: verified (selectors survive AON)`
- **Native GOP recovery on dGPU-direct `2560x1600` panel:**
  `NATIVE-GOP: verified GOP child (2560x1600) after 0 probe(s)`
  `NATIVE-GOP: complete (display path verified)`
- **Final handoff:**
  `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`

## Coexistence & Observations
1. **Clean coexistence with `nvidia-windows-vbios-vix-loader` (150 W) + 16 GB VRAM mod:**
   - After chaining into Windows with driver `621.24`, both the `vix-loader` 150 W runtime power-limit override (`16384 MiB` VRAM intact, `150.00 W` active) and the UEFI Tensor/Quadro unlock remained simultaneously active with zero instability or TDRs.
2. **S4 Hibernation (`winresume.efi`) clears the volatile unlock (expected, confirmed):**
   - Resuming from S4 hibernation triggered a PCIe reset and relocked the card (`ssdiag 0.9.14`: `VERDICT [ampere]: NOT_UNLOCKED`, `CANARY: cleared + SS gone`, `reapply REFUSED: FEAT PLM gate is closed`, FP16 FP32-accum back to `32.82 TFLOPS`). A normal cold reboot through the EFI loader partition restores full rate every time. (Matches the S4 warning noted in #581.)
3. **Read-only `ssdiag 0.9.14` GA104M (`10de:24dd`) TPC & ReBAR datapoint** (in case useful for GA104M tracking):
   - `TPC scan: active=20/24 TPC = 40/48 SM (GA104; 6 GPC x 4 TPC x 2 SM)`
   - `cuts: 4 fuse/OFF (yellow), 0 RECONF (orange), 0 DEF (protected)`
   - `ReBAR: BAR1 aperture=8192 MiB live_idx=13 (0xbc0=0x00000d01 cap_idx=13/13)` (BAR1 stays at 8192 MiB `cap_idx=13` on this BIOS even with the 16 GB VRAM mod)

Thanks again for the great tool and documentation!
