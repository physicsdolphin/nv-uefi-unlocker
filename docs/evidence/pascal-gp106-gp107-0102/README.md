# Pascal: GTX 1060 3GB raised from 9 to 10 SM in Linux and Windows (volatile), plus P600 and GTX 1080 fuse scans

Captured 2027-01-02 on five cards in four machines.

> 中文摘要：GTX 1060 3GB（GP106 `10de:1c02`）易失开核成功，9 → 10 SM。
> 第一次只置 `EN_SW_OVERRIDE=1`，`OPT_TPC_DISABLE` 写入被忽略；按 #653 中 @84634E1A607A 的建议，在熔丝宏掉电时重感应 Row 0/1 后写入生效。
> `OPT_TPC_DISABLE=0`、`GPC0_FS=0x00040005`，八个 Row 0/1 影子均恢复原值；满载校验 10 个 SM 全部参与、零错误。
> Windows 11 下使用未修改的 NVIDIA 531.30 驱动同样为 10 SM，GPU-Z 显示 1280 shaders / 80 TMUs。复位或断电即恢复原厂状态。另附两张 Quadro P600 和两张 GTX 1080 的只读熔丝扫描。

## Result

| Card | Die | Stock SM | What is off | Defect / `_CP` marks | Override |
|---|---|---|---|---|---|
| GTX 1060 3GB `10de:1c02` | GP106 | 9/10 | `GPC0.TPC0` | none / none | **10/10 SM after a Row 0/1 zero-sense** |
| Quadro P600 `10de:1cb2`, card A | GP107 | 3/6 | all of GPC1 | none / GPC and TPC set, PES clear | not tried |
| Quadro P600 `10de:1cb2`, card B | GP107 | 3/6 | all of GPC1 | same as card A | not tried |
| GTX 1080 `10de:1b80`, card A | GP104 | 20/20 | nothing | none / none | not needed |
| GTX 1080 `10de:1b80`, card B | GP104 | 20/20 | nothing | none / none | not needed |

`OPT_*` override attempts on Pascal reported so far:

| Card | `EN_SW_OVERRIDE` alone | With Row 0/1 zero-sense | Source |
|---|---|---|---|
| GTX 1060 3GB `1c02` | ignored | **accepted** | this report |
| GTX 1070 `1b81` | see source | accepted | [comment in #653](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/653), [gp104-1b81](../gp104-1b81/README.md) |
| GTX 1080 Ti `1b06` | ignored | not reported | comment in [#578](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/578) |
| Quadro P4000 `1bb1` | ignored | not reported | [#630](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/630) (open when this was written) |

An earlier version of this report called the GTX 1060 3GB locked. That was wrong: only the first method had been tried.

## GTX 1060 3GB: what was written and read back

### Run 1, `EN_SW_OVERRIDE` alone: ignored

Log: [`gp106-1c02-run1-ensw-only.txt`](gp106-1c02-run1-ensw-only.txt).

| Register | Before | Written | By | Read back |
|---|---|---|---|---|
| `EN_SW_OVERRIDE` `0x21040` | 0 | 1 | DEVINIT script | 1 |
| `OPT_TPC_DISABLE` `0x21354` | 1 | 0 | DEVINIT script | 1, ignored |
| `OPT_TPC_DISABLE` `0x21354` | 1 | 0 | host, override on | 1, ignored |
| `OPT_OPENGL_EN` `0x21200` | 0 | 1 | host, override on | 0, ignored |

`OPT_PRIV_LEVEL_MASK` `0x217fc` was `0xff`, so the write permission was open.

### Run 2, with the Row 0/1 zero-sense: accepted

Log: [`gp106-1c02-run2-zero-sense.txt`](gp106-1c02-run2-zero-sense.txt). The sequence was suggested by @84634E1A607A, who measured it on
GP104. All of it ran in the DEVINIT script, before the stock script enumerates the GPU, so one start was enough:

1. `FUSECTRL` `0x21000 = 0x04000000` (`PD_CTRL`, fuse block powered down)
2. `FUSECTRL = 0x04000003` (`PD_CTRL` and `CMD = SENSE_CTRL`), then a 5 ms delay
3. `FUSECTRL = 0`, then a 5 ms delay
4. `EN_SW_OVERRIDE = 1`
5. `OPT_TPC_DISABLE = 0`
6. Write the eight Row 0/1 shadows back to the values read from the stock card
7. Stock DEVINIT script

| Register | Stock | After the run |
|---|---|---|
| `EN_SW_OVERRIDE` `0x21040` | 0 | 1 |
| `OPT_TPC_DISABLE` `0x21354` | 1 | **0** |
| `STATUS_OPT_TPC_GPC0` `0x21c38` | 1 | **0** |
| `GPC0_FS` `0x502608` | `0x00040004` | **`0x00040005`** |
| `FUSECTRL` `0x21000` | `0xc0040000` | `0xc0040000` |
| `0x211f8` `0x21218` `0x21324` `0x21434` | `1 1 4 1` | `1 1 4 1` |
| `0x2163c` `0x21640` `0x21644` `0x21648` | `1 1 1 1` | `1 1 1 1` |

> **`FUSECTRL` command 2 burns fuses permanently, and it is one bit away from command 3.** The script used here decodes the finished
> image again and refuses to continue if any `FUSECTRL` value other than the three above is present. `FUSEWDATA`, `FUSEADDR` and
> `FUSETIME_PGM*` were never written.

### Correctness and speed

| Test | Stock, 9 SM | Unlocked, 10 SM |
|---|---|---|
| `%smid` coverage check, Linux, six runs | 9 of 9 SM, no wrong lanes | 10 of 10 SM, no wrong lanes |
| Full-load check, Linux | 167,616 blocks in 25 s, 0 wrong | 2,192,640 blocks in 300 s, 0 wrong, up to 82 C |
| Full-load check, Windows | not run | 301,440 blocks in 40 s, 0 wrong |
| Speed, same 25 s test, Linux | 2146 GFLOPS | 2349 GFLOPS (+9.5%) |

Every block in the full-load check computes the same chaotic FP32 and integer sequence, so a single wrong bit changes the result.
No Xid was logged. **Not tested:** graphics workloads and stability beyond these runs.

### Without changing the driver, and in Windows

The `vbios` registry key is not needed. Running DEVINIT on the PMU by hand, following nouveau's `gm200_devinit_post`, with the same
patched image leaves the GPU started with the override active, and NVIDIA's driver then uses it as it is:

- **Linux:** bus reset, PMU upload and run (9397 register steps, all in the PMU block), then `modprobe nvidia` with no options: 10 SM.
- **Windows 11, driver 531.30:** disable the GPU in Windows, reset it through the slot, restore its PCI settings, run the same steps,
  enable it again. It took 7 seconds with no PC restart. Log: [`gp106-1c02-run3-windows.txt`](gp106-1c02-run3-windows.txt).
- **The bus reset is required.** Without it the PMU skipped the script, even with `PTOP_SCRATCH1` bit 1 cleared first.

GPU-Z 2.68.0 in Windows after the switch, showing 1280 shaders and 80 TMUs (1152 and 72 on a stock GTX 1060 3GB):

![GPU-Z showing a GTX 1060 3GB with 1280 shaders](gpuz-1c02-10sm-windows.png)

### Benchmark in Windows

Windows 11, stock 531.30 driver, switched between 9 and 10 SM and back to even out temperature. Going from 9 to 10 SM is
+11.1% at equal clocks. Clocks were not fixed, so single results can land slightly above or below. Memory speed is the control.
Log: [`gp106-1c02-bench-windows.txt`](gp106-1c02-bench-windows.txt).

| Test | 9 SM, two runs | 10 SM, two runs | Change |
|---|---|---|---|
| FP32 multiply-add, GFLOPS | 4251, 4223 | 4692, 4657 | **+10.3%** |
| 32-bit integer, GIOPS | 2038, 2025 | 2235, 2235 | **+10.0%** |
| FP64 multiply-add, GFLOPS | 132.3, 132.3 | 149.1, 146.0 | **+11.5%** |
| Memory copy (control), GB/s | 138.8, 138.9 | 139.5, 139.5 | **+0.5%** |

`nvidia-smi` reported a constant 1506 MHz in all runs. The FP32 rates are too high for that, so the real clock was higher and is not known.

### Core map from `ssdiag`

`ssdiag` 0.9.16 on the same card in both states. Log: [`gp106-1c02-ssdiag-9-vs-10sm.txt`](gp106-1c02-ssdiag-9-vs-10sm.txt).

```text
9 SM (stock)
        TPC0  TPC1  TPC2  TPC3  TPC4   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  total: 9/10 TPC active = 9/10 SM (GP106: 2 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)

10 SM
        TPC0  TPC1  TPC2  TPC3  TPC4   active
  GPC0  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  total: 10/10 TPC active = 10/10 SM (GP106: 2 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)
```

Of 697 fuse block words compared, these differ:

```text
  0x00021040 EN_SW_OVERRIDE                      stock 0x00000000   10 SM 0x00000001
  0x00021354 OPT_TPC_DISABLE                     stock 0x00000001   10 SM 0x00000000
  0x00021c38 STATUS_OPT_TPC_GPC(0)               stock 0x00000001   10 SM 0x00000000
```

The change is volatile. A bus reset returned the card to stock (`OPT_TPC_DISABLE = 1`, 9 SM), and it has to be repeated after every PC
restart.

### Method

Runs 1 and 2 used the approach in [pascal-gp104-methods.md](../../pascal-gp104-methods.md): a 256 KiB image passed through the driver's volatile
`vbios` registry key. Nothing was written to flash or OTP, and `XVE GPU_RESET` was not used. Each run started the stock card, then a
stock script with a spoiled trailer to locate the computed check values, then the patched script with the stock trailer to capture new
ones, then the patched script with those values.

The patch replaces the no-op calls in the entry stub at `0x85e1` and uses the `0x71` padding at `0xcc4c..0xcca3` and, in run 2,
`0x879b..0x87b9`. Image 0's checksum is repaired at `0x273`.

### Notes for other Pascal work

- **The DEVINIT container is at the same place as on `gp104-1b81`:** `0x85b9..0xd2ad`, entry stub `0x85e1`, 48-byte trailer at
  `0xd27d`. VBIOS here is `86.06.3C.00.EE`. All three trailer slots are distinct.
- **The trailer is checked before the script runs.** A refused image failed in 0.04 to 0.08 s with
  `RmInitAdapter failed! (0x31:0xffff:2780)`, `PTOP_SCRATCH1 = 0` and `EN_SW_OVERRIDE = 0`. #630 reports the same on the P4000,
  while the GTX 1070 ran its payload first. A refused image therefore says nothing about whether overrides work.
- **Check values were at PMU DMEM `0x4c0` and `0x4e0`.** Searching for the stock trailer values finds them without assuming an offset.
  `0x4c0` matched the first stock slot. The log does not record which of the other two slots `0x4e0` matched, and the final images used
  that value for both.
- **The Linux kernel's own bus reset was enough**, with no custom `SW_RESET` sequence: remove the HDMI audio function, write `bus`
  to the GPU's `reset_method`, then `1` to `reset`. Afterwards `PTOP_SCRATCH1 = 0`, `ENUM_GPC = 0` and the overrides were gone.
  This was the PC's only GPU, started by the firmware, with no framebuffer console attached.

## Quadro P600 and GTX 1080 scans

Raw values: [`light-scans.txt`](light-scans.txt). These were fuse-block reads only, on cards in normal use.

- **Both P600s read identically** in all 12 registers. They share SUBSYS `1028:11bd` and VBIOS `86.07.3B.00.51`, so they may be
  from the same batch.
- **The P600 cut looks like the GTX 1070's:** a whole GPC off, no defect mark, `_CP` set for the GPC and its TPCs. On the 1070
  that GPC turned out to have bad GPCCS memory ([details](../../pascal-gp104-gpc2-defect.md)). `_CP` is not proof of a fault.
- **Both GTX 1080s are full dies** with every `DISABLE`, `_CP` and `DEFECTIVE` word at 0, which makes them a clean reference.
- **`OPT_TPC_DISABLE` is packed by 3 bits per GPC on GP107.** It reads `0x38` while only GPC1 is off
  (`STATUS_OPT_TPC_GPC0 = 0`, `STATUS_OPT_TPC_GPC1 = 0x7`). `build_pascal_tpc_matrix` in `tools/diag-unlock.py` uses a fixed 5-bit
  slot for `OPT_TPC_DEFECTIVE`, which @84634E1A607A confirmed is wrong for GP107 from the register header. The tool is not changed here.
- The same comment notes that the GP107 header does not list `FUSECTRL.PD_CTRL`, so the zero-sense sequence should not be assumed to
  apply to the P600.

## Systems

| Card | Platform | OS / driver | SUBSYS | VBIOS | Tool |
|---|---|---|---|---|---|
| GTX 1060 3GB, scan | ASUS PRIME B365M-A, Xeon E-2224 | Windows 11 22631, 531.30 | `19da:4438` | `86.06.3C.00.EE` | `ssdiag` 0.9.16 `--raw-io` |
| GTX 1060 3GB, runs 1 and 2 | same | Ubuntu 24.04, kernel 6.8.0-163, proprietary 580.196.11 | same | same | custom scripts, not included |
| GTX 1060 3GB, run 3 | same | Windows 11 22631, 531.30 | same | same | custom script with the `ThrottleStop.sys` transport from `tools/ssdiag` |
| Quadro P600 A | Dell PowerEdge R7515 | Windows Server 2025 26100, 581.80 | `1028:11bd` | `86.07.3B.00.51` | `ssdiag` 0.9.16 `--raw-io` |
| Quadro P600 B | Dell Storage NX3230 | Windows Server 2025 26100, 572.60 | `1028:11bd` | `86.07.3B.00.51` | `ssdiag` 0.9.16 `--raw-io` |
| GTX 1080 A, B | MouseComputer Z170-S01 | Ubuntu 20.04.3, 570.133.20 | `1462:3366` | `86.04.17.00.24`, `86.04.60.00.59` | read-only `resource0` mapping of pages `0x0` and `0x21000` |

No new warnings or errors appeared in the Windows System log during the scans, and no Xid on Linux.

## Limits

- One GTX 1060 3GB was tested. Other GP106 cards may differ, and another card's disabled TPC may be faulty.
- The lock fuse itself was not read.
- Overrides were not tried on the P600s or the GTX 1080s.

## Files and redaction

| File | Content |
|---|---|
| [`gp106-1c02-run1-ensw-only.txt`](gp106-1c02-run1-ensw-only.txt) | Log of run 1. Its "LOCKED" lines are the script's wording at the time |
| [`gp106-1c02-run2-zero-sense.txt`](gp106-1c02-run2-zero-sense.txt) | Log of run 2, including the correctness tests and the stock comparison |
| [`gp106-1c02-run3-windows.txt`](gp106-1c02-run3-windows.txt) | Log of the Windows run and its full-load check |
| [`gp106-1c02-bench-windows.txt`](gp106-1c02-bench-windows.txt) | Windows benchmark, 9 and 10 SM |
| [`gp106-1c02-ssdiag-9-vs-10sm.txt`](gp106-1c02-ssdiag-9-vs-10sm.txt) | `ssdiag` core map, 9 and 10 SM |
| [`gpuz-1c02-10sm-windows.png`](gpuz-1c02-10sm-windows.png) | GPU-Z window capture |
| [`light-scans.txt`](light-scans.txt) | Raw fuse reads of all five cards |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | Checksums |

Removed: host names, addresses, PnP instance suffixes, and from run 1 a network driver line, two timer values and an `ssh` status line, and from
runs 2 and 3 unrelated command output.
No VBIOS image, trailer value or PMU memory dump is included.

An AI coding assistant (Claude Code) ran the scans and override runs on the contributor's machines at their direction, wrote the
scripts and drafted this report. The register values are taken from the original tool output.
