# AD103 RTX 5000 Ada Laptop (`10de:2730`) 76 -> 78 SM, 2026-12-29

Raw evidence for a hardware report: Dell Precision 5680, Windows 11 25H2, driver 616.92, loader v2.3.0-rc5, ssdiag 0.9.12.
`GPC0.TPC0` (RECONF cut) was re-enabled with `--ovr-race --sync-wpr`. Runs 1 and 2 crashed within about three minutes.
Run 3 logged no GPU driver errors from 13:55 to 15:02 (67 minutes). That window covers four minutes idle, three short compute
checks and seven 3DMark runs. A long stress test, sleep and resume were not tested.

**Payload:** `v67-ad102-feat-reconf-open.bin` from the `v2.3.0-rc-ampere-diag` release (64,000 bytes, SHA-256
`70ccc1cee0ab39667b08c031c1ae72f3847b74039de277d13fcfb7bbf6241560`), copied to the stick as `v67-ad102-four-plm.bin`.
Loader rc5 pins a different default image under that name, so the `PROVENANCE MISMATCH` warning for
`fnv1a32=0x21859b7e` in the loader log is expected. It is not a foreign or corrupted file.

| File | Content |
|---|---|
| `loader-redacted.log` | EFI stage of run 3 |
| `run1-race-redacted.txt`, `run1-driver-events.txt` | Run 1 (13:26): race output, then the driver events of the TDR at 13:28:56 |
| `run2-race-redacted.txt`, `run2-bugcheck.txt` | Run 2 (13:37): race output, then the bugcheck 0x10E record and stack at 13:38:07 |
| `run3-*.txt`, `run3-startup-task.ps1` | Run 3 (13:55): pre-check, race output, task log, compute check, observation window, and the one-shot startup script |
| `run3-mvolt-log.txt`, `run3-power-under-load.csv` | mVolt+ raising the GPU limit to 174 W at 78 SM, and power sampled under a compute load |
| `gpuz-78sm.png`, `*-78sm-*.png` | GPU-Z and 3DMark in the run 3 boot |
| `*-76sm-*-dec20.png` | Earlier 3DMark results at the stock 76 SM |

Redacted: PnP instance IDs, drive serial numbers, partition GUIDs, the crash report ID. Screenshots are cropped to the application window.
