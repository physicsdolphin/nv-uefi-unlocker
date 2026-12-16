# ACPI scan raw-dump merge OVMF smoke (2026-12-16)

Host: OVMF/QEMU q35, local smoke harness copy (`.tmp-scan-merge-qemu/`),
loader built from the same tree (`cargo efi`). Stick config:

```ini
i_know_what_i_am_doing = 0
acpi_patch = scan
```

No `\tx-acpi-patch.txt` descriptor file and no `\tx-acpi-dump.txt` marker
(the old dump control arm is removed; its behavior is merged into the
CONFIRM=Proceed scan tier).

Serial evidence (`serial.log`):

- `ACPI-SCAN: READ-ONLY tier armed ... dump raw DSDT/SSDT to \acpi\, classify ...`
- `ACPI-DUMP: dumping firmware ACPI tables to \acpi\ (read-only, scan tier)`
- `ACPI-DUMP: done, 8445 bytes of AML written to \acpi\`
- `ACPI-SCAN: TABLE[0] DSDT BXPC sha256 5830e585... len=8445`
- `ACPI-SCAN: 0 target(s) proposed` with `no GPU anchor found` (negative
  control: no NVIDIA device in QEMU)
- `ACPI-SCAN: report copy written, \acpi\scan.txt`

Guest-side host-visible `usbroot/acpi/dsdt.aml` (8445 B) was present after
the run; vvfat write-back of the later report/index files is unreliable, so
the serial log is the authoritative record (same caveat as prior QEMU
evidence). Zero ACPI table writes, zero GPU writes.
