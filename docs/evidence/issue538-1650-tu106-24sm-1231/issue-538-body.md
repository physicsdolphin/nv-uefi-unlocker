### 工具版本 / Tool version

unknown

### GPU 与平台 / GPU and platform

ASUS TUF GeForce GTX 1650 GDDR6 (TU106)

### 操作过程 / Procedure

Booted from USB loader prepared for Turing (TU106) without modifying `tx.ini` and without using `all-off-def`. Selected the USB boot entry and confirmed with Space to execute the unlock before Windows 11 handoff.

### EFI 执行结果 / EFI execution result

TPC-EDIT: RESULT OK - active TPC 7 -> 12, SM 14 -> 24; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
FINAL: transaction complete, all DMA released, bridge BME restored

GPC1 was factory-marked defective (0x3f, 0/6 active), so the loader safely skipped it. GPC0 (3->6) and GPC2 (4->6) unlocked cleanly.

### 系统内验证 / In-OS verification

Booted normally into Windows 11 (10.0.26300). GPU-Z confirms 1536 Shaders (24 SM) active under full load. Clock reached ~1905 MHz with no artifacts or driver crashes during 15+ min gaming test. `ssdiag` not run.

### 原始证据 / Raw evidence

[loader.log](https://github.com/user-attachments/files/37066506/loader.log)

### 性能对比 / Performance comparison

Game: ArmA Reforger
- FPS: ~20 -> 39 FPS in a similar scene (nearly doubled)
- GPU Clock: ~1905 MHz under load
- VRAM usage: ~3.8 / 3.9 GB (main bottleneck)
- Temps (stock 50% fan): 77 °C GPU / 93.4 °C Hot Spot
- Temps (MSI Afterburner custom fan curve, ~62% fan): 65.7 °C GPU / 85.3 °C Hot Spot

### 限制条件与相关记录 / Limitations and related reports

GPC1 is factory-marked defective (0x3f), did not attempt `all-off-def`. Avoided sleep/hibernation while unlocked. VRAM (4 GB) remains the main bottleneck in ArmA Reforger.
