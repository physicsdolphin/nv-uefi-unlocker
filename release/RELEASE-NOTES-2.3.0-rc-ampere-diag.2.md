# v2.3.0-rc-ampere-diag.2 — GA102 / GA10x experimental TPC resense + resense PLM scan + 59-write fallback

**This is a follow-up diagnostic pre-release for issue #169 and issue #368. It
is NOT rc6 and NOT a normal release.** The latest stable release remains
v2.2.1. It adds a read-only resense-area PLM scan, a 59-write all-gates
fallback payload, and clarifies the single-TX-boot flow. Everything is
volatile; the product may still fail on GA102 if the OPT_SECURE plane rejects
heavy-secure writes and host resense is blocked.

Source base: main @ `b06333ed` (GA102 resense loader, ssdiag 0.9.12 GA10x OVR
probe, Turing WDATA probe, Linux OVR preflight) plus the read-only resense
PLM-scan commit tagged by this release; workspace version
`2.3.0-rc-ampere-diag.2`.

## 1. What changed since v2.3.0-rc-ampere-diag

- **Read-only resense PLM scan** in the loader `TPC-EDIT` stage (AD107 and
  GA102 paths). It scans two 64-word windows and logs only PLM-like
  candidates, plus per-range readable/badf counts:
  - `PLMSCAN FUSE range=0x00820000..0x008200fc`
  - `PLMSCAN RESENSE range=0x00821000..0x008210fc`
  - individual hits: `PLMSCAN <label> off=0x00xxxxxx value=0x........`
  - `RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=... XV2CLK_RETIME_DISABLE(0x821064)=...`
  Nothing is written by the scan. The goal is to identify the still-unknown
  gate (if any) that rejects writes to the resense latch / `0x8210xx` block.
- **59-write all-gates fallback payload** (`v67-ga102-pivot-doors59.bin`,
  64,000 B; copy it to the stick root as `v67-ga102-four-plm.bin`). It opens
  every known PLM/gate candidate we can identify on GA102, attempts the
  OPT_SECURE/resense clears, writes both GPC0 and GPC1 target OPT/CTRL
  shadows, writes `SS0=0x88888888`/`SS1=0x8` directly, and re-asserts
  `RECONFIG_PLM` (`0x8200d8=0xffffffff`) last. The `pivot` 59-write grammar
  lane is field-proven 59/59 on GA106; this exact GA102 operand chain is
  simulation-validated only (`UNPROVEN` in its manifest).
- **Includes from main since the first diagnostic build**: Linux OVR-race
  nvidia-module preflight (`b06333ed`) and the #237 AD104 Linux OVR report
  docs (`015004b8`). ssdiag remains 0.9.12 (same binary/hash).

## 2. One-TX-boot flow (clarification)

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

## 3. Release assets

| Asset | Description | Size | SHA-256 |
|---|---|---|---|
| `BOOTX64.EFI.2.3.0-rc-ampere-diag.2` | TX build, banner `nv-uefi-unlocker v2.3.0-rc-ampere-diag.2`, includes resense PLM scan | 1,676,800 B | `ae3cfbd2feec9cdad75e026e6a536413938fc86186d3a7da81508a36316eff60` |
| `ssdiag-x86_64-windows-0.9.12.exe` | Windows diagnostic with GA10x OVR probe (unchanged) | 916,992 B | `2de4295620d1a6f2280f6566b07f9bc256f888e2a81d45ee239effecea57be1f` |
| `v67-ga102-four-plm.bin` | GA102 six-write payload (first attempt; loader filename must be exact) | 64,000 B | `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8` |
| `v67-ga102-four-plm.bin.manifest.txt` | Six-write payload manifest / preconditions | 1,241 B | `8fc3dd74c98ab616003750f791802a6cacd676cc3629675a4a368752f8dfe6a6` |
| `v67-ga102-pivot-doors59.bin` | GA102 59-write all-gates fallback payload (copy to stick as `v67-ga102-four-plm.bin`) | 64,000 B | `ede94c3573d9e951708a11208355052fe1ed94626c5717fb6d51e725af5378bc` |
| `v67-ga102-pivot-doors59.bin.manifest.txt` | 59-write payload manifest (custom operands `UNPROVEN`) | 2,166 B | `9a711310fbe05596cea61d8804fb3cf38346d3d2f41500122332e0253d679783` |
| `SHA256SUMS.2.3.0-rc-ampere-diag.2` | Checksums for the six assets above | 592 B | `020579323dcc289f6c859ec4e6bd4f21662db7767fc09b5d59b27791af65c144` |

Regenerate the six-write payload:

```bash
cargo build --release --manifest-path tools/falcgen/Cargo.toml
tools/falcgen/target/release/falcgen.exe synth \
  --family ga102 --gate six \
  --writes 0x00823804=0xffffffff,0x008200d8=0xffffffff,0x008200d0=0xffffffff,0x008200e0=0xffffffff,0x00821058=0x0,0x00820760=0x0 \
  --out v67-ga102-four-plm.bin
```

Regenerate the 59-write fallback (byte-identical to the published asset):

```bash
tools/falcgen/target/release/falcgen.exe synth \
  --family ga102 --gate pivot \
  --writes 0x823804=0xffffffff,0x8200d0=0xffffffff,0x8200d4=0xffffffff,0x8200d8=0xffffffff,0x8200dc=0xffffffff,0x8200e0=0xffffffff,0x8200e4=0xffffffff,0x8200e8=0xffffffff,0x8200ec=0xffffffff,0x8200f0=0xffffffff,0x8200f4=0xffffffff,0x8200f8=0xffffffff,0x8200fc=0xffffffff,0x823800=0xffffffff,0x823b00=0xffffffff,0x1fa7c4=0xffffffff,0x1fa7c8=0xffffffff,0x1fa7cc=0xfffff0ff,0x9a0008=0xffffffff,0x9a000c=0xffffffff,0x9a0148=0xffffffff,0x9a014c=0xffffffff,0x9a0168=0xffffffff,0x9a03f0=0xffffffff,0x9a0554=0xffffffff,0x88ab4=0xffffffff,0x88fe8=0xffffffff,0x88fec=0xffffffff,0x88ff0=0xffffffff,0x88ff8=0xffffffff,0x8e1b0=0xffffffff,0x8e1b4=0xffffffff,0x8e1b8=0xffffffff,0x8e1bc=0xffffffff,0x100b10=0xffffffff,0x100b38=0xffffffff,0x100b84=0xffffffff,0x100b9c=0xffffffff,0x118128=0xffffffff,0x1200a0=0xffffffff,0x1200a4=0xffffffff,0xe5c4=0xffffffff,0xe2b0=0xffffffff,0xe2b4=0xffffffff,0x82048c=0x0,0x8205b4=0x0,0x820b7c=0x0,0x821058=0x0,0x820040=0x1,0x8203f0=0x0,0x820084=0x0,0x821064=0x0,0x820760=0x0,0x820764=0x0,0x820838=0x0,0x82083c=0x0,0x82381c=0x88888888,0x823820=0x8,0x8200d8=0xffffffff \
  --out v67-ga102-pivot-doors59.bin
```

The 59 writes are: 44 known PLM/OPT_SECURE/power/FB-geometry gate candidates,
three `OPT_SECURE_*_WR_SECURE` clears (`0x82048c`, `0x8205b4`, `0x820b7c`),
`SECURE_FUSE_RESENSE_DISABLE=0`, four override/DSOV/retime writes
(`EN_SW_OVERRIDE=1`, `OPT_FEATURE_FUSES_OVERRIDE_DISABLE=0`, `DSOV=0`,
`XV2CLK_RETIME_DISABLE=0`), four GPC0/GPC1 target OPT/CTRL shadows cleared,
`SS0=0x88888888`/`SS1=0x8`, and a final `RECONFIG_PLM=0xffffffff` re-assert.
All are volatile; no `FUSE_WDATA`, no `CMD_WRITE`, no OTP.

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
   `v67-ga102-four-plm.bin`**. Use the same `.2` EFI, same ssdiag, same
   `tx.ini` (`tpc_unlock = GPC0.TPC0`). Keep `\tx-relock.txt` absent so the
   gates stay open.
3. Cold boot the stick again; the expected custom `fnv1a32`
   warning is `0x16c1113d` (different from `0x03f94c46`; still an expected
   `PROVENANCE MISMATCH` warning that continues).
4. Collect the full `loader.log`, especially the new lines:
   - `PLMSCAN FUSE ... plm_candidates=... badf5040=... badf1100=...`
   - `PLMSCAN RESENSE ... plm_candidates=... badf5040=... badf1100=...`
   - every `PLMSCAN <label> off=... value=...` hit
   - `RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=... XV2CLK_RETIME_DISABLE(0x821064)=...`
   - `TPC-EDIT: GA10X-RESENSE ...` and `POST-FLR: ... OPTB_D8=...`
5. Note that the 59-write fallback clears both GPC0.TPC0 and GPC1.TPC0 target
   shadows directly and writes `SS0`/`SS1` in the payload. If both cuts land,
   expect 42 TPC / 84 SM on 2208 or 36 TPC / 72 SM on 2206; the loader log may
   show `42 -> 42` / `36 -> 36` (both direct writes already visible) or
   `41 -> 42` / `35 -> 36` (GPC1 direct landed, host sense then cleared GPC0).
   Report the actual log and SM count.

OVR probe afterwards (same boot if `OPTB_D8` survived, as Administrator):

```powershell
ssdiag-x86_64-windows-0.9.12.exe --ovr-race --gpc 0 --gpc 1 --ovr-mask 0x1 --sync-wpr --select 2208
# or --select 2206
```

Expected `GA10X-OVR-PROBE NO-STATUS-EFFECT ... RESULT=PROBE-OK` (or timed race
if STATUS follows OVR); ssdiag refuses if `RECONFIG_PLM` closed after FLR.

Safety: volatile fuse shadow / PLM / OVR only; no `FUSE_WDATA`, no
`CMD_WRITE`, no OTP; a cold power cycle restores stock. On STOP, fault, hang,
or unverified FLR, do NOT retry in the same session: fully power off, remove
the stick, then boot Windows normally.

## 5. Verification

- `cargo xt`: host workspace tests pass (including 66 GA102 sim tests).
- `cargo efi-tx` builds cleanly; `check_efi.py` reports TX build (rc 0).
- EFI binary contains `PLMSCAN`, `RESENSE-REGS`, and banner
  `2.3.0-rc-ampere-diag.2`.
- 59-write payload regenerated with falcgen from the documented command and
  matched the published SHA-256 byte-for-byte.

## 6. 中文摘要

本版是 #169 / #368 的第二次诊断预发布（不是 rc6，稳定版仍 v2.2.1）。相对首版新增：
(1) loader 在 `TPC-EDIT` 阶段对 `0x820000..0x8200fc`（FUSE）与
`0x821000..0x8210fc`（RESENSE）做只读 PLM 候选扫描，输出 `PLMSCAN ...` 汇总/命中行与
`RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058) / XV2CLK_RETIME_DISABLE(0x821064)`
读回，用于定位拒绝 resense 锁存写的门；
(2) 提供 **59 写全门 fallback** `v67-ga102-pivot-doors59.bin`（复制到 U 盘根目录时改名为
`v67-ga102-four-plm.bin`）：打开全部已知 PLM/OPT_SECURE/电源/FB 几何门候选，清
OPT_SECURE/resense、写 override/DSOV/retime、清 GPC0/GPC1 两组目标影子、直写
`SS0=0x88888888/SS1=0x8`，最后重申 `RECONFIG_PLM=0xffffffff`；全部为易失写，
具体操作数链为 `UNPROVEN`（语法 lane 在 GA106 实机 59/59 已验证）。
一个 TX 启动完成 SS + RECONF 开门 + resense 尝试 + FLR，POST-FLR 的 `OPTB_D8` 若仍为
`0xffffffff` 则同一启动进 Windows 后可跑 ssdiag OVR 探针；六写载荷就是六写（不是四写，
文件名沿用 four-plm）。六写失败后必须**完全断电**，换 59 写载荷再冷启动，不在同会话重试。
全部仅易失 shadow/PLM/OVR，不写 `FUSE_WDATA`/`CMD_WRITE`/OTP。
