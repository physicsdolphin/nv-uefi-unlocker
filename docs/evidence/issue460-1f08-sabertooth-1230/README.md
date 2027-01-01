# Issue #460 — RTX 2060（TU106 `10de:1f08`）/ ASUS Sabertooth 990FX R2.0（AM3+）：rc7 解锁 30→34 SM（2 个健康 OFF 回收）+ fp16 A/B (2026-12-30)

Source: [Issue #460](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/460) (reporter `Dahvikiin`, submitted 2026-12-30T16:00:43Z; archived 2026-12-31)

## Headline

- **Platform**: ASUS GeForce RTX 2060 6GB (TU106 `10de:1f08`, SUBSYS `152719DA`, BDF `01:00.0`, VBIOS `90.06.3c.00.0c`) on **ASUS Sabertooth 990FX R2.0** (BIOS 2901, 2016-05-04, AMD 990FX) + **AMD FX-8320** + 32 GB DDR3; Windows 11 26H2 `26300.10253`; driver `32.0.16.3505` (**635.05**, 2026-12-01), `EnableGpuFirmware=1` (GSP mode); RTD3 `EnableRuntimePowerManagement` absent (driver default allows runtime D3).
- **Tools**: official **v2.3.0-rc7** + `ssdiag 0.9.14`; `i_know_what_i_am_doing = 5`; `tpc_unlock = GPC0.TPC0,GPC1.TPC0`.
- **Result**: EFI transaction green; post-unlock TPC matrix **17/18 TPC = 34/36 SM** (stock 15/18 TPC = 30/36 SM; +2 TPC / +4 SM), GPC0.TPC0 and GPC1.TPC0 healthy `[OFF]` recovered, **GPC2.TPC1 `[DEF]`** retained (`DEFECTIVE=0x2`, `DISABLE_CP=0x2`); 0 fuse/OFF, 0 RECONF, 1 protected DEF. `VERDICT [turing]: UNLOCKED (override values live)`.
- **GPU-Z comment**: ROPs 48→48, Unified Shaders 1920→2176, RT cores 30→34, Tensor cores 240→272, TMUs 120→136.
- **FP16 benchmark** (torch 2.14.1+cu130 / CUDA 13.0, N=4096, 400 iters, 3 warmup):
  - LOCKED: fp16 26.14, bf16 3.68, tf32 6.27, fp32 6.27 TFLOPS
  - UNLOCKED: fp16 39.49, bf16 3.67, tf32 6.31, fp32 6.26
  - UNLOCKED + GPC/TPC (`GPC.TCP` label in body): fp16 **43.21**, bf16 4.05, tf32 6.87, fp32 6.82
  - 60% power limit + unlock: fp16 36.15, bf16 3.58, tf32 5.94, fp32 5.89
- **ReBAR/platform limitation**: BIOS lacks Above 4G / ReBAR options; BAR1 remains 256 MiB; old AM3+ platform. Reporter's DSDT inspection (see body §Limitations) notes AML already has a 64-bit descriptor (`QWordAS(Mem)`, tag `0x8A`) whose placeholder is zero in the binary and depends on firmware patching at boot. This is a reporter observation (not independently verified here) and is noted for Stage C A4G/window research. Report includes two attachment link sets; both sets resolve byte-identically (verified at archive time), only one copy archived.

## Files

| File | Description |
| --- | --- |
| `issue-460-body.md` | Issue body snapshot |
| `comments.md` | Comment snapshot (GPU-Z delta + screenshot) |
| `loader.log` | Successful loader log |
| `loader.rebar-fail.log` | Log where ReBAR arm failed/was skipped |
| `ssdiag.v0.9.14.pre-unlock.txt` | Pre-unlock ssdiag |
| `ssdiag.v0.9.14.post-unlock.txt` | Post-unlock ssdiag |
| `attachment-6f598c1c-ec37-48de-96b8-760399342612.png` | GPU-Z Locked/Unlocked screenshot (1919×1079) |
| `SHA256SUMS.txt` | Archive manifest |
