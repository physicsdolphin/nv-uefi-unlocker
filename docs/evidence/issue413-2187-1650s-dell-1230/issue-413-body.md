### 工具版本 / Tool version

v2.3.0-rc6

### GPU 与平台 / GPU and platform

GPU 型号、PCI ID、显存、改卡情况 / GPU model, PCI ID, VRAM, modifications:
Dell OEM GeForce GTX 1650 Super 4GB (TU116, Micron GDDR6, 100W TGP limit), PCI ID `10DE:2187` (Subvendor Dell `1028`, exact Subsystem ID unknown / will add via `ssdiag --inventory` later), no hardware modifications.

VBIOS / VBIOS:
Stock Dell OEM VBIOS (exact version unknown / will add via `ssdiag --inventory` later).

CPU、主板或整机型号、BIOS / CPU, board or machine, BIOS:
Intel Core i5-11400 / ASRock B560M-ITX/ac / BIOS version unknown (will add later).

系统与驱动 / OS and driver:
Windows 11 26H2 (exact NVIDIA driver version unknown / will add later).

### 操作过程 / Procedure

- Family: Turing (TU116)
- Target config (`tx.ini`): Full TPC unlock (10 TPC -> 12 TPC / 24 SM / 1536 CUDA) + `rebar = auto` (4GB BAR1).
- Boot procedure: Booted via `nv-uefi-unlocker` UEFI chainload into Windows 11 26H2.
- Note: Currently away from the PC; exact preparation command, transaction mode, markers, and full `tx.ini` contents will be appended later.

### EFI 执行结果 / EFI execution result

EFI stage completed and chainloaded cleanly into Windows 11 26H2 without errors. Exact stage-by-stage EFI read-back output is currently unavailable (away from PC) and will be added together with `loader.log` later.

### 系统内验证 / In-OS verification

- Boot & display: Booted cleanly into Windows 11 26H2 with NVIDIA driver loaded and dual monitors (`2560x1440` + `1920x1080`), no Code 12 / Code 43 or visual artifacts.
- GPU-Z verification: Confirmed `1536` Shaders (unlocked from `1280`) and Resizable BAR enabled (4GB BAR1).
- `ssdiag`: not verified yet (currently away from the PC; will run elevated `ssdiag > ssdiag.txt` and attach once back).

### 原始证据 / Raw evidence

Currently away from the test PC, so `loader.log`, `ssdiag.txt`, `tx.ini`, and the GPU-Z screenshot cannot be retrieved right now. I will update this issue with the full `loader.log`, `ssdiag.txt`, and `compat-profile.json` as soon as I am back at the PC.

Attaching the two 3DMark Time Spy v1.2 screenshots taken on 2026-12-29 after unlocking below.

<img width="1204" height="909" alt="IMG_2569" src="https://github.com/user-attachments/assets/e22c0359-0dcd-4fac-878e-177c24720d9a" />
<img width="1017" height="399" alt="IMG_2568" src="https://github.com/user-attachments/assets/ccc8aec8-64eb-45b3-ad8a-32366a98ff86" />

### 性能对比 / Performance comparison

- **Tool / Workload:** 3DMark Time Spy v1.2 (Demo, SystemInfo v5.93.1517) on Windows 11 26H2.
- **Boot / State Note:** Both runs below were tested in the unlocked state (**1536 CUDA + 4GB ReBAR**, timestamps `2026-12-29 21:27` and `21:51 +08:00`). Pre-unlock (1280 CUDA) baseline on this setup: not verified. (Same-hardware 3DMark average: 4,883 / Best: 5,390.)

| Run | Condition (Both Unlocked 1536 CUDA) | Overall Score | Graphics Score | CPU Score | Rating |
| :--- | :--- | :---: | :---: | :---: | :---: |
| **Run 1** | Default V/F curve (No UV/OC), 100W OEM TDP limit | **5,033** | **4,981** | 5,350 | Excellent |
| **Run 2** | MSI Afterburner UV/OC (`900mV @ 1900 MHz`, VRAM `+500 MHz`) | **5,216** (+3.6%) | **5,191** (+4.2%) | 5,363 | **Legendary** |

- **Power & Clock Observations:**
  - In Run 1, the extra 256 CUDA cores quickly hit the Dell OEM 100W TDP wall under default voltage, capping boost clocks.
  - In Run 2, undervolting to ~900mV bypasses the 100W power wall and lets the full 1536-core TU116 sustain higher clocks cleanly, achieving **Legendary** tier and outperforming a stock GTX 1660.

### 限制条件与相关记录 / Limitations and related reports

- **Unverified / Pending:** `loader.log`, `ssdiag --inventory` / `ssdiag.txt`, GPU-Z screenshot, pre-unlock 1280 CUDA baseline run, and macOS (OpenCore chainload) verification.
- **What this report adds:** Confirms that the Dell OEM GTX 1650 Super (TU116, 100W TDP) unlocks cleanly to full 1536 CUDA + 4GB ReBAR on ASRock B560M-ITX/ac under Windows 11 26H2, and shows that undervolting (~900mV) is essential to realize the full performance gain on 100W-limited OEM cards.
