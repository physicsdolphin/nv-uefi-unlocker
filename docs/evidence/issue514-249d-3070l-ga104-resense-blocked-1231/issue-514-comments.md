# Issue #514 comments

## Comment 1 — @YMSWSWDZ — 2026-12-31T14:02:46Z

Attaching the raw evidence archive (`nvuu-ga104-249d-evidence-issue514.zip`, 95,019 B, SHA-256 `2d2a7f81d4081b96e3c1e25c1acb1e95a8fb0e24db9b45c6cefb10f130e2850e`) for Run A–D and the ssdiag dumps referenced in the report above:

- `runA-1527-stock-diag-six-write.log` — official diag loader + six-write payload; `DIE unknown die_id=0x000` → Preflight
- `runA2-1553-f12-abort.log` — F12 at confirm prompt → ABORT, zero GPU writes
- `runB-1556-v1-six-write-resenseblocked.log` — custom v1 loader (GA104 die 0xB74) + six-write → `DIE GA104`, `GA10X-RESENSE 0x821058=0x1` → ResenseBlocked
- `runC-1605-v1-59write-resenseblocked.log` — custom v1 + 59-write fallback (all OPTB PLMs `0xffffffff`) → `0x821058=0x1` → ResenseBlocked
- `runD-1637-v2-senseprobe-resensenoeffect.log` — custom v2 sense-probe + 59-write: L0 write0 to `0x821058`/`0x820084` rejected (read-back 1); forced sense `armed_rb=0x0`, `FUSE_CTRL after_cmd=0xe0040000 nonidle=false`, `shadows_changed=0`, `DSOV=0x1` → ResenseNoEffect; STATUS/OPT/DEF unchanged
- `ssdiag-baseline-20261230.txt` — stock read-only ssdiag 0.9.13 dump (20/24 TPC = 40/48 SM)
- `ssdiag-after-20261231-runA.txt` — read-only ssdiag 0.9.13 after Run A (SS0=0x88888888 / SS1=0x8 / READOUT_1=0, TPC still 20/24 = 40/48 SM)

No edits to the raw logs; `README.txt` inside maps each file to its run. Thanks!

[nvuu-ga104-249d-evidence-issue514.zip](https://github.com/user-attachments/files/37054984/nvuu-ga104-249d-evidence-issue514.zip)
