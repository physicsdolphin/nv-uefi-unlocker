### Summary
Successfully unlocked Tensor/FEAT gates via `nv-uefi-unlocker v2.3.0-rc7` (USB FAT32 boot, Secure Boot OFF, `tx.ini` chainload) and unlocked 1 recoverable TPC (`GPC1 TPC0` `[REC]`) in Windows 11 using `ssdiag 0.9.14` (`--ovr-race --sync-wpr`), scaling the RTX 4050 Laptop GPU from **10/12 TPC (20 SM / 2,560 CUDA)** to **11/12 TPC (22 SM / 2,816 CUDA)**.

### Hardware & Environment
- **Laptop / Board:** LENOVO 83JC (`LNVNB161216`, BIOS `PQCN32WW`)
- **CPU:** AMD Ryzen 7 7435HS (no iGPU — dGPU drives display directly)
- **GPU:** NVIDIA GeForce RTX 4050 Laptop GPU (`AD107` Rev A1, `10de:28e1`, Subsys `17aa:3e3c`, VBIOS `95.07.42.00.9f`)
- **OS & Driver:** Windows 11 26H2 (Build `26300.10253`), NVIDIA Driver `32.0.16.2147` (`621.47`, Legacy mode)
- **Boot & Power Config:** Secure Boot OFF, `EnableRuntimePowerManagement = 0`, FAT32 USB (`G:\`) with `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`

### TPC / SM Topology (Before -> After)
- **Stock:** `10/12 TPC` (`20/24 SM` / `2,560 CUDA`, `80 TMUs`) — `GPC0 TPC3` = `[DEF]`, `GPC1 TPC0` = `[REC]`, `GPC2` = all 4 `[ON]`
- **Unlocked (`--ovr-race --sync-wpr`):** `11/12 TPC` (`22/24 SM` / `2,816 CUDA`, `88 TMUs`) — `GPC1 OVR=0x1`, `STATUS=0x30`

### `ssdiag` `--ovr-race --sync-wpr` Log
```text
ovr-race: PCI\VEN_10DE&DEV_28E1&SUBSYS_3E3C17AA&REV_A1\4&916989f&0&0009 BAR0=0x80000000 PMC_BOOT_0=0x197000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x31 -> drop 0x1 / target 0x0 | experimental_opt=false
PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000030 -> OK
[+917.657ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
[+1007.669ms] PHASE 2 drop (T_gsp+90.012ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000031 OK
[+1054.157ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 46.500ms)
[+1055.162ms] PHASE 3 restore (WPR1-lock+1.005ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000030 OK
final: OVR=0x00000001 STATUS=0x00000030 PMC_BOOT_0=0x197000a1 BAR0=0x80000000 OK
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
```

### Notes
- Putting `tpc_unlock = all-off` in `tx.ini` on AD107 triggers `ETPCUNSUPPORTED` at boot as documented; leaving `tx.ini` without `tpc_unlock` to open `RECONFIG_PLM` and running `ssdiag --ovr-race --sync-wpr` in Windows succeeded on the first try with no Code 43.
