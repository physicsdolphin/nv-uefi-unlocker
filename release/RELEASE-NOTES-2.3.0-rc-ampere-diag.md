# v2.3.0-rc-ampere-diag — experimental diagnostic pre-release (GA102/GA10x resense + OVR, Turing 328-write, Ada SS+OVR)

**This is a single diagnostic pre-release for the current experiment threads
(#169, #368, #369, and related Turing/Ada attempts). It is NOT rc6 and NOT a
normal release; the latest stable release remains v2.2.1.** All diagnostic
builds and payloads are consolidated here; there is no separate follow-up
release. Everything is volatile; the product may still fail on GA102 if the
OPT_SECURE plane rejects heavy-secure writes and host resense is blocked.

Workspace version: `2.3.0-rc-ampere-diag` (rebuilt with the read-only resense
PLM scan and the latest loader changes from main).

## 1. What is in this build

- **Read-only resense PLM scan** in the loader `TPC-EDIT` stage (AD107 and
  GA102 paths). It scans two 64-word windows and logs only PLM-like
  candidates, plus per-range readable/badf counts:
  - `PLMSCAN FUSE range=0x00820000..0x008200fc`
  - `PLMSCAN RESENSE range=0x00821000..0x008210fc`
  - individual hits: `PLMSCAN <label> off=0x00xxxxxx value=0x........`
  - `RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=... XV2CLK_RETIME_DISABLE(0x821064)=...`
  Nothing is written by the scan. The goal is to identify the still-unknown
  gate (if any) that rejects writes to the resense latch / `0x8210xx` block.
- **GA102 loader TPC arm** (issues #169/#368): 7 GPC x 6 TPC = 42 TPC / 84 SM
  die table, explicit `tpc_unlock` / `tpc_lock` only (auto modes and
  `gpc_unlock` refuse with zero writes on GA102).
  - Readback order: if the payload's direct `0x820760=0` already landed,
    loader verifies `STATUS` and succeeds (41->41 or 35->35 active TPC);
    otherwise if `SECURE_FUSE_RESENSE_DISABLE` (`0x821058`) still reads 1,
    returns `ResenseBlocked` with zero host sense / zero target writes;
    only when it reads 0 does the host run `DEBUGCTRL` bit5 + `FUSE_CTRL=3`
    Row-0/1 sense, restore the 960 shadows, and verify `DISABLE_SW_OVERRIDE`
    (`0x820084`, DSOV). DSOV still nonzero -> `ResenseNoEffect`, zero target
    writes. DSOV=0 -> write `EN_SW_OVERRIDE=1` + target `OPT_TPC_GPCx_DISABLE`
    and verify `STATUS` readback.
  - `TPC-EDIT: GA10X-RESENSE ...` and POST-FLR 7-GPC / `OPTB_D0/D8/DC/E0`
    / `0x821058` survival readbacks.
- **ssdiag 0.9.12**: Windows diagnostic with Ada high-GPC 12-slot address
  table and GA10x explicit OPT-plane OVR probe, Windows Legacy `--sync-wpr`
  (defaults: `WPR_ALLOW_WRITE` anchor `0x1fa818`, 90 ms drop / 1 ms restore),
  auto `pnputil /disable-device` + `/enable-device` trigger. Also includes
  Hopper GH100 read-only mapping, Blackwell GB20x fixes, and Linux OVR-race
  nvidia-module preflight in the Python twin.
- **GA102 six-write payload** `v67-ga102-four-plm.bin` (64,000 B): opens
  `FEAT_OVR_PLM`, `RECONFIG_PLM`, TPC-floorsweep PLM (`0x8200d0`),
  `DEBUGCTRL_PLM` (`0x8200e0`), probes heavy-secure
  `SECURE_FUSE_RESENSE_DISABLE=0`, and probes the GPC0.TPC0 target
  `OPT_TPC_GPC0_DISABLE=0` (`0x820760`). The six-write grammar is field-proven
  on GA106; this exact custom operand chain is simulation-validated only
  (`UNPROVEN` in its manifest).
- **GA102 59-write all-gates fallback** `v67-ga102-pivot-doors59.bin`
  (64,000 B; copy to the stick root as `v67-ga102-four-plm.bin`): opens every
  known PLM/gate candidate we can identify on GA102, attempts the
  OPT_SECURE/resense clears, writes both GPC0 and GPC1 target OPT/CTRL
  shadows, writes `SS0=0x88888888`/`SS1=0x8` directly, and re-asserts
  `RECONFIG_PLM` (`0x8200d8=0xffffffff`) last. The `pivot` 59-write grammar
  lane is field-proven 59/59 on GA106; this exact GA102 operand chain is
  simulation-validated only (`UNPROVEN` in its manifest).
- **Turing TU10x 328-write aggressive all-gates payload**
  `v67-tu10x-pivot-doors328.bin` (64,000 B; copy to the stick root as
  `v67-tu10x-four-plm.bin`). TU102 pivot grid at geometric maximum (328
  secondary writes; fixed window prefix also writes `FEAT_PLM=0xffffffff`
  and `SS0=0x88888888`). It opens all confirmed-present Turing PLM masks and
  excludes addresses that Turing evidence shows are nonexistent
  (`badf5040`) or aborting. Do not combine it with `\tx-wdata-probe.txt`,
  whose preflight requires `0x2148c == 1` while this payload clears it.
- **Ada AD10x dual-gate payload** `v67-ad102-feat-reconf-open.bin` (64,000 B;
  copy to the stick root as `v67-ad102-four-plm.bin`, plus empty marker
  `\tx-ada-feat-only.txt`): writes only `FEAT_PLM (0x823804)=0xffffffff` and
  `RECONFIG_PLM (0x8200d8)=0xffffffff`, leaving OVR=0 at handoff. It is the
  rc5 payload retained here so the Ada SS + OVR-race route has all assets in
  one release. It does NOT write the stock four-write WPRCFG/FBPA/WPR chain;
  the marker makes the loader accept those stock values while still requiring
  `FEAT_PLM=0xffffffff` and `SEC2 mailbox0=0x67b00001`.

## 2. Release assets

| Asset | Description | Size | SHA-256 |
|---|---|---|---|
| `BOOTX64.EFI.2.3.0-rc-ampere-diag` | TX build, banner `nv-uefi-unlocker v2.3.0-rc-ampere-diag`, includes resense PLM scan | 1,676,800 B | `0635107235f375eabd9343f6bdaf4472357aa06ac194e8a51996bd577de4e0e3` |
| `ssdiag-x86_64-windows-0.9.12.exe` | Windows diagnostic with Ada high-GPC map and GA10x OVR probe | 916,992 B | `2de4295620d1a6f2280f6566b07f9bc256f888e2a81d45ee239effecea57be1f` |
| `v67-ga102-four-plm.bin` | GA102 six-write payload (loader filename must be exact) | 64,000 B | `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8` |
| `v67-ga102-four-plm.bin.manifest.txt` | Six-write payload manifest / preconditions | 1,241 B | `8fc3dd74c98ab616003750f791802a6cacd676cc3629675a4a368752f8dfe6a6` |
| `v67-ga102-pivot-doors59.bin` | GA102 59-write all-gates fallback (copy to stick as `v67-ga102-four-plm.bin`) | 64,000 B | `ede94c3573d9e951708a11208355052fe1ed94626c5717fb6d51e725af5378bc` |
| `v67-ga102-pivot-doors59.bin.manifest.txt` | 59-write payload manifest (custom operands `UNPROVEN`) | 2,166 B | `9a711310fbe05596cea61d8804fb3cf38346d3d2f41500122332e0253d679783` |
| `v67-tu10x-pivot-doors328.bin` | Turing TU10x 328-write aggressive all-gates payload (copy to stick as `v67-tu10x-four-plm.bin`) | 64,000 B | `bae6cc2d9493620a3d424d23691090b8dac920edd2775a3f70fd8195aa6c9540` |
| `v67-tu10x-pivot-doors328.bin.manifest.txt` | Turing 328-write payload manifest (full write list; custom operands `UNPROVEN`) | 6,248 B | `b67a2a8bd0060d0456a9c79f0c1486c879c272cf509c72bda291b5c22d35bfdd` |
| `v67-ad102-feat-reconf-open.bin` | Ada AD10x dual-gate SS + OVR payload (copy to stick as `v67-ad102-four-plm.bin`) | 64,000 B | `70ccc1cee0ab39667b08c031c1ae72f3847b74039de277d13fcfb7bbf6241560` |
| `v67-ad102-feat-reconf-open.bin.manifest.txt` | Ada dual-gate payload manifest | 1,209 B | `fb26af2146127fee24846d28a17f8fff38fac657c89c71b8916b135e1c8bfa03` |
| `v67-ad102-feat-reconf-open.README.txt` | Ada dual-gate usage notes (marker, expected log lines) | 3,212 B | `17a6b6a74bdc8befb3e0c401f2e91d36af37435f34619d6fed319ecb47c1d9ad` |
| `SHA256SUMS.2.3.0-rc-ampere-diag` | Checksums for the eleven assets above | 1,104 B | `fe00fb09773a18720450b2bea3c914674dd9d50cec25dd46422dae63ab197d82` |

Regenerate the six-write payload:

```bash
cargo build --release --manifest-path tools/falcgen/Cargo.toml
tools/falcgen/target/release/falcgen.exe synth \
  --family ga102 --gate six \
  --writes 0x00823804=0xffffffff,0x008200d8=0xffffffff,0x008200d0=0xffffffff,0x008200e0=0xffffffff,0x00821058=0x0,0x00820760=0x0 \
  --out v67-ga102-four-plm.bin
```

Regenerate the Ada dual-gate payload:

```bash
tools/falcgen/target/release/falcgen.exe synth \
  --family ad102 --gate six \
  --writes 0x823804=0xffffffff,0x8200d8=0xffffffff \
  --out v67-ad102-feat-reconf-open.bin
```

The 59-write fallback and the Turing 328-write payload manifests list their
exact ordered writes; the 59-write command is also reproducible with
`falcgen synth --family ga102 --gate pivot --writes <59 entries>`. All payload
writes are volatile; no `FUSE_WDATA`, no `CMD_WRITE`, no OTP.

## 3. One-TX-boot flow (GA102 clarification)

With the six-write payload and `tpc_unlock = GPC0.TPC0`, one TX boot does all
of this in sequence:

1. Booter payload runs; it opens `FEAT_OVR_PLM`, `RECONFIG_PLM`,
   TPC-floorsweep PLM (`0x8200d0`), `DEBUGCTRL_PLM` (`0x8200e0`), attempts
   heavy-secure `SECURE_FUSE_RESENSE_DISABLE=0`, and attempts the direct target
   `OPT_TPC_GPC0_DISABLE=0` (`0x820760`; GPC1 equivalent `0x820764`).
2. Loader writes `SS0=0x88888888`, `SS1=0x8`, runs the TPC resense / target
   verification flow, and logs the new read-only PLM scan.
3. Loader keeps the PLM gates open on the default handoff path (no
   `\tx-relock.txt`), performs the FLR, and logs
   `POST-FLR: ... OPTB_D8=...` (plus `OPTB_D0/DC/E0`, 7-GPC STATUS/CTRL/OPT,
   and `RESENSE_DISABLE(0x821058)`).
4. If `OPTB_D8` is still `0xffffffff` after FLR, Windows ssdiag `--ovr-race`
   can be tried in that same boot. GA102 `RECONFIG_PLM` FLR survival is not yet
   field-proven; the POST-FLR readback is the check (ssdiag refuses if the gate
   is closed). Ada evidence already shows `RECONFIG_PLM` survives FLR/GOP/
   GSP/Windows.

The six-write payload is exactly six writes (`--gate six`), not four. The
"four-plm" filename is historical.

## 4. Shared test for issue #169 (RTX 3080 Ti `10de:2208`) and issue #368 (RTX 3080 10GB `10de:2206`)

Both cards are GA102 `0xb72` with plain OPT cuts at `GPC0.TPC0` and
`GPC1.TPC0` (the 3080 also has GPC4 whole-GPC disabled; untouched here).

First attempt (same EFI, six-write payload, same config):

```ini
tpc_unlock = GPC0.TPC0
```

Expected first-round SM:
- `10de:2208`: 40 -> 41 TPC, **80 -> 82 SM** (`41 -> 41` if payload direct
  write already landed).
- `10de:2206`: 34 -> 35 TPC, **68 -> 70 SM** (`35 -> 35` if direct write
  already landed; GPC4 stays disabled).

**Fallback if the six-write round fails** (`ResenseBlocked`,
`ResenseNoEffect`, `Preflight`, `VerifyTarget`, or target unchanged):

1. Fully power off the machine (cold power cycle; do not retry in the same
   session after STOP/fault/hang).
2. Back up the stick's `v67-ga102-four-plm.bin`, then copy
   `v67-ga102-pivot-doors59.bin` to the stick root **as the exact filename
   `v67-ga102-four-plm.bin`**. Use the same EFI, same ssdiag, same `tx.ini`
   (`tpc_unlock = GPC0.TPC0`). Keep `\tx-relock.txt` absent so the gates stay
   open.
3. Cold boot the stick again; the expected custom `fnv1a32` warning is
   `0x16c1113d` (different from `0x03f94c46`; still an expected
   `PROVENANCE MISMATCH` warning that continues).
4. Collect the full `loader.log`, especially:
   - `PLMSCAN FUSE ... plm_candidates=... badf5040=... badf1100=...`
   - `PLMSCAN RESENSE ... plm_candidates=... badf5040=... badf1100=...`
   - every `PLMSCAN <label> off=... value=...` hit
   - `RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=... XV2CLK_RETIME_DISABLE(0x821064)=...`
   - `TPC-EDIT: GA10X-RESENSE ...` and `POST-FLR: ... OPTB_D8=...`
5. The 59-write fallback clears both GPC0.TPC0 and GPC1.TPC0 target shadows
   directly and writes `SS0`/`SS1` in the payload. If both cuts land, expect
   42 TPC / 84 SM on 2208 or 36 TPC / 72 SM on 2206; the loader log may show
   `42 -> 42` / `36 -> 36` (both direct writes already visible) or
   `41 -> 42` / `35 -> 36` (GPC1 direct landed, host sense then cleared GPC0).
   Report the actual log and SM count.

OVR probe afterwards (same boot if `OPTB_D8` survived, as Administrator):

```powershell
ssdiag-x86_64-windows-0.9.12.exe --ovr-race --gpc 0 --gpc 1 --ovr-mask 0x1 --sync-wpr --select 2208
# or --select 2206
```

Expected `GA10X-OVR-PROBE NO-STATUS-EFFECT ... RESULT=PROBE-OK` (or timed race
if STATUS follows OVR); ssdiag refuses if `RECONFIG_PLM` closed after FLR.

## 5. Turing TU10x 328-write aggressive payload

Asset: `v67-tu10x-pivot-doors328.bin` (64,000 B, sha256
`bae6cc2d9493620a3d424d23691090b8dac920edd2775a3f70fd8195aa6c9540`, fnv1a32
`0xd9e4cca8`). It is a **TU10x (TU102/TU104/TU106, 20-series)** payload on the
TU102 `pivot` lane, not TU11x: `tu11x` (TU116/TU117) has no pivot carrier and
is capped at 6 writes.

Usage:
1. Back up the stick's `v67-tu10x-four-plm.bin`.
2. Copy `v67-tu10x-pivot-doors328.bin` to the stick root **as the exact
   filename `v67-tu10x-four-plm.bin`**. Use the consolidated TX EFI; keep the
   existing `tx.ini` (for example `tpc_unlock = ...` or a plain SS run).
3. Boot from the stick. The loader prints the expected custom-payload
   `PROVENANCE MISMATCH` warning with `fnv1a32=0xd9e4cca8` and continues.
4. Do not arm `\tx-wdata-probe.txt` with this payload: that probe's preflight
   requires `OPT_SECURE_FUSE_WDATA_WR_SECURE (0x2148c) == 1`, while this
   payload clears it to 0. Do not arm `\tx-cmp-fuse.txt` (CMP 40HX mode requires
   its own pinned `v67-cmp40hx-gen3.bin` SHA-256).

What it writes:
- fixed pivot prefix (always present): `0x409650=0xffffffff` (FEAT_PLM),
  `0x409664=0x88888888` (SS0);
- 328 secondary writes at the geometric pitch maximum:
  - all 11 present fuse PLMs `0x210d4`, `0x210d8`, `0x210dc` (FLOORSWEEP),
    `0x210e0` (DEBUGCTRL), `0x210e4` (FUSETIME), `0x210e8`, `0x210ec`,
    `0x210f0`, `0x210f4` (FUSEWDATA), `0x210f8` (FUSECTRL), `0x210fc`
    (FUSEOPT);
  - the five confirmed Turing-readable `0x820xxx` mirror PLMs `0x8200e0`,
    `0x8200e4`, `0x8200f4`, `0x8200f8`, `0x8200fc`;
  - `FEAT_PLM` (`0x409650`), `XVE_B_PLM` (`0x88ab4`), `XP3G_PLM0` (`0x8e1b0`),
    `PMGR_E5C8/E2B0/E2B4` (`0xe5c4`/`0xe2b0`/`0xe2b4`), `GFW_PLM` (`0x118128`),
    `FBPA` (`0x9a0148`) + candidates `0x9a0168`/`0x9a0554`, `FBHUB`
    (`0x100b10`/`0x100b38`/`0x100b84`), and
    `RING_RESET_PLM`/`RING_PRIV_LEVEL_MASK` (`0x1200a0`/`0x1200a4`);
  - `SS1=0x8`, `WPR2_HI=0`, `WPR2_LO=0x1ffffe00`, `EN_SW_OVERRIDE=1`
    (`0x21040`), `OPT_FEATURE_FUSES_OVERRIDE_DISABLE=0` (`0x213f0`), Gen3
    disable shadows `0x21250`/`0x2157c`/`0x21580=0`, `PRIV_SEC_EN=1`
    (`0x21434`), `GSP_DEBUG_DIS=1` (`0x2174c`);
  - OPT_SECURE write-security clears `0x2148c=0`, `0x215b4=0`, `0x21b7c=0`,
    `0x211a4=0`;
  - final re-assert of FEAT/DEBUGCTRL/FLOORSWEEP/FUSECTRL/FUSEOPT/XVE/XP3G/
    PMGR gates;
  - the remaining slots are `0x1480=0xCBD` no-op filler to exactly 328
    secondary writes (the manifest records the complete ordered list).

Deliberately excluded (Turing evidence shows `badf5040`/no-such-address or a
known abort, so writing them would risk booter mailbox error 0x15):
`0x210c0..0x210d0`, `0x100b9c`, `0x9a014c`, `0x9a03f0`, `0x9a0008/0x9a000c`
(non-PLM data), `0x1fa7c4/c8/cc`, `0x88fe8..0x88ff8`, `0x8e1b4..0x8e1bc`,
`0x823xxx`, `0x8200d0..dc/e8..f0`. The payload does not edit any TPC/GPC
target shadows, so the loader's own TPC reservation/sense logic still runs
normally. The exact Turing operand chain is simulation-validated only
(`UNPROVEN` in the manifest); the 328-write pivot grammar itself is
field-proven on TU106 (depth 328 completed).

## 6. Ada AD10x SS + OVR unlock (cheap and supported route)

Ada `tpc_unlock=all-off` remains unsupported (`UnlockUnsupported`); plain
`RECONF` TPC cuts are recovered with the SS + `--ovr-race` route, not a
firmware resense. All required assets are in this single release.

1. Build/prepare an AD102-family USB stick as usual (the rc5 zip's
   `make-usbroot.ps1 -Family ad102` or an existing AD102 stick), then back up
   `EFI/BOOT/BOOTX64.EFI` and `v67-ad102-four-plm.bin`.
2. Replace `EFI/BOOT/BOOTX64.EFI` with this release's
   `BOOTX64.EFI.2.3.0-rc-ampere-diag`.
3. Copy `v67-ad102-feat-reconf-open.bin` to the stick root **as the exact
   filename `\v67-ad102-four-plm.bin`** (verify SHA-256
   `70ccc1ce...`).
4. Create an empty marker file `\tx-ada-feat-only.txt` in the stick root.
   Do not rerun `make-usbroot` afterwards (it would overwrite the payload).
5. Boot the stick from the one-time menu and let it hand back to Windows.
   Expected loader lines: `FEAT-ONLY arm present`, `FEAT_PLM=0xffffffff`,
   `SEC2 MAILBOX0=0x67b00001`, `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`,
   and `RECONFIG_PLM (0x8200d8)=0xffffffff` left open (OVR=0 at handoff).
6. In Windows (Administrator), run:

```powershell
ssdiag-x86_64-windows-0.9.12.exe --ovr-race --sync-wpr --select 28e1
# explicit two-cut selection for AD107 10de:28e1:
# ssdiag-x86_64-windows-0.9.12.exe --ovr-race --sync-wpr --select 28e1 --gpc 0 --gpc 1 --ovr-mask 0x1
```

`--select` matches the PCI device-id suffix (`28e1` for RTX 4050 Laptop
AD107). Without `--gpc`, the tool selects every plain-stock `RECONF` GPC
(GPC0.TPC0 and GPC1.TPC0 on that sample). On Windows Legacy it auto-disables
the live card at stock OVR=0, arms OVR, triggers `pnputil /enable-device`, and
uses the default `WPR_ALLOW_WRITE` (`0x1fa818`) 90 ms drop / 1 ms restore
timing. Expected: `RESULT=RACE-OK`, PnP `problem=0`, `OVR[0]=OVR[1]=1`,
`STATUS[0]=STATUS[1]=0`, `GR_UNIT_TPC sum=12`, **12/12 TPC = 24/24 SM
(3072 CUDA cores)** on `10de:28e1` (stock 10/12 TPC = 20/24 SM). The verdict
covers timing/write read-backs only; verify the CUDA SM count/execution and
the driver state separately. OVR is per-boot volatile: rerun the loader and
race every boot. If the card freezes or any phase fails, fully power off and
do not retry in the same session.

## 7. Verification

- Consolidated EFI rebuilt with `cargo efi-tx`; `check_efi.py` reports
  `TX build (gated artifact)`, rc 0. Binary contains `PLMSCAN`,
  `RESENSE-REGS`, and banner `2.3.0-rc-ampere-diag`.
- Earlier build verification on the same code: `cargo xt` host workspace
  tests pass (including 66 GA102 sim tests); `cargo test --manifest-path
  tools/ssdiag/Cargo.toml`: 151 passed; `python -m unittest discover -s
  tools/tests -p 'test_diag_unlock*.py'`: 108 passed; QEMU/OVMF no-GPU
  negative control on the read-only build: PASS.
- Payload hashes were re-checked after staging; `SHA256SUMS.2.3.0-rc-ampere-diag`
  covers every attached asset. The 6-write, 59-write, 328-write, and Ada
  dual-gate payloads were generated by falcgen; all 64,000 B.
- Field evidence for the Ada route: `docs/evidence/ad103-4080-ovr-race-1228/`,
  `docs/evidence/d358-2704-4080-ovr-2cut-1228/`,
  `docs/evidence/issue237-2689-gpc8-ovr-race-1228/` and
  `docs/evidence/issue237-2705-ovr-race-1228/`.

## 8. 中文摘要

这是统一合并在 **v2.3.0-rc-ampere-diag** 的单个实验诊断预发布（不是 rc6，
Latest 稳定版仍 v2.2.1），所有实验尝试的构建和载荷都放这里：

- 最新 TX EFI（含 `TPC-EDIT` 只读 resense PLM 扫描，FUSE/RESENSE 两个
  64 字窗口 + `RESENSE-REGS` 读回；AD107/GA102 路径）；
- `ssdiag 0.9.12`（Ada 高 GPC 地址表 + Windows Legacy `--ovr-race --sync-wpr`
  自动 disable/enable，GA10x 显式 OPT 探针）；
- GA102 六写首轮载荷：`FEAT_OVR_PLM`/`RECONFIG_PLM`/`0x8200d0`/`0x8200e0`
  开门 + `0x821058=0`/`0x820760=0` 重安全探测；六写失败后完全断电，换
  **59 写全门 fallback** `v67-ga102-pivot-doors59.bin`（改名
  `v67-ga102-four-plm.bin`），覆盖 44 个已知门候选、清 OPT_SECURE/resense、
  清 GPC0/GPC1 目标影子、写 SS0/SS1、最后重申 `RECONFIG_PLM`；
- **Turing TU10x 328 写激进全门载荷** `v67-tu10x-pivot-doors328.bin`（改名
  `v67-tu10x-four-plm.bin`，fnv1a32 `0xd9e4cca8`）：开放全部已证实存在的
  Turing PLM/OPT_SECURE 门，排除已知 `badf5040`/abort 地址，不碰 TPC 目标影子；
  不适用于 TU11x，不要和 `\tx-wdata-probe.txt` 同用；
- **Ada AD10x 双门载荷** `v67-ad102-feat-reconf-open.bin`（改名
  `v67-ad102-four-plm.bin`）+ 空标记 `\tx-ada-feat-only.txt`：只开
  `FEAT_PLM (0x823804)` 与 `RECONFIG_PLM (0x8200d8)`，交棒 OVR=0；Windows
  下 `ssdiag 0.9.12 --ovr-race --sync-wpr --select 28e1`（或显式
  `--gpc 0 --gpc 1 --ovr-mask 0x1`）回收 AD107 的 `GPC0.TPC0`/`GPC1.TPC0`
  两个 plain RECONF 切口，10/12 TPC → 12/12 TPC（20→24 SM，3072 CUDA）。
  Ada 拒绝 `tpc_unlock=all-off`，SS + OVR 是支持路线。

六写与 59 写、328 写、Ada 双门载荷均为 64,000 B；所有写入仅易失
shadow/PLM/OVR，不写 `FUSE_WDATA`/`CMD_WRITE`/OTP，完全断电恢复原状。
STOP/异常/未验证 FLR 后同会话绝不重试：先完全断电，再正常进 Windows。
