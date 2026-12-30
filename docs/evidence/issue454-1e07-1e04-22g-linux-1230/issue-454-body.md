## Setup

- 2× RTX 2080 Ti, **Chinese VRAM-modded to 22 GB** (memory mod, not factory; 68 SM each). Workstation board, **no PCIe switch** (differs from #240's PEX-switch server mod), NVLink bridge present (NV2).
  - GPU0: `10de:1e07` (NVIDIA reference board, sub `10de:12fa`), VBIOS `90.02.42.00.F9`
  - GPU1: `10de:1e04`, Leadtek sub-vendor, VBIOS `90.02.30.00.B2`
  - Power caps fixed at **245 W / 235 W** (systemd oneshot by PCI address; steady-state full load throttles on SW Power Cap only, no Xid)
- Ubuntu 26.04, UEFI single disk (GRUB/shim), **Secure Boot disabled**, proprietary driver **595.112.07** with GSP firmware running (`nvidia-smi -q` shows GSP Firmware Version), persistence on, `DynamicPowerManagement: 3` (stock).
- v2.3.0-rc7, tx build. Stick generated **on the target machine itself** from the release kit: `make-usbroot.sh --family tu10x --auto-run 10` (badge mode picked the host driver's `gsp_tu10x.bin`), `tx.ini` = only `i_know_what_i_am_doing = 10`. No chain-target pinning needed: default firmware-BootOrder resolution chained back to Ubuntu shim correctly. Board: B550 AORUS ELITE AX, no tweaks, no markers.

## Transaction result (both cards)

loader.log per card: `FEAT_PLM 0xffffff8f → 0xffffffff`, `SS0=0x88888888 / SS1=0x8` selector readback matches expected_unlock, `FACTORY READOUT_1=0x00000000` (full speed), canary intact, `TX-tu10x: FLR skipped (PLM does not survive FLR - unlock ships as-is)`, `tu10x:unlock=true`, gate handed off open; native-GOP console rebuild fine. The `FEAT cluster NOT readable at PL0 (all badf5040)` pre-samples at `0x8203xx/0x8238xx` match what your code already records as the answer for this chip.

In-OS performance fingerprint (cublasGemmEx, CUDA_R_16F inputs + `CUBLAS_COMPUTE_32F`, 3 warmup then timed; both cards):

| card / size | locked | unlocked | gain |
|---|---|---|---|
| GPU0 4096³ | 48.14 TFLOPS | 76.60 | +59% |
| GPU0 8192³ | 63.64 | 94.31 | +48% |
| GPU1 4096³ | (same baseline as GPU0) | 77.45 | — |
| GPU1 8192³ | 63.98 | 93.32 | +46% |

SM clocks up to 1920 MHz under bench, power caps untouched — consistent with your "per-clock ~1.8×" fingerprint on other 2080 Ti reports.

## The honest negative: INT8-quantized video pipeline sees ~nothing

Production workload: [tela] (community CUDA port of MiniMax-H3 for sm_75) serving `fl2va-turbo8` with `--quant dit=w4a8` (INT4 weights / INT8 activations) + `--quant vae-video-dec=int8`, 1312×736, 121 frames, fixed seed, same request before/after:

- locked session: **220.1 s** client wall
- unlocked session: **216.5 s** server wall (DiT 192.3 s + VAE decode 21.6 s + encode 2.2 s) → **+1.6%**
- output .mp4 **byte-identical** (`sha256 3f946595aa7f640e…`) → zero behavioral/quality change.

This matches your control tests (INT8/DP4A were never clamped, FP16acc unchanged): the big diffusion gains in the wild come from FP16 pipelines. A w4a8/INT8 chain on a 2080 Ti 22G never touches the half-rate FP32-accum path — and on 22 GB modded cards INT8 is the only way the big DiT fits (BF16 ≈ 24 GB won't), so on this exact card+model combo the unlock is real, verified, and **end-to-end almost pointless**. Posting this because "works + gains 0 on quantized chain" data points seem scarcer than success reports. Remaining value for us is on FP16 side-workloads (TTS etc.), which do benefit.

Not tested here: warm-reboot persistence of the unlock, TPC-unlock arms (not exercised), ssdiag (Linux-only host).

RTD3 footnote: `options nvidia NVreg_DynamicPowerManagement=0x00` in `/etc/modprobe.d` had **no effect** on this box (nvidia loads early from the initramfs; needs `update-initramfs -u`). With stock RTD3=3 + persistence on, the unlock survived a 2 h session including idle periods — but we did not stress D3 transitions.

## Question: headless replay via one-shot BootNext (created from the OS, not by the tool)

This host is headless (no keyboard, nobody to hit F12). Flow we used:

```
efibootmgr -c -d /dev/sda -p 1 -L nvuu-stick -l '\EFI\BOOT\BOOTX64.EFI'
efibootmgr -n <id>      # BootNext: one-shot
reboot                  # from the running OS, fully remote
```

The firmware ran the stick exactly once, the app wrote loader.log, chained back to Ubuntu via normal BootOrder, BootNext self-consumed. We keep the entry at the tail of BootOrder so a future re-unlock is just `efibootmgr -n <id> && reboot` — no physical presence ever, nothing persistent touched by the tool itself (the NVRAM entry is created by the OS admin, not by the loader).

Does that square with your "never write NVRAM / no standing boot entries" discipline, or do you explicitly advise against this pattern for unattended servers? Is there a replay pattern you'd recommend for headless boxes instead? Happy to help write a short headless-operations docs section if useful.

---

## 中文小结（同一数据）

- 双 2080 Ti 22G 国产改显存卡（工作站，无 PEX 交换芯片；参考板 + 丽台 VBIOS），Ubuntu 26.04 / 595.112.07 / GSP 开 / SB 关，B550 AORUS ELITE AX，v2.3.0-rc7 全默认零 marker 一次通过，两张卡 `unlock=true`，`READOUT_1=0`。
- 解锁真实：cublas FP16(FP32acc) 4096³ 48.1→76.6、8192³ 63.6→94.3 TFLOPS（功耗墙 245/235W 不动，与你们的每时钟 ~1.8× 指纹一致）。
- 但生产视频链（MiniMax-H3 FL2VA，dit=w4a8 INT8 + VAE int8，同 seed A/B）端到端仅 **+1.6%，产物逐字节一致**——INT8 路径本来就不在钳制范围内；22G 改卡跑大 DiT 又只有 INT8 量化装得下，所以这套卡+模型组合上解锁「成立但端到端无感」，FP16 副业（TTS 等）才吃到。
- 无头机复放方案：目标机自己写盘（badge 模式）+ 系统内 `efibootmgr` 一次性 BootNext + 远程 reboot，全程无人到场；想听维护者意见：这是否算 supported，还是你们对无人值守机器有更推荐的复放方式。
