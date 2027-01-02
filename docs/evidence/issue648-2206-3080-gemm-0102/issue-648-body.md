### Tool version

- `nv-uefi-unlocker v2.3.0-rc8`, TX build; source checkout commit `ab026a5e2e06f22f589b29679d7cb2837c2c118e`.
- Benchmark: repository `tools/bench/bench_v2.py` from the same checkout.
- PyTorch `2.11.0+cu128`, CUDA runtime `12.8`; NVIDIA driver `621.47`.

### GPU and platform

- **GPU:** NVIDIA GeForce RTX 3080 10GB, GA102, PCI ID `10de:2206`, BDF `0000:07:00.0`; VBIOS `94.02.42.40.3b`.
- **CPU / motherboard / BIOS:** AMD Ryzen 5 3600X; ASUS TUF B450M-PLUS GAMING; BIOS `4622` (2024-09-28).
- **OS / driver:** Windows 10 Pro, build `19045`; NVIDIA driver `621.47`.
- **Boot:** FAT32 USB, UEFI boot, manual Enter confirmation. Windows registry indicated Secure Boot off; loader preflight logged CSM present. ReBAR and display topology were not recorded. Hardware modifications were not reported.

### Procedure

1. Booted Windows normally without selecting the EFI USB and ran the stock benchmark (`BENCH_TAG=stock`).
2. Rebooted from the FAT32 EFI USB, pressed Enter, allowed the loader to chainload Windows, and ran the same benchmark (`BENCH_TAG=unlock`).
3. Both runs used the same machine, GPU, Windows installation, driver and script settings: `N=4096`, 400 measured iterations and 3 warmups per precision. No TPC/SM unlock settings were used.

### EFI execution result

The `loader.log` from the USB boot records `SS0=0x88888888`, `SS1=0x8`, selectors verified after FLR and after GOP rebuild, and `FINAL: transaction complete, all DMA released, bridge BME restored`. Handoff reported `ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`; the loader chainloaded Windows.

### In-OS verification

Windows started and PyTorch detected the RTX 3080 with CUDA available. All four GEMM precision runs completed with `ok=True`. No separate in-OS register readback (`ssdiag`) was collected.

### Raw evidence

The full two benchmark outputs are included below. Key EFI readback lines are excerpted from the local `E:\loader.log`; the full loader log can be supplied separately if needed.

<details>
<summary>Stock benchmark output</summary>

```text
TAG=stock
at=2027-01-01 22:34:32
torch=2.11.0+cu128 cuda=12.8
dev=NVIDIA GeForce RTX 3080 cc=8.6 vram=9GB
N=4096 iters=400 warmup=3
fp16: median=2.45ms FP=56.11 TFLOPS clock_med=1815/1950MHz power_med=114/224W relerr=0.0005 ok=True
bf16: median=2.41ms FP=57.02 TFLOPS clock_med=1830/1965MHz power_med=183/208W relerr=0.0037 ok=True
tf32: median=4.88ms FP=28.19 TFLOPS clock_med=1792/1935MHz power_med=225/240W relerr=0.0139 ok=True
fp32: median=7.32ms FP=18.78 TFLOPS clock_med=1515/1935MHz power_med=238/240W relerr=0.0000 ok=True
BENCH_DONE stock
```

</details>

<details>
<summary>USB-boot benchmark output</summary>

```text
TAG=unlock
at=2027-01-01 22:39:05
torch=2.11.0+cu128 cuda=12.8
dev=NVIDIA GeForce RTX 3080 cc=8.6 vram=9GB
N=4096 iters=400 warmup=3
fp16: median=1.51ms FP=90.93 TFLOPS clock_med=1680/1725MHz power_med=115/188W relerr=0.0005 ok=True
bf16: median=1.49ms FP=92.29 TFLOPS clock_med=1560/1965MHz power_med=191/193W relerr=0.0037 ok=True
tf32: median=3.00ms FP=45.79 TFLOPS clock_med=1515/1965MHz power_med=204/242W relerr=0.0139 ok=True
fp32: median=7.32ms FP=18.78 TFLOPS clock_med=1500/1935MHz power_med=238/240W relerr=0.0000 ok=True
BENCH_DONE unlock
```

</details>

EFI excerpt:

```text
CONFIRM: Enter pressed, proceeding
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
POST-FLR: verified (selectors survive AON)
POST-GOP: unlock intact after the console rebuild
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
```

### Performance comparison

| Precision | Stock TFLOPS | USB-boot TFLOPS | Change | Median time, stock → USB boot |
| --- | ---: | ---: | ---: | ---: |
| FP16 | 56.11 | 90.93 | +62.06% | 2.45 → 1.51 ms |
| BF16 | 57.02 | 92.29 | +61.86% | 2.41 → 1.49 ms |
| TF32 | 28.19 | 45.79 | +62.43% | 4.88 → 3.00 ms |
| FP32 control | 18.78 | 18.78 | 0.00% | 7.32 → 7.32 ms |

The three Tensor-oriented GEMM paths improved by about 62%, while the FP32 control was unchanged. Each table value comes from one boot/session per state; the script uses a 400-iteration median. Clock and power samples are present in the raw output, but clock/power limits and user tuning settings were not independently controlled or documented.

### Limitations and related reports

- This adds a Windows 10 Pro / ASUS TUF B450M-PLUS system and a matched stock-versus-USB-boot A/B for all four precisions. Related reports include [#470](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/470) (same GPU PCI ID, different Windows 11 system and focus on experimental TPC writes) and [#346](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/346) (dual RTX 3080 Windows report with unlocked-state throughput).
- No TPC/SM count increase is claimed; this report measures Tensor GEMM throughput only. GPU-Z shader-count changes, games, other applications, sleep/resume and long-duration stability were not tested here.
- The EFI log excerpt and PyTorch throughput show a successful pre-OS transaction followed by CUDA work in Windows; no separate Windows register readback was performed.
