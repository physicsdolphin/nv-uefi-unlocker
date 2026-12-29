# Fleet TPC cut / defect-mark tally (read-only)

Running tally of which TPCs are switched off on a mixed fleet, and whether each cut carries a
factory defect mark. **No unlock was run on any of these cards.**

> 中文摘要：混合机群的 TPC 切口与缺陷标记统计（未做任何解锁）。目前 25 台机器 35 张卡。
> **注意：对一台 RTX 3080 12GB（卡 14）运行 `diag-unlock.py` 默认只读全量扫描的同一秒，GPU 报
> Xid 62 + 154（需要复位）；原因未定位。** 之后改用只读熔丝区的 light 扫描，未再出现错误。

> **Warning: the default "read-only" full scan is not risk-free on a live GPU.** On card 14 (RTX 3080 12GB, driver
> 580.142, desktop session only) the kernel logged `Xid 62` and `Xid 154 ... GPU Reset Required` in the same second
> the full `diag-unlock.py` scan started; there was no earlier Xid in that 19-week boot. The host then did not come
> back from a remote reboot in more than 20 minutes; it still needed a manual power cycle when this was written, so whether
> the card recovered is not known yet. The cause is not known. No Xid was seen after the full scan on the
> other machines where the driver log could be read. See [Light scan](#light-scan).

Full per-card core, fuse and L2 maps: [MAPS.md](MAPS.md).

## Tally

Last updated 2026-12-29. 35 cards, 25 machines. Rows are generated from the logs in this folder.

| # | GPU | Die | Active SM | `[REC]` | `[OFF]` | `[DEF]` | Tensor rate limit | L2 slices |
|---|---|---|---|---|---|---|---|---|
| 1 | RTX 5000 Ada Laptop `10de:2730` | AD103 | 76/80 | GPC0.TPC0 | 0 | **GPC3.TPC0** | none | 8 LTC, all 4/4 |
| 2 | RTX 6000 Ada `10de:26b1` | AD102 | 142/144 | GPC0.TPC0 | 0 | 0 | none | 12 LTC, all 4/4 |
| 3 | RTX 6000 Ada `10de:26b1` | AD102 | 142/144 | GPC0.TPC0 | 0 | 0 | none | 12 LTC, all 4/4 |
| 4 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | 0 | **GPC0.TPC0** | fused | 12 LTC, all 4/4 |
| 5 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | 0 | **GPC0.TPC3** | fused | 12 LTC, all 4/4 |
| 6 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | 0 | **GPC0.TPC4** | fused | 12 LTC, all 4/4 |
| 7 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | 0 | **GPC0.TPC2** | fused | 12 LTC, all 4/4 |
| 8 | RTX 5080 `10de:2c02` | GB203 | 84/84 | 0 | 0 | not readable | fused | 8 LTC, all 4/4 |
| 9 | RTX 5080 `10de:2c02` | GB203 | 84/84 | 0 | 0 | not readable | fused | 8 LTC, all 4/4 |
| 10 | RTX 4070 Ti SUPER `10de:2705` | AD103 | 66/80 | GPC2.TPC0 | GPC0.TPC0, GPC1.TPC0, all of GPC3 | 0 | fused | 8 LTC, all 3/4 |
| 11 | RTX 4070 Ti SUPER `10de:2705` | AD103 | 66/80 | GPC2.TPC0 | GPC0.TPC0, GPC1.TPC0, all of GPC3 | 0 | fused | 8 LTC, all 3/4 |
| 12 | RTX 5070 Ti `10de:2c05` | GB203 | 70/84 | 0 | GPC0.TPC0, all of GPC2 | not readable | fused | 8 LTC, all 3/4 |
| 13 | RTX 4060 Ti 16GB `10de:2805` | AD106 | 34/36 | GPC0.TPC0 | 0 | 0 | fused | 4 LTC, all 4/4 |
| 14 | RTX 3080 12GB `10de:220a` | GA102 | 70/84 | 0 | GPC0.TPC0 | **all of GPC1** | fused | 12 LTC, all 4/4 |
| 15 | RTX PRO 6000 Blackwell Max-Q `10de:2bb4` | GB202 | 188/192 | 0 | GPC2.TPC7, GPC8.TPC6 | not readable | none | 12 LTC, all 4/4 |
| 16 | RTX PRO 6000 Blackwell Max-Q `10de:2bb4` | GB202 | 188/192 | 0 | GPC0.TPC0, GPC1.TPC0 | not readable | none | 12 LTC, all 4/4 |
| 17 | RTX PRO 6000 Blackwell Max-Q `10de:2bb4` | GB202 | 188/192 | 0 | GPC0.TPC0, GPC1.TPC0 | not readable | none | 12 LTC, all 4/4 |
| 18 | RTX PRO 6000 Blackwell Max-Q `10de:2bb4` | GB202 | 188/192 | 0 | GPC0.TPC0, GPC1.TPC0 | not readable | none | 12 LTC, all 4/4 |
| 19 | RTX 4070 Ti `10de:2782` | AD104 | 60/60 | 0 | 0 | 0 | fused | 6 LTC, all 4/4 |
| 20 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | GPC0.TPC0 | 0 | fused | 12 LTC, all 4/4 |
| 21 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | GPC0.TPC0 | 0 | fused | 12 LTC, all 4/4 |
| 22 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | GPC0.TPC0 | 0 | fused | 12 LTC, all 4/4 |
| 23 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | GPC0.TPC0 | 0 | fused | 12 LTC, all 4/4 |
| 24 | RTX 2080 SUPER `10de:1e81` | TU104 | 48/48 | 0 | 0 | 0 | fused | 8 LTC, all 4/4 |
| 25 | RTX 2080 SUPER `10de:1e81` | TU104 | 48/48 | 0 | 0 | 0 | fused | 8 LTC, all 4/4 |
| 26 | RTX 6000 Ada `10de:26b1` | AD102 | 142/144 | GPC0.TPC0 | 0 | 0 | none | 12 LTC, all 4/4 |
| 27 | RTX 6000 Ada `10de:26b1` | AD102 | 142/144 | GPC0.TPC0 | 0 | 0 | none | 12 LTC, all 4/4 |
| 28 | RTX 3060 12GB (GA104) `10de:2487` | GA104 | 28/48 | 0 | all of GPC0, all of GPC1, GPC2.TPC0, GPC3.TPC0 | 0 | fused | 6 LTC, all 3/4 |
| 29 | RTX 4070 Ti SUPER `10de:2705` | AD103 | 66/80 | GPC0.TPC0 | all of GPC3 | **GPC2.TPC1, GPC2.TPC4** | fused | 8 LTC, all 3/4 |
| 30 | RTX 4070 Ti SUPER `10de:2705` | AD103 | 66/80 | GPC0.TPC0 | 0 | **all of GPC5** | fused | 8 LTC, all 3/4 |
| 31 | RTX 4070 Ti `10de:2782` | AD104 | 60/60 | 0 | 0 | 0 | fused | 6 LTC, all 4/4 |
| 32 | RTX PRO 5000 Blackwell `10de:2bb3` | GB202 | 110/192 | 0 | 41 TPCs, see map | not readable | none | 12 LTC, all 4/4 |
| 33 | RTX PRO 6000 Blackwell Max-Q `10de:2bb4` | GB202 | 188/192 | 0 | GPC0.TPC0, GPC1.TPC2 | not readable | none | 12 LTC, all 4/4 |
| 34 | RTX 4070 Ti `10de:2782` | AD104 | 60/60 | 0 | 0 | 0 | fused | 6 LTC, all 4/4 |
| 35 | RTX 3090 `10de:2204` | GA102 | 82/84 | 0 | 0 | **GPC2.TPC0** | fused | 12 LTC, all 4/4 |

| By model | Cards | Cards with a TPC defect mark |
|---|---|---|
| RTX 5000 Ada Laptop | 1 | 1 of 1 |
| RTX 6000 Ada | 4 | 0 of 4 |
| RTX 3090 | 9 | 5 of 9 |
| RTX 5080 | 2 | not readable |
| RTX 4070 Ti SUPER | 4 | 2 of 4 |
| RTX 5070 Ti | 1 | not readable |
| RTX 4060 Ti 16GB | 1 | 0 of 1 |
| RTX 3080 12GB | 1 | 1 of 1 |
| RTX PRO 6000 Blackwell Max-Q | 5 | not readable |
| RTX 4070 Ti | 3 | 0 of 3 |
| RTX 2080 SUPER | 2 | 0 of 2 |
| RTX 3060 12GB (GA104) | 1 | 0 of 1 |
| RTX PRO 5000 Blackwell | 1 | not readable |
| **Total** | **35** | **9 of 26 readable** |

"Fused" means the fused rate readout is non-zero (`READOUT_1 0x823818`; `0x409668` on Turing) with no SS override armed.
On Blackwell the DEFECTIVE and DISABLE_CP words read `0xbadf5040`, so `[OFF]` there comes from `STATUS` alone and could be
an OPT cut, a RECONF cut or a defect.

## Machines

| # | Platform | OS / driver | SUBSYS | VBIOS | Tool |
|---|---|---|---|---|---|
| 1 | Dell Precision 5680, i7-13700H | Windows 11 25H2 26200.8875, 616.92, Legacy | `0C111028` | `95.03.2a.00.49` | ssdiag 0.9.12 (release `v2.3.0-rc-ampere-diag`) |
| 2, 3 | ASUS Pro WS W790E-SAGE SE, Xeon w5-3435X | Ubuntu 22.04.5, 555.58.02, GSP | `16A110DE` | `95.02.59.00.09` | `diag-unlock.py` at `70bea33` |
| 4, 5 | ASUS PRIME Z490-A, i9-10900K | Ubuntu 20.04.6, 570.133.07, GSP | `161319DA` | `94.02.26.40.81` | same, patched (see below) |
| 6, 7 | ASUS PRIME Z490-A, i9-10900K | Ubuntu 20.04.3, 570.158.01, GSP | `161319DA` | `94.02.26.40.81` | same, patched (see below) |
| 8 | MSI PRO B760-VC, i5-13400F | Ubuntu 22.04.4, 595.71.05, GSP | `41961458` | `98.03.6C.00.68` | `diag-unlock.py` at `70bea33` |
| 9 | MouseComputer Z790-S01, i5-13400F | Ubuntu 22.04.5, 595.58.03, GSP | `41961458` | `98.03.6C.00.68` | `diag-unlock.py` at `70bea33` |
| 10 | MouseComputer B550M-P4, Ryzen 7 5700X | Ubuntu 24.04.4, 580.159.03, GSP | `471019DA` | `95.03.45.00.9F` | `diag-unlock.py` at `70bea33` |
| 11 | MouseComputer B550M-P4, Ryzen 7 5700X | Ubuntu 24.04.1, 595.84, GSP | `471019DA` | `95.03.45.00.9F` | `diag-unlock.py` at `70bea33` |
| 12 | MouseComputer Z390-S01, i7-8700K | Windows 10 22H2 19045.2965, 581.80, Legacy | `89F41043` | `98.03.3b.c0.61` | ssdiag 0.9.12 |
| 13 | MouseComputer HL-B660, i5-12400F | Windows 11 26H2 26300.10251, 610.88, Legacy | `51741462` | `95.06.25.40.23` | ssdiag 0.9.12 |
| 14 | MouseComputer Z370M-S01, i7-8700K | Ubuntu 22.04.4, 580.142 | `220A1569` | `94.02.85.00.73` | `diag-unlock.py` full, patched |
| 15, 16, 17, 18 | ASRock WRX90 WS EVO, Threadripper PRO 9995WX | Ubuntu 24.04.4, 590.48.01 | `204C10DE` | `98.02.6A.00.03` | `diag-unlock.py` full, patched |
| 19 | ASUS PRIME H270-PLUS, i7-7700 | Ubuntu 22.04.2, 560.35.03 | `88A31043` | `95.04.31.00.7E` | `diag-unlock.py` full, patched |
| 20, 21 | Gigabyte TRX40 AORUS MASTER, Threadripper 3960X | Ubuntu 22.04.5, 575.64.03 | `220410B0` | `94.02.42.00.A7` | `diag-unlock.py` full, patched |
| 22, 23 | ASUS PRIME Z490-A, i9-10900K | Ubuntu 20.04.4, 575.57.08 | `161319DA` | `94.02.26.40.81` | `diag-unlock.py` full, patched |
| 24, 25 | ASUS H170-PRO, i7-7700K | Ubuntu 20.04.6, 580.82.09 | `650019DA` | `90.04.7A.00.39` | `diag-unlock.py` full, patched |
| 26, 27 | ASUS Pro WS W790E-SAGE SE, Xeon w5-3435X | Ubuntu 22.04.5, 555.58.02 | `16A110DE` | `95.02.59.00.09` | `diag-unlock.py` light |
| 28 | MouseComputer Z370M-S01, i7-8700 | Ubuntu 24.04.2, 580.126.09 | `153010DE` | `94.04.71.00.87` | `diag-unlock.py` light |
| 29 | MouseComputer Z390-S01, i7-9700K | Ubuntu 20.04.6, 570.148.08 | `896D1043` | `95.03.45.00.C5` | `diag-unlock.py` light |
| 30 | MouseComputer B550M-P4, Ryzen 7 5700X | Ubuntu 22.04.2, 580.196.07 | `10DE1771` | `95.03.45.C0.7A` | `diag-unlock.py` light |
| 31 | ASUS PRIME H270-PLUS, i7-7700 | Ubuntu 22.04.2, 550.163.01 | `51301462` | `95.04.3C.40.ED` | `diag-unlock.py` light |
| 32 | Dell Pro Max Tower T2 FCT2250, Core Ultra 9 285K | Ubuntu 24.04.4, 580.196.07 | `204D10DE` | `98.02.92.00.01` | `diag-unlock.py` light |
| 33 | board not collected | Windows Server 2025 26100, 596.59 | `204C1028` | `98.02.6A.00.04` | ssdiag 0.9.12 `--raw-io`, 49 named reads |
| 34 | board not collected | Windows 11 26300, 610.88 | `13D6196E` | `95.04.3C.80.53` | ssdiag 0.9.12 `--raw-io`, 70 named reads |
| 35 | board not collected | Windows 11 25H2 26200, 617.42 | `40431458` | `94.02.26.88.3C` | ssdiag 0.9.12 `--raw-io`, 84 named reads |

VBIOS and driver versions on the Linux machines come from a separate `nvidia-smi` query.

## Observations

- **RTX 3090:** all nine have exactly one TPC off. On five (cards 4 to 7 and 35) it is marked defective, at five
  different positions in two GPCs. On the other four (cards 20 to 23) it is always `GPC0.TPC0`, with no mark.
- **RTX 4070 Ti SUPER:** all four are 66/80 with one whole GPC off and exactly one `[REC]`, but there are three layouts.
  Two cards have no TPC defect mark and two do, one of them across a whole GPC.
- **RTX 3080 12GB:** the whole disabled GPC is marked defective.
- **`GPC0.TPC0` as an unmarked `[REC]`** is the only cut on all four RTX 6000 Ada cards and on the RTX 4060 Ti 16GB.
- **RTX 4070 Ti, RTX 5080, RTX 2080 SUPER:** full die, nothing cut.
- **L2 defect candidates:** on cards 10 and 11 the `L2_DEF_FBP` row flags LTC5 slice 3 and LTC7 slice 1, and both are
  slices that `LTS_L2SLICE` shows as off.
- **L2 from fuses:** on every Ampere and Ada full scan here, the `0x822900+4*FBP` mask gives the same per-LTC slice count
  as the live LTC registers, so the light scan can use the fuse word.

## Limits

- Small samples, and many same-model cards share SUBSYS and VBIOS, so they may be from the same batch.
- No defect mark is not proof that a TPC is healthy. No recovery, performance, stress or CUDA checks were run.
- Card 1's `GPC3.TPC0` is also cut by `OPT` (`OPT=1, RECONF=0`), which OVR cannot cancel.
- Card 3 reads `0x0000001f` at `0x821258`, slot 6 of the `L2_DEF_FBP` row. AD102 has FBP 0..5 and all 12 LTCs
  read 4/4, so this is unexplained, not an L2 defect.
- Card 14's values were read during the scan in which its GPU faulted. Its fuse words look consistent (70/84 SM is the
  retail configuration), but its live-register rows should not be relied on.

## Tool problems found

`tools/diag-unlock.py` at `70bea33` cannot finish a full run on consumer RTX 30 cards:

1. `report()` calls `_goldilocks_verdict_ga10x` (and `_goldilocks_verdict` for GA100), but neither is defined,
   so it raises `NameError` before the TPC matrix and never reaches the next card.
2. `int.bit_count()` needs Python 3.10. Ubuntu 20.04 ships 3.8.
3. The full scan coincided with the `Xid 62` described at the top.

"Patched" means the first call was replaced with a printed "skipped" line and `x.bit_count()` with `bin(x).count('1')`.

## Light scan

The light scanner is the patched script with two more changes: `resource0` is opened and mapped read-only, so a write is
impossible, and reads outside `0x0`, `0x22400-0x2247f` and `0x820000-0x824fff` return a placeholder without touching the
GPU. It skips the GR, falcon, GSP, SEC2, LTC and PCIe blocks. Replayed offline against four full scans it gave the same
core maps. Run on seven cards in six machines it logged no new Xid, including on GPUs under load. On Windows,
`ssdiag --raw-io --read-offset ...` was used in the same way on cards 33 to 35.

## Adding a card

1. Prefer the light scan, or `ssdiag --raw-io` with fuse offsets on Windows. Avoid the full scan on a GPU that is in use.
2. On a shared machine do **not** use `--force-diag`: it stops services, kills GPU processes and unbinds the driver.
3. Check for a new Xid straight after each card and stop if there is one.
4. Remove `DISK:`/`PART:` rows, the `PDI` value, PnP instance suffixes and any host or user names.

## Files

| Log | Cards |
|---|---|
| `2730-ssdiag-0.9.12-redacted.txt` | 1 (`01:00.0`) |
| `26b1-x2-diag-unlock-redacted.txt` | 2 (`16:00.0`), 3 (`34:00.0`) |
| `2204-x2-a-diag-unlock-redacted.txt` | 4 (`01:00.0`), 5 (`03:00.0`) |
| `2204-x2-b-diag-unlock-redacted.txt` | 6 (`01:00.0`), 7 (`03:00.0`) |
| `2c02-a-diag-unlock-redacted.txt` | 8 (`01:00.0`) |
| `2c02-b-diag-unlock-redacted.txt` | 9 (`01:00.0`) |
| `2705-a-diag-unlock-redacted.txt` | 10 (`05:00.0`) |
| `2705-b-diag-unlock-redacted.txt` | 11 (`05:00.0`) |
| `2c05-ssdiag-0.9.12-redacted.txt` | 12 (`01:00.0`) |
| `2805-ssdiag-0.9.12-redacted.txt` | 13 (`01:00.0`) |
| `220a-full-redacted.txt` | 14 (`01:00.0`) |
| `2bb4-x4-full-redacted.txt` | 15 (`01:00.0`), 16 (`21:00.0`), 17 (`d1:00.0`), 18 (`f1:00.0`) |
| `2782-a-full-redacted.txt` | 19 (`01:00.0`) |
| `2204-x2-c-full-redacted.txt` | 20 (`21:00.0`), 21 (`49:00.0`) |
| `2204-x2-d-full-redacted.txt` | 22 (`01:00.0`), 23 (`02:00.0`) |
| `1e81-x2-full-redacted.txt` | 24 (`01:00.0`), 25 (`05:00.0`) |
| `26b1-x2-b-light-redacted.txt` | 26 (`16:00.0`), 27 (`34:00.0`) |
| `2487-light-redacted.txt` | 28 (`01:00.0`) |
| `2705-c-light-redacted.txt` | 29 (`01:00.0`) |
| `2705-d-light-redacted.txt` | 30 (`05:00.0`) |
| `2782-b-light-redacted.txt` | 31 (`01:00.0`) |
| `2bb3-light-redacted.txt` | 32 (`02:00.0`) |
| `2bb4-raw-io-redacted.txt` | 33 (`02:00.0`) |
| `2782-c-raw-io-redacted.txt` | 34 (`01:00.0`) |
| `2204-e-raw-io-redacted.txt` | 35 (`0b:00.0`) |

`SHA256SUMS.txt` covers the redacted logs.
