# Blackwell（GB20x / RTX 50 系）为什么不能解锁——机理、探索现状与可读寄存器面

> 立项来源：[issue #168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168)
> （GB206 只读采样，2026-11-04）+ [steviecurrie/gpu-unlock-gb206](https://github.com/steviecurrie/gpu-unlock-gb206)
> （GPL-2.0，随 issue 提交的探针与两次捕获运行）。
>
> 本文只登记**只读**结论。50 系在事务路径上仍然跳过（`loader/src/main.rs`
> `asset_family()` 的段外），ssdiag / diag-unlock 从本轮起记录 FEAT 块而不是打印
> "FEAT addresses not mapped"。
>
> 一手/二手分层：**实测**=社区或本仓在真卡上读回；**公开头文件/反汇编**=可复现的
> 静态证据；**推断**=明确标注。冲突裁决顺序照任务书 §10。

## 0. 结论摘要

| 问题 | 现状 |
|---|---|
| 钳制存在吗？ | **存在，且全系同形。** GB206 / GB205 `FUSE_SS_FMLA32=3`、`IMLA1/2/4=3`，与 GB202 / GB203M 逐字相同；`FEAT_READOUT_1=0x00c36180` 四卡**逐字节相同**，尽管 GB206/GB205 的 SM 数远小于 5090 |
| 门是什么？ | `FEAT_OVR_PLM=0xfffffb8f`：读掩码 `0xf`、写掩码 `0x8`（**仅 PL3**）。主机（PL0/PL2）写 SS0/SS1/PLM 全部静默丢弃（3/3，读回不变） |
| 覆盖通路本身关了吗？ | **没关。** `FUSE_FEAT_OVR_DIS=0`、`FUSE_EN_SW_OVERRIDE=0`，与 GB202/GB203M/GB205/A100/170HX 同值。唯一墙是特权级 |
| 是硅的问题吗？ | **不是。** 同 GB202 die 的 RTX PRO 6000 满速（BF16→FP32 518 TF/s）、`FEAT_READOUT_1=0`——纯产品分割 |
| 为什么旧办法不行？ | Blackwell 引导链**没有 SEC2 阶段**：FSP(ROM,PL3)→GSP BootROM(ROM,PL3)→FMC(主机供、签名+加密、PL3)→GSP-RM(明文,PL2)。Ada/Ampere 的"签名 booter 栈溢出→ROP gadget→写 PLM"载具不存在 |
| 有 GB20x booter 吗？ | **公开不存在。** `kgspGetBinArchiveBooterLoadUcode` 只为 TU102/TU116/GA100/GA102/AD102 开分支，其余落共享 fallback；开放模块里该 fallback 是 NULL 桩，真实映像只在闭源 `nv-kernel.o` |
| debug 镜像能当后门吗？ | **不能。** GB202 数组（GB206 等经 HAL 复用）的 debug/prod FMC `UCODE_IMAGE`/`UCODE_HASH` 逐字节相同（密文也一样），`UCODE_PKEY`（104 B）与 `UCODE_SIG`（96 B）两个字段不同（共 200 B；实际 191 B 变），且**没有多签名槽表**可降级 |
| 解 FMC 呢？ | 失败且已穷尽一条路线：MD5-IV 置换族 `16!` 全搜 × 两种容器 × 五种模式，零命中；换用真实 RISC-V 码评分器后仍无键 |
| 还开着什么？ | ①suspend/resume 信任面（SR 状态 205.875 MiB/卡，熵 7.9998）；②FSP/FMC 解析器（host 输入按对齐/精确值/边界/认证四类检查，heap 有 11 档 lever）；③每 SM selector（只探过全局 FEAT 块；GB206 TPC floorsweeping 的跨卡只读对照采集已开——[D#216](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/216)：5060 Laptop `2d59` 实测 13 TPC/26 SM，征集桌面 5060 Ti `2d04` 同协议六值样本，Linux 只读采集器与贡献指南在其链接仓库）；移动 GB206 `2d58` 已由 [#283](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/283) 补采（36 SM/18 TPC、L2 32 MiB 闭合 OQ #19、SB+HVCI 下零写只读），HMMA 归一化 0.51× 与 §1.2 一致 |
| 本项目能做什么？ | 只读：efi SAMPLE、ssdiag、diag-unlock 都已覆盖该块（本轮）。事务：不能跑，等待 PL3 执行原语 |

## 1. 钳制与门：与 Ada 同形，但读出的不是 Ada 语义

GB206 实测（`10de:2d04`，RTX 5060 Ti 16 GB，驱动 615.71.10，Linux 6.12.113，
BAR0 `0xf8000000`，`nvidia` 绑定态，逐字 `ioread32`）；GB205 实测（`10de:2f18`，
RTX 5070 Ti Laptop 12 GB，46 SM / 23 TPC，驱动 621.01，VBIOS `98.05.31.00.44`，
只读采样见 [GB205 实测档案](evidence/gb205-2f18/README.md)）：

| 行 | 偏移 | GB206 | GB205（5070 Ti Laptop） | GB202（5090） | GB203M |
|---|---|---:|---:|---:|---:|
| `PMC_BOOT_0` | `0x000000` | `0x1b6000a1` | `0x1b5000a1` | `0x21120000` | `0x1b3000a1` |
| `FUSE_SS_FMLA16` | `0x8207d4` | 0 | 0 | 0 | 0 |
| **`FUSE_SS_FMLA32`** | `0x8207d8` | **3** | **3** | **3** | **3** |
| `FUSE_SS_IMLA1` | `0x8207e0` | 3 | 3 | 3 | 3 |
| `FUSE_SS_IMLA2` | `0x8207e4` | 3 | 3 | 3 | 3 |
| `FUSE_SS_IMLA4` | `0x8207ec` | 3 | 3 | 3 | 3 |
| `FUSE_SS_DP` / `FFMA` / `IMLA0` / `IMLA3` | — | 0 | 0 | 0 | 0 |
| `FUSE_FEAT_OVR_DIS` | `0x8203f0` | 0 | 0 | 0 | 0 |
| `FUSE_EN_SW_OVERRIDE` | `0x820040` | 0 | 0 | 0 | 0 |
| `FUSE_SS_PLM` | `0x8200fc` | `0xfffffbff` | `0xfffffbff` | — | `0xfffffbff` |
| **`FEAT_OVR_PLM`** | `0x823804` | **`0xfffffb8f`** | **`0xfffffb8f`** | **`0xfffffb8f`** | **`0xfffffb8f`** |
| `FEAT_READOUT_1` | `0x823818` | **`0x00c36180`** | **`0x00c36180`** | **`0x00c36180`** | `0x00c36180` |
| `FEAT_READOUT_0` | `0x823814` | `0x00000233` | `0x00000233` | `0x00000233` | — |
| `FEAT_OVR_ECC` | `0x82380c` | `0x00888888` | `0x00888888` | `0x00888888` | — |
| `FEAT_OVR_ECC_1` | `0x823810` | `0xaa2a2aaa` | `0xaa2a2aaa` | `0x002a2aaa` | — |
| `SECURE_FEAT_OVR_QUADRO_WR_SEC` | `0x82038c` | 2 | 2 | 2 | — |
| `SM_ISSUE_RATE_MODIFIER` | `0x504204` | 5 | 5 | 5 | — |
| `SEC2_PLM` | `0x8403c4` | `0x00000b0f` | `0x00000b0f` | — | — |
| GFW falcon CPUCTL | `0x110100` | `0xbadf5720` | `0xbadf5720` | `0xbadf4100` | — |

写入梯（`SS0=0x88888888`、`SS1=0x8`、`PLM=0xffffffff`，每次读回后恢复原值）：
**0/3 接受，读回不变，静默丢弃**，与 GB202/GB203M 相同。

### 1.1 `FEAT_READOUT_1` 的位域不连续

Ada/Ampere 采样器惯用的"九个连续 3-bit 字段"（`(v >> (3*i)) & 7`）是错的。
字段落在位偏移 `0, 3, 7, 10, 13, 16, 19, 22, 28`（bit6 与 bits27:25 是空位）。
对出厂字 `0x00c36180`，连续解码会打印 `0 0 6 0 6 6 0 6 0`（四个越界 6）；
正确解码是 `0 0 3 0 3 3 0 3 0`（字段序 `imla0 fmla16 fmla32 ffma imla1
imla2 imla3 imla4 DP`）。

### 1.2 在 Blackwell 上"3"不是 1/8

公开 `ctrl2080gr.h` 的枚举把 selector `3` 定义成 `REDUCED_SPEED_1_8`，但
Blackwell 的码→速率律不同：

- `fmla32 = 3` 实测约 **半速**（GB206：FP16→FP32acc 48.33 TF/s，出厂 180 W 上限；
  厂标 47.4，未钳制通路 86.27，天花板 ~1.79×；GB205 5070 Ti Laptop 驱动 `621.01`
  经跨平台稳态脚本 [blackwell_clamp_eval.py](../tools/bench/blackwell_clamp_eval.py)
  实测时钟归一化 `FLOP/clk/SM`：FP16→FP32 `0.49×`、BF16→FP32 `0.48×`、TF32 `0.48×`、
  FP8→FP32 `0.50×`，而未钳制 FP16→FP16 累加达 `0.83×`，配对 A/B 时钟归一化 `1.68–1.71×`
  但样本相对 L2 误差上升约 16.6×，见 [GB205 实测档案](evidence/gb205-2f18/README.md)），不是 1/8；
- `imla1/2/4 = 3` 下 INT8 仍满速；
- `READOUT_1` 是 **fuse 镜像**，不是有效速率读数；两侧 `READOUT_0/2` 的 RM
  消费者全是 ECC 能力位，没有一个读速率。

所以打印行必须同时给原始字和"字段（非速率）"标注，**不要**按 Ada 律把 3 解成 1/8。

### 1.3 移动 GB206（`2d58`）与桌面同形

[#283](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/283) 在 Framework Laptop 16（RTX 5070 Laptop，`10de:2d58`，SUBSYS `000ef111`，VBIOS `98.06.3e.00.0a`，驱动 596.49，36 SM/18 TPC）上给出只读复核：`PMC_BOOT_0=0x1b6000a1`、`FEAT_OVR_PLM=0xfffffb8f`、`FEAT_READOUT_1=0x00c36180`、`FUSE_SS_FMLA32=3` / `IMLA1/2/4=3` 与桌面 GB206 逐字相同；出厂 `FEAT_SS0=0x04675077` / `FEAT_SS1=0x00043000`（enable 位全清）。时钟归一化 HMMA 实测 `993.01` vs `510.63 FLOP/SM/cycle`（**0.514×**），与 §1.2 的"selector 3 约半速"一致。2026-11-23 追加的 `--prom-bit` 全量只读轮（零写、临时驱动无残留）把同一 FEAT/fuse/PLM 块与 GB202、GB203M、GB205、桌面 GB206 逐字节对齐，并把 OQ #19 的 GB206 L2 预测闭合为 **4 LTC × 4/4 切片 × 2 MiB = 32 MiB**（驱动 `L2_CACHE_SIZE = 33,554,432 B`）；该轮在 Secure Boot + HVCI + VulnerableDriverBlocklist 全开下完成。无 EFI/事务。

### 1.4 2026-12-03 三卡批次：GB203M（5080M）与 GB205（5070）

> 同名桌面卡还有 [GB203 版 RTX 5070（`10de:2c09`）](evidence/gb203-2c09/README.md)。
> 该样本启用 24/42 个 TPC，本节的 GB205（`10de:2f04`）样本启用 24/25 个 TPC。两者均为 48 个 SM。

[#237 评论](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-7395924852)
带来两份新的 50 系只读样本（同批另有 GA106M 3060M）；原始 dump 与完整判读见
[证据档案](evidence/issue237-0821-batch/README.md)。两卡关键值：

| 行 | GB203M（5080M，`2c59`） | GB205（5070，`2f04`） |
|---|---|---|
| `PMC_BOOT_0` | `0x1b3000a1` | `0x1b5000a1` |
| `GR_TOPO` | `0x08040006`（6 活 GPC） | `0x06030005`（5 活 GPC） |
| `TPC_GPC` | `0xff, 0xc1×6, 0xff×5` | `0xe1, 0xe0×4, 0xff×7` |
| `LTCNT` / 切片 | 8 / LTC0–7 3/4 | 6 / LTC0–5 4/4 |
| `L2_FBP` eff | `0x12×4, 0xff×2` | `0x00×3, 0xff×3` |
| L2 计 | 8×3×2 = **48 MiB** | 6×4×2 = **48 MiB** |
| `IFF_RECORD` | `0x0459043b` | 同 |
| `FEAT_OVR_PLM` | `0xfffffb8f` | 同 |
| `FEAT_READOUT_1` | `0x00c36180` | 同 |

- 两卡 `FUSE_SS_FMLA32=3`、`IMLA1/2/4=3`、其余 SS 0；`FUSE_FEAT_OVR_DIS=0`、
  `FUSE_EN_SW_OVERRIDE=0`；`FUSECTRL_PLM=0xfffffb8f`（bit4=0）、`0x823b24/28`
  的 app08 门 bit6=1/0；`GA100_SM_OVR_RGN` 32 字全 0 岛仍在。
- **`0x0459043b` 的 IFF 行域按 12 位字段是 `0x43b..0x459`（1083..1113）**，
  0.8.21 的 10 位掩码打印成 `59..89`；当前源码（ssdiag 0.8.31）的
  `fuse_decode.rs::iff_range` 已采用 12 位掩码 `0xfff` 并带 `0x0459_043b`
  单测（本条保留批次当时的读数）。
- `0x821200+4f` 两卡同为 `0x1,0,0,0x3` 而 eff 不同 → 该词在 GB20x 不再是
  `OPT_ROP_L2_DISABLE_FBP`（工具的 `cand=!=pack` 已标出）。
- 5070 在 **Secure Boot ON + Secure Launch PROVISIONED** 下读出全量 BAR0，
  再次支持"SB 开启也可能加载"的既有口径。

### 1.5 桌面 GB206 Linux 595.99.02 只读样本（D#216 评论 20797059，2026-12-27）

[D#216 评论 20797059](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/216#discussioncomment-20797059)
（归档：[gb206-2d04-linux-595-1227](evidence/gb206-2d04-linux-595-1227/README.md)）在双 GPU Linux 主机上以非 root
运行旧 `collect_gb206_comparison.py` 对桌面 RTX 5060 Ti `10de:2d04`（驱动 `595.99.02`，内核 `7.0.0-44-generic`，
Zorin OS 18.1）做只读采样：控制字 `0x820c38/3c/40 = 0xc0/0xc0/0xc0`（status 0），候选字 `0x820838/3c/40`
status `0x4`（valid partial-result 形态），`register_writes=false`；采集时 GPU 正在服务 LLM 推理，请求正常完成。
这与 X99 #168 桌面 `2d04` 样本一致（同协议六值、候选 CTRL 非 SKU 变化）；报告者另指出多 GPU 主机需要把脚本的
`identify()` 过滤到 GB206 ID。维护者已在 2026-12-28 回复请用 ssdiag 0.9.12 复跑，本条仅留档旧只读样本。

### 1.6 桌面 GB203 5070 Ti（`10de:2c05`）只读 + Blackwell clamp 定量（#546，2027-01-01）

[#546](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/546)
（归档：[issue546-2c05-5070ti-gb203-readonly-0101](evidence/issue546-2c05-5070ti-gb203-readonly-0101/README.md)）在 PNY RTX 5070 Ti 16 GB
（GB203 `10de:2c05`，VBIOS `98.03.58.00.23`，Ryzen 5 5600X / TUF X570-PLUS / Win10 22H2 / 驱动 621.47 LEGACY / Secure Boot ON）
上做 `ssdiag 0.9.14-fix492-522` 只读采样：`FEAT_PLM=0xfffffb8f`、`SS0=0x13777066`、`SS1=0x00003007`、
`READOUT_1=0x00c36180`、`FUSE_SS_FMLA32=3`、`FUSE_SS_IMLA1/2/4=3`、`FUSE_FEAT_OVR_DIS=0`、`FUSE_EN_SW_OVERRIDE=0`，
`VERDICT [blackwell-gb2]: NOT_UNLOCKED`。拓扑为 35/42 TPC = 70/84 SM（6/7 GPC 活动；GPC3 整组禁用，GPC0.TPC0 的 OFF
所在 GPC 的 DEF/CP map 为 `badf5040`、非已证健康候选）。同帖评论用 `tools/bench/blackwell_clamp_eval.py` 在 stock
70 SM / 300 W 上量得 FP16/BF16/TF32/FP8 的 FP32-acc 路径为 0.48–0.49 full rate（94.65/95.78/50.18/203.26 TFLOPS），
FP16-acc 对照 0.82（152.20 TFLOPS），顺序平衡 off/on/off/on 为 1.62× raw / 1.66× clock-normalized，
在桌面 GB203 上复现了既有 GB20x 半速钳制形态。仅只读，无解锁路径。

### 1.7 桌面 GB205 5070（`10de:2f04`）NVAPI 掩码对照与 621.47 NVAPI stub 静态检查（#609，2027-01-01）

[#609](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/609)
（归档：[issue609-2f04-5070-nvapi-0102](evidence/issue609-2f04-5070-nvapi-0102/README.md)）报告 MSI RTX 5070 Ventus 2X
（GB205 `10de:2f04` / SUBSYS `1462:5323`，VBIOS `98.05.4A.00.11`，Ryzen 7 5700X3D / Win11 26H2 / 621.47 / Secure Boot ON）在 Windows 用户态经未文档化
NVAPI `GetGPCMask` / `GetTPCMaskOnGPC` 两次查询（不同输出初值、正/逆序遍历）：GPC mask `0x1F`，GPC0 TPC mask `0x1E`、
GPC1–4 各 `0x1F`，即 24 个活跃 TPC = 48 SM，与 CUDA 48 SM / 6,144 CUDA cores 以及 `8,10,10,10,10` SM 调度分组一致。
这与 §1.4 的 #237 `TPC_GPC`（GPC0=`0xE1`、GPC1–4=`0xE0`）并不矛盾：`TPC_GPC` 是 1=关闭/缺席，低 5 位取反
`(~value) & 0x1F` 即 `0x1E` / `0x1F`。但两卡不同（MSI `1462:5323`/621.47 vs ASUS `1043:89E7`/617.42），且 #609 只跑了
`ssdiag --dry-run`、无本卡 BAR0 dump，因此只证明可见活跃拓扑类一致，同卡同 boot 的 NVAPI + BAR0 逐位对照仍待补。

评论 8304835487 对驱动 621.47（`32.0.16.2147`）`nvapi64_impl.dll`（SHA-256 `ef1299ce…a4acb2`）静态检查：
`NvAPI_GPU_GetRawFuseData`（`0xE0B1DCE9`）虽有独立 handler，实际是带日志的 unsupported stub（16 条指令，可选诊断路径解析到
`TraceMessage`，所有正常路径返回 `NVAPI_NOT_SUPPORTED -104`，未观察到 fuse 读取或输出写入）；
`GetPSFloorSweepStatus`、`GetVSFloorSweepStatus` 与 `GetTPCMask` 也解析到同一两指令 unsupported stub。
已知 NVAPI 拓扑 getter 只返回 enabled/effective mask，不暴露 `OPT_TPC_GPCn_DEFECTIVE` / `DISABLE_CP`；GB205 主机 BAR0
读 DEF/CP 仍为 `0xbadf5040 [PRIV_VIOLATION]`。全程只读、无解锁，未调用私有函数。

## 2. 真正的断点：引导链少了 SEC2 这一段

Blackwell 的 reset→GSP-RM 链（本代公开内核文档与 nova-core 同述）：

```
FSP          （不可变 ROM，PL3）
  → GSP BootROM（不可变 ROM，PL3）
    → FMC       （主机供、签名、加密，PL3）
      → GSP-RM  （主机供、签名、明文，PL2）
        → host driver / CUDA
```

对比 Ada/Ampere：那条链上有 SEC2，驱动把**签名 booter** 送进 SEC2 邮箱，
booter 的签名 DMA 无界拷贝溢出 DMEM 栈 → 复用原厂指令当 ROP gadget →
在 heavy-secure 里写 `FEAT_OVR_PLM`。Blackwell 上：

- **没有 GB20x SEC2 booter 映像**。开放模块里只剩一个 303 B 的 Turing booter
  和一个 6,233 B 的 Ada secure-scrub；调度的共享 fallback 是 NULL 桩。
  nova-core 文档直说 Hopper/Blackwell "no SEC2 involvement, no Booter ucode, and
  no FWSEC-FRTS stage"。
- **SEC2 硬件在，但是空的**。DMEM `0x8401c0/c4` 是真端口（`AINCR` 会走），前
  8 KiB 全 0；IMEM 对主机 `0xbadf5720`、对 GSP `0xbadf5723`；EMEM 读
  `0x02000040`/0；PLM `0x8403c4 = 0x00000b0f`（全读、零写）。
- **GFW Falcon CPUCTL 不可读**（`0xbadf5720`），所以本仓事务里"等 GFW、点火
  FWSEC"的脚手架在 50 系上也没有对象。
- **host 驱动 FMC 引导是设计性死锁**：`RmDisableCotCmd=0x10` 选
  `_kgspBootstrapGspFmc_GH100`，第一步要 GSP reset，而 reset 需要
  `NV_PGSP_FALCON_RESET_PRIV_LEVEL_MASK`（`0x1103c4`）的 L0 读/写使能；冷启动
  时这两位是清的，只有跑起来的 GSP 固件会置。主机没法复位它需要复位的 GSP。
  失败会留下一个永不返回的 ioctl，是一次性实验。

另外，FMC 之后的解析器检查很密——COT/`WprMeta`/签名段/radix3 指针按对齐、精确
值、边界、认证四类检查，bootloader 每一个字节都在认证后面。唯一"软"的位置是
heap size（不动保护区，只从 WPR 基址挪非保护区，11 档布局 lever）。这说明即便
拿到加密 FMC，改 boot 输入也不是随便改。

## 3. 四条"还能怎么进去"的路，逐条现状

### 3.1 找/挖一个 GB20x booter —— 公开不存在

`kgspGetBinArchiveBooterLoadUcode` 的 HAL 只为 TU102/TU116/GA100/GA102/AD102
开显式变体，其余（含全部 Blackwell）落 `_80f438` 共享 fallback；开放模块里该
fallback 是 NULL 桩（对象另行生成），GB20x 映像只在闭源 `nv-kernel.o`。
没有明文可反汇编的 booter，就没有可挖 gadget 的对象。

### 3.2 debug 签名镜像当替代 —— 镜像逐字节相同，换的是 PKEY + 签名

曾有一个合理猜想：debug 构建可挖 → 在 PL3 跑 → 不需要 booter。实测否定。
615.71.10 与 615.78.08 开放模块 `src/nvidia/generated/` 的 `_GB202.c` bindata 里
（两版逐字节相同）：

| 资产 | debug | prod |
|---|---|---|
| `UCODE_IMAGE`（287,304 B） | 密文熵 8.00 | **与 debug 逐字节相同** |
| `UCODE_HASH`（48 B） | `b54e23af…` | **与 debug 逐字节相同**；等于镜像的 SHA-384 |
| `UCODE_PKEY`（104 B 数组，声明 97 B） | `04d30bd5…` | 不同（`048bf118…`；95/104 B 变） |
| `UCODE_SIG`（96 B） | `c9907005…` | 不同（`207634c2…`；96/96 B 变） |

数组名是 `_GB202`；GB206 没有独立 FMC 数组——`g_kernel_gsp_nvoc.c` 的
HAL 把 GB202/GB203/GB205/GB206/GB207 统一派发到 `_GB202`（615.78.08 的
962/1001 行）。所以这里是 GB202 数组在 GB206 上的复用，不是 GB206 专属数据。

"DebugSigned" 只换公钥与签名（PKEY 104 B + SIG 96 B = 200 B 字段），镜像与
哈希不变。且 FMC 是**单条 96 B 签名**、没有 `num_sigs` 槽表，
`gpu_unlock_booter_patch()` 那种"按熔丝版本选槽"的降级面也不存在。另外进入
debug 熔丝态在零售卡上没有公开方法。

### 3.3 解 FMC —— 一条路线已穷尽，仍是负结果

FMC 是 `0x48` 明文头 + 加密体（code+data+`0xA00` manifest），P-384/SHA-384 签名；
体熵 7.999、无 nonce、ECB 重复块每镜像至多 1 个。公开的 SEC2 test-key #37
（AES-128-ECB，MD5 IV 的 16! 置换族）在 GB202 上不成立：

| 轮次 | 覆盖 | 用时（GPU0/GPU1） | 结果 |
|---|---|---|---|
| zero-block KAT | 全 16! | 442.5 / 440.2 s | 无 |
| FF-block KAT | 全 16! | 443.2 / 440.9 s | 无 |
| last-round-key 变换 | 全 16! | 555.4 / 553.3 s | 无 |
| FMC `c09` × 五模式 | 全 16! | 1,902 s | 0 有效 |
| FMC `c11` × 五模式 | 全 16! | 1,907 s | 0 有效 |

（五模式=ECB、零 IV CBC、头作 IV 的 CBC、CTR 起 0、CTR 起 1。旧"首块像头"过滤器
曾在正确键首块是 RISC-V 码时误杀，已换成 GSP-RM 明文码训练的 16-bit parcel
评分器，精确 DP 假阳率 `1.2e-14`。）

结论只覆盖 MD5-IV 置换族 × 上述模式，不是"所有 AES 模式/密钥源"。生产 FMC 的
密钥大概率是 SCP 硬件里的 `csecret(6)`，不可软件恢复。

### 3.4 其它门，逐条"为什么不行"

| 门 | 结果 |
|---|---|
| GSP-RM（PL2）直接写 FEAT | 写被丢弃；PL2 太晚。可打补丁的 GSP-RM 只作其它探针的立足点 |
| CUDA debugger class 写 | 类能读块，写仍被丢 |
| 刷 VBIOS | VBIOS 签名；且 VBIOS 里根本没有 FEAT 地址 |
| 改熔丝 | boot fuse check 不过 |
| 电压毛刺 | 无公开方法 |
| `SM_ISSUE_RATE_MODIFIER`（`0x504204`） | 可写但 inert（context init 重新断言） |
| FECS doorbell（`0x409800`） | 主机可发命令、完成回显会回，但已知命令集里没有 selector 字段；未分配 ID 会让 FECS fatal |
| 每 SM selector | 只探过全局 FEAT 块；per-SM 副本可能门不同，进到 caller-owned RM 通道后未继续 |

## 4. 还开着的面（按上游重排后的优先级）

1. **suspend/resume 信任面**：SR 状态每卡 205.875 MiB（`0xcde0000`），熵 7.9998；
   SR 描述符与页表未拆。SR 复用冷启动 COT 与已映射的 GSP-RM，只有恢复的
   **状态**能改变跑什么——信任面比冷路径宽。
2. **FSP/FMC 解析器**：上面 §2 的检查面已画图；FSP 帧格式、heap 11 档 lever、
   vBIOS app `0x23` 尾部待做。在 GB205（`10de:2f18`，VBIOS `98.05.31.00.44`）上用只读
   `--prom-bit`（已同步进 `ssdiag` 与 Linux `diag-unlock.py`）扫 `BAR0+0x300000`
   的 1 MiB `NV_PROM` 窗口：经典 Turing/Ampere/Ada App ID（`0x01/0x05/0x08/0x45/0x49/0x85`）
   全部消失，微码表（35 槽：29 空 + 6 非空）改为新编号与 80 B **V6 描述符**；窗口内 4 项
   （`0x07/0x15/0x19` 与 `app 0x23` `target=0x0e`）的 `vDesc bit2` 均置位，另 2 项
   （`0x18/0x24`）超出 1 MiB `NV_PROM` 窗口；基于同卡完整 ROM 导出补齐 6/6 个 80 B V6
   字段映射（`0x07/0x23/0x18` 存在 `0xA00` 残差、`+30` 标签 `0x23=BHUB`/`0x24=_RUN`、
   `0x19/0x15` 二级 20 B manifest 的 S/T 空间算术闭合链）见
   [GB205 实测档案](evidence/gb205-2f18/README.md) 与
   [V6 描述符逆向笔记](evidence/gb205-2f18/v6-descriptor-re.md)。
3. **每 SM selector**：需要 caller-owned RM 通道，未做。

上游列的"算作解锁"判据（可直接借作我们的验收）：驱动速率 getter 报的钳制位为 0；
BF16 issue rate 接近 ~440 TF/s 且有配对 GEMM 与数值校验；覆盖活过 FLR、驱动重载、
设备 enable 且驱动无 GPU/GSP 错误；第二次冷启动与第二张卡复现。

## 5. 靶子：PRO 6000 证明是产品分割，不是硅

同 GB202 die 的 RTX PRO 6000（`10de:2bb1`，96 GB）：

- BF16→FP32 **518.0 TF/s**、FP16→FP16 515.0（厂白皮书 503.8，3% 内）；
- **`FEAT_READOUT_1 = 0`**，全部算术速率熔丝 0；
- 它的 FEAT 块**仍是 PL3-only 写门**（同 `0xfffffb8f`）。
- 实测样本见 [GB202 `10de:2bb1` 工作站只读档案](evidence/gb202-2bb1-pro6000/README.md)（[#598](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/598)，`94/96 TPC` = `188 SM` / `96 GiB GDDR7`，`READOUT_1=0x00000000`、`FEAT_OVR_PLM=0xfffffb8f`、`SS0=0x03734076`、`SS1=0x00077000`）。

所以"满速"不是另一个硅状态，只是另一套熔丝值；缺的原语依旧是 PL3 执行。

## 6. 可读寄存器面（本轮补进工具的部分）

`0x823xxx` 就是 Blackwell 的 FEAT 块（与 Turing 的 `0x4096xx` 不同；Turing 那四行
在 50 系上会 badf，属数据）。本轮把下列只读行补进 ssdiag / diag-unlock / efi
SAMPLE：

| 组 | 偏移 |
|---|---|
| FEAT 覆盖字 | `0x823800/04/08/0C/10/14/18/1C/20/24/28/2C` |
| 速率熔丝 | `0x8207D4/D8/DC/E0/E4/E8/EC`、`0x82059C`、`0x820224` |
| 覆盖总闸/使能 | `0x8203F0`、`0x820040`、`0x8200FC`（`FUSE_SS_PLM`，注意**不是**有效门） |
| 旁证 | `0x82038C`（Quadro 安全写）、`0x504204`（inert 修改器）、`0x8403C4`（SEC2 PLM） |
| PROM BIT 元数据（可选 `--prom-bit`） | `0x300000..0x3FFFFC`（1 MiB `NV_PROM`，`ssdiag` / `diag-unlock.py` 跨平台只读，仅输出结构元数据不转储固件字节，且禁止与 `--reapply` / `--fuserows` 并用）；另注：Blackwell PROM 前 ~207 KiB 几乎全为 `0xFF`（GB205 仅 `PROM+0x0=0xffffc04c` 非全 1），`loader/src/sample.rs` 的前 64 KiB CRC32 现已对此类几乎全 `0xFF` 的前导填充发出提示，避免误当 VBIOS 指纹 |

解读纪律：

1. **零不等于没钳制。** `FUSE_EN_SW_OVERRIDE=0` 只管 CTRL_OPT floorsweep，
   不管速率 selector；170HX 与 4090 都在它为 0 时解锁成功。
2. **`FUSE_SS_PLM=0xfffffbff` 不是有效门。** FLR 会把它复位成
   `0x80842bcf`（等同 `FEAT_OVR_PLM`），随后它再锁回 `0xfffffbff`、FEAT PLM
   锁回 `0xfffffb8f`。
3. **SS0/SS1 非零不等于解锁。** 出厂时每个 enable bit（nibble bit3）都是清的，
   熔丝 selector 生效；非零字是 pre-driver 影子态，冷启动间会变、同一 boot 内
   不变。例：GB206 `SS0=0x06277073`（`3 7 0 7 7 2 6 0`）、`SS1=0x00025005`。
4. **`READOUT_1` 按 §1.1 的位移表解，按 §1.2 的"字段非速率"打印。**
5. 判解锁仍只看 `SS0==0x88888888 && SS1==0x8`；50 系上它只能由事务产生，
   因此 ssdiag 的 `--reapply` 在 50 系上会正确地 REFUSED（PLM 未开）。

## 7. 本项目的落点

- **事务路径不变**：`asset_family()` 不含 `0x2bxx`，`tx_one_card` 继续
  "no asset family mapping - skipping"。这条 skip 是正确的，不是缺陷。
- **只读路径补齐**：efi SAMPLE 表、ssdiag FEAT/熔丝行、diag-unlock 同面。三类
  badf 分桶照旧（0x5040 特权 / 0x1100 未解码 / 0x20xx floorswept）。
- **将来要进门，需要的第一块砖**是以下任一：
  1. 一个明文/可解的 GB20x PL3 载体（booter 或 FMC）；
  2. FMC 加密模式/密钥的新证据（新驱动族、跨版本或跨卡比较）；
  3. FMC 解析器上的可利用缺陷（改 host 输入而不改签名映像）。
- 拿到载体后仍是逐芯片重抽取、重审 gadget 地址；GA102 载荷在 AD102 上 HALT 的
  教训对 Blackwell 只会更硬。

## 8. 来源与许可

- 实测数据：issue #168 与 `gpu-unlock-gb206` 的两份捕获日志（GPL-2.0；
  工具派生自 `JustAResearcher/gpu-unlock-ada` 的 `diagnostics/peek/gpu_peek.c`）。
- 引导链/密钥/解析器：`shuttie/bf16-unlock-blackwell-research`（文本 CC BY 4.0，
  工具 MIT/GPL-2.0），87 次实验的负结果与四层密钥表。
- booter 调度与"缺 debug booter"：`phiraml/gpu-unlock-blackwell`（MIT）。
- GB202/GB203M 对照值与跨部件样本：`JustAResearcher/gpu-unlock-ada` issue #12。
- 移动 GB206 `2d58` 只读样本与 L2 闭合：[#283](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/283)（2026-11-22/23，零写；含 `--prom-bit` 全量元数据）。
- 桌面 GB203 `2c05` 只读样本与 Blackwell clamp 定量：[#546](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/546)（2027-01-01，含两条评论的完整 dump 与 clamp eval）。
- 工作站 GB202 `2bb1`（RTX PRO 6000 Blackwell Workstation Edition）只读样本：[gb202-2bb1-pro6000](evidence/gb202-2bb1-pro6000/README.md)（[#598](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/598)，2027-01-01，零写只读 BAR0 采样）。
- 免责：以上均为读数与静态证据，没有 50 系的成功解锁；本仓不在事务路径上
  支持 50 系，直到出现上面的第一块砖。
