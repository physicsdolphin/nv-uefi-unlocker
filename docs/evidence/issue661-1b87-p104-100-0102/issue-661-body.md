Two physical P104-100 cards on separate Linux hosts, one read-only scan per card. Both have **four active GPCs and 15/20 SM (3+4+4+4)**. Both show TPC0 disabled in each GPC. The fifth cut differs: **GPC0.TPC1 [OFF] on A vs GPC0.TPC4 [DEF] on B**. The PES masks also differ. This is a topology data point, **not an unlock result**.

### 工具版本 / Tool version

[v2.3.0-rc8](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc8), Linux release asset **diag-unlock.py**, SHA-256 8b9d915feaf8f6cf4a2424806b76ca5e1a9712b5c1ee6ea3c481f0d28fce504c. Unmodified Pascal scan function, called from a local read-only wrapper rather than the full CLI.

### GPU 与平台 / GPU and platform

- Both: NVIDIA P104-100, PCI 10de:1b87 rev A1, subsystem 10de:1237, PMC_BOOT_0=0x134000a1 (GP104). Same reported VBIOS version **86.04.7A.00.19**, 8192 MiB each. ROM byte identity and board modification history not verified.
- Both: Linux x86-64 7.0.0-48-generic, Python 3.14.4. At capture, the bound NVIDIA module was 580.196.07 and the userspace NVML library was 580.196.11 (version mismatch on both). The scans did not use NVML. After aligning both to 580.196.11 we separately verified the VBIOS version, capacity and negotiated links with nvidia-smi; the matrices below are from **before** that reload.
- A: Gen1 ×4. B: Gen2 ×1 with an existing Gen2 link-hold service active; LnkCap reported ×16, **not** the negotiated width. B had two model-server processes holding the device. These are not matched PCIe performance tests.

### 操作过程 / Procedure

On each host, checked the PCI ID and D0 state, mapped only that card's 16 MiB BAR0 read-only (O_RDONLY, MAP_SHARED + PROT_READ), then dropped privileges and called the release script's pascal_scan using its Bar0.rd read-only path. No register writes by the diagnostic, no forced unbind or reset, no changes to link settings during capture. No new Xid or PCIe errors observed in the capture windows.

### EFI 执行结果 / EFI execution result

Not tested. No EFI transaction was attempted on Pascal.

### 系统内验证 / In-OS verification

Values below are hexadecimal except counts. Array columns show only GP104's four physical GPCs (0–3). STATUS_OPT_GPC=0x30 on both; the low four bits are clear and ENUM_GPC=4.

| Field | A | B |
|---|---|---|
| OPT_GPC_DISABLE / DISABLE_CP / DEFECTIVE | 0 / 0 / 0 | 0 / 0 / 0 |
| OPT_TPC_DISABLE | 0x8423 | 0x8431 |
| OPT_TPC_DISABLE_CP | 0 | 0x10 |
| OPT_TPC_DEFECTIVE | 0 | 0x10 |
| STATUS_OPT_TPC_GPC[0..3] | 0x03, 1, 1, 1 | 0x11, 1, 1, 1 |
| OPT_PES_DISABLE | 1 | 4 |
| OPT_PES_DISABLE_CP | 0 | 4 |
| OPT_PES_DEFECTIVE | 0 | 4 |
| STATUS_OPT_PES_GPC[0..3] | 1, 0, 0, 0 | 4, 0, 0, 0 |

Shared readings: PTOP_SCAL_GPCS=4, PTOP_SCAL_TPC_PER_GPC=5, ENUM_FBP=4, PTOP_LTCS=8, ENUM_ROP=8, TSTG_INFO_1=0x00020080, OPT_ROP_L2_DISABLE=0. OPT_NVENC_DISABLE=3, OPT_NVDEC_DISABLE=1, OPT_DISPLAY_DISABLE=1. OPT_DISABLE_GEN3_SPEED, OPT_PCIE_BOOT_GEN23_DISABLE and OPT_PCIE_BOOT_GEN3_DISABLE are all 1; OPT_PCIE_LANE_DISABLE and OPT_PCIE_LANE_DEFECTIVE are both 0.

### 原始证据 / Raw evidence

**A — TPC matrix and catalog summary**

~~~text
        TPC0  TPC1  TPC2  TPC3  TPC4   active
  GPC0  [OFF] [OFF] [ ON] [ ON] [ ON]   3 TPC / 3 SM
  GPC1  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC2  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC3  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  total: 15/20 TPC active = 15/20 SM (GP104: 4 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)
  cuts: 5 fuse/OFF (yellow), 0 protected defect DEF
  PASCAL FUSE SUMMARY: entries=704 read=703 write_only=1 redacted=6 nonzero=195 zero=477 poison_key=20 poison_speedo_iddq=5 badf_other=0
~~~

**B — TPC matrix and catalog summary**

~~~text
        TPC0  TPC1  TPC2  TPC3  TPC4   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [DEF]   3 TPC / 3 SM
  GPC1  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC2  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC3  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  total: 15/20 TPC active = 15/20 SM (GP104: 4 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)
  cuts: 4 fuse/OFF (yellow), 1 protected defect DEF
  PASCAL FUSE SUMMARY: entries=704 read=703 write_only=1 redacted=6 nonzero=198 zero=474 poison_key=20 poison_speedo_iddq=5 badf_other=0
~~~

**Identical GPCCS status lines on both cards** (PMC_ENABLE=0x1c6cf1e1, PGRAPH=1):

~~~text
  GPC0: ID=0xbadf1300[BADF] FS_GPC=0xbadf1300[BADF] CPUCTL=0xbadf1300[BADF] IRQSTAT=0xbadf1300[BADF] RSTAT0=0xbadf1300[BADF] EXCI=0xbadf1300[BADF]
  GPC1: ID=0x00000001 FS_GPC=0x00040004 CPUCTL=0x00000060 IRQSTAT=0x00000000 RSTAT0=0x20002000 EXCI=0x00000000
  GPC2: ID=0x00000002 FS_GPC=0x00040004 CPUCTL=0x00000060 IRQSTAT=0x00000000 RSTAT0=0x20002000 EXCI=0x00000000
  GPC3: ID=0x00000003 FS_GPC=0x00040004 CPUCTL=0x00000060 IRQSTAT=0x00000000 RSTAT0=0x20002000 EXCI=0x00000000
~~~

### 性能对比 / Performance comparison

Not benchmarked. No disabled unit was enabled or tested for correctness.

### 限制条件与相关记录 / Limitations and related reports

Compared with the [GP104 GTX 1070 research sample](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/v2.3.0-rc8/docs/pascal-gp104-status.md), these two boards reach the same SM count without a whole disabled GPC. Two samples cannot establish a SKU-wide pattern. OFF means disabled without the scanner's TPC defect flag, not known-good silicon; the CP mirror is not an independent defect flag.

**Question for the decoder:** Both scans return 0xbadf1300 for every GPC0 GPCCS field even though the status matrix shows three active TPCs there, while GPC1–3 return readable values. Is this expected for this GP104 register window, or would a repeat read-only sample after the driver version alignment help distinguish a visibility/decoder issue? We are treating BADF as unreadable, not evidence of physical damage.