# PR #411 — Supermicro SYS-7049GP-TRT (Dual Xeon Scalable Multi-Root) + 4× RTX 2080 Ti 22GB (`10de:1e04`): Multi-Root Root Port Stage B ReBAR & Pre-SBR Sibling xHCI Disconnect

Source: [PR #411](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/411)
Archived: 2026-12-30

## Summary

Four-stage controlled A/B hardware evidence captured on a dual-socket Xeon Scalable multi-root server (`Supermicro SYS-7049GP-TRT` / `X11DPG-OT-CPU`, AMI BIOS `4.6` 2025-03-28, Ubuntu 22.04 `6.8.0-149-generic`, NVIDIA `580.178.04` GSP, `NVreg_DynamicPowerManagement=0x00`) with 4× modded RTX 2080 Ti 22GB (`10de:1e04`, TU102, VBIOS `90.02.30.00.39`) on isolated non-bus-0 CPU PCIe Root Ports (`17:00.0`, `3a:00.0`, `85:00.0`, `ae:00.0`):

1. **`01-stock-rc6-refused.log`** — Stock `v2.3.0-rc6` (`rebar = auto`, `rebar_realloc = best-effort`):
   - All 4 GPUs refused at Stage B with `REBAR-PLACE: REFUSED - bridge chain (1 level(s)) is not a valid root-reachable nested chain; zero writes` because `rebar_place.rs` required `primary == 0`, even though `_CRS` + DXE GCD resolved 256 GiB high-MMIO pools per root bridge (`fits=true`).
   - Also documents the pre-fix segment-global `PLATFORM-ROOTBRIDGE` output listing memory descriptors from multiple root complexes in segment 0 and `PLATFORM-ACPI: root bridge 00:00.0`.
2. **`02-commit1-only-ebs-hang.log`** — Multi-root Root Port fix only (single-GPU `18:00.0=11/9`, no pre-SBR sibling disconnect):
   - Stage B expanded `17:00.0` PF window to `[0x384000000000, 0x3848020fffff]`, placed BAR1 at `0x384000000000`, relocated BAR3 and `18:00.2` BAR0/BAR3 (`0x387ff2000000 -> 0x384802000000`, `0x387ff2040000 -> 0x384802040000`), and exited cleanly via `exit_fw = true`.
   - GRUB menu displayed normally, then the machine hung immediately on a black screen when GRUB called `ExitBootServices()` (no Linux journal entry written), because UEFI `XhciDxe` still owned `18:00.2` (`10de:1ad6`, class `0x0c0330`, `pre_cmd=0x0146`) across GPU-SBR and Stage B BAR0 relocation.
3. **`03-review-hardened-5fb97ad-4gpu-verbose.log`** — Full review-hardened PR branch (`5fb97ad`, TX build `SHA-256: 2c6617c1459a9ae52068f10a7b2dbcd2fe25061aa5b38b2e4606a31090564621`, `output = normal`, `console = off`, `exit_fw = true`, all 4 GPUs `rebar = auto`):
   - **Bus-scoped root-bridge config**: preloaded each GPU's own covering root bridge (`17:00.0`, `3a:00.0`, `85:00.0`, `ae:00.0`) rather than `00:00.0`.
   - **Bus-scoped `root_bridge_pools()`**: skipped all 7 sibling root complexes in segment 0 (`segment 0 handle skipped for bus 0x18/0x3b/0x86/0xaf (sibling root complex bus range)`), leaving only the covering root bridge's prefetchable descriptor in `host_pools`.
   - **Post-open sibling disconnect + `Exclusive` probe**: opened parent port & logged `pre-SBR port state` first, then disconnected and verified all 12 sibling functions across all 4 cards (`disconnect=Ok(()) exclusive_probe=Ok(())`) immediately before `sbr_cycle(&port)`.
   - Placed 32 GiB BAR1 on all 4 cards (`0x3840/3880/3940/3980_0000_0000`), applied full TU10x 12-write unlock (`SS + Quadro + tpc_unlock = all-off`), completed in `19.6 s` (`19632 ms`), exited cleanly via `exit_fw = true`, and booted straight into Ubuntu hands-free (`BootOrder: 0000,0004,...`).
4. **`04-persistent-bootorder-4gpu-ultrafast.log`** — Hands-free persistent `BootOrder: 0000,0004,...` with `output = ultrafast`, `console = off`, `exit_fw = true` (`17.9 s` / `17911 ms` total UEFI runtime for all 4 GPUs).
5. **`05-in-os-readback.txt`** — Live in-OS verification after `03-review-hardened-5fb97ad-4gpu-verbose.log`:
   - `lspci -vv`: all 4 Root Ports (`17:00.0`, `3a:00.0`, `85:00.0`, `ae:00.0`, `Express (v2) Root Port`) expanded to `32801M`; all 4 GPUs `Region 1 [size=32G]` and `BAR 1: current size: 32GB`.
   - `nvidia-smi -q`: all 4 GPUs `BAR1 Memory Usage Total: 32768 MiB`.
   - `lspci -k`: all 4 sibling audio (`snd_hda_intel`) and USB-C xHCI (`xhci_hcd`) controllers cleanly bound in Linux; `dmesg` 0 `Xid` / `NVRM` / `xhci` errors.
   - CUDA readback: `0000:3B:00.0 = 72 SM`, `0000:18:00.0 = 70 SM`, `0000:86:00.0 = 70 SM`, `0000:AF:00.0 = 70 SM` (`21.48 GiB` usable VRAM on all 4 cards).

## Platform & Config

| Item | Value |
| --- | --- |
| Platform | Supermicro `SYS-7049GP-TRT` (`X11DPG-OT-CPU`), AMI BIOS `4.6` (2025-03-28), 2× Intel Xeon Gold 8259CL |
| BIOS settings | Boot mode `UEFI`, `Above 4G = Enabled`, `MMIO High Base = 56T`, `MMIO High Granularity = 256G`, Secure Boot OFF |
| GPUs | 4× modded RTX 2080 Ti 22GB (`10de:1e04`, TU102, VBIOS `90.02.30.00.39`) behind Root Ports `17:00.0` (`18:00.0`), `3a:00.0` (`3b:00.0`), `85:00.0` (`86:00.0`), `ae:00.0` (`af:00.0`) |
| OS / Driver | Ubuntu 22.04 (`6.8.0-149-generic`), NVIDIA `580.178.04` (GSP firmware `580.178.04`), `NVreg_DynamicPowerManagement=0x00` |
| `\tx.ini` | `exit_fw = true`, `quadro = true`, `tpc_unlock = all-off`, `rebar = auto`, `rebar_realloc = best-effort`, `console = off` (`output = normal` in `03`, `output = ultrafast` in `04`) |

## Redaction Note

Only the local ESP GPT partition GUID in `01-stock-rc6-refused.log` (`sig...` / `sig2:...`) was replaced with `<REDACTED-ESP-GUID>`. All PCI/ACPI/MMIO/BAR/register/SM values are verbatim hardware readbacks.
