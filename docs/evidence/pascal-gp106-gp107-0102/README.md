# Pascal: GTX 1060 3GB core override attempt (locked), plus P600 and GTX 1080 fuse scans

Captured 2027-01-02 on five cards in four machines.

> 中文摘要：在一张 GTX 1060 3GB（GP106 `10de:1c02`，9/10 SM，仅 `GPC0.TPC0` 被切、无缺陷标记）上实测了易失 VBIOS/VDE 方法。
> 补丁镜像通过校验并执行，`EN_SW_OVERRIDE` 读回 1，但 `OPT_TPC_DISABLE` 写 0 仍读回 1，主机直写同样被忽略，SM 数未变。
> 与 GTX 1080 Ti、Quadro P4000 的结果一致，推断 `SW_OVERRIDE_FUSE` 已烧（未直接读取该熔丝）。
> 另附两张 Quadro P600（GP107，整组 GPC1 关闭）和两张 GTX 1080（GP104，满配）的只读熔丝扫描。

## Result

| Card | Die | SM | What is off | Defect / `_CP` marks | Override tried |
|---|---|---|---|---|---|
| GTX 1060 3GB `10de:1c02` | GP106 | 9/10 | `GPC0.TPC0` | none / none | **yes, ignored by the card** |
| Quadro P600 `10de:1cb2`, card A | GP107 | 3/6 | all of GPC1 | none / GPC and TPC set, PES clear | no |
| Quadro P600 `10de:1cb2`, card B | GP107 | 3/6 | all of GPC1 | same as card A | no |
| GTX 1080 `10de:1b80`, card A | GP104 | 20/20 | nothing | none / none | no |
| GTX 1080 `10de:1b80`, card B | GP104 | 20/20 | nothing | none / none | no |

Known `OPT_*` override attempts on Pascal so far:

| Card | `EN_SW_OVERRIDE` set | `OPT_*` writes | Source |
|---|---|---|---|
| GTX 1070 `1b81` | yes | **accepted** | [gp104-1b81](../gp104-1b81/README.md) |
| GTX 1080 Ti `1b06` | yes | ignored | comment in [#578](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/578) |
| Quadro P4000 `1bb1` | yes | ignored | [#630](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/630) (open when this was written) |
| GTX 1060 3GB `1c02` | yes | ignored | this report |

## GTX 1060 3GB: what was written and read back

Full log: [`gp106-1c02-volatile-run.txt`](gp106-1c02-volatile-run.txt).

| Register | Before | Written | By | Read back |
|---|---|---|---|---|
| `EN_SW_OVERRIDE` `0x21040` | 0 | 1 | DEVINIT script | **1** |
| `OPT_TPC_DISABLE` `0x21354` | 1 | 0 | DEVINIT script | 1 |
| `OPT_TPC_DISABLE` `0x21354` | 1 | 0 | host, with `EN_SW_OVERRIDE = 1` | 1 |
| `OPT_OPENGL_EN` `0x21200` | 0 | 1 | host, with `EN_SW_OVERRIDE = 1` | 0 |

- The write permission was open: `OPT_PRIV_LEVEL_MASK` `0x217fc = 0xff`. No write returned a `badf` value.
- `STATUS_OPT_TPC_GPC0` stayed 1 and `GPC0_FS` stayed `0x00040004`, so the driver started with 9 SM.
- The host write came well after `EN_SW_OVERRIDE` was latched, so this is not a back-to-back write race in the script.
- With the patched image loaded, a `%smid` CUDA check saw 9 of 9 SMs in six runs with no wrong lanes.

**Observed:** the register values above. **Inferred:** `SW_OVERRIDE_FUSE` is blown on this card. That fuse was not read.
**Unknown:** whether the disabled TPC works, because it was never switched on.

### Method

Same approach as [pascal-gp104-methods.md](../../pascal-gp104-methods.md), with a 256 KiB image passed through the driver's
volatile `vbios` registry key. Nothing was written to flash or OTP, and `XVE GPU_RESET` was not used.

1. Start the stock card after a reset.
2. Load the stock script with a spoiled trailer, to find where the PMU keeps the computed check values.
3. Load the patched script with the stock trailer, and capture the new check values.
4. Load the patched script with those values.

The patch is one extra `CALL` in the entry stub at `0x85e1`, replacing the no-op `CALL 0xca63`, and two `WR32` plus `STOP` in
the unused `0x71` padding at `0xcc4c`. Image 0's checksum is repaired at `0x273`.

### Notes for other Pascal work

- **The DEVINIT container is at the same place as on `gp104-1b81`:** `0x85b9..0xd2ad`, entry stub `0x85e1`, 48-byte trailer at
  `0xd27d`. VBIOS here is `86.06.3C.00.EE`. All three trailer slots are distinct.
- **The trailer is checked before the script runs.** A refused image failed in 0.04 to 0.08 s with
  `RmInitAdapter failed! (0x31:0xffff:2780)`, `PTOP_SCRATCH1 = 0` and `EN_SW_OVERRIDE = 0`. #630 reports the same on the P4000,
  while the GTX 1070 ran its payload first. A refused image therefore cannot tell you whether a card is locked.
- **Check values were at PMU DMEM `0x4c0` and `0x4e0`.** Searching for the stock trailer values after step 2 finds them without
  assuming an offset. The offsets differ between the cards reported so far. `0x4c0` matched the first stock slot. The log does
  not record which of the other two slots `0x4e0` matched, and the final image used that value for both.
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
- **`OPT_TPC_DISABLE` looks packed by 3 bits per GPC on GP107.** It reads `0x38` while only GPC1 is off
  (`STATUS_OPT_TPC_GPC0 = 0`, `STATUS_OPT_TPC_GPC1 = 0x7`). A 5-bit slot would put two of those bits in GPC0.
  `build_pascal_tpc_matrix` in `tools/diag-unlock.py` uses a 5-bit slot for `OPT_TPC_DEFECTIVE` on GP107, and its test expects
  that. If `DEFECTIVE` is packed like `DISABLE`, a marked TPC would be shown in the wrong place. `DEFECTIVE` was 0 on both cards, so
  this is not confirmed, and the tool is not changed here.

## Systems

| Card | Platform | OS / driver | SUBSYS | VBIOS | Tool |
|---|---|---|---|---|---|
| GTX 1060 3GB, scan | ASUS PRIME B365M-A, Xeon E-2224 | Windows 11 22631, 531.30 | `19da:4438` | `86.06.3C.00.EE` | `ssdiag` 0.9.16 `--raw-io` |
| GTX 1060 3GB, override | same | Ubuntu 24.04, kernel 6.8.0-163, proprietary 580.196.11 | same | same | custom script, not included |
| Quadro P600 A | Dell PowerEdge R7515 | Windows Server 2025 26100, 581.80 | `1028:11bd` | `86.07.3B.00.51` | `ssdiag` 0.9.16 `--raw-io` |
| Quadro P600 B | Dell Storage NX3230 | Windows Server 2025 26100, 572.60 | `1028:11bd` | `86.07.3B.00.51` | `ssdiag` 0.9.16 `--raw-io` |
| GTX 1080 A, B | MouseComputer Z170-S01 | Ubuntu 20.04.3, 570.133.20 | `1462:3366` | `86.04.17.00.24`, `86.04.60.00.59` | read-only `resource0` mapping of pages `0x0` and `0x21000` |

No new errors were logged on any machine: no new warnings or errors in the Windows System log during the scans, and no Xid on
Linux. The GTX 1060 was returned to stock and is running normally in Windows.

## Limits

- One GTX 1060 3GB was tested. Other GP106 cards may differ.
- Writability was not tested on the P600s or the GTX 1080s.
- No stress test was run.

## Files and redaction

| File | Content |
|---|---|
| [`gp106-1c02-volatile-run.txt`](gp106-1c02-volatile-run.txt) | Log of the override run |
| [`light-scans.txt`](light-scans.txt) | Raw fuse reads of all five cards |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | Checksums |

Removed: host names, addresses, PnP instance suffixes, and from the run log a network driver line, two timer values and an `ssh`
status line. No VBIOS image, trailer value or PMU memory dump is included.

An AI coding assistant (Claude Code) ran the scans and the override run on the contributor's machines at their direction, wrote the
scripts and drafted this report. The register values are taken from the original tool output.
