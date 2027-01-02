## 摘要 / Summary

- **卡与平台**：NVIDIA GeForce RTX 2070 SUPER (`10de:1e84`, SUBSYS `139F:1B4C`, TU104 A1 `PMC_BOOT_0=0x164000a1`, VBIOS `90.04.76.40.df`, 8192 MiB GDDR6 14 Gbps) + Intel i7-13700K + ASUS PRIME Z690-P (BIOS `3801`) + Win10 22H2 + 驱动 `621.47` (**LEGACY 模式**，`EnableGpuFirmware` 未设置)。
- **结果**：在 **v2.3.0-rc8**（源码 commit `0f4bb893ca8595fe2a7aa99e9d3eee1345fd8454`，无源码修改）下完成三轮独立验证：
  - **Round 1**（`tpc_unlock=all-off`，不开 ReBAR）：40→48 SM（4/4 健康 `[OFF]` TPC 全开，0 `[DEF]`）、Tensor SS 全速、Quadro 全开；`ssdiag` `VERDICT [turing]: UNLOCKED` + `CANARY intact`；`cuda_sm_probe --verify` 48/48 SM `lane_errors=0`。
  - **Round 2**（叠加 `rebar=auto` + `rebar_route=auto` + `rebar_realloc=auto` + `rebar_then_tx=true`）：`rebar_route=auto` 自动选中免 SBR **`Config` 路线**（经 `PciIo` 扩展配置空间，不动同卡 `01:00.2` USB-C xHCI），BAR1 从 `256 MiB` 扩至 **`8192 MiB` (`0x6200000000`, `size_idx 13`)**；`ssdiag` 四项全 `[PASS]`（SS / PLM / 24 TPC / 8 GiB ReBAR）+ `CANARY intact`；`nvidia-smi` 实测 `BAR1 Total: 8192 MiB`。
  - **Round 3**（内置独立 512 MiB FAT32 分区 `i_know_what_i_am_doing=0` + `output=ultrafast` + `console=off` 固化）：BIOS 调至第一启动项后全程 **`2.31 秒`** 自动无感链入 Windows，8192 MiB BAR1 + 48/48 SM `verified=true`。
- **同功耗墙（215 W）A/B 实测**：FP16+FP32acc Tensor **+66.2%** (`36.17 → 60.13 TF`)，Quadro OpenGL **15.5×–46.1×**，ComfyUI SDXL/FLUX GGUF **+31%–32%**，GTA VI VIrage 4K Series S/X **+10.9% / +13.7%**（开 8 GiB ReBAR 零回归且改善高速流式 1% low），Blender Cycles 渲染图逐像素 **100.00% 一致**（零光追/计算坏点），显存带宽与 Whisper 负控持平（`0.99× / 1.00×`）。

---

## 工具版本 / Tool version

`v2.3.0-rc8` — built cleanly from local source commit `0f4bb893ca8595fe2a7aa99e9d3eee1345fd8454` (2027-01-02, no local code changes):
- `loader.efi`: `cargo build --release --target x86_64-unknown-uefi -p loader --features tx`
- `ssdiag.exe`: `v0.9.16` built from `tools/ssdiag`

---

## GPU 与平台 / GPU and platform

```text
===== ssdiag inventory v0.9.16 (read-only; no admin, no driver) =====
OS:      Windows 10 22H2 build 19045.6456
CPU:     13th Gen Intel(R) Core(TM) i7-13700K (family 6 model 0xb7 stepping 1, 16 cores / 24 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. PRIME Z690-P)
BIOS:    3801 (05/14/2025)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32509 MiB physical, 4 SMBIOS slots
RAM SLOT: Controller0-DIMM1 16384 MiB @ 5600 MT/s (Kingston KF556C40-16)
RAM SLOT: Controller1-DIMM1 16384 MiB @ 5600 MT/s (Kingston KF556C40-16)
GPU 1: NVIDIA GeForce RTX 2070 SUPER
GPU 1 PCI: 10de:1e84 SUBSYS 139F1B4C BDF 01:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.04.76.40.df (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed)
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000089
===== end inventory =====
```

- **显卡与改卡情况**：原厂未改 RTX 2070 SUPER 8G (TU104 A1, `10de:1e84`, SUBSYS `139F:1B4C`, 同卡带 `01:00.1` Audio、`01:00.2` USB-C xHCI `10de:1ad8`、`01:00.3` Type-C Policy `10de:1ad9`)；功耗墙默认/实测 `215 W`（max `240 W`）。
- **显示连接**：台式机独显直连 4K (`3840×2160`) 显示器（CPU 内置 Intel UHD 770 存在但未接主显）。
- **启动与固件配置**：纯 UEFI（CSM OFF），Secure Boot OFF，HVCI OFF，ACPI SDEV absent，BIOS Above 4G Decoding ON（stock BAR1 位于 64-bit `0x60e0000000`，256 MiB），Windows 快速启动已关闭（`HiberbootEnabled=0`）。
- **部署介质**：Disk 0（SATA SSD）末尾独立 512 MiB FAT32 分区（GUID `b8698d65-39eb-45bc-8c89-8b87d40a7acc`），系统盘 Disk 2 ESP（GUID `ecd51639-8c17-4c94-9df4-4a4ff851680b`）全程未改动。

---

## 操作过程 / Procedure

制盘命令（三轮共用同一份 `v2.3.0-rc8` 构建产物）：
```powershell
.\release\make-usbroot.ps1 -Family 20 -Tu10xPayload all-gates -AssetsExe .\target\release\assets.exe -BootEfi .\target\x86_64-unknown-uefi\release\loader.efi -Out <out> -Work <work> -NoMarkerPrompt -InstallTo B:\
```

三轮独立启动配置（均为冷重启进入，系统盘 ESP 未触碰）：

- **Round 1（仅 48 SM + SS + Quadro，无 ReBAR）**：
  ```ini
  tpc_unlock = all-off
  preserve_log = true
  chain_target_disk = ecd51639-8c17-4c94-9df4-4a4ff851680b
  ```
- **Round 2（叠加 8 GiB ReBAR）**：
  ```ini
  tpc_unlock = all-off
  rebar = auto
  rebar_route = auto
  rebar_realloc = auto
  rebar_then_tx = true
  preserve_log = true
  chain_target_disk = ecd51639-8c17-4c94-9df4-4a4ff851680b
  ```
- **Round 3（0s 零倒计时 ultrafast 固化，BIOS 将该分区调至 Boot Option #1）**：
  ```ini
  i_know_what_i_am_doing = 0
  output = ultrafast
  console = off
  tpc_unlock = all-off
  rebar = auto
  rebar_route = auto
  rebar_realloc = auto
  rebar_then_tx = true
  chain_target_disk = ecd51639-8c17-4c94-9df4-4a4ff851680b
  ```

---

## EFI 执行结果 / EFI execution result

三轮均 100% 一次通过，无黑屏/卡死/异常回滚：

- **Round 1**（`loader-round1-48sm-no-rebar.log`，按 Enter 到移交约 4.3 s）：
  - FWSEC-TU10X：`WPR2 UP lo=0x1ffe000 hi=0x1ffee00 after 3ms`，`GSP-HALT` 87 ms，`MAILBOX0=0x0 frts_err=0x0`。
  - Booter V67 (`tu10x all-gates 12-write`, `fnv1a32=0xa3e49685`)：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 FACTORY FEAT_READOUT_1=0x00000000`，8 扇 PLM 门全部 `0xffffffff`。
  - Quadro：`0x409654=0x03900888`（原 `0x00001180`），`READOUT_0 0x409660=0x000002f3 -> 0x000003c0`。
  - TPC-EDIT：`resolved_unlock=[0x1,0x1,0x1,0x1,0x0,0x0,0x0]`，`active TPC 20 -> 24, SM 40 -> 48`，`PTOP_FS 1 -> 0`，`EN_SW 0 -> 1`，原厂签名已复原，`CANARY=intact(0x0164c0de/0x0165cafe)`，`tu10x:unlock=true`。
- **Round 2**（`loader-round2-48sm-rebar8g.log`，按 Enter 到移交约 5.6 s）：
  - `REBAR-AUTO: usable FB 8192 MiB -> select size_idx 13, advertise field 7 (8192 MiB)`。
  - `REBAR-ROUTE-AUTO`: 探测 `PciIo` 扩展配置空间 OK，自动选择免 SBR **`Config`** 路线（不触发 SBR，不惊动 `01:00.2` USB-C xHCI）。
  - `REBAR-PLACE`: `best-effort` 规划成功（无需 reclaim），父根口 PF 窗扩至 `[0x6200000000, 0x64020fffff]`，BAR1 `0x60e0000000 -> 0x6200000000` 并成功迁移 3 个同级 BAR；写 `cfg 0x610=0x1b81`、`0xbbc=0x3fc00`、`0xbc0=0x0d01` 读回 OK；前后两次 MMIO witness (`0xa5c35a3c`) 及远端页表 `0x63fffffffc` 均 PASS。
  - 随后落入 TX 事务，48 SM / SS / Quadro / Canary / native-GOP 重建与链式加载全部 OK。
- **Round 3**（`loader-round3-ultrafast-final.log`，0s 零倒计时）：
  - `[143ms] -> [2309ms]`，全程仅 **`2.31 秒`** 自动完成 8 GiB ReBAR + 48 SM + SS + Quadro + Canary 并链入 `bootmgfw.efi`。

---

## 系统内验证 / In-OS verification

三轮均正常进入 Windows 10，驱动 `621.47` (LEGACY) 无 Code 43、无花屏、4K 显示正常：

- **Round 1 `ssdiag v0.9.16`**（`ssdiag-round1-48sm-no-rebar.txt`）：
  - `VERDICT [turing]: UNLOCKED (override values live)`
  - `CANARY: intact + SS live` (`0x0164c0de/0x0165cafe`)
  - `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000`
  - `QUADRO 0x409654=0x03900888`, `READOUT_0 0x409660=0x000003c0`
  - `[PASS] TPC reverse shadow: active_tpcs=24 active_sms=48 (EN_SW_OVERRIDE=1)`，`GR_UNIT_TPC sum=24 (MATCH)`，`PTOP_FS_STATUS=0`
  - `[FAIL] ReBAR: 256 MiB`（符合本轮预期）
- **Round 2 `ssdiag v0.9.16`**（`ssdiag-round2-48sm-rebar8g.txt`）：
  - 上述 SS / PLM / QUADRO / 24 TPC (48 SM) / CANARY 全部 `[PASS]`；
  - **`[PASS] ReBAR: BAR1 base=0x6200000000 aperture=8192 MiB live_idx=13 (0xbc0=0x00000d01 cap_idx=13/13)`**；
  - `nvidia-smi -q` 确认 `BAR1 Memory Usage: Total 8192 MiB`。
- **Round 3**（`ultrafast` 固化启动）：
  - `nvidia-smi -q` 确认 `BAR1 Memory Usage: Total 8192 MiB`；`ssdiag` 未在 Round 3 重复跑（已在同构建 Round 2 完整读回）。
- **CUDA SM 硬件探针（`tools/bench/cuda_sm_probe.py --verify`，三轮均实测）**：
  - Stock：`40/40 SM`，`lane_errors=0`，`median_ms=0.1081 ms`
  - Round 1 / 2 / 3：**`48/48 SM` (`0..47` 全命中)**，`missing=0`，`migrated=0`，`lane_errors=0`，`verified=true`，`median_ms = 0.0912 / 0.0910 / 0.0913 ms`（**1.19×**）。
- *(注：运行 `ssdiag` 期间按 #388 已知行为临时停止 `ACE-BOOT` 并在结束后恢复。)*

---

## 原始证据 / Raw evidence

完整 8 份原始证据文件（未截断，逐字节原貌，含 `tools/collect_compat.py` 生成的 `compat-profile.json`）已上传至公开多文件 Gist：

👉 **完整原始日志 Gist**：https://gist.github.com/XiaoYuOvO/9975d6de0508f9d1a374136c3ecefbaf

包含文件：
- `compat-profile.json`（83 fields / 15 verdicts，由 `tools/collect_compat.py` 解析 Round 2 `loader.log` + `ssdiag` 生成）
- `ssdiag-stock-40sm.txt`（解锁前原厂只读扫描）
- `loader-round1-48sm-no-rebar.log` + `ssdiag-round1-48sm-no-rebar.txt`
- `loader-round2-48sm-rebar8g.log` + `ssdiag-round2-48sm-rebar8g.txt`
- `loader-round3-ultrafast-final.log`
- `cuda-sm-probe-48sm.json`

<details>
<summary>展开查看 compat-profile.json（tools/collect_compat.py 输出）</summary>

```json
{
  "schema": "nvuu-compat-profile/2",
  "created_utc": "2027-01-02T13:47:12Z",
  "sources": [
    {
      "file": "C:\\Users\\19662\\.gemini\\antigravity\\brain\\5fbe2ce8-a7d9-460a-bbd2-d17db272351e\\scratch\\github-hardware-report\\loader-round2-48sm-rebar8g.log",
      "sha256": "cd25dfb7eb1e21dc562809380f4a4a09cd2799fdfbac083a9d92135beaebadd1"
    },
    {
      "file": "C:\\Users\\19662\\.gemini\\antigravity\\brain\\5fbe2ce8-a7d9-460a-bbd2-d17db272351e\\scratch\\github-hardware-report\\ssdiag-round2-48sm-rebar8g.txt",
      "sha256": "8031f3c769296a34275c59ad9a8fdfa5fb87425343975e22431e6fd98acff1f5"
    }
  ],
  "platform": {
    "os": "Windows 10 22H2 build 19045.6456",
    "cpu": "13th Gen Intel(R) Core(TM) i7-13700K (family 6 model 0xb7 stepping 1, 16 cores / 24 threads)",
    "board": "ASUS System Product Name (board: ASUSTeK COMPUTER INC. PRIME Z690-P)",
    "bios": "3801 (05/14/2025)",
    "chassis": "desktop/tower (SMBIOS chassis type 3)",
    "ram": "32509 MiB physical, 4 SMBIOS slots",
    "ram_slots": [
      "Controller0-DIMM1 16384 MiB @ 5600 MT/s (Kingston KF556C40-16)",
      "Controller1-DIMM1 16384 MiB @ 5600 MT/s (Kingston KF556C40-16)"
    ],
    "disks": [
      "#0 ADATA SP900 - 238.4 GiB  GUID=9df93083-79a7-4066-9452-495d8499a443",
      "#1 WDC WD2002FFSX-68PF8N0 - 1863.0 GiB  GUID=8c9aa6ca-150b-47c9-b463-5be0ae5139b0",
      "#2 Samsung SSD 970 EVO Plus 1TB - 931.5 GiB  GUID=ccddc841-9f81-4456-8ee8-43dac142c646",
      "#3 WDC PC SN720 SDAPNTW-1T00-1101 - 953.8 GiB  GUID=5af16bdf-fbaa-40d6-a9e7-550a3313a7b9"
    ],
    "partitions": [
      "disk 0 @ 0 MiB size 237.9 GiB D: NTFS \"Media\" free 166.2 GiB / 237.9 GiB  part1 GUID=7f613075-0967-11ec-96dc-806e6f6e6963",
      "disk 0 @ 237.9 GiB size 512 MiB B: FAT32 \"NVUNLOCK\" free 489 MiB / 508 MiB  part2 GUID=b8698d65-39eb-45bc-8c89-8b87d40a7acc",
      "disk 1 @ 16 MiB size 1863.0 GiB E: NTFS \"Repo\" free 1171.9 GiB / 1862.9 GiB  part2 GUID=d2baaed5-1df3-419e-a841-b78f4c555306",
      "disk 2 @ 1 MiB size 300 MiB (no letter) FAT free 272 MiB / 299 MiB  part1 GUID=ecd51639-8c17-4c94-9df4-4a4ff851680b",
      "disk 2 @ 429 MiB size 183.0 GiB G: NTFS \"Tools\" free 54.4 GiB / 182.9 GiB  part3 GUID=e3f84c8c-e842-11eb-910e-806e6f6e6963",
      "disk 2 @ 183.4 GiB size 196.5 GiB C: NTFS free 30.6 GiB / 196.5 GiB  part4 GUID=deacef91-f418-45a8-bf91-2ef7fff221db",
      "disk 2 @ 379.9 GiB size 300.0 GiB F: NTFS \"Games\" free 79.2 GiB / 300.0 GiB  part5 GUID=587befe9-d885-4d52-95e0-d949c2d3b3df",
      "disk 2 @ 680.0 GiB size 251.5 GiB H: NTFS \"Dev\" free 49.0 GiB / 251.5 GiB  part6 GUID=1d81c88f-88cb-4116-94f0-a06b20002800",
      "disk 3 @ 1 MiB size 953.8 GiB K: NTFS \"Softwares\" free 169.8 GiB / 953.8 GiB  part1 GUID=4f307e66-7190-4c76-b24f-23ba5ac608e6"
    ],
    "pci_devices": [
      "High Definition Audio 鎺у埗鍣?(10de:10f8)",
      "High Definition Audio 鎺у埗鍣?(8086:7ad0)",
      "Intel(R) Crashlog - A77D (8086:a77d)",
      "Intel(R) Ethernet I210-T1 GbE NIC (8086:1533)",
      "Intel(R) LPC Controller/eSPI Controller (Z690) - 7A84 (8086:7a84)",
      "Intel(R) Management Engine Interface #1 (8086:7ae8)",
      "Intel(R) PCI Express Root Port #1 - 7AB8 (8086:7ab8)",
      "Intel(R) PCI Express Root Port #17 - 7AC0 (8086:7ac0)",
      "Intel(R) PCI Express Root Port #2 - 7AB9 (8086:7ab9)",
      "Intel(R) PCI Express Root Port #25 - 7AC8 (8086:7ac8)",
      "Intel(R) PCI Express Root Port #3 - 7ABA (8086:7aba)",
      "Intel(R) PCI Express Root Port #9 - 7AB0 (8086:7ab0)",
      "Intel(R) SMBus - 7AA3 (8086:7aa3)",
      "Intel(R) SPI (flash) Controller - 7AA4 (8086:7aa4)",
      "Intel(R) Serial IO I2C Host Controller - 7ACC (8086:7acc)",
      "Intel(R) Serial IO I2C Host Controller - 7ACD (8086:7acd)",
      "Intel(R) Serial IO I2C Host Controller - 7ACE (8086:7ace)",
      "Intel(R) Shared SRAM - 7AA7 (8086:7aa7)",
      "Intel(R) UHD Graphics 770 (8086:a780)",
      "NVIDIA GeForce RTX 2070 SUPER (10de:1e84)",
      "NVIDIA USB Type-C Port Policy Controller (10de:1ad9)",
      "PCI Express 鏍圭鍙?(8086:a70d)",
      "PCI Express 鏍圭鍙?(8086:a74d)",
      "PCI 鏁版嵁鎹曡幏鍜屼俊鍙峰鐞嗘帶鍒跺櫒 (8086:a71d)",
      "PCI 鏍囧噯涓绘満 CPU 妗?(8086:a703)",
      "Realtek Gaming 2.5GbE Family Controller (10ec:8125)",
      "鏍囧噯 NVM Express 鎺у埗鍣?(144d:a808)",
      "鏍囧噯 NVM Express 鎺у埗鍣?(15b7:5002)",
      "鏍囧噯 SATA AHCI 鎺у埗鍣?(8086:7ae2)",
      "绗﹀悎 USB xHCI 鐨勪富鏈烘帶鍒跺櫒 (10de:1ad8)",
      "绗﹀悎 USB xHCI 鐨勪富鏈烘帶鍒跺櫒 (8086:7ae0)"
    ]
  },
  "platform_note": "",
  "gpus": [
    {
      "device_id": "10de:1e84",
      "family": "tu10x (Turing)",
      "family_verdict": "IN-SCOPE",
      "desc": "NVIDIA GeForce RTX 2070 SUPER",
      "subsys": "139F1B4C",
      "vbios": "90.04.76.40.df",
      "driver": "621.47",
      "bdf": "01:00.0",
      "fields": {
        "PMC_BOOT_0 chip-id": {
          "value": 373293217,
          "bucket": "ok"
        },
        "FB_SIZE_MIB 0x1183a4": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "VGA_WORKSPACE 0x625f04": {
          "value": 1,
          "bucket": "ok"
        },
        "GFW_PLM 0x118128": {
          "value": 4294967183,
          "bucket": "ok"
        },
        "GFW_SCRATCH 0x118234": {
          "value": 1023,
          "bucket": "ok"
        },
        "GSP_CPUCTL 0x110100": {
          "value": 16,
          "bucket": "ok"
        },
        "WPR2_LO 0x1fa824": {
          "value": 536870400,
          "bucket": "ok"
        },
        "WPR2_HI 0x1fa828": {
          "value": 0,
          "bucket": "ok"
        },
        "SEC2_CPUCTL 0x840100": {
          "value": 16,
          "bucket": "ok"
        },
        "FUSE_OPT_FEAT_OVR_DISABLE 0x8203f0": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "SECURE_FEAT_OVR_QUADRO_WR 0x82038c": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "FEAT_OVR_ECC 0x82380c": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "FEAT_OVR_ECC_1 0x823810": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "FEAT_READOUT_0 0x823814": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "AD1xx CYA 0x88724": {
          "value": 8,
          "bucket": "ok"
        },
        "AD1xx CFG 0x88dcc": {
          "value": 2,
          "bucket": "ok"
        },
        "AD1xx BAR1_CAP_MIRROR 0x88bbc": {
          "value": 7168,
          "bucket": "ok"
        },
        "ADA WPRCFG_PLM 0x1fa7cc": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "TU10x FEAT_PLM 0x409650": {
          "value": 4294967183,
          "bucket": "ok"
        },
        "TU10x FEAT_SS0 0x409664": {
          "value": 0,
          "bucket": "ok"
        },
        "TU10x FEAT_READOUT 0x409668": {
          "value": 4194432,
          "bucket": "ok"
        },
        "XP3G PLM0 0x8e1b0": {
          "value": 4294967183,
          "bucket": "ok"
        },
        "XP3G PLMC 0x8e1bc": {
          "value": 3135197248,
          "bucket": "PRIV_VIOLATION"
        },
        "XP3G OVR0 0x8e110": {
          "value": 0,
          "bucket": "ok"
        },
        "XP3G VAL0 0x8e120": {
          "value": 0,
          "bucket": "ok"
        },
        "XVE LNKCAP 0x88084": {
          "value": 4537603,
          "bucket": "ok"
        },
        "XVE LNKCTL 0x88088": {
          "value": 285278528,
          "bucket": "ok"
        },
        "XVE LNKCAP2 0x880a4": {
          "value": 14,
          "bucket": "ok"
        },
        "XVE LNKCTL2 0x880a8": {
          "value": 1966083,
          "bucket": "ok"
        },
        "LNK MISC_1 0x8841c": {
          "value": 540280064,
          "bucket": "ok"
        },
        "LNK VSEC_HIER 0x88610": {
          "value": 4097,
          "bucket": "ok"
        },
        "LNK LTSSM_KICK 0x8872c": {
          "value": 0,
          "bucket": "ok"
        },
        "LNK LINK_CONFIG_0 0x8c040": {
          "value": 2148292608,
          "bucket": "ok"
        },
        "LNK PL_LINK_RATE 0x8c1c0": {
          "value": 1310774,
          "bucket": "ok"
        },
        "LNK CYA_DISG2 0x8c2c0": {
          "value": 101126579,
          "bucket": "ok"
        },
        "FEAT_READOUT_1": {
          "value": 3135197248,
          "bucket": ""
        },
        "PSTRAPS SET0 0x101000": {
          "value": 4194432,
          "bucket": "ok"
        },
        "PMC_BOOT_0": {
          "value": 373293217,
          "bucket": ""
        },
        "PSTRAPS_SET0": {
          "value": 4194432,
          "bucket": ""
        },
        "PSTRAPS_SET1": {
          "value": 33632256,
          "bucket": ""
        },
        "FB_SIZE_MIB": {
          "value": 3135197248,
          "bucket": ""
        },
        "GFW_PLM": {
          "value": 4294967183,
          "bucket": ""
        },
        "GFW_SCRATCH": {
          "value": 1023,
          "bucket": ""
        },
        "VGA_WORKSPACE": {
          "value": 1,
          "bucket": ""
        },
        "WPR2_LO": {
          "value": 536870400,
          "bucket": ""
        },
        "WPR2_HI": {
          "value": 0,
          "bucket": ""
        },
        "GSP_CPUCTL": {
          "value": 96,
          "bucket": ""
        },
        "SEC2_CPUCTL": {
          "value": 96,
          "bucket": ""
        },
        "turing 0x4096xx      READOUT_0": {
          "value": 960,
          "bucket": ""
        },
        "turing 0x4096xx      SS0": {
          "value": 2290649224,
          "bucket": ""
        },
        "turing 0x4096xx      READOUT": {
          "value": 0,
          "bucket": ""
        },
        "turing 0x4096xx      SS1": {
          "value": 8,
          "bucket": ""
        },
        "0x823xxx amp/ada/gb  SS0": {
          "value": 3135197248,
          "bucket": ""
        },
        "0x823xxx amp/ada/gb  SS1": {
          "value": 3135197248,
          "bucket": ""
        },
        "0x823xxx amp/ada/gb  READOUT_1": {
          "value": 3135197248,
          "bucket": ""
        },
        "READOUT_3": {
          "value": 3135197248,
          "bucket": ""
        },
        "ada 4-write     WPR_CFG_PLM": {
          "value": 3135197248,
          "bucket": ""
        },
        "ad1x 64g-bar1   AD1X_CYA": {
          "value": 13,
          "bucket": ""
        },
        "ad1x 64g-bar1   AD1X_CFG": {
          "value": 2,
          "bucket": ""
        },
        "ad1x 64g-bar1   AD1X_BAR1_CAP_MIRROR": {
          "value": 261120,
          "bucket": ""
        },
        "LNKCAP": {
          "value": 4537603,
          "bucket": ""
        },
        "LNKCTL_LNKSTA": {
          "value": 285344064,
          "bucket": ""
        },
        "LNKCAP2": {
          "value": 14,
          "bucket": ""
        },
        "LNKCTL2_LNKSTA2": {
          "value": 1966083,
          "bucket": ""
        },
        "CYA_0_DISG2": {
          "value": 101134770,
          "bucket": ""
        },
        "XP3G_STATUS0": {
          "value": 1,
          "bucket": ""
        },
        "XP3G_STATUS3": {
          "value": 373817344,
          "bucket": ""
        },
        "XP3G_OVR0": {
          "value": 0,
          "bucket": ""
        },
        "XP3G_OVR3": {
          "value": 0,
          "bucket": ""
        },
        "XP3G_VAL0": {
          "value": 0,
          "bucket": ""
        },
        "XP3G_VAL3": {
          "value": 0,
          "bucket": ""
        },
        "XP3G_PLM0": {
          "value": 4294967295,
          "bucket": ""
        },
        "XP3G_PLM4": {
          "value": 3135197248,
          "bucket": ""
        },
        "XP3G_PLM8": {
          "value": 3135197248,
          "bucket": ""
        },
        "XP3G_PLMC": {
          "value": 3135197248,
          "bucket": ""
        },
        "FUSE_OPT_FEATURE_OVR": {
          "value": 3135197248,
          "bucket": ""
        },
        "sec-alias  DEBUG_FEAT_SW_OVR_EN": {
          "value": 0,
          "bucket": ""
        },
        "sec-alias  SECURED_BURN_FEAT_EN": {
          "value": 3135197248,
          "bucket": ""
        },
        "TPC_RECFG_G100": {
          "value": 8521608,
          "bucket": ""
        },
        "TPC_RECFG_ADA": {
          "value": 8529920,
          "bucket": ""
        },
        "opt-dis    FEATURE_FUSES_OVERRIDE_DISABLE": {
          "value": 0,
          "bucket": ""
        },
        "DEBUG_FEAT_SW_OVR_EN": {
          "value": 0,
          "bucket": ""
        },
        "FEAT_PLM": {
          "value": 4294967295,
          "bucket": ""
        }
      }
    }
  ],
  "loader_verdicts": [
    "[   8518ms] INFO : loader: SELECTOR RESULT: rebar pair written and readback-verified - combined rebar_then_tx: intermediate console rebuild skipped - the TX tail rebuilds the console after the transaction (reconnect default ON)",
    "[   9595ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 (Turing 0x4096xx block)",
    "[   9601ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00000000 (0 = full speed; badf5040 = PLM still closed)",
    "[   9607ms] INFO : loader::tx_booter: POST-BOOT: SEC2 MAILBOX0=0x00000000 WPR2_HI=0x0",
    "[   9614ms] INFO : loader::tx_booter: POST-BOOT: WITNESS-TU10X 0x1480=0x00000000 0x1484=0x00000000 0x1488=0x00000000 0x148c=0x00000000 (pre-FLR; 0x1488/0x148c = the six-recipes-ctrl probe's A/V targets - planted 0xC0DE00xx values = the walk reached that slot with the right alignment)",
    "[   9620ms] INFO : loader::tx_booter: POST-BOOT: EXTRA_PLM DEBUGCTRL_PLM=0xffffffff XVE_B_PLM=0xffffffff XP3G_PLM0=0xffffffff FLOORSWEEP_PLM=0xffffffff PMGR_E5C8_PLM=0xffffffff PMGR_E2B0_PLM=0xffffffff PMGR_E2B4_PLM=0xffffffff (readback after payload)",
    "[   9633ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8",
    "[   9639ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x01100080) READOUT_0 0x409660=0x000002f3->0x000003c0",
    "[   9728ms] INFO : loader::pci: HANDOFF-PCI gpu cfg00-1f: 1e8410de 00100007 030000a1 00800010 81000000 0000000c 00000062 0000000c",
    "[   9732ms] INFO : loader::pci: HANDOFF-PCI gpu cfg20-3f: 00000064 00006001 00000000 139f1b4c 82000000 00000060 00000000 000001ff",
    "[   9742ms] INFO : loader::pci: HANDOFF-PCI cap MSI@0x68: mc=0x0080",
    "[   9745ms] INFO : loader::pci: HANDOFF-PCI cap PCIe@0x78: devcap=0x8de1 devctl=0x2910 devsta=0x0019 lnkcap=0x453d03 lnkctl=0x0140 lnksta=0x1101",
    "[  10649ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored",
    "[  10656ms] INFO : loader: SELECTOR RESULT: transaction complete",
    "[  10663ms] INFO : loader::tx: HANDOFF-OUT: ss0=0xbadf5040 ss1=0xbadf5040 readout1=0xbadf5040 feat_plm=0xbadf5040 wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true ga"
  ],
  "note": ""
}
```

</details>

---

## 性能对比 / Performance comparison

所有前后测试均在同一台机器、同一驱动 `621.47` (LEGACY)、同一原厂 **`215 W`** 功耗墙下顺序执行（零 GPU 争抢）。Stock 基准与 Round 1 解锁基准各自在同一启动会话内与对应 `ssdiag` 读回同 boot 完成；Round 2 复测 GTA VI Series X 与 Round 2 `ssdiag` 同 boot 完成。

### 1. AI 算力、生图与深度学习（Stock 40 SM vs Round 1 48 SM + SS）

| 项目 | 规格 / 路径 | Stock (40 SM) | Unlocked (48 SM + SS) | 变化 |
|---|---|---:|---:|---:|
| `cuda_sm_probe --verify` | 4096×128 | `0.1081 ms` | **`0.0912 ms`** | **1.185×** (0 errors) |
| cuBLAS `fp16_fp32acc` (N=4096 / 8192) | PyTorch 2.7.1+cu126 | `36.17 / 35.98 TF` | **`60.13 / 58.77 TF`** | **+66.2% / +63.3%** |
| cuBLAS `fp16_fp16acc` (N=4096 / 8192) | PyTorch 2.7.1+cu126 | `60.20 / 55.11 TF` | **`66.19 / 60.76 TF`** | **+10.0% / +10.3%** |
| cuBLAS `int8_imma` (N=4096 / 8192) | PyTorch 2.7.1+cu126 | `34.68 / 34.71 TOPS` | **`38.93 / 37.38 TOPS`** | **+12.3% / +7.7%** |
| cuBLAS `fp32_simt` (N=4096) | PyTorch 2.7.1+cu126 | `8.14 TF` | **`9.19 TF`** | **+12.9%** (206.7 W) |
| ComfyUI · DreamShaper XL Turbo | 1024² · 8 steps · 热态 KSampler | `9.59 s` (`1.199 s/it`) | **`7.31 s` (`0.913 s/it`)** | **+31.2%** |
| ComfyUI · FLUX.1-dev GGUF Q4_0 | 1024² · 20 steps · 热态 KSampler | `76.98 s` (`3.849 s/it`) | **`58.15 s` (`2.907 s/it`)** | **+32.4%** (最快 `56.12 s`) |
| ComfyUI · FLUX.1-dev Nunchaku INT4 | 1024² · 20 steps · 热态 KSampler | `24.20 s` (`1.210 s/it`) | **`21.94 s` (`1.097 s/it`)** | **+10.3%** (最快 `21.19 s`, 206.5 W) |
| 负控：D2D 显存拷贝 (512 MiB) | `cudaMemcpy` | `334.07 GB/s` | `330.66 GB/s` | `0.990×` (预期持平) |
| 负控：Whisper.cpp CUDA (`large-v3`) | 3 轮中位 wall / encode | `11.06 s / 280.1 ms` | `11.03 s / 281.4 ms` | `1.003×` (带宽受限) |

### 2. 图形、OpenGL Quadro 与游戏实测

| 项目 | 规格 | Stock (40 SM, 256M) | Round 1 (48 SM, 256M) | Round 2 (48 SM, 8G ReBAR) | 变化 |
|---|---|---:|---:|---:|---|
| OpenGL 4.6 · `smooth_lines_960k` | 1080p FBO | `49.37 FPS` | **`2199.37 FPS`** | — | **44.55×** |
| OpenGL 4.6 · `twosided_lit_640k` | 1080p FBO | `180.50 FPS` | **`2788.49 FPS`** | — | **15.45×** |
| OpenGL 4.6 · `cad_twosided_smooth_wire` | 1080p FBO | `23.79 FPS` | **`1097.37 FPS`** | — | **46.13×** |
| OpenGL 4.6 · 负控 `flat_tris` / `poly_wire` | 1080p FBO | `3614 / 1504 FPS` | `3784 / 1570 FPS` | — | `+4.7% / +4.4%` |
| Blender 5.1.1 Cycles (CUDA / OptiX) | 1080p 160spp 12b | `18.52 s / 12.12 s` | **`17.05 s / 11.60 s`** | — | **+8.6% / +4.5%**（逐像素 `MAE=0.0000`, `100.00%` 一致） |
| Teardown 4K Villa 45s 固定轨飞跃 | S3 最重未撞顶段 | `30.84 FPS` | **`35.61 FPS`** | — | **+15.5%**（S2 `+23.8%` 撞 40 帧上限） |
| GTA VI VIrage 1.0 · Series S | 4K DLSS Balanced | `19.74 FPS` (`19.80/19.67`) | **`21.89 FPS`** (`complete`) | — | **+10.9%**（P99 `-10.8%`） |
| GTA VI VIrage 1.0 · Series X | 4K DLSS Balanced | `17.39 FPS` (`16.97/17.82`) | **`19.79 FPS`** (`contaminated`) | **`19.77 FPS`** (`complete`) | **+13.7%**（零 ReBAR 回归；R2 `pass_06` 1% low `6.35→9.31` +46.6%，7-pass 均值 1% low `14.98` 三态最高） |

---

## 限制条件与相关记录 / Limitations and related reports

- **本报告新增价值**：
  1. 新增 **ASUS PRIME Z690-P (BIOS 3801) + RTX 2070 SUPER (`10de:1e84`, SUBSYS `139F:1B4C`)** 平台在 `v2.3.0-rc8` 下 **40→48 SM + SS + Quadro + 免 SBR `Config` 路线 8 GiB ReBAR + `0s ultrafast` 2.31s** 端到端全绿实证；
  2. 补充了同 215W 功耗墙下 `LEGACY 621.47` 的完整多维 A/B 数据（含 Blender 像素级零坏点校验与 GTA VI Series X 8 GiB ReBAR 零回归对比）。
- **相关记录**：与 #550（`10de:1e84` Z370-F rc8 46 SM + 8G ReBAR）、#587（`10de:1e84` 48 SM）、#640（ASUS PRIME B760 rc8 `rebar_route=config`）相关；本机在 Z690-P 上同样由 `rebar_route=auto` 命中免 SBR `config` 路线顺利启动，且未复现 #640 的 DX12 性能回退。
- **未验证项（explicitly not verified）**：
  - S3 睡眠唤醒（已按规避说明在所有电源方案中禁用，未测试）；
  - S4 休眠恢复重放（未验证）；
  - GSP 模式（`EnableGpuFirmware=1`，全程运行在 `621.47` LEGACY 模式）；
  - 长期 24h+ 稳定性烤机与在线反作弊游戏实玩兼容性（未验证）。

