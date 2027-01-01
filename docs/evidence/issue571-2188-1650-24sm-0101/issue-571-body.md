First data point I could find for the desktop TU116 `2188` on Linux, and for the open stack (nouveau + GSP-RM 570, Mesa NVK) on any unlocked card. Full die recovered, every SM checked for correct results, before/after numbers from the same machine.

### 工具版本 / Tool version

Built from `main` at 36ee1616977a6b4d58138b9e39271c00e1e38bd6 (contains 3aac869, the #536 fix), `cargo efi-tx --locked`, rustc 1.101.0, no local changes. `cargo test -p sim --test cmp_fuse`: 82 passed.

### GPU 与平台 / GPU and platform

- MSI GeForce GTX 1650 D6 VENTUS XS OCV1, 4 GB GDDR6, no modifications. TU116 A1 (`PMC_BOOT_0=0x168000a1`), `10de:2188`, SUBSYS `1462:8d97`, VBIOS `90.16.5b.00.23`, PCIe 3.0 x16
- AMD Athlon X4 840, BIOSTAR Hi-Fi A70U3P (BIOS 2015-10-19, AMI, UEFI 2.31), 8 GB RAM
- NixOS 26.11, Linux 7.3.5 (CachyOS patches), nouveau with GSP-RM 570.144, Mesa 26.3.3 (NVK)
- Single GPU, no monitor, no keyboard. Secure Boot off, CSM present, BAR1 256 MiB

### 操作过程 / Procedure

`make-usbroot.sh --family 16 --skip-gsp-check --auto-run 10 --chain-target systemd` with the locally built loader and assets, then `tx.ini`:

```ini
i_know_what_i_am_doing = 10
chain_target = \EFI\systemd\systemd-bootx64.efi
gpc_unlock = all-off
tpc_unlock = all-off
preserve_log = true
```

Old 2 GB microSD card in a reader that only enumerates at 12 Mbit/s, GPT with an EFI system partition (FAT32). No keyboard or monitor involved: `efibootmgr -C` (entry outside `BootOrder`) plus a one-shot `BootNext` from Linux, then a reboot. Side effect of the firmware: it added its own entry for the reader and put ours into `BootOrder` as well, both behind the OS entry, so the normal path did not change.

### EFI 执行结果 / EFI execution result

Green on the first attempt, 18.7 s from start to the OS loader, 10 s of that the countdown.

| | GPC0 | GPC1 | GPC2 | TPC | SM | CUDA |
|---|---:|---:|---:|---:|---:|---:|
| stock | 0 (whole row off) | 3 (`TPC0` off) | 4 | 7 | 14 | 896 |
| unlocked | 4 | 4 | 4 | 12 | 24 | 1536 |

No `[DEF]` block on this card. It is the same pattern as in #487.

```
TPC-EDIT: PLAN auto=all-off ... resolved_unlock=[0xf,0x1,0x0,...] changed=true
TPC-EDIT: GPC-LEVEL DISABLE before=0x1 after=0x0 CP before=0x0 after=0x0 DEF before=0x0 after=0x0
TPC-EDIT: PES OPT before=0x3 after=0x0 ... STATUS0..6=[0x7,0x4,0x4,...]->[0x4,0x4,0x4,...]
TPC-EDIT: STATUS before=[0x3f,0x31,0x30,...] after=[0x30,0x30,0x30,...] active_tpcs=7->12 active_sms=14->24 STAT_GPC before=0x39 after=0x38 PTOP_FS before=0x3f after=0x1c
TPC-EDIT: DEFECTIVE before=[0x0,0x0,0x0,...] DISABLE_CP before=[0x0,0x0,0x0,...]
TPC-EDIT: RESULT OK - active TPC 7 -> 12, SM 14 -> 24
POST-FLR-TU11X: GPC-TPO VERIFIED active_gpcs=3 (GR_TOPO=0x4020003 RING_ENUM_GPC=0x3 STAT_GPC=0x38 shadows preserved across reset)
FINAL: transaction complete, all DMA released, bridge BME restored
```

### 系统内验证 / In-OS verification

- nouveau initialises normally, no new kernel messages. `NOUVEAU_GETPARAM_GRAPH_UNITS`: `0x702` (2 GPC, 7 TPC) before, `0xc03` (3 GPC, 12 TPC) after
- NVK `shaderSMCount`: 14 before, 24 after
- A Vulkan compute shader that records `gl_SMIDNV` for every invocation: work landed evenly on SM IDs 0–23, every result bit-identical to the stock run
- 10 minutes of three loads at once (per-SM math, math + reads spread over 1 GiB of VRAM, bus copies both ways): 37.4 to 37.7 million invocations on each of the 24 SMs, 0 wrong; 819 GB over PCIe, 16.4 GB each way of it compared word by word, 0 wrong; link at 8 GT/s x16 throughout
- **An ordinary warm reboot without the loader returns to stock** (`BootCurrent` = the OS entry, `GRAPH_UNITS` `0x702` again). `docs/headless-operations.en.md` §5 lists this as untested; on this machine the loader has to run on every boot
- Not verified: `diag-unlock.py` (this kernel has `CONFIG_IO_STRICT_DEVMEM=y`), display output, games, temperature and power (nouveau does not expose them for this card)

### 性能对比 / Performance comparison

Own Vulkan compute test, same binary, same machine, same day, stock clocks.

| | stock, 14 SM | unlocked, 24 SM | change |
|---|---:|---:|---:|
| FP32 FMA, 40 s average | 2.515 TFLOPS | 3.990 TFLOPS | +59 % |
| VRAM copy, read + write | 161.6 GB/s | 170.2 GB/s | +5 % |

The stock column was measured after the unlocked one, with the card already warm; a cold 20 s stock run gave 2.542 TFLOPS, which makes it +57 %. 71 % more cores give less than 71 % more throughput, so the clock drops by 7 to 8 % under this load, presumably at the board's power limit.

### 原始证据 / Raw evidence

Full `loader.log` in the next two comments (591 lines, folded). Only the partition GUID of the system disk is redacted.

### 限制条件与相关记录 / Limitations and related reports

One card, one unlock. Same chip: #487 (also 24 SM), #536 (18 SM, two defective TPCs; the fix for it is in this build, but this card has no defective block, so it does not exercise that path).

One observation I cannot explain for certain: `LaneErrStat` of the root port was 0 on a stock boot, also under load, and had all 16 lanes flagged when read at the end of the unlocked session. I did not clear it between the loader and the load test, so either could have set it. The card's own AER and lane status stayed clean.

The build, the tests and this report were done by an AI agent (Claude Code, Opus 5.6 Max).
