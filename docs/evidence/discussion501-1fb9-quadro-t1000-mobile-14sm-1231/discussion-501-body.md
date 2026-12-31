Quadro T1000 Mobile (TU117) — Dell Precision 7550 — 14/16 SM, one protected DEF TPC

Tool version: ssdiag 0.9.14  
GPU: NVIDIA Quadro T1000 Laptop  
PCI ID: `10DE:1FB9`  
Subsystem: `1028:09C3`  
VBIOS: `90.17.42.00.44`  
Driver: NVIDIA 596.86  
Platform: Dell Precision 7550, Windows 11 25H2  
Die: TU117 — 2 GPC × 4 TPC × 2 SM = 8 TPC / 16 SM.

CUDA topology before any confirmed unlock:
- 14 SMs
- 896 CUDA cores
- 4 GB VRAM

TPC diagnostic results:

GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
GPC0   0x00000034  0x00000004  0x00000000  0x00000004  0x00000004
GPC1   0x00000030  0x00000000  0x00000000  0x00000000  0x00000000

GPC0  [ ON] [ ON] [DEF] [ ON]
GPC1  [ ON] [ ON] [ ON] [ ON]

total: 7/8 TPC active = 14/16 SM
cuts: 0 fuse/OFF, 0 RECONF, 1 protected defect DEF

The disabled unit is GPC0.TPC2, classified as `[DEF]`. Its OPT, DEFECTIVE and DISABLE_CP masks all contain bit `0x4`.

Additional diagnostic findings:
- `GR_UNIT_TPC sum=7` matches `STATUS_OPT_TPC_GPC active=7/8`.
- ReBAR: 256 MiB live BAR1 aperture; 4 GB usable framebuffer; `can_rebar=no`.
- TU11x fuse-shadow checklist: PASS.
- TU11x Gen3 policy: FAIL.
- Overall verdict: `NOT_UNLOCKED`.

I have not established a successful TPC unlock on this GPU. This post is intended as a read-only hardware/topology report.

Questions for the maintainer:

1. Is this `1FB9` Quadro T1000 Mobile configuration expected to have GPC0.TPC2 fused as a protected defective unit?
2. Does this result confirm that there are no recoverable `[OFF]` TPCs on this particular GPU?
3. Could this configuration be added to the TU117 compatibility matrix as a documented 14-SM Quadro T1000 Mobile sample?

<img width="1879" height="630" alt="image" src="https://github.com/user-attachments/assets/e0aee76f-071e-4ce9-85a5-12412f2ba137" />
