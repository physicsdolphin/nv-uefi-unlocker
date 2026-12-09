# v2.2.0 —— v2.1.11 → v2.2.0 全量更新清单（509 提交；rc1-rc10 转正）

**本版 = 上一 stable v2.1.11（2026-11-08）之后的一切**：十个 pre-release（rc1-rc10）全量 + 台架季增量。509 条提交的组件分布：loader 80 / falcgen 58 / ssdiag 57 / maker+release 43 / docs 341（其中 evidence 141）/ sim 24 / txini 10 / assets 6 / bench 4。资产：`BOOTX64.EFI.2.2.0`（TX 事务版）、`BOOTX64.EFI.readonly.2.2.0`（只读负控版）、`nv-uefi-unlocker-v2.2.0.zip`（maker 全家桶，**不含 ssdiag**——杀软误报隔离政策）、`ssdiag-x86_64-windows-0.8.21.exe`、`falcgen-x86_64-windows-0.3.1.exe` + `falcgen-x86_64-linux-0.3.1`。校验和以 `SHA256SUMS.2.2.0` 为准。English full text below the Chinese section.

---

## 一、loader（BOOTX64.EFI）：2.1.11 → 2.2.0 逐版清单

### rc1/rc2 —— 两条全自动 fallback：FWSEC 级 + booter 级（针对不同流水级的机器特异性失效）
- **FWSEC 级（FWSEC-FALLBACK，[#89](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/89)/[#275](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/275)；rc5 并入自动族）**：失效发生在链最早的一级——FWSEC 点火（GSP 上建立 WPR2 的第一阶段）。触发指纹 = WPR2-never + 空窗残影 `0x1ffffe00/0` + `CPUCTL=0` + EXCI 低 16 位 `0x3ff`，含义 = **该机的 GSP Falcon FBIF→sysmem 孔径不送达**；动作 = 免 marker 单次函数级 FLR + BME 重臂 + **改走 VRAM staging** 重点火 FWSEC。
- **booter 级（STAGING-FALLBACK，[#74](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/74)/[#156](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/156)/[#191](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/191)）**：失效发生在后面的 booter 装载级——SEC2 从 ≥4GiB HIGH 带读宿主 DMA 的 WPR meta。触发 = 死于 `0x89`（第二次 magic 比对失败）且宿主侧 meta magic 完好 = **写已落盘、读未送达**（够不着的 HIGH 暂存带）；动作 = 单次**函数级 FLR + FWSEC 重点火 + 改走 LOW 带**重暂存再点火——rc2 修复重试载具：朴素的同轮 LOW 重试被 1e93 现场证伪（首轮 booter 跑完后引擎复位交不还 FBIF 写面，确定性 EIO），正确载具必须先 FLR 冷引擎。`0x91`（反向 sub-4GB 读锁，#16）与宿主 magic 损坏不触发；触发点上 PLM 从未开、零 payload 写，FLR 无状态可毁。
- 两条梯共性：**单次重试、无循环**，重试再败走原失败路径；手动 marker 三件套 2026-11-25 退役（自动梯覆盖全部失败类）。

### rc3 —— #146 交棒诊断
- **winload 静态 1024 项描述符池定谳**：交接内存映射 >950 描述符即硬 WARNING（0xc000009a 的真因），per-type 描述符直方图；#146 首个解决数据点（1047 死 → 668 开机）与 FFc→FHc BIOS 轮收口。
- #99 交棒重锁修复；GOP 顺序默认开；maker 一键安装。

### rc4 —— 诊断交棒与 Turing 定谳
- `\tx-no-flr.txt`：marker 门控 FLR 跳过交棒（#242 消融载具）。**三系语义定谳**：20 系**必须不 FLR**——Turing FEAT PLM 不活过 FLR（FLR 后回锁 0xffffff8f，13th fire 实证），loader 的 Turing 车道无条件跳过 FLR（booter sanitize 0xdead5ec2 收尾 = cmp50hx 链形）；30 系**必须 FLR**——B7 定谳 no-FLR 架构性不可达（已发射的 heavy-secure SEC2 只能被 FLR 或断电停止）；40 系**均可**——不 FLR 时 Windows 驱动 init 会自行 FLR 该 function 把卡救回（#99 field record：AON 解锁活过那次驱动发起的 FLR）。
- stop-on-failure 安全附加件（后随 rc8 大扫除退役）；Turing 传统模式四象限定谳（非 GSP 路径两态全灭）。

### rc5 —— 交接盲区观测三件套
- agitate-only 零写控制、EBS watch（wrapper/checkpoints/selftest）、CHAIN-BOUNDARY 日志行——#239 把 TB 挂死钉在 late-EBS fanout。

### rc6 —— 死槽复活全家桶
- **PORT-DIAG**（枚举期无条件端口诊断）、**SLOT-REVIVE** 死槽复活阶梯（父口路径匹配 + 总线恢复杠杆；DLLLA=LnkSta bit14、64 位 BAR 类型在 bits[2:1] 两个现场修复）、**FORCE-SBR**（悖论端口强拆）、纪律窗口 **GPU-SBR** + GetBarAttributes 簿记恢复。

### rc7 —— #276 重编号族修复
- 路径化父口匹配 + 总线路由恢复杠杆；#278 在**原 BIOS** 上端到端修复，家族分裂为两类。#239 agitate 判决归档（挂死在 loader 手术，不在解锁）。

### rc8 —— \tx.ini 聚合配置 + 19 死臂退役 + Turing rebar
- **txini 新 crate**：`\tx.ini` 聚合配置层（marker 全兼容；同臂 ini+marker 双设 = 拒绝引导 INI-REFUSED；解析/取值错误拒跑；台架/消融旋钮保持 marker-only）。规格见 docs/tx-ini.md。
- **19 个零效果死臂连根退役**（legacy 递归重连三 marker、stop-on-failure、keep-assets、staging 三件套并入自动梯、meta-in-vram、sec2-c-load、sec-base/bootvec-sec、no-bridge-master、pre-flr-on、accept-warm-wpr2/require-d0、sbr-gpu→SBR 内建、gop-reorder/free-assets）——owner 审查三轮（#296）。
- `reconnect` 键改 on/off，rebar 感知默认；`tu10x-no-reconnect` 改名 `tx-no-reconnect`。
- maker：tx.ini 默认生成 + 三向输出问句 + 双向冲突清扫 + `--legacy-markers`；zip 布局修正（只发嵌套 `EFI/BOOT/BOOTX64.EFI`，#142 收尾）。
- falcgen 0.2.0 首次随版发布（FUC4 变体）；ssdiag 0.8.14。

### rc9/rc10 —— D#297 判别轮消融
- `agitate_stage` 五级零写手术消融阶梯（rc9 重建 claim-first 臂 + 断连引用计数清单 + banner 版本自报修复）。
- 链路期三开关：`no-early-reconnect` / `no-input-settle` / `no-chain-dumps`（v2.1.5 从未跑过的两个术前动作 + 完成读 dump 的 kill switch）。

### rc10 → 2.2.0（台架季增量）
- **失败面双修复**（a87e613）：①宪法 §9.5 补全——booter-wait HALT 轮询超时沿 `?` 直传绕过恢复块，两个 fire 分支补 restore-on-propagate；②失败路径 native-GOP 重建——失败 unwind（紧急 FLR 之后）此前静默跳过重建块，现在补跑同款 `gop_native::recover`（reconnect=off 臂最优先；重建内部失败即原样交棒 bootmgfw）。这是 CSM 类失败 boot 的唯一安全恢复（generic ConnectController 在 CSM 挂死，#107），也是"暗交棒后内屏亮度锁 100%"类（G614JV 实测）的修复路径。EBUSY 拒绝路径保持暗交棒（刻意）。诚实边界：两项都在失败路径，成功 boot 代码路径不相交（行为零变化）；失败 boot silicon A/B 待 G614JV 下一轮。
- **small-WPR 成为 Turing 默认**（960 KiB heap，[Cyridd cmpunlocker](https://github.com/Cyridd/cmpunlocker) 40HX CPU-RM 配方——原始资料；与它的差距考察 = [docs/turing-cpu-rm-gsp-off-2026-11-30.md](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/turing-cpu-rm-gsp-off-2026-11-30.md)；attempt7/8 两驱动栈实机接受）。**理论上 Turing 不再需要强制 GSP 模式**：此前 "legacy 初始化 TDR/Code 43" 的实测矩阵全部产生于大 WPR 几何——拒绝是**大堆放置**的经验现象，与门形态无关；小 WPR 下 legacy（`EnableGpuFirmware=0`）与 GSP-ON 两种驱动栈都一次接受解锁终态。**我们的发现：13 写 + 小 WPR 全绿——驱动不会因 PLM 门状态拒绝卡**（attempt11 doors-13 门砸链：三个门写全落 + 交棒照收，门形态推论第二枚实钉）。`wpr = big` 保留 TU11x 判别/回归对照。
- native-GOP 重建目标从未拥有 console 子设备时跳过（#261，无害空试降噪）。
- diag feature profile：手术 + 观测者编入，payload 编译期排除（#279）。
- PR #161（社区）：SAMPLE 身份门 + STOP 选择旋钮 + BridgeMaster 修复（STOP 随 rc8 大扫除退役，身份门保留）。

## 二、rebar 转正（rc8 引入 → 本版转正，[D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293)）

**Turing rebar + 解锁一枪双雕 boot 转正为受支持特性**（免 BIOS 改、每次引导重放、无常驻 DXE；公告与实测 [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293)）。

- **机制**：`rebar = <target>/<advertise>`（恒斜杠形，0=该侧不写）在 claim+SBR 窗口内经 XVE 镜像写 0x610（advertise）+ 0xBC0（select）——NV_30_DXE 模板移植，地址同一性实证（config 0x610 == BAR0 0x88610）；ECAM 直写备选路由（RSDP→XSDT→MCFG）。**SBR 内建**所有 rebar 臂（XVE 页 reset-gated，无 SBR = 硬死锁，实测）。TU106 台架全链：**SS 解锁 + BAR1 32G 同 boot 双收益**（VERDICT UNLOCKED + canary intact + 32G live）。
- **21 轮台架的机制知识**（归档于 [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293) + evidence）：四边界安全域（select ≥4096M Code 43 / select ≠ 厂值 256M / advertise ≤32G / advertise 越域 = 分配腐坏）；Code 12 因果链闭合（根口 A167 57.7G 残窗假阳性排除，预算规则 = placement demand 跟 advertise 走）；CPU-render fallback 判据 = "原厂未改 BAR 布局"（仅厂值 256M 保留）；GSP 模式与 legacy 同 Code 12 族；rebar_then_tx 合并交付路径（第二次 SBR 会把写好的对重锁回去——实测教训）。
- **休眠（S4）如实注明**：维护者自己的台架（ASUS Z170-A + QTJ1 + 2070，主板原生不支持 rebar）上测得 rebar 态 S4 恢复挂死（Kernel-Power 41，n≈2 100%）；**社区实证（D#293，OmoriRay：RTX 2080 Ti / Z790M / Win11 26200 / 621.40 / GSP 620.73.04，rc8）双解锁 → S4 → 唤醒回桌面成功**，含最严格的格子（休眠前双解锁 → 恢复启动再次双解锁，EFI 日志 unlock=true + canary=intact）。两侧对照后，挂死倾向为该台架特有边缘情况（嫌疑变量：原生不支持 rebar 的老平台 + 改装 CPU），非 rebar 特性本身——持续观察，新样本欢迎报到 [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293)。
- **四族覆盖面**：代码全开（无族门控，MMIO/ECAM 双路由）；实证 = TU106；寄存器面四族在位（0x88bbc 冷读：TU106/GA106/AD106 多机/AD107）；GA/AD 写侧零轮次（30/40 系有官方 ReBAR，该对 = 标准 capability 控制面，预判兼容性不差于 Turing，未经硅证前按未验证对待）。AD10x 超表值尺寸（4090 64G 类）不走此路——CYA/CFG 内部解码必须 SEC2 载荷（falcgen `--gate bar1`）。

## 三、falcgen 0.1.0 → 0.3.1（payload 生成器，rc8 首次随版）

> **这是一台"写链进、payload 出"的全自动攻击面生成器。** 输入一行任意 `地址=值` 写链，输出可直接点火的 64000 字节 boot 载荷——帧文法、gadget 地址、canary 纪律、逐 die 帧预算全部由生成器自动解决，人只写政策。
> **对任何 PL0~3 任意层级可写的目标，理论上都能生成对应 payload**——无论 PLM 门把主机写挡在哪一层：落笔路径是签名固件自己在 heavy-secure 层内经熔丝窗写入，PLM 免疫、任意地址落点（3060 台架八类地址全落实证：0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc）。
> **一次引导攻打大量目标**：20 系单包至 **328 写**、30 系 **59 写**、40 系 **6 写** + 门开后宿主侧补写无限量——一次点火 = 整条链，不用循环多次引导。
> 下面的四系 × 三模式矩阵逐格实跑验证，FIELD 状态逐格如实标注——宣传语背后每一格都有硅证据或如实标注的空格。

- **0.1.0**（项目内 G0-G3）：位置无关 fuc5 解码器（五 die envydis 逐条零分歧）+ gadget 扫描器 + 窄解释器（booter 服务协议端到端解码；sig_size 之谜收口 = stock 签名恰 0x1000）+ synth 帧文法引擎（TU102/GA102/AD102 三金标逐字节复现；TU116 = 首个全第一性原理 die）+ gate 预设（ss/bar1 2^n）+ 逐 die 帧预算机械拒绝 + manifest 侧车 + 操作手册。
- **0.2.0**（rc8）：FUC4 变体（gp102 SEC2 明文 oracle 逐位验证；OQ#20 关闭——Pascal 车道输入就位）。
- **0.3.0**：composite 走链普查；链回放 harness（`--dmem-file/--start-pc/--start-sp`）；**pivot 参数化编译器**（CMP50 stockflow 任意写链，容量 328 = 几何界即硬件界，TU106 硅证）；pivot-cycle 深度仪（tu102/ga102）；**six 直入文法四族**；ga102 base-pivot 59；restore 门（46 写冷值还原）；dive 门（FIELD-FAILED 已挂 deprecated）；`--all-offsets`/`scan --dump` 五 die 穷举普查；`--marker` 结构性守卫；逐 die 预算表。
- **0.3.1**（2026-12-03 增补资产）：**TU11x ss 金标终端修复**——`Geometry::tu11x()` 终端字 0x7E9A→0x7E62（stock 完成块入口），V67 派发逐字节不变，补全 D66/CCB/D27 PRI/service 释放；原 park 尾 c79208ac 读 0x8E18 槽却不释放、解锁绿但 legacy/GSP 全拒（#286/#246/#280），修复版 e33c2c23 replay 绿（6638 步 clean exit 0x7EC6 + 完整释放 IO）、**FIELD-UNPROVEN 待 16 系硅轮**。**tu10x `--gate six` 升级 FIELD-PROVEN**（six-stackpivot：FF38 六写派发 + 完整 pivot 终端含 0xD27，TU106 台架 H2 单变量定谳、Windows GSP 接受）。**sim 缺陷修复**：`detect_lane` 对 TU11x V67 文法自动正确种子（原按 six/four 入口填反 r0/r1 → 飞车），`falcgen sim --family 16 --payload <ss金标>` 无需手动 flag 即忠实复现。

### 四系 payload 模式矩阵（每格命令实跑验证，FIELD 状态逐格标注）

| 系 | 家族 | 传统模式 | recipes 六写 `--gate six` | pivot `--gate pivot` |
|---|---|---|---|---|
| 20 系 | tu102 | **2 写**（b0ec9029 金标） | **6 写 + pivot-terminal 移植，FIELD-PROVEN**（TU106 台架 H2 单变量定谳 2026-12-03：six-stackpivot 六写读回全中 + Windows GSP 接受；`--gate six` 支持 tu10x） | **2..=328 写，FIELD-PROVEN**（TU106 台架解锁） |
| 16 系 | tu11x | **2 写**（e33c2c23 金标，**0x7E62 stock 终端修复 2026-12-03**；原 c79208ac park 尾缺 D27 释放、OS 全拒；replay 绿 / FIELD-UNPROVEN 待硅） | **6 写，replay 全绿 / FIELD-UNPROVEN**（本版新增；台架卡已就位待首秀） | **0：census 四路关闭**（无 mov-sp 载具、无大 imm 单跳、负路全奇步距、正路跨不过非控区） |
| 30 系 | ga102 | **1 写**（2a0aa1f8 金标） | **6 写，FIELD-PROVEN**（GA106 B5：canary 6/6） | **2..=59 写，FIELD-PROVEN**（GA106 B6：depth59 59/59；写 1 结构性固定 PLM flip） |
| 40 系 | ad102 | **恰 4 写**（44c36b2d 金标；AD106 三台硅 + family 粒度） | **6 写，FIELD-PROVEN**（AD107 G614JV 首发三证全中） | **0：五墙终局**（设计四墙 + 硅对齐墙 EXCI=0x00acd59c） |

**PR #95 已关闭（superseded）**：BAR1 能力由 `--gate bar1`（64G = 八卡实证 cf3566d0；其余 2^n 档 UNPROVEN manifest）+ 任意 `--writes` + `--gate six` 同包组合覆盖；loader 零改动（U 盘家族槽文件交换即换载荷）。PR 侧 loader 自动门控退役，轨道 = manifest 前置条件 + 台架身份钉死纪律。

## 四、ssdiag 0.7.1 → 0.8.21

> **ssdiag 与 falcgen 是同一攻击面的两端**：falcgen 在预驱动窗口"写"（payload 合成），ssdiag 在系统内"**到处乱读 + 到处乱写**"——`--target-offset/--value` 任意写（写 + 读回验证）、`--read-offset A/A-B` 任意读，同一批寄存器面即时验证；解锁态的系统内重放（`--reapply`）一条命令完成。
> **机制研究里程碑：我们研究出 `0x88899888` 就能让 Turing 的 FP16（fp32acc）和 FP32 降低回半速**——SS0 八个 4 位字段全开覆盖使能、其中两个字段置半速码（9 = bit3 使能 + rate 1），单值复现出厂限速形态：解锁态的字段级可控性由此实证。
> **在这两条路径上，理论上 Turing 只打开 SS0 就满速**（SS1 与这两条路径无关）。

- **0.7.x 后半**：输出工程化（badf 着色无色台兼容、全行偏移列、多列重构）；G614JV 全字典首采（首个 Ada 全量样）；GB206 TPC CTRL 行；SLPIEX/RAM 布局取证；#237 拆解轮（12-GPC 阵列、Ada RECONFIG/ROP 面、时钟 trim、override 对、PLM 位、GB20x PES 首解）。
- **0.8.0-0.8.3**：VBS 安全 PCI tier 门（ECAM 拒探，0x1EA，#244；SDEV+VBS 依据；缺 VBS 值 fail-closed）；RTD3 policy 行 + `disable-rtd3.ps1`；IFF_RECORD 行域 + MAGIC_D 双位面。
- **0.8.4-0.8.6**：FBPA_TRIM 改名（#237 round5 DEF 窗闭合）；TPC face 语义勘误（五 die 公式验证）；SM_OVR 区扫 + OBJFUSE_248 面 + bank A 重标。
- **0.8.7-0.8.8**：`--fuserows` 物理熔丝行采集（GA106 首采 → 消费 die 守卫 → `--fusebase` 开 Turing；AD107 832 行首采；三代行域闭合）。
- **0.8.9-0.8.11**：`--target-offset/--value` 任意写（写+读回验证，#286 in-vivo 载具）+ `--read-offset A` / `A-B` 区间任意读。
- **0.8.12-0.8.13**：`--bar1-scan`（真实可用 BAR1 实测：config 0xBC0 + 0x610 读回 + 15 偏移饱和边界扫）；`--bar1-scan-write`（活卡写分辨探针，≤16 字节微秒级污染）。
- **0.8.14**：per-pid 驱动提取路径（并发实例竞态修复）。
- **0.8.15-0.8.18**：per-die IFF 域界 + 越域降级；IFF op-grammar 角色标注；GB20x fuse-block PLM-gate 判决（专业卡限定措辞）；IFF 语义 tags。
- **0.8.19**：L2_FBP 前置 walk 使能 LTC_FBP 位（4050L 半 FBP 0xf0 破解）+ OPT_ROP_L2_DEFECTIVE_FBP@0x821220 解码 + ada-trim 两层定谳（_CP 镜像 = OPT∩DEFECTIVE）。
- **0.8.20**：fuserow FF 文法 10 卡/6 die 逐字节验证 + device-id 打包控制。
- **0.8.21**：RIR macro 读默认开（`--no-rir` 退出，无 die 门）+ GA100 Kate map 全字段验证。
- 配套 `diag-unlock.py`：任意写模式、IFF 域界移植、全 FUSE DECODE 移植（FF/IFF 文法、11-bit device-id 控制、GA100 Kate 字段；8 份存档捕获逐字节一致）。

## 五、maker / assets / txini / sim / bench

- **maker**：一键安装（`-InstallTo`）；构建时 marker 菜单；GSP payload 出处记录（gsp-gate.txt + nvuu-stick.json）；tx.ini 默认生成 + 三向问句 + 双向冲突清扫 + `--legacy-markers`；双布局 BOOTX64 探测 + 中间件清扫（#270/#271）；zip 只发嵌套布局（#142）；family 别名（ga10x/ad10x）+ `--family` 逗号列表；staleness guard；tty 门控彩色输出；maker-tests。
- **assets**：verified_line 彩色 + generate 步进行；rc4 双重建；本版 2.2.0 双平台重建（代码自 rc8 零变更）。
- **txini**：新 workspace crate（no_std，marker 冲突解析器，host 17 用例）。
- **sim**：payload 写链场景过 PLM 特权模型（24 提交）。
- **bench**：bench_v2 多 GPU（`BENCH_GPU_ID` 钉卡 + 空样本防护，#313 社区 PR 合并）。

## 六、兼容性矩阵与社区实测（docs 主体）

- **家族覆盖**：GTX 16 系首个解锁实点（1f82，#151）→ **全系资产级支持晋升**（OS 侧接受度待定）；20 系判定收紧为**完全兼容**；2482×3 / 2486×2 / 2487 / 2488 / 24a0 / 27e0 / 2717 / 2757 / 2782 / 2860 / 28a0 / GB205 专业卡等新实点；2208 四卡 ThreadRipper 2950X/X399（#312 四卡验证轮）；2205 VM/VFIO 首点（#310）；2204 Linux 超频恢复对照。
- **平台侧**：X470 / B550M-K / A520M / B450 / Z77 / Z170 / X99 / B850 / H610M 入列；Secure Boot + BitLocker 三幕实验（MOK hash 注册路）+ Riot Vanguard 共存首证（D#243）；TB eGPU 双证（#244）与**隧道 eGPU 模型推翻**（D#297：FINAL 在隧道 attached 下完成，挂点迁到 post-Exit FWBM 相）。
- **持久性知识**：固件 ACPI D3 off 100% 保留（G614JV hybrid）+ RTD3 键边界（三模热切换失 iGPU-only 模式）；S0ix 249D 反例（#99 分层）；驱动升级保留（610→621.40）；Linux rebind+RmInitAdapter 不碰 AON（GA102 桌面 = GA10x 首个 Linux 持久存活点）；Windows 重启掉锁 replay 恢复（#269）；#148 init 期重写重定性（误名勘误 + 无复位时序）。
- **FAQ 大扩**：quantised LLM/VLM 增益 ~0 与 W4A16/Marlin 路（#301）；FP16acc/FP32acc 勘误（#306）；tflops 图修正（Ampere 列翻倍、GA100 半率、FP8 虚构行删除、RTX 5050 补行）；亮度失效两形态归档（暗交棒 100% 锁 vs legacy 重连 0% 黑屏）与"reconnect=off 规避"旧建议修正。

## 七、研究判决归档（evidence 141 提交）

- **TU106 pivot 季（15 attempts）**：CMP50 stockflow 架构 FIELD-PROVEN（attempt5 解锁；attempt9/10 深度 150/328 = 几何界即硬件界）；attempt14 stockflow 六写能力；attempt15 meta 键控假设证伪；0xC000 栈下溢边界教训（CMP50 注释独有，缺下界模型下判死 = 过度收敛）。
- **GA106 台架季（B1-B8）**：解锁 4/4；six canary 6/6；pivot WITNESS 59/59；**no-FLR 架构性关闭**（B7：已发射 heavy-secure SEC2 只能被 FLR 或断电停止）；负控 B8（44 门冷值还原 = 系统内正常 SS 解锁 → **GA10x 解锁面 = 一扇门 + 两个选择器写，别无他物**）。
- **AD10x 台架季**：六写车道 FIELD-PROVEN（AD107 G614JV 首发三证全中，family-portable AD102→AD106×3/AD107）；AD102 pivot **五墙终局**（四设计墙 + 硅对齐墙——falcon pc 取指 4 字节掩蔽，核级行为非 Ada 特有）；dive 探针 FIELD-FAILED；深度下界仪器原语级失效；die 归属修正（40 系台架 = G614JV AD107 0x197000a1）。
- **gen2/XP3G 探针**：旋钮 down-only（Gen4 广告不可激发，Turing Gen4 = 硬件非支持）；S4 挥发（Gen3 全恢复）；Gen1 方向关闭。
- **PSTRAPS 探针**：in-OS SET0[15:14] 硅掩蔽（8GiB 天花板）；驱动重载保 strap 不重分窗；暖重启冲洗 → DXE 载具唯一路。
- **Blackwell**：GB202 PLM-gate + SW_SCRATCH[0x21] writer 判决（Blackwell 内部固件写，主机从不触 0x21）；GB205 prom-bit walker（#289）。
- **Pascal**：gp102 SEC2 = 明文 fuc4（OQ#20 关闭）；TLV 解析器识别。
- **fuserow**：三代行域闭合（3060/4060L/2070）；quad A6000 同 SKU 方差图；GA100 Goldilocks/Kate map。

## 八、文档

新文档：tx-ini.md（ini 规格 + 退役表）、plm-and-rate-decode.md（PLM 位图/SS0 速率码/熔丝许可解释器）、pivot-research.md（五墙/对齐墙/TU116 census §8）、gate-inventory.md（五 die census + 砸烂边界八条 + 写数预算物理）、falcgen-manual.md（四系矩阵）；双语 readme/faq/csm-compat 大扩。PR 合并：#258（collect_compat 加固）、#309（tflops 键盘焦点）、#310（2205 VFIO）、#313（bench_v2 多 GPU）。PR #95 关闭（superseded）。

## 九、已知问题与边界

- **交接 EBS 阶段挂死（极少数特殊机型）**：少量特定机型用户报告事务读回全绿后在交接 ExitBootServices 阶段挂死（[#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198)/[#239](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/239)/[#242](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/242) 联想簇等；#242 的零写 A/B——超时轮双 OS 正常引导、确认轮挂死——把嫌疑收窄到"解锁态 + FLR 后设备态 × 该机固件/EC"）。**目前多轮消融尚未直接确定真实差异**（消融阶梯、D#297 模型推翻、EBS watch 等均已入档）。**此类用户请暂时使用 v2.1.5 版本**——多名用户报告 2.1.5 版本在这类特殊机型上不会出问题。不会造成任何损坏（易失覆盖 + 全复原 + 短按电源恢复）。
- S4 休眠：rebar 态挂死倾向为维护者台架特有（见 §二如实注明）；纯 SS 解锁休眠不受影响。
- TU11x legacy 交棒两态全灭 + GSP-RM 拒 PLM-open（#246/#280）——16 系 OS 侧接受度 = 头号观察点；six-witness 判别式不受影响。
- EBUSY 拒绝路径保持暗交棒（刻意设计：无 FLR、无 MMIO 写、显示引擎未离开 boot-GOP 态）。
- GB20x 无 SEC2 载具（结构性关闭）；16 系 pivot census 关闭；40 系 pivot 五墙关闭。

## 十、升级说明

- 从 2.1.x：换 `EFI/BOOT/BOOTX64.EFI` 即可；旧 marker 盘全兼容；建议迁移到 `\tx.ini`（ini+marker 双设会拒绝引导并列明冲突）。从 2.1.11 前的老盘：先跑新 maker 重建（zip 布局已修正，#142）。
- 制盘：`make-usbroot.ps1 -Family all`（20/30/40 全族）或按需 `-Family 30,40`；NVIDIA 固件不随包分发，制盘时从钉 hash 公共包再生。

---

## 附录（2026-12-01）：Secure Boot 制证工具

`tools/make-secureboot-cert.ps1` / `.sh`（已作为 v2.2.0 资产附加，校验和追加进 `SHA256SUMS.2.2.0`）：一条命令生成**单机**代码签名证书、导出 db 追加用的 DER `.cer`、可选同步签名 `BOOTX64.EFI` 并打印追加步骤全文。制证/签名链路本地实测（PowerShell 5.1 原生 + Git-Bash）；固件 db 追加操作仍未复现。详见 FAQ #secureboot「第 0 步的自动化」小节。
