# Documentation map

[中文](README.md) | [English](README.en.md) · [Project README](../README.en.md) · [FAQ](faq.en.md) · [Compatibility](compatibility.en.md) · [Wiki navigation](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki)

This directory is the canonical documentation. Start with the task table below, then follow the research, development, or evidence indexes. Version-specific details, safety rules, and recovery procedures remain authoritative in the repository.

## I want to…

| Task | Start here |
| --- | --- |
| Check whether a GPU is supported and what unlocks | [Compatibility matrix](compatibility.en.md) · [Turing TPC matrix](turing-tpc-unlock-matrix.md) · [Blackwell status](blackwell-gb20x-status.md) |
| Install, build a USB stick, and boot for the first time | [README: Get started](../README.en.md#get-started) · [FAQ: USB files and options](faq.en.md#usb) |
| Verify the unlock and judge performance gains | [FAQ: no gain after unlock](faq.en.md#gain) · [Theoretical uplift](theoretical-uplift.en.md) |
| The unlock disappears after entering the OS | [FAQ: relock](faq.en.md#relock) · [Linux](faq.en.md#linux) · [Sleep](faq.en.md#sleep) · [Thunderbolt/USB4](faq.en.md#thunderbolt) · [Low memory at handoff](handoff-lowmem.en.md) |
| Secure Boot, CSM, or boot failure | [FAQ: Secure Boot](faq.en.md#secureboot) · [FAQ: cannot boot](faq.en.md#no-boot) · [CSM compatibility](csm-compat.en.md) |
| Recover from a black screen, STOP, or driver error | [FAQ: recovery](faq.en.md#recovery) · [Warm resume entry](warm-resume-entry.md) |
| Configure tx.ini, unattended replay, or staged validation | [tx.ini](tx-ini.en.md) · [Staged transaction workflow](staged-tx-workflow.en.md) · [Headless operations](headless-operations.en.md) |
| Develop, build, or use falcgen / pe-sbat | [Development index](development/README.md) · [CONTRIBUTING](../CONTRIBUTING.en.md) |
| Read research notes, open questions, or raw evidence | [Research index](research/README.md) · [Archive index](archive/README.md) · [evidence/](evidence/) |

## Documentation map

- **User entry points (stable paths)**: [FAQ](faq.en.md), [compatibility matrix](compatibility.en.md), [community success reports](community-success.md), [community hardware and third-party reports](community-reports.en.md), [credits](credits.md), [GSP compatibility](gsp-compatibility.en.md), [CSM compatibility](csm-compat.en.md), [Linux OVR guide](linux-ovr-guide.en.md), [Linux OVR hot reload](linux-ovr-hot-reload.en.md), [theoretical uplift](theoretical-uplift.en.md), [warm resume](warm-resume-entry.md).
- **Configuration and troubleshooting references**: [tx.ini](tx-ini.en.md), [cold values](cold-values.md), [PLM and rate decoding](plm-and-rate-decode.md), [platform resource window preflight](platform-window-preflight.md), [ssdiag platform gates](ssdiag-platform-gates.md), [Blackwell status](blackwell-gb20x-status.md), [Turing TPC matrix](turing-tpc-unlock-matrix.md).
- **Development**: [development index](development/README.md), [falcgen manual](falcgen-manual.md), [gate inventory](gate-inventory.md), [open questions](open-questions.md); tool-specific notes live in [tools/falcgen/README.en.md](../tools/falcgen/README.en.md) and [tools/pe-sbat/README.en.md](../tools/pe-sbat/README.en.md).
- **Research and evidence**: [research index](research/README.md), [archive index](archive/README.md), [evidence/](evidence/) (large; browse by directory or issue number).
- **Assets**: `tools/` contains HTML/SVG/images published by GitHub Pages; keep its path stable for public URLs and README images.

## Maintenance rules

- **Keep entry paths stable.** Documents linked from READMEs, issue templates, release scripts, historical release zips, `evidence/`, or GitHub Pages stay in the `docs/` root. Check all of those references before moving a file.
- **Classify new documents.** User entry points go in the root (with an `.en.md` pair when applicable); development/tool manuals in `development/`; research in `research/`; superseded material in `archive/`. Do not move `evidence/`, `tools/`, or `images/`.
- **One canonical copy.** The GitHub Wiki is only a task-oriented navigation layer; update the repository document first and point Wiki links at stable paths here. Review the Wiki's `Current-Release` and entry pages each release; `GPU-Lookup` is generated from the compatibility matrix and must not be edited by hand: `python tools/gen_wiki_gpu_lookup.py --verified <version> --date <YYYY-MM-DD> --out <wiki>/GPU-Lookup.md`.
- **Check links.** Run `python tools/check_docs_links.py` before committing. Known pre-existing broken links in historical evidence are listed in `tools/docs-link-baseline.txt`.
