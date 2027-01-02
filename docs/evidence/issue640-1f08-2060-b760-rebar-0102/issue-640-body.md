### 工具版本 / Tool version

v2.3.0-rc7 + rc7-rebar-noA4G-fix-PackOrder (locally signed for Secure Boot)

### 问题组件 / Affected component

GOP 重连或系统交接 / GOP reconnect or OS handoff

### 实际与预期行为 / Actual and expected behavior

**Actual:**

ReBAR auto successfully programs an 8192 MiB aperture on an ASUS RTX 2060 TU106, with successful register readback. However, the system hangs with a black screen and USB keyboard and mouse lights turn off.

The issue persists with the PackOrder fix, ReBAR-only mode, GOP rebuild disabled, and ultrafast output.

With EBS-WATCH enabled, the last recorded event is BEFORE-EBS.

TPC unlock alone works correctly, increasing CUDA cores from 1920 to 2304.

**Expected:**

Windows should boot normally with Resizable BAR enabled, without a system hang or loss of USB peripherals.

### 运行环境 / Environment

- GPU: ASUS GeForce RTX 2060 6GB, TU106 A1
- PCI device ID: 10DE:1F08
- Subsystem ID: 1043:86F0
- VRAM: 6GB Hynix GDDR6, 192-bit
- VBIOS: 90.06.69.00.34 (unchanged)
- TPC unlock: 1920 to 2304 CUDA cores (volatile)
- CPU: Intel Core i5-14600KF (no integrated graphics)
- Motherboard: ASUS PRIME B760-PLUS D4
- BIOS: 1836
- RAM: 24GB DDR4, 2933 MT/s
- OS: Windows 11 26H2
- NVIDIA driver: 621.47
- GSP firmware: Enabled
- Display configuration: Dual monitors, single discrete GPU, cable types unspecified
- Boot method: FAT32 USB drive, ASUS F8 UEFI boot menu
- Secure Boot: Enabled, custom signing certificate enrolled in UEFI db
- CSM: Disabled
- Above 4G Decoding: Enabled
- Resizable BAR BIOS option: Enabled
- Native BAR1 size: 256 MiB
- Requested ReBAR aperture: 8192 MiB

### 复现步骤 / Reproduction steps

1. Prepare a FAT32 USB drive with nv-uefi-unlocker v2.3.0-rc7, TU10x family and all-gates payload.
2. Sign BOOTX64.EFI with a custom certificate enrolled in the motherboard Secure Boot db.
3. Boot from the USB drive using the ASUS F8 UEFI boot menu.
4. Test TPC unlock alone with `tpc_unlock = all-off`. Windows boots successfully and GPU-Z reports 2304 CUDA cores.
5. Add `rebar = auto` to tx.ini. ReBAR programming succeeds, but the system hangs during boot.
6. Replace BOOTX64.EFI with the rc7-rebar-noA4G-fix-PackOrder binary, locally signed. The issue persists.
7. Test ReBAR only with `rebar_then_tx = false`. The issue persists.
8. Test with `rebar_gop = false`. The issue persists.
9. Test ultrafast output. The boot process progresses to StartImage, but the system still hangs.
10. Enable EBS-WATCH using the tx-ebs-watch.txt marker. The last recorded event is BEFORE-EBS.

**Last completed phase:**

ExitBootServices entry and BEFORE-EBS notification reached. ExitBootServices completion is not confirmed.

**State after recovery:**

Powering off the computer and removing the USB drive allows Windows to boot normally.

### 原始日志与证据 / Raw logs and evidence

**Relevant observations from loader.log:**

- ReBAR auto selects an 8192 MiB aperture.
- ReBAR register readback succeeds.
- ACPI-WIDEN refuses modification because the platform already exposes a validated above-4G window.
- GOP-REORDER reports a readback failure.
- Normal chainloading stops logging during PCIe reconnect.
- Ultrafast output reaches Windows Boot Manager StartImage.

**Complete EBS-WATCH output:**

```
EBS-WATCH installed (gBS patched: ExitBootServices + GetMemoryMap wrapped, header CRC recomputed)
EBS-ENTER n=1 key=0xb1804 gmm=22/11 lastkey=0xb1804 distinct=11
BEFORE-EBS notify reached (fanout stage 1; services alive; this line's write may cause a one-time EBS retry)
```

No further EBS notification or return is recorded.

[ebs-watch.log](https://github.com/user-attachments/files/37090934/ebs-watch.log)
[loader.log](https://github.com/user-attachments/files/37090935/loader.log)
[loader-rebar-fix-echec.log](https://github.com/user-attachments/files/37090932/loader-rebar-fix-echec.log)
[loader-rebar-echec.log](https://github.com/user-attachments/files/37090933/loader-rebar-echec.log)

### 系统侧诊断 / In-OS diagnostics

[ssdiag.txt](https://github.com/user-attachments/files/37090953/ssdiag.txt)

### 已尝试措施与相关记录 / Attempts and related reports

### Test results

- Original rc7, TPC unlock only: SUCCESS (2304 CUDA cores).
- Original rc7, TPC unlock + ReBAR: FAIL.
- PackOrder fix, TPC unlock + ReBAR: FAIL.
- PackOrder fix, ReBAR only: FAIL.
- ReBAR only, GOP rebuild disabled: FAIL.
- Ultrafast output: FAIL after StartImage.
- Ultrafast with EBS-WATCH: FAIL, last event BEFORE-EBS.

### Additional findings

- The PackOrder fix successfully restores all three sibling PCIe functions, but does not resolve the boot failure.
- ReBAR register programming and readback verification succeed for an 8192 MiB aperture.
- The platform already exposes a validated 256 GiB above-4G ACPI window. ACPI-WIDEN therefore refuses to perform any writes.
- Ultrafast output progresses beyond the previous PCIe reconnect stopping point.
- EBS-WATCH records EBS-ENTER and BEFORE-EBS, but no subsequent notification or return.
- Normal Windows boot is restored after powering off and removing the USB drive.

### Possible cause

The EBS-WATCH output suggests that the failure may occur during the firmware ExitBootServices notification phase.

However, the exact root cause remains unconfirmed.

### Request

Are there any additional diagnostics or targeted fixes you would recommend for this motherboard and GPU combination?

All available diagnostic logs and the full ssdiag report are attached in the corresponding sections.

Thank you for your work on this project. The TPC unlock is already working remarkably well on this RTX 2060!