# NVIDIA RTX PRO 6000 Blackwell Workstation Edition (`10de:2bb1`, GB202): Read-Only BAR0 Reference Dump

Captured 2027-01-02 on Ubuntu (kernel `7.0.0-43-generic`, NVIDIA driver `595.99.02`, CUDA `13.2`) via pure read-only `O_RDONLY` / `PROT_READ` mmap of `/sys/bus/pci/devices/0000:46:00.0/resource0` while the driver remained bound. Zero writes performed; no `--fuserows` / raw PDI dump included.

## Why this sample is notable

- **First `10de:2bb1` (RTX PRO 6000 Blackwell Workstation Edition, GB202) sample in the repo.**
- Provides **stock full-speed workstation Blackwell `FEAT` reference values** (`0x00823808..0x0082382c`, `READOUT_1=0x00000000`, `SS0=0x03734076`, `SS1=0x00077000`).
- **Topology:** `12 GPC × 8 TPC` (`96 TPC / 192 SM` full die), with **only 2 TPCs disabled** (`GPC0.TPC3` `STAT=0x08` and `GPC1.TPC0` `STAT=0x01`; `GPC2..11` all `0x00`) → **`94/96 TPC` = `188 SM` / `24,064` CUDA cores** (matches official retail spec).
- **Gate / PLM layout (Blackwell):**
  - `FUSEWDATA_PLM (0x8200f4)` = `0x00800b8f`
  - `FUSECTRL_PLM (0x8200f8)` = `0xfffffb8f`
  - `FUSEOPT_PLM (0x8200fc)` = `0xfffffbff`
  - `FEAT_PLM_823800/823804/823b00` = `0xfffffb8f`
  - `OPT_GPC_DISABLE (0x820350)`, `OPT_GPC_DEFECTIVE (0x8205c4)`, and `0x820760+4g` all return `0xbadf5040` (PLM-gated from host PL0).
  - `EN_SW_OVERRIDE (0x820040)` = `0x00000000`, `DISABLE_SW_OVR_STAT (0x820084)` = `0x00000001`, `SECURE_FUSE_RESENSE_DIS (0x821058)` = `0x00000001`.

## Configuration

| Field | Value |
|---|---|
| GPU | `NVIDIA RTX PRO 6000 Blackwell Workstation Edition` |
| PCI ID / SUBSYS | `10de:2bb1` / `10de:204b` (`PMC_BOOT_0=0x1b2000a1`) |
| VRAM / BAR1 | `97887 MiB` (96 GiB GDDR7, `FB_SIZE_MIB=0x00017e5f`) / `131072 MiB` (ReBAR ON) |
| Link / Power | `PCIe Gen5 x16` / `600.00 W` default & max |
| ECC / VBIOS | Disabled / `98.02.81.00.07` |
| Driver / CUDA | `595.99.02` / `13.2` (kernel `7.0.0-43-generic`) |
| `PTOP` Topology | `GPC=12`, `TPC/GPC=8`, `FBP=8`, `FBPA=8`, `LTC/FBP=2` (`LTCNT=16`) |
| `GR_TOPO_409604` | `0x1008000c` (12/12 active GPCs) |
| `0x820000..0x825fff` | `4766/6144 nonzero; badf priv=3564 undecoded=0 other=64` |
