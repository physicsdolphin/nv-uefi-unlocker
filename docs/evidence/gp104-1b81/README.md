# GP104 GTX 1070（`10de:1b81`）研究证据归档——VDE 载荷、G2 IMEM 缺陷、复位层级与 Quadro A/B（2027-01-02）

来源：测试机上的实机读回/日志（2027-01-01/02），从原始研究记录中精选。配套文档见文末“回链”。
归档原则：只收录文本日志与派生摘录；**不含 VBIOS/固件二进制、密钥材料或解密产物**。大日志只保留带来源/原 SHA-256 的摘录；全量 153 文件/6.2 MB 原始归档（含二进制）未随 PR 提交。日志中的临时文件路径前缀已去掉，只保留文件名。

## 结论先行

| 结论 | 证据文件 |
|---|---|
| VDE devinit 载荷能写 `EN_SW_OVERRIDE=1`、清六只 OPT disable 影子；fresh devinit 重枚举 `ENUM_GPC=4`、20 TPC/PES | `ev-4gpc-setup.log`、`coldboot-step4d-final-run.log`、`ext-4gpc-step4d-excerpt.txt` |
| 4GPC open 失败根因：G2 GPCCS 入口 halt（`CPUCTL=0x50`、同时 `EXCI=0x00a0508e`/`0x00a070de` MISS_INS），IMEM 首 8 KiB bits31:28 固定坏字 734 + 抖动 ~58，入口 word@`0x08` `0x017ea4bd` vs `0x817ea4bd`；G0/G1/G3 一致稳定 | `gpccs-imem-stab.txt`、`gpccs-live-mem2-fresh-excerpt.txt`、`ev-gpccs-sbrhot.txt` |
| 本卡 `OPT_GPC/TPC/PES_DEFECTIVE=0` 但 G2 IMEM 实测坏：**`DEFECTIVE=0` ≠ 健康**；熔丝维护者需加入健康检查/回滚 | `fuse-dump-baseline.txt`；分析见 [G2 缺陷文档](../../pascal-gp104-gpc2-defect.md) |
| L2 已满配 2 MiB（`TSTG_INFO_1=0x00020080`，8 LTC），无扩容空间 | `open-control-stock-read.txt`、`fuse-dump-baseline.txt` |
| Quadro 硬件快路径：VDE 写 `0x409650=0x77`、`0x409654=0x998888`；headless OpenGL 4.6 A/B `GL_LINE_SMOOTH` 29.8×、`GL_LIGHT_MODEL_TWO_SIDE` 21.3×、CAD 26.9×，devid 仍 `0x1b81`、渲染器仍 GeForce | `plm-fecsquad-full-final-read.txt`、`quadro-bench-A-stock.txt`、`quadro-bench-B-quadfull.txt`、`quadro-bench-B-quadfull-run1.txt` |
| FECS `0x40965c`（Double Precision，不是 DisplayPort）写 `0x8`/`0x9` 不改变 CUDA FP32/FP64 吞吐 | `dpfull-bench.txt` |
| 复位层级：hot-only SBR（cfg `0x700` bit17=0）保留 override 并强制 fresh devinit，但 G2 仍 halt（61.245 s 超时）；默认 SBR（bit17=1）= fundamental reset 清 override 回 OTP；`XVE GPU_RESET` 写 `0x201` 卡死主机（禁止重试）；无 FLR | `ev-sbr-pre.txt`、`ev-sbr-hot.txt`、`ev-sbr-fund.txt`、`ev-sbr-hot-deep-excerpt.txt` |
| PGC6/GC6 读回与 RPPG 状态（未触发）；BSI host 读 poison `0xbadf5108` | `pgc6-dump.txt` |
| 基线：PCI config、PLM、FECS/PGRAPH 未上电 poison、stock open/held-open 对照 | `baseline-read-after-modprobe.txt`、`baseline-gpc-alive-and-status-map.txt`、`open-control-stock-read.txt` |
| 熔丝：704 条中 703 可读、post4c 唯一变化 `EN_SW_OVERRIDE 0→1`；SFK/PDI 值已脱敏 | `fuse-dump-baseline.txt`、`fuse-dump-post4c.txt` |

## 平台与身份

| 项 | 值 |
|---|---|
| GPU | GeForce GTX 1070，GP104 `10de:1b81` rev a1，SUBSYS `1458:3772` |
| BDF / 根端口 | `0000:03:00.0` / `0000:00:02.0` |
| 驱动 / 内核 | 580.105.08 proprietary；Linux 6.12.113+deb13-amd64；Secure Boot disabled |
| VBIOS | `86.04.50.40.4A`；纯 ROM SHA-256 `3b7f32ec186d5644c165fe64df77e2a40cd1139fb34de6c01aeb0f6d53e71883`；实验镜像 `vbios-step4d-final.bin` SHA-256 `6d1a7b987ee83de91122562da7c8b13d84b26b618c3cd2ff307d21f4323605ba` |
| 规格 | 15 SM，CC 6.1，L2 2 MiB，256-bit 显存；PCIe cap Gen3 x16；`FLReset-` |
| 测试方式 | VBIOS 修改镜像经 `/proc/driver/nvidia/registry` 的 `vbios` 二进制键易失注入；未写 OTP/熔丝/strap，未烧 VBIOS；全部实验后恢复 stock 或断电 |
| 来源日期 | 2027-01-01/02 测试会话；驱动/内核与寄存器读数来自该测试机 |

## 读回与判读（关键摘录）

### 1. 基线与 open 状态

- 冷基线 `baseline-read-after-modprobe.txt`：`CFG 0x000=0x1b8110de`、`0x02c=0x37721458`、`0x708=0x0001e1ed`、`0x718=0x001480a2`；`PTOP_DEBUG_1=0`、`EN_SW_OVERRIDE=0`、`FUSECTRL=0xc0040000`、`STATUS_OPT_GPC=0x34`、`ENUM_GPC=0`、`PMC_ENABLE=0x40002020`（PGRAPH 未上电，`FECS_*_PLM`/`GPCS_*_PLM` 读 `0xbadf1201`/`0xbadf3000`）。
- PLM：`KEY 0x217e8=0x88`、`SPEEDOINFO 0x217ec=0xfc`、`IDDQINFO 0x217f0=0xfc`、`WDATA 0x217f4=0x8f`、`CTRL 0x217f8=0xcf`、`OPT 0x217fc=0xff`（**1=允许**；早期笔记极性写反，已纠正）。
- stock 对照 `open-control-stock-read.txt`（EN_SW=1、拓扑 stock）：open 0.765 s 成功；held-open `PMC=0x5c6cf1e1`、`ENUM_GPC=3`、`TSTG_INFO_1 0x14058c=0x00020080`（=128 KiB×2×8=2 MiB）、`PTOP_LTCS=8`、`PTOP_LTC_PER_FBP=2`、`FECS_OVR_PLM=0x8f`、`FECS_OVR_QUADRO=0x80`、`FECS_OVR_DP_SPEED=1`、`PTOP_DEBUG_1=0`；pre-open `TSTG_INFO_1=0xbadf3000`（poison，PGRAPH 未上电）。
- `baseline-gpc-alive-and-status-map.txt`：EN_SW=1、3GPC 恢复后 live open 0.753 s，`ENUM_GPC=3/FBP=4/ROP=8/SYS=1`；GPC0/1/2 `FS_GPC=0x00040005`、`CPUCTL=0x10`；GPC3 aperture 读 `0xbadf2023`（死）；记录 STATUS_OPT 活更新矩阵（OPT_GPC 驱动 STATUS_GPC；`_CP` 不影响 STATUS；TPC/PES 槽 4/5 恒全 1）。

### 2. 4GPC step4d 与 G2 缺陷

- `ev-4gpc-setup.log` / `coldboot-step4d-final-run.log`：step4d final 镜像（262144 B）经 registry 注入（wrote 262150 B）；open 61.07/61.08 s EIO；失败后 `PTOP_SCRATCH1=2`、`ENUM_GPC=4`、`EN_SW=1`、六只 disable 影子=0、`STATUS_OPT_GPC=0x30`、`TPC(2)=0`、`PES(2)=0`、`CTRL_OPT_*`=0、`STATUS_OPT_FBP=0x30`、PMU `SCTL=0x7021`/`CPUCTL=0x40`、`PMU_EXCI=0x11`、`PMU_iplm/dplm=0x8f`/`cplm=0xcf`；dmesg `RmInitAdapter failed! (0x25:0x65:1623)`。
- `ext-4gpc-step4d-excerpt.txt`（源自原始日志 `ext-4gpc-step4d.txt`，source sha256 `5fa4a71d…328a`，391 行）：t≈0.123 `ENUM_GPC=4/FBP=4/ROP=8/SYS=1`；t≈0.573 G0/G1/G3 `CPUCTL=0x60`、`MB0=0x87654321`；G2 `CPUCTL=0x50`、`EXCI=0x00a0508e`、`IRQSTAT=0x10`、`MB0=0`；`PWR_G2`/`G0..G3` 的 PCHIPLET_PWR/MMU 配置一致（`CONFIG1=0x00023f01`、`MMU_LTCS=8` 等）；t≈61.06 open 失败。
- `gpccs-imem-stab.txt`：G0 前 0x2000 B 连续 6 pass 全 `77bb698917b1`；G2 6 pass 全不同（`652964e85485`…`73f2ac3b130d`）；G0 word@`0x08` `0x817ea4bd` ×20，G2 `0x017ea4bd` ×20；G2 `0x0098` 在 `0x9fa00007`/`0x1fa00007` 间抖动，`0x1040`=`0xbe00f9fa`、`0x1044`=`0x1f001016`、`0x1ff8`=`0x20aebcd4`（G0 分别为 `0x3e00f9fa`/`0xbf001016`/`0xa0aebcd4`）；备用端口 1..3 `IMEMC` 写回 0；G2 DMEM 读到 poison `0xbadf548a`（**不可比，早先“DMEM 相同”说法无效**）；`CPUCTL/IRQ/EXCI` G2 `0x50/0x10/0x00a0508e`。
- `gpccs-live-mem2-fresh-excerpt.txt`（源自 `gpccs-live-mem2-fresh.txt`，source sha256 `522e589c…0907`，1329 行）：G2 每 pass sha 不同（`fc9cf5869e`/`96a8a19289`/…），`diff 759..766, low28diff=0`；G0 稳定 `77bb698917b1`；t=0.567 首次采样与 t=61.087 末次采样同一签名；G0/G2 `word@0x08` 分别 `0x817ea4bd`/`0x017ea4bd`。
- `ev-gpccs-sbrhot.txt`：hot-only SBR 后 fresh open 的 GPCCS 读回：G0/G1/G2/G3 的 `CPUCTL` 为 `0x60/0x60/0x50/0x60`，`EXCI` 为 `0x0/0x0/0x00a070de/0x0`；G2 IMEM sha `299b067899f7d312…`（13312 B），G0/G1/G3 `51f87e93f945ab26…155a0`；first16 G0 `d0000c0000fe0400bda47e813100f802` vs G2 `d0000c0000fe0400bda47e013100f802`。**注意**：本文件 G0..G3 的 `DMEM sha=80d2af23904c272a`/first16 `8a54dfba` 重复是 `0xbadf548a` poison 的字节序（DMEM_PLM=0xaa 不允许 L0 读），不是有效 DMEM 内容。

### 3. 复位层级

- `ev-sbr-pre.txt`：hot-only SBR 前 `EN_SW=1`、六影子=0、`STATUS_GPC=0x30`、`ENUM_GPC=4`、`PTOP_SCRATCH1=2`、cfg `0x700=0x00020ffe`。
- `ev-sbr-hot.txt`：cfg `0x700` 清 bit17 → `0x00000ffe`；根端口 `0x3e` 从 `0x0013` 脉冲 bit6；SBR 后 raw `cmd=0x0000`、`bar0=0x00000000`，恢复 `cmd=0x0143`、`bar0=0xfa000000`；MMIO `EN_SW=1`、六影子=0、`STATUS_GPC=0x30`、`ENUM_GPC=0`、`PTOP_SCRATCH1=0`、`FUSECTRL=0xc0040000`；`0x700=0x00000ffe`。
- `ev-sbr-hot-deep-excerpt.txt`（源 `ev-sbr-hot-deep.txt` sha256 `678b2106…6735`，391 行）：fresh open 后 `ENUM_GPC=4`、`EN_SW=1`、`TSTG_INFO_1=0x00020080`、`ENUM_ROP=8`；t≈60.048/61.050 G0/G1/G3 `CPUCTL=0x60`、`MB0=0x87654321`，G2 `CPUCTL=0x50`、`EXCI=0x00a070de`、`MB0=0`；open 失败 61.245 s `0x25:0x65:1623`。
- `ev-sbr-fund.txt`：保持 `0x700=0x00020ffe` 发 SBR 后 `EN_SW=0`、`GPC=4/4`、`TPC=0x7c00/0x7c00`、`PES=0x1c0/0x1c0`、`STATUS_GPC=0x34`、`TPC2=0x1f`、`PES2=7`、`ENUM_GPC=0`、`PTOP=0`（fundamental reset 清 override；随后 stock open 0.740 s、`ENUM_GPC=3`，该次 open 的原始输出未随 PR 提交）。
- `XVE GPU_RESET`（写 `0x201`）卡死主机的结果来自运行记录/主机 journal 摘要，不在本目录单独日志中（全量归档与文档记录）；**禁止重试**。

### 4. 熔丝基线

- `fuse-dump-baseline.txt`（703 行，无表头）与 `fuse-dump-post4c.txt` 各有 6 行 SFK/PDI 值被替换为 `REDACTED`（`OPT_PRIV_SFK_0..3`、`OPT_PRIV_PDI_0/1`；脱敏规则见下）。其余行原样。
- 关键基线：`OPT_GPC_DISABLE=0x4`、`OPT_TPC_DISABLE=0x7c00`、`OPT_PES_DISABLE=0x1c0` 及 `_CP` 镜像；`OPT_GPC/TPC/PES_DEFECTIVE=0`；`STATUS_OPT_GPC=0x34`、`TPC_GPC(2)/(4)/(5)=0x1f`、`PES_GPC(2)/(4)/(5)=7`、`STATUS_OPT_FBP=0x30`、`ROP_L2(4)/(5)=3`；`EN_SW_OVERRIDE 0x21040` 基线 0、post4c 1；其余 702 行完全相同。KEY 组（20 条）读回 `0xbadf5108` 是 L0 读保护 poison；SPEEDO/IDDQ 5 条 `0xbadf510c` 同为 poison。
- 完整 704 条解释见 [pascal-gp104-fuse-catalog.md](../../pascal-gp104-fuse-catalog.md) 与 [pascal-gp104-fuse-reference.md](../../pascal-gp104-fuse-reference.md)。

### 5. Quadro / DP A/B

- `plm-fecsquad-full-final-read.txt`：VDE late payload 写 `0x409650=0x77`、`0x409654=0x998888`；open 0.574 s 成功；held-open `FECS_OVR_PLM=0x77`、`FECS_OVR_QUADRO=0x998888`、`ENUM_GPC=3`、`TSTG_INFO_1=0x00020080`、`PTOP_DEBUG_1=0`。
- `quadro-bench-A-stock.txt`（stock `0x409654=0x80`，10 iters）vs `quadro-bench-B-quadfull.txt`（override `0x998888`，10 iters）：flat tris 2178.1→2176.4 fps（1.00×）；smooth_lines 20.2→601.6（29.8×）；polymode_wire 951.3→775.4（0.82×）；twosided_lit 79.1→1684.4（21.3×）；CAD 15.6→419.1（26.9×）。`quadro-bench-B-quadfull-run1.txt` 为 5 iters 重复（592.6/1683.3/418.1 fps，趋势一致，不用于倍数计算）。渲染器均为 `NVIDIA GeForce GTX 1070/PCIe/SSE2`、OpenGL 4.6.0 580.105.08、FBO 1920×1080。
- `dpfull-bench.txt`：FP32 5932.9 GFLOPS（best 16.569 ms）、FP64 234.2 GFLOPS（best 419.692 ms）；对应 `0x40965c` 写 `0x8`/`0x9` 无变化（多次测量 232–234 GFLOPS）。

### 6. PGC6/GC6 与 RPPG 读回

- `pgc6-dump.txt`（只读 dump，pre-open/held-open；记录 `open ok 0.223s`、`SCI_CNTL 0x10e800=0`、`SCI_FSM_CFG 0x10e808=0x35`、`ENTRY_VEC0..3 0x10e870..0x10e87c`、`OVERRIDE_SEQ_STATE 0x10e9bc=0x10000000`、`ARMED_SEQ_STATE 0x10e9c0=0x10`、`PWR_SEQ_STATE 0x10e9c8=0`、38 条非零 `PWR_SEQ_INST @0x10e880`、`DELAY_TABLE @0x10e980`、`BSI_SCRATCH0..2=0xbadf5108` poison、`PGC6 PLM 0x10ebd8..=0xcf`、`PGC6_SCI_STRAP=0x40210f01`、`STRAP_OVERRIDE=0`、`RPPG_CTRL_PPWR=0x60000000`/`RPPG_PART_EN0=0xffe9fffc`/`EN1=0x7f`、CPWR 域 poison `0xbadf1100`）。未触发 GC6。

## 判读与限制

- **脱敏/清理规则**：`fuse-dump-{baseline,post4c}.txt` 中 `OPT_PRIV_SFK_*`、`OPT_PRIV_PDI_*` 的基线值替换为 `REDACTED`（各 6 行）；KEY 组 `0xbadf5108` / SPEEDO/IDDQ `0xbadf510c` 为读保护 poison，保留以证明读门生效。原始日志/摘录中的临时目录前缀已去掉，只保留文件名；派生摘录首行只写原日志名与 SHA-256，不含主机目录。没有其它密钥、VBIOS 或固件二进制在本目录。
- **未提交的二进制与全量归档**：原始全量归档 153 文件/6.2 MB 含 VBIOS、IMEM/DMEM dump 与大日志（未随 PR 提交）；本目录只留精选文本。关键未提交文件 SHA-256（供核对）：
  - `vbios-1070.rom`（262144 B）：`3b7f32ec186d5644c165fe64df77e2a40cd1139fb34de6c01aeb0f6d53e71883`
  - `vbios-step4d-final.bin`（262144 B）：`6d1a7b987ee83de91122562da7c8b13d84b26b618c3cd2ff307d21f4323605ba`
  - `imem_g0_t0.bin`（13312 B）：`51f87e93f945ab26ba458850af9ec1ef2caad4689ad503dde37d6cdf6fb155a0`
  - `imem_g2_t0.bin`（13312 B）：`4f4f19cff5498a04fbffe4baca5781f8e7c0bea1740d11b1598c941f10b410ed`
  - `imem_g2_end.bin`（13312 B）：`d71b3e205c55cfa0d77b18115cf54063ee43eadd2f16ca75441128b6fd9eedb2`
  - `imem_g0.bin`（hot-SBR 后）（13312 B）：`51f87e93f945ab26ba458850af9ec1ef2caad4689ad503dde37d6cdf6fb155a0`
  - `imem_g2.bin`（hot-SBR 后）（13312 B）：`299b067899f7d312473113be969dae75360e8ee15454931d9dc3619b4f942930`
- **派生摘录**：`ext-4gpc-step4d-excerpt.txt`、`ev-sbr-hot-deep-excerpt.txt`、`gpccs-live-mem2-fresh-excerpt.txt` 首部均写有原文件名、原 SHA-256 与行数，只保留关键行；原文件在原始全量归档（未随 PR 提交）。摘录可能省略中间采样，判读以原文件为准。
- **限制**：单卡（1 张 GTX 1070）、单驱动（580.105.08）、单板型；515.50 源码与 580 有版本差；IMEM 读回覆盖 0x3400 B（CFG_FALCON 报 IMEM 0x3800 B，0x3400..0x37ff 未 dump）；DMEM 因 PLM 0xaa 不可读；`XVE GPU_RESET` 卡死主机未再测；跨 SKU/跨卡结论均未验证。证据只证明测试机读回/日志所述事实，不构成对所有 GP104 的泛化。

## 归档文件表

| 文件 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| [`baseline-gpc-alive-and-status-map.txt`](baseline-gpc-alive-and-status-map.txt) | live open 对照：ENUM/STATUS 矩阵、3GPC aperture 与 poison、PTOP 标量 | 3174 | `e3a212b524b4c044a50bfb6c18d496b9e550bd5e65a6c7d8a7169030436412af` |
| [`baseline-read-after-modprobe.txt`](baseline-read-after-modprobe.txt) | open 前冷基线：PCI cfg、关键寄存器、491 条 PLM 读回 | 34886 | `c4984db3e6d151d4434192931a89003c747341d28897bcce1e7ed3426c3127b7` |
| [`coldboot-step4d-final-run.log`](coldboot-step4d-final-run.log) | 冷启 step4d final 镜像：61.08 s 失败、失败后寄存器/dmesg、SW_SCRATCH | 12179 | `ce577ddb62127676f405059915b4c4c7222c99a0110ed54009fd021467411b07` |
| [`dpfull-bench.txt`](dpfull-bench.txt) | CUDA FP32/FP64 微基准（DP_SPEED_SELECT A/B 用） | 367 | `3de7109b46adb790983df4a3f0fb3d7a9418036103531d76ab148a07a07abf9b` |
| [`ev-4gpc-setup.log`](ev-4gpc-setup.log) | step4d 注入/open 61.07 s 失败后寄存器与 dmesg | 5805 | `a493cf07d4d89fefad125f82b5a3fac08e7e978050d533055dee9782908574ff` |
| [`ev-gpccs-sbrhot.txt`](ev-gpccs-sbrhot.txt) | hot-only SBR 后 GPCCS PLM/CPUCTL/EXCI/IMEM/DMEM 读回（DMEM 为 poison） | 2619 | `553ea7b7356ef58d1a4fbd243e1bbe5cb228c268344df969dc3b45ff88213aac` |
| [`ev-sbr-fund.txt`](ev-sbr-fund.txt) | 默认 SBR（fundamental）：清 override、回 OTP 影子、ENUM=0 | 1260 | `0841321d694d939b8297bc2a781c6c23efbda609fc0da7ae5f9a748f748f4b7c` |
| [`ev-sbr-hot-deep-excerpt.txt`](ev-sbr-hot-deep-excerpt.txt) | hot-only SBR 后 fresh open 的时间线摘要（ENUM=4、G2 halt、61.245 s） | 13514 | `894da9946f04e289503eb0861fb1c0bee1f45d00674cc1a00ae173a645d61f8f` |
| [`ev-sbr-hot.txt`](ev-sbr-hot.txt) | hot-only SBR 操作与前后读回（清 bit17、raw cfg=0、override 保持） | 1336 | `ba33a17e68f0b2620a0592b1d5fdf10e6d67b26ebd045bf15d658567033a19d6` |
| [`ev-sbr-pre.txt`](ev-sbr-pre.txt) | hot-only SBR 前状态（EN_SW=1、六影子=0、ENUM=4、PTOP=2） | 518 | `99a7b4a294e68cf5e34a43a5416ed339eefc5ce46d8a4a4c178aac47017ce74f` |
| [`ext-4gpc-step4d-excerpt.txt`](ext-4gpc-step4d-excerpt.txt) | 4GPC step4d 深探针关键时间线/PWR/MMU/GPC/FECS 摘要 | 21758 | `b39346db80f9d7c8aa6030d9b8d603eafcb513918d406a1e739a753da1aef61e` |
| [`fuse-dump-baseline.txt`](fuse-dump-baseline.txt) | 703 条熔丝基线（SFK/PDI 6 行脱敏；KEY poison 保留） | 39035 | `4447e353cdca6904afc3df4578ed6cf71a4b7875a28337c3965a17e943cb4a9e` |
| [`fuse-dump-post4c.txt`](fuse-dump-post4c.txt) | post4c 熔丝 dump（同基线，仅 EN_SW_OVERRIDE 0→1；SFK/PDI 脱敏） | 39035 | `ea1e5f8a874246901eae11204d340cc7770e3e369d732e3987e9f14a956e8c29` |
| [`gpccs-imem-stab.txt`](gpccs-imem-stab.txt) | G0/G2 IMEM 稳定性：pass 哈希、word 读、备用端口、DMEM poison | 2752 | `2486519ce876b527981314882523e7e46a2abe018c69e073530df120fb055b87` |
| [`gpccs-live-mem2-fresh-excerpt.txt`](gpccs-live-mem2-fresh-excerpt.txt) | G0/G2 时间序列摘录：多次 pass diff、word@0x08/0x98、open 超时 | 2579 | `cc66407d54cb49975ab4b30ae2227d013832a1d0726001ba879726fc4df13f5d` |
| [`open-control-stock-read.txt`](open-control-stock-read.txt) | stock 对照 open 0.765 s：pre/held 寄存器（L2 `TSTG_INFO_1` 等） | 1979 | `b3a08efbf106edde189ac35f1d5e3ee3f8c2c7dd8d4c77fd681a929b0ae5451f` |
| [`pgc6-dump.txt`](pgc6-dump.txt) | PGC6/SCI/RPPG/BSI 只读 dump（pre-open/held-open） | 7977 | `7b199cb230777ab0de1d11f092def9c38ac002252b111309563239a1c98fb548` |
| [`plm-fecsquad-full-final-read.txt`](plm-fecsquad-full-final-read.txt) | Quadro 全 override：`0x409650=0x77`、`0x409654=0x998888`，open 0.574 s | 1979 | `5d7a56c15994953d11fd145e322d0ebe94e5f3b828ed38150544d79a3bf4832f` |
| [`quadro-bench-A-stock.txt`](quadro-bench-A-stock.txt) | OpenGL 4.6 A/B：stock `0x80`（10 iters） | 509 | `c7b24bfdbb1d5e7ab9b9803f6cf00c5b8fee991ae1d5efbb5eefbf4be87265e1` |
| [`quadro-bench-B-quadfull-run1.txt`](quadro-bench-B-quadfull-run1.txt) | OpenGL 4.6 A/B：override `0x998888` 重复（5 iters） | 508 | `0825b7efd51558fbe7e3ee1e2c54b707d19b24a8357c93bcc61cc27bf9241b58` |
| [`quadro-bench-B-quadfull.txt`](quadro-bench-B-quadfull.txt) | OpenGL 4.6 A/B：override `0x998888`（10 iters，主结果） | 509 | `51ffea020c257f32dbc922aeb707f21b1bd3df01df6bd492d00f87300c7ac57d` |


## 回链

- 主报告：[pascal-gp104-status.md](../../pascal-gp104-status.md)
- 方法/复现：[pascal-gp104-methods.md](../../pascal-gp104-methods.md)
- 熔丝参考与全表：[pascal-gp104-fuse-reference.md](../../pascal-gp104-fuse-reference.md)、[pascal-gp104-fuse-catalog.md](../../pascal-gp104-fuse-catalog.md)
- 冷值：[pascal-gp104-cold-values.md](../../pascal-gp104-cold-values.md)
- 启动链/特权：[pascal-gp104-boot-chain.md](../../pascal-gp104-boot-chain.md)
- G2 缺陷与复位：[pascal-gp104-gpc2-defect.md](../../pascal-gp104-gpc2-defect.md)
- 未决问题：[pascal-gp104-open-questions.md](../../pascal-gp104-open-questions.md)
- 上游既有：[fuc4-gp102-sec2-audit.md](../../fuc4-gp102-sec2-audit.md)、[gate-inventory.md](../../gate-inventory.md) §5、[open-questions.md](../../open-questions.md) #20
