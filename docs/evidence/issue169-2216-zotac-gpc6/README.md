# ZOTAC RTX 3080 10GB LHR (`10de:2216`, SUBSYS `362419DA`): whole-GPC6 disable + 8 defect-free TPC cuts (issue #169)

Source: [issue #169 comment](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169#issuecomment-8208978134),
2026-12-30. Captured read-only with `ssdiag 0.8.24 --fuse-window` (from release `v2.2.1`; no writes performed).

## Why this sample is notable

Compared to the lower-GPC cut pattern reported in #421 (`GPC0` whole-GPC disable + `GPC5.TPC3 DEF+CP`) and #368 (`GPC0 OFF`, `GPC1.TPC0 OFF`, `GPC2.TPC0 OFF`), this `10de:2216` unit has a **high-side whole-GPC disable on `GPC6`**:

- `OPT_GPC_DISABLE` (`0x00820350`) = `0x00000040` (bit 6 = `GPC6`)
- `OPT_GPC_DEFECTIVE` (`0x008205c4`) = `0x00000000` (no GPC defect bit set)
- `GPC0` `STATUS=0x00000001` (`TPC0`), `GPC1` `STATUS=0x00000001` (`TPC0`), `GPC2..GPC5` `STATUS=0x00000000`, `GPC6` `STATUS=0x0000003f` (`TPC0..TPC5`)
- **Total:** `8` TPC(s) fused off across 3 GPCs (`34/42` active = `68` SM / `8,704` CUDA), with **no defect bit set** on any of them.
- `SECURE_FUSE_RESENSE_DIS` (`0x00821058`) = `0x00000001` (same wall as #404 / #421).

## Configuration

| Field | Value |
|---|---|
| GPU | ZOTAC GeForce RTX 3080 10GB LHR (`10de:2216`, SUBSYS `362419DA`, `PMC_BOOT_0=0xb72000a1`) |
| VBIOS | `94.02.71.80.9d` |
| Driver | `32.0.16.1742` (`617.42`, LEGACY mode) |
| Platform | Intel Xeon Platinum 8151 / ASRockRack EPC621D6U-2T16R / BIOS `P2.30` (08/05/2019) |
| OS | Windows 11 24H2 build `26100.33650` (`TESTSIGNING`, Secure Boot OFF, HVCI clear) |
| Link / BAR1 | `Gen3 x16` (platform max) / `256 MiB` (supports up to `16 GiB`) |
| SS state | `SS0=0x63540131`, `SS1=0x00000005` (`NOT_UNLOCKED`, cold stock) |
| LTC | `LTCNT=10` (`LTC[0..9]` 4/4 slices, `LTC[10..11]` floorswept) |
| `--fuse-window` | `5397/6144 nonzero; badf buckets: priv=4837 undecoded=0 floorswept=0 other=11` |

## Redaction & Raw Files

| File | Lines | Bytes | SHA-256 |
|---|---:|---:|---|
| [`ssdiag-0.8.24-fuse-window-redacted.txt`](ssdiag-0.8.24-fuse-window-redacted.txt) | 3061 | 243595 | `c406743841491cbb461116fe7fe77618d51bf339d6894e43c11b9d0cf5ea75f6` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 1 | — | — |

Redactions applied to `ssdiag-0.8.24-fuse-window-redacted.txt`:
- Removed `DISK:` / `PART:` inventory lines (volume labels / partition layout).
- Redacted RAM DIMM part numbers (`(Micron [REDACTED])`).
- No `--fuserows` / raw PDI dump is included.

Encoding note: the raw evidence file is a mixed-encoding artifact as received. It starts
with two UTF-8 replacement-character sequences (`ef bf bd ef bf bd`), followed by a
UTF-16LE body and a trailing stray `0x0a` byte; Git therefore treats it as binary. The
SHA-256 in the table above and in `SHA256SUMS.txt` is over the exact archived bytes
(unchanged). To read it, strip the 6-byte prefix and the final byte, then decode the
remainder as UTF-16LE.
