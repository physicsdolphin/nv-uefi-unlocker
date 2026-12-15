# preserve-log arm — QEMU/OVMF smoke (2026-12-10)

Purpose: validate the new `preserve_log` debug arm on the EDK2 FAT driver
family (OVMF) before it touches the bench stick: at loader start, the
previous boot's `\loader.log` is renamed to `\loader-YYYYMMDD-HHMM.log`
(never copied), so a hang log survives the next boot on the same stick.

## Setup

- Binary: default (read-only) `loader.efi` v2.2.1 built 2026-12-10 with the
  preserve-log arm (the arm lives in `logging::open_fresh_log`, before the
  fresh log is created).
- Firmware: `sim/qemu/edk2-x86_64-code.fd` (OVMF); q35, xHCI + USB-storage
  exposing a 64 MiB FAT32 image; serial to a file; QEMU killed at timeout
  (not shut down — the log must survive an ungraceful end).
- Image seeded with a sentinel `\loader.log` and the marker
  `\tx-preserve-log.txt`. Two consecutive boots on the same image.

## Observed

Run 1 (`serial-run1.log`):

```
[108ms] log file \loader.log opened on boot volume
[113ms] PRESERVE-LOG: previous log renamed to \loader-20261209-1748.log (40 bytes)
```

Image after run 1:

```
loader-20261209-1748.log   40 B    OLD-BOOT-LOG-SENTINEL 2026-12-09 23:59
loader.log              13304 B    [108ms] INFO ... log file \loader.log opened ...
```

Run 2 (`serial-run2.log`, same image):

```
[108ms] log file \loader.log opened on boot volume
[113ms] PRESERVE-LOG: previous log renamed to \loader-20261209-174851.log (13304 bytes)
```

Image after run 2:

```
loader-20261209-1748.log      40 B    sentinel (untouched)
loader-20261209-174851.log 13304 B    run 1's log (same-minute retry: HHMM)
loader.log                 13512 B    run 2's log
```

## Conclusions

- The rename is byte-preserving: the sentinel came back 40/40 bytes, and run
  1's 13,304-byte log came back intact under the timestamped name.
- A fresh `\loader.log` opens normally with the arm active — the arm does not
  change the run's log path.
- Consecutive boots each preserve their predecessor; the same-minute
  collision retry (`HHMM` → `HHMMSS`) works.
- QEMU's RTC is UTC, so the names are UTC stamps (17:48 UTC = 01:48 local
  UTC+8); the arm uses `uefi::runtime::get_time()` with no timezone
  conversion, so on the bench the names are firmware RTC time.

## Notes / limits

- EDK2's FAT rename is "remove old dirent + create new dirent + clone", not an
  in-place name edit (`FatSetFileInfo` in `FatPkg/EnhancedFatDxe/Info.c`).
  The failure mode is a full root directory: the old dirent is already gone
  when the create fails. The arm degrades explicitly: rename failure falls
  back to the historical "delete stale log" path, so a boot never goes
  log-less because of it. Root-dir exhaustion is not realistic on the bench
  stick (1.9 GiB FAT32, a handful of files).
- Ablation `tx-log-commit.txt` (issue #122 level 2): on OVMF that marker alone
  makes `open_fresh_log` fail ("log file unavailable; open failed"), with or
  without preserve-log. Pre-existing OVMF/EDK2 reopen behaviour, unrelated to
  this arm; the bench default (`log_commit = 0`) logs fine.
- This validates the EDK2 FAT path only; the bench's AMI FAT driver still
  needs one real run (the arm leaves one `PRESERVE-LOG:` line in the log).

## Reproduce

```
python docs/evidence/preserve-log-qemu-smoke/harness.py 80
# optional ablations: append "nopreserve" or "commit"
```

Requires QEMU for Windows (`C:\Program Files\QEMU`), WSL with mtools, and the
read-only build at `target/x86_64-unknown-uefi/release/loader.efi`.
