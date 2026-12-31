# Issue #490 — GTX 1660 SUPER TU116（`10de:21c4`）rc7 标准 TU11x 流程回收 GPC0.TPC0：22→24 SM，FurMark +6.3% / Time Spy +4.6% / FP32 GEMM +5.4–6.6%（2026-12-31）

来源：[Issue #490](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/490)（报告者 `ChangTan123`，2026-12-31T07:23:02Z 提交；归档 2026-12-31，无评论）

## 结论先行

- **完整现场样本**：NVIDIA GeForce GTX 1660 SUPER（TU116 A1，`10de:21c4`，SUBSYS `13D310DE`，BDF `2f:00.0`，VBIOS `90.16.42.00.01`，6,144 MiB GDDR6 Micron 192-bit，原厂未改，125 W 功耗墙）+ AMD Ryzen 9 5950X / MSI MEG X570 GODLIKE（MS-7C34，BIOS `1.L0` 2023-06-30）/ 32,685 MiB RAM；Windows 11 26H2 `26300.10251` + NVIDIA 617.14（`32.0.16.1714` WHQL，LEGACY，GSP N/A），`EnableRuntimePowerManagement` absent。
- **安装形态**：官方 `v2.3.0-rc7` `make-usbroot.ps1` 生成 tu11x 资产并安装到内部 NVMe 的 **15.9 GiB FAT32 数据分区 `F:`（part6，非 ESP/非系统卷）**；通过 MSI F11 一次性启动菜单选择 `F:\EFI\BOOT\BOOTX64.EFI` 链载 Windows Boot Manager；未写 NVRAM/BootOrder、未改系统 ESP；Secure Boot OFF、纯 UEFI；ReBAR 未启用（BAR1 256 MiB）；单 dGPU 直连显示；HVCI ON（runtime clear）。
- **tx.ini**：`quadro = false`、`tpc_unlock = GPC0.TPC0`；无 `gpc_unlock`/`tpc_lock`/ReBAR arm/自动模式；保留手动确认，无 auto-run 等 marker。
- **EFI 事务一次成功**：四门 TU11x 金标 payload `fnv1a32=0xe85c5bef`（pinned 匹配）→ FWSEC/WPR2 verified → booter fired → `TU11X-GEN3: SUCCESS` → `TPC-EDIT: DIE TU116 (die_id=0x168 PMC_BOOT_0=0x168000a1) 3 GPC × 4 TPC = 12 TPC / 24 SM full-die`。
  - `STATUS before=[0x31,0x30,0x30]` → `after=[0x30,0x30,0x30]`；`OPT [0x1,0,0]→[0,0,0]`；`CTRL/DEF/CP` 均 0；
  - `active_tpcs=11→12`、`active_sms=22→24`、`STAT_GPC before=after=0x38`、`PTOP_FS 0x1→0x0`；
  - `GR_TOPO 0x409604 = 0x06030003`、`RING_ENUM_GPC=3` 保持不变（仅回收 1 个 TPC，无整 GPC 操作）；`RESULT OK - active TPC 11 -> 12, SM 22 -> 24`；
  - `POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`；`CANARY-SET/intact 0x0164c0de/0x0165cafe`、`POST-GOP unlock intact`、`FINAL transaction complete`、`CHAIN-BOUNDARY StartImage enter`。
  - `HANDOFF-OUT` 的 `tu10x: unlock=false` / FEAT SS 出厂值属预期（TU11x 标准流程不以 FEAT SS 为载体）。
- **系统内验证（同 `2026-12-30 22:19:32` 解锁启动）**：Windows 正常启动，无 Code 43/TDR/Xid；CUDA driver SM count 与 `%smid` 均 24（实际覆盖 SMID 0–23；锁定态为 22 SM / 0–21）；`ssdiag 0.9.14` 读回：
  - `EN_SW_OVERRIDE=0x1`、`GEN3_SPEED_DISABLE=0x0`、`XP3G_OVR0=0x1`、`LNKCAP=0x00453d03`、`LNKCAP2=0x0e`；
  - `GR_UNIT_TPC sum=12`、`STATUS_OPT_TPC_GPC active=12/12` MATCH、3/3 GPC 全 4 TPC；`VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live...)`；`CANARY: intact`。
  - GPU-Z 2.72.0：解锁前 1408 shaders / 88 TMU / 48 ROP → 解锁后 **1536 shaders / 96 TMU / 48 ROP**；PCIe x16 Gen3 @ x16 Gen3；显存 6144 MiB GDDR6 192-bit / 336.0 GB/s；Resizable BAR Disabled；3DMark SystemInfo 一致（1536 shaders / 96 TMU）。
- **定量 A/B（跨启动：锁定 21:48:33 vs 解锁 22:19:32，同驱动 617.14、同 BIOS、125 W、无 OC；非同一 boot 内切换）**：
  - **FurMark 2.11（OpenGL 1920×1080 60 s）**：4950→5250（**+6.06%**）与 4855→5174（**+6.57%**），两轮均值 **4902.5→5212（+6.31%）**；峰值 66/73°C 前后一致。
  - **3DMark Time Spy（Performance）**：总分 6405→**6698（+4.57%）**，graphics 5970→**6279（+5.18%）**，GT1 39.38→41.39 FPS（+5.10%），GT2 33.87→35.65 FPS（+5.26%）；CPU 对照 10925→10782（-1.31%）；最高 75°C 持平，满载核心中位时钟 −30 MHz（125 W 墙内）。
  - **PyTorch 2.11.0+cu128 FP32（allow_tf32=False）**：4096³ 4.635→**4.939 TFLOP/s（+6.57%）**；8192³ 4.388→**4.625 TFLOP/s（+5.38%）**；D2D copy 256 MiB 285.88→285.73 GB/s（-0.05%，持平）；1024³ FP32 相对 L2 误差 ~2e-7，正常。
  - 22→24 SM 理论 SM 数 +9.09%，实测 +5–6.6%，与 125 W 功耗墙/时钟略降一致；D2D 与显存带宽不变。
- **易失性确认**：次日 `2026-12-31 14:15:43` 直接从 Windows Boot Manager 普通启动（未经 loader）CUDA 回到 22 SM（`%smid` 0–21）；`F:` 布局与成功 `loader.log` 保留，未同会话重试。
- **限制**：单卡/单平台/单次成功事务；A/B 为跨启动比较；FurMark 每状态 2 轮、GEMM 每规格 1 批、3DMark 每状态 1 轮；未做 S3/S4、长稳、逐 SM 穷举、GSP 模式（本机 LEGACY）、Secure Boot ON、ReBAR arm、OC/UV；`EnableRuntimePowerManagement` 未设置（RTD3 允许）但未做保留测试。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `ChangTan123` |
| Issue | [#490](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/490)（open；labels: report） |
| GPU | GeForce GTX 1660 SUPER，TU116 A1，`10de:21c4`，SUBSYS `13D310DE`，BDF `2f:00.0`，VBIOS `90.16.42.00.01`，6144 MiB GDDR6 Micron 192-bit，125 W 原厂 |
| CPU / 板 / BIOS | AMD Ryzen 9 5950X / MSI MEG X570 GODLIKE（MS-7C34）/ BIOS `1.L0`（2023-06-30）/ 32,685 MiB RAM |
| OS / 驱动 | Windows 11 26H2 `26300.10251`；NVIDIA 617.14（`32.0.16.1714`，WHQL 2026-09-17，LEGACY，GSP N/A）；RTD3 key absent；HVCI ON / Secure Boot OFF / ReBAR off（BAR1 256 MiB） |
| 工具 / 载荷 | 官方 `v2.3.0-rc7`；`make-usbroot.ps1 -Out .\\staging-tu11x -InstallTo F:\\ -NoMarkerPrompt -AutoRun off`；fw-source route=badge；tu11x 四门 payload fnv `0xe85c5bef` |
| 启动 | F: NVMe FAT32 数据分区（part6，非 ESP）内 `\\EFI\\BOOT\\BOOTX64.EFI`，MSI F11 一次性菜单 -> loader -> Windows Boot Manager；未改 NVRAM/BootOrder/ESP |

## 关键配置与读回

- `stick/tx.ini`：`quadro = false` + `tpc_unlock = GPC0.TPC0`；无其他 arm/marker。
- `stick/nvuu-stick.json`：families=`tu11x`，maker=`make-usbroot.ps1`，badge driver `32.0.16.1714`，built `2026-12-30T21:55:30+08:00`。
- 锁定态基线：22/24 SM（11/12 TPC）；唯一缺口 `GPC0.TPC0` 为健康 OFF（`STATUS=0x31`、`OPT=0x1`，其余 11 TPC 全 ON，`DEFECTIVE/DISABLE_CP=0x0`）。
- 解锁后：GPC0 `STATUS 0x30/OPT 0x0`，GPC1/GPC2 `0x30/0x0`；3 GPC × 4 TPC = 12/12 TPC = 24/24 SM；`PTOP_FS 0x1→0x0`。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`issue-490-body.md`](issue-490-body.md) | Issue 正文原始快照 | 16,786 | `7763664a780dbe63f59940d45218963d38e3de579c83e5f9e40d08f59b42d311` |
| [`ssdiag-unlocked.txt`](ssdiag-unlocked.txt) | 正文单独附件：同 boot 解锁态完整 `ssdiag 0.9.14`（826 行，GUID 已红化） | 61,842 | `3c0df8984464483d1280ef967611dcbbeacfc114f820bf6ba4dfb7d899a975fd` |
| [`issue-1660s-evidence.zip`](issue-1660s-evidence.zip) | 报告者原始证据包（26 文件，解压约 1.92 MB） | 1,710,741 | `4a3202c6a945e5993376f9451145b297c30ad720f48216ad8723080c6a17dafb` |
| [`issue-1660s-evidence/loader.log`](issue-1660s-evidence/loader.log) | 成功解锁完整 loader.log（689 行，81,683 B） | 81,683 | `c609d0edce11cb18cd86ad0b5647a5771a7776c7dd2e5a07bfd205989939be70` |
| [`issue-1660s-evidence/ssdiag-unlocked.txt`](issue-1660s-evidence/ssdiag-unlocked.txt) | zip 内同文件（与顶层附件字节相同） | 61,842 | `3c0df8984464483d1280ef967611dcbbeacfc114f820bf6ba4dfb7d899a975fd` |
| [`issue-1660s-evidence/compat-profile.json`](issue-1660s-evidence/compat-profile.json) | `tools/collect_compat.py` 生成（1 GPU / 80 fields / 18 verdicts） | 14,470 | `a886de83e76959e6a9741e0ef4d8cafb55bd567ad6ec45072bca82fa29dc60db` |
| [`issue-1660s-evidence/ssdiag-inventory-redacted.txt`](issue-1660s-evidence/ssdiag-inventory-redacted.txt) | 2026-12-31 普通启动 `--inventory`（GUID 红化） | 5,627 | 见清单 |
| [`issue-1660s-evidence/gpuz/gpuz-pre.txt`](issue-1660s-evidence/gpuz/gpuz-pre.txt)、[`gpuz-post.txt`](issue-1660s-evidence/gpuz/gpuz-post.txt) | GPU-Z 2.72.0 锁定/解锁原始 dump | 1,997 / 1,997 | `1b794d4ba14429b45c0ee3b30955fa14f3094aaf2f3263b7db842c6c33180929` / `7f3f8a337757cf6812674154cf17cc641c4ac2423334866fde129fa47236f3d6` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 本归档顶层全量 SHA-256 清单（含解压出的 26 个文件） | — | — |

`issue-1660s-evidence/` 保留 zip 内全部原始相对路径：`benchmarks/`（FurMark 2 轮 CSV/console、PyTorch compute 日志/JSON、两份 3DMark `.3dmark-result`）、`charts/`（4 张 PNG）、`gpuz/`、`stick/`、`loader.log`、`ssdiag-unlocked.txt`、`compat-profile.json`、`ssdiag-inventory-redacted.txt`。原始附件链接：[ssdiag-unlocked.txt](https://github.com/user-attachments/files/37043357/ssdiag-unlocked.txt)、[issue-1660s-evidence.zip](https://github.com/user-attachments/files/37043181/issue-1660s-evidence.zip)。

## 关联

- 同 ID 旧样本（v2.1.11 / Windows GSP-RM init Code 43）：[#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280)。
- 不同 TU116 SKU（Dell OEM GTX 1650 SUPER `2187`，rc6 20→24 SM + ReBAR）：[#413](../issue413-2187-1650s-dell-1230/README.md)。
- 本报告新增：`21c4` 在 rc7 标准 TU11x 四门流程（legacy 617.14、`quadro=false`、`tpc_unlock=GPC0.TPC0`）下 EFI + 同启动 ssdiag + CUDA 24 SM + GPU-Z 全链，以及同机锁定→解锁 FurMark/3DMark/PyTorch A/B 与次日普通启动回 22 SM 对照。
