### 工具版本 / Tool version

commit ab026a5 (main, 2 local changes)

### GPU 与平台 / GPU and platform

GPU model, PCI ID, VRAM, modifications:
  GeForce RTX 3060 12 GB, 10de:2487, SUBSYS 40E21458, BDF 09:00.0, GDDR6 12 GiB, stock (no shunt/mod)
VBIOS:
  94.04.71.40.2F
CPU, board or system model, BIOS:
  AMD Ryzen 9 5900X (12C/24T) / ASRock X570S PG Riptide / BIOS P5.60 (01/19/2024)
OS, driver version:
  Debian 13 (trixie), kernel 7.0.12-1-pve, NVIDIA driver 595.84, GSP firmware active
  (runs as LXC guest on Proxmox; host pve, kernel 7.0.12-1-pve)
Display connections, hybrid graphics, multiple GPUs or eGPU:
  single GPU, no hybrid, no eGPU
Boot entry method, Secure Boot, CSM, ReBAR:
  Secure Boot = OFF; CSM unknown; ReBAR active (BAR1 16384 MiB, live_idx 14/14)
Notes:
  - Capture is read-only `python3 tools/diag-unlock.py --fuserows` (no root). No loader transaction run by me.
  - The speed (SS/FEAT) unlock on this card is applied host-side by the gpu_unlock (Zagitta) DKMS module
    at initramfs time (gpu_unlock.targets=0000:09:00.0). This report is a read-only diagnostic capture,
    not a loader-transaction readback.

### 操作过程 / Procedure

No nv-uefi-unlocker loader transaction was run. Procedure was read-only collection only:
  1. Cloned repo at commit ab026a5 (main).
  2. Ran: python3 tools/diag-unlock.py --inventory          (read-only, no root)
  3. Ran: python3 tools/diag-unlock.py --bdf 0000:09:00.0 --fuserows   (read-only fuse row dump)
The gpu_unlock (Zagitta) module was already present and active on the host; I did not run its loader.
Single boot, single capture set. No markers, no family selection, no transaction mode (not applicable).


### EFI 执行结果 / EFI execution result

Not verified — no EFI loader transaction was run for this report.
(This is a read-only in-OS diagnostic capture; EFI stage not exercised.)

### 系统内验证 / In-OS verification

OS boots normally; NVIDIA driver 595.84 loaded; display/GPU functional.
Read-only diag-unlock.py results (this boot):
  VERDICT: UNLOCKED (override values live)   [speed/SS layer]
  EN_SW_OVERRIDE 0x820040 = 1
  SS0 0x82381c = 0x88888888   SS1 0x823820 = 0x00000008   READOUT_1 0x823818 = 0x00000000
  FEAT_PLM 0x823804 = 0xffffffff (OPEN)
  TPC layer: 14/24 TPC active = 28/48 SM (fused; see TPC matrix in Raw evidence)
  DSOV bit0 (0x820084) = 1  -> Goldilocks burn readiness 3/17
  SECURE_FUSE_RESENSE_DIS = 1
  FUSECTRL 0x820000 = 0xe0040000 (idle); FUSEWDATA_PLM 0x8200f4 = 0xffffff8f (closed)
  ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (cap_idx 14/14)
  RIR: macro read aborted (DEBUGCTRL.RWL did not latch) — RIR unavailable on this card.
  Canary: rewritten by a devinit/BIOS pass (pair no longer matches loader values).

### 原始证据 / Raw evidence

Full read-only capture attached / pasted below. Two parts: inventory + fuse dump.
Fingerprint (for same-die differential):
  PDI         = 0xe677bcc418498880
  rows_sha256 = 10888ac61e3c8acc244d7498e21317bcfee0102237a0c5d90ad3a73d2fe8545e
  scope       = full rows=768 (domain rows 0..575 + tail 0x240..0x33f; two passes match)
  IFF_RECORD  = 0x023f021e
  tail: rows 0x240..0x2ff nonzero (192/192); rows 0x300..0x33f all zero.

TPC matrix (per-GPC floorsweep, read-only):
      GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
      GPC0   0x0000003f  0x0000000f  0x00000000  0x00000000  0x00000000
      GPC1   0x00000031  0x00000001  0x00000000  0x00000000  0x00000000
      GPC2   0x00000031  0x00000001  0x00000000  0x00000000  0x00000000
      GPC3   0x00000030  0x00000000  0x00000000  0x00000000  0x00000000
      GPC4   0x00000030  0x00000000  0x00000000  0x00000000  0x00000000
      GPC5   0x0000003f  0x0000000f  0x00000000  0x00000004  0x00000004
        TPC0  TPC1  TPC2  TPC3   active
  GPC0  [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC1  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC2  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC3  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC4  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  GPC5  [OFF] [OFF] [DEF] [OFF]   0 TPC / 0 SM (GPC disabled)
  total: 14/24 TPC active = 28/48 SM
  OPT_GPC_DISABLE = 0x00000021 (GPC0+GPC5), OPT_GPC_DEFECTIVE = 0, STAT_GPC = 0x61 (active 4/6)
  cuts: 2 fuse/OFF, 0 RECONF, 1 protected DEF (GPC5.TPC2), 7 TPC in GPC-disabled rows
  candidate note (tool's own scan): 2 TPC(s) STATUS-off with no DEF/CP marker — experiment surface.

[gpu-unlock-diag-log.txt](https://github.com/user-attachments/files/37092762/gpu-unlock-diag-log.txt)

### 性能对比 / Performance comparison

Not measured in this report. (Prior context: gpu_unlock module yields ~46.6 TFLOPS BF16 ≈ 1.73× stock
on this card, but that is from a separate environment and not a matched before/after in this boot —
marked "not verified" for a controlled A/B.)

### 限制条件与相关记录 / Limitations and related reports

What this report adds:
  - A GA104 (die 0xb74) same-die fuse differential control: 832-row capture, stable fingerprint
    10888ac6... GA104 is thinner in the row map than GA102; offered to help separate signal from noise.
  - DSOV=1 wall confirmation on GA104: speed unlock live while TPC/SM-count stays fused
    (Goldilocks 3/17, SECURE_FUSE_RESENSE_DIS=1).
  - The 2 healthy STATUS-off TPC candidates (no DEF/CP marker) as a concrete OPT/OVR experiment surface.

Limitations / unverified:
  - n=1, single card. Not a pattern.
  - DEF/CP/RECONF=0 in the OPT arrays is not a defect-free certificate; the 2 OFF TPCs are potential,
    not proven recoverable. 28→48 SM is an upper bound, not a promise.
  - Captured under a gpu_unlock (Zagitta) environment; speed unlock applied host-side by that module,
    not by nv-uefi-unlocker loader. Read-only diag capture, not a loader-transaction readback.
  - EFI stage not exercised (marked not verified). No matched performance A/B in this boot.
  - RIR unavailable (DEBUGCTRL.RWL did not latch); canary rewritten by BIOS/devinit.
  - Rows are raw; no vendor fuse table available to decode row→option names.
