# Pascal GP104 研究方法与复现——VBIOS/VDE 载荷、只读读回、复位、基准与熔丝目录（2027-01-02）

> 对象：GTX 1070 / GP104 `10de:1b81`（Gigabyte `1458:3772`），测试机，驱动 580.105.08 proprietary。
> 日期：2027-01-01/02。**状态：研究记录；所有步骤为易失实验，未写 OTP/熔丝/strap，未烧 VBIOS。**
> 本文记录结论是怎么得到的，以及哪些操作会挂死主机、哪些是明确禁止项。结果见 [状态报告](pascal-gp104-status.md)；原始日志见 [证据归档](evidence/gp104-1b81/README.md)。
>
> 证据口径：**实测**（真卡读回/日志）、**公开头文件/反汇编**（源码/固件/二进制静态证据）、**推断**、**未测（UNKNOWN）**。
> 与旧工作笔记标签对应：OBSERVED=实测；DERIVED=公开头文件/反汇编+实测推导；INFERRED=推断；UNKNOWN=未测。
> 冲突裁决：真卡读回 > 515.50 泄漏源码 > 参考实现/文档 > 记忆。**读回是唯一判据**：状态码/返回值不构成执行证明。

## 0. 方法与工具速览

| 目的 | 方法/工具 | 写设备？ | 备注 |
|---|---|---|---|
| 寄存器/熔丝只读 | sysfs `resource0` mmap、`pci_reg`、`fuse_dump`/`fuse_read`；PCI config sysfs | 只读（PCI config 读） | BAR0 读需先使能 memory decode；PGRAPH 寄存器只在 `PMC_ENABLE.PGRAPH=1` 时读，否则 poison |
| VBIOS 解析 | PCIR/NPDE 链解析、BIP3 devinit VM 反汇编（研究用反汇编器/生成器未随 PR 提交，见 §3 指令语义） | 只读文件 | 256 KiB ROM；PCIR 镜像校验和保持 |
| VDE devinit 载荷注入 | 改 VBIOS 内的 BIP3 入口/空闲段；经 `/proc/driver/nvidia/registry` 的 `vbios` 二进制键易失覆盖 | 写 GPU 寄存器（经 VDE），不写 flash | `rmmod nvidia` 即清；每次 open 由 RM 重新走 devinit |
| 复位实验 | XVE SW_RESET（cfg 0x718）；根端口 SBR（桥控制 0x3e bit6，分 hot-only/fundamental） | 写 PCI config/根端口 | `XVE GPU_RESET`（cfg 0x700 bit0）**实测卡死主机，禁止重试** |
| GPCCS 状态/IMEM | Falcon host data port 只读（写 `IMEMC`/`DMEMC` 指针，读 `IMEMD`/`DMEMD`）；`CPUCTL`/`IRQSTAT`/`EXCI`/MAILBOX | 只写端口指针寄存器 | 读回受 PLM 限制：PLM 0xaf 时 L0 可读 IMEM；PLM 0xaa 时 L0 读 DMEM 得 poison |
| 功能基准 | CUDA 手写 PTX 微基准；headless EGL/OpenGL 4.6 FBO A/B | 只读/计算 | 同机同驱动同负载 A/B；记录控制项（flat tris、polymode） |
| 熔丝目录 | `dev_fuse.h` 寄存器/位域/OTP alias 解析 + baseline/post4c dump 对照 + 515 静态引用/580 立即数扫描 | 只读 | 704 条；见 [fuse-catalog](pascal-gp104-fuse-catalog.md) |

## 1. 环境、纪律与恢复

- **平台**：测试机（Linux 6.12.113+deb13-amd64），GPU BDF `0000:03:00.0`、上游根端口 `0000:00:02.0`，NVIDIA 580.105.08 proprietary，Secure Boot 关闭；GRUB cmdline 含 `iomem=relaxed iommu=pt nvcanary=1` 且 console 输出到 SOL；`nvidia-persistenced` 已禁用（避免后台占用/自动 open）。
- **BDF 解析**：每轮启动从 `/sys/bus/pci/devices/*` 按 `vendor=0x10de` 且 `class` 前缀 `0x0300` 解析，不写死上一轮的 `03:00.0`。冷启后 udev 可能不创建 `/dev/nvidia*`，手动：
  ```sh
  mknod -m 666 /dev/nvidiactl c 195 255
  mknod -m 666 /dev/nvidia0 c 195 0
  ```
- **单变量纪律**：一次只改一个变量；实验前确认没有进程持有 `/dev/nvidia*`（open 前必须无 holder，否则不会重新走 RM init）；**同一会话失败后不重试**，需重载/断电。
- **恢复**：驱动/主机卡死直接 BMC 硬断电源，不尝试软重启。测试机 BMC 用 lanplus 访问，命令形如：
  ```sh
  ipmitool -I lanplus -H "$BMC_HOST" -U "$BMC_USER" -P "$BMC_PASS" chassis power off
  sleep 10
  ipmitool -I lanplus -H "$BMC_HOST" -U "$BMC_USER" -P "$BMC_PASS" chassis power on
  ```
  BMC 冷启约 3 min；重启后临时目录可能清空，镜像/脚本需按需重建。若主机仍有反应，先确认实验状态，不用软重启恢复疑似挂死的 GPU/驱动。
- **易失性**：VBIOS registry override、OPT 影子、PLM 写入、PARGH/FECS override 全部会因 `rmmod`/复位/断电丢失；OTP 未写。
- **危险操作**：`XVE GPU_RESET`（见 §4.4）、写 `FUSECTRL`/`FUSEWDATA`/OTP 烧写、写 PCIe lane disable、GC6/PGC6 触发均属于禁止或未测高风险项（§8）。

## 2. 只读基线与寄存器读取

- **PCI config**：读 `/sys/bus/pci/devices/$BDF/config`（**至少读 4096 B**；只读 256 B 会漏掉 cfg 0x700/0x708/0x718/0xab4）。关键字段：`0x0` device ID、`0x2c` subsystem、`0x5c` XVE override ID、`0x708` XVE_CYA_3、`0x718` XVE_SW_RESET、`0x700` XVE_RESET_CTRL、`0xab4` XVE override ID PLM。
- **BAR0**：open `/sys/bus/pci/devices/$BDF/resource0` 后 mmap 0x1000000（至少覆盖 `0x10e...`、`0x14058c` 等）；将 BAR0 置可解码（PCI command memory/bus master）。只读探针只做 `pread`/映射读。
- **复位/安全读取顺序**：先读非 PGRAPH 全局寄存器；`NV_PMC_ENABLE (0x200) bit12=1` 时才读 PGRAPH/GPC 窗口，否则读到 `0xbadf3xxx` poison。GPC 窗口基址 `0x500000 + g*0x8000`（g=0..3）；GPCCS Falcon 在窗口内 `+0x2000`（`CPUCTL +0x2100`、`EXCI +0x20d0`、`IRQSTAT +0x2008`、`GPC_ID +0x2618`、`FS_GPC +0x2608`、`IMEMC +0x2180`、`DMEMC +0x21c0`）。
- **PLM 读取**：Falcon PLM 组：IMEM/DMEM/CPUCTL/EXE/IRQTMR/MTHDCTX/SCTL/WDTMR 位于 Falcon 基址 `+0x280..+0x29c`（CPUCTL 等窗口内另有 `+0x2280..+0x229c`）。GP104 的 GPC/GPCS Falcon PLM 与 PMU/SEC2 PLM 地址见 [冷值表](pascal-gp104-cold-values.md)。
- **注意**：`0xbadf5108`/`0xbadf510c` 是读保护 poison（KEY 组/SPEEDO/IDDQ），不是真实值；`0xbadf2023` 类表示该 GPC aperture 在此配置下死/被禁。不要把 badf 当“寄存器不存在”，先查 PLM。
- **基线样例**：`baseline-read-after-modprobe.txt`（stock、EN_SW=0、open 前）、`baseline-gpc-alive-and-status-map.txt`（EN_SW=1、3GPC 恢复后的 live status 映射）、`open-control-stock-read.txt`（stock open 前/held open 对照）、`plm-fecsquad-full-final-read.txt`（override 后 held open）。

## 3. VBIOS 分析、VDE devinit VM 与载荷注入

### 3.1 VBIOS 镜像

- 卡上 VBIOS 版本 `86.04.50.40.4A`；`nvflash --save` 产出 264704 B（0xA00 字节 `NVGI` 包装 + 256 KiB ROM）。本文所有偏移均相对纯 256 KiB ROM（`vbios-1070.rom`，SHA-256 `3b7f32ec…`）。
- PCIR/NPDE 链：legacy VGA `0x00000/0xF000`、EFI `0x0F000/0x10A00`（code type 0x03，载荷熵≈8.0、无明文 PE；内部加密/私有容器未解析，UNKNOWN）、私有子镜像 `0x1FA00/0xDA00`、`0x2D400/0xAA00`、`0x37E00/0x0A00`、`0x38800/0x7800`。
- 我们使用的 VBIOS 补丁只改 DEVINIT 脚本区，并在改完后重算/保持镜像与 PCI ROM 校验和（研究用镜像修补脚本未随 PR 提交；不写芯片）。

### 3.2 DEVINIT 是 BIP3/VDE 字节码

- 脚本位于 ROM `0x85b9..0xd2ad`（虚拟地址=文件偏移）；入口 `0x85e1`（20 B）：
  `CALL 0x87ba; CALL 0x91d4; CALL 0xca63(noop); CALL 0xca64; CALL 0xcc3e; CALL 0x85f4(noop); STOP STOP`。
- `0x87ba` 主初始化含时钟/PLL、热/电源、PCIe、PRI-ring 枚举（sub `0x90c7`：`DECODE_CONFIG=1 → GLOBAL_CTL=0 → CMD=3 ENUMERATE_STATIONS → poll → DATA=0x503B4B49 → CMD=1 START_RING`）与 PGRAPH 引擎复位；复位序列在 `0x8faa..0x8fcb`：`ZM NV_PMC_ENABLE(0x200)=0x2020` → 清 XBAR/L2 → 恢复 `(R&0xBFFFEEFE)|0x40001101`。脚本末尾 0xCC30 写 `PTOP_SCRATCH1` bit1（DEVINIT_COMPLETED）。
- 关键 BIP3 写指令：`0x7a addr val`（MMIO dword 写）；`0x58 addr count + inline data`（连续等值写）；`0x6e`（RMW）；`0x5b`（CALL）；`0x74`（delay）；`0x72`（set flag6）；`0x71`（STOP）。脚本通过 PCFG 窗口 `0x88000..0x88fff` 可访问 PCI config（`0x718` 等）。完整 VM 语义、payload 区与约束见研究笔记（不在本 PR）。
- **DEVINIT 的 VDE 执行权限**：VDE 载荷实测能改 Host L0 被 PLM 挡住的寄存器（见 §3.3），有效写权限 ≥L3/HS（实测 + 源码/PLM 推断）。

### 3.3 VDE 载荷布局与注入步骤

研究载荷是在原 VBIOS 的 DEVINIT 入口插桩（**不覆盖 stock devinit 逻辑**）：

- 改写入口 `0x85e1`（20 B）串接：**early payload**（`0x9102..`，在 stock `0x87ba`/`0x91d4` 之前运行，用于写 `EN_SW_OVERRIDE=1` 与六只 OPT disable 影子）→ 原 stock stub（`CALL 0x87ba; CALL 0x91d4; ...; CALL 0xca64; CALL 0xcc3e`）→ **late payload**（stock devinit 之后运行，用于写 PLM、FECS override、标记寄存器等）。
- late payload 放在四处经校验安全的空闲/填充区：`0x9187..0x91d3`、`0x85fc..0x8644`、`0x879b..0x87b9`、`0xcc4c..0xcca3`（各段以 `CALL next; STOP` 串接，合计约 256 B 代码容量）。**不能**把 `0x9ece..0xa14e`、`0xa184..0xa544` 等全零段当空闲区——它们是 `0x8f` block-write 的内联数据。
- step4d 4GPC early payload 写：`0x21040=1`（`EN_SW_OVERRIDE`），然后 `0x21350/0x2122c/0x21354/0x21230/0x21690/0x21694` 全部写 0（六只 OPT disable 影子及 `_CP` 镜像），再调用 stock devinit。基线对照用 step4c（不清六只影子）。
- Quadro/DP 实验的 late payload 例：
  ```sh
  python3 mk_raw_payload.py --write 0x409650=0x77 --write 0x409654=0x998888 \
      --out plm-fecsquad-full-oracle.bin
  ```
  （`mk_raw_payload.py` 是研究脚本名，未随 PR 提交；机制即把 `addr=val` 编成上面四段 late payload。）

### 3.4 签名 oracle / final 镜像流程

VBIOS 的 DEVINIT 脚本体 `0x85b9..0xd27d` 被一个尾部 48 B 数据块覆盖/校验（48 B = H0 16B + H1 16B + H1 16B 类结构；具体是上电后由固件/PMU 计算的硬件签名值）：

1. 先构造 **oracle 镜像**：保持原厂 trailer（`0xd27d` 处 48 B）不变，检查 ROM 校验和。经 registry override 启动后，devinit 会执行我们的载荷（证明载荷已运行），但随后因 trailer 不匹配而快速失败（例：`RmInitAdapter failed! (0x31:0xffff:2767)`，open ~0.13 s 失败；载荷中可放标记寄存器如 `THERM 0x20324=0x77`）。
2. 读取 PMU DMEM 中固件算出的 H0/H1（各 16 B，`pmu_dmem_read` 方法）。槽位随 ROM 偏移，**不硬编码**：按 `BRSS` 标记定位 `H0=BRSS+0x24`、`H1=BRSS+0x44`（PR #665 GP102 标记 `0x48c`→`0x4b0/0x4d0`；早期 GP104 标记 `0x4bc`→`0x4e0/0x500`；旧示例写的 `0x4c0/0x4e0` 对应标记 `0x49c`）。工具侧已按相对布局动态寻找并校验捕获值；也可用 `--pmu-dmem-dump` 对拍。
3. 用 `--h0 <32hex> --h1 <32hex>` 重建 **final 镜像**；再次经 registry override 启动，载荷正常执行且 devinit 通过（open 成功；后有 driver/ACR 初始化）。
4. 每换一次载荷（即改脚本体），H0/H1 都可能变化；多波（multi-wave）载荷需逐波捕获 oracle/final。**这一步只是让修改后的 DEVINIT 通过校验，不是绕过 BROM 固件验签；不写 flash/OTP。**

### 3.5 易失 VBIOS registry override

- 在 Linux 上，RM 支持全局 registry 二进制键 `vbios`：**把完整 256 KiB 镜像（内容前加 `vbios=` 键前缀）写入 `/proc/driver/nvidia/registry`**（本例写入 262150 B = 6 + 262144 B）。示例（Python 伪代码）：
  ```python
  img = open('vbios-step4d-final.bin','rb').read()
  fd = os.open('/proc/driver/nvidia/registry', os.O_WRONLY)
  os.write(fd, b'vbios=' + img)   # 需先 rmmod nvidia 并保证无人持有 /dev/nvidia*
  os.close(fd)
  ```
- 然后 `modprobe nvidia` + `open('/dev/nvidia0','rb')`；RM 在本次 open 中取该镜像跑 devinit。`rmmod nvidia` 即清除 registry 状态；`/proc/driver/nvidia/registry` 应显示 `Binary: "vbios"`（生效）或 `Binary: ""`（已清）。
- **注意**：如果 `PTOP_SCRATCH1` 的 `DEVINIT_COMPLETED`（bit1）已经被上次 open 置 2，RM 会跳过 devinit（镜像不生效）；需先 `rmmod` + 复位（SW_RESET 或 SBR）或冷启，确认 `PTOP_SCRATCH1=0` 再做 fresh open。失败的 open 会留下 `PTOP_SCRATCH1=2`，不能直接 повтор；先 `rmmod` 复位。
- 恢复 stock：`rmmod nvidia`（确保无 registry override）、`modprobe nvidia`、确认 `EN_SW=0`、六只 OPT 影子回到 OTP（`4/4/0x7c00/0x7c00/0x1c0/0x1c0`）、`STATUS_OPT_GPC=0x34`。

## 4. 复位层级操作

### 4.1 Host XVE SW_RESET（FLR 替代，保留 OPT override）

按 515.50 `bif_gp10x.c` 的 `bifDoFullChipReset_GP10X` 序列（Pascal 无 FLR）：

1. 清 `NV_PMC_ENABLE 0x200` 中有效引擎位（PGRAPH/PMEDIA/CE0..2/PFIFO/PDISP/NVDEC/NVENC0/1/SEC）；
2. `NV_PPWR_FALCON_ENGINE 0x10a3c0` bit0 RESET 拉高再拉低（PMU Falcon 复位）；
3. 置 `NV_XP_PL_CYA_1(0) 0x8c300` bit4 `BLOCK_HOST2XP_HOLD_LTSSM=1` 并 poll 读回；
4. 读 PCI config 0x718（默认 `0x001480a2`），置 bit0 `RESET=1`，经 PCI config 写回；等 4 ms；
5. 再读 0x718，清 bit0，经 PCI config 写回（**必须在 XVE/PCI 侧释放，BAR0 私有写在复位期间无效**）。
- 实测：`ENUM_GPC=0`、`PMC_ENABLE=0x40002020`、`PMU SCTL=0x3000`、`XP_CYA1` bit4 保持；`EN_SW_OVERRIDE=1` 与 OPT 影子保持；下次 open 重跑 devinit（`ENUM_GPC=4` with step4d）。研究探针按此序列实现（脚本未随 PR 提交）。

### 4.2 Hot-only SBR（保留 OPT override 的中间复位，本工作新增）

GP104 `NV_XVE_RESET_CTRL`（PCI config `0x700`）默认 `0x00020ffe`，bit17 `ASSERT_FUNDAMENTAL_RESET_ON_HOT_RESET=1`（普通 SBR = fundamental reset）。要得到 hot-only：

1. 保存 GPU 4096 B PCI config（含 cmd/BAR0–5/ROM/0x3c）到文件；
2. 读 cfg `0x700`，清 bit17（`0x00020ffe → 0x00000ffe`）；
3. 在根端口 `0000:00:02.0` 的 bridge control（cfg `0x3e`，基线 `0x0013`）置 bit6，保持 ~2 ms，清 bit6；
4. 等待 ~500 ms；此时 GPU 原始 config 读回 `cmd=0x0000 bar0=0x00000000`（PCI config/BAR 被清）；从保存的 config 恢复 command（`0x04`）、BARs（`0x10:0x28`）、ROM（`0x30`）；
5. 读回：`ENUM_GPC=0`、`PTOP_SCRATCH1=0`、`EN_SW_OVERRIDE=1`、六只 OPT 影子=0、`STATUS_OPT_GPC=0x30`、`FUSECTRL=0xc0040000` 保持；`0x700` 保持 `0x00000ffe`。
- 之后 fresh open 会从零重跑 devinit，得到 `ENUM_GPC=4`，但 G2 仍 halt（见 [G2 缺陷文档](pascal-gp104-gpc2-defect.md)）。研究探针按此序列实现（脚本未随 PR 提交）。

### 4.3 Fundamental SBR / 冷复位

- 保持 `0x700` bit17=1（默认 `0x00020ffe`）发同样的根端口 SBR：post `EN_SW_OVERRIDE=0`、六只 OPT 影子恢复 OTP `4/0x7c00/0x1c0`、`STATUS_GPC=0x34`、`TPC2=0x1f`、`PES2=0x7`、`ENUM=0`、`PTOP=0`；随后 stock open 0.740 s、`ENUM_GPC=3`。与 BMC 冷启行为一致（重读熔丝、清易失 override）。
- 解释：`0x700` bit17=1 时 SBR 变成 fundamental reset（整个 GPU 重锁存），印证 diag `hotrst_reinit.cpp` 注释；清 bit17 才是 gk10x 式 hot reset。

### 4.4 危险：XVE `GPU_RESET`（禁止重试）

- 按泄漏 diag（`gpureset.cpp`/`xvereset.js`/`goodn_rst_reinit.cpp`）对 `NV_XVE_RESET_CTRL` cfg 0x700 写 `0x201`（bit0 `GPU_RESET=1` | `RESET_COUNTER_VAL=256`），然后等 150 ms 恢复 config。
- **实测结果**：执行后主机立刻失联（SSH `No route to host`）；上一 boot journal 在 07:39:01 突然截断、无 panic；BMC 仍报 powered on；只能 BMC `chassis power off/on` 冷启恢复（约 3 min，临时目录会被清空、需重建 `/dev/nvidia*`）。脚本的 post-reset 恢复从未执行。
- 结论：**该路径在本 Xeon root complex 上会锁死主机，禁止重试**；其精确复位范围（是否清 OPT/只复位 XVE）未测。

### 4.5 其它复位候选（未测/不适用）

- **D3hot→D0**：PCI PM 状态 `D0 NoSoftRst+`（PMCSR bit3=1），不产生软复位，不是更深复位；未做 live 实验。
- **PGC6/GC6**：`pgc6-dump.txt` 只读记录：`SCI_CNTL 0x10e800` ENTRY_TRIGGER bits1:0（GC6=2）、`SCI_FSM_CFG 0x10e808=0x35`、`ENTRY_VEC0..3 0x10e870..0x10e87c`、`OVERRIDE_SEQ_STATE 0x10e9bc=0x10000000`、`ARMED_SEQ_STATE 0x10e9c0=0x10`、`PWR_SEQ_STATE 0x10e9c8=0`、38 条非零 `PWR_SEQ_INST @0x10e880`、delay 表 `@0x10e980`、write PLM `0x10ebd8/...=0xcf`（L2+）；BSI 寄存器 host 读为 `0xbadf5108` poison。GC6 入口由 PMU 写 BSI_CTRL.MODE=GC6 再置 `SCI_CNTL` TRIGGER=GC6，是整芯片/核心电源门控，预计 full-reset 级且退出依赖 PMU/SCI 唤醒；未测。
- **RPPG**：`NV_PPWR_PMU_RPPG_CTRL 0x10a6e4`、`RPPG_PARTITION_EN_0/1 0x10a70c/0x10a734` 仅 graphics SRAM/partition 门控，不是逻辑复位。
- **FLR**：PCIe DevCap `FLReset-`，硬件不支持；RM HAL 对 Pascal 走 SW_RESET/SBR 分支。

## 5. GPCCS 状态与 IMEM 读回

- 先读 `PMC=0x200`：`bit12=1` 才可读 PGRAPH；GPC base `0x500000 + g*0x8000`。
- 只读 Falcon host data port：对目标 GPC 的 `IMEMC` 写 `0x02000000`（AINCR bit25），连续读 `IMEMD` 得 IMEM 字节；`DMEMC` 同理。**写 `IMEMC`/`DMEMC` 是端口地址寄存器，不是写 SRAM**。
- 同时读 `GPC_ID`、`FS_GPC`、`CPUCTL`、`IRQSTAT`、`EXCI`、`MAILBOX0`；PLM 组（`IMEM_PLM/DMEM_PLM/CPUCTL_PLM/...`）也记录。
- 读回限制：4GPC failed-open 时 IMEM_PLM=`0xaf`（L0 可读），DMEM_PLM=`0xaa`（L0 读被挡 → poison `0xbadf548a`，不能比较 DMEM）；早窗口 PLM=`0x77` 时 SRAM 还未上电/clocked，写读回 0。不要把 poison/0 当作写入成功。
- 稳定性测试：对同一 GPC 连续做多次完整 pass（5 passes/sample，8 samples 跨 t=0.567..61.087 s）并记录 SHA/逐 word 差异；区分固定坏字与抖动坏字（见 [G2 缺陷文档](pascal-gp104-gpc2-defect.md)）。

## 6. 功能基准与验证

- **CUDA FP32/FP64 微基准**（`dpfull-bench.txt`）：手写 PTX kernel，grid=60/block=256，iters=200000，记录三次 timings、best ms、GFLOPS；用于 FECS `0x40965c` DP_SPEED_SELECT `0x8`/`0x9` A/B。实测 FP32 ~5932.9 GFLOPS、FP64 ~234.2 GFLOPS，无变化。
- **headless EGL/OpenGL 4.6 FBO 基准**（`quadro-bench-*.txt`）：EGL device/surfaceless，`NVIDIA GeForce GTX 1070/PCIe/SSE2`，1920×1080 FBO；workloads：`baseline_flat_tris`、`smooth_lines_960k`（`GL_LINE_SMOOTH`）、`polymode_wire_640k`（控制）、`twosided_lit_640k`（`GL_LIGHT_MODEL_TWO_SIDE`）、`cad_twosided_smooth_wire`；stock `0x409654=0x80` vs full override `0x998888` 同机 A/B；结果见 [状态报告](pascal-gp104-status.md) §3.4。
- **判据**：行为/性能结论必须有读回或同机 A/B；仅状态码/返回码不算执行证明；性能对比记录 devid/渲染器字符串/控制项，避免把时钟/功耗变化误作解锁增益。

## 7. 熔丝目录生成

- 输入：① 515.50 `dev_fuse.h` 的寄存器/字段/枚举/OTP alias/控制位；② 704 条寄存器列表（`fuse_regs.json` 提供 `dev_fuse.h` 行号）；③ 实机 `fuse-dump-baseline.txt`（703 行、无表头；`FUSEWDATA` write-only 不在 dump）与 `fuse-dump-post4c.txt`；④ 515 源码静态引用计数与 580 `.ko` 立即数启发式扫描（仅线索，不是消费者证明）。
- 生成：[pascal-gp104-fuse-catalog.md](pascal-gp104-fuse-catalog.md) 由脚本从机器可读目录渲染（脚本不随 PR 入库；数据源/校验和见该文件末尾）。覆盖 `NV_FUSE` 块 `0x21000..0x21f54`，**不包含**块外寄存器（FECS 0x409650–5c、PTOP_DEBUG_1、PGC6/XVE strap 等，见 [熔丝参考](pascal-gp104-fuse-reference.md) §5）。
- 校验：704 条 / 520 base / 512 标量 + 8 数组 192 槽 / 20 多字段 / 215 非零 / post4c 唯一变化 `EN_SW_OVERRIDE 0→1`；baseline dump 703/703 name/acc/value 与目录逐项一致。
- 读表注意：poison `0xbadf5108`/`0xbadf510c` 不解释为功能数据；`OPT_PRIV_SFK_*`/`OPT_PRIV_PDI_*` 非 poison，公开表值脱敏 `<redacted>`；`security_sensitive` 不是风险等级；`OPT_*_DEFECTIVE=0` 不是健康证明。

## 8. 明确 deferred / 不做清单

- **禁止写 OTP/熔丝**：`FUSECTRL`/`FUSEADDR`/`FUSEWDATA`、`CMD_WRITE`（2）、`SENSE_CTRL` 烧写路径；不写 `OPT_SECURE_*`/`OPT_PRIV_*` 密钥、`OPT_VPR_ENABLED`/`OPT_WPR_ENABLED`、`OPT_PRIV_SEC_EN`。
- **禁止 `XVE GPU_RESET`**（§4.4）：会卡死主机。
- **禁止 PCIe lane/speed 写入**（`OPT_PCIE_LANE_DISABLE`、lane pad/DFE 校准、Gen3 disable）；可能掉链路。
- **不写显示/HDMI/HDCP disable**（会丢输出）；**不写 ECC**（需完整 mem_sys/GR 重初始化，风险高、收益低）；**不触发 GC6/PGC6**（PMU BSL/SCI 依赖，未测且可能丢 override/挂死）；不写 `SPARE_BIT_*`（用途未知）。
- **不依赖 DEFECTIVE 位判断健康**：本卡 `OPT_GPC/TPC/PES_DEFECTIVE` 全 0，但 G2 GPCCS IMEM 实测损坏（`DEFECTIVE=0` ≠ 健康）；任何自动开核实现必须先做健康检查/回滚，不能仅凭 DEFECTIVE 位自动开放 GPC。
- **CP/VBIOS**: 不改 PCI devid/board strap；不改功耗/频率表；不向本仓提交任何固件、VBIOS、密钥或解密产物。

## 9. 复现限制

- 单卡（一张 GTX 1070，Gigabyte 1458:3772）；未在第二张 GP104/1070 上验证；GPC2 IMEM 缺陷可能是本卡个体问题，不能外推到所有 1070；健康卡对照是待做实验。
- 515.50 源码 vs 580.105.08 二进制存在版本差；580 仅做了关键路径读回与有限静态扫描，未逐个验证所有 515 行为。
- 研究辅助脚本（payload builder、oracle 读取、探针、基准）未随本 PR 提交；本文件给出流程、参数、预期与证据文件名，原始日志/摘录见 [docs/evidence/gp104-1b81/](evidence/gp104-1b81/README.md)。
- 未做的事（GC6、品牌 strap、健康 1070 对照、G2 IMEM 修复/绕过等）见 [开放问题](pascal-gp104-open-questions.md)。

## 互链与来源

- [状态报告](pascal-gp104-status.md) · [熔丝参考](pascal-gp104-fuse-reference.md) · [熔丝全表](pascal-gp104-fuse-catalog.md) · [冷值表](pascal-gp104-cold-values.md) · [启动链/特权](pascal-gp104-boot-chain.md) · [G2 缺陷/复位](pascal-gp104-gpc2-defect.md) · [未决](pascal-gp104-open-questions.md) · [证据归档](evidence/gp104-1b81/README.md)
- 上游既有：[fuc4-gp102-sec2-audit.md](fuc4-gp102-sec2-audit.md) · [gate-inventory.md](gate-inventory.md) §5 · [open-questions.md](open-questions.md) #20

## 修订记录

- 2027-01-02 初版：整理测试机上的研究方法、payload/oracle 流程、复位操作、GPCCS 读回、基准、熔丝目录与禁止项。
