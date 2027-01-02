## Comment 1 — physicsdolphin @ 2027-01-01T15:30:41Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/558#issuecomment-8284387248

感谢双机详细报告。已归档到 [docs/evidence/issue558-1e07-1e04-2080ti-dual-0101/README.md](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/evidence/issue558-1e07-1e04-2080ti-dual-0101/README.md) 并同步兼容性/社区报告/TPC 矩阵：机位 1 Z690 2080 Ti `1e07` 34→36 TPC / 68→72 SM；机位 2 X299 22GB 改卡 `1e04` 34→35 TPC / 68→70 SM + Scorpions ReBAR 32 GiB BAR1 及性能数据。

由于两机原生 ReBAR 都在 `GPU-SBR` 硬挂死（属于 ReBAR 不接受 SBR 的前置挂点，和 SBR 后 sibling 恢复不是同一问题），本 issue 暂时**保持打开**作为 SBR 挂点跟踪项；若后续补充当轮 loader.log / tx.ini 或新构建对比，欢迎继续贴。


## Comment 2 — iCassius @ 2027-01-01T16:06:23Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/558#issuecomment-8285106315

补充机位 2（**MSI X299 SLI PLUS MS-7A93 + RTX 2080 Ti 22GB 10de:1e04**）触发 GPU-SBR 硬挂死当轮的完整 	x.ini 与原始 loader.log（机位 1 MSI Z690 当轮硬 Reset 后内置 NVMe FAT32 分区 loader.log 未落盘，故仅提供 X299 这份完整现场日志）。

### 当轮 	x.ini
```ini
# nv-uefi-unlocker Linux RTX 2080 Ti 22GB (10de:1e04): Tensor + TPC 70 SM + ReBAR 32GB
tpc_unlock = all-off
rebar = auto
rebar_realloc = best-effort
rebar_then_tx = true

# Pin Ubuntu shim on nvme0n1p1 ESP
chain_target = \EFI\ubuntu\shimx64.efi
chain_target_disk = e03ac0cb-9e2f-4193-80e3-71c3dfea0cc8
```

### 挂点摘要
- 日志在第 526 行（19063ms）对父根口 ^@000:16:00.0 执行 GPU-SBR 瞬间彻底停滞，画面持续黑屏无法进入系统，只能硬 Reset 恢复（注：原始文件末尾第 527 行有一小段前一次较长日志被覆盖残留的 22898ms] ... DMA alloc 碎片，以下折叠日志已剔除该残行）。
- 后续若推出免 SBR（例如 Turing Config-space ^@x610/^@xbc0 路线）或针对 MSI SBR 修复的测试构建，我可以随时在这两台 MSI 机位上帮忙实机对比测试。

<details>
<summary>完整原始 loader.log（X299 GPU-SBR 挂死当轮，526 行）</summary>

```text
[    135ms] INFO : loader::logging: log file \loader.log opened on boot volume
[    170ms] INFO : loader::logging: nv-uefi-unlocker v2.3.0-rc6 (tx builds carry the gated transaction; readonly = console output only)
[    183ms] INFO : loader::logging: CONSOLE: console = auto - slow-GOP auto detection armed (median > 100 ms/line over 16 mirrored console lines switches the mirror off; file log continues)
[    185ms] INFO : loader: BOOT: logger init returned, main continuing
[    197ms] INFO : loader::config: INI: \tx.ini present and honored; marker files remain valid for every arm not set here (docs/tx-ini.md)
[    199ms] INFO : loader: BOOT: diag7 log-commit=0 (0=v2.1.9 default, 1=+marker Close, 2=+create Close; auto-degrades to 0 if the reopen chain refuses)
[    213ms] INFO : loader: WATCHDOG: disabled
[    225ms] INFO : loader::banner: ==================================================
[    226ms] INFO : loader::banner:  nv-uefi-unlocker v2.3.0-rc6 (built Tue 2026-12-29 19:08:06 +08:00)
[    240ms] INFO : loader::banner:  ** TX BUILD: CONTAINS GPU-WRITE PATHS **
[    246ms] INFO : loader::banner:  transaction: claim->gfw->fwsec->booter->selectors->flr
[    247ms] INFO : loader::banner: ======== PRESS SPACE or ENTER to CONTINUE ========
[    249ms] INFO : loader::banner: ======== PRESS SPACE or ENTER to CONTINUE ========
[    250ms] INFO : loader::banner: ======== PRESS SPACE or ENTER to CONTINUE ========
[    251ms] INFO : loader::banner:   other key or 30s no-key = ABORT; unlocks NOTHING
[    252ms] INFO : loader::banner:   other key or 30s no-key = ABORT; unlocks NOTHING
[    265ms] INFO : loader::banner:   other key or 30s no-key = ABORT; unlocks NOTHING
[    266ms] INFO : loader::banner:  armed: \i_know_what_i_am_doing.txt = 5s auto-run, any key aborts
[    268ms] INFO : loader::banner:  multi-GPU: no marker = every supported card in order;
[    269ms] INFO : loader::banner:             \tx-select-bdf.txt (bb:dd.f) pins exactly one
[    270ms] INFO : loader::banner:  failure = emergency FLR (per card; the next card still runs)
[    283ms] INFO : loader::banner: ==================================================
[    284ms] INFO : loader::banner: PHASE: CONFIRM
[    297ms] INFO : loader::pci: DIAG-CONSOLE-OUT: handle Handle(0x48fafb18) has no device path
[    314ms] INFO : loader::pci: DIAG-CONSOLE-IN: handle Handle(0x48fafb18) has no device path
[    332ms] INFO : loader::pci: DIAG-BOOTVOL: device Handle(0x47b1c498) uart=false anchor=0000:00:14.0 = 8086:a2af dp=02010c00d041030a0000000001010600001403050600150003050600020004012a000100000000080000000000000000000200000000a368c061ff24c144a79a...
[    356ms] INFO : loader::chainload: EARLY: reconnect pass over 188 PciIo handles (NVIDIA display skipped)
[    510ms] INFO : loader::chainload: EARLY: reconnect skipped on NVIDIA display Handle(0x47f53e18)
[    541ms] INFO : loader::chainload: EARLY: reconnect pass done
[    596ms] INFO : loader::keywait: INPUT-SETTLE: ConIn reset ok
[    602ms] INFO : loader::keywait: INPUT-SETTLE: drained 0 buffered key(s)
[    909ms] INFO : loader::keywait: INPUT-SETTLE: settle done after 300 ms, discarded 0 key(s), quiet 300 ms, 0 swallowed after suppression
[    933ms] INFO : loader::preflight: PREFLIGHT: CSM not detected (pure UEFI boot)
[    939ms] INFO : loader: CONFIRM: no armed marker - Space/Enter/30s confirm semantics
[  13708ms] INFO : loader::keywait: CONFIRM: Space pressed, proceeding
[  13726ms] INFO : loader::pci: PHASE: ENUMERATE (read-only)
[  13744ms] INFO : loader::pci: ENUMERATE: 188 PciIo handles
[  13750ms] INFO : loader::pci: PCI 0000:00:00.0 8086:2020 class 000600
[  13756ms] INFO : loader::pci: PCI 0000:00:04.0 8086:2021 class 000880
[  13762ms] INFO : loader::pci: PCI 0000:00:04.1 8086:2021 class 000880
[  13768ms] INFO : loader::pci: PCI 0000:00:04.2 8086:2021 class 000880
[  13774ms] INFO : loader::pci: PCI 0000:00:04.3 8086:2021 class 000880
[  13779ms] INFO : loader::pci: PCI 0000:00:04.4 8086:2021 class 000880
[  13785ms] INFO : loader::pci: PCI 0000:00:04.5 8086:2021 class 000880
[  13790ms] INFO : loader::pci: PCI 0000:00:04.6 8086:2021 class 000880
[  13796ms] INFO : loader::pci: PCI 0000:00:04.7 8086:2021 class 000880
[  13801ms] INFO : loader::pci: PCI 0000:00:05.0 8086:2024 class 000880
[  13806ms] INFO : loader::pci: PORT-DIAG: 0000:00:05.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  13828ms] INFO : loader::pci: PCI 0000:00:05.1 empty slot (vendor 0xffff)
[  13833ms] INFO : loader::pci: PCI 0000:00:05.2 8086:2025 class 000880
[  13840ms] INFO : loader::pci: PCI 0000:00:05.4 8086:2026 class 000800
[  13845ms] INFO : loader::pci: PORT-DIAG: 0000:00:05.6 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  13868ms] INFO : loader::pci: PCI 0000:00:05.6 empty slot (vendor 0xffff)
[  13874ms] INFO : loader::pci: PORT-DIAG: 0000:00:07.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  13897ms] INFO : loader::pci: PCI 0000:00:07.0 empty slot (vendor 0xffff)
[  13903ms] INFO : loader::pci: PORT-DIAG: 0000:00:07.4 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  13926ms] INFO : loader::pci: PCI 0000:00:07.4 empty slot (vendor 0xffff)
[  13932ms] INFO : loader::pci: PORT-DIAG: 0000:00:07.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  13955ms] INFO : loader::pci: PCI 0000:00:07.7 empty slot (vendor 0xffff)
[  13961ms] INFO : loader::pci: PCI 0000:00:08.0 8086:2014 class 000880
[  13967ms] INFO : loader::pci: PCI 0000:00:08.1 8086:2015 class 001101
[  13972ms] INFO : loader::pci: PCI 0000:00:08.2 8086:2016 class 000880
[  13978ms] INFO : loader::pci: PCI 0000:00:14.0 8086:a2af class 000c03
[  13983ms] INFO : loader::pci: PCI 0000:00:14.2 8086:a2b1 class 001180
[  14000ms] INFO : loader::pci: PCI 0000:00:16.0 8086:a2ba class 000780
[  14005ms] INFO : loader::pci: PCI 0000:00:17.0 8086:a282 class 000106
[  14010ms] INFO : loader::pci: PCI 0000:00:1b.0 8086:a2e7 class 000604
[  14015ms] INFO : loader::pci: PORT-DIAG: 0000:00:1b.0 buses=0x00010100 pmcsr=Some(0) lnkctl=Some(0) lnksta=Some(4097) lnkcap=Some(292650051) bcr=Some(16) | D0 ldis=0 LA=0 spd=x1 w=x0 secbus=0x01
[  14038ms] INFO : loader::pci: PCI 0000:00:1b.4 8086:a2eb class 000604
[  14044ms] INFO : loader::pci: PORT-DIAG: 0000:00:1b.4 buses=0x00020200 pmcsr=Some(0) lnkctl=Some(0) lnksta=Some(28739) lnkcap=Some(359821379) bcr=Some(16) | D0 ldis=0 LA=1 spd=x3 w=x4 secbus=0x02
[  14067ms] INFO : loader::pci: PCI 0000:02:00.0 19e5:0123 class 000108
[  14072ms] INFO : loader::pci: PCI 0000:00:1c.0 8086:a290 class 000604
[  14078ms] INFO : loader::pci: PORT-DIAG: 0000:00:1c.0 buses=0x00030300 pmcsr=Some(0) lnkctl=Some(64) lnksta=Some(28707) lnkcap=Some(24264739) bcr=Some(16) | D0 ldis=0 LA=1 spd=x3 w=x2 secbus=0x03
[  14102ms] INFO : loader::pci: PCI 0000:03:00.0 1b21:2142 class 000c03
[  14108ms] INFO : loader::pci: PCI 0000:00:1c.2 8086:a292 class 000604
[  14114ms] INFO : loader::pci: PORT-DIAG: 0000:00:1c.2 buses=0x00040400 pmcsr=Some(0) lnkctl=Some(64) lnksta=Some(28707) lnkcap=Some(57819171) bcr=Some(16) | D0 ldis=0 LA=1 spd=x3 w=x2 secbus=0x04
[  14139ms] INFO : loader::pci: PCI 0000:04:00.0 1b21:2142 class 000c03
[  14146ms] INFO : loader::pci: PCI 0000:00:1c.5 8086:a295 class 000604
[  14152ms] INFO : loader::pci: PORT-DIAG: 0000:00:1c.5 buses=0x00050500 pmcsr=Some(0) lnkctl=Some(64) lnksta=Some(28689) lnkcap=Some(108150803) bcr=Some(16) | D0 ldis=0 LA=1 spd=x1 w=x1 secbus=0x05
[  14177ms] INFO : loader::pci: PCI 0000:05:00.0 8086:1539 class 000200
[  14196ms] INFO : loader::pci: PCI 0000:00:1d.0 8086:a298 class 000604
[  14202ms] INFO : loader::pci: PORT-DIAG: 0000:00:1d.0 buses=0x00060600 pmcsr=Some(0) lnkctl=Some(64) lnksta=Some(28739) lnkcap=Some(158482499) bcr=Some(16) | D0 ldis=0 LA=1 spd=x3 w=x4 secbus=0x06
[  14228ms] INFO : loader::pci: PCI 0000:06:00.0 15b7:5006 class 000108
[  14235ms] INFO : loader::pci: PCI 0000:00:1f.0 8086:a2d2 class 000601
[  14242ms] INFO : loader::pci: PCI 0000:00:1f.2 8086:a2a1 class 000580
[  14248ms] INFO : loader::pci: PCI 0000:00:1f.3 8086:a2f0 class 000403
[  14255ms] INFO : loader::pci: PCI 0000:00:1f.4 8086:a2a3 class 000c05
[  14261ms] INFO : loader::pci: PCI 0000:00:1f.6 8086:15b8 class 000200
[  14267ms] INFO : loader::pci: PCI 0000:16:00.0 8086:2030 class 000604
[  14273ms] INFO : loader::pci: PORT-DIAG: 0000:16:00.0 buses=0x00171716 pmcsr=Some(8) lnkctl=Some(64) lnksta=Some(61697) lnkcap=Some(24787203) bcr=Some(16) | D0 ldis=0 LA=1 spd=x1 w=x16 secbus=0x17
[  14317ms] INFO : loader::pci: PCI 0000:17:00.0 10de:1e04 class 000300
[  14323ms] INFO : loader::pci: NVIDIA GPU? 0000:17:00.0 device 1e04
[  14329ms] INFO : loader::pci:   BAR0 32-bit mem base 0xb4000000
[  14335ms] INFO : loader::pci:   BAR1 64-bit mem base 0x0000387fe0000000
[  14341ms] INFO : loader::pci:   BAR3 64-bit mem base 0x0000387ff0000000
[  14347ms] INFO : loader::pci:   BAR5 io base 0x7000
[  14365ms] INFO : loader::pci:   cap 0x01 @0x60
[  14371ms] INFO : loader::pci:   cap 0x05 @0x68
[  14376ms] INFO : loader::pci:   PCIe cap @0x78: DEVCAP 0x10008de1 (FLR yes) LINKCAP 0x00453d03
[  14395ms] INFO : loader::pci:   ext cap 0x0002 @0x0100
[  14401ms] INFO : loader::pci:   ext cap 0x0018 @0x0250
[  14406ms] INFO : loader::pci:   ext cap 0x001e @0x0258
[  14412ms] INFO : loader::pci:   ext cap 0x0004 @0x0128
[  14418ms] INFO : loader::pci:   ext cap 0x0001 @0x0420
[  14423ms] INFO : loader::pci:   ext cap 0x000b @0x0600
[  14428ms] INFO : loader::pci:   ext cap 0x0019 @0x0900
[  14433ms] INFO : loader::pci:   ReBAR cap @0x0bb0: 3 resizable BAR(s)
[  14439ms] INFO : loader::pci:     BAR0 supported [16M] current 16 MiB (size_idx 4, ctrl 0x00000460 cap 0x00000100)
[  14444ms] INFO : loader::pci:     BAR1 supported [256M/128M/64M] current 256 MiB (size_idx 8, ctrl 0x00000801 cap 0x00001c00)
[  14450ms] INFO : loader::pci:     BAR3 supported [32M] current 32 MiB (size_idx 5, ctrl 0x00000503 cap 0x00000200)
[  14456ms] INFO : loader::pci: PCI 0000:17:00.1 10de:10f7 class 000403
[  14461ms] INFO : loader::pci: NVIDIA fn 0000:17:00.1 device 10f7
[  14479ms] INFO : loader::pci:   BAR0 32-bit mem base 0xb5080000
[  14484ms] INFO : loader::pci:   cap 0x01 @0x60
[  14489ms] INFO : loader::pci:   cap 0x05 @0x68
[  14493ms] INFO : loader::pci:   PCIe cap @0x78: DEVCAP 0x00008de1 (FLR no) LINKCAP 0x00453d03
[  14510ms] INFO : loader::pci:   ext cap 0x0001 @0x0100
[  14515ms] INFO : loader::pci: PCI 0000:17:00.2 10de:1ad6 class 000c03
[  14519ms] INFO : loader::pci: NVIDIA fn 0000:17:00.2 device 1ad6
[  14524ms] INFO : loader::pci:   BAR0 64-bit mem base 0x0000387ff2000000
[  14529ms] INFO : loader::pci:   BAR3 64-bit mem base 0x0000387ff2040000
[  14533ms] INFO : loader::pci:   cap 0x05 @0x68
[  14537ms] INFO : loader::pci:   PCIe cap @0x78: DEVCAP 0x00008de0 (FLR no) LINKCAP 0x00453d03
[  14554ms] INFO : loader::pci:   cap 0x01 @0xb4
[  14558ms] INFO : loader::pci:   ext cap 0x0001 @0x0100
[  14563ms] INFO : loader::pci: PCI 0000:17:00.3 10de:1ad7 class 000c80
[  14568ms] INFO : loader::pci: NVIDIA fn 0000:17:00.3 device 1ad7
[  14572ms] INFO : loader::pci:   BAR0 32-bit mem base 0xb5084000
[  14589ms] INFO : loader::pci:   cap 0x05 @0x68
[  14593ms] INFO : loader::pci:   PCIe cap @0x78: DEVCAP 0x00008de0 (FLR no) LINKCAP 0x00453d03
[  14609ms] INFO : loader::pci:   cap 0x01 @0xb4
[  14614ms] INFO : loader::pci:   ext cap 0x0001 @0x0100
[  14618ms] INFO : loader::pci: PCI 0000:16:05.0 8086:2034 class 000880
[  14623ms] INFO : loader::pci: PCI 0000:16:05.2 8086:2035 class 000880
[  14627ms] INFO : loader::pci: PCI 0000:16:05.4 8086:2036 class 000800
[  14632ms] INFO : loader::pci: PORT-DIAG: 0000:16:05.6 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  14653ms] INFO : loader::pci: PCI 0000:16:05.6 empty slot (vendor 0xffff)
[  14658ms] INFO : loader::pci: PORT-DIAG: 0000:16:07.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  14680ms] INFO : loader::pci: PCI 0000:16:07.0 empty slot (vendor 0xffff)
[  14685ms] INFO : loader::pci: PORT-DIAG: 0000:16:07.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  14707ms] INFO : loader::pci: PCI 0000:16:07.1 empty slot (vendor 0xffff)
[  14713ms] INFO : loader::pci: PORT-DIAG: 0000:16:07.2 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  14736ms] INFO : loader::pci: PCI 0000:16:07.2 empty slot (vendor 0xffff)
[  14742ms] INFO : loader::pci: PORT-DIAG: 0000:16:07.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  14765ms] INFO : loader::pci: PCI 0000:16:07.3 empty slot (vendor 0xffff)
[  14771ms] INFO : loader::pci: PORT-DIAG: 0000:16:07.4 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  14795ms] INFO : loader::pci: PCI 0000:16:07.4 empty slot (vendor 0xffff)
[  14801ms] INFO : loader::pci: PORT-DIAG: 0000:16:07.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  14825ms] INFO : loader::pci: PCI 0000:16:07.7 empty slot (vendor 0xffff)
[  14832ms] INFO : loader::pci: PCI 0000:16:08.0 8086:208d class 000880
[  14838ms] INFO : loader::pci: PCI 0000:16:08.1 8086:208d class 000880
[  14844ms] INFO : loader::pci: PCI 0000:16:08.2 8086:208d class 000880
[  14850ms] INFO : loader::pci: PCI 0000:16:08.3 8086:208d class 000880
[  14857ms] INFO : loader::pci: PCI 0000:16:08.4 8086:208d class 000880
[  14863ms] INFO : loader::pci: PCI 0000:16:08.5 8086:208d class 000880
[  14869ms] INFO : loader::pci: PCI 0000:16:08.6 8086:208d class 000880
[  14875ms] INFO : loader::pci: PCI 0000:16:08.7 8086:208d class 000880
[  14880ms] INFO : loader::pci: PCI 0000:16:09.0 8086:208d class 000880
[  14886ms] INFO : loader::pci: PCI 0000:16:09.1 8086:208d class 000880
[  14892ms] INFO : loader::pci: PCI 0000:16:09.2 8086:208d class 000880
[  14909ms] INFO : loader::pci: PCI 0000:16:09.3 8086:208d class 000880
[  14915ms] INFO : loader::pci: PCI 0000:16:09.4 8086:208d class 000880
[  14920ms] INFO : loader::pci: PCI 0000:16:09.5 8086:208d class 000880
[  14925ms] INFO : loader::pci: PCI 0000:16:09.6 8086:208d class 000880
[  14931ms] INFO : loader::pci: PCI 0000:16:09.7 8086:208d class 000880
[  14936ms] INFO : loader::pci: PCI 0000:16:0a.0 8086:208d class 000880
[  14942ms] INFO : loader::pci: PCI 0000:16:0a.1 8086:208d class 000880
[  14947ms] INFO : loader::pci: PCI 0000:16:0e.0 8086:208e class 000880
[  14952ms] INFO : loader::pci: PCI 0000:16:0e.1 8086:208e class 000880
[  14957ms] INFO : loader::pci: PCI 0000:16:0e.2 8086:208e class 000880
[  14962ms] INFO : loader::pci: PCI 0000:16:0e.3 8086:208e class 000880
[  14967ms] INFO : loader::pci: PCI 0000:16:0e.4 8086:208e class 000880
[  14971ms] INFO : loader::pci: PCI 0000:16:0e.5 8086:208e class 000880
[  14976ms] INFO : loader::pci: PCI 0000:16:0e.6 8086:208e class 000880
[  14980ms] INFO : loader::pci: PCI 0000:16:0e.7 8086:208e class 000880
[  14984ms] INFO : loader::pci: PCI 0000:16:0f.0 8086:208e class 000880
[  15000ms] INFO : loader::pci: PCI 0000:16:0f.1 8086:208e class 000880
[  15003ms] INFO : loader::pci: PCI 0000:16:0f.2 8086:208e class 000880
[  15007ms] INFO : loader::pci: PCI 0000:16:0f.3 8086:208e class 000880
[  15011ms] INFO : loader::pci: PCI 0000:16:0f.4 8086:208e class 000880
[  15014ms] INFO : loader::pci: PCI 0000:16:0f.5 8086:208e class 000880
[  15017ms] INFO : loader::pci: PCI 0000:16:0f.6 8086:208e class 000880
[  15021ms] INFO : loader::pci: PCI 0000:16:0f.7 8086:208e class 000880
[  15024ms] INFO : loader::pci: PCI 0000:16:10.0 8086:208e class 000880
[  15026ms] INFO : loader::pci: PCI 0000:16:10.1 8086:208e class 000880
[  15029ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15046ms] INFO : loader::pci: PCI 0000:16:14.0 empty slot (vendor 0xffff)
[  15049ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15083ms] INFO : loader::pci: PCI 0000:16:14.1 empty slot (vendor 0xffff)
[  15086ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.2 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15104ms] INFO : loader::pci: PCI 0000:16:14.2 empty slot (vendor 0xffff)
[  15108ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15127ms] INFO : loader::pci: PCI 0000:16:14.3 empty slot (vendor 0xffff)
[  15131ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.4 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15151ms] INFO : loader::pci: PCI 0000:16:14.4 empty slot (vendor 0xffff)
[  15156ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.5 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15177ms] INFO : loader::pci: PCI 0000:16:14.5 empty slot (vendor 0xffff)
[  15182ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.6 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15204ms] INFO : loader::pci: PCI 0000:16:14.6 empty slot (vendor 0xffff)
[  15209ms] INFO : loader::pci: PORT-DIAG: 0000:16:14.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15232ms] INFO : loader::pci: PCI 0000:16:14.7 empty slot (vendor 0xffff)
[  15238ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15261ms] INFO : loader::pci: PCI 0000:16:15.0 empty slot (vendor 0xffff)
[  15267ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15292ms] INFO : loader::pci: PCI 0000:16:15.1 empty slot (vendor 0xffff)
[  15298ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.2 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15324ms] INFO : loader::pci: PCI 0000:16:15.2 empty slot (vendor 0xffff)
[  15331ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15357ms] INFO : loader::pci: PCI 0000:16:15.3 empty slot (vendor 0xffff)
[  15364ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.4 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15392ms] INFO : loader::pci: PCI 0000:16:15.4 empty slot (vendor 0xffff)
[  15400ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.5 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15427ms] INFO : loader::pci: PCI 0000:16:15.5 empty slot (vendor 0xffff)
[  15435ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.6 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15462ms] INFO : loader::pci: PCI 0000:16:15.6 empty slot (vendor 0xffff)
[  15470ms] INFO : loader::pci: PORT-DIAG: 0000:16:15.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15498ms] INFO : loader::pci: PCI 0000:16:15.7 empty slot (vendor 0xffff)
[  15506ms] INFO : loader::pci: PORT-DIAG: 0000:16:16.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15533ms] INFO : loader::pci: PCI 0000:16:16.0 empty slot (vendor 0xffff)
[  15541ms] INFO : loader::pci: PORT-DIAG: 0000:16:16.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15569ms] INFO : loader::pci: PCI 0000:16:16.1 empty slot (vendor 0xffff)
[  15577ms] INFO : loader::pci: PCI 0000:16:1d.0 8086:2054 class 000880
[  15585ms] INFO : loader::pci: PCI 0000:16:1d.1 8086:2055 class 000880
[  15592ms] INFO : loader::pci: PCI 0000:16:1d.2 8086:2056 class 000880
[  15611ms] INFO : loader::pci: PCI 0000:16:1d.3 8086:2057 class 000880
[  15619ms] INFO : loader::pci: PCI 0000:16:1e.0 8086:2080 class 000880
[  15626ms] INFO : loader::pci: PCI 0000:16:1e.1 8086:2081 class 000880
[  15633ms] INFO : loader::pci: PCI 0000:16:1e.2 8086:2082 class 000880
[  15640ms] INFO : loader::pci: PCI 0000:16:1e.3 8086:2083 class 000880
[  15647ms] INFO : loader::pci: PCI 0000:16:1e.4 8086:2084 class 000880
[  15653ms] INFO : loader::pci: PCI 0000:16:1e.5 8086:2085 class 000880
[  15660ms] INFO : loader::pci: PCI 0000:16:1e.6 8086:2086 class 000880
[  15666ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15690ms] INFO : loader::pci: PCI 0000:16:1f.0 empty slot (vendor 0xffff)
[  15697ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15721ms] INFO : loader::pci: PCI 0000:16:1f.1 empty slot (vendor 0xffff)
[  15728ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.2 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15752ms] INFO : loader::pci: PCI 0000:16:1f.2 empty slot (vendor 0xffff)
[  15759ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15783ms] INFO : loader::pci: PCI 0000:16:1f.3 empty slot (vendor 0xffff)
[  15802ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.4 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15826ms] INFO : loader::pci: PCI 0000:16:1f.4 empty slot (vendor 0xffff)
[  15832ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.5 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15857ms] INFO : loader::pci: PCI 0000:16:1f.5 empty slot (vendor 0xffff)
[  15863ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.6 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15888ms] INFO : loader::pci: PCI 0000:16:1f.6 empty slot (vendor 0xffff)
[  15894ms] INFO : loader::pci: PORT-DIAG: 0000:16:1f.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15918ms] INFO : loader::pci: PCI 0000:16:1f.7 empty slot (vendor 0xffff)
[  15925ms] INFO : loader::pci: PCI 0000:64:05.0 8086:2034 class 000880
[  15931ms] INFO : loader::pci: PCI 0000:64:05.2 8086:2035 class 000880
[  15937ms] INFO : loader::pci: PCI 0000:64:05.4 8086:2036 class 000800
[  15943ms] INFO : loader::pci: PORT-DIAG: 0000:64:05.6 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15967ms] INFO : loader::pci: PCI 0000:64:05.6 empty slot (vendor 0xffff)
[  15974ms] INFO : loader::pci: PORT-DIAG: 0000:64:07.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  15998ms] INFO : loader::pci: PCI 0000:64:07.0 empty slot (vendor 0xffff)
[  16005ms] INFO : loader::pci: PORT-DIAG: 0000:64:07.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16030ms] INFO : loader::pci: PCI 0000:64:07.1 empty slot (vendor 0xffff)
[  16037ms] INFO : loader::pci: PORT-DIAG: 0000:64:07.2 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16063ms] INFO : loader::pci: PCI 0000:64:07.2 empty slot (vendor 0xffff)
[  16071ms] INFO : loader::pci: PORT-DIAG: 0000:64:07.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16097ms] INFO : loader::pci: PCI 0000:64:07.3 empty slot (vendor 0xffff)
[  16105ms] INFO : loader::pci: PORT-DIAG: 0000:64:07.4 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16132ms] INFO : loader::pci: PCI 0000:64:07.4 empty slot (vendor 0xffff)
[  16139ms] INFO : loader::pci: PORT-DIAG: 0000:64:07.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16166ms] INFO : loader::pci: PCI 0000:64:07.7 empty slot (vendor 0xffff)
[  16174ms] INFO : loader::pci: PCI 0000:64:08.0 8086:2066 class 000880
[  16181ms] INFO : loader::pci: PORT-DIAG: 0000:64:08.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16224ms] INFO : loader::pci: PCI 0000:64:08.1 empty slot (vendor 0xffff)
[  16231ms] INFO : loader::pci: PCI 0000:64:09.0 8086:2066 class 000880
[  16238ms] INFO : loader::pci: PORT-DIAG: 0000:64:09.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16265ms] INFO : loader::pci: PCI 0000:64:09.1 empty slot (vendor 0xffff)
[  16272ms] INFO : loader::pci: PCI 0000:64:0a.0 8086:2040 class 000880
[  16291ms] INFO : loader::pci: PCI 0000:64:0a.1 8086:2041 class 000880
[  16298ms] INFO : loader::pci: PCI 0000:64:0a.2 8086:2042 class 000880
[  16305ms] INFO : loader::pci: PCI 0000:64:0a.3 8086:2043 class 000880
[  16311ms] INFO : loader::pci: PCI 0000:64:0a.4 8086:2044 class 000880
[  16318ms] INFO : loader::pci: PCI 0000:64:0a.5 8086:2045 class 000880
[  16325ms] INFO : loader::pci: PCI 0000:64:0a.6 8086:2046 class 000880
[  16331ms] INFO : loader::pci: PCI 0000:64:0a.7 8086:2047 class 000880
[  16337ms] INFO : loader::pci: PCI 0000:64:0b.0 8086:2048 class 000880
[  16344ms] INFO : loader::pci: PCI 0000:64:0b.1 8086:2049 class 000880
[  16350ms] INFO : loader::pci: PCI 0000:64:0b.2 8086:204a class 000880
[  16356ms] INFO : loader::pci: PCI 0000:64:0b.3 8086:204b class 000880
[  16362ms] INFO : loader::pci: PCI 0000:64:0c.0 8086:2040 class 000880
[  16368ms] INFO : loader::pci: PCI 0000:64:0c.1 8086:2041 class 000880
[  16374ms] INFO : loader::pci: PCI 0000:64:0c.2 8086:2042 class 000880
[  16379ms] INFO : loader::pci: PCI 0000:64:0c.3 8086:2043 class 000880
[  16385ms] INFO : loader::pci: PCI 0000:64:0c.4 8086:2044 class 000880
[  16402ms] INFO : loader::pci: PCI 0000:64:0c.5 8086:2045 class 000880
[  16407ms] INFO : loader::pci: PCI 0000:64:0c.6 8086:2046 class 000880
[  16412ms] INFO : loader::pci: PCI 0000:64:0c.7 8086:2047 class 000880
[  16417ms] INFO : loader::pci: PCI 0000:64:0d.0 8086:2048 class 000880
[  16422ms] INFO : loader::pci: PCI 0000:64:0d.1 8086:2049 class 000880
[  16427ms] INFO : loader::pci: PCI 0000:64:0d.2 8086:204a class 000880
[  16431ms] INFO : loader::pci: PCI 0000:64:0d.3 8086:204b class 000880
[  16435ms] INFO : loader::pci: PCI 0000:b2:05.0 8086:2034 class 000880
[  16439ms] INFO : loader::pci: PCI 0000:b2:05.2 8086:2035 class 000880
[  16443ms] INFO : loader::pci: PCI 0000:b2:05.4 8086:2036 class 000800
[  16447ms] INFO : loader::pci: PORT-DIAG: 0000:b2:05.6 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16467ms] INFO : loader::pci: PCI 0000:b2:05.6 empty slot (vendor 0xffff)
[  16470ms] INFO : loader::pci: PORT-DIAG: 0000:b2:07.0 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16490ms] INFO : loader::pci: PCI 0000:b2:07.0 empty slot (vendor 0xffff)
[  16494ms] INFO : loader::pci: PORT-DIAG: 0000:b2:07.1 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16514ms] INFO : loader::pci: PCI 0000:b2:07.1 empty slot (vendor 0xffff)
[  16529ms] INFO : loader::pci: PORT-DIAG: 0000:b2:07.2 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16550ms] INFO : loader::pci: PCI 0000:b2:07.2 empty slot (vendor 0xffff)
[  16554ms] INFO : loader::pci: PORT-DIAG: 0000:b2:07.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16574ms] INFO : loader::pci: PCI 0000:b2:07.3 empty slot (vendor 0xffff)
[  16578ms] INFO : loader::pci: PORT-DIAG: 0000:b2:07.4 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16599ms] INFO : loader::pci: PCI 0000:b2:07.4 empty slot (vendor 0xffff)
[  16604ms] INFO : loader::pci: PORT-DIAG: 0000:b2:07.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16626ms] INFO : loader::pci: PCI 0000:b2:07.7 empty slot (vendor 0xffff)
[  16632ms] INFO : loader::pci: PCI 0000:b2:12.0 8086:204c class 001101
[  16637ms] INFO : loader::pci: PCI 0000:b2:12.1 8086:204d class 001101
[  16642ms] INFO : loader::pci: PCI 0000:b2:12.2 8086:204e class 000880
[  16648ms] INFO : loader::pci: PORT-DIAG: 0000:b2:12.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16670ms] INFO : loader::pci: PCI 0000:b2:12.3 empty slot (vendor 0xffff)
[  16676ms] INFO : loader::pci: PCI 0000:b2:15.0 8086:2018 class 000880
[  16682ms] INFO : loader::pci: PORT-DIAG: 0000:b2:15.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16706ms] INFO : loader::pci: PCI 0000:b2:15.3 empty slot (vendor 0xffff)
[  16726ms] INFO : loader::pci: PCI 0000:b2:16.0 8086:2018 class 000880
[  16732ms] INFO : loader::pci: PORT-DIAG: 0000:b2:16.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16757ms] INFO : loader::pci: PCI 0000:b2:16.3 empty slot (vendor 0xffff)
[  16764ms] INFO : loader::pci: PCI 0000:b2:16.4 8086:2018 class 000880
[  16770ms] INFO : loader::pci: PORT-DIAG: 0000:b2:16.7 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16796ms] INFO : loader::pci: PCI 0000:b2:16.7 empty slot (vendor 0xffff)
[  16803ms] INFO : loader::pci: PCI 0000:b2:17.0 8086:2018 class 000880
[  16811ms] INFO : loader::pci: PORT-DIAG: 0000:b2:17.3 DEAD (vendor 0xffff) - judged by SLOT-REVIVE only when \tx-revive-dead-slot.txt is armed
[  16836ms] INFO : loader::pci: PCI 0000:b2:17.3 empty slot (vendor 0xffff)
[  16844ms] INFO : loader::gop: PHASE: GOP-PROBE (read-only)
[  16862ms] INFO : loader::gop: GOP-PROBE: 1 GOP handles
[  16869ms] INFO : loader::gop: GOP handle Handle(0x47e23b98): 1024x768 Bgr
[  16876ms] INFO : loader::preflight: PREFLIGHT: ReBAR is optional tuning - the unlock does not require it (per-GPU cap details above)
[  16896ms] INFO : loader::sample: PHASE: SAMPLE (M1 read-only cold state)
[  16915ms] INFO : loader::sample: SAMPLE: GPU 10de:1e04 @ 0000:17:00.0
[  16928ms] INFO : loader::sample: IDENTITY: PROM not measured (\tx-prom-sha256.txt absent, or the window was unreadable) - default boots pay zero PROM-read cost
[  16954ms] INFO : loader::sample: SAMPLE PMC_BOOT_0 chip-id = 0x162000a1 [ok]
[  16972ms] INFO : loader::sample: SAMPLE FB_SIZE_MIB 0x1183a4 = 0xbadf5040 [PRIV_VIOLATION]
[  16980ms] INFO : loader::sample: SAMPLE VGA_WORKSPACE 0x625f04 = 0x00000001 [ok]
[  16987ms] INFO : loader::sample: SAMPLE GFW_PLM 0x118128 = 0xffffff8f [ok]
[  16994ms] INFO : loader::sample: SAMPLE GFW_SCRATCH 0x118234 = 0x000003ff [ok]
[  17001ms] INFO : loader::sample: SAMPLE GSP_CPUCTL 0x110100 = 0x00000010 [ok]
[  17008ms] INFO : loader::sample: SAMPLE PGC6_BSI_SCRATCH15 0x1180fc = 0x202039bf [ok]
[  17014ms] INFO : loader::sample: SAMPLE MMU_PLM 0x1fa7c8 = 0xbadf5040 [PRIV_VIOLATION]
[  17021ms] INFO : loader::sample: SAMPLE MMU_LOCK_LO 0x1fa82c = 0x00100000 [ok]
[  17028ms] INFO : loader::sample: SAMPLE MMU_LOCK_HI 0x1fa830 = 0x054ffff0 [ok]
[  17035ms] INFO : loader::sample: SAMPLE WPR2_LO 0x1fa824 = 0x1ffffe00 [ok]
[  17042ms] INFO : loader::sample: SAMPLE WPR2_HI 0x1fa828 = 0x00000000 [ok]
[  17048ms] INFO : loader::sample: SAMPLE SEC2_CPUCTL 0x840100 = 0x00000010 [ok]
[  17055ms] INFO : loader::sample: SAMPLE FUSE_OPT_FEAT_OVR_DISABLE 0x8203f0 = 0xbadf5040 [PRIV_VIOLATION]
[  17062ms] INFO : loader::sample: SAMPLE FUSE_VER 0x824140 = 0xbadf5040 [PRIV_VIOLATION]
[  17069ms] INFO : loader::sample: SAMPLE FUSE_VER_DECODE 0x8241c0 = 0xbadf5040 [PRIV_VIOLATION]
[  17087ms] INFO : loader::sample: SAMPLE FUSE_EN_SW_OVERRIDE 0x820040 = 0x00000000 [ok]
[  17094ms] INFO : loader::sample: SAMPLE FUSE_SS_PLM 0x8200fc = 0xffffffff [NO_DECODE]
[  17100ms] INFO : loader::sample: SAMPLE SECURE_FEAT_OVR_QUADRO_WR 0x82038c = 0xbadf5040 [PRIV_VIOLATION]
[  17107ms] INFO : loader::sample: SAMPLE FUSE_SS_DP 0x820224 = 0x00000000 [ok]
[  17114ms] INFO : loader::sample: SAMPLE FUSE_SS_FFMA 0x82059c = 0xbadf5040 [PRIV_VIOLATION]
[  17120ms] INFO : loader::sample: SAMPLE FUSE_SS_FMLA16 0x8207d4 = 0xbadf5040 [PRIV_VIOLATION]
[  17132ms] INFO : loader::sample: SAMPLE FUSE_SS_FMLA32 0x8207d8 = 0xbadf5040 [PRIV_VIOLATION]
[  17139ms] INFO : loader::sample: SAMPLE FUSE_SS_IMLA0 0x8207dc = 0xbadf5040 [PRIV_VIOLATION]
[  17145ms] INFO : loader::sample: SAMPLE FUSE_SS_IMLA1 0x8207e0 = 0xbadf5040 [PRIV_VIOLATION]
[  17152ms] INFO : loader::sample: SAMPLE FUSE_SS_IMLA2 0x8207e4 = 0xbadf5040 [PRIV_VIOLATION]
[  17158ms] INFO : loader::sample: SAMPLE FUSE_SS_IMLA3 0x8207e8 = 0xbadf5040 [PRIV_VIOLATION]
[  17164ms] INFO : loader::sample: SAMPLE FUSE_SS_IMLA4 0x8207ec = 0xbadf5040 [PRIV_VIOLATION]
[  17170ms] INFO : loader::sample: SAMPLE FEAT_OVR_ECC 0x82380c = 0xbadf5040 [PRIV_VIOLATION]
[  17176ms] INFO : loader::sample: SAMPLE FEAT_OVR_ECC_1 0x823810 = 0xbadf5040 [PRIV_VIOLATION]
[  17182ms] INFO : loader::sample: SAMPLE FEAT_READOUT_0 0x823814 = 0xbadf5040 [PRIV_VIOLATION]
[  17188ms] INFO : loader::sample: SAMPLE SM_ISSUE_RATE_MODIFIER 0x504204 = 0xbadf1201 [BADF_VARIANT]
[  17228ms] INFO : loader::sample: SAMPLE AD1xx CYA 0x88724 = 0x00000008 [ok]
[  17233ms] INFO : loader::sample: SAMPLE AD1xx CFG 0x88dcc = 0x00000002 [ok]
[  17239ms] INFO : loader::sample: SAMPLE AD1xx XVE_PLM 0x88ff4 = 0xbadf5040 [PRIV_VIOLATION]
[  17245ms] INFO : loader::sample: SAMPLE AD1xx BAR1_CAP_MIRROR 0x88bbc = 0x00001c00 [ok]
[  17250ms] INFO : loader::sample: SAMPLE ADA WPR_PLM 0x1fa7c4 = 0xbadf5040 [PRIV_VIOLATION]
[  17256ms] INFO : loader::sample: SAMPLE ADA WPRCFG_PLM 0x1fa7cc = 0xbadf5040 [PRIV_VIOLATION]
[  17262ms] INFO : loader::sample: SAMPLE ADA FBPA_PLM 0x9a0148 = 0xffffffcf [ok]
[  17267ms] INFO : loader::sample: SAMPLE TU10x FEAT_PLM 0x409650 = 0xffffff8f [ok]
[  17272ms] INFO : loader::sample: SAMPLE TU10x FEAT_SS0 0x409664 = 0x00000000 [ok]
[  17277ms] INFO : loader::sample: SAMPLE TU10x FEAT_READOUT 0x409668 = 0x00400080 [ok]
[  17283ms] INFO : loader::sample: SAMPLE XP3G PLM0 0x8e1b0 = 0xffffff8f [ok]
[  17288ms] INFO : loader::sample: SAMPLE XP3G PLMC 0x8e1bc = 0xbadf5040 [PRIV_VIOLATION]
[  17293ms] INFO : loader::sample: SAMPLE XP3G OVR0 0x8e110 = 0x00000000 [ok]
[  17298ms] INFO : loader::sample: SAMPLE XP3G VAL0 0x8e120 = 0x00000000 [ok]
[  17303ms] INFO : loader::sample: SAMPLE XVE LNKCAP 0x88084 = 0x00453d03 [ok]
[  17308ms] INFO : loader::sample: SAMPLE XVE LNKCTL 0x88088 = 0x11010040 [ok]
[  17325ms] INFO : loader::sample: SAMPLE XVE LNKCAP2 0x880a4 = 0x0000000e [ok]
[  17330ms] INFO : loader::sample: SAMPLE XVE LNKCTL2 0x880a8 = 0x001f0003 [ok]
[  17335ms] INFO : loader::sample: SAMPLE LNK MISC_1 0x8841c = 0x20340500 [ok]
[  17340ms] INFO : loader::sample: SAMPLE LNK VSEC_HIER 0x88610 = 0x00001001 [ok]
[  17345ms] INFO : loader::sample: SAMPLE LNK LTSSM_KICK 0x8872c = 0x00000000 [ok]
[  17350ms] INFO : loader::sample: SAMPLE LNK LINK_CONFIG_0 0x8c040 = 0x800c5800 [ok]
[  17355ms] INFO : loader::sample: SAMPLE LNK PL_LINK_RATE 0x8c1c0 = 0x00140036 [ok]
[  17360ms] INFO : loader::sample: SAMPLE LNK CYA_DISG2 0x8c2c0 = 0x060711b3 [ok]
[  17365ms] INFO : loader::sample: SAMPLE FEAT sweep 0x823800-0x82382f+0x823b00 (dword stride): 0 ok / 13 badf / 0 all-ones / 0 read-errors
[  17374ms] INFO : loader::sample: SAMPLE FEAT cluster: NOT readable at PL0 on this chip (all badf) - recorded as the answer
[  17380ms] INFO : loader::sample: SAMPLE FEAT_READOUT_1 = 0xbadf5040 (0 = all selectors full; nonzero = fuse mirror, see docs/blackwell-gb20x-status.md)
[  17390ms] INFO : loader::sample: SAMPLE PSTRAPS SET0 0x101000 = 0x00400080 [ok] / SET1 0x10100c = 0x02013000 [ok]
[  17396ms] INFO : loader::sample: SAMPLE PSTRAPS decode: BAR1 index 0 = 64MiB  BAR0 index 0 (16MiB<<idx)  BAR3=2xBAR0  override_en=0 (0 = ROM straps win on reset)
[  17422ms] INFO : loader::sample: SAMPLE NV_PROM first 0x10000 bytes: crc32 0xcc80e618, magic 0xeb77aa55
[  17428ms] INFO : loader::sample: SAMPLE complete (read-only, nothing restored because nothing touched)
[  17440ms] INFO : loader::chainload: CHAIN-PRE: no preload arm (marker or tx.ini) - preload is opt-in since #198, legacy chain path
[  17463ms] INFO : loader::tx: TX-ASSET-DIAG: \tx-select-bdf.txt absent
[  17481ms] INFO : loader::tx: TX-ROOT-DIR: booter_load_tu10x.bin size=59224
[  17487ms] INFO : loader::tx: TX-ROOT-DIR: fwimage_tu10x.bin size=30072264
[  17493ms] INFO : loader::tx: TX-ROOT-DIR: fwsignature_tu10x.bin size=4096
[  17499ms] INFO : loader::tx: TX-ROOT-DIR: gsp_boot_desc_tu10x.bin size=76
[  17505ms] INFO : loader::tx: TX-ROOT-DIR: gsp_boot_tu10x.bin size=24576
[  17511ms] INFO : loader::tx: TX-ROOT-DIR: sec2_bl_tu10x.bin size=768
[  17517ms] INFO : loader::tx: TX-ROOT-DIR: v67-cmp40hx-gen3.bin size=64000
[  17523ms] INFO : loader::tx: TX-ROOT-DIR: v67-tu10x-four-plm.bin size=64000
[  17529ms] INFO : loader::tx: TX-ROOT-DIR: gsp-gate.txt size=229
[  17535ms] INFO : loader::tx: TX-ROOT-DIR: nvuu-stick.json size=423
[  17541ms] INFO : loader::tx: TX-ROOT-DIR: EFI size=8192
[  17547ms] INFO : loader::tx: TX-ROOT-DIR: MOK.der size=1101
[  17553ms] INFO : loader::tx: TX-ROOT-DIR: tx.ini size=392
[  17558ms] INFO : loader::tx: TX-ROOT-DIR: loader.log size=37841
[  17569ms] INFO : loader: TX: ===== target 1/1: 10de:1e04 @ 0000:17:00.0 =====
[  17587ms] INFO : loader: TPC-EDIT: ARMED for 10de:1e04: auto=Some("all-off") unlock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] gpc=[false,false,false,false,false,false,false] ring_steps=0 ring_cmds=[0x0,0x0,0x0,0x0] (no PCI ID gate; die from PMC_BOOT_0; Turing needs the all-gates 12-write golden - the historical tu10x ss 2-write golden is refused before any GPU transaction; gpc_unlock is experimental pure GPC availability: clears GPC-level disable/CP/DEFECTIVE/CTRL only and never writes TPC shadows - combine with tpc_unlock to enable TPCs; requires STATUS_OPT_GPC + topology latches to match or the stage fails/restores; ring_enum is bounded/one-shot PRI RING_COMMAND probe only after gpc_unlock; AD107 round 6 lock-back + resense probe needs the six-write payload with CTRL_OPT_TPC_GPC0/1=0x4 and SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x0; GA102 experimental explicit tpc_unlock/tpc_lock needs the six-write GA102 payload opening FEAT/D0/D8/E0 and attempting 0x821058=0 + GPC0.TPC0=0)
[  17658ms] INFO : loader: REBAR-AUTO: usable FB 22528 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 15, advertise field 9 (aperture 32768 MiB, advertised top 32768 MiB; demand = max(select, advertise-top))
[  17674ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff40000,0x383ffff43fff] at 00:04.0 -> cfg off 0x10 (64 bit)
[  17682ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff3c000,0x383ffff3ffff] at 00:04.1 -> cfg off 0x10 (64 bit)
[  17690ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff38000,0x383ffff3bfff] at 00:04.2 -> cfg off 0x10 (64 bit)
[  17698ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff34000,0x383ffff37fff] at 00:04.3 -> cfg off 0x10 (64 bit)
[  17706ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff30000,0x383ffff33fff] at 00:04.4 -> cfg off 0x10 (64 bit)
[  17714ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff2c000,0x383ffff2ffff] at 00:04.5 -> cfg off 0x10 (64 bit)
[  17721ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff28000,0x383ffff2bfff] at 00:04.6 -> cfg off 0x10 (64 bit)
[  17728ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff24000,0x383ffff27fff] at 00:04.7 -> cfg off 0x10 (64 bit)
[  17735ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92f28000,0x92f28fff] at 00:05.4 -> cfg off 0x10 (32 bit)
[  17742ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff10000,0x383ffff1ffff] at 00:14.0 -> cfg off 0x10 (64 bit)
[  17749ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff46000,0x383ffff46fff] at 00:14.2 -> cfg off 0x10 (64 bit)
[  17756ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff45000,0x383ffff45fff] at 00:16.0 -> cfg off 0x10 (64 bit)
[  17763ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92f24000,0x92f25fff] at 00:17.0 -> cfg off 0x10 (32 bit)
[  17770ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92f27000,0x92f27fff] at 00:17.0 -> cfg off 0x14 (32 bit)
[  17787ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92f26000,0x92f26fff] at 00:17.0 -> cfg off 0x24 (32 bit)
[  17794ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92e00000,0x92e3ffff] at 02:00.0 -> cfg off 0x10 (64 bit)
[  17800ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92d00000,0x92d07fff] at 03:00.0 -> cfg off 0x10 (64 bit)
[  17806ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92c00000,0x92c07fff] at 04:00.0 -> cfg off 0x10 (64 bit)
[  17812ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92b00000,0x92b1ffff] at 05:00.0 -> cfg off 0x10 (32 bit)
[  17818ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92b20000,0x92b23fff] at 05:00.0 -> cfg off 0x1c (32 bit)
[  17824ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92a00000,0x92a03fff] at 06:00.0 -> cfg off 0x10 (64 bit)
[  17831ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92a04000,0x92a04fff] at 06:00.0 -> cfg off 0x20 (64 bit)
[  17837ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92f20000,0x92f23fff] at 00:1f.2 -> cfg off 0x10 (32 bit)
[  17843ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff20000,0x383ffff23fff] at 00:1f.3 -> cfg off 0x10 (64 bit)
[  17849ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff00000,0x383ffff0ffff] at 00:1f.3 -> cfg off 0x20 (64 bit)
[  17855ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x383ffff44000,0x383ffff44fff] at 00:1f.4 -> cfg off 0x10 (64 bit)
[  17861ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x92f00000,0x92f1ffff] at 00:1f.6 -> cfg off 0x10 (32 bit)
[  17867ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0xb4000000,0xb4ffffff] at 17:00.0 -> cfg off 0x10 (32 bit)
[  17873ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x387ff0000000,0x387ff1ffffff] at 17:00.0 -> cfg off 0x1c (64 bit)
[  17879ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0xb5080000,0xb5083fff] at 17:00.1 -> cfg off 0x10 (32 bit)
[  17913ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x387ff2000000,0x387ff203ffff] at 17:00.2 -> cfg off 0x10 (64 bit)
[  17919ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0x387ff2040000,0x387ff204ffff] at 17:00.2 -> cfg off 0x1c (64 bit)
[  17924ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0xb5084000,0xb5084fff] at 17:00.3 -> cfg off 0x10 (32 bit)
[  17930ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0xb5100000,0xb5100fff] at 16:05.4 -> cfg off 0x10 (32 bit)
[  17935ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0xd8f00000,0xd8f00fff] at 64:05.4 -> cfg off 0x10 (32 bit)
[  17940ms] INFO : loader::platform: PLATFORM-SCAN: BAR [0xfbf00000,0xfbf00fff] at b2:05.4 -> cfg off 0x10 (32 bit)
[  17945ms] INFO : loader::platform: PLATFORM-ACPI: RSDP legacy checksum=ok (rev=2)
[  17950ms] INFO : loader::platform: PLATFORM-ACPI: RSDP extended checksum=ok (rev=2 len=36)
[  17954ms] INFO : loader::platform: PLATFORM-ACPI: XSDT len=260 checksum=ok
[  17958ms] INFO : loader::platform: PLATFORM-ACPI: FACP len=276 checksum=ok
[  17962ms] INFO : loader::platform: PLATFORM-ACPI: table[0] SSDT len=54311 checksum=ok
[  17966ms] INFO : loader::platform: PLATFORM-ACPI: table[1] SSDT len=3973 checksum=ok
[  17970ms] INFO : loader::platform: PLATFORM-ACPI: table[2] SSDT len=12290 checksum=ok
[  17974ms] INFO : loader::platform: PLATFORM-ACPI: table[FACP-DSDT] DSDT len=762031 checksum=ok
[  17978ms] INFO : loader::platform: PLATFORM-ACPI: checksum status: 4 DSDT/SSDT table(s), all_ok=true
[  17982ms] INFO : loader::platform: PLATFORM-ACPI: root bridge 00:00.0 config preloaded via PciRootBridgeIo (0x60=0x01029005, PXSZ=2)
[  18072ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 memory 0x92a00000-0x92f28fff (0x5 MiB) type_flags 0x01 non-prefetchable (excluded from host_pools)
[  18081ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 memory 0x383ffff00000-0x383ffff46fff (0x0 MiB) type_flags 0x01 non-prefetchable (excluded from host_pools)
[  18091ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 memory 0xb4000000-0xb5100fff (0x11 MiB) type_flags 0x01 non-prefetchable (excluded from host_pools)
[  18101ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 memory 0x387fe0000000-0x387ff20fffff (0x121 MiB) type_flags 0x07 prefetchable
[  18112ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 memory 0xd8f00000-0xd8f00fff (0x0 MiB) type_flags 0x01 non-prefetchable (excluded from host_pools)
[  18124ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 memory 0xfbf00000-0xfbf00fff (0x0 MiB) type_flags 0x01 non-prefetchable (excluded from host_pools)
[  18137ms] INFO : loader::platform: PLATFORM-ACPI: Medium-confidence evaluated _CRS pool Window { start: 61847529062400, end: 62122406969343 } joins the host aperture candidates
[  18151ms] INFO : loader::platform: PLATFORM-BRIDGE: 0000:16:00.0 primary 16 covers 17-17 prefetch Some(Window { start: 62121870098432, end: 62122173136895 })
[  18166ms] INFO : loader::platform: PLATFORM-WINDOW: GPU 0000:17:00.0 bus 23 chain 1 assigned pool Some(Window { start: 62121870098432, end: 62122173136895 }) host aperture Some(Window { start: 61847529062400, end: 62122406969343 }) occupancy 6 merged windows (target BAR1 Some(Window { start: 62121870098432, end: 62122138533887 }))
[  18190ms] INFO : loader::platform: PLATFORM-ACPI: _CRS confidence=Medium (method evaluated (root \_SB_.PC01, 3 mem / 1 qword, template_clean=true, osys_override=Some(2015) used=false, steps=259); validated non-prefetchable 64-bit high pool (shape/RAM/OSYS ok; Medium-confidence auto ceiling candidate)) pool Some(Window { start: 61847529062400, end: 62122406969343 }) - hint only; config-space/root-bridge descriptors are authoritative
[  18225ms] INFO : loader::platform: PLATFORM-FIT: requested select 15 advertise 9 -> static select 15 advertise 9 aperture 32768 MiB fits=false limit=WindowTooSmall adv_clamped=false select_clamped=false (base 0x387fe0000000 factor 0x20000000)
[  18244ms] INFO : loader::platform: PLATFORM-FIT-OS: host aperture (EFI-visible ranges; the OS arbiter may re-place - fits=false is NOT a final verdict) -> select 15 advertise 9 aperture 32768 MiB fits=true enforceable=true limit=None place_base=Some(61847529062400)
[  18312ms] INFO : loader: TX: rebar pair arm (target size_idx 15, advertise field 9, route XVE-MMIO pair, SBR built-in) - claiming first (11-22 discipline), NO FLR, NO post-write reset; recovery = power-off (0 = that side is NOT written)
[  18344ms] INFO : loader::tx_detach: DETACH: staged console/driver detach begin (TOTORONG craft)
[  18372ms] INFO : loader::tx_detach: DIAG PCIIO-OPENERS: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=23 image=0x4fd09000+0x1a000
[  18403ms] INFO : loader::tx_detach: DIAG PCIIO-OPENERS: Handle(0x47f53e18) agent=0x492f1d98 controller=0x47f53e18 attr=0x10 count=1 image=0x4b429000+0x1fd60
[  18436ms] INFO : loader::tx_detach: DIAG GOP-TOPOLOGY: Handle(0x47e23b98) devpath_len=Some(36) on_target=true protocols=6
[  18459ms] INFO : loader::tx_detach: DIAG GOP-OPENERS: Handle(0x47e23b98) agent=0x4ab87f98 controller=0x0 attr=0x1 count=600 image=0x4fd09000+0x1a000
[  18491ms] INFO : loader::tx_detach: DIAG GOP-OPENERS: Handle(0x47e23b98) agent=0x48faa018 controller=0x47e23b98 attr=0x10 count=1
[  18524ms] INFO : loader::tx_detach: DETACH: pre-claim attributes raw=0x300 (VGA legacy subset 0x0 = 0x001C mask; 0x0300 alone means IO|MEM decode with no legacy VGA routing)
[  18557ms] INFO : loader::tx_detach: DETACH: stage GOP handle Handle(0x47e23b98) protocols 6
[  18579ms] INFO : loader::tx_detach: DETACH: console mirror MUTED until reconnect
[  18602ms] INFO : loader::tx_detach: DETACH: GOP disconnect status Ok(()) protocols 6 -> 4
[  18614ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT: Handle(0x47f53e18) 6 protocol(s) installed (reference-count inventory, read-only)
[  18625ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT:   protocol dd8e06ac-00e2-49a9-888f-fa46ded40a52
[  18637ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT:   protocol fe47349a-7f0d-4641-822b-34baa28ecdd0
[  18649ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x492f1d98 controller=0x47f53e18 attr=0x2 count=3 image=0x4b429000+0x1fd60
[  18677ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x4b42a860 controller=0x47f53e18 attr=0x2 count=1
[  18688ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT:   protocol 4006c0c1-fcb3-403e-996d-4a6c8724e06d
[  18700ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT:   protocol 3bc1b285-8a15-4a82-aabf-4d7d13fb3265
[  18713ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=2 image=0x4fd09000+0x1a000
[  18725ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT:   protocol DevicePath 09576e91-6d3f-11d2-8e39-00a0c969723b
[  18736ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=211 image=0x4fd09000+0x1a000
[  18748ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x492f1d98 controller=0x47f53e18 attr=0x2 count=8 image=0x4b429000+0x1fd60
[  18760ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x492f1d98 controller=0x47e23b98 attr=0x8 count=1 image=0x4b429000+0x1fd60
[  18771ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT:   protocol PciIo 4cf5b200-68b8-4ca5-9eec-b23e3f50029a
[  18783ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=23 image=0x4fd09000+0x1a000
[  18795ms] INFO : loader::tx_detach: DIAG PRE-DISCONNECT/openers: Handle(0x47f53e18) agent=0x492f1d98 controller=0x47f53e18 attr=0x10 count=1 image=0x4b429000+0x1fd60
[  18806ms] INFO : loader::tx_detach: DETACH: PCI disconnect status Ok(()) protocols 6 -> 4
[  18818ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT: Handle(0x47f53e18) 4 protocol(s) installed (reference-count inventory, read-only)
[  18829ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT:   protocol 4006c0c1-fcb3-403e-996d-4a6c8724e06d
[  18842ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT:   protocol 3bc1b285-8a15-4a82-aabf-4d7d13fb3265
[  18853ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT/openers: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=2 image=0x4fd09000+0x1a000
[  18865ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT:   protocol DevicePath 09576e91-6d3f-11d2-8e39-00a0c969723b
[  18876ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT/openers: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=211 image=0x4fd09000+0x1a000
[  18888ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT/openers: Handle(0x47f53e18) agent=0x492f1d98 controller=0x47f53e18 attr=0x2 count=8 image=0x4b429000+0x1fd60
[  18900ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT:   protocol PciIo 4cf5b200-68b8-4ca5-9eec-b23e3f50029a
[  18912ms] INFO : loader::tx_detach: DIAG POST-DISCONNECT/openers: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=23 image=0x4fd09000+0x1a000
[  18923ms] INFO : loader::tx_detach: DIAG PCIIO-OPENERS: Handle(0x47f53e18) agent=0x4ab87f98 controller=0x0 attr=0x1 count=23 image=0x4fd09000+0x1a000
[  18935ms] INFO : loader::tx_detach: DIAG GOP-TOPOLOGY: no GOP handles
[  18946ms] INFO : loader::tx_detach: DETACH: PciIo EXCLUSIVE claimed
[  18958ms] INFO : loader::tx_detach: DETACH: Attributes(Enable 0x0700) status=SUCCESS cmd=0x0007
[  18970ms] INFO : loader::tx_detach: DETACH: config baseline (vendor=0x10de dev=0x1e04 cmd=0x0007 - MEM=true BME=true)
[  18981ms] INFO : loader: REBAR: claimed (GOP off, screen dark by design from here to the Windows driver)
[  18981ms] INFO : loader::revive: GPU-SBR: built-in rebar precondition - Secondary Bus Reset on this card's parent port (disciplined window: drivers detached, console muted, nothing unlocked)
[  18993ms] INFO : loader::revive: GPU-SBR: bookkeeping cross-check - config 4 logical BAR(s), bookkeeping 4 entry(ies)
[  19005ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR0: base=0xb4000000 gran=32 vs config base=0xb4000000 gran=32 MATCH
[  19017ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR1: base=0x387fe0000000 gran=64 vs config base=0x387fe0000000 gran=64 MATCH
[  19028ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR2: base=0x387ff0000000 gran=64 vs config base=0x387ff0000000 gran=64 MATCH
[  19040ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR3: base=0x7000 gran=32 vs config base=0x7000 gran=0 MISMATCH
[  19051ms] INFO : loader::revive: GPU-SBR: parent port 0000:16:00.0 (sec=0x17 sub=0x17)
[  19063ms] INFO : loader::revive: GPU-SBR: pre-SBR port state - pmcsr=Some(8) lnkctl=Some(64) lnksta=Some(61697) (D0 ldis=false LA=true spd=x1 w=x16)
```

</details>


## Comment 3 — physicsdolphin @ 2027-01-01T20:11:18Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/558#issuecomment-8289899980

@iCassius 非常感谢补充的 X299 完整日志和 \tx.ini——而且你提到的“免 SBR 的 Turing Config-space 路线”现在正好已经实装进官方 **`v2.3.0-rc8`** 了：

https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc8 （`nv-uefi-unlocker-v2.3.0-rc8.zip` / `BOOTX64.EFI.2.3.0-rc8`）

`rebar_route = config` 走 PCIe 配置空间 `0x610/0xbbc/0xbc0`（PciIo extended config 优先，失败回退经严格校验的 ECAM），**不碰 BAR0 XVE 页、不做 SBR**，语义正是你们在 X299 上用 `scorpions-rebar v1.9.6` 验证过的零 SBR 路线（`0x610/0xbc0`）。因此可以直接把两段链载合并成单级 loader → shim/bootmgfw。

可以请你在两台 MSI 机位上用官方 rc8 对比复测吗？建议配置：

```ini
tpc_unlock = all-off
rebar = auto
rebar_route = config
rebar_realloc = best-effort
rebar_then_tx = true
```

- **务必显式写 `rebar_route = config`**：rc8 默认仍是 `xve_pair`，而 `auto` 在 config probe 失败时会回退到 xve_pair；这两条都会在 MSI 板上触发你们已知的 SBR 挂死点。显式 config 路线无论 transport 是否可用都不会 SBR。
- **机位 1（MSI Z690 + 2080 Ti 11GB / Win11，Route A）**：沿用你原来的 `tpc_unlock = all-off`、`chain_target_disk`、`tx.ini` 和自签 db 签名流程给 rc8 EFI 签名后测试。预期日志应出现 `REBAR-CONFIG: ...` 和 `REBAR: SBR skipped by route policy`，**没有 `GPU-SBR`**，随后 Stage B 放置 + config override 读回，进 Windows 后检查 BAR1 和是否还黑屏/风扇拉满。
- **机位 2（MSI X299 + 2080 Ti 22GB / Ubuntu，Route B）**：保留原 MOK/sbsign + `.sbat` 签名流程，把 `chain_target` 从 `\EFI\rebar\BOOTX64.EFI` 改回 `\EFI\ubuntu\shimx64.efi`（不再需要中间 `scorpions-rebar`），内核启动参数仍可保留 `pci=realloc`。`rebar = auto` 会按 22528 MiB 选 32 GiB 档（15/9）；预期 `REBAR-CONFIG: ...` 无 SBR 开 32 GiB BAR1 并通过 VRAM witness/readback。如果 Stage B 因 X299 多根桥窗口拒绝，请先保留完整日志，也可再试一次 `rebar_realloc = auto`（best-effort 无解才升级 reclaim，仍零写规划）。

重点想看到：两台是否都不再卡 `GPU-SBR`，以及 config 路线的 `REBAR-CONFIG: FINAL ...` 读回、`CHAIN-BOUNDARY: StartImage enter`、系统内 BAR1/算力结果。若两台通过，这个 issue 的 SBR 挂点就可以用原生 config 路线闭环；原有的 Scorpions 链载继续作为回退即可。复测时注意 Secure Boot 下的签名镜像别换成未签名原文件，若出现 STOP/未验证恢复按老规则完全断电后再重来。


## Comment 4 — iCassius @ 2027-01-02T03:56:44Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/558#issuecomment-8298289468

@physicsdolphin 已在机位 2（**MSI X299 SLI PLUS MS-7A93 + RTX 2080 Ti 22GB `10de:1e04` / Ubuntu 26.04.1 LTS**）完成官方 **`v2.3.0-rc8`** 实机验证，**单级直通一次全绿通过**，彻底绕过 `GPU-SBR` 挂死，且**无需中间链载 `scorpions-rebar`、也无需 Linux `pci=realloc` 参数**。

### 机位 2 测试配置（`/tx.ini`）
```ini
tpc_unlock = all-off
rebar = auto
rebar_route = config
rebar_realloc = best-effort
rebar_then_tx = true
chain_target = \EFI\ubuntu\shimx64.efi
chain_target_disk = e03ac0cb-9e2f-4193-80e3-71c3dfea0cc8
i_know_what_i_am_doing = 3
```
- **签名与启动**：`BOOTX64.EFI.2.3.0-rc8`（SHA-256 `cac3d08f...ceac`）补 `.sbat`（VMA `0x140221000`）并用本机 MOK 重签，Ubuntu 微软签名 `shimx64.efi` 启动，Secure Boot 全程开启。
- **Linux 内核命令行**：原生默认 `ro quiet splash`（已移除 `pci=realloc`）。

### 实测验证结果
1. **`lspci -vvv -s 17:00.0`（无 `pci=realloc`）**：
```text
Region 0: Memory at b4000000 (32-bit, non-prefetchable) [size=16M]
Region 1: Memory at 387000000000 (64-bit, prefetchable) [size=32G]
Region 3: Memory at 387ff0000000 (64-bit, prefetchable) [size=32M]
Capabilities: [bb0 v1] Physical Resizable BAR
    BAR 0: current size: 16MB, supported: 16MB
    BAR 1: current size: 32GB, supported: 64MB 128MB 256MB 512MB 1GB 2GB 4GB 8GB 16GB 32GB
    BAR 3: current size: 32MB, supported: 32MB
Kernel driver in use: nvidia
```
2. **系统内状态**：
   - `nvidia-driver-595-open` (`595.112.13`, GSP 模式) 正常加载，RTD3 已禁用（`DynamicPowerManagement: 0`）。
   - `BAR1 Memory Usage: Total 32768 MiB / Used 21024 MiB`（21 GB 模型全量映射进 BAR1）。
   - `SM = 70 / 4480 CUDA cores`（`GPC0.TPC0` 解锁，缺陷位 `GPC4.TPC4` 安全跳过）。

### 关键 `loader.log` 节选（`v2.3.0-rc8`，112,554 bytes）
```text
[    162ms] INFO : loader::logging: nv-uefi-unlocker v2.3.0-rc8 (tx builds carry the gated transaction; readonly = console output only)
[   7949ms] INFO : loader: REBAR-AUTO: usable FB 22528 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 15, advertise field 9 (aperture 32768 MiB, advertised top 32768 MiB; demand = max(select, advertise-top))
[   9414ms] INFO : loader::rebar_place: REBAR-PLACE: BAR1 wrote 0x387000000000 (cfg 0x14=0x0000000c 0x18=0x00003870, readback 0x0000000c/0x00003870) OK
[   9414ms] INFO : loader::rebar_place: REBAR-PLACE: placed base=0x387000000000 aperture=0x800000000 live window=Some(Window { start: 62053687492608, end: 62122173136895 }) expanded=true contained=true - the XVE pair may now select the size without flooring out of the window
[   9414ms] INFO : loader::rebar_place: REBAR-PLACE: witness OK - new BAR1 base 0x387000000000 decoded marker 0xa5c35a3c and restored saved 0x00000000 via identity-mapped MMIO
[   9414ms] INFO : loader::config_access: REBAR-CONFIG: transport = PciIo extended config (0x100=0x25010002, no ECAM needed)
[   9414ms] INFO : loader::tx: REBAR-CONFIG: BEGIN (config-space override route, transport pciio; size_idx 15, advertise field 9; no BAR0 XVE, no SBR)
[   9414ms] INFO : loader::tx: REBAR-CONFIG: BAR1 base 0x387000000000 (cfg 0x14=0x0000000c 0x18=0x00003870)
[   9419ms] INFO : loader::tx: REBAR-CONFIG: cfg 0x610 read 0x00001001 (pre-write)
[   9431ms] INFO : loader::tx: REBAR-CONFIG: cfg 0x610 wrote 0x00001c81 -> readback 0x00001c81 OK
[   9431ms] INFO : loader::tx: REBAR-CONFIG: cfg 0xbbc BAR1 supported mask 0x000ffc00 (10 sizes)
[   9431ms] INFO : loader::tx: REBAR-CONFIG: cfg 0xbc0 read 0x00000801 (pre-write)
[   9431ms] INFO : loader::tx: REBAR-CONFIG: cfg 0xbc0 wrote 0x00000f01 (BAR1, size_idx 15) -> readback 0x00000f01 OK
[   9436ms] INFO : loader::tx: REBAR-CONFIG: FINAL mask 0x000ffc00 -> 0x000ffc00, ctl 0x00000f01 - config-space override verified
[   9465ms] INFO : loader::tx: REBAR-CONFIG: post-pair base marker verification PASS at 0x387000000000 (aperture 0x800000000)
[   9482ms] INFO : loader: REBAR: rebar_then_tx arm - claim released, FALLING THROUGH to the full unlock transaction
[  11094ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 34 -> 35, SM 68 -> 70, expected_active_gpcs=6 lock_emptied_gpcs=0x0 refresh_pending=false; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[  14112ms] INFO : loader::tx: HANDOFF-OUT: ss0=0xbadf5040 ss1=0xbadf5040 readout1=0xbadf5040 feat_plm=0xbadf5040 wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true ga/ada:ss0_unlock=false ss1_unlock=false plm_open=false
[  15565ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter
```

### 关于机位 1（MSI Z690 / Windows 11）的说明
机位 1 日常主要运行 Dota 2 / Apex Legends，对 ReBAR 基本无正收益（部分场景还可能带来微卡顿），因此机位 1 暂保持现有的 `72 SM + Tensor 解锁 + 默认 256 MiB BAR1` 稳定配置，不再额外开启 ReBAR。机位 2 已正式切回 `v2.3.0-rc8` 单级全自动持久化。

感谢快速跟进和修复，零 SBR 的 `rebar_route = config` 体验非常干净。

