# GTX 1080 Ti (GP102 `10de:1b06`): 28 to 30 SM, volatile, done entirely from Windows

Captured 2027-01-02 on one EVGA GTX 1080 Ti SC2 Hybrid. Follows the GTX 1060 3GB report in
[pascal-gp106-gp107-0102](../pascal-gp106-gp107-0102/README.md), merged as #653.

> 中文摘要：GTX 1080 Ti（GP102 `10de:1b06`）易失开核成功，28 → 30 SM，3584 → 3840 shaders，TMU 224 → 240，ROP 仍为 88。
> 仅置 `EN_SW_OVERRIDE=1` 时 `OPT_TPC_DISABLE` 写入被忽略；加入 @84634E1A607A 提出的 Row 0/1 掉电重感应后写入生效，八个影子均恢复原值。
> 全程在 Windows 11 内完成（NVIDIA 560.94 驱动未修改，不重启，不用 Linux）。满载校验 30 个 SM、858,240 块、零错误。
> Time Spy 显卡分 10294 → 10598（默认频率，+3.0%）；30 SM 超频后 10921。复位或重启即恢复原厂。

## Result

| | Stock | Unlocked |
|---|---|---|
| SM | 28/30 | **30/30** |
| Shaders / TMUs / ROPs in GPU-Z | 3584 / 224 / 88 | **3840 / 240 / 88** |
| `OPT_TPC_DISABLE` `0x21354` | `0x21` | `0x0` |
| `STATUS_OPT_TPC_GPC0..5` `0x21c38..` | `1 1 0 0 0 0` | `0 0 0 0 0 0` |
| `EN_SW_OVERRIDE` `0x21040` | 0 | 1 |
| `FUSECTRL` `0x21000` | `0xc0040000` | `0xc0040000` |
| Row 0/1 shadows `211f8 21218 21324 21434 2163c 21640 21644 21648` | `1 1 4 1 1 1 1 1` | `1 1 4 1 1 1 1 1` |

The cut is one TPC each in GPC0 and GPC1, both GPCs already running, with every `DEFECTIVE` and `_CP` word at 0.
Stock scan: [`fuse-scan-stock.txt`](fuse-scan-stock.txt).

![GPU-Z side by side: 3840 shaders at 30 SM on the left, 3584 at 28 SM on the right](gpuz-1b06-30-vs-28sm.png)

*Same card, same session. The left window was opened at 30 SM and kept open after switching back to 28 SM.*

## GPC map

Drawn by `build_pascal_tpc_matrix` in `tools/diag-unlock.py` from the logged register values ([`gpc-map.txt`](gpc-map.txt)).

```text
28 SM (stock)
        TPC0  TPC1  TPC2  TPC3  TPC4   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC1  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC2  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  total: 28/30 TPC active = 28/30 SM (GP102: 6 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)

30 SM (unlocked)
        TPC0  TPC1  TPC2  TPC3  TPC4   active
  GPC0  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC2  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  total: 30/30 TPC active = 30/30 SM (GP102: 6 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)
```

ROPs and L2 do not change, because on Pascal they belong to the memory partitions. This card has 11 of 12 memory channels populated.

## An early card still needs the zero-sense

`OPT_FT_REV` is `0xa0` here, the same as the GTX 1070 in [gp104-1b81](../gp104-1b81/README.md) and the lowest value reported so far.
The discussion in #630 suggested that only later revisions have the override lock. This card does not fit that:

| Attempt | `EN_SW_OVERRIDE` | `OPT_TPC_DISABLE` after writing 0 |
|---|---|---|
| `EN_SW_OVERRIDE = 1` alone | 1 | `0x21`, **ignored** |
| Row 0/1 zero-sense, then `EN_SW_OVERRIDE = 1` | 1 | `0x0`, **accepted** |

Pascal cards where the plain override was ignored and the zero-sense worked, as of 2027-01-02:

| Card | SM | `OPT_FT_REV` | Source |
|---|---|---|---|
| GTX 1060 3GB `1c02` | 9 to 10 | `0x100` | [#653](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/653) |
| GTX 1080 Ti SC2 Hybrid `1b06` | 28 to 30 | `0xa0` | this report |
| GTX 1080 Ti K\|NGP\|N `1b06` | 28 to 30 | not posted | comments in [#578](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/578) |
| GTX 1070 `1b81`, later revision | 15 to 20, a whole GPC | `0x120` | comments in [#630](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/630) |

The Quadro P4000 in #630 has only been tested with the plain override so far.

## Method, all inside Windows

Log of every run: [`windows-runs.txt`](windows-runs.txt).

1. Disable the GPU and its HDMI audio function in Windows, and wait until Windows reports the GPU as disabled.
2. Reset it through the slot (secondary bus reset) and restore its PCI settings.
3. Run DEVINIT on the PMU by hand, following nouveau's `gm200_devinit_post`, 9290 register steps, all inside the PMU block.
4. Enable the GPU again. NVIDIA's driver takes over the already started card, unmodified.

The check values for the patched script were captured the same way, with no Linux and no driver involved. A refused script leaves them in
PMU DMEM and only costs another reset. Three captures and a stock start took about 10 seconds. On the GTX 1060 3GB this gave exactly the
same values as the Linux method in #653.

| Item | This card, VBIOS `86.02.39.40.92` |
|---|---|
| DEVINIT container, entry stub, trailer | `0x840b..0xcc55`, `0x8433`, `0xcc25` |
| Unused `0x71` space for the patch | `0xc5e7..0xc64b`, `0x85ed..0x860b` |
| Check values in PMU DMEM | `0x4b0`, `0x4d0` |
| PMU mailbox `0x10a040`: accepted / refused | `0x40007007` / `0x7000` |

The patch writes the same sequence as in #653: `FUSECTRL = 0x04000000`, `0x04000003`, 5 ms, `0`, 5 ms, `EN_SW_OVERRIDE = 1`,
`OPT_TPC_DISABLE = 0`, then the eight shadows back to stock.

> **`FUSECTRL` command 2 burns fuses permanently and is one bit away from command 3.** The finished image is decoded again and refused if any
> other `FUSECTRL` value is present. Nothing was written to flash or OTP.

## Correctness and compute speed

- **Full load at 30 SM:** 858,240 blocks in 40 s across all 30 SMs, 0 wrong ([`full-load-30sm.txt`](full-load-30sm.txt)). Short repeats
  after later switches were clean too. This check ran at about 80 W, so it is not a heavy thermal test.
- **Benchmark,** alternating 30, 28, 30, 28 SM at stock clocks ([`bench-windows.txt`](bench-windows.txt)):

| Test | 28 SM, two runs | 30 SM, two runs | Change |
|---|---|---|---|
| FP32 multiply-add, GFLOPS | 13624, 13480 | 14459, 14577 | **+7.1%** |
| FP64 multiply-add, GFLOPS | 427.9, 427.9 | 458.4, 458.3 | **+7.1%** |
| 32-bit integer, GIOPS | 6294, 6292 | 6654, 6650 | **+5.7%** |
| Memory copy (control), GB/s | 342.5, 342.5 | 341.9, 342.2 | -0.1% |

Two more SMs on top of 28 is +7.1% at equal clocks.

## 3DMark Time Spy

Table of all runs, including the failed ones: [`timespy-results.txt`](timespy-results.txt).

| Setup | Graphics score | Overall | Typical core clock | Graphics vs stock |
|---|---|---|---|---|
| 28 SM, stock clocks | 10294 | 10599 | 1949 MHz | |
| 30 SM, stock clocks | 10598 | 10900 | 1949 MHz | **+3.0%** |
| 30 SM, stock clocks, repeated after a PC restart | 10596 | 10882 | 1949 MHz | +2.9% |
| 30 SM, core +75, memory +400 | 10921 | 11152 | 1987 MHz | +6.1% |

| 28 SM, stock | 30 SM, stock | 30 SM, overclocked |
|---|---|---|
| ![Time Spy 10599](timespy-28sm-stock.png) | ![Time Spy 10900](timespy-30sm-stock.png) | ![Time Spy 11152](timespy-30sm-oc.png) |

The gain in graphics is smaller than in compute because ROPs, L2 and memory are unchanged. There is no overclocked 28 SM run, so the last
row does not show how much of its gain comes from the unlock.

**Overclocking limits at 30 SM:** two runs with memory at about +500 (1501 MHz in GPU-Z) and the core peaking at 2050 MHz failed, and so did
core +125 with memory +400. Both stock-clock runs and core +75 with memory +400 passed. The failures do not separate the core from the
memory.

The owner reports these limits for the card. They come from the owner's own overclocking and are not in the logs:

| Cores | Highest stable core clock | Power limit |
|---|---|---|
| 28 SM | 2088 MHz | not stated |
| 30 SM | 1987 to 2000 MHz | 300 W |

Since 300 W did not raise the limit at 30 SM, the two extra TPCs may clock slightly lower than the rest. In pure compute, 30 SM at
2000 MHz is still about 2.6% ahead of 28 SM at 2088 MHz.

## Problems seen, useful for anyone building this into a tool

- **Never reset the GPU while its driver is attached.** Windows Audio was using the HDMI audio function, so Windows refused to disable it.
  The first version of the script then reset the card anyway. The driver logged `nvlddmkm` 153 errors and the remote desktop session dropped.
  The script now refuses to reset unless the GPU reports problem code 22 (disabled), and pauses `Audiosrv` for a few seconds if needed.
- **A hung driver can block the disable step.** After an overclocking hang at 30 SM, disabling the GPU took about 2.5 minutes. The reset and
  the unlock then worked, but Windows had lost its console session and the monitor stayed dark until the PC was restarted.
- **The bus reset worked on an AMD X570 root port** with no hot-plug support. The script refuses to run if hot-plug is active on the slot.

## System

| Item | Value |
|---|---|
| Card | EVGA GTX 1080 Ti SC2 Hybrid, SUBSYS `3842:6598`, VBIOS `86.02.39.40.92`, `PMC_BOOT_0 = 0x132000a1` |
| Revision fuses | `OPT_FT_REV 0xa0`, `OPT_CP_REV 0x81`, `OPT_SUBREVISION 0` |
| Platform | ASUS ROG STRIX X570-F GAMING, Ryzen 9 5900X |
| OS / driver | Windows 11 26200, NVIDIA 560.94 |
| Tools | `ssdiag` 0.9.16 for the scan, custom scripts for the unlock (not included), register access through the `ThrottleStop.sys` transport from `tools/ssdiag` |

## Limits

- One card was tested, and the lock fuse itself was not read.
- No long stability test was run. Time Spy is the only graphics workload tried.
- The change is volatile as done here. Every PC restart brings back 28 SM. The GTX 1070 report in #630 describes `romOverride` driver
  settings that reapply the patch at every Windows start. That was not tried on this card.

## Files and redaction

| File | Content |
|---|---|
| [`windows-runs.txt`](windows-runs.txt) | Tool log of every run, including the failed step |
| [`gpc-map.txt`](gpc-map.txt) | GPC map at 28 and 30 SM |
| [`fuse-scan-stock.txt`](fuse-scan-stock.txt) | Stock fuse reads |
| [`full-load-30sm.txt`](full-load-30sm.txt) | Full-load check and shadow values at 30 SM |
| [`bench-windows.txt`](bench-windows.txt) | Compute benchmark |
| [`timespy-results.txt`](timespy-results.txt) | Scores and clocks of all Time Spy runs |
| [`gpuz-1b06-30-vs-28sm.png`](gpuz-1b06-30-vs-28sm.png) | GPU-Z at 30 and 28 SM |
| [`timespy-28sm-stock.png`](timespy-28sm-stock.png), [`timespy-30sm-stock.png`](timespy-30sm-stock.png), [`timespy-30sm-oc.png`](timespy-30sm-oc.png) | Time Spy result windows |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | Checksums |

The screenshots are cropped to the relevant windows. Host names, addresses and the PnP instance suffix are removed, and the original
`.3dmark-result` files are not included because they contain full system details. No VBIOS image, check value or PMU memory dump is included.

The owner ran Time Spy, chose the overclock and took the screenshots. An AI coding assistant (Claude Code) ran the unlock and the compute
tests on the owner's PC at their direction, wrote the scripts and drafted this report.
