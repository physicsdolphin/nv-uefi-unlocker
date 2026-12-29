# AD103 RTX 5000 Ada Laptop (`10de:2730`) 76 -> 78 SM, 2026-12-29

Raw evidence for a hardware report: Dell Precision 5680, Windows 11 25H2, driver 616.92, loader v2.3.0-rc5, ssdiag 0.9.12.
`GPC0.TPC0` (RECONF cut) was re-enabled with `--ovr-race --sync-wpr`. Runs 1 and 2 crashed within about three minutes. Run 3 stayed clean.

| File | Content |
|---|---|
| `loader-redacted.log` | EFI stage of run 3 |
| `run1-race-redacted.txt`, `run1-driver-events.txt` | Run 1 (13:26): race output, then the driver events of the TDR at 13:28:56 |
| `run2-race-redacted.txt` | Run 2 (13:37): race output, followed by bugcheck 0x10E |
| `run3-*.txt`, `run3-startup-task.ps1` | Run 3 (13:55): pre-check, race output, task log, compute check, and the one-shot startup script |
| `run3-mvolt-log.txt`, `run3-power-under-load.csv` | mVolt+ raising the GPU limit to 174 W at 78 SM, and power sampled under a compute load |
| `gpuz-78sm.png`, `*-78sm-*.png` | GPU-Z and 3DMark in the run 3 boot |
| `*-76sm-*-dec20.png` | Earlier 3DMark results at the stock 76 SM |

Redacted: PnP instance IDs, drive serial numbers, partition GUIDs. Screenshots are cropped to the application window.
