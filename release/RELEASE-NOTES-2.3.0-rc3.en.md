# v2.3.0-rc3 — pre-release: multi-board ACPI `_CRS` evaluator hardening + L1.5 `_PR3` power-contract gate (`arm_seg+pr3`)

**This is an incremental pre-release on top of v2.3.0-rc2**; GitHub marks it Pre-release, and **the latest stable release remains v2.2.1**. The feature set follows rc1/rc2 (full notes: [`RELEASE-NOTES-2.3.0-rc1.en.md`](RELEASE-NOTES-2.3.0-rc1.en.md) and [`RELEASE-NOTES-2.3.0-rc2.en.md`](RELEASE-NOTES-2.3.0-rc2.en.md)); rc3 adds two groups of changes on top of rc2: (1) multi-board server/laptop ACPI `_CRS` scanner and evaluator hardening (`d827a458`); (2) **L1.5 power-contract gate** for fine-grained ACPI surgery (`acpi_patch_method = arm_seg+pr3`, `a107a3cf`, opt-in; the default remains `full_nop`). Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. Multi-board ACPI `_CRS` scanner/evaluator hardening

- **Scanner**: enlarged `MAX_RAW_CONTAINERS` and coalesced opaque intervals (`BTreeMap` / sorted intervals), removing linear-scan/count bottlenecks on large DSDTs; after a degraded container walk, runs a full lenient recovery pass and merges nested Devices (so declarations after a `Mutex` etc. are no longer lost); fixed `^` prefix resolution in method-local scope, root-bridge `_STA`/`_SEG` filtering (skip absent/disabled roots and non-target segments), and PCI config BDF resolution via `_BBN`/`_ADR` (no longer hardcoded to `00:00.0`).
- **AML evaluator**: filled in the dialect used by real server DSDTs — non-literal OperationRegion bounds (`SANV`, `SANB`/`SANL`, etc.), `While`/`Break`/`Continue`, `Package`/`VarPackage`, `Buffer` writes and `Index`/`DerefOf`/`SizeOf`/`ObjectType`/`CondRefOf`, `ToBuffer`/`ToInteger`/`ToHexString`/`ToDecimalString`/`ToString`/`Mid`/`Concatenate`/`Divide`, method-local `Name`, and zero-/multi-argument Method calls; `Notify`/`Stall`/`Sleep`/`Acquire`/`Release` are parsed and ignored in read-only evaluation. Existing step/loop/package/depth/call-depth caps remain enforced.
- **Read-only host access**: EFI-side `EfiCrsHost` caches 256-byte PCI config snapshots for arbitrary BDFs (`PciRootBridgeIo` preferred, `PciIo` fallback), and permits read-only `OperationRegion(SystemMemory)` reads in firmware-declared MMIO ranges (e.g. server ECAM/PCIe config windows); it never writes memory, config space, or firmware. Shape/RAM/OSYS trust checks and the static-fallback boundary remain; unevaluable shapes such as SystemIO/SMI field writes fail closed to the static template (e.g. the runtime SMI mailbox on R710/R720) without guessing runtime values.
- **Verification**: new synthetic AML regressions plus real server/laptop table-shape tests (`increment_decrement...`, Buffer/While/CondRefOf, region name bounds, `_BBN`/`_STA`/`_SEG`, etc.); `cargo xt --locked` passes.

## 2. L1.5 `_PR3` power-contract gate (`acpi_patch_method = arm_seg+pr3`)

- **Configuration**: `acpi_patch_method = arm_seg+pr3` or `arm_seg+pr3:<SEG>[,<SEG>...]` (a separate `arm_seg = ...` key is also compatible); conflicting combinations such as `full_nop`, or giving a caller list both inline and via the separate key, are rejected. It applies only to the descriptor-free write tiers `all`/`D3`/`GC6`; the default remains `full_nop`.
- **Surgical semantics**: on top of L1 `arm_seg` call-edge surgery, for each selected rule-a `PowerResource._OFF` target it locates the same-scope `_PR3` returning that resource; only when the body is a simple `Return(Package(1){<NameString>})` is it rewritten same-length to `Return(Package(0))+NoOp` (`A4 12 02 00` + `A3` fill, `synth_pr3_gate_edit`) through the existing transaction engine. ACPI-core D3 entry therefore no longer invokes `PowerResource._OFF` implicitly through `_PR3`, while explicit `_EJ0` eject paths and the original `_OFF`/`POFF`/`GC6I` method bodies remain live.
- **Fail-closed**: if a rule-a target has no matching `_PR3`, if a `_PR3` mentions the resource but is not a simple single-element `Return(Package)`, or if one `_PR3` matches multiple rule-a targets, the whole plan is refused with zero writes; a same-scope already-empty `_PR3` is treated as gated, and an empty `_PR3` in another scope does not mask the target. Under `+pr3`, the rule-a `IMPLICIT ENTRY` warning is replaced by a `PR3 GATE` note; the rule-c `GC6I` implicit warning remains (the GC6 contract gate is out of scope).
- **Verification**: `txini` syntax/conflict/tier tests pass; in the Y9000K 19-table gold corpus `\_SB_.PC00.PEG1._PR3` (0x7d28..0x7d30) changes from `A4 12 06 01 50 58 50 5F` to `A4 12 02 00 A3 A3 A3 A3`, adding a 14th edit on top of the 13 L1 call-edge edits; plain `arm_seg` does not touch `_PR3`; the full patch engine read-back verifies; renamed/malformed `_PR3` refusal cases are in `sim/tests/acpi_scan.rs::real_y9000k_arm_seg_pr3_gate`. **Real-hardware effect still requires field ablation**: this tier is experimental and not the default; release preparation performed no hardware writes. Details in `docs/acpi-patch-fine-grained-surgery.md` §7.1 and `docs/tx-ini.md`.

## 3. Summary table of firmware tested and parsed

Offline read-only extraction/parsing/evaluation samples that passed testing (firmware files are not committed or redistributed; "parsed" does not imply a real-hardware unlock or ReBAR deployment validation). Hardware-only facts are marked by their sample/source column.

| Platform / board | Firmware / version | Sample size | Parsing / test result |
|---|---|---|---|
| ASUS Z170-A | BIOS 3802 | DSDT + SSDT-01 | Real-table `_CRS` gold: evaluates 64 GiB @ 128 GiB non-prefetchable high window (Windows `OSYS` overlay) |
| Gigabyte B550I AORUS PRO AX | FHd/FHa (5 DSDT variants) | DSDT | `_CRS` evaluation passes, yielding the QWordMemory high window; rc2 regression |
| Lenovo Y9000K (hybrid) | 19-table dump | DSDT + 18 SSDTs | scan/classify, L1 call-graph; L1.5 `arm_seg+pr3` gold (13 call-edge edits + 14th `_PR3` edit) |
| ASUS ROG Strix G614JV | 19-table dump | DSDT + 18 SSDTs | scan/classify, patch idempotence, explicit hot-switch bypass warning regression |
| ASUS PRIME Z890-P WIFI / TUF GAMING Z890-PLUS WIFI | BIOS 3410 | 108 tables each (DSDT 694,314 B) | Full-table extraction/parse; with synthetic GNVS fill, `_CRS` evaluates a 128 GiB non-prefetchable high window |
| Lenovo RD340 | CLIP readout | 2 tables (DSDT + SSDT) | Extraction + AML parse pass; runtime root Name placeholders audited with synthetic values |
| Lenovo RD452X | BIOS A2253266 | 5 tables | Extraction + AML parse pass; AMI FIX templates audited with synthetic values |
| HUANANZHI X99-F8D PLUS | readout | 5 tables | Extraction + AML parse pass; AMI FIX templates audited with synthetic values |
| Supermicro X10DRG-Q / X10DRG-O | BIOS / readout | 9 tables | Extraction + AML parse pass; shared SpsNvs table merge + FIX template audit |
| ASUS ROG STRIX TRX40-E / Pro WS TRX50-SAGE / ROG STRIX X399-E | 2601 / 1405 / 1602 | 10 / 44 / 11 tables | Extraction + DSDT parse pass (4 / 4+8 / 4 roots respectively) |
| Dell PowerEdge R730 / R740 / R7515 | 2.19.0 / 2.24.0 / R7515 | R730 DSDT, R740 9 tables (2 DSDTs), R7515 12 tables | Extraction + DSDT/AML parse pass (R740 24 roots, R7515 4 roots) |
| H3C R4700 G3 / Huawei RH1288 V3 / Inspur NE5260M7 / SA5112M5 / Lenovo HR650X | H3C BIOS / V513+V521 / 06.10.00 / 4.1.21 / orig+8.34+9.05 | 5 / 12 / 28 / 5 / 5 tables | Extraction + AML parse pass (24 / 8 / 296 / 24 / 24 roots) |
| Gigabyte H81M-DS2 F7 / H81M-S2H F2, MSI MAG Z390 Tomahawk / MPG Z390 Gaming Pro Carbon | F7 / F2 / 7B18v1D / 7B17v1D | ACPI scan | Full-table scan/parse pass |
| HUANANZHI X79-6M / X79-8D | 23410 / 23321 | ACPI scan | Full-table scan/parse pass |
| Dell PowerEdge R720 / R710 | R720 readout / R710 6.6.0 | DSDT / EFI image | Firmware unpack + AML parse pass; `_CRS` contains runtime SMI/port field writes, so evaluation falls back to the static template (R720 theoretical 256 GiB high window, SMI-gated; R710 has no high window) |

## 4. Verification and build artifacts

- **Host tests**: `cargo xt --locked` -> **493 passed / 0 failed / 1 ignored** (including the new ACPI `_CRS`, scan, and L1.5 tests).
- **EFI gates**: `cargo efi --locked` (read-only) and `cargo efi-tx --locked` (TX) both **0 warnings**; `check_efi.py` returns 2 (read-only) and 0 (TX) respectively; QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **Assets**:

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc3` | TX gated transaction build (1,453,568 B) | `d356e5901a0493ad972509b58a8b2180c30c188f3a449082f08936a02e334626` |
| `BOOTX64.EFI.readonly.2.3.0-rc3` | Read-only negative-control build (628,224 B) | `60f93fabeebda799f3f45802b1093785ecf3ac0285fa3d0a770af103a7587e8f` |
| `nv-uefi-unlocker-v2.3.0-rc3.zip` | Maker bundle (8 members, includes `EFI/BOOT/BOOTX64.EFI`; 1,576,663 B) | `0008db56dd6de766f1f892f23c2f21bbfe93d2632854cd5086f37d7952417e03` |
| `SHA256SUMS.2.3.0-rc3` | Checksums for the three assets above (283 B) | `e0b9c481952b208308388dfe17e33aa3475077b7be1223196d2ec44afa1b59a4` |

Only the loader changed in rc3; **the rc1 tool assets are unchanged** (`ssdiag-x86_64-windows-0.8.31.exe`, `falcgen` 0.3.3, `pe-sbat` 0.1.0, Secure Boot certificate scripts) and remain available on the v2.3.0-rc1 release page. The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and passes `sha256sum -c SHA256SUMS.txt` after extraction.

## 5. Usage and boundaries

- **Upgrade**: replace only the USB stick's `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.3.0-rc3`, or use the same file from `nv-uefi-unlocker-v2.3.0-rc3.zip`; rc1/rc2 asset/booter/GSP/payload configurations remain valid. Secure Boot must re-sign the new EFI.
- **L1.5 opt-in**: when desired, set `acpi_patch = D3` (or `all`/`GC6`) + `acpi_patch_method = arm_seg+pr3` (optionally with `:<SEG>[,<SEG>...]` caller list) in `tx.ini`; the default `full_nop` is unchanged. Machines with no implicit `_PR3` entry are refused fail-closed and should use plain `arm_seg`. **Real-hardware effect awaits ablation and is not claimed as verified default behavior**; the rule-c `GC6I` implicit entry remains out of scope for this tier.
- **Rollback**: switch back to `BOOTX64.EFI.2.3.0-rc2`; `_CRS` evaluation/scanning is read-only and writes neither firmware nor NVRAM; Stage B writes and ACPI write tiers remain under the original transaction discipline (verify-all-before-write / read-back / rollback); after a STOP or fault, never retry in the same session.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
