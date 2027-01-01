### Summary
Successfully unlocked an **NVIDIA GeForce RTX 2060 6GB TU104 (`10de:1e89`)** running as a **direct PCIe Gen 3 x4 eGPU** (connected to AMD PCIe Root Port `1022:1634`) on a laptop, booted from an **internal FAT32 data partition** (no USB stick) using **v2.3.0-rc7**.

- **Core Unlock:** **15 → 20 TPC / 30 → 40 SM / 1,920 → 2,560 CUDA cores (+33.3%)** (320 Tensor cores, 40 RT cores)
  - `GPC0` (`0xf`) is factory-fused `DEFECTIVE` / `DISABLE_CP` and was safely skipped.
  - All 5 disabled TPCs across `GPC1–GPC5` (`OPT = [0xf, 0x1, 0x1, 0x1, 0x1, 0x1, 0x0]`) had `DEFECTIVE = 0` and were recovered (`after = [0xf, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0]`).
- **Tensor / Quadro:** FEAT `SS0=0x88888888`, `SS1=0x8`, `QUADRO=0x03900888`, `READOUT_0=0x3c0`, 8 PLM gates open, canary intact.
- **ReBAR:** Not enabled on this run.
- **Stability & Benchmark:** Verified 40 SMs / 2,560 CUDA cores live via `nvcuda.dll` (`cuDeviceGetAttribute`). Passed **3DMark Time Spy** at stock 160 W / 0 MHz memory OC with **8,235 Graphics Score** and zero crashes/TDRs (max GPU temp ~74 °C).

---

### Hardware & Software
- **GPU:** NVIDIA GeForce RTX 2060 6GB — TU104 (`10de:1e89`, `SUBSYS 134D10DE`, `BDF 04:00.0`, VBIOS `90.04.63.40.b7`, 160 W default / 180 W max)
- **Connection:** Direct PCIe Gen 3 x4 eGPU (`PCI\VEN_1022&DEV_1634`, non-Thunderbolt)
- **Host:** Lenovo ThinkPad (Ryzen 7 5700U, running with `numproc=10` due to unstable CPU core 10; 24 GB DDR4-3200; BIOS `R1OET48W 1.27`)
- **OS & Driver:** Windows 11 26H2 (`26300.10251`), NVIDIA Driver `617.42` (`32.0.16.1742`), **LEGACY mode** (`EnableGpuFirmware` unset), HVCI OFF, Secure Boot OFF
- **Loader:** Official `v2.3.0-rc7` (`nv-uefi-unlocker-v2.3.0-rc7.zip` SHA-256 `679641cc...`), `make-usbroot.ps1 -Family tu10x` (BADGE local DriverStore `617.42` fwimage + `all-gates` 12-write payload)
- **Boot Path:** Internal 1 GiB FAT32 data partition (GPT Disk 1), pure UEFI chainload to Windows Boot Manager

### `tx.ini`
```ini
gpc_unlock = all-off
tpc_unlock = all-off
```

### Full `loader.log`
Full unedited `loader.log` (82 KB): https://gist.github.com/nairyuuu/8f9a1152ca8d660aae63bd1b9d1d53b7

<details>
<summary>Key <code>TPC-EDIT</code> / <code>QUADRO</code> / <code>CANARY</code> lines from <code>loader.log</code></summary>

```text
[  12658ms] INFO : loader::cmp_fuse_host: TPC-EDIT: BEGIN TPC unlock/lock-back (no PCI ID gate; die from PMC_BOOT_0; FUSE_WDATA=0, no OTP write; required PLM gates stay open; GPC and TPC layers are orthogonal: gpc_unlock targets GPCx or all-off (all STATUS_OPT_GPC-disabled rows with at least one healthy non-DEF TPC), clears only GPC-level + PES latches, and the TPC layer afterwards resolves tpc_unlock/tpc_lock across active plus resolved GPC targets; requires STATUS_OPT_GPC to clear; every Turing whole-GPC edit commits through the loader's two-pass FLR + post-FLR topology verification (TU10x re-ignites FWSEC/Booter); ring_enum is a bounded opt-in PRI RING_COMMAND probe)
[  12662ms] INFO : loader::cmp_fuse_host: TPC-EDIT: DIE TU104 (die_id=0x164 PMC_BOOT_0=0x164000a1) 6 GPC x 4 TPC = 24 TPC / 48 SM full-die
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: PLAN auto=all-off requested_unlock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] requested_lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] resolved_unlock=[0x0,0x1,0x1,0x1,0x1,0x1,0x0] resolved_lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] changed=true
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GPC-UNLOCK requested=[false,false,false,false,false,false,false] all_off=true resolved=[false,false,false,false,false,false,false] (GPC layer: clear selected GPC-level + PES latches; TPC layer is orthogonal and resolved afterwards)
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GPC-LEVEL DISABLE before=0x1 after=0x1 CP before=0x1 after=0x1 DEF before=0x1 after=0x1 CTRL before=0x0 after=0x0 touched=false
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: STATUS before=[0x3f,0x31,0x31,0x31,0x31,0x31,0x0] after=[0x3f,0x30,0x30,0x30,0x30,0x30,0x0] active_tpcs=15->20 active_sms=30->40 STAT_GPC before=0x1 after=0x1 PTOP_FS before=0x3f after=0x3f
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GR-TOPO 0x409604 before=0x6030005 after=0x6030005 RING_ENUM_GPC before=0x5 after=0x5 GPC_UNIT_TPC before=[0,0,0,0,0,5,0] after=[0,0,0,0,0,5,0] readback_topo=0x6030005
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RING-BEFORE RING_COMMAND=0x0 CMD=0x0 BC_GRP=0x0 DATA=0x53 START=0x1 INTR0=0x0 INTR1=0x0 GCTL=0x0 DEBUG=0xbadf5040 rs_map_state=3 rs_map_timeout=10 rs_map_status=0x40 ENUM_GPC=0x5 ENUM_FBP=0x3 ENUM_LTC=0x6 ENUM_SYS=0x1 RING_PLM=0xffffff8f RING_RESET_PLM=0xffffff8f GR_TOPO=0x6030005
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RING-BEFORE GPC_RS_MAP=[0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040,0xbadf5040]
[  12663ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RING-FINAL RING_COMMAND=0x0 CMD=0x0 BC_GRP=0x0 DATA=0x0 START=0x0 INTR0=0x0 INTR1=0x0 GCTL=0x0 DEBUG=0x0 rs_map_state=0 rs_map_timeout=0 rs_map_status=0x0 ENUM_GPC=0x0 ENUM_FBP=0x0 ENUM_LTC=0x0 ENUM_SYS=0x0 RING_PLM=0x0 RING_RESET_PLM=0x0 GR_TOPO=0x0
[  12665ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RING-FINAL GPC_RS_MAP=[0x0,0x0,0x0,0x0,0x0,0x0,0x0,0x0,0x0,0x0,0x0,0x0]
[  12666ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RING-RESULT expected_active_gpcs=5 requested_steps=0 ran=false skipped_already=false steps_run=0 selector_restored=false final_gr_topo=0x6030005 final_enum_gpc=0x5 final_gr_gpc_count=5 final_enum_gpc_count=5
[  12667ms] INFO : loader::cmp_fuse_host: TPC-EDIT: READBACK pre-rollback status=[0x3f,0x30,0x30,0x30,0x30,0x30,0x0] STAT_GPC=0x1 PTOP_FS=0x3f GR_TOPO=0x6030005 RING_ENUM_GPC=0x5 GPC_DISABLE=0x1 GPC_CP=0x1 GPC_DEF=0x1 GPC_CTRL=0x0
[  12667ms] INFO : loader::cmp_fuse_host: TPC-EDIT: REGS OPT before=[0xf,0x1,0x1,0x1,0x1,0x1,0x0] after=[0xf,0x0,0x0,0x0,0x0,0x0,0x0] CTRL before=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0]
[  12667ms] INFO : loader::cmp_fuse_host: TPC-EDIT: DEFECTIVE before=[0xf,0x0,0x0,0x0,0x0,0x0,0x0] after=[0xf,0x0,0x0,0x0,0x0,0x0,0x0] DISABLE_CP before=[0xf,0x0,0x0,0x0,0x0,0x0,0x0] after=[0xf,0x0,0x0,0x0,0x0,0x0,0x0]
[  12667ms] INFO : loader::cmp_fuse_host: TPC-EDIT: SENSE DEBUGCTRL before=0x00000000 armed_rb=0x00000020 used=0x00000020 after_rb=0x00000000 FUSE_CTRL after_cmd=0xc0060000 at_idle=0xc0040000 nonidle=true polls=6 shadows_changed=21 resense_cleared=false resense_restore_ok=None
[  12667ms] INFO : loader::cmp_fuse_host: TPC-EDIT: SHADOWS restored=8 failed=0 non_overridable_dropped=2 non_overridable_after=[0x0,0x0] EN_SW 0x0 -> 0x1 DSOV=0xbadf5040 (forced=true) SECURITY priv_sec=0x1 gsp_dbg=0x1 sec2_scp=0x00000002 gsp_scp=0x00000002 wdata=0x0 en_sw_error_safe=None target_error_restore=None
[  12667ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN FEAT_PLM addr=0x00409650 value=0xffffffff open_bit=true
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN DEBUGCTRL_PLM addr=0x000210e0 value=0xffffffff open_bit=true
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN XVE_B_PLM addr=0x00088ab4 value=0xffffffff open_bit=true
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN XP3G_PLM0 addr=0x0008e1b0 value=0xffffffff open_bit=true
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN FLOORSWEEP_PLM addr=0x000210dc value=0xffffffff open_bit=true
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN PMGR_E5C8_PLM addr=0x0000e5c4 value=0xffffffff open_bit=true
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN PMGR_E2B0_PLM addr=0x0000e2b0 value=0xffffffff open_bit=true
[  12668ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GATE_KEEP_OPEN PMGR_E2B4_PLM addr=0x0000e2b4 value=0xffffffff open_bit=true
[  12668ms] INFO : loader::tx: TX: stock signature restored
[  12669ms] INFO : loader::tx: TX-tu10x: FLR skipped (Turing FEAT PLM does not survive FLR - the unlock ships as-is; booter sanitize was the cleanup)
[  12670ms] INFO : loader::tx: NO-FLR: QUADRO=0x03900888 READOUT_0=0x000003c0 (pre-handoff, Turing FEAT block 0x409654/0x409660)
[  12671ms] INFO : loader::tx: CANARY-PRE: a=0x00000000 b=0x00000000 ctrl_pmc_boot_0=0x164000a1 (as found before any write)
[  12671ms] INFO : loader::tx: CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
[  12671ms] INFO : loader::pci: HANDOFF-PCI gpu cfg00-1f: 1e8910de 00100007 030000a1 00800008 d0000000 6000000c 00000006 7000000c
[  12672ms] INFO : loader::pci: HANDOFF-PCI gpu cfg20-3f: 00000006 00002001 00000000 134d10de fff80000 00000060 00000000 000001ff
[  12673ms] INFO : loader::pci: HANDOFF-PCI cap id=0x01@0x60
[  12673ms] INFO : loader::pci: HANDOFF-PCI cap MSI@0x68: mc=0x0080
[  12674ms] INFO : loader::pci: HANDOFF-PCI cap PCIe@0x78: devcap=0x8de1 devctl=0x2910 devsta=0x0019 lnkcap=0x453d03 lnkctl=0x0142 lnksta=0x1041
```

</details>
