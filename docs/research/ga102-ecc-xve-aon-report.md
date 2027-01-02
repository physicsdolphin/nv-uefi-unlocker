# GA102 (`10de:2208`) Full BAR0 AON PLM Census, Pre-DevInit ECC (`P8`-Safe `0x00ff_feff`), XVE Hidden Capabilities (MSI-X / Cold Reset / Live SR-IOV VF), and Cross-Generation Notes

**Test Platform (strictly volatile — zero OTP fuse or SPI VBIOS writes across all runs):**
- **GPU:** Retail NVIDIA GeForce RTX 3080 Ti Founders Edition (`GA102`, `10de:2208`, `SUBSYS 1535:10de`, `PMC_BOOT_0=0xb72000a1`, BDF `0000:01:00.0`, root port `0000:00:01.1`, VBIOS `94.02.71.00.28`, `12288 MiB` GDDR6X)
- **Host / Driver:** Linux `7.4.0-6-cachyos`, NVIDIA Open Kernel Module `620.85.02` (`GSP-RM`), UEFI loader built from `exp/uefi-txini-ecc` (`x86_64-unknown-uefi`, `tx` feature, Secure Boot signed via `sbctl`)

---

## 1. Executive Summary

Using GA102's `59`-write V67 pivot gate (`falcgen synth --family ga102 --gate pivot`), we audited every SEC2-writable Privilege Level Mask (PLM) across GA102's BAR0 register space, mapped every AON-surviving domain across UEFI FLR + Linux FLR, implemented and hardware-verified opt-in `tx.ini` UEFI arms (`ecc = sram|full|off|stock`, `msix = true`), added matching Linux diagnostic/override/cold-reset tooling in `tools/diag-unlock.py`, and isolated + fixed a critical **`~148 W` `P0` idle power lock** caused by a single bit-pair in `FEAT_OVR_ECC_1 (0x823810)`.

| Capability / Surface | Silicon Result on GA102 (`10de:2208`) | PR Status |
| --- | --- | --- |
| **Pre-DevInit SRAM ECC (`ecc = sram`)** | `0x82380c=0x00989999`, **`0x823810=0x00fffeff`** (excl. pair 4 `R0[b25]`), `0x82382c=0x0f` → `17` SRAM ECC bits (`R0=0xed8ef300`, `R2=0x0e`), `0` VRAM/BW loss, cold-boot **`P8 210/405 MHz 10.19 W` (`Idle=Active`)** | Implemented & cold-boot verified (`loader`, `txini`, `diag-unlock.py`) |
| **Pre-DevInit DRAM+SRAM ECC (`ecc = full`)** | Must arm before GFW DevInit programs `LOCAL_MEMORY_RANGE (0x100ce0)` (`GFW_BOOT=0x101`, `LMR=0x0`); yields consistent `LMR=0x2d8 / FBHUB=0x2bffff / FBPA_CS=0x780` (`11520 MiB`, `1/16` in-band GDDR6X ECC) | Implemented & verified; `0x00fffeff` mask applied |
| **`148 W` `P0` Idle Lock Root Cause** | FLR-isolated binary search over all `12` pairs of `0x823810` proved **pair 4 (`bits 9:8`, mask `0x300` → `R0[b25]`) ALONE** pins `P0 1965/9501 MHz 144–148 W` (`Idle=Not Active`) until FLR; excluding pair 4 drops cold-boot idle from `148 W` → **`8.13–10.19 W` `P8`** | Fixed (`0x00ffffff → 0x00fffeff`) |
| **PCIe MSI-X Unhide (`msix = true`)** | Clearing `NV_XVE_PRIV_MISC_1 (0x08841c)` bit 29 post-FLR re-links `CAP_VNDR (0x0880b4) → 0xc8` (`CAP_MSIX 0x0880c8`, `6` vectors); Linux binds **`IR-PCI-MSIX-0000:01:00.0` vecs `0..5`** natively at boot (`0` idle power penalty) | Implemented & cold-boot verified (`loader`, `txini`) |
| **XVE Cold Reset (`--xve-cold-reset`)** | Opening `XVE_C_PLM (0x088ff8)` + arming `XVE_RESET_CTRL (0x088700)=0x20002` + upstream `reset_subordinate` performs full volatile AON reset back to stock without AC power cycle | Implemented & verified (`diag-unlock.py`) |
| **Live Hardware SR-IOV VF (`01:00.4`)** | Opening `XVE_D0/D4_PLM` (`0x88fe8/fec`), setting `0x88ce4=1` (`TotalVFs 16→1`), `REBAR_CTL=0xc01` (`4G`), `0x8871c b0=0`, `0x8841c b29=0` spawned live HW VF **`0000:01:00.4`** in isolated **IOMMU group `34`** with **3-vec MSI-X `[7c]`** & live BAR0 MMIO (`+0x0=0xb72000a1`). Stock Open-RM `620.85.02` `RMSetSriovMode=1` hits an upstream GA102 NULL-deref oops (see §4.3) | Opt-in `tx.ini` **`sriov = true\|1..16`** + **`rebar_cap = 128MB..2048GB`** (`loader`, `txini`, RO diag in `diag-unlock.py`) |
| **HW Row Remapper (`0x823824=0x3`)** | SEC2-direct behind `0x823b00` (`SOURCE_ENABLE=0x4`) latched `0x823824=0x3`, set `R2[b0]=1`, and caused GFW DevInit to reserve `-12 MiB` (`12288→12276 MiB`). Retail SPI lacks InfoROM `RRL` (`RM` returns `NV_ERR_NOT_SUPPORTED`) and VBIOS `NPDE` is RSA-3072 signed ∴ skipped in daily `10w` payload | Documented (complete `R2[3:0]` decode) |
| **PCI DID / SubsysID Override** | Sealed by hardware: `DEVID_SW_OVR_DIS (0x820584)=1`, `NV_XVE_ID (0x88000)` RO, `SUBSYS_ALIAS (0x88040)` silently ignores writes (`0x153510de` unchanged) | Closed (hardware wall) |
| **Complete BAR0 AON PLM Census** | Audited all `22+` BAR0 subsystems; A/B proved every AON survivor (`FEAT`, `XVE`, `XP3G_PHY`, `PTRIM_SYS`, `PTRIM_GPC 0x136ff0`, `NV_P2P 0x13affc`, `PMGR 0x00e5c4`) and confirmed all other engine PLMs reset on FLR | Complete (§2) |

---

## 2. Complete GA102 BAR0 AON vs. FLR-Reset PLM Census

Every SEC2-writable PLM (`PL3/PL2` write enabled, `SOURCE_ENABLE` bit 2 = SEC2 set, `PL0` write closed) across GA102's BAR0 was probed via V67 SEC2 payloads and audited post-FLR on Linux.

### 2.1 AON-Surviving Domains (Survive UEFI FLR & Linux FLR)

| Domain | Surviving PLMs | A/B Silicon Proof & Hardware Purpose | Needed in Daily Payload? |
| --- | --- | --- | --- |
| **`FEAT` (`0x8238xx`)** | `0x823804` (`FEAT_OVR_PLM`), `0x823800` (`FEAT_PLM_0`); SEC2-direct `0x823b00→0x823824` | Gates Quadro (`0x823808`), compute selectors `SS0/SS1` (`0x82381c/20`), and ECC overrides `0x82380c/10/2c`; `0x823b00` is SEC2-only (`SOURCE_ENABLE=0x4`) for `ROW_REMAP (0x823824)` | **Yes** (`0x823804`, `0x823800`) |
| **`XVE` (`0x088xxx`)** | `14/14` incl. `0x88ff8` (`C`), `0x88fec` (`D4`), `0x88ed0` (`ED0`), `0x88fe8` (`D0`), `0x88ab4` (`B`) | Gates `XVE_RESET_CTRL` (`0x88700`, cold reset), SR-IOV/ARI unhide & BAR1 override (`0x8871c/724`), ReBAR max cap (`0x88dcc`), and `TotalVFs` (`0x88ce4`). (`0x8841c` MSI-X unhide is already PL0-open at stock) | **Yes** (`4` core XVE PLMs) |
| **`XP3G_PHY` (`0x08exxx`)** | `14/14` (`0x8e1b0..ec`) | Unlocks `XP3G_OVR0..3` (`0x8e110..1c`) & `XP3G_VAL0..3` (`0x8e120..2c`) (`wmask=0xffffffff`), live-overriding PCIe PHY fuse status (`0x8e100/108/10c`). Redundant on retail Gen4 x16 | No |
| **`PTRIM_SYS` (`0x137xxx`)** | `8/8` (`0x137c94/cd4/f34/f3c/f58/f68/f7c/f80`) | Unlocks PL0 writes to clock/frequency-counter config (`0x137620/668`, `0x1377f4/f8/fc`, `0x137800`, `0x137ef0`). No gated pro feature | No |
| **`NV_P2P` (`0x139000..0x13afff`)** | `1/1` (`0x13affc`, stock `0xffffff8f`) | **A/B proven gate (`open=True → closed=False`)** of hardware PCIe P2P / GPUDirect write-request mailbox config regs (`0x13905c`, `0x139060`, `0x139064`, `0x139300` — exact regs GSP-RM programs for multi-GPU P2P). GSP already has PL2/3 access; only useful for bare-metal PL0 P2P research | No |
| **`PTRIM_GPC` (`0x132000..0x136fff`)** | `1/11` (`0x136ff0`, stock `0x0004ebcf`) | **A/B proven gate (`open=True → closed=False`)** of the **AVFS ADC controller** calibration/sampling config (`0x136ea4` `wmask=0x83ff1fff`, `0x136ea8` `wmask=0xffffffff`), adjacent to live free-running ADC telemetry (`0x136e94/9c/a0/ee4`). `NAFLL0 0x13641c/20/24` were always-open; `0x136e90[b3]` (`6.25 mV` vs `10 mV` ADC step) stays gated by FLR-reset `0x136ff4..fc` | No |
| **`PMGR` (`0x00d000..0x00efff`)** | `1` (`0x00e5c4`, stock `0xffffffcf`) | `0xe4a0..e5c0` stay RO (`0xe4a4..e59c` is static 63-dword power-up SRAM), `0xe690` is always-open (`open=True → closed=True`). No actionable unlock found | No |

### 2.2 Confirmed FLR-Reset Domains (`0` PLMs Survived FLR)

`LEGACY_21` (`0/22`, `0x021000..78`), `THERM` (`0/22`, `0x020xxx`), `PBUS` (`0/7`), `PGC6` (`0`), `PMC` (`0`), `PTOP` (`0`), `PFB_FBHUB` (`0/9`), `FBPA_BC` (`0/7`), `PDISP_TOP` (`0/1`, `0x611718`), `PGRAPH_HUB` (`0/1`, `0x4041ec`), `NVDEC0` (`0/5`, `0x848298/3f0..fc`), `PLTCG_BC` (`0/4` broadcast L2 samples), `PGRAPH_FECS / GPCCS_BC` (`0/4`), and Falcon engine PLMs (`PMU 0x10ab80`, `GSP 0x110b9c`, `SEC2 0x840e3c`).

**Optimal Daily GA102 Payload (`10` writes, `v67-ga102-daily-full-caps.bin`):**
`0x823804=0xffffffff, 0x823800=0xffffffff, 0x88ff8=0xffffffff, 0x88fec=0xffffffff, 0x88ed0=0xffffffff, 0x88fe8=0xffffffff`（仅 PLM 门；SS0/SS1/Quadro 与 witness 已按 #686 移出载荷，历史 10 写版本见上文）。

**Default 44-write PLM-only all-AON golden (2027-01-02; #686 fix: removed the former 42-write image's non-PLM Quadro/SS0/SS1/witness writes so `quadro = false` is authoritative):**
`falcgen synth --family ga102 --gate aon-all` / `assets generate-ga102 --golden aon-all` / maker `-Ga102Payload aon-all` / `--ga102-payload aon-all` produces SHA-256 `632b6828…` (FNV-1a32 `0x96010201`): 10 core PLM gates (FEAT_PLM/FEAT_PLM_0, XVE C/D4/ED0/D0, XVE_B/fe4/D8/ff4) plus 34 AON completeness/research PLM gates (FEAT tail `0x823b00..1c`: `0x823b00` row-remap, `0x823b04` GFX_SPEED_SELECT, `0x823b08` KFUSE, `0x823b0c`/`0x823b10` GPC reshift, `0x823b18` MEMQUAL, `0x823b1c` SECURITY_MONITOR, `0x823b14` stock-open omitted; XP3G_PHY `0x8e1b0..ec`, PTRIM_SYS 8, NV_P2P `0x13affc`, PTRIM_GPC `0x136ff0`, PMGR `0x00e5c4`); the six added FEAT-tail gates are FLR-surviving per issue #169 (comment 8284103529); every write is a PLM gate `<- 0xffffffff`, no `0x88ffc` (stock open), no SS0/SS1/Quadro/witness and no SRIOV/ReBAR/ECC/row-remap value writes, no FBPA/HBM gates. Host-side SS0/SS1 and conditional Quadro writes run after the payload behind the opened FEAT_PLM. The pivot tail retains PR #479's SE mutex 3 dynamic release + `0x81EE` clean HS exit. Historical reference: #660 silicon-validated the superseded 42-write image `136f4a1d…` (all 42 writes executed, witness 0xc0de7778, 40/42 exact readback; notes `0x823b00=0x00004bff` upper mask preserved and `0x8e1dc` XP3G_PHY closed in-OS after Windows init); the 44-write PLM-only chain awaits its own readback. This is the default GA102 golden (`assets generate-ga102` / maker `-Ga102Payload aon-all`); the historical 1-write `2a0aa1f8…` remains selectable with `--golden default` / `-Ga102Payload default`. Capability/value changes stay opt-in `tx.ini` arms and all gates are read back before use.

---

## 3. `FEAT` Cluster (`0x8238xx`) & ECC Deep Dive

### 3.1 Complete `FEAT_READOUT_0 (0x823814)` & `FEAT_READOUT_2 (0x823828)` Map (GA102)

- **`FEAT_OVR_ECC (0x82380c)`** (6 nibbles `[b3=OVR, b0=EN]`, stock `0x00888888`) → `R0[17:12]`:
  - `b12`: `SM_LRF`, `b13`: `SM_L1_DATA`, `b14`: `SM_L1_TAG`, `b15`: `LTC` (L2), `b16`: `DRAM` (GDDR6X), `b17`: `SM_CBU`
- **`FEAT_OVR_ECC_1 (0x823810)`** (12 pairs `[2p+1:2p]`, stock `0x002aaaaa` on GA102, `0x00aaaaaa` on AD10x):
  - `p0 (1:0) → R0[18]`, `p1 (3:2) → R0[19]`, `p2 (5:4) → R0[23]`, `p3 (7:6) → R0[24]`
  - **`p4 (9:8, mask 0x00000300) → R0[25]`** ← **SOLE `P0 148 W` LOCK CULPRIT ON GA102**
  - `p5 (11:10) → R0[26]`, `p6 (13:12) → R0[27]`, `p7 (15:14) → NO_READOUT`
  - `p8 (17:16) → R0[29]`, `p9 (19:18) → R0[30]`, `p10 (21:20) → R0[31]`, `p11 (23:22) → R2[3]`
- **`FEAT_OVR_ECC_2 (0x82382c)`** (2 pairs, stock `0x00000008` on GA102, `0x0000000a` on AD10x) → `R2[2:1]`
- **`FEAT_OVR_ROW_REMAP (0x823824)`** (behind SEC2-only `0x823b00`, write `0xb → latches 0x3`) → `R2[0]` (`ROW_REMAP_EN`)

### 3.2 Root Cause & Fix of the `~148 W` `P0` Idle Power Lock

With the original `0x823810 = 0x00ffffff` mask, GA102 booted with `Clocks Event Reasons -> Idle: Not Active`, stuck at `P0 (1965–1980 MHz / 9501–10801 MHz, 144–148 W)` — and the state latched in silicon across `modprobe -r` / `modprobe` even after restoring `0x823810 = 0x002aaaaa`, until a PCIe FLR cleared it.

**FLR-isolated register & bit-pair bisect (`bisect-ecc-p0.py` + `bisect-ecc1-bits.py`, `16 s` settle + `-pm 1`):**

| Case | `0x82380c` / `0x823810` / `0x82382c` | `R0` / `R2` | Idle State (`nvidia-smi`) |
| --- | --- | --- | --- |
| Stock baseline | `0x00888888` / `0x002aaaaa` / `0x08` | `0x00000300` / `0x01` | `P8, 210/405 MHz, 8.13 W, Gen1, Idle=Active` |
| `ECC0` SM + LTC L2 | `0x00989999` / `0x002aaaaa` / `0x08` | `0x0002f300` / `0x01` | `P8, 210/405 MHz, 8.41–8.55 W, Gen1, Idle=Active` |
| `ECC2` only | `0x00888888` / `0x002aaaaa` / `0x0f` | `0x00000300` / `0x07` | `P8, 210/405 MHz, 8.36 W, Gen1, Idle=Active` |
| `ECC1` all 12 pairs | `0x00888888` / `0x00ffffff` / `0x08` | `0xef8c0300` / `0x09` | **`P0, 1965/9501 MHz, 138–148 W, Gen4, Idle=Not Active`** |
| `ECC1` pair 4 ONLY | `0x00888888` / `0x002aabaa` / `0x08` | `0x02000300` / `0x01` | **`P0, 1980/9501 MHz, 144.27 W, Gen4, Idle=Not Active`** |
| `ECC1` pairs `0..3,5..11` + `ECC0` + `ECC2` | `0x00989999` / **`0x00fffeff`** / `0x0f` | `0xed8ef300` / `0x0f` | **`P8, 210/405 MHz, 8.13 W, Gen1, Idle=Active`** |
| **Cold UEFI boot (`ecc = sram` + `msix = true` + 5 GPU svcs)** | `0x00989999` / **`0x00fffeff`** / `0x0f` | `0xed8ef300` / `0x0e` | **`12288 MiB, P8, 210/405 MHz, 10.19 W, Gen1, Idle=Active`** |

Disassembly of `gsp_ga10x.bin` (`620.85.02`) confirmed GSP-RM only reads `0x823814` once (`kmemSysIsDramEccEnabled_GA100`, bit 16); `R0[b25]` is hardware-wired directly to its silicon block (consistent with PMU SRAM ECC inhibiting idle P-state transitions without a pre-boot PMU scrub).

### 3.3 Pre-DevInit FLR Window Requirement for `ecc = full`

Writing `ecc = full` (`dram_b16=1`) *after* `GFW_BOOT == 0xff` leaves `LOCAL_MEMORY_RANGE (0x100ce0)=0x308` / `FBHUB (0x100b18)=0x2effff` (`12288 MiB`) mismatched against `FBPA_CSTATUS (0x9a020c)=0x780` (`11520 MiB`), triggering `kbusVerifyBar2_GM107: L2 evict failed` on driver load. Arming inside the post-FLR pre-DevInit window (`GFW_BOOT=0x101`, `LMR=0x0`, ~`127 ms` post-FLR) lets GFW DevInit program consistent `LMR=0x2d8 / FBHUB=0x2bffff / FBPA_CS=0x780`. Both `loader/src/tx.rs` and `diag-unlock.py` enforce `LMR == 0` guards before enabling `full`.

### 3.4 Row Remapper (`0x823824`) & Why SPI InfoROM `RRL` Cannot Be Added Volatily

Inspection of the 1 MiB retail SPI flash dump (`stock-3080ti-fe.rom`) shows FWSEC (`0x35b84..0x35c1f`) contains the built-in `RRL/ECC/IMG` parser table (explaining why `0x823824=0x3` caused GFW to reserve `-12 MiB`), but the SPI flash carries only RSA-3072 `NVGI` certs (`0xd6e00`/`0xd8e00`) and **zero InfoROM JFFS partition** (`0x8c000..0xd6000` is empty `0xFF`). Both FWSEC and signed GSP-RM read InfoROM directly from SPI flash (no host-RAM override), and chaining a `ctype=0x70` InfoROM image in VBIOS `NPDE` breaks the VBIOS RSA-3072 signature.

---

## 4. XVE Hidden Capabilities (`0x088xxx`)

1. **PCIe MSI-X (`tx.ini`: `msix = true`):** Post-FLR after DevInit finishes, clearing `NV_XVE_PRIV_MISC_1 (0x08841c)` bit 29 (`CYA_HIDE_MSIX_CAP`) re-links `CAP_VNDR (0x0880b4)` next-cap pointer `0x00 → 0xc8`, exposing `CAP_MSIX (0x0880c8)=0x00050011` (`6` vectors). Verified cold-boot on Linux (`IRQ 86..91 IR-PCI-MSIX-0000:01:00.0`, `0` idle power penalty, `P8 10.19 W`). Guarded on `(CAP_MSIX & 0xff) == 0x11` with automatic rollback on readback mismatch.
2. **XVE Volatile Cold Reset (`diag-unlock.py --xve-cold-reset`):** Behind `XVE_C_PLM (0x088ff8)=0xffffffff`, writing `XVE_RESET_CTRL (0x088700)=0x00020002` + upstream bridge `reset_subordinate` resets AON state cleanly back to stock without AC power cycle.
3. **Live Hardware SR-IOV VF (`0000:01:00.4`, `tx.ini`: `sriov = true | 1..16 | off`) & Open-RM `620.85.02` Finding:**
   - **UEFI opt-in config (`tx.ini`)**: `sriov = true` unhides SR-IOV ext cap `0x0010` at `0x088bcc` POST-FLR by clearing `XVE_71C (0x08871c)` bit 0 behind `XVE_D4_PLM (0x088fec)`; `sriov = <1..16>` additionally sets `XVE_CE4 (0x088ce4) = N` behind `XVE_D0_PLM (0x088fe8)` and readback-verifies `REBAR_HDR → 0xbcc`, `SRIOV_HDR & 0xffff == 0x0010`, and `SRIOV_VFS (0x088bd8) == (N<<16)|N` (auto-restoring on mismatch).
   - With `XVE_D0/D4_PLM` open, setting `XVE_CE4 (0x88ce4)=1` (`TotalVFs 16→1`), `REBAR_CTL (0x88bc0)=0xc01` (`4G`), `0x8871c b0=0`, `0x8841c b29=0`, and binding PF to `pci-pf-stub` spawned live HW VF **`0000:01:00.4`** inside existing `00:01.1` bridge windows (`BAR0 256K @ 0xdf0c0000`, `BAR1 256M @ 0xf900000000`, `BAR3 32M @ 0xf912000000`), isolated in **IOMMU group `34`** (PF=`13`), with **`[7c] MSI-X: Count=3`**, answering live VF BAR0 MMIO (`+0x0000=0xb72000a1`, `MAILBOX_SCRATCH0/1=0x676d9282/0xe05d1c04`). Clean teardown restored `P8` with `0` Xids.
   - **Open-RM `620.85.02` caveat:** Loading Open-RM with `NVreg_RegistryDwords=RMSetSriovMode=0x1` enabled `bSriovEnabled=1` and enlarged GSP WPR2 (`256 → 603 MiB`), triggering an upstream kernel NULL-deref oops (`RIP=0x0` in `kgspAllocateScrubberUcodeImage_IMPL`: `ksec2GetBinArchiveSecurescrubUcode_HAL` is bound only for `AD10X`, `NULL` on `GA102`). Community SR-IOV vGPU setups (e.g. `noon-at-cgn/geforce-sriov`) avoid this by running the proprietary vGPU host stack (CPU-RM) + host/guest patches on top of the same XVE SR-IOV/ARI/ReBAR unhide primitives.
4. **ReBAR Cap Expansion (`16 GiB → 256 GiB`, `tx.ini`: `rebar_cap = 128MB..2048GB | 1..15 | off`)**: Opening `XVE_ED0_PLM (0x88ed0)` → writing `XVE_CFG_DCC (0x88dcc)[3:0]` POST-FLR live-expands `REBAR_CAP (0x88bbc)` from `0x0007fc00` (`16 GiB`) up to `0x007ffc00` (`256 GiB`, incl. `32/64/128/256 GiB`, up to `2048 GB` selector `15`), readback-verified with automatic rollback on mismatch; opening `XVE_D4_PLM (0x88fec)` → `XVE_CYA_724 (0x88724)[5:0]` live-overrides `REBAR_CTL (0x88bc0)[12:8]`. Live `16G → 4G` resize + PCI rescan verified; `32 GiB` boot/rescan was not run because `16 GiB` already covers all `12 GiB` of RTX 3080 Ti VRAM.
5. **PCI DID / SubsysID Override (Hardware Wall)**: `DEVID_SW_OVR_DIS (0x820584)=1`, `DSOV=1`, `NV_XVE_ID (0x88000)` RO, `NV_XVE_SUBSYSTEM_ALIAS (0x88040)` silently ignores writes (`0x153510de` unchanged); `0x88624/2c/34/3c` RO; `0x88660` has `wmask=0xf` with `0` cap side effects.

---

## 5. Cross-Generation Behavior (`20 / 30 / 40 / 50` Series) & Call for Community Testing

### 5.1 What Happens on Each Architecture Today

| GPU Family | `tx.ini` `msix = true` | `tx.ini` `ecc = sram\|full` | `diag-unlock.py` (`--ecc-override` / `--xve-cold-reset`) | Evidence Basis |
| --- | --- | --- | --- | --- |
| **Turing (`TU10x`, RTX 20 / CMP)** | **Opt-in, guarded & expected to work** — the only isomorphic PR feature. Repo evidence confirms retail `TU106` has `0x8841c=0x20b40500` (b29=1 hidden) vs datacenter `T10` `0x00b40500` (b29=0 visible). Guards on `CAP_MSIX (0x880c8) & 0xff == 0x11` & restores on mismatch | **Skipped (`0` writes)** — Turing lacks the `0x8238xx` cluster (`!family_is_turing` gate); `XVE_D0/D4/D8/C_PLM` all read `0xbadf5040` on TU106, so ReBAR cap / SR-IOV / XVE cold reset are unavailable too | **Refused (`ValueError`, `0` writes)** — Ampere/Ada only | Repo `TU102`/`TU106` dumps (`docs/evidence/tu10*`) |
| **Ampere (`GA10x`, RTX 30)** | **Silicon-verified on `GA102` (`10de:2208`) & `GA104M` (`10de:24dd`)** — `6`-vec MSI-X live (`P8 10.19 W` on GA102; `6` vecs on GA104M laptop — pin root port `power/control=on` before `remove+rescan` on laptops to prevent ACPI `_PR3` D3cold wipe) | **Silicon-verified on `GA102` & `GA104M`** — identical `0x823810` map & sole `pair 4` (`R0[b25]`) culprit (`0x00fffeff`); `ecc = sram` hits `P8` (`10.19 W` GA102 / `11.36 W` GA104M); `ecc = full` armed pre-DevInit (`LMR=0`, after brief post-FLR `FEAT_PLM_0` `0x0004abcf→0xffffffff` transient) yields `15/16` VRAM (`11520 MiB` GA102 / `7680 MiB` `P8 10.83 W` GA104M) | **Silicon-verified on `GA102` & `GA104M`** (`--ecc-override`, `--xve-cold-reset`, `bisect_ecc1_p0.py`) | Live `GA102` (`10de:2208`) + `GA104M` (`10de:24dd`, `@nima3333`) |
| **Ada (`AD10x`, RTX 40)** | **Opt-in, guarded & expected to work** (no payload change needed). Repo `AD107` dumps confirm identical `0x8841c=0x20b60500` (b29=1) and `XVE_C/D0/D4_PLM` (`0x88ff8/fe8/fec`). Auto-rolls back if `0x880b4` next-ptr ≠ `0xc8` | **Loader `ecc` enabled for Ada (2027-01-02).** The AD10x default 6-write payload (`703f922c…`) now opens `FEAT_PLM_0 (0x823800)`, `XVE_D4_PLM (0x88fec)`, and `XVE_D0_PLM (0x88fe8)`, so `ecc = sram` / `full` runs through the same pre-DevInit window with the same `0x00fffeff` / `0x0000000f` masks, and `sriov` runs through the same POST-FLR XVE path (Ada stock is `0x00aaaaaa` / `0x0a`; no Ada silicon evidence yet — readback is the verdict, and a P0 report should run the pair bisect). `rebar_cap` remains deferred because the default payload does not open `XVE_ED0_PLM (0x88ed0)`; 40-series ReBAR keeps the existing XVE pair flow. `diag-unlock.py --ecc-override` still admits Ada with Ada-aware `stock` defaults (`0x00aaaaaa` / `0x0a`), rollback-safe | `loader` and `diag-unlock.py` admit Ada; **needs Ada live verification of `sram`/`full` and the P0 mask** | Repo `AD106`/`AD107` dumps (`docs/evidence/ad10*`) |
| **Blackwell (`GB20x`, RTX 50)** | **Completely bypassed (`0` writes).** `GB20x` has no SEC2 booter path (`asset_family()` skips TX), and PCIe config moved from `NV_XVE` (`0x88000`) to `NV_EP_PCFG_GPU` | **Completely bypassed (`0` writes).** `GB20x` has no PL3 TX path (`0x823804=0xfffffb8f` PL3-only; `0x823810=0xaa2a2aaa` on GB205/206, `0x002a2aaa` on GB202) | **Explicitly refused (`ValueError`, `0` writes).** Read-only sampling (`diag-unlock.py` / `ssdiag`) works safely | `docs/blackwell-gb20x-status.md` |

### 5.2 Addendum: Call for Community Testing (`RTX 20 / 30 / 40 / 50` Series)

Everything in this PR is **strictly opt-in** (disabled by default unless explicitly enabled in `tx.ini` or passed via CLI flags) and **strictly volatile** (zero OTP / SPI VBIOS writes; AC power cycle restores 100% stock). We would love community validation reports on non-GA102 cards:

1. **RTX 40-Series (Ada `AD102 / AD103 / AD104 / AD106 / AD107`) — Highest Priority:**
   - **Test 1 (`msix = true` alone, works with your existing payload — no payload change needed!):**
     Add `msix = true` to `tx.ini`, boot, and report:
     - `POST-FLR MSIX:` line from `loader.log`
     - `grep nvidia /proc/interrupts` (Linux) or Device Manager IRQ count (Windows)
     - Idle P-state & power (`nvidia-smi --query-gpu=pstate,power.draw --format=csv,noheader`)
   - **Test 2 (`ecc = sram`; the 2027-01-02 default `703f922c…` payload already opens `0x823800=0xffffffff`):**
     Add `ecc = sram` to `tx.ini`, boot, and report:
     - `PRE-GFW ECC` / `POST-FLR ECC` / `POST-GOP: ECC` lines from `loader.log` (especially whether `readout0` / `readout2` pass verification or auto-rollback!)
     - Idle P-state & wattage after 20 s (`nvidia-smi --query-gpu=memory.total,pstate,clocks.gr,clocks.mem,power.draw,clocks_event_reasons.gpu_idle --format=csv,noheader`) — **specifically checking whether `0x00fffeff` achieves `P8` idle on Ada or if Ada has a different `P0`-locking pair in `0x823810`!**
     - If Ada hits `P0`, run `sudo python3 tools/bisect_ecc1_p0.py` (~2 min, auto-detects BDF + Ada stock `0x00aaaaaa`, zero reboots) to pinpoint the exact pair(s) and `safe_ecc1` mask.
   - **Test 3 (Optional `ecc = full` & `--xve-cold-reset`):**
     Confirm whether `ecc = full` boots cleanly with consistent `LMR`/`FBPA_CS`/`FBHUB` and idles at `P8` on GDDR6/GDDR6X Ada cards, and whether `--xve-cold-reset` (with `0x88ff8=0xffffffff`) resets AON cleanly.
2. **Other Ampere (`GA104 / GA106 / GA107`, RTX 3060 / 3070 / 3080 / 3090):**
   - Confirm `ecc = sram` (`0x00fffeff`) + `msix = true` both hit `P8` idle and `6`-vec MSI-X, and check whether `ecc = full` also drops to `P8` with `0x00fffeff`.
3. **Turing (`TU102 / TU104 / TU106`, RTX 20-Series):**
   - Confirm `msix = true` unlinks/re-links `0x880b4 → 0xc8` cleanly on Turing without affecting idle power or `TX` handoff.
4. **RTX 50-Series (Blackwell `GB202 / GB203 / GB205 / GB206`) — Read-Only Sanity Check Only:**
   - Run `python3 tools/diag-unlock.py` (read-only default) and confirm zero writes, clean refusal on `--ecc-override` / `--xve-cold-reset`, and report stock `0x82380c / 0x823810 / 0x823814 / 0x823828 / 0x82382c` values for cross-chip tracking.
