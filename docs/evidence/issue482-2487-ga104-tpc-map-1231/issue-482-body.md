### 建议类型 / Request type

新型号支持 / New device support

### 当前问题与需求 / Current problem and need

## Title
Register GA104 (RTX 3060 12 GB, `2487`) for the GA10x experimental TPC/GPC re-sense arm — 14/24 TPC, two whole-GPC rows + two healthy OPT cuts, 0 DEF, DSOV=1

## Summary
I have a GA104-based RTX 3060 12 GB (`10de:2487`) whose stock `ssdiag --select 2487` shows **all 10 missing TPCs / 20 SMs are gated either as whole-GPC disables (GPC0, GPC1: 8 TPC) or as healthy single OPT cuts (GPC2.TPC0, GPC3.TPC0)** — the same cut shape that `gpc_unlock=all-off` + `tpc_unlock=all-off` + post-edit FLR solved on Turing (TU106/TU116).

On current `main`, GA104 hits `UnsupportedDie` in the early TPC-EDIT gate, so the experimental arm can't be tried on this card and no `loader.log` readback can be collected — and setting `tpc_unlock`/`tpc_lock` in `tx.ini` aborts the whole transaction, including the working SS unlock.

I'd like to request:
1. a `GA104` entry in `GA10X_TPC_LAYOUTS` so explicit `tpc_unlock` reaches the existing fail-closed probe path on this card;
2. scoping an experimental GPC layer for GA104, or documenting what readback would justify it;
3. confirmation whether the six-write GA10x payload is family-scoped for GA104 — all six target offsets exist on this GA104 with matching stock values (see below).

## Card / platform
- GeForce RTX 3060 12 GB, GA104 `10de:2487`, SUBSYS `397D1462`, BDF `01:00.0`, VBIOS `94.04.71.40.09`, `PMC_BOOT_0 = 0xb74000a1` (die `0xb74`)
- i5-13400F / Gigabyte B660M GAMING X DDR4 (BIOS F36, 2026-09-29) / 32 GB
- Windows 11 26H2 `26300.10251`, driver 621.47 (`32.0.16.2147`, LEGACY — `EnableGpuFirmware` unset), Secure Boot OFF, HVCI ON (runtime clear)
- RTD3 `EnableRuntimePowerManagement` absent (driver default) — will set it before any test run
- `ssdiag v0.9.14` stock readback, no loader transaction this boot (`CANARY cleared`, `VERDICT [ampere]: NOT_UNLOCKED`)

## TPC matrix (`ssdiag --select 2487`)
```
        TPC0  TPC1  TPC2  TPC3   active
GPC0  [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
GPC1  [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
GPC2  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
GPC3  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
GPC4  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
GPC5  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
total: 14/24 TPC active = 28/48 SM (GA104: 6 GPC x 4 TPC x 2 SM; 1 TPC = 2 SM)
cuts: 2 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF, 8 TPC in GPC-disabled rows
CAPABILITY (fuse-domain): SM enabled=28 die-full=48 delta=20 (14 TPC on, 10 off)
```

## Register snapshot (stock, read-only)
```
# GPC layer
STATUS_OPT_GPC    0x820c1c = 0x00000043   disabled_mask=0x3  active_mask=0x3c  active_gpc=4/6
OPT_GPC_DISABLE   0x820350 = 0x00000003   (GPC0, GPC1)
OPT_GPC_DEFECTIVE 0x8205c4 = 0x00000000
GPC_DISABLE_CP    0x82022c = 0x00000000

# TPC layer (per GPC0..GPC5)
STATUS      = 0x3f 0x3f 0x31 0x31 0x30 0x30
OPT         = 0x0f 0x0f 0x01 0x01 0x00 0x00
CTRL        = 0    0    0    0    0    0
DEFECTIVE   = 0    0    0    0    0    0
DISABLE_CP  = 0    0    0    0    0    0
RECONF      = 0    0    0    0    0    0
OVR         = 0    0    0    0    0    0
TPC_DIS 0x820760+4g   = 0x0f 0x0f 0x01 0x01 0x00 0x00 (GPC6 reads badf)
PES_GPC 0x820dbc+4g   = 0x07 0x07 0x04 0x04 0x04 0x04
TPC_RECFG_G100 0x820788+4g (GPC0..5) = 0 0 0 0 0 0
GR_UNIT_TPC sum=14 (MATCH STATUS_OPT_TPC_GPC active=14/24); PTOP GPC=6 TPC/GPC=4

# Secure gate / health
SECURE_FUSE_RESENSE_DIS 0x821058 = 0x00000001
DSOV bit0 (0x820084) = 1   -> GOLDILOCKS 3/17 (DSOV / SBFE / WDATA_WR_SECURE set)
FUSECTRL 0x820000 = 0xe0040000 (idle state=4 cmd=0)
FUSEWDATA_PLM 0x8200f4 = 0xffffff8f; FUSECTRL_PLM 0x8200f8 = 0xffffffff; FUSEOPT_PLM 0x8200fc = 0xffffffff
EN_SW_OVERRIDE 0x820040 = 1; OPT_FEATURE_FUSES_OVERRIDE_DISABLE 0x8203f0 = 0
FEAT_PLM 0x823804 = 0xffffff8f
SS0 0x82381c = 0x27520141; SS1 0x823820 = 0x00000005; READOUT_1 0x823818 = 0x00400080
FEAT sweep: 0x823808=0x01100282, 0x82380c=0x00888888, 0x823810=0x002aaaaa, 0x823814=0x00000233
```

## Why GA104 `2487` looks like the best GA104 testbed
- GA104 full die = 24 TPC / 48 SM; this card = 14 TPC / 28 SM. The 10 missing TPCs sit at exactly the two layers the Turing work addressed:
  - **GPC layer:** GPC0 and GPC1 are `STATUS_OPT_GPC`-disabled rows (`OPT_GPC_DISABLE=0x3`, 8 TPC total).
  - **TPC layer:** GPC2.TPC0 and GPC3.TPC0 are healthy OPT cuts (`OPT=0x1` each, no DEF/CP/RECONF marker).
- The per-GPC `TPC_GPCx_DEFECTIVE`, `TPC_GPCx_DISABLE_CP`, `RECONF` and `OVR` arrays read **0 for all six GPCs, including the disabled rows**, and `TPC_RECFG_G100` is 0 for GPC0..5. `OPT_GPC_DEFECTIVE=0`, `GPC_DISABLE_CP=0`.
- Other GA104 data points in tree are 23/24 (`2484` 3070: one healthy OFF) or 24/24-ish; `2487` is the only GA104 SKU shape with two whole-GPC rows plus two healthy single TPC cuts, which makes it the richest test for the GPC layer.
- **Caveat I'm aware of:** DEF/CP/RECONF=0 in the OPT arrays is not a defect-free certificate; a hard fuse-level cut could still exist that only the fuse array knows about. So 8 of the 10 TPCs are *potential*, not proven recoverable; 28→48 SM is an upper bound, not a promise. n=1 sample.

## Payload offset compatibility (GA104 vs GA102 six-write payload)
The six-write payload built with `falcgen synth --family ga102 --gate six` writes these words. All six exist on this GA104 with the same stock pre-write values I'd expect on GA102:
```
payload write        GA104 stock readback   note
0x00823804=0xffffffff  0xffffff8f            FEAT_PLM
0x008200d8=0xffffffff  0xffffff8f            PLM gate
0x008200d0=0xffffffff  0xffffff8f            PLM gate
0x008200e0=0xffffffff  0xffffff8f            PLM gate
0x00821058=0x0         0x00000001            SECURE_FUSE_RESENSE_DIS (currently 1)
0x00820760=0x0         0x0000000f            GPC0 word; full 0x820760+4g array = 0x0f 0x0f 0x01 0x01 0 0
```
`0x820760+4g` lines up exactly with the per-GPC TPC disable masks (`STATUS`/`OPT` row), and `0x821058`/`0x820084`/`0x820760` are the same offsets already probed in the GA104 `2484` runs in #169. So I'd expect the payload gates to open identically on GA104; please confirm or tell me what needs validating.

Also relevant: GA104 is not an unknown to the project — #169 comments already have `2484` probe results (`0x821058=1`, `CMD_SENSE_CTRL` no-op, OVR has no effect on `STATUS_OPT`, `DEBUGCTRL` writes don't latch), and `2487` has two unlocked samples (`D#253`). This request does not assume the DSOV wall is solved — it asks for GA104 to be a first-class target for the same experimental probe so evidence accumulates.

## What blocks this today (as I understand the tree)
1. `GA10X_TPC_LAYOUTS` in `loader/src/cmp_fuse_core.rs` has exactly one entry: GA102 (`die_id 0xB72`). GA104 hits the early TPC-EDIT gate in `tx.rs` (before `claim_guards`/PLM/SS), returns `ETpcUnsupported`, and the transaction is skipped with zero writes. So a `2487` owner can't run the probe *and* loses the SS unlock if they set the keys.
2. The GA10x arm accepts only explicit `tpc_unlock`/`tpc_lock`; `auto` and `gpc_unlock` are refused (`UnlockUnsupported`), and `gpc_unlock` is Turing-only.
3. The `0x821058`/DSOV gate (documented in rc6 notes) — unchanged; this card reads `0x821058=1`, DSOV bit0=1.

## What I'm asking for
1. **Register GA104.** Add `TpcDieLayout { name: "GA104", die_id: 0xB74, gpcs: 6, tpcs_per_gpc: 4, bank: TpcBankKind::Ga10x }` plus the GA104 per-GPC DEF/CP field table. The addresses are visible in this `ssdiag` output:
```
GPC       0        1        2        3        4        5
DEF   0x8205c8 0x820508 0x82050c 0x820514 0x820564 0x8205ac
CP    0x820230 0x820504 0x8205f4 0x8205a0 0x8204c4 0x8204cc
```
With that, explicit `tpc_unlock=GPC0.TPC0` on `2487` would reach the existing `run_tpc_edit` path and produce an archived `loader.log` readback — even a `ResenseBlocked`/`ResenseNoEffect` verdict is a real GA104 data point, and SS/Quadro/ReBAR would no longer be lost.

2. **GPC layer for GA10x, or a documented evidence target.** `2487` has two `STATUS_OPT_GPC`-disabled rows that contain healthy `[OFF]` TPCs with `OPT_GPC_DEFECTIVE=0`, `GPC_DISABLE_CP=0`, `TPC_GPCx_DEFECTIVE=0`, `RECONF=0`. A refused/no-op run with the payload gates open would answer whether `OPT_GPC_DISABLE`, `OPT_GPC_DISABLE_CP`, `OPT_GPC_DEFECTIVE`, `CTRL_OPT_GPC` are honoured on GA104 and whether a post-edit FLR re-latch path exists there. If maintainers prefer to keep `gpc_unlock` Turing-only until the DSOV gate moves, a note on what readback would justify a GA104 experimental GPC arm is enough.

3. **Payload scope.** Confirm whether the six-write payload is GA10x-wide or GA102-only. The offsets read above look family-shared, and `0x24xx` already routes to the `ga102` asset family; if the payload itself is die-gated differently, please say what would need validating.


FULL DISCLOSURE: This was written with DeepSeek V4.1 Flash 1214 so some things might be wrong

### 期望改进 / Desired improvement

To Unlock The Disabled GPCS and TPCs

### 相关版本、文档与参考资料 / Versions, documentation and references

[GA104.txt](https://github.com/user-attachments/files/37040030/GA104.txt) This is the full ssdiag dump.

### 替代方案与补充信息 / Alternatives and additional context

_No response_