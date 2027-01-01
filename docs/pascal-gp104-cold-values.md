# Pascal GP104 冷值与基线——GTX 1070（10de:1b81）卡、镜像链、寄存器与熔丝读数（2027-01-02）

> 对象：GTX 1070 / GP104 `10de:1b81`（Gigabyte `1458:3772`），测试机，驱动 580.105.08 proprietary；数据来自本 PR [证据归档](evidence/gp104-1b81/README.md)。
> 日期：2027-01-02。**状态：只读基线/易失实验读回记录；未写 OTP/熔丝/strap，未烧 VBIOS。**
> 证据口径：**实测**（本卡读回/日志）；**公开头文件/反汇编**；**推断**；**未测（UNKNOWN）**。
> 读表关键：**区分“open 前（EN_SW=0，DEVINIT 未跑/PGRAPH 未上电）”与“held-open（RM 已初始化 PGRAPH）”。** PGRAPH/GPC/LTC 寄存器只在 `PMC_ENABLE.PGRAPH=1` 时有效，open 前读 `TSTG_INFO_1` 等会得到 poison（如 `0xbadf3000`），不能当真实值。
>
> 关联：[状态报告](pascal-gp104-status.md) · [方法](pascal-gp104-methods.md) · [熔丝参考](pascal-gp104-fuse-reference.md) · [熔丝全表](pascal-gp104-fuse-catalog.md) · [启动链](pascal-gp104-boot-chain.md) · [G2 缺陷/复位](pascal-gp104-gpc2-defect.md) · [证据归档](evidence/gp104-1b81/README.md)

## 0. 关键冷值速览

| 项 | 值 | 级别/来源 |
|---|---|---|
| Device/Subsys | `10de:1b81` rev a1，SUBSYS `1458:3772` | 实测 `baseline-read-after-modprobe.txt` |
| BAR / PCIe | BAR0 256 MiB、BAR1 256 MiB、BAR3 32 MiB、ROM 512 KiB region；PCIe cap Gen3 x16，`FLReset-` | 实测（完整 lspci 输出未随 PR 提交；关键值见状态报告 §1） |
| VBIOS 版本 | `86.04.50.40.4A`；纯 ROM SHA-256 `3b7f32ec…e71883`（256 KiB） | 实测；原始 ROM 未随 PR 提交（SHA-256 见上） |
| 驱动/内核 | 580.105.08 proprietary；Linux 6.12.113+deb13-amd64；Secure Boot disabled | 实测 |
| 规格 | 15 SM、CC 6.1、L2 2 MiB、256-bit 显存 | 实测 CUDA 属性 |
| 拓扑 enable 位 | `GPC=4/4`、`TPC=0x7c00/0x7c00`、`PES=0x1c0/0x1c0`（都指向 GPC2） | 实测 `fuse-dump-baseline.txt` |
| DEFECTIVE | `GPC/TPC/PES_DEFECTIVE=0`（**不等于健康**） | 实测 |
| L2 | held-open `TSTG_INFO_1=0x00020080`（8 LTC × 128 KiB × 2 = 2 MiB） | 实测 `open-control-stock-read.txt` |
| `EN_SW_OVERRIDE` | 冷基线 0；post4c 1；hot-only SBR 保留 1；fundamental SBR/冷启回 0 | 实测 |
| 关键 PLM | `KEY=0x88`、`SPEEDO/IDDQ=0xfc`、`WDATA=0x8f`、`CTRL=0xcf`、`OPT=0xff`；FECS override PLM `0x409650=0x8f` | 实测 |
| 危险记录 | `XVE_RESET_CTRL(0x700)=0x201`（GPU_RESET）实测卡死主机；**禁止重试** | 实测（主机 journal/SSH 失联） |

## 1. 卡、系统与身份

| 项 | 值 | 证据 |
|---|---|---|
| GPU | NVIDIA GeForce GTX 1070，`10de:1b81` rev a1 | `baseline-read-after-modprobe.txt` `CFG 0x000=0x1b8110de`、`0x008=0x030000a1` |
| 子系统 | Gigabyte `1458:3772` | `CFG 0x02c=0x37721458` |
| BDF / 根端口 | `0000:03:00.0`；上游根端口/桥 `0000:00:02.0` | `baseline-read-after-modprobe.txt`、`ev-sbr-pre.txt` |
| 驱动 / 内核 | NVIDIA 580.105.08；Linux 6.12.113+deb13-amd64；cmdline `iomem=relaxed iommu=pt nvcanary=1`；Secure Boot disabled | 启动/SOL 日志（摘要见状态报告） |
| 规格 | 15 SM，CC 6.1，L2 2 MiB，256-bit | 实测 CUDA 属性（摘要见状态报告 §1；原始输出未随 PR 提交） |
| VBIOS 版本 | `86.04.50.40.4A` | nvidia-smi / VBIOS dump 摘要 |
| PCIe | cap Gen3 x16；空闲 LnkSta Gen1 x8（早期一次冷启 Gen3 x8）；`FLReset-`；BAR1 256 MiB | 实测（完整 lspci 输出未随 PR 提交） |
| BAR0 映射 | 256 MiB（`/sys/.../resource0` mmap 覆盖 `0x0–0x10e...` 等） | 探针方法见 [方法](pascal-gp104-methods.md) |

`PMC_BOOT_0`（`0x000000`）的值为 `0x134000a1`，见本 PR `baseline-read-after-modprobe.txt` 的 PLM 列表首行（`PLM 0x000000 = 0x134000a1`；该行寄存器名标注有误，值本身一致）。

## 2. VBIOS 镜像链

`nvflash --save` 产出 264704 字节（`0xA00` 字节 `NVGI` 包装头 + `0x40000` 字节 PCI ROM）。纯 256 KiB ROM 文件 `vbios-1070.rom`（SHA-256 `3b7f32ec186d5644c165fe64df77e2a40cd1139fb34de6c01aeb0f6d53e71883`）的 PCIR/NPDE 链：

| 偏移 | 大小 | PCIR CodeType | 说明 |
|---|---|---|---|
| `0x00000` | `0xF000` | `0x00` | legacy VGA BIOS |
| `0x0F000` | `0x10A00` | `0x03` | EFI 镜像（UEFI GOP）；载荷熵≈8.0，无明文 `MZ`/`PE\0\0`，无常见压缩头 → 私有容器，**内部实现 UNKNOWN** |
| `0x1FA00` | `0xDA00` | `0xE0` | NVIDIA 私有子镜像 |
| `0x2D400` | `0xAA00` | `0xE0` | NVIDIA 私有子镜像 |
| `0x37E00` | `0x0A00` | `0x70` | 私有子镜像 |
| `0x38800` | `0x7800` | `0x70` | 私有子镜像 |

- **DEVINIT（BIP3/VDE）**：脚本区 `0x85b9..0xd2ad`，入口 `0x85e1`；脚本末尾写 `PTOP_SCRATCH1`（`0x2240c`）bit1=`DEVINIT_COMPLETED`。ROM 校验和/PCIR 镜像校验和见方法。
- **实验镜像 `vbios-step4d-final.bin`**：256 KiB，SHA-256 `6d1a7b987ee83de91122562da7c8b13d84b26b618c3cd2ff307d21f4323605ba`；在 stock 脚本入口插入 early/late payload（设 `EN_SW_OVERRIDE=1`、清六只 OPT disable、保留 stock 初始化），仅通过易失 `vbios` registry override 使用；**文件不随 PR 提交**，全量归档保留。
- **stock 镜像**：`vbios-1070.rom` 不随 PR 提交；其 SHA-256 记录在此供核对。

## 3. 冷基线：open 前（EN_SW=0，stock）

来源：`baseline-read-after-modprobe.txt`（`modprobe nvidia` 后、`/dev/nvidia0` 未 open；`PMC_ENABLE=0x40002020`，PGRAPH 未上电）。此时 `ENUM_*` 与 PGRAPH 寄存器为 0/poison，是正常现象。

**PCI config：**

| 偏移 | 值 | 解读 |
|---|---|---|
| `0x000` | `0x1b8110de` | device `1b81`, vendor `10de` |
| `0x004` | `0x00100147` | command/status |
| `0x008` | `0x030000a1` | class `030000`（VGA）, rev `a1` |
| `0x02c` | `0x37721458` | subsystem `1458:3772` |
| `0x05c` | `0x00000000` | `XVE_OVERRIDE_ID`（无 devid/rev override） |
| `0x03c` | `0x0000010b` | ROM BAR / 中断相关基线 |
| `0x034` | `0x00000060` | PM capability |
| `0x060/064/068` | `0x00036801` / `0x00000008` / `0x00807805` | PCIe capability / device cap / link cap 类 |
| `0x708` | `0x0001e1ed` | `XVE_CYA_3`（bits19/20=0） |
| `0x718` | `0x001480a2` | `XVE_SW_RESET`（bit0=0） |
| `0x72c` | `0x00000000` | — |
| `0xab4` | `0x0000008f` | `XVE_OVERRIDE_ID_PRIV_LEVEL_MASK` |

**BAR0（冷基线）：**

| 寄存器 | 地址 | 值 | 解读 |
|---|---|---:|---|
| `PTOP_DEBUG_1` | `0x22400` | `0x00000000` | bit16 OPENGL=0（GeForce/非 Quadro support） |
| `PTOP_SCRATCH0/1` | `0x22408` / `0x2240c` | 0 / 0 | DEVINIT 尚未跑（bit1=0） |
| `PMC_ENABLE` | `0x200` | `0x40002020` | PGRAPH（bit12）未使能；仅基础块 |
| `EN_SW_OVERRIDE` | `0x21040` | `0x00000000` | 软件影子覆盖关闭 |
| `FUSECTRL` | `0x21000` | `0xc0040000` | fuse sense 完成、无 pending |
| `STATUS_OPT_GPC` | `0x21c1c` | `0x00000034` | bit2 + 槽4/5 缺失 |
| `ENUM_GPC/FBP` | `0x120078` / `0x120074` | 0 / 0 | 尚未 open/devinit 重枚举 |
| `PMU_SCTL` | `0x10a240` | `0x00003002` | PMU 运行前/早期状态 |
| `PMU_CPUCTL` | `0x10a100` | `0x00000020` | — |
| `PPWR_FALCON_ENGINE` | `0x10a3c0` | `0x00000000` | — |
| `PPWR_IDLE` | `0x10a43c` | `0x00013b3b` | — |
| `XP_PL_CYA_1(0)` | `0x8c300` | `0x040a00c0` | — |
| `UDE_POSTCODE` | `0x15b0` | `0x00000000` | — |
| `SW_SCRATCH28` | `0x15f0` | `0x00000000` | — |
| `THERM_SCRATCH3` | `0x205e4` | `0x00000002` | — |
| `FECS_CPUCTL_PLM/SCTL_PLM` | `0x409288/0x409298` | `0xbadf1201` | PGRAPH 未使能 → poison（FECS 实际 CPUCTL/SCTL 在 `0x409100/0x409240`） |
| `GPCS_CPUCTL_PLM/SCTL_PLM` | `0x41a288/0x41a298` | `0xbadf3000` | 同上（GPCS 实际 CPUCTL/SCTL 在 `0x41a100/0x41a240`） |

**关键 PLM（冷基线；1=允许）：**

| 寄存器 | 地址 | 值 | L0/L1/L2 读 | L0/L1/L2 写 |
|---|---|---:|---|---|
| `KEY_PRIV_LEVEL_MASK` | `0x217e8` | `0x88` | 0/0/0 | 0/0/0 |
| `SPEEDOINFO_PRIV_LEVEL_MASK` | `0x217ec` | `0xfc` | 0/0/1 | 1/1/1 |
| `IDDQINFO_PRIV_LEVEL_MASK` | `0x217f0` | `0xfc` | 0/0/1 | 1/1/1 |
| `WDATA_PRIV_LEVEL_MASK` | `0x217f4` | `0x8f` | 1/1/1 | 0/0/0 |
| `CTRL_PRIV_LEVEL_MASK` | `0x217f8` | `0xcf` | 1/1/1 | 0/0/1 |
| `OPT_PRIV_LEVEL_MASK` | `0x217fc` | `0xff` | 1/1/1 | 1/1/1 |

（PLM 极性 1=允许；早期笔记中“1=保护”的写法有误，已由源码字段 + poison 分布 + 实测纠正。完整 491 唯一地址 PLM 列表在 `baseline-read-after-modprobe.txt`。）

## 4. open 后 / held-open 对照（EN_SW=1，拓扑仍 stock）

来源：`open-control-stock-read.txt`（对照镜像只注入/保留 `EN_SW_OVERRIDE=1`，拓扑与 FECS 为 stock；open 0.765 s 成功，随后 held-open 读回）。本卡 `EN_SW` 在 post4c 后为 1，因此 held-open 与冷态的主要差别是 PGRAPH 上电与 devinit 完成。

| 寄存器 | 地址 | pre-open | held-open | 解读 |
|---|---|---:|---:|---|
| `PMC_ENABLE` | `0x200` | `0x40002020` | `0x5c6cf1e1` | PGRAPH/媒体/显示等引擎全部上电 |
| `EN_SW_OVERRIDE` | `0x21040` | 1 | 1 | 本对照保留 |
| `OPT_GPC_DISABLE` | `0x21350` | `0x4` | `0x4` | stock 拓扑 |
| `ENUM_GPC` | `0x120078` | 0 | `0x3` | 3 GPC 活跃（15 SM） |
| `FECS_OVR_PLM` | `0x409650` | `0x8f` | `0x8f` | FECS override 组写保护 |
| `FECS_OVR_QUADRO` | `0x409654` | `0x00110000` | `0x00000080` | open 前读回的中间态；held-open stock 为 `0x80` |
| `FECS_OVR_ECC` | `0x409658` | 0 | 0 | — |
| `FECS_OVR_DP_SPEED` | `0x40965c` | 1 | 1 | 字段 `SM[0]`+`SM_OVERRIDE[3]`；stock 值 bit0=1、bit3=0（字段见参考 §5；DP=Double Precision） |
| `FECS_IMEM_PLM/CPUCTL_PLM`（探针脚本旧标 `FECS_PLM0/CPLM`） | `0x409280/0x409288` | `0xbadf1201` | `0xaf`/`0xef` | PGRAPH 上电后可读 |
| `PMU_IMEM_PLM/CPLM` | `0x10a280/0x10a288` | `0x77` | `0x8f`/`0xcf` | RM 初始化后重锁 PMU（见启动链） |
| `THERM_MEDHIGH0` | `0x20324` | `0x8f` | `0x8f` | — |
| `PRI_RING_PROT` | `0x12009c` | `0xcf` | `0x8f` | — |
| `PSEC_SCTL_PLM` | `0x87298` | `0x47` | `0xcf` | — |
| `PTOP_DEBUG_1` | `0x22400` | 0 | 0 | 仍 0 |
| `PGC6_SCI_STRAP` | `0x10ebb0` | `0x40210f01` | `0x40210f01` | bit18 DEVID_SEL=0 |
| `PGC6_SCI_STRAP_OVERRIDE` | `0x10ebb8` | 0 | 0 | — |
| `TSTG_INFO_1` | `0x14058c` | `0xbadf3000` | `0x00020080` | 128 KiB slice × 2 slices；8 LTC → 2 MiB |
| `PTOP_LTCS` | `0x22454` | 8 | 8 | 物理 LTC 数 |
| `PTOP_LTC_PER_FBP` | `0x22450` | 2 | 2 | 每 FBP 2 LTC |

**open 时拓扑枚举（stock，`baseline-gpc-alive-and-status-map.txt`）**：`ENUM_SYS=1`、`ENUM_GPC=3`、`ENUM_FBP=4`、`ENUM_ROP=8`、`ENUM_SYS/FBP/ROP` 见注释；`STATUS_OPT_GPC=0x34`、`STATUS_OPT_TPC_GPC(2)=0x1f`、`STATUS_OPT_PES_GPC(2)=7`；GPC0/1/2 aperture 响应（`GPC_ID=0/1/2`、`FS_GPC=0x00040005`、`CPUCTL=0x10`、`SCTL=0x3000`、`PLM_CPUCTL=0x77`），GPC3 aperture 读回 `0xbadf2023`（死）。**注意**：fuse STATUS 反推的 present 槽集合 `{0,1,3}` 与实际活跃 aperture `{0,1,2}` 不是恒等映射（映射 UNKNOWN）。

**L2 参数**：`TSTG_INFO_1 0x14058c=0x00020080`：`SLICE_SIZE_IN_KB[15:0]=0x80=128 KiB`，`SLICES_PER_L2[20:16]=2`；`PTOP_LTCS=8` × 2 slice × 128 KiB = **2048 KiB = 2 MiB**；CUDA `L2_CACHE_SIZE=2097152` 一致。仅 held-open 可读，pre-open 为 poison。

## 5. 熔丝基线关键值

来源：`fuse-dump-baseline.txt`（703 行；`FUSEWDATA` write-only 不在 dump）；完整 704 条见 [全表](pascal-gp104-fuse-catalog.md)。

| 类别 | 寄存器（地址） | 基线 | 说明 |
|---|---|---:|---|
| 拓扑 | `OPT_GPC_DISABLE` (`0x21350`) / `_CP` (`0x2122c`) | `0x4` / `0x4` | bit2=GPC2 |
| 拓扑 | `OPT_TPC_DISABLE` (`0x21354`) / `_CP` (`0x21230`) | `0x7c00` / `0x7c00` | GPC2 的 5 TPC |
| 拓扑 | `OPT_PES_DISABLE` (`0x21690`) / `_CP` (`0x21694`) | `0x1c0` / `0x1c0` | GPC2 的 3 PES |
| 拓扑 | `OPT_GPC/TPC/PES_DEFECTIVE` (`0x215c4`/`0x215c8`/`0x21698`) | 0 / 0 / 0 | **不是健康证明**（§3.1） |
| 拓扑 | `STATUS_OPT_GPC` (`0x21c1c`) | `0x34` | bit2 + 缺失槽4/5 |
| 拓扑 | `STATUS_OPT_TPC_GPC(2)/(4)/(5)` (`0x21c40`/`48`/`4c`) | `0x1f` | 槽2/4/5 全禁 |
| 拓扑 | `STATUS_OPT_PES_GPC(2)/(4)/(5)` (`0x21dc4`/`dcc`/`dd0`) | `0x7` | 槽2/4/5 全禁 |
| L2/FB | `OPT_FBP_DISABLE` (`0x21364`)、`OPT_FBPA_DISABLE` (`0x21368`)、`OPT_FBIO_DISABLE` (`0x2136c`)、`OPT_ROP_L2_DISABLE` (`0x212c4`) | 0 | 未切 |
| L2/FB | `STATUS_OPT_FBP` (`0x21d38`) | `0x30` | 仅缺失槽4/5 |
| L2/FB | `STATUS_OPT_ROP_L2_FBP(4)/(5)` (`0x21d80`/`0x21d84`) | 3 | 缺失槽 |
| 显示/HDCP | `OPT_DISPLAY_DISABLE` (`0x2137c`)、`OPT_HDMI_DISABLE` (`0x21318`) | 0 | 显示未被禁 |
| 显示/HDCP | `OPT_HDCP_EN` (`0x212fc`) | 1 | 使能 |
| 视频 | `OPT_NVDEC_DISABLE` (`0x21378`)、`OPT_NVENC_DISABLE` (`0x21414`)、`OPT_VP8_VP9_DISABLE` (`0x21500`)、`OPT_NVENC_THROTTLE` (`0x21610`) | 0 | 未被切 |
| PCIe | `OPT_PCIE_LANE_DISABLE` (`0x21394`)、`OPT_DISABLE_GEN3_SPEED` (`0x21250`) | 0 | 未切（空闲 x8 是链路状态） |
| PCIe | `OPT_PCIE_DEVIDA` (`0x214d8`) / `OPT_PCIE_DEVIDB` (`0x2156c`) | `0x1b81` / `0x1bc1` | devid 源 |
| NVLink | `OPT_NVLINK_DISABLE` (`0x21684`) | 0 | 默认未禁；消费卡无物理 NVLink |
| 发射率/DP | `OPT_DP_SPEED_SELECT` (`0x21224`) | 0 | **Double Precision（FP64）**，不是 DisplayPort |
| 发射率/DP | `OPT_SHF_SPEED_SELECT` (`0x2159c`)、`OPT_GPC2CLK_CAP` (`0x2142c`)、`OPT_FEATURE_FUSES_OVERRIDE_DISABLE` (`0x213f0`) | 0 | 515/580 无消费者证据，语义 UNKNOWN |
| 品牌 | `OPT_OPENGL_EN` (`0x21200`)、`OPT_NVS_EN` (`0x214f8`)、`OPT_VGX_EN` (`0x21510`)、`OPT_3D_CLASS_DIS` (`0x21208`) | 0 | GeForce |
| 品牌 | `OPT_MOBILE` (`0x2120c`)、`OPT_INTERNAL_SKU` (`0x213f4`) | 0 | — |
| 品牌 | `OPT_MCHIP_EN` (`0x21204`)、`OPT_DEVID_SW_OVERRIDE_DIS` (`0x21584`) | 1 / 1 | devid 软件 override 被禁 |
| ECC/VPR | `OPT_ECC_EN` (`0x21228`) | 0 | GeForce 无 ECC |
| ECC/VPR | `OPT_VPR_ENABLED` (`0x2167c`)、`OPT_WPR_ENABLED` (`0x215ec`) | 1 / 1 | 安全内存使能 |
| 安全 | `OPT_PRIV_SEC_EN` (`0x21434`)、`OPT_PMU_SECURED` (`0x21598`)、`OPT_BSI2PMU_SECURE_TAG` (`0x21410`) | 1/1/1 | — |
| 安全 | `OPT_SECURE_FUSE_WDATA_WR_SECURE` (`0x2148c`)、`OPT_SECURE_FUSE_CTRL_WR_SECURE` (`0x215b4`) | 1/1 | OTP 烧写锁 |
| 安全 | `OPT_PRIVKEY_ACC_DIS` (`0x21324`)、`OPT_JTAGKEY_ACC_DIS` (`0x211f8`) | `4` / 1 | 只读/访问禁用 |
| 安全 | `OPT_SECURE_*` 127 条 | 69×1 / 57×0 / 1×`0x3f` | 详见全表 §14 |
| 安全 | KEY 组 20 条基线 | `0xbadf5108` poison | L0 读保护；不是真值 |
| 安全 | SFK/PDI 组基线 | `<redacted>` | 非 poison；本公开文档脱敏 |
| 时钟/电源 | `OPT_GC6_ISLAND_DISABLE` (`0x21568`) | 0 | GC6 未禁（未触发） |
| Misc | `OPT_SEC_DISABLE` (`0x214fc`) | 0 | SEC 引擎使能 |
| 制造 | `OPT_VENDOR_CODE` (`0x2125c`)、`OPT_FAB_CODE` (`0x21260`)、`OPT_WAFER_ID` (`0x2126c`)、`OPT_SUBREVISION` (`0x2133c`)、`OPT_CP_REV` (`0x214b8`) | 1 / `0x19` / `0x16` / 1 / `0x80` | 仅身份，勿改 |

**post4c 对比**：`fuse-dump-post4c.txt` 相对 baseline 唯一差异为 `NV_FUSE_EN_SW_OVERRIDE 0x21040: 0x00000000 → 0x00000001`（实测，逐行 diff）。`fuse-dump-post4c.txt` 的其它 702 行与 baseline 相同；说明仅置 `EN_SW_OVERRIDE` 不会改变任何其它熔丝影子。

**基线非零总计**：704 条中 703 可读、215 条非零；6 个 `SPARE_BIT_0/6/7/13/14/20=1`；`OPT_IDDQ/SPEEDO0..2/IDDQ_CP=0xbadf510c` 是 L0 读 poison（5 条）；完整列表见全表 §19。

## 6. 4GPC（step4d）实验态与失败后读回

来源：`ev-4gpc-setup.log`、`coldboot-step4d-final-run.log`、`ev-sbr-pre.txt`、`ev-sbr-hot-deep-excerpt.txt`。

| 阶段 | 关键读回 | 说明 |
|---|---|---|
| step4d 镜像 fresh devinit 后、open 失败 61.07 s | `PTOP_SCRATCH1=0x2`、`ENUM_GPC/FBP=4/4`、`EN_SW_OVERRIDE=1`、六只 OPT disable=0、`STATUS_OPT_GPC=0x30`、`STATUS_OPT_TPC_GPC(2)=0`、`STATUS_OPT_PES_GPC(2)=0`、`CTRL_OPT_*`=0、`STATUS_OPT_FBP=0x30` | 拓扑重锁存成功（4 GPC/20 TPC/20 PES），但 RM 初始化失败 `RmInitAdapter failed! (0x25:0x65:1623)`，open 61.07/61.08 s EIO |
| 失败后 PMU | `PMU_SCTL=0x7021`、`PMU_CPUCTL=0x40`、`PMU_RSTAT0=0x100000c0`、`PMU_EXCI=0x11`；`PMU_iplm/dplm=0x8f`、`cplm/exe=0xcf`、`mthd=0xff`、`sctlm=0xcf`、`wdtmr=0x77` | RM 已初始化 PMU 并重锁其 PLM（对比冷态 `0x3002`/`0x20`） |
| 失败后 PGRAPH/FECS | `THERM_SCRATCH3=0x7`、`SRATCH28=0x4d4d4d4d`、`UDE_POSTCODE=0x70000005`；`FECS_OVR_PLM=0x8f`、`FECS_OVR_QUADRO=0x80`、`FECS_OVR_DP_SPEED=1` | FECS override 未被本次 step4d 改动（默认 stock） |
| hot-only SBR 前（fresh step4d 后） | `ENUM_GPC=4`、`PTOP_SCRATCH1=2`、`STATUS_GPC=0x30`、六只 disable=0、FUSECTRL=`0xc0040000` | `ev-sbr-pre.txt` |
| hot-only SBR 后 | `EN_SW=1`、六只 disable=0、`STATUS_GPC=0x30`、`ENUM_GPC=0`、`PTOP_SCRATCH1=0`、`FUSECTRL=0xc0040000`；raw PCI cfg `cmd=0`、`bar0=0`，恢复后 `cmd=0x0143`、`bar0=0xfa000000` | 保留 override，强制 fresh devinit；`ev-sbr-hot.txt` |
| hot-only SBR 后 fresh open 失败 61.245 s | `ENUM_GPC=4`；G0/G1/G3 GPCCS `CPUCTL=0x60`、`MB0=0x87654321`；G2 `CPUCTL=0x50`、`IRQSTAT=0x10`、`EXCI=0x00a070de`、`MB0=0`；`ENUM_ROP=8`、`ENUM_FBP=4`、`ENUM_SYS=1`；held-open `TSTG_INFO_1=0x00020080`；`FECS_OVR_PLM=0x8f`、`QUADRO=0x80`、`DP_SPEED=1` | 见 G2 缺陷文档；同一 IMEM 缺陷，非复位不够深 |
| fundamental SBR 后 | `EN_SW=0`、`GPC=4/4`、`TPC=0x7c00/0x7c00`、`PES=0x1c0/0x1c0`、`STATUS_GPC=0x34`、`TPC2=0x1f`、`PES2=7`、`ENUM_GPC=0`、`PTOP_SCRATCH1=0` | 回到 OTP stock；`ev-sbr-fund.txt`；随后 stock open 0.740 s、`ENUM_GPC=3` |

## 7. Quadro / DP override 读回

来源：`plm-fecsquad-full-final-read.txt`、`open-control-stock-read.txt`、`quadro-bench-*.txt`、`dpfull-bench.txt`。

| 项 | stock 对照 | VDE late payload（`0x409650=0x77`、`0x409654=0x998888`） |
|---|---|---|
| `FECS_OVR_PLM 0x409650` | `0x8f`（held-open） | `0x77`（held-open） |
| `FECS_OVR_QUADRO 0x409654` | `0x80`（held-open；pre-open 读回 `0x00110000`） | `0x998888`（held-open；pre-open 0） |
| `FECS_OVR_ECC 0x409658` | 0 | 0 |
| `FECS_OVR_DP_SPEED 0x40965c` | 1 | 1 |
| open 耗时 | 0.765 s 成功 | 0.574 s 成功 |
| `ENUM_GPC` | 3 | 3 |
| PCI devid / 渲染器 | `0x1b81` / `NVIDIA GeForce GTX 1070/PCIe/SSE2` | 同左（未变） |
| `PTOP_DEBUG_1 0x22400` | 0 | 0 |

GL A/B 结果和 CUDA DP 基准见 [状态报告](pascal-gp104-status.md) §3.3–3.4；原始行在 `quadro-bench-A-stock.txt`、`quadro-bench-B-quadfull.txt`、`dpfull-bench.txt`。

## 8. 读回限制

- 以上读数来自单卡、单驱动（580.105.08）、单次/少数启动；`PMC_ENABLE`/`ENUM_*`/PMU 状态随 open/close/复位变化，**跨阶段不可直接比较**。
- 本 PR 只收录精选日志与摘录；完整 153 文件/6.2 MB 原始归档（含 VBIOS、IMEM/DMEM 二进制、大日志）未随 PR 提交。归档中二进制文件的 SHA-256 见 [证据 README](evidence/gp104-1b81/README.md)。
- poison 语义：`0xbadf5108`（KEY）、`0xbadf510c`（SPEEDO/IDDQ = 值 `0xbadf510c`）、`0xbadf3000`（PGRAPH 未上电）、`0xbadf2023`（GPC aperture 死）、`0xbadf1xxx`/`0xbadxxxxx`（PLM/块未上电）是读保护/未上电哨兵，不是功能值。

## 修订记录

- 2027-01-02 初版：整理冷基线、held-open、熔丝基线、post4c、step4d/SBR 与 Quadro/DP 读回。
