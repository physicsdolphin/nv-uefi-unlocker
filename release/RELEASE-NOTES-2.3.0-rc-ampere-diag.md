# v2.3.0-rc-ampere-diag — GA102 / GA10x experimental TPC resense + OVR probe (diagnostic pre-release; NOT rc6)

**This is a one-off diagnostic pre-release for issue #169 and issue #368. It is
NOT rc6 and NOT a normal release.** The latest stable release remains v2.2.1.
It ships the GA102/GA10x experimental TPC route and the GA10x OVR probe so the
two RTX 30-series testers can test without building from source. The product is
expected to fail on GA102 if the OPT_SECURE plane rejects heavy-secure writes
and host resense is blocked; this round is a bounded, fully volatile measurement.

Source base: main @ `db80bb26` (GA102 resense loader + ssdiag 0.9.12 GA10x OVR
probe + Turing WDATA probe) with workspace version stamped
`2.3.0-rc-ampere-diag`.

## 1. What is in this build

- **GA102 loader TPC arm**: 7 GPC x 6 TPC = 42 TPC / 84 SM die table, explicit
  `tpc_unlock` / `tpc_lock` only (auto modes and `gpc_unlock` refuse with zero
  writes on GA102).
  - Readback order: if the payload's direct `0x820760=0` already landed,
    loader verifies `STATUS` and succeeds (41->41 or 35->35 active TPC);
    otherwise if `SECURE_FUSE_RESENSE_DISABLE` (`0x821058`) still reads 1,
    returns `ResenseBlocked` with zero host sense / zero target writes;
    only when it reads 0 does the host run `DEBUGCTRL` bit5 + `FUSE_CTRL=3`
    Row-0/1 sense, restore the 960 shadows, and verify `DISABLE_SW_OVERRIDE`
    (`0x820084`, DSOV). DSOV still nonzero -> `ResenseNoEffect`, zero target
    writes. DSOV=0 -> write `EN_SW_OVERRIDE=1` + target `OPT_TPC_GPCx_DISABLE`
    and verify `STATUS` readback.
  - New `TPC-EDIT: GA10X-RESENSE ...` and POST-FLR 7-GPC / `OPTB_D0/D8/DC/E0`
    / `0x821058` survival readbacks.
- **GA10x OVR probe (`ssdiag 0.9.12`)**: `--ovr-race` accepts GA10x (die
  `0xb7x`) only with explicit `--gpc N --ovr-mask M`; mask must be a nonzero
  6-bit subset of `OPT_DISABLE` with no DEF/CP/CTRL overlap. Before any driver
  trigger it writes target/drop OVR, verifies OVR readback, and reads
  `STATUS`; unchanged masked STATUS restores OVR and exits
  `RESULT=PROBE-OK` without touching the driver; if STATUS follows OVR the
  measured statuses seed the normal timed sandwich. Linux twin
  (`tools/diag-unlock.py`) has the same planning/probe logic.
- **Also included from main since rc5**: ssdiag 0.9.6-0.9.12 (Hopper GH100
  read-only mapping, 0.9.9-0.9.11 Blackwell GB20x stride/dense-slot/die-table
  fixes, Ada high-GPC map), Turing opt-in `\tx-wdata-probe.txt` digital-only
  `OPT_SECURE_FUSE_WDATA_WR_SECURE` (`0x2148c`) shadow probe (never
  `FUSE_WDATA` / `CMD_WRITE` / OTP), and associated docs/evidence updates.
- **Payload**: GA102 six-write custom payload, 64,000 bytes, volatile shadows
  only:
  `0x00823804=0xffffffff` (FEAT_PLM), `0x008200d8=0xffffffff` (RECONFIG_PLM),
  `0x008200d0=0xffffffff` (TPC floorsweep PLM), `0x008200e0=0xffffffff`
  (DEBUGCTRL_PLM), `0x00821058=0x0` (heavy-secure resense-gate clear probe),
  `0x00820760=0x0` (heavy-secure GPC0.TPC0 OPT target probe). The six-write
  grammar is field-proven on GA106; the exact custom operand chain is
  simulation-validated only (`UNPROVEN` in its manifest).
  No `FUSE_WDATA`, no `CMD_WRITE`, no OTP; a cold power cycle restores stock.

## 2. Release assets

| Asset | Description | Size | SHA-256 |
|---|---|---|---|
| `BOOTX64.EFI.2.3.0-rc-ampere-diag` | TX build, banner `nv-uefi-unlocker v2.3.0-rc-ampere-diag` | 1,665,536 B | `ebdc7bcacf2f78cd91fd3b9b0331c977410f2fc21dddb1ae0a20bf1d4a231763` |
| `ssdiag-x86_64-windows-0.9.12.exe` | Windows diagnostic with GA10x OVR probe | 916,992 B | `2de4295620d1a6f208f6566b07f9bc256f888e2a81d45ee239effecea57be1f` |
| `v67-ga102-four-plm.bin` | GA102 six-write payload (loader filename must be exact) | 64,000 B | `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8` |
| `v67-ga102-four-plm.bin.manifest.txt` | Payload manifest / preconditions | 1,241 B | `8fc3dd74c98ab616003750f791802a6cacd676cc3629675a4a368752f8dfe6a6` |
| `SHA256SUMS.2.3.0-rc-ampere-diag` | Checksums for the four assets above | 389 B | `96949d09574e96bfb78bbd0d44c62224d9d8184af687ac644c6dae9ff35b6e6e` |

The payload can also be regenerated from the public repo with falcgen:

```bash
cargo build --release --manifest-path tools/falcgen/Cargo.toml
tools/falcgen/target/release/falcgen.exe synth \
  --family ga102 --gate six \
  --writes 0x00823804=0xffffffff,0x008200d8=0xffffffff,0x008200d0=0xffffffff,0x008200e0=0xffffffff,0x00821058=0x0,0x00820760=0x0 \
  --out v67-ga102-four-plm.bin
```

## 3. Shared test for issue #169 (RTX 3080 Ti `10de:2208`) and issue #368 (RTX 3080 10GB `10de:2206`)

Both cards are GA102 die `0xb72`; both show `OPT/[STATUS] = [1,1,...]` with
plain OPT cuts at `GPC0.TPC0` and `GPC1.TPC0` (`CTRL/DEF/CP=0` on those bits;
the 3080 also has GPC4 whole-GPC disabled, which this test does not touch).
Use the same EFI asset, same payload, same first-round config:

```ini
# \tx.ini (keep any existing keys)
tpc_unlock = GPC0.TPC0
```

Do not enable `tpc_lock`, `gpc_unlock`, or `tx-tpc-probe` together with it.

Steps:
1. Back up `EFI/BOOT/BOOTX64.EFI` and any existing root `v67-ga102-four-plm.bin`.
2. Copy `BOOTX64.EFI.2.3.0-rc-ampere-diag` to `EFI/BOOT/BOOTX64.EFI`.
3. Copy the attached `v67-ga102-four-plm.bin` to the root (exact filename);
   remove/rename any `v67-direct-ss.bin`.
4. If the stick was not built yet, the v2.3.0-rc5 zip's `make-usbroot.ps1
   -Family 30` generates the unchanged GA102 firmware assets; replace the two
   files above afterwards. Secure Boot must be OFF for this unsigned loader
   (or use the project's db-signed/FFS route).
5. Boot from the firmware one-time boot menu, press **Space or Enter** at the
   version screen, let it hand back to Windows, collect `loader.log`.

Expected first-round SM counts:
- RTX 3080 Ti (`10de:2208`, 40/42 TPC): `GPC0.TPC0` -> **41 TPC / 82 SM**
  (initial 40 TPC / 80 SM). If the payload direct write already landed, the
  log can show `active TPC 41 -> 41`; otherwise the host-sense path shows
  `40 -> 41`.
- RTX 3080 10GB (`10de:2206`, 34/42 TPC): `GPC0.TPC0` -> **35 TPC / 70 SM**
  (initial 34 TPC / 68 SM; GPC4 stays 6 TPC disabled). Log shows
  `34 -> 35` (or `35 -> 35` if payload direct write landed).

Failure verdicts (all zero-target-write gates except where noted):
`ResenseBlocked` = `0x821058` still 1; `ResenseNoEffect` = host sense did not
clear DSOV; `Preflight` = a required PLM gate is not open; `VerifyTarget` =
readback mismatch. Expected `TX: payload fnv1a32=0x03f94c46 != pinned image
0x0fe485ba (ga102) - PROVENANCE MISMATCH` warning is normal for this custom
payload.

Optional second TPC (only after a clean first-round success, in a later cold
boot):
- If the first round succeeded through host sense, keep the same payload/EFI
  and set `tpc_unlock = GPC0.TPC0,GPC1.TPC0` (expected 80 -> 84 SM on 2208,
  68 -> 72 SM on 2206).
- If it succeeded only from the payload direct `0x820760=0` while `0x821058`
  stayed 1, regenerate the payload with the last write changed to
  `0x00820764=0x0` and target `GPC1.TPC0` in a fresh boot.

OVR probe (after any loader boot, as Administrator):

```powershell
# RTX 3080 Ti (10de:2208)
ssdiag-x86_64-windows-0.9.12.exe --ovr-race --gpc 0 --gpc 1 --ovr-mask 0x1 --sync-wpr --select 2208
# RTX 3080 10GB (10de:2206)
ssdiag-x86_64-windows-0.9.12.exe --ovr-race --gpc 0 --gpc 1 --ovr-mask 0x1 --sync-wpr --select 2206
```

Expected: `GA10X-OVR-PROBE NO-STATUS-EFFECT ... RESULT=PROBE-OK` (OVR writes
latched and restored, masked STATUS unchanged, driver trigger not started).
If masked STATUS changes with OVR, the tool proceeds to the normal timed
sandwich (`RESULT=RACE-OK`/`FAIL`). If `RECONFIG_PLM` is closed, ssdiag warns
and refuses with a readback mismatch (no blind write).

Safety: everything here is volatile fuse shadow / PLM gate / OVR only; a cold
power cycle restores stock. After STOP, fault, hang, or unverified FLR, do NOT
retry in the same session: fully power off, remove the stick, then boot
Windows normally.

## 4. Verification

- `cargo xt` host workspace tests pass; `sim/tests/cmp_fuse.rs` 66 passed
  including GA102 direct-target, resense success/blocked/no-effect/closed-gate
  and the two-OPT-cut + whole-GPC4 case (34->36 TPC / 68->72 SM).
- `cargo test --manifest-path tools/ssdiag/Cargo.toml`: 151 passed.
- `python -m unittest discover -s tools/tests -p 'test_diag_unlock*.py'`:
  108 passed.
- `cargo efi-tx` (shipped EFI) and `cargo efi` (read-only) build cleanly;
  `check_efi.py` reports TX build (rc 0) / read-only build (rc 2).
- QEMU/OVMF no-GPU negative control on the read-only build: PASS (banner,
  enumerate, no-GPU negative control, final line).

## 5. 中文摘要

这是 #169（3080 Ti `2208`）与 #368（3080 10GB `2206`）共用的 **GA102 实验诊断预发布**，
不是 rc6，Latest 稳定版仍是 v2.2.1。两张卡同为 GA102 `0xb72`，都有
`GPC0.TPC0`/`GPC1.TPC0` 两个 OPT cut；首轮统一用 `tpc_unlock = GPC0.TPC0`，
配同一份六写 payload 与同一个 TX EFI。预期 2208 为 80→82 SM，2206 为
68→70 SM（GPC4 整组禁用保持不动）。若 `0x821058` 仍读 1 则 `ResenseBlocked`
零目标写退出；若 sense 后 DSOV 不清则 `ResenseNoEffect` 零目标写退出；只有
DSOV=0 才写目标并读回验证。OVR 测试用 ssdiag 0.9.12
`--ovr-race --gpc 0 --gpc 1 --ovr-mask 0x1 --sync-wpr --select 2208|2206`，
预期 `RESULT=PROBE-OK`（或若 STATUS 真随 OVR 变化则进入完整 timed race）。
全部操作仅易失 shadow/PLM/OVR，不写 `FUSE_WDATA`/`CMD_WRITE`/OTP；STOP/异常后
必须完全断电，不在同会话重试。
