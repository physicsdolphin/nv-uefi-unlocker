First silicon verification of the optional **`ga102` 42-write `aon-all` golden (`v67-ga102-aon42.bin`, SHA-256 `136f4a1d...e61ae`, `fnv1a32=0xeac06958`)** on **`GA106`** (`PMC_BOOT_0 = 0xb76000a1`) — tested simultaneously across **two `GA106` cards** (desktop eGPU + MUXless internal laptop dGPU) after a full cold power-off of both host and eGPU.

---

### Hardware & Environment
- **Host:** ASUS TUF Gaming A15 `FA506QM` (Ryzen 7 5800H, BIOS `FA506QM.314`, 32 GiB RAM, MUXless hybrid display)
- **GPU 1 (eGPU, PCIe Gen3 x4, BDF `04:00.0`):** Gigabyte GeForce RTX 3050 8 GB (`GA106`, `10de:2507`, SUBSYS `1458:40AA`, VBIOS `94.06.37.40.40`, 130 W / 164 W, ReBAR `8192 MiB`)
- **GPU 2 (internal, PCIe Gen3 x8, BDF `01:00.0`):** ASUS GeForce RTX 3060 Laptop 6 GB (`GA106`, `10de:2520`, SUBSYS `1043:16A2`, VBIOS `94.06.17.00.5f`, 80 W / 95 W, ReBAR `8192 MiB`)
- **OS / Driver:** Windows 11 Pro 26H2 (`26300.10253`), NVIDIA `621.47` (`32.0.16.2147`, LEGACY mode), `disable-rtd3.ps1` applied (`EnableRuntimePowerManagement = 0` on both adapters), Secure Boot OFF, BitLocker ON
- **Build:** `nv-uefi-unlocker v2.3.0-rc8`, built via `make-usbroot.ps1 -Family localhost -Ga102Payload aon-all -NoMarkerPrompt -InstallTo D:\`, no `tx.ini` (default Tensor SS + Quadro ON; no `ecc`/`sriov`/`msix` arms enabled for this pure PLM readback pass)

---

### EFI Execution Result (`loader.log`, 2/2 Targets Green)
- Payload verified: `fnv1a32=0xeac06958` (`ga102 aon-all optional 42-write; sha256 136f4a1d...`)
- **Both GPUs (`2520` and `2507`):**
  - `BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff` (~18.45 ms on `2507`)
  - `POST-FLR: selectors survive AON (ss0=0x88888888 ss1=0x8)`, `QUADRO ovr=0x03900888 readout0=0x00000300`
  - `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 CANARY=intact(0x0164c0de/0x0165cafe)`
  - `HANDOFF-OUT: ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`
  - `TX: multi-GPU pass complete (2 target(s): 2 attempted, 0 skipped)`

---

### In-OS PLM Readback Diff: 1-Write `default` vs 42-Write `aon-all` (`ssdiag 0.9.16`)

All **13 additional PLM gates** below flipped OPEN and **survived FLR + Windows 11 driver `621.47` initialization** identically on **both** `2507` (desktop GA106) and `2520` (mobile GA106):

| Register | Offset | 1-Write (`default`) | 42-Write (`aon-all`) | Verdict (`2507` & `2520`) |
|---|---:|---:|---:|---|
| `XVE_B_PLM` | `0x00088ab4` | `0xffffff8f` | **`0xffffffff`** | **OPEN** |
| `XVE_D0_PLM` | `0x00088fe8` | `0xffffffcf` | **`0xffffffff`** | **OPEN** |
| `XVE_D4_PLM` | `0x00088fec` | `0xffffffcf` | **`0xffffffff`** | **OPEN** |
| `XVE_D8_PLM` | `0x00088ff0` | `0xffffffcf` | **`0xffffffff`** | **OPEN** |
| `AD1X_XVE_PLM` | `0x00088ff4` | `0xffffff8f` | **`0xffffffff`** | **OPEN** |
| `XVE_C_PLM` | `0x00088ff8` | `0xffffff8f` | **`0xffffffff`** | **OPEN** |
| `XP3G_PLM0` | `0x0008e1b0` | `0xffffff8f` | **`0xffffffff`** | **OPEN** |
| `XP3G_PLM4` | `0x0008e1b4` | `0xffffffcf` | **`0xffffffff`** | **OPEN** |
| `XP3G_PLM8` | `0x0008e1b8` | `0xffffffcf` | **`0xffffffff`** | **OPEN** |
| `XP3G_PLMC` | `0x0008e1bc` | `0xffffffcf` | **`0xffffffff`** | **OPEN** |
| `PTRIM_GPC_PLM` | `0x00136ff0` | `0x0004ebcf` | **`0xffffffff`** | **OPEN** |
| `FEAT_0_PLM` | `0x00823800` | `0xffffff8f` | **`0xffffffff`** | **OPEN** |
| `FEAT_PLM` | `0x00823804` | `0xffffffff` | **`0xffffffff`** | **OPEN** |
| `0x823b00` (ext. PLM) | `0x00823b00` | `0x00004b8f` | **`0x00004bff`** | **OPEN (`[7:4] 8 -> f`)** |

**Unchanged / Clean Checks:**
- `VERDICT [ampere]: UNLOCKED (override values live)` + `CANARY: intact + SS live` on both cards
- `SEC_MON (0x825800) = 0x00000000` (CLEAN — zero security monitor faults)
- `PMGR_I2C_PLM[2] (0xd7a8) = 0x8014ffcf` (unchanged), `FUSE OPTB (0x8200d0..f4)` unchanged, `DSOV (0x820084) = 1`, `SECURE_FUSE_RESENSE_DISABLE (0x821058) = 1`

---

### In-OS Tensor Benchmark Sanity Check Under `aon-all` (`4096³` cuBLAS GEMM, 80 iters median)

| GPU | FP16 (FP32 acc) | BF16 (FP32 acc) | TF32 | FP32 (control) | FP16 (FP16 acc) |
|---|---:|---:|---:|---:|---:|
| **RTX 3050 8 GB (`2507`)** | **34.77 TFLOPS** | **37.69 TFLOPS** | **18.71 TFLOPS** | 6.32 TFLOPS | 36.33 TFLOPS |
| **RTX 3060M 6 GB (`2520`)** | **39.98 TFLOPS** | **45.15 TFLOPS** | **22.22 TFLOPS** | 6.75 TFLOPS | 42.49 TFLOPS |

*(Stock baseline: `2507` FP16 19.27 / BF16 19.15 / TF32 9.62 TFLOPS; `2520` FP16 27.12 / BF16 26.63 / TF32 13.28 TFLOPS. Exact matrix output `C[0]=1.0000` verified on all runs; zero instability or TDR.)*
