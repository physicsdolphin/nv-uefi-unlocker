# TU106 PSTRAPS in-OS 写探针（2026-11-24）——§2.4 载具问题重开

## 结果

- PSTRAPS_SET0 0x101000 / SET1 0x10100c 主机直写**粘住**（ssdiag --target-offset
  readback OK），并经**设备管理器禁用-启用循环保留**（owner 实测）。
- 位段布局（NvStrapsReBar `SetupNvStraps.c`）：BAR1 size = SET0[15:14]（part1，
  2 bits）+ SET1[22:20]（part2，3 bits）**和值编码**（0=64MiB…10=64GiB；
  NvStrapsReBar 对 size≥10 写 part1=3/part2=7，size 3..9 写 part1=2/part2=size−2）；
  **override-enable = SET0 bit31 + SET1 bit31**（写时两字都置位）。
- 本卡现值 SET0=0x00400080 / SET1=0x02013000：part1=0+part2=0 → 64MiB 档、
  override_en=0——与 #135 先例同形（straps=上电默认，活窗=枚举期写）。

## 64GiB in-OS 配方（待测）

```
poke 0x101000 <- 0x8000c080   (part1=3 + bit31；其余位保留原值)
poke 0x10100c <- 0x82713000   (part2=7 + bit31；其余位保留原值)
```

三步判别：
1. 写+读回；
2. 重跑 inventory 看 config ReBAR cap "BAR1 supported" 列表是否长出 64G/32G/16G
   ——判 device 侧 cap 是否 PSTRAPS 派生；
3. 温重启 → inventory 看 BAR1 current size + Windows "Large Memory Range"。
   若 stock BIOS 枚举按新 cap 分配 → §2.4 载具从"主板固件 DXE 驱动"坍缩为
   "in-OS 一次写 + 重启"。

回退：`0x101000 ← 0x00400080` / `0x10100c ← 0x02013000`（清 bit31 恢复原值）。
风险注：override 生效时序未证——立即 resize 可能动活窗（驱动 BAR1 映射失效→TDR），
重启即恢复；NvStrapsReBar 原生场景在 DXE 枚举期写（驱动映射前），in-OS 时序属未测。

## 轮二（同日）：part1 硅掩码 + 8GiB 生效 + ReBAR cap 消失

```
poke 0x101000 <- 0x8000c080 -> readback MISMATCH 0x80000080 (dropped or masked)
poke 0x10100c <- 0x82713000 -> readback OK
```

- **SET0[15:14]（part1）被硅写掩码**：写入值含 bits[15:14]=3，读回为 0——同寄存器
  内逐位段写保护（bit31 与 bit7 可写、[15:14] 拒）。→ **in-OS 可达 BAR1 index 上限
  = part2 单独 = 7 = 8GiB**（2070 显存 8GB 恰为经典 ReBAR 目标；16/32/64G 需 part1，
  host 侧拿不到）。
- SET1 全粘（part2=7 + bit31）→ **BAR1 straps = index 7 = 8GiB，override_en=1**。
- **config ReBAR cap 0x15 整个消失**（原 "3 resizable BARs, BAR1 [256M/128M/64M]"
  → "no 0x15 capability"）——straps override 下设备改呈固定尺寸 BAR，可调 BAR
  机制被抑制（机制 datum：cap 广告是 straps 派生的）。
- **勘误（我方）**：轮二 SET0 算值漏保留原 bit22——应为 0x8040c080，实给
  0x8000c080 → bit22 已被清。bit22 不在 ssdiag 解码字段内（BAR0=SET1[19:17]、
  BAR3=SET1 bit23、override_en=SET0 bit31），语义未解码，回写 0x80400080 恢复。
- 待温重启判别：①BAR1 是否按 8GiB 枚举（依赖 BIOS Above-4G Decoding；放不下=
  Code 12，断电冷启恢复）②straps 是否复位重载洗掉（#135 先例预测洗；FEAT AON
  先例存疑）。若 straps 洗掉而仍要 in-OS BAR1 增长 → 下一候选 = #211 的 0x610 型
  FB override（GA102 枚举期写、活过 FLR）的 Turing 对应物。

## 轮三（同日）：S4 休眠（rail-off）判别——straps 不活过断电

S4 断电 + 解锁 boot 后：**PSTRAPS SET0/SET1 全部回厂值**（0x00400080/0x02013000、
override_en=0、BAR1 index 0）+ **config ReBAR cap 0x15 回归**（3 resizable BARs，
BAR1 [256M/128M/64M]）——#135 先例兑现：**straps=上电默认，in-OS 写不活过断电**。

## 轮四（同日）：驱动重载 vs 温重启判别——结构性死锁（catch-22）

owner 实测与判读（勘误轮三后的初读）：

- **restart-display-driver：straps 寄存器保留**（index 7 / override_en=1 仍在），
  但 **BAR1 活窗不变**（仍 256 MiB）——驱动重 init 不触发 PCI 资源重分派，
  窗口分配方（PnP 资源管理器）不重读 straps；
- **温重启：straps 洗掉**——reset 域重锁存（该轮多跑了一次解锁 boot，不影响判读）。

**结构性结论（catch-22）**：让固件按 override 枚举 8GiB 需要 straps 活到枚举时刻，
而枚举只发生在复位后——**复位洗 straps，保留 straps 的路径（驱动重载）又不重新
分配**。两条腿互斥，in-OS PSTRAPS 路线**结构性关闭**（比"可能活过温重启"更强）。
§2.4 载具终审：**DXE（NvStrapsReBar）单路线**——它赢在写时机就在枚举窗内；
0x610 型 FB override 为唯一剩余假想路（未探）。轮二机制 datum（part1 硅掩码
→in-OS 上限 8GiB；override_en 摘 ReBAR cap 广告）保持。
附（同日负控）：RM 自带 `OverrideFbSize` 注册键（NV_REG_STR_OVERRIDE_FB_SIZE，
宿主侧堆覆盖）在 GSP 模式下**无效**（16384/4096 两档+驱动重启：FB_SIZE_MIB 仍
badf、5G+ 分配照常）——注册表侧无 BAR1/堆增长捷径，0x610 仍需 MMIO 面模板。

## 轮五（同日）：NV_30_DXE 模板移植——0x610 FB override 在 TU106 生效，catch-22 破口

**地址同一性**（文考+实测双证）：config 0x610 = BAR0 0x88610（XVE PRI 页=config
space 镜像：LnkCap@0x88084、LnkCtl2@0x880a8 穿透已证、AD1X_BAR1_CAP_MIRROR
0x88bbc=config 0xBBC）——gen2 配方的"武装位"寄存器与 GA102 FB override 是**同一
寄存器**（ssdiag 字典名 VSEC_HIERARCHY = NV_30_DXE 名 FB_SIZE_OVERRIDE）。

模板（Ga102ReBarFix.c）：mask 0xF80 / value 0xC80（bit11=enable，bits[10:7]=9）。

实测：
```
基线  0x88610=0x1001  0x88bbc=0x1c00 (supported={64M,128M,256M})  0x88bc0=0x801 (control: BAR1, size_idx 8)
poke  0x88610 <- 0x1C81 -> readback OK
读回  0x88bbc = 0x0ffc00  —— supported 长出 10 位！
config 头行确认: BAR1 supported [32G/16G/8G/4G/2G/1G/512M/256M/128M/64M]
```

- **"0x610=GA102 专属"证伪**：TU106 同款接口，一条 MMIO 写就把 ReBAR 广告从
  3 档开到 10 档（8GB 卡上 32G 档只是广告，实际可用受 VRAM 钳制）。
- ReBAR control 镜像同位：0x88bc0=0x801 = {BAR index=1, size_idx=8(256MiB)}；
  8GiB = size_idx 13 → **0x0d01**。
- 载具意义： straps catch-22 不适用此路——0x610 写在 config 空间、复位后即可
  重写，而 **loader 本就跑在复位后/Windows 枚举前的时窗**——若 disable-enable
  能触发重分派则 in-OS 全程可解；否则 loader 加"0x88610|=0xC80 + 0x88bc0←idx"
  两写 = NvStrapsReBar 的 DXE 功能装进现成载具，零 BIOS 改动（#211 侧证：窗口
  一旦按 override 分配，FLR 洗不掉）。

## 轮六（同日）：control 写实测——尺寸阈值钉死（1G 活 / 2G 立死 / UAC 必死）

owner 实测（勘误我方"live resize 协议违规"初判——机制是**尺寸阈值**而非规程）：

- `0x88bc0 <- 0xd01`（8GiB）→ 内核级卡死，重启后重写可复现，偶尔 reset 键失效；
- **1G（idx 10）不死、512M 活**——阈值在两者之上；2G 起立死。**板阈值有谱系
  记载**（NvStrapsReBar README:92："for some boards you may need to use lower
  values, to limit BAR size to 4 GB or 2GB"）——Z170-A/BIOS 3802 实测上限 1G；
- **512M/1G 状态下弹 UAC prompt 必死**（安全桌面切换触发驱动路径踩进超出
  其预期的 BAR 窗）——运行时 resize 后的态是**易碎态**，不是可用态。
- 机制整合：control 写入**立即重锁** BAR 尺寸（无 MSE 拆除环节），新窗 ≤ 某阈值
  时覆盖面尚可存活、超阈值立死——in-OS 运行时 resize = **诊断工具**，非交付态。
- **载具结论不变且更硬**：loader 引导窗写入（Windows 枚举时按 cap 分配，驱动
  从第一天就以大窗初始化，无运行时改锁、无 UAC 脆弱性）= 唯一交付形态；
  尺寸必须做成**逐板参数**（本台板 1G；现代板 8G+ 待别的平台验）。
  4G=idx12→0x0c01 / 8G=idx13→0x0d01 留档备 loader 用。

## 轮七（同日）：loader `\tx-rebar.txt` EFI 阶段首战——死在首次 XVE 触碰；系统内全方向关门

- **EFI 阶段（复位后、console 活渲染、无驱动）**：size_idx 13 → `REBAR: BEGIN` 后
  硬死（CPU 单核吃满）；size_idx 10 → 同位死、死得慢些。日志粒度限制：BEGIN 与
  首条读回行之间夹读+写+读回三步，死点未分辨——但这是本 boot **首次 XVE 页
  （0x88xxxx）访问**（FEAT/PMC 早读全活），嫌疑=EFI console 正经 BAR1 活渲染
  （逐行画屏），孔径页状态变化撞活显示引擎。loader 代码已加细粒度日志+只读探针
  模式（下一轮分辨）。
- **系统内全方向关门（收口）**：缩到 128M 也死（UAC 卡死 + Ctrl+Shift+Win+B 内核
  死）——运行时改锁在放大/缩小×全尺寸档全部不稳定，**in-OS 路线正式关闭**。
- **GPU-Z 前提表**：Above 4G Decode=Yes、GPU 硬件支持=Yes、BIOS ReBAR=No
  （Z170 无原生 ReBAR=ReBarUEFI 类模块的存在理由）——平台侧无毛病。
- 剩余假想路（阶梯）：①只读探针分辨 EFI 期 XVE 可达性（零写，下一轮）；②若读
  活→claim 变体（GOP 断开后写，杀掉活渲染因子）；③若写能落→Windows 引导枚举
  是否接 control（ReBarUEFI 同机制）。每步硬死风险真实（reset 键曾失效），按
  ladder 走、不跳步。

## 轮八（同日）：rung 1 全绿——claim+SBR 窗口内 MMIO 写入侧打通

loader.log（`\tx-rebar.txt`=10 + `\tx-sbr-gpu.txt`，双路线 build）：

```
claim → SBR (设备验证存活, config 基线恢复) →
REBAR: mmio 0x88610 read 0x00000000 (pre-write)      ← SBR 洗净后全新值（非 0x1001：VSEC 域复位默认 0）
REBAR: mmio 0x88610 wrote 0xc80 -> readback 0xc80 OK  ← XVE 页在 claimed+SBR 窗口可用（第一轮 hang 根因=firmware-bound 态，11-22 教训精确复现）
REBAR: mmio 0x88bbc BAR1 supported mask 0x000ffc00 (10 sizes)
REBAR: mmio 0x88bc0 wrote 0xa01 (BAR1, size_idx 10) -> readback OK
```

**写入侧三要素全部闭环**：可达性（claim 窗口解决）、advertisement（mask 10 档）、
selection（control 读回一致）。剩 Windows 引导枚举的"接取"环节。
**路由淘汰记录**：PciIo 扩展 config（>0x100）本固件 UNSUPPORTED（rung-2 轮读回
门 fail-closed 拦截，无盲写）——config 直写路线出局，MMIO 镜像在纪律窗口内复用。
**Windows 侧首报 256M**：该 boot 为休眠恢复（hiberboot）——resume 不重枚举 PCI，
内核镜像带旧分配恢复，任何引导期写入都不可能在 resume 中生效。待完整冷启动
（关快速启动+完整关机）重验；冷启动若仍 256M，剩余杠杆=loader 内清 BAR1 分配
（0x88014/0x88018 归零 → Windows 仲裁器按新 size 重新分配）——未实装，待冷启动
结果决定。

## 轮九（同日）：冷启动终局——**Windows 接取成功，BAR1 = 32 GiB**

冷启动（hiberboot 关闭）后完整链路打通：

- Windows pci.sys 按 ReBAR cap 仲裁，**取 advertisement 内最大可容纳档**（我们写的
  control=idx10 只是建议值——Windows 是主动分配者，掩码开到 32G 且 64 位窗口放得
  下 → 选 idx15=32G 并自写 control）；ssdiag：`current 32768 MiB (size_idx 15)`；
- **终态与 #211 GA102 20G 改卡逐字同形**：驱动/GSP-RM 初始化后清 0x610 override 位
  → cap 广告回落 3 档（0x1c00）而窗口持有 idx15——ssdiag 读数（supported 3 档 +
  current 32G）= 该已记录标准终态的 TU106 复现；
- GPU-Z：Resizable BAR **Enabled**、"enabled in BIOS: Yes"（终态与原生 ReBAR 机器
  不可区分）；nvidia-smi：FB Total 8192 MiB / BAR1 Total 32768 MiB；owner 确认
  Windows 稳定运行。32G 孔径对 8G 显存无害（CPU 窗口 ≠ VRAM 容量，驱动只在 VRAM
  内映射）——20G 改卡社区跑 32G BAR 是日常形态；
- **易失重放哲学自洽**：温重启洗 config → 回 256M 原厂态；插盘引导 → loader 重写
  → 回 32G。不插盘零痕迹；
- 已知成本：claim 后 GOP 不重建 → 黑屏至登录屏（tx 流程的 native-GOP 恢复机制
  可后续并入）；
- **未竟组合**：rebar 模式目前**替代**解锁事务（互斥 marker）；Turing 解锁链本就
  跳过 FLR（FEAT PLM 不过 FLR）→ rebar 对可 ride-along 在 tx 窗口尾部（booter
  后、交棒前），一次引导同时拿解锁+32G BAR——待立项。若要精确限档（如 1G/8G），
  需 override 字段 bits[10:7] 非 9 值的编码（当前 9=全开 10 档）——未解。

## 轮十（同日）：字段编码地图 + --bar1-scan 硬件裁决——休眠恢复自愈、512G 可达

**字段编码地图（\tx-rebar-scan.txt，claim+SBR 窗口内 0..15 全扫）**：
`field v = top size_idx(v+6)` 线性到 **field 13 = idx19 = 512 GiB**（field 14 饱和
同 13；field 15 退化 3 档）——**advertisement 可达 512G，>32G 编码存在**（4090
48G 需 ≥64G=field 13 起）。cap-mirror（0x88bbc）写探针 read-only——field 是唯一
且足够的杠杆。Ada 侧注意：XVE 区 PLM closed（0x88ff4 badf），0x610 直写可能吃
PLM 挡，待实卡；Ada 本有 CYA/CFG 64G payload 链（cf3566d0）。

**--bar1-scan（ssdiag 0.8.12）休眠恢复会话裁决——幻象模型死亡**：
`control 0xbc0 = 0xf01 (32G)`、BAR1 base = **0x2000000000**（Windows 给 32G 窗的
64 位分配）、边界扫描 **31G+ 全 decoded（0/16 ff）**——硬件孔径真实 32G、驱动
信念一致，**无幻象**。修正后的生命周期模型：SBR 洗 control（rung-1 实测 0x801）
→ Windows 仲裁自写 0xf01+分配 → **休眠保存把 config 状态收进内核镜像 → resume
回写 → 硬件 re-latch** → 32G 跨休眠持有。唯一清除=不插盘冷启/断电。
0x610 恢复后读 0x1001（厂值形状，非清零）——#211 "override 被清" 的 TU106 细节
修正：GSP-RM 重写回厂位形，广告位消失而窗口持有。
**WDDM 行为旁证（owner 实测）**：5G+ 显存计算的进程 BAR1 工作集仅 2MB——
**窗口重指向模式**，CPU 侧暴露面极小，休眠态计算负载存活自洽。
**官方引用（2MB 窗口 = WDDM 正式机制）**：WDDM 2.0 起的 **CPU Host Aperture**
（learn.microsoft.com/windows-hardware/drivers/display/cpu-host-aperature；
VidMm 经可编程 CPU host aperture 访问 local memory 段，驱动以 DXGK_CPUHOSTAPERTURE
caps 声明、OS 经 DxgkDdiMapCpuHostAperture 映射/移出分配——"2MB used"=当前映射
工作集）；NVIDIA 语义=NVML nvmlDeviceGetBAR1MemoryInfo（"BAR1 is used to map the
FB so that it can be directly accessed by the CPU or by 3rd party devices (P2P)"，
docs.nvidia.com/deploy/nvml-api）。性能分层：计算负载（GPU 内部+DMA 通路）不受
影响（实测存活）；窗口重指向的开销只在 CPU 直访密集模式（remap 寄存器写/次）；
48G 4090 需 ≥64G 的刚需=CPU 可达性（远端显存 DMA-only 不可见），field 13=512G
广告直接解决。

## 轮十二（同日）：Code 12 风暴归因 + 512M 端到端交付 + GOP 重连并入

- **Code 12 风暴归因 = 固件资源表漂移**：成功轮参数（10/9）复现失败、多档全
  Code 12，**BIOS 载入默认值后立即恢复**——多轮 SBR/异常引导搅乱了 POST 期
  BAR 分配表。现场处置纪律：**Code 12 风暴 → BIOS 载默认值**（非 Windows 侧）。
- **预算阶梯实测（Z170-A）**：512M/1G 交付、2G+ Code 12——Above-4G 预算硬上限
  ~1G（老板限制非机制限制；现代板预算大得多）。**Windows 尊重 select 值**
  （1G 轮=1G、512M 轮=512M，逐位一致）——pci.sys 是"预算内尊重建议"型仲裁，
  非无脑取最大（32G 成功轮=当时 32G 放得下）。
- **Code 43 负控（8/9）**：select=256M（与厂态同值）+ 广告改写 → GSP-RM 仍拒
  ——ReBAR control 被非固件代理改写本身留 tamper 判据；禁用-启用可恢复。
- **GOP 重连并入 rebar 分支（新 build）**：pair 后 native-GOP 恢复全绿
  （console rebound 3840x2160、IO|MEM Enable、display path verified）——
  "黑屏到登录屏"成本消除。
- **512M 端到端交付**：select idx9 → Windows 分配 512M @ 0xc0000000（32 位
  空间够用不搬家），control 读回逐位一致；0x610=0x1001（驱动 init 重写回厂形）
  ——#211 标准终态再现。
- **--bar1-scan 边界扫描歧义（field-proven）**：+384 MiB（512M 孔径内）读
  all-ff=未写入 VRAM 内容；+31 GiB（孔径外）读 non-ff=aliasing/abort 数据——
  **内容采样非解码判据**，权威孔径=config control 0xbc0 读回。ssdiag 已改
  （verdict 降级 informational + zone 标注 inside/beyond）。
- **板阈值修正**：512M/1G 运行时改锁后 UAC 仍致死（早前轮），但**引导期分配**
  512M/1G 稳定——阈值属于运行时态，交付态（引导期分配）无此限制。

## 轮十四（同日）：GOP 重连消融判决——**永久除名**（污染枚举实锤）

ablation 轮（成功配方 + 仅加重连）：**Code 12**，且案发现场完整：
- GPU 仅分到 IO 0xE000-0xE07F，**全部 memory BAR 未放置**；
- 资源树：PCIe 根复合体 0x2000000000-0x2FFFFFFFFF（64G 池）内，
  **Root Port #17（8086:A167，00:1b.0）持有 0x2022100000-0x2FDFFFFFFF（~57.7G）
  桥窗口**——而 A167 **下游 0 个设备**（owner 设备管理器按连接视图实拍）。
- 机制链：pair 重锁后 GOP 重连 → 设备活渲染 → 枚举触发全树重平衡 →
  pci.sys 先给空端口 A167 划走 Above-4G 尾部 57.7G → 剩余孔洞 2.1G 放不下
  GPU 的 32G（32G 对齐）→ 整卡放置失败。正常 boot（暗交棒）里设备安静，
  最大 BAR 优先放置：GPU 32G 先落 0x2000000000，A167 拿尾部——无冲突。
- **判决：GOP 重连从配方永久除名**（触发失败重平衡的完整因果链闭合）；
  盘已恢复已证配方（10 + SBR，无 gop marker），下次冷启动预期 32G 回归
  （确认后消融闭环）。
- 配套技术沉淀：WDDM CPU Host Aperture（DXGK_CPUHOSTAPERTURE/
  DxgkDdiMapCpuHostAperture，微软正式接口）= "2MB used" 窗口重指向的官方
  机制；NVML BAR1 语义同源。计算负载不受窗口模式影响（实测）。

## 轮二十一（同日）：模式无关性补验——GSP 态重连轮 Code 12，pci.sys 层结论跨模式成立

10/7 + GOP 重连 + GSP 态（首次 GSP 列重平衡实验）：**Code 12，资源分配失败**——
与 legacy 态同款（轮十四）。确认：**重平衡/A167 抢窗/预算拒绝全是 pci.sys 层行为，
与驱动模式无关**（GSP-RM 在枚举期不在场）。模式无关清单更新：EFI 写入侧 ✓、
pci.sys 仲裁层 ✓、重平衡污染 ✓。**GSP 专属剩余疑问收窄为**：Code 43 族
（GSP-RM tamper 判据）与 select 上限族在 GSP 态的接受域。
marker 改名：`\tu10x-no-reconnect.txt` → `\tx-no-reconnect.txt`（语义从未
die-specific；旧名不再识别）。

## 轮二十（2026-11-24 深夜）：合并交付达成——SS 解锁 + BAR1 32G 同 boot

环境勘误先行：多轮测试的驱动模式被"卸载设备清注册表键"搅动（EnableGpuFirmware
缺失=legacy 态），部分判读混了 GSP/legacy 两列；四边界中 pci.sys 层（advertise
预算、A167 尸体、重平衡）与驱动模式无关（结论保持），GSP-RM 边界（Code 43 族）
已按模式分列重验中。

**合并流程首战全绿**（`\tx-rebar.txt`=11/9 + `tx-rebar-then-tx.txt` +
`tx-sbr-gpu.txt` + `tu10x-no-reconnect.txt`，build 95d0c91e）：
rebar claim+SBR 窗口 pair 落地 → claim 释放 → 落穿 → V67 事务完整链
（**事务侧 SBR 跳过**——首战曾暴露第二发 SBR 把 ReBAR config 重锁存回默认、
BAR 交棒即死的 bug：bookkeeping BAR1 MISMATCH 0xc0000000 vs 0x80000000 铁证；
修复=\tx-rebar-then-tx.txt 在场时 in-transaction SBR skipped，7084103）→
SS0/SS1 写入 → no-reconnect → 暗交棒。
**Windows 终态：VERDICT UNLOCKED + CANARY intact + BAR1 32768 MiB (idx15)**
——SS 解锁与 32G BAR1 同 boot 双收益，交付形态完整。

**新发现（legacy 模式轮，待 GSP 复验）**：
- 事件查看器在解锁+BAR legacy 轮出现 `UCodeReset TDR` + `Variable String too
  Large` + `GPU recovery action changed from 0x0 to 0x1 (PF FLR)`——**TDR 风暴
  后卡进系统时仍是 unlocked** → "Turing FEAT PLM 不耐受 FLR"的保守假设被动摇：
  AON 域可能实测耐受 TDR 级 PF FLR（若 FLR 真发生）。待 GSP 态复验+受控 FLR
  实验定谳；
- SBR 角色定版：**rebar 专用配套**（pair 前置），与 SS 解锁永久解耦。

## 轮十九（同日）：A167 替罪羊假设否决——需求窗才是本体，64G 池是硬墙

禁用 A167（清掉 57.7G 残留窗假说）后重测：
- **11/10（advertise 64G）仍 Code 12**——此次资源树只剩 PCIe 根复合体独占
  全部 64G 大量内存（无 A167 窗口分走任何量）→ **64G advertise 的需求窗
  = 64G 对齐 = 恰好=池容量 → 必然放不下**（任何设备/桥都要占池内空间）；
- **11/9（advertise 32G）解锁成功**——32G 窗在 64G 池内放置成功。

**预算模型终判**：A167 的 57.7G 窗是失败重平衡的**结果**（尸体）而非原因
（placement 需求窗=advertised 最大档对齐值，与桥窗口无关）；**真正的墙=
Above-4G 池总容量本身**——64G advertise 需要 64G 对齐窗=整个池，物理不可能。
**advertise 上限（本机）= 池容量的一半 = 32G** 是对齐+共存需求的自然结果，
不是任意值。禁用 A167 不改变任何边界（尸体无害性再次确认）。

## 轮十八（同日）：安全域四边界定版（owner 压缩判据，全数据矩阵兑现）

**select（目标）**：
- **上限与固件+显存相关**：本机（2070/固件态）≥4096M（idx12）→ Code 43
  （12/9 的 43 归入此族：非放置失败，就是 select 上限族——4G 恰过线）；
- **下限=不能与出厂最大值一致**：select=8（256M 厂值）→ Code 43 无条件
  （8/7、8/9、8/4 三发全 43；"select 离厂域"=tamper 判据的精确形状）。
  **2026-12-13 #335 追加**：reporter 的 `8/7`、`8/8`、`8/9` 三发也全是
  Code 43（`8/8` = 16G 广告，补上 8G/16G/32G 三点）；与本机完全同形。
  精确判据不是“解锁后不能用 stock select”，而是 **`select=8` +
  `advertise` 超出厂域（field>2）**；反例 `8/2`（stock select + 厂域内
  广告）可活，证明解锁事务本身不禁止 stock 尺寸。

**advertise（field）**：
- **上限与 Windows pci 相关**：本机=32GB（idx15）——advertise 超过（field≥10）
  → pci 分配损坏 + Code 12（A167 57.7G 残留窗同位复现=确定性失败中间态）；
- **下限已测（8/2 活）**：advertise 压回厂域（field 2=256M 上限）时 select=8
  **可活**——tamper 判据精化为单行：**死条件 = advertise 超出厂域而 select 停在
  厂值**（8/7、8/9、8/4 全是 advertise>厂域 的 8/x；8/2 的 advertise 不超厂值
  =整体呈厂态形状，GSP-RM 视为合法）。原厂值不能接受高于原厂的 advertise。
- **8/2 回退补测：禁用后 CPU 渲染回退正常**——回退判据与 tamper 判据**同构**：
  回退死的条件同样是"advertise 超出厂域"（8/2 厂域内广告 = BasicDisplay 认得
  这个设备）。两个判据共享同一根因形态：**GSP-RM 和 Windows 显示回退路径都以
  "advertise 是否越出厂域"为合法设备形状的判据**——厂域内怎么写都合法且全部
  系统路径正常；越域则是 tamper（GSP-RM 拒）+ 回退失败（BasicDisplay 不认）
  双杀。

**安全域（本台架）**：select ∈ {9,10,11} × advertise = 9（field 9=32G 上限内）
—— 即 `11/9` 为上限档（2G select/32G advertise=32G 交付）、`9/9` 保守档。
判据意义：GSP-RM 的 tamper 检测=**select 不得回厂值**（单变量，无需组合
自洽性假设）；pci.sys 的拒绝条件=**advertised 对齐需求窗 > Above-4G 池余量**
（select 不参与拒绝，只做预算内建议）。

**#335 reporter 的无解格（2026-12-13）**：他的 BAR1 base 是
`0x4050000000`，父桥窗口从 `0x4050000000` 起。target=8 不 floor，但
`8/7`、`8/8`、`8/9` 都落在上面的 tamper 判据 → Code 43；target≥9
（`9/7`、`10/8`、`11/9`）floor 到 `0x4040000000`/`0x4000000000`，
窗口起点低于父桥起点 → 硬挂死（Caps/Num Lock 死）。所以在他的
base/父桥组合下，**当前 loader 没有可用的 ReBAR+SS 挡位**：
- `8/2` = 合法但 stock 256M，只能解锁、不能扩 BAR；
- target 8 + 超厂域广告 = Code 43；
- target≥9 = floor 出父桥窗口，硬挂死。
唯一 ReBAR 路径是把 BAR1 移到 2G 对齐的高基址（BIOS 隐藏项
`Above 4GB MMIO BIOS assignment`，D#324），或换一个父桥窗口覆盖
floor 的平台；不是再试更多 select 组合。

> **release note 勘误**：v2.2.2-diag.1 的说明里还写着“`8/7` remains a
> legitimate 8G candidate”；#335 的 `8/7` Code 43 与本机 8/7 证据都
> 证伪了这句。`8/7` 不是可用的 8G 挡位，只是不 floor 的 tamper 形态；
> 发布说明应改为“8/7 会 Code 43，8/2 是唯一合法的 stock 形状 but
> no ReBAR”。

## 轮十五（同日）：select 阶梯（暗交棒配方）——预算阈值得出，Code 43=驱动 init 早期拒绝

无 GOP（已证配方）下的 select 阶梯，Windows 侧终态：

| select | 结果 | 判读 |
|---|---|---|
| 10（1G） | **32G BAR1** | Windows 无视 select、按 advertisement 重仲裁 |
| 11（2G） | **32G BAR1** | 同上 |
| 12（4G） | Code 43 黑屏 → RDP 禁用-启用 → GPU 正常 + **BAR1=4G** | 驱动 init 撞到失控态（早期拒绝），重 init 后恢复——**且恢复后尊重了 select=4G** |
| 13（8G） | 同 12 形（RDP 重启处理），外推同 4G | 同上 |

判读：
- **预算阈值在 select 11 与 12 之间（2G 可 / 4G 起初放不下）**——Above-4G 预算
  边界与成功轮"32G 放得下"并观，说明预算竞争是**树内时变**的（其它设备的
  Above-4G 占用决定当轮余量），非固定值；
- **Code 43 = 驱动 init 早期拒绝**，恢复后 select 被尊重（4G 落地）——
  GSP-RM 对"init 期 BAR 几何异动"敏感，二次 init 接受；
- **50HX 谱系对照**：select 尊重只在"设备安静、驱动从未见过失控态"时成立；
  advertisement 主导（10/11 → 32G）vs select 尊重（12 → 4G after rescue）的
  分裂 = 仲裁器在"预算紧张"时退回 select（最小需求优先），"预算充裕"时
  追 advertisement 最大档。
- **配方不变**：select 10/11（32G 交付）；field 9。GOP 重连除名维持。

## 轮十六（同日）：预算规则终判——advertise 也触发整体拒绝，安全上限=field 11

实测（暗交棒配方）：
- **11/9 = 本台架安全上限**（拿到 32G）；
- **advertise 更高（12/13 等）→ Code 12，且 A167 抢窗范围逐位相同**
  （0x2022100000-0x2FDFFFFFFF，~57.7G）。

**规则终判**：
1. **pci.sys 的放置需求 = advertised 最大档的对齐窗**（不是 select）——advertise
   512G → 需求窗 512G 对齐 → 池内必放不下 → 整体拒绝，select 完全救不回来
   （"大广告+小 select"模板死亡，4090 预算紧张平台须配 CYA/CFG payload 链）；
2. **A167 的 57.7G 残留 = arbiter 对同一种失败的可复现中间态**——范围逐位相同
   说明失败重平衡是**确定性算法**（同一输入树 → 同一中间分配 → 同一放弃点），
   连尸体都一致。这也确认了尸体无害性（下次 boot 重仲裁洗掉）；
3. **预算墙定位**：Above-4G 池 64G 中，减去 A167 预留+其它设备+对齐约束后，
   GPU 可得最大对齐窗 = 32G（advertise idx15）。field 11（64G）广告的需求窗
   64G 恰好压线超池 → 拒。
4. **安全配方的最终形态（Z170-A 实测包络）**：`\tx-rebar.txt` = **11/9**（select
   2G/advertise 32G——两值都在安全域内，32G 交付）或保守用 10/9；**任何
   advertise >field 9 在这棵树上即 Code 12**（老板）。现代大预算板 field 13
   广告不受此限（待实卡）。
- 修正前轮推断：12/13 轮的"Code 43→rescue→尊重 select"不是预算紧张的分叉
  规则，而是**advertise 溢出拒绝**的同一族（4G select 能 rescue 落地恰因
  advertise 仍是 field 9=32G、需求窗未溢出）——统一模型：拒绝条件=需求窗
  （advertised 最大档）> 池余量；rescue 后 select 落地=池内重放。

## 轮十七（同日）：禁用回退矩阵 + **危险态持久化警告**——新维度现身

live-GPU write 探针（0.8.13）结果：4 点全 flip lost 但读回 0x00000000（非 ff）——
地址解码（读活、非零池）但写被吞；候选=GSP 自由页 scrubber 微秒级清零 / WDDM
aperture 窗口化。别名判别转交 disable 版——**但 disable 引出全新维度**：

| 配置 | 禁用 GPU 后显示回退 | RDP |
|---|---|---|
| 厂态 256M | ✅ CPU 渲染回退（framebuffer 仍从 GPU 输出） | — |
| 11/9（32G） | ❌ 黑屏有背光 | ❌ RDP 卡死 |
| 11/7（8G=advertised 上限 idx13） | ❌ 不能渲染（背光同 32G 态） | ✅ 可恢复 |
| 8/7（Code 43 后 256M） | ❌ 不能回退 | ✅ 可恢复 |

（勘误两轮：11/7 实际孔径=8192 MiB（field 编码 v+6）且**同样不能回退**——
只有 RDP 恢复通道活着。）
- **回退判据修正：只有厂态 256M 能回退**——**任何 loader 改写过的态**
  （8G/32G/tamper 残留）全部失去 CPU 渲染回退，差别只在 RDP 恢复通道
  （干净改写态 RDP 活、Code 43 tamper 态 32G 时 RDP 也死）；BasicDisplay
  的回退路径认的是"未经改写的原始 BAR 布局"，不是孔径大小。
- **8/7 反常**：256M 也不能回退 → 除尺寸外，**驱动是否干净释放**是第二维度
  （Code 43 tamper 半释放态同样杀死回退）；
- ⚠️ **危险态持久化（最高危发现）**：Windows 会记住"BAR 已放大+设备被禁用"
  的组合——**下次引导 PnP 重放该组合直接内核态锁死**。BAR1 大窗机器上禁用
  GPU = 埋雷，重启即炸。处置纪律：**32G BAR1 机器永不禁用 GPU**（要禁先恢复
  256M/断电冷启洗 config）。
- write 探针中止：disable 判别通道被回退失败封锁（32G 态禁用即黑屏），实验
  以"地址解码确认（读活非 ff 池）+ 写路径被管（scrubber/窗口化候选）"封卷；
  别名终审留给 Linux 侧（/proc/iomem + 独立写判据）。

## 轮十三（同日）：复现性考古收口——所有失败 boot 归因完毕，配方确定性复现 ×2

A 轮（原始行为二进制重建 + select idx10 + SBR + 冷启动）**32G 逐位复现**
（0x2000000000-0x27FFFFFFF，与首战同地址同尺寸；设备管理器"大量内存范围"在案）。
**Code 12 风暴全归因**（每个失败 boot 都有了名字）：无 SBR 轮=硬死（XVE reset-gated）；
PciIo config 轮=UNSUPPORTED fail-closed；风暴轮 Code 12=固件资源表漂移（干净引导
自愈）+ 大 select 撞 Above-4G 预算；9/8=control tamper 判据（Code 43）。
**新发现的分裂（待下次验证）**：一次孤立 build（GOP 重连代码**从未提交**——编辑
只在工作树、后被 checkout 抹掉，教训入档）在 9/9 轮暴露"select 尊重"行为
（选 512M 给 512M），而暗交棒 build 同参数语义下 Windows 按 advertisement 重仲裁
（选 1G 给 32G）——重连态可能抑制 pci.sys 向上重仲裁。**交付配方=暗交棒 build
（973eb3f3/后续同源）+ select idx10 + SBR**，32G 确定性复现 ×2。

## 轮十一（同日）：SBR 必要性消融——**SBR 硬必要**，无 SBR 轮死于首次 XVE 读

A/B 单变量（同参数 10/9，仅去 SBR）：`REBAR: BEGIN` 后 4ms 内硬死（单核吃满），
**pre-write 读行未及打印** = 死在首次 XVE 读。与 rung-1（有 SBR）逐字同位置对照：
- 有 SBR：0x88610 pre-write 读 = **0x00000000**（SBR 洗净后的复位默认）→ 可写；
- 无 SBR：首次读即死 → XVE 页在**非复位域**下不可达。
**机制定读**：XVE 页时钟/电源域由复位门控——只有 SBR 之后才可达；owner 观感
"GO 没断联"实为死后残留：单核吃满=MMIO 读挂总线、console 画屏冻结在旧帧，
GOP 协议实例其实已 Disconnect（日志 `protocols 6 -> 4` 在案），扫描引擎按最后
配置继续扫旧帧——顺序没错，缺的是 SBR 这个前置条件。
**配方定型（SBR 为硬前置，不可拆）**：`\tx-rebar.txt`（sel/adv）+ `\tx-sbr-gpu.txt`
成套使用。**（2026-11-25 更新）**：SBR 已内建进所有 rebar 臂，`tx-sbr-gpu.txt` 退役——下文配方中的该 marker 不必再放，放了也无效果（零探测，惰性）。待办清零后剩一个免费优化观察项：某轮若有兴趣可试"SBR 后再读 0x88610
的值域分布"以确认 0x00000000 是复位默认（rung-1 已有一次读数支持）。

## 兼容性问题总结（owner 口述版，2026-11-24 收口）

**EFI 阶段（loader 内）**：
1. **写 BAR pair 前必须：断开占用 BAR0 的 GOP + 执行一次 SBR**——否则 EFI 硬死锁
   （CAD 无效，reset 键可能失效）。firmware-bound 态 + 未复位的 XVE 页=雷区
   （11-22 教训 + SBR 消融双证）。
2. **pair 之后可以继续跑 SS0/SS1 解锁事务**（V67 链完整兼容，事务侧跳过 SBR），
   但**不能 GOP 重连**——重连=活渲染进枚举 → pci 分配 bug（A167 抢窗）→
   Code 12（BAR 分配失败）。此时（纯 Code 12 形态）**CPU 渲染回退可用**——
   与下面的禁用态回退死不同（不同阶段的两种回退行为）。

**进系统后（Windows 侧）**：
3. **非原厂 256M 的大 BAR 态下**：BAR ≥ 显存大小（8G/32G）时，**禁用独显后
   无法回退 CPU 渲染**（黑屏）；其他改写态（BAR < 显存，如 1G）可以 RDP 进去
   禁用-启用救回。
4. **最危险组合（内核态死锁）**：EFI 期无 GOP 的卡（暗交棒形态）解锁 BAR 进
   Windows，**且设备被标记为禁用** → Windows 内核态死锁直接炸死。且该状态
   被记忆——下次引导重放同组合同样炸。**纪律：大 BAR 态永不禁用 GPU。**

## 休眠重启解锁态矩阵（2026-11-25 owner 五点 + 2026-12-10/12 回填）

**实验空间（owner 修正）**：不是 2×2，是 **3×4**——两个独立阶段的解锁态各成轴：

- **行 = 休眠（S4）前的 locked-in 态**：冻结进休眠镜像的 GPU 态，由休眠前最后
  一次 loader boot 的操作决定（单 SS / 单 rebar / SS+rebar 双解锁；每次均为
  loader 完整执行、读回全绿后交棒，无"半次操作"形态）；
- **列 = 休眠重启后那次 boot 的 loader 操作**：不解锁（空盘）/ 单 SS / 单
  rebar / SS+rebar（另有 ±GOP 重连的第三亚轴，见已测格标注）。

| 休眠前 \ 恢复 boot | 不解锁 | 单 SS | 单 rebar | SS+rebar |
|---|---|---|---|---|
| **零解锁（stock，矩阵外负控）** | **活（基线）** | **活（基线）** | **死（16:30 日志，实际 pair-only）** | **待重跑（原负控 typo，SS 未执行）** |
| **单 SS** | **已测（=基线）**：正常进系统可用 | **活（dark，2026-12-12 基线）**；旧 +重连亚轴：转圈完黑屏（无 TDR）→ TDR 风暴等同时长后自动重启（Kernel-Power 41） | **已测（16:50 pair-only）：死** | 空白 |
| **单 rebar** | **10/9 死（06:07:53 纯 read）；11/9 活且保 BAR（owner 旧观测）** | **已测（16:43 REBAR-READ+SS）：死** | **已测（06:04 / 06:07:24）：活**（pair 10/9） | **已测（rebar-7 03:00，10/9）：活** |
| **SS+rebar** | **已测（05:59:45 纯 read）：死** | 空白 | **下一格（关键）** | **10/9 正常态活（rebar-7 03:00/03:04，n=2）；WSL/GPU-PV 后死（n=1）；旧冷启动 32G 态死（n≈3）** |

**已测格详注**（原始五点中的"基线"在严格分解下 = (单SS, 不解锁) 格）：

1. (单SS → 不解锁)：正常可用 = **SS 解锁态冻结过休眠兼容**——resume 对
   unlocked-FEAT 不容忍的假设否证。
2. (单SS → 单SS)：**dark 交棒 = 活**（2026-12-12 业主修正；这是 ReBAR 之前的
   常用基线）。旧 +重连形态 = 转圈完黑屏无 TDR → TDR 风暴等同时长后自动重启；
   **重连亚轴才是那一格的死因，不能记到 SS 重放头上**。
2b. **stock 行（2026-12-12）**：owner 现场给的是
   (stock→不解锁)=活、(stock→单SS)=活、(stock→单ReBAR)=未测、
   (stock→SS+rebar)=死。**但 16:30 两份负控日志的回读显示实际是
   pair-only**：`\tx.ini` 第 9 行 `rebar_than_tx` 拼写错误，loader
   打印 `INI-WARNING ... ignored`，无 `TX: BEGIN`，`HANDOFF-OUT ...
   unlock=false`、`plm=0xffffff8f`。因此本次有效读数应记
   **(stock→单ReBAR)=死**；**(stock→SS+rebar) 仍未测**，需修正拼写
   后重跑。详见
   [tu106-s4-stock-rebar-1212](../tu106-s4-stock-rebar-1212/README.md)。
2c. **(单SS→单rebar)=死**（16:50）：休眠态是 stock 256M，恢复只写
   pair（10/9，无 TX，`unlock=false`）→ 硬件变 1G/32G，PnP 仍 256M，
   登录挂死；同 pair-only 操作 cold boot 活。与 (stock→单ReBAR)=死
   同构：**从 non-ReBAR 休眠态跨到 ReBAR 形状就死**。详见
   [tu106-s4-ss-to-rebar-1212](../tu106-s4-ss-to-rebar-1212/README.md)。
3/4. **(SS+rebar → SS+rebar) 是条件格，不是必死格**：
   - 2026-11-25 / 12-10 的旧轮（冷启动 32G 冻结态）±重连硬挂死，
     Kernel-Power 41，reset 键失效；
   - 2026-12-13 rebar-7（10/9，正常态）连续两次 **活**
     （03:00 / 03:04，`unlock=true`）；
   - 同轮打开 WSL/GPU-PV 后一次 **死**（n=1，硬挂死，无 dump）。
   旧“必死”结论作废；至少还有 BAR1 几何、休眠态来源、GPU-PV 三个轴。

### 历史回填对账（2026-11-25 → 2026-12-12）

| 时点 | 基础 12 格已填 | 当时新增/修正 | 关键结论 |
|---|---|---|---|
| 2026-11-25（owner 五点） | **3/12**（若把 ±重连亚轴算独立点，提交口径 4/12） | 单SS→不解锁；单SS→单SS+重连；SS+rebar→SS+rebar dark/+重连 | 当时判“rebar 是唯一致死变量”；空白①未做 |
| 2026-12-10（10/9 轮） | 3/12 | SS+rebar(10/9)→SS+rebar 再死（n≈3） | 死亡与 select 10/11 无关；空白①仍未做 |
| 2026-12-12（本轮） | **8/12**（变体口径另计） + 矩阵外 stock 行 | 单rebar→不解锁死；单rebar→单SS死；单rebar→单rebar活；单SS→单rebar死；SS+rebar→不解锁死；单SS→单SS dark 活；stock→不解锁/单SS 活；stock→单ReBAR 死（16:30 实际 pair-only）；stock→SS+rebar 待重跑（typo） | 匹配形状的重放活（SS→SS、ReBAR→ReBAR），跨形状改 BAR 即死（ReBAR→SS、SS→ReBAR、stock→ReBAR）；SS 不能替代 pair 恢复 32G |
| 2026-12-13（rebar-7） | **9/12**（变体口径另计） | 单rebar→SS+rebar活；SS+rebar→SS+rebar 正常态活×2、WSL/GPU-PV 后死×1；11/9 单rebar→不解锁活（owner 旧观测） | **旧“SS+rebar→SS+rebar 必死”被推翻**；至少三个轴：EFI 瞬态/Windows live 几何（10/9 vs 11/9）、休眠态来源、GPU-PV/WSL |

本轮之后剩余 3 个基础空格：单SS→SS+rebar、SS+rebar→单SS、
SS+rebar→单rebar。其中 (SS+rebar→单rebar) 是 workaround 判据，优先。

**状态形状模型（2026-12-13 修正）**：**匹配形状的重放活**
（单SS→单SS、单rebar→单rebar）；**跨形状改 BAR1 即死**
（单rebar→单SS、单SS→单rebar、stock→单rebar）。S4 resume 不重新
枚举 BAR 资源；恢复 boot 的操作必须保持 hibernated PnP 的 BAR1
形状。

但 rebar-7 证明“形状”不能只看 unlock 开/关：`SS+rebar→SS+rebar`
在 10/9 正常态连续两次活，旧轮冷启动建立的 SS+rebar 态却死；说明
还要看 **休眠态来源**（resume 建立 vs 冷启动建立）、**休眠前 saved
ReBAR 状态**（`0x88610/0x88bbc/0x88bc0`）和 **GPU-PV/WSL**。

> **2026-12-13 owner 复核**：双解锁态（10/9）在 Windows 里的 live
> BAR1 报告为 **32G@`0x2000000000`（size_idx 15）**；loader 的
> `1G@0xc0000000` 只是 EFI 瞬态。当前输出取自 WSL 挂死后的 cold
> boot；成功 S4 resume 后的即时读数仍需补。若 resume 后也是 32G，
> 则成功和旧死格的最终孔径相同，不能再用“成功=1G、失败=32G”的
> 最终几何二分；若 resume 后仍是 1G，则一致性模型保留。旧
> “SS+rebar→SS+rebar 必死”作废，改为条件格。

- **(单rebar→不解锁)**：**10/9 = 死**（06:07:53 纯 read）；
  **11/9 = 活且保 BAR**（owner 旧观测，n=1）。该格**依赖 select/
  几何**，不能把 10/9 的死外推到 11/9。
- **(单rebar→SS+rebar) = 活**（rebar-7 03:00，10/9）：单 ReBAR
  休眠后恢复 boot 同时写 pair+SS，`unlock=true`、登录成功。
- (SS+rebar→不解锁)=死：没有 pair，32G 未恢复；不能证明 SS 单独致死。
- **(单rebar→单SS)=死**（16:43）：单 ReBAR 冻结态恢复时只跑 SS（pair
  零写，pre-write stock 256M），登录挂死；同 SS-only 操作 cold boot 活。
  **SS 不能替代 pair 恢复 ReBAR 冻结态的 32G。** 详见
  [tu106-s4-rebar-to-ss-1212](../tu106-s4-rebar-to-ss-1212/README.md)。
- **(stock→单ReBAR)=死**（2026-12-12 16:30 日志，实际 pair-only）：
  冻结态非必要；**resume boot 的 ReBAR 状态切换本身足以从 stock 挂死**。
  这条支持“stock PnP 256M vs loader EFI 瞬态 1G、随后 Windows 恢复
  32G”的过渡不一致分支；不是最终孔径差（最终仍应是 32G）。
- **(stock→SS+rebar) 待重跑**：16:30 的“负控”因 `rebar_than_tx` typo
  没有执行 SS，不能记成 SS+rebar 死格。
- stock 单轴已分离：**(stock→单SS)=活**（owner），**(stock→单ReBAR)=死**
  （16:30 pair-only 日志）。所以“resume 时只切换 ReBAR 状态”本身足以致死；
  组合特异与否不靠 stock 行，靠 (SS+rebar→单rebar) workaround 判。
- (SS+rebar→单rebar) 是 workaround 直接判据。

**与旧观察不矛盾**：此前"32G 过休眠存活"（bar1-scan 轮）证的是**配置寄存器
值**随镜像恢复，不是**恢复后驱动用大 BAR 工作**的能力。

**取证局限**：事件查看器唯一信号 = Kernel-Power 41 强制重启（无 TDR、无
bugcheck 细节）；复测时值得看 41 事件 XML 的 BugcheckCode（带值 = crash
dump 路径而非纯挂死）。挂死期只能靠转圈时长与硬盘灯定位。

**当前操作边界（2026-12-13 修正）**：旧“SS+rebar 同 boot 必死”
作废——10/9 正常态连续两次活（rebar-7），WSL/GPU-PV 后一次死
（n=1）。仍成立的是：**跨形状改 BAR1 即死**（stock/单SS → 单rebar、
单rebar → 单SS）；**10/9 与 11/9 不能混矩阵**（单rebar→不解锁：
10/9 死、11/9 活且保 BAR）；**GPU-PV/WSL 是第三轴**。S4 恢复仍应
尽量保持 hibernated BAR1 几何，但“SS+rebar 一致”不是充分条件。
workaround 待 (SS+rebar → 单rebar) 裁决；loader 的 warm/resume 门
（PMCSR 非 D0）在本机未触发（S4 恢复入口读 D0），不能作为唯一护栏。

**2026-12-10 增补（`10/9` 轮）**：冷启动 `10/9` 双解锁绿（pair 读回 OK、
无 floor、Windows 32G）；同一冻结态 S4 恢复再次硬挂死——select=10 与
11/9 同死（n≈3）→ 当时判“死亡与 select 数值无关”。**2026-12-13 修正**：
该结论只适用于旧“冷启动 32G 冻结态 + SS+rebar 同 boot”格；rebar-7
与 11/9 旧观测显示 **(单rebar→不解锁) 依赖 select**（10/9 死、
11/9 活且保 BAR），不能全局外推。~~仍缺空白①~~ **2026-12-12
已填**：单 rebar 冻结态 → 纯 read 死、→ 单 rebar 活；SS+rebar 冻结态 →
纯 read 也死。代码侧事实（2026-12-10 晚核正）：事务的 PM 预检
`pm_preflight` 在 warm 入口只打印 `PM: WARM ENTRY`，随后**强制 D0 并
继续**（只有 D0 请求不落实才返回 `EWarm`）——所以 resume boot 上事务不因
warm 自动退出，而 rebar arm 又在事务之前。已落地修法：rebar pair arm 前
**只读** PM 能力 + PMCSR，非 D0 即 `REBAR: REFUSED ... state=Dx` 且 pair
零写（`rebar_then_tx` 时事务照旧走它自己的 D0 逻辑）。**本机 S4 恢复
入口 PMCSR 实测读 D0，门未触发**（06:04/06:07 日志无 `REFUSED`），
PMCSR 不能作为本机 resume 判据；需要状态型判据（例如 pre-write BAR1/
SS 是否已是 hibernated 值）。证据
[tu106-rebar-10-9-dual-1210](../tu106-rebar-10-9-dual-1210/README.md)、
[tu106-s4-hang-static](../tu106-s4-hang-static/README.md)。
