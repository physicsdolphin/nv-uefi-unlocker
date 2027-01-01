# 致谢与参照源（社区贡献详细记录）

README 与 [ada28e0 报告](research/ada28e0-uefi-report.md)的致谢节指向本文件。条目按
**仓库历史中的实际作用**归类核对（引用痕迹见各 `docs/evidence/`、
[reading-notes](reading-notes.md) 与源码注释），不是泛列相关项目。本地
clone 位置 `reference/`（不入库）。

## 1. 事务链与引导路径（代码层面的直接来源）

- **[gpu-unlock](https://github.com/Zagitta/gpu-unlock)**（Zagitta，GPL-2.0）：
  GA10x kmod 权威范本。`unlock_610.c` 是本仓库事务链的移植母本
  （falcon_reset/HS 启动/WprMeta/FLR），`layout_610.c` 是布局算法原版，
  `tests/test_unlock_adapter.c` 的 mock 模式是本仓库模拟器测试蓝本。
- **[gpu-unlock-ada](https://github.com/JustAResearcher/gpu-unlock-ada)**
  （JustAResearcher 及全部卡片报告贡献者，GPL-2.0）：AD10x 四写链与审计纪律
  的源头。特别感谢 **Windroid234** 的 28e1 报告——与本卡一 ID 之差的完整
  实测（2.00×、稳定性验证、OEM 注意事项），是本项目 M4 立项的直接依据；
  该报告还驱动了本项目三处判据修正（FBPA `0xffffff0f` 接受、scrubber
  非致命、EALREADY 不 FLR）。以及 2705/2805/2882/28a0 等全部 canary 报告作者。
- **[cmp90hx-unlock](https://github.com/WildFlash1st/cmp90hx-unlock)**
  （WildFlash1st）：GA102 V67 链源头（rejoin15 补丁集）。
- **[cmp170hx](https://github.com/Consensus-Protocol/cmp170hx)**
  （Consensus-Protocol）：PLM 位编码语义、四写表、SS0/SS1、"读回是唯一
  判据"方法论；booter 0x89/0x91 状态码字典（falcon-and-booter.md）是两条
  取证线的日常工具。
- **[open-gpu-kernel-modules](https://github.com/NVIDIA/open-gpu-kernel-modules)**
  （NVIDIA，MIT；本仓库钉 610.43.03 源包）：Turing/Ada 引导路径的一手权威。
  Turing 四处代际差异（BOOT_DIRECT、portal 直写、RM_RISCV_UCODE_DESC v4、
  FWSEC generic-BL）全部据此逐文件考据落进代码（kernel_gsp_tu102/falcon/
  booter/frts、BINDATA、BCR/BROM 寄存器定义）。
- **[AD103_win_unlocker](https://huggingface.co/TOTORONG/AD103_win_unlocker)**
  （TOTORONG）：Windows EFI 载具工艺的唯一公开先例——GOP 断连/交棒纪律、
  FLR 与 PCI 恢复时序、containment 设计、阶段日志范式均对照其对齐。

## 2. Turing 谱系与定址（0x4096xx FEAT 块）

谱系源头：Jon Pry《A Canary in the Crypto Mine: Defeating Stack Protection in a
GPU Secure Coprocessor》（2026-06-26，Zenodo；V67 canary 漏洞。DOI
10.5281/zenodo.20916112 = 含 debug booter 的版本记录（生态通行引用），概念 DOI
10.5281/zenodo.20916111；[ResearchGate 408132536](https://www.researchgate.net/publication/408132536_A_Canary_in_the_Crypto_Mine_Defeating_Stack_Protection_in_a_GPU_Secure_Coprocessor)）
→ PZH1gdmu/CMP40HX-Unlock v3.0.0（TU106，
unlock40x_v70.c，MIT，仓库已删）→ 下列各支。TU106 全链可行性由 40HX 项目
实机证明。

- **[cmp50hx-unlock](https://github.com/xrip/cmp50hx-unlock)**（xrip）：
  Turing 谱系实机闭环（50HX/TU102，FP32 31.7×）；40HX/50HX 共用 TU102
  booter 归档的判明直接支撑本仓库 Turing 资产管线；FEAT 块
  `0x409650/64/6c` 定址出处（unlock50x_v1.c 头注 + 294-296 行）。
- **[turing-unlock](https://github.com/nlzy/turing-unlock)**（nlzy）：
  Zagitta kmod 的 Turing 官方改编（Dell 2080 Ti 22GB `1e07`，FP16 约
  1.6×）；TU102 gadget/栈几何表（WprMeta@0x400、sigDMA@0x600、canary
  0x6140、reg_write_indirect@0x10aa）与 gsp_tu10x GSP IDA 库的来源；
  `TU_FEAT_READOUT 0x409668` 引用源（ssdiag 与 loader 同源）。
- **[travis-mcdevitt/nv-uefi-unlocker](https://github.com/travis-mcdevitt/nv-uefi-unlocker)**
  （travis-mcdevitt）：本项目下游 fork，其 Turing 成功链记录进入 0x91
  取证对照（与 PR#49、nlzy 链三路互证）。
- **[tu102-22g-uefi-unlock](https://github.com/chenxluo/tu102-22g-uefi-unlock)**
  （chenxluo）：TU102 22G 改装卡 UEFI 方案（`1e04`），22G 支持线
  （issue #17）的同类对照。

## 3. 同类 Windows/UEFI 先行工作

- **[rtx30-unlock](https://github.com/craftingmod/rtx30-unlock)**
  （craftingmod）：Zagitta kmod 的 Windows/UEFI 移植（GA10x 同类先行）。
- **[rtx30-unlock-windows-toolkit](https://github.com/Siselea/rtx30-unlock-windows-toolkit)**
  （Siselea）：上者的单卡单显伴侣工具。
- **[rtx3080-unlock-public](https://github.com/rough2515-hub/rtx3080-unlock-public)**
  （rough2515-hub）：RTX 3080 10GB UEFI 实验先行（韩文）。
- **[KohakUnlock](https://github.com/KohakuBlueleaf/KohakUnlock)**
  （KohakuBlueleaf）：Turing 谱系（boot-hook 形态）与 4090 Windows/UEFI
  的源码优先研究，offline tests 与 ROM 分析方法可借鉴。
- **[Turing-unlock](https://github.com/haohervchb/Turing-unlock)**
  （haohervchb）：2080 Ti（TU102）易失解锁，2026-10-22 单跑成功记录
  （结果 JSONL + 验证文档在库）。
- **[nv_unlock_win](https://github.com/mirabarukaso/nv_unlock_win)**
  （mirabarukaso）：Titan RTX Windows 内核例试验（同目标的另一条路）。
- **[gpuunlock](https://github.com/miounet11/gpuunlock)**（miounet11）：
  4090/4070 Ti SUPER 合并发行版。
- **[cmpunlocker](https://github.com/Cyridd/cmpunlocker)**（**Cyridd**）：
  **Turing 无 GSP（CPU-RM）路径的首个双 OS、可复现实证**——CMP 40HX 8 GiB 上
  Windows/Linux 专有驱动的 CPU-RM 都接受解锁终态，修复变量=临时 Booter WPR
  堆放置（960 KiB 小堆把 WPR 起址抬到原生 ACR 落点之外），并系统排除了
  FLR/可见寄存器清理/签名恢复等替代解释（WINDOWS_CPU_RM_HISTORY 对照表 +
  CPU_RM_SMALL_WPR 报告）。本仓库 2026-11-30 的 small-WPR 默认化
  （attempt8 legacy 系统内接受；attempt7 GSP 仅交棒级，2026-12-02 勘误）直接以
  该几何为先验；`wpr = big` / `\tx-big-wpr.txt` 是对这份先验的显式回退口。
  2026-12-02 的 small-WPR×GSP 首次系统内测试拒收后，同日 B 轮同栈换 field-proven
  10 写 pivot 载荷即被接受——**几何成立，拒收变量是六写 stocktail 载荷终端**；
  B' 轮（pivot-6w-nofill `f7cd0778`，同写集 + pivot `0xD27` 终端）随后系统内绿，
  B''-stackpivot 单变量轮 2026-12-03 系统内绿（`six-stackpivot`：FF38 派发不变 +
  完整 `0xD27` 清理；**H2 定谳**，见 [evidence](evidence/tu106-six-stackpivot-1203/report.md)）。只使用其
  公开几何事实与实验结果，未复制其代码/载荷（混合许可，MIT + GPL-2.0 + 第三方 fork）。
  另参考其替代 CYA/CFG ReBAR 激活路线（本仓 `rebar_route = cya_cfg` 备选）、
  DXE GCD 空闲 MMIO 分配探测（ReBAR Stage B 在 ACPI `_CRS` 之外的放置空间
  探测来源）与 fuse-row re-sense 方法学；本仓用 `falcgen` 生成 12 写
  pivot/all-gates 负载优化攻击预算、稳定解锁流程，厘清 TPC/GPC `[DEF]`/`[OFF]`
  屏蔽机制，并验证推广到整个 TU10X GPU 家族。

## 3b. 解锁后性能研究（软件栈适配）

- **[unlocked-ada-gemm](https://github.com/Harry-Chen/unlocked-ada-gemm)**
  （Harry Chen）与[配套博客](https://harrychen.xyz/2026/11/17/unlocked-rtx-4090-gemm-perf/)：
  8×RTX 4090 解锁态的首份系统 GEMM 性能分析——指令级翻倍坐实（FP16/FP32acc
  165.6→331.6 TF/s、FP8 332.8→660.6，对照组不变），端到端 cuBLAS 仅 +12–34%；
  NCU 对照与候选遍历把缺口定位到 CUDA 库按出厂半速模型校准的完全静态 kernel
  启发式（锁频不变、LD_PRELOAD 伪装 6000 Ada 设备属性无效、
  `CUBLASLT_HEURISTICS_LUT_FILE` 死路径、kernel 集只按 CC 划分），库内自带
  最优 kernel；autotune/CUTLASS 调优方法与推荐配置（FP8 1.17–1.93×、非对称
  大矩阵 FP16/BF16 1.3–1.64×、超大 K swizzle +24–128%），另附 FP32 累加器
  24-bit 完整性验证与 FastAccum 大 K 精度陷阱。落点：
  [theoretical-uplift](theoretical-uplift.md) §7 墙 4 外部实证与 §8 旁证、
  [FAQ 性能节](faq.md#gain)。

## 3c. 16 系（TU116/TU117 / CMP 30HX）Windows 接受路径——特别致谢

- **[cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker)**
  （**rommel193911**）：把 TU116 / CMP 30HX 的 Windows 接受路径做成可复现实证
  的公开项目，是本仓库 16 系标准流程的直接行为参照与特别致谢对象。其核心顺序：
  64,000 字节四门 V67 金标（`56e5addb…`，`DEBUGCTRL_PLM` / `FLOORSWEEP_PLM` /
  `XVE_B_PLM` / `XP3G_PLM0` 四写，`$r3` 入口 + 写型 `0xD27` 终端）→ 宿主
  volatile fuse-shadow Row-0/1 re-sense（`FUSE_DEBUGCTRL.SENSE_ZERO` +
  `CMD_SENSE_CTRL`，清三个 Gen3 禁用影子与七个 `SM_SPEED_SELECT` 影子）→
  XVE/XP Gen3 策略与 GPU / 上游端口 `LnkCtl2 TLS=3` → 原厂签名复原 →
  clean post-Gen3 FLR。该 FLR 清掉 FWSEC/Booter/WPR2 残留而保留易失
  fuse-shadow 覆盖，是 Windows 侧接受的关键（与 30 系同构），不是靠关闭 PLM 门。
  本仓库按 20 系标准并入主线：`loader/src/tu11x_fuse_core.rs` 行为级独立
  Rust 实现（GPL-2.0-only）、`sim/tests/tu11x_fuse.rs` 假硬件测试；
  按本项目默认**四个 PLM 门保持 OPEN**（不写门关闭），以 clean FLR +
  post-FLR 读回作为成功判据；TPC 解锁沿用 20 系标准 `run_tpc_edit` 阶段
  （TU11x 只需四门金标打开的 `DEBUGCTRL_PLM` + `FLOORSWEEP_PLM`），组合
  ReBAR 在 clean FLR 后回写同一对 select/advertise 相关寄存器并经读回验证。未复制其
  代码或资产；NVIDIA 固件与载荷均由本仓库钉哈希管线本地再生。
  上游方法学与灵感来自 **[Cyridd/cmpunlocker](https://github.com/Cyridd/cmpunlocker)**
  （见 §3 的 Turing 无 GSP / fuse-row re-sense 记录）；
  `cmp30hx-unlocker` README 推荐的驱动补丁项目为
  **[dartraiden/NVIDIA-patcher](https://github.com/dartraiden/NVIDIA-patcher)**
  （本项目流程不依赖该补丁，仅作生态致谢；相关 CMP 分频史前史见 §4
  `NVIDIA-patcher #73` 条目）。

## 3d. 社区伴侣/下游工具（非官方，不背书）

- **[NV-Unlock View](https://github.com/Doc-Brown33/NV-Unlock-View)**（Doc-Brown33，MIT）：
  独立 Windows 伴侣 GUI，封装官方 release / `make-usbroot.ps1` / `ssdiag` 的 U 盘制作与
  更新、`loader.log` 与实时读回解析、按需 Tensor Core 基准及 AI/CUDA 设置。非本仓库代码或
  官方发布；作者自述硬件实测覆盖 RTX A4000（`24b0`）与 RTX 3060（`2487`），Turing/Ada
  路径仍待社区实机验证。项目讨论：[D#583](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/583)
  （2027-01-01）。

## 4. BAR1 / 寄存器 / 熔丝侧线

- **[ReBarUEFI](https://github.com/xCuri0/ReBarUEFI)**（xCuri0，MIT）：
  30 系+ ReBAR 的平台侧机制权威（`EFI_PCI_HOST_BRIDGE_RESOURCE_ALLOCATION_PROTOCOL.PreprocessController`
  枚举期 hook + PCIe ReBAR 扩展能力读写）；UEFIPatch 平台大 BAR 限制
  补丁目录（<4G/<16G/<64G 上限、MMIO 空间扩充、64 位 BAR 降级防护）。
  考据见 [reading-notes](reading-notes.md)。
- **[NvStrapsReBar](https://github.com/terminatorul/NvStrapsReBar)**
  （terminatorul）：上者的 Turing 专用 fork——推翻本项目此前"Turing BAR1
  不可扩"的判断；PSTRAPS（PEXTDEV 0x101000）位义解码是 M1 采样的直接依据。
- **[gpu-unlock-bar1](https://github.com/84634E1A607A/gpu-unlock-4090-48g-64g-bar1)**
  （84634E1A607A）：AD10x 大 BAR1 参考线（CYA/CFG 经 SEC2，未并入主线）。
- **[ga100-fuse-re](https://github.com/ahnguyen17/ga100-fuse-re)**（ahnguyen17）·
  **[gpcprobe](https://github.com/matstatman/gpcprobe)**（matstatman）·
  **[170hx-rir-tool](https://github.com/lixiangwuxian/170hx-rir-tool)**
  （lixiangwuxian）：GA100 熔丝/RIR 架构（熔丝语义参考线）。
- **[ga100-ff-tools](https://github.com/kprinssu/ga100-ff-tools)**（kprinssu）：GA100 FF
  capture/plan/simulate 工具链（52 寄存器表=我方 GA100 词典的独立第二源；IFF_RECORD
  0x820050 解码线索）。
- **[90hx-vfi](https://github.com/aubrey3281/90hx-vfi)**（aubrey3281，MIT；例外物
  `vendor/hwref` 下的 NVIDIA 机密寄存器头与 MSI boardview 未使用）：GA102
  CMP 90HX 的只读熔丝/VFI 实测（768 行阵列布局、FF 记录区/保留行、goldilocks
  窗口/烧写就绪判据、PDI 指纹）。该仓**未解锁、未烧丝**，程序性结论零验证。其
  `ga102_ff_field_map.json` 自述为泄露 SDK 的派生，本项目**未导入**；ssdiag
  0.8.23 只吸收原始扫描数据可独立复现的事实（尾段 0x240..0x2ff、11-bit 记录
  形状、窗口/烧写就绪分层），并把这些事实的出处与边界写进
  [fuserow-ff-grammar](fuserow-ff-grammar.md) §六。
- **[ad102-fuse-map](https://github.com/nvmmonkey/ad102-fuse-map)**
  （nvmmonkey，MIT；issue #328）：**AD102（Ada）只读熔丝影射表**——5 颗
  `10de:2689`（4× ZOTAC + 1× Gigabyte，五颗不同 PDI）+ 2× `10de:2684` 参照，
  133 个 `NV_FUSE` 影子偏移，采集脚本 `O_RDONLY` 打开 + `PROT_READ` 映射
  （内核级只读，无任何写路径），每颗卡的发布规格可由熔丝位独立复算——
  4090 128 SM/16384 CUDA/384-bit/24 GB/72 MB L2/176 ROP、4070 Ti SUPER
  66 SM/8448/256-bit/16 GB/48 MB L2/96 ROP，5/5 全中。命名沿用 GA102
  `dev_fuse` 约定（90hx-vfi 的上游头），但**值全部自采、不导入泄露 SDK 派生
  的 `ga102_fuse_map.json`**——与本项目对 90hx-vfi 的导入纪律一致。本仓库
  2026-12-07 独立复算（不经其脚本、只解析原始 dump）：切分掩码语义、L2/ROP
  计数、CP/DEF 分账全部对上；**并修正其 finding 3**——README 表只列了 3 颗
  2689，`data/` 实有 5 颗，其中 `addc…` 样本带非零 `*_DEFECTIVE`（GPC11 +
  ROP），即 DEF 账在缺陷驱动的切分上会被写入，零值只说明该切分未被 DEF 记录
  （"零不是无瑕证明"结论不变，读法 (b)"该分箱流程完全不写 DEF"被证伪）。
  吸收进本仓的知识：① AD102 的 GPC10/11 原始 disable 熔丝搬迁到
  `0x820BA0/0x820BA4`（`0x820780/84` 在 GPC8/9 位置读 0——本仓"连续
  `0x820760+4g`"打印对 Ada 高位 GPC 的边界由此标注）；② `0x821220+4f` 是
  per-FBP slice 的**chip-probe 副本**、`0x821240+4f` 是 DEF 账（本仓
  4050L 时代的 "L2_DEF_FBP@0x821220" 标签据此校准，DEF 账另行打印）；
  ③ 其"三个无名阵列"猜想与本仓 GA100/Ada 词典互证：`0x820DBC` = GA100-era
  `PES_STATUS` 每 GPC 阵列、`0x822880` = 本仓 `AD10X_ROP_PER_GPC_BASE`
  （`0x822000` 的 Page-2 有效副本，+0x880 规则）、`0x822200` 仍未定。
  其 dump 同时独立佐证本仓解锁域前提：七份样本 `EN_SW_OVERRIDE=1` /
  `OPT_FEATURE_FUSES_OVERRIDE_DISABLE=0`（AGENTS §3.2）全部成立。
  落点：[diag-unlock.py](../tools/diag-unlock.py) 的 Ada 熔丝面注释与标签、
  issue #328 评审。
- **[pico-ga100vfi](https://github.com/dalzyu/pico-ga100vfi)**（dalzyu）·
  **[rp2040-glitch-tool](https://github.com/JosiahWhite/rp2040-glitch-tool)**
  （JosiahWhite）：GA100 电压故障注入的 RP2040/RP2350 工具线（I2C-only 四线方案与
  通用分段时序基底）。
- **[cmp170hx-ffcalc](https://github.com/sayhellotojungle/cmp170hx-ffcalc)**
  （sayhellotojungle）：GA100 FF 离线预计算/回放/断言式烧写（中文生态独立实现）。
- **[p104-gen2-unlock](https://github.com/skbskhud/p104-gen2-unlock)**
  （skbskhud）：P104 PCIe Gen2 链路工具（PCI 配置空间操作参考，与算力
  解锁正交）。
- **CMP 钳制机制史前史**（经 cmp170hx history/external-sources 转引）：
  [FluidX3D issue #8](https://github.com/ProjectPhysX/FluidX3D/issues/8)
  （ProjectPhysX / Moritz Lehmann，2023-10-27，`FP_CONTRACT OFF` 禁 FMA
  收缩——170HX 内存受限负载 3.4×，按指令类型降发射率的最早公开行为学
  证据）→ [dartraiden/NVIDIA-patcher issue #73](https://github.com/dartraiden/NVIDIA-patcher/issues/73)
  （jetcat8848，2023-12-06，170HX FP32 0.395→6.285 TFLOPS 15.9× + efuse
  1/2^n 分频假设——九路选择器模型雏形；cmp170hx 记为通向 2026 寄存器级
  破解的源头线程）。引用落点：[theoretical-uplift](theoretical-uplift.md)
  §2 史前史注脚。

## 4b. Blackwell（GB20x）只读面与负结果

- **[gpu-unlock-gb206](https://github.com/steviecurrie/gpu-unlock-gb206)**
  （steviecurrie，GPL-2.0）：首份 GB206 公开寄存器数据与三写梯、`FEAT_READOUT_1`
  非连续位域的正确位移表（`0,3,7,10,13,16,19,22,28`）与 selftest。探针派生自
  gpu-unlock-ada 的 `diagnostics/peek/gpu_peek.c`；数据以
  [issue #168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168)
  提交。落点：[blackwell-gb20x-status](blackwell-gb20x-status.md)、
  [cold-values](cold-values.md) GB206 节、ssdiag/diag-unlock 的 Blackwell 行。
- **[bf16-unlock-blackwell-research](https://github.com/shuttie/bf16-unlock-blackwell-research)**
  （shuttie，文本 CC BY 4.0 / 工具 MIT+GPL-2.0）：87 次实验的负结果与引导链
  （FSP→BootROM→FMC→GSP-RM，无 SEC2）、FMC 容器格式、`16!` 密钥全搜、
  PRO 6000 满速对照。落点：同上文档的 §2/§3/§5。
- **[gpu-unlock-blackwell](https://github.com/phiraml/gpu-unlock-blackwell)**
  （phiraml，MIT）：`kgspGetBinArchiveBooterLoadUcode` 的变体清单与缺失的
  GB20x booter（开放模块 NULL 桩）；`mma_rate.py` 测量工具（gb206 仓已 vendored）。
  落点：同上文档 §3.1。

## 5. 逆向工具链

- **[envytools](https://github.com/envytools/envytools)**：envydis（fuc5
  Falcon 反汇编，量产 booter 安全段为密文、需密钥在场才可解）+ nvbios、
  PSTRAPS 文档（hw/io/pstraps.html）。
- **[faucon](https://github.com/vbe0201/faucon)**（vbe0201）：fuc5 反汇编
  备选（实测解不了量产 booter）。

## 6. 本仓库的报告者与协作者

机制发现与修复：

- **[Tamat21](https://github.com/Tamat21)**（issue #415；外部仓库
  [Tamat21/tu104-gpc0-software-unlock](https://github.com/Tamat21/tu104-gpc0-software-unlock)，
  GPL-2.0）：**首个整组禁用 GPC 易失复活的实机证明**——TU104 RTX 2060
  `10de:1e89` 上用两段式 PCIe FLR 复活 GPC0（30→44 SM / 6/6 GPC），给出
  `EN_SW_OVERRIDE`/fuse-shadow 跨 FLR 保留、DevInit 重锁 `RING_ENUM_GPC`/
  `GR_TOPO`、TU10x Pass 2 重新点火 FEAT/Booter 的完整读回链条与外部 patch/
  源码/证据。主线据此把 `gpc_unlock` 正式化为通用 `GPCx` 两段式流程，补入
  PES 字段按 TPC 几何推导、GPC/TPC 正交层（`gpc_unlock=GPCx|all-off` + 其后独立解析 `tpc_unlock`）、post-FLR 全量复核、
  TU10x Pass 2、ReBAR 相关寄存器回写/Quadro 重放与跨 FLR 失败回滚；2026-12-30 本机 TU106
  满血 die 负控补齐了 FLR 保留 shadow + Pass 2 恢复 FEAT/SS 的真机验证。
  特别致谢报告、完整日志与 patch（发布说明已按请求署名）。
- **[mjb73](https://github.com/mjb73)**（PR #392、issue #391）：修复
  `tools/diag-unlock.py` 的 `_bound_driver_name()` 回归——未绑定设备的
  sysfs `driver` symlink 不存在时 `os.path.realpath` 返回原路径、导致
  `--ovr-race` 误拒 `bound to driver 'driver'`；并给出 AD106 `2805`
  Linux/CachyOS `gpu_unlock 1.3.4` + `diag-unlock.py --ovr-race` 现场：
  `GPC0.TPC0` plain RECONF 34→36 SM，同 boot A/B FP16 45.8→73.1（+60%）/
  BF16 44.8→74.0（+65%），Qwen-Image int8 +11%、量化 LLM 0%。
- **[PabloBuilder](https://github.com/PabloBuilder)、[CaldurG](https://github.com/CaldurG)、[Altirix](https://github.com/Altirix)**（issue #404，另见 #421 交叉引用）：
  GA10x OPT cut 负证据闭环——GA102 `2206`/`2216` 与 GA104 `2484` 上
  6/27/59 写升级（doors59 13/13 OPTB+FEAT 门全开、`REGS OPT` 直写被丢）
  均遇 `SECURE_FUSE_RESENSE_DISABLE (0x821058)=1` / `ResenseBlocked`，
  跨两 die 证实 blocker 非 PLM 门而是 OPT plane 写忽略/硬 fuse；每轮
  clean unwind、SS/Quadro 存活。
- **[hawtmale-oss](https://github.com/hawtmale-oss)**（issue #373、PR #372）：
  发现并实机验证 `NV_FUSE_FEATURE_OVERRIDE_QUADRO`（`0x823808`）位于
  `FEAT_OVR_PLM`（`0x823804`）门后，是工作站卡 SolidWorks/OpenGL 加速与
  消费级 OpenGL 阉割的同一硬件机制；RTX 3080 Ti FE 上以同一消费驱动、无
  Quadro 驱动/无 PCI ID 伪造完成同 boot A/B（`GL_LINE_SMOOTH` 27.95×、
  `GL_LIGHT_MODEL_TWO_SIDE` 25.68×、CAD 组合 30.50×），并提供 opt-in
  `quadro` / `\tx-quadro.txt` 的 loader/sim/ssdiag 实现（PR #372，合并
  `70bea33d`）。本仓维护者随后在 RTX 2070（TU106 `1f07`）上补齐 Turing
  同构块实证（`0x409654`，见
  [evidence](evidence/tu106-1f07/quadro-409654-20261229/README.md)），
  证明 20 系在 FEAT 门打开后普通权限多写一笔即可（与 SS0/SS1 同路径）。
- **[8bit2qubit](https://github.com/8bit2qubit)**（PR #5）：booter 0x89
  真根因（上游桥 Bus Master 未使能）+ 第四验证卡（AD106 `2803` 桌面），
  台式机全倒之谜的闭环；issue #98 的记录勘误——核对全部 release tag 源码
  形态并在 PR #5 机上双构建重跑，钉死守卫作用域缺陷引入于 `4b7e955`
  （非初版实现），PR #5/#33 机分类亦据此更正。
- **[fujiaghost789-glitch](https://github.com/fujiaghost789-glitch)**
  （PR #87）：`BridgeMaster` guard 生命周期缺陷（`4b7e955` 引入、
  `ae7b128` 修复）的诊断与实机前后对照（B760/VT-d-off 路径），首个
  8 GB `2803` 数据点。
- **[Catnip202X](https://github.com/Catnip202X)**：ROM 解析器越界修复
  （PR #44）、工具间寄存器表漂移（issue #42）、免 U 盘分区提案与裁决
  记录（issue #73）。
- **[seti9585](https://github.com/seti9585)**（issue #107）：native-GOP
  console 重建方法的贡献者——在其自有实现中先证"从目标卡自身影子 Option
  ROM 提取未改原厂 GOP 并显式启动"可行（这一路径正是从[其 4080S 项目](https://github.com/seti9585/RTX4080SUPER-Tensor-Core-Unlocker)的行为借鉴而来），
  并对本仓库首版实现做源码复审、抓出 `EFI_DECOMPRESS` 协议结构体
  `EFI_DECOMPRESS_PROTOCOL` 的 `Revision` 字段错位（#128 第 12 轮冻结点
  的真因，`edecba5` 修复并把布局钉进编译期断言）。164608 字节已知答案
  成为提取链的跨机验证锚点；方法是 v2.1.10 默认行为的直接来源。
- **[backaround](https://github.com/backaround)**（issue #237）：AD103
  RTX 4080 实机验证 `GPC_OVR` 3 阶段 sandwich 并跑通 76→78 SM（含固定频率
  76/78 SM A/B `+2.63%` 与 100-iter soak）；定位 0.9.1/0.9.2 的
  `wait_for_tgsp` READ||WRITE OR 误触发（Ada booter-load 瞬态
  `READ=0x08000e00 / WRITE=0x08000800` 提前约 105 ms）与 `WPR1_LO`
  镜像误读 `WPR2_ADDR_LO 0x1fa824`（应为 `WPR1_ADDR_LO 0x1fa81c`），给出
  最小补丁及 `SCHED_FIFO:80` 下 drop 默认 340→335 ms 的时序证据。ssdiag
  0.9.3 / `tools/diag-unlock.py` 修复来源。

硬件实测与报告（详表见[社区硬件记录](community-reports.md)与
[兼容性矩阵](compatibility.md#reports)，按 issue 号引用；下表列出可具名的）：

| 报告者 | 贡献 |
|---|---|
| [hunan-NRT](https://github.com/hunan-NRT) | #11（3060 Ti 跨厂 VBIOS） |
| [vadash](https://github.com/vadash) | #12（2060 Super） |
| [ptxp2002-wq](https://github.com/ptxp2002-wq) | #418（ROG Flow Z13 + USB4 eGPU 4090 Laptop 解锁，及 ssdiag SDEV/VBS 误拒诊断）；#522（Intel Barlow Ridge `8086:5786` FPB cap `0x15` 路由向量清除根因定位、本地验证补丁与官方修复复测） |
| 各 issue 报告者 | #1/#3（台式 0x89 系列）、#6、#8（2709 B760）、#9（RTD3）、#14/#16/#17（0x91/staging 线）、#35/#61（Code 12 定律）、#52（X99 GA103 首解锁）、#54（Thunderbolt）、#63/#69/#70/#71（GA106 矩阵与钉频消融） |

## 7. 基础设施

- Rust 生态：`uefi-rs`、`miniz_oxide`、`crc32fast`、`sha2`。
- [EDK2](https://github.com/tianocore/edk2)：所有 OEM UEFI 的共同基座
  （也是 ReBarUEFI/NvStrapsReBar 载具的实现基座）。
- [UEFITool/UEFIPatch](https://github.com/LongSoft/UEFITool)（LongSoft）：
  固件模块手术的参考工具。

## 关于作者

作者背景：长期硬件超频与显卡改装爱好者，经手超频魔改维修运维的 NVIDIA
显卡累计数百块（含大量矿卡与魔改卡），多年从事笔记本、桌面计算机、
服务器运维、硬件维修、UEFI BIOS 魔改、硬件调试；本项目为学生兴趣研究
性质（与同学合作）。这一背景决定了本仓库的工程纪律取向：读回是唯一
判据、证据按 commit 归档、恢复路径先行。

## 许可与边界

本仓库许可：**GPL-2.0-only**（与上游一致，见 `LICENSE`）。NVIDIA 固件与
VBIOS 版权归 NVIDIA，按其原许可条款从钉版公开包本地再生，不在本仓库分发。
以上各参考仓库的许可以其自身声明为准（正文已逐条标注已知者）。
