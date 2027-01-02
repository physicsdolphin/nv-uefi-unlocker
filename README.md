# nv-uefi-unlocker 之 老黄刀法回退器  · [常见问题 FAQ](docs/faq.md) · [文档导航](docs/README.md) · [Wiki](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki)

## UPDATE:2027-01-02 Pascal 解锁 TPC 开核（GeForce 10 系实测；GP104 支持整 GPC；GP102 支持变 TITAN XP（GTX 1080 Ti 28→30 SM，实测）；全量放行所有 10 系/Pascal die（含 MX150/GP108、P104-100、P100），未测 SKU 物理验证待做）（原理：https://aajax.top/2027/01/02/AGhostInTheFuseBox/）
## UPDATE:2026/12/31 UTC+8 GTX 1650（TU106 版 `1f0a`）解锁成满血 TU106：14→36 SM（CUDA 核心 +157%）、7→18 TPC、3/3 GPC；Tensor / RT 阵列随 SM 全部恢复，Tensor 路径从死到活（HMMA 0.79→45.41/61.43 TFLOPS；Cyberpunk DLSS/RT ×1.39–3.54）——GTX 变 RTX！（[#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449)）
## UPDATE:2026/12/29 UTC+8 开核大赛，今天起正式开赛！（16/20/40全系支持，赶快抽奖吧）

## UPDATE:2026/11/12 UTC+8 不是哥们，怎么给老黄职位也回退了？？！！
## UPDATE:2026/11/24 UTC+8 原来给老黄写0x88888888就离职了，写0x00000000就复职了

[中文](README.md) | [English](README.en.md) | [Türkçe](README.tr.md) | [Русский](README.ru.md)

**被阉割核心单元的 GeForce 正以半速跑 AI——这个工具在驱动加载前把它修复。**

## **[“震惊！老黄刀法还能被回退？？？”](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html)**

> 新用户走 [Wiki 导航](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki) 进来：安装、按型号查卡（[GPU-Lookup](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki/GPU-Lookup)）、排障与术语都在那。

[![version](https://img.shields.io/badge/version-2.3.0--rc8-brightgreen)](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc8)
[![GeForce](https://img.shields.io/badge/GeForce-GTX%2016%20%7C%20RTX%2020%2F30%2F40-green)](docs/compatibility.md)
[![platform](https://img.shields.io/badge/platform-UEFI%20%E9%A2%84%E9%A9%B1%E5%8A%A8%20%7C%20Win%20%2F%20Linux%20%2F%20Hackintosh-blue)](docs/faq.md)
[![license](https://img.shields.io/badge/license-GPL--2.0-blue)](LICENSE)
[![stars](https://img.shields.io/github/stars/physicsdolphin/nv-uefi-unlocker?label=stars&color=yellow)](https://github.com/physicsdolphin/nv-uefi-unlocker/stargazers)

## 让 Agent 帮忙部署

请把 [Agent 部署指南](AGENTS.deploy.md) 交给你的 Agent，或直接复制下面这句话：

> 请根据 https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/AGENTS.deploy.md ，帮我安装 nv-uefi-unlocker，为我的显卡解锁。

> **说明**：我们注意到，社区反馈 Claude、Codex 等部分 AI 模型可能会因安全理由拒绝部分协助，这是正常的；建议使用 Antigravity、Kimi、GLM、DeepSeek、Qwen 等审查力度较低的模型，或本地部署的模型。

## GTX 16 + RTX 20 + RTX 30 + RTX 40 系列通用的 UEFI 预驱动 NVIDIA GPU 解锁工具 ##

解开 NVIDIA 显卡的 Tensor 计算性能限制。从 U 盘启动，解锁后自动进入 Windows 或 Linux 或任意操作系统，无需刷写 VBIOS；断电后恢复原状。

**先看 → [常见问题](docs/faq.md)**（USB 文件放置 / 回锁与睡眠 / 雷电与 eGPU / Secure Boot / 安全约束——绝大多数操作问题已有答案；背景概念见 [什么是 UEFI / DXE / 链式引导](docs/faq.md#uefi-primer)）

[观看项目宣传片 ↗](https://www.bilibili.com/video/BV1d6xN66ECM/)
[官方视频：工具概览 ↗](https://www.youtube.com/watch?v=y11Pluqoqhg) · [完整实操走录 ↗](https://www.youtube.com/watch?v=hrw1KBTM1EQ)

**实测 FP16 / BF16 / TF32 张量吞吐最高约 2.6× · FP8 最高约 1.9× · 图像 / 视频生成 +14–75% · DirectML 推理算子最高 +94% · LLM 推理 prefill 最高 +19%（decode +5%）· 无 VBIOS 刷写，断电即复原**（逐卡数据见[兼容性矩阵](docs/compatibility.md)；增益受功耗墙与精度路径制约——LLM 行为双卡 MoE 实测，非微基准外推）

[![开核能力表](docs/tools/unlock-capability.png)](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?page=unlock)

*开核能力表——[打开可交互版](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?page=unlock)：汇总 Issue / Discussion 开核实录与同构工作站卡，按 TPC 粒度枚举可能开出的 SM 数（粗体为实测），条形表示标称 → 可能开出上限。*

[![理论解锁上限天梯图](docs/tools/tflops-ceiling.svg)](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html)

*理论解锁上限天梯图（FP16 · 桌面卡）——[打开可交互版](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html)：FP32/TF32/FP16/BF16/FP8 五个精度页签、含 GTX 9 – RTX 50 桌面/笔记本/专业卡/移动工作站/矿卡/数据中心全量、可切换显示出厂现值；[`?k=fp8`](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?k=fp8) 直达指定精度。理论标尺与上方实测数字口径不同，见[理论提升分析](docs/theoretical-uplift.md)。*

## 兼容性速览

> 开核兼容性表：各代能开什么、边界在哪（四系均支持笔记本与台式）。逐卡实测与已知限制以[完整兼容性矩阵](docs/compatibility.md)为准。

| 系列 · 家族 | 算力速率（SM / Tensor） | 开核（SM / TPC / GPC） | Quadro 硬件图形 | ReBAR / 大 BAR1 |
| --- | --- | --- | --- | --- |
| **GTX 16**<br>Turing TU116/TU117<br>（含 CMP 30HX）<br>例外：TU106 GTX 1650<br>`1f0a` | ✅ 易失 fuse-shadow 清 `OPT_SM_SPEED_SELECT_*`（读回已证；实测吞吐增益待基准量化） | ✅ `tpc_unlock` 回收健康 `[OFF]` TPC（GTX 1650 14→16 SM；1650 SUPER 20→24 SM）；整 GPC 两段式 `gpc_unlock` 为候选；**TU106 版 GTX 1650 `1f0a` 已成功：rc7 整 GPC0 + 全部 TPC 复活 14→36 SM（CUDA 核心 +157%），Tensor/RT 阵列随满血 TU106 恢复（GTX 变 RTX 能力），[#449]** | ❌ 不支持（标准流程跳过） | ✅ loader XVE pair（Turing ReBAR，`rebar = auto`） |
| **RTX 20**<br>Turing TU102/104/106<br>（含 CMP 40HX/50HX） | ✅ FEAT `SS0/SS1`：FP16·FP32acc 张量半速解除（最高约 2×） | ✅ `tpc_unlock`（2080 Ti 34→36 TPC / 68→72 SM；2060 移动 30→34 SM）；✅ `gpc_unlock` 整 GPC 两段式 FLR（RTX 2060 30→44 SM 首证；其余 TU102/TU106 逐卡候选，无 FLR 卡不适用） | ✅ 默认开启（RTX 2070 OpenGL 路径 26–36×） | ✅ loader XVE pair，BAR1 可扩至 64 GiB |
| **RTX 30**<br>Ampere GA10x<br>（含 CMP 90HX） | ✅ FEAT `SS0/SS1`：FP16/BF16/TF32 半速解除（最高约 2×） | ❌ 当前无法回收（DSOV 封死 Row-0/1 re-sense；GA102 实验臂无实机成功，现场读回为 `ResenseBlocked`） | ✅ 默认开启（3080 Ti FE 27.95× 等） | ✅ 原生 ReBAR；loader 可放置/扩窗 |
| **RTX 40**<br>Ada AD10x | ✅ FEAT `SS0/SS1`：FP16/BF16/TF32/FP8 半速解除（最高约 2×） | ⚠️ 仅 plain `[REC]` 切口：系统内 `ssdiag --ovr-race` 三阶段 OVR 复活（4050 20→24 SM、4080 76→80 SM、4090 128→130 SM 等）；`tpc_unlock`/整 GPC 不适用 | ✅ 默认开启（同 30 系寄存器路径；Ada 实测待补） | ✅ 原生 ReBAR；解锁事务后反序 XVE pair（4090 48G 可试 64 GiB 档，受平台窗口约束） |
| **Pascal**<br>GP100/102/104/106<br>GP107/GP108<br>GTX 10 系 / Quadro / Tesla P<br>`--pascal-unlock` | ❌（Pascal 无 FEAT 速率钳制） | ✅ **实测**（GeForce 10 系）：易失 Row 0/1 zero-sense + PMU DEVINIT replay 开 TPC（GTX 1080 Ti 28→30 SM、GTX 1060 3GB 9→10 SM、GTX 1070 15→20 SM；8 卡 10 系服务器 30/30 实测）；GP104 额外支持自洽整 GPC/PES/CP 释放，Quadro P4000 14→20 SM + 1→2 NVENC（两遍 Host XVE SW_RESET，replay/full 自动）；Windows 镜像车道另有 nvoc 格式 `romOverride00..FF` 片段支持（实验性、单遍）。**2027-01-02 起全量放行所有 `10de` ID 的 Pascal die（GP100/102/104/106/107/108），含 MX150/GP108、P104-100 1b87、P106、P100；未测 SKU 物理 zero-sense 验证待做。** 参考卡与边界见 [Pascal 文档](docs/pascal-gp106-unlock.md) | ◐ 待测（FECS Quadro override 有 Linux 实证） | ❌ 无 ReBAR |
| **Volta / Maxwell 2**<br>GV100 / GM20x | ❌ | 🟡 **理论支持**：BIP3/DEVINIT 结构同源（Volta 只读扫描已归档 #649/#666；Maxwell 2 GM20x 走 `gm200_devinit_post` PMU DEVINIT 路径，熔丝映射待审计），TPC 开核待实机 | ❌ | ❌ |
| Maxwell 1 / Kepler 及更早<br>GA100 / Hopper / RTX 50 | ❌ | ❌ | ❌ | — |

**表注**

- **GTX 1650 TU106 版 `1f0a` 的特别说明**：它挂 GTX 16 品牌但使用 RTX 20 系的 **TU106 die**；rc7 `gpc_unlock=all-off` + `tpc_unlock=all-off` 把 GPC0 整组与 5 个额外 TPC 全部复活（14→36 SM，CUDA 核心 **+157%**，3/3 GPC、0 cuts），Turing 每 SM 内的 Tensor 阵列和 1 个 RT core 随之恢复，消费级 GTX 卡首次具备完整 Tensor/RT 硬件能力（stock Tensor 路径实际为死：HMMA 0.79 TFLOPS、FP16 比 FP32 慢 3.3×；解锁后 HMMA 45–61 TFLOPS，Cyberpunk DLSS Transformer2 20.19→71.39 fps，RT Medium 11.87→32.41 fps）。卡仍识别为 4 GB/90 W 的 `10de:1f0a` GTX 1650；只有 TU106 版 1650 含该隐藏硬件，TU116/TU117 确实没有 RT/Tensor（[#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449)）。**驱动栈注意**：目前该型号开核后似乎必须使用 GSP 驱动模式，legacy（`EnableGpuFirmware=0`）下 Windows 驱动报代码 43；这不代表 Turing 全系都必须 GSP（TU106 台架 2070 的 legacy 路径已系统内验证可用，见下文 Turing 驱动栈说明），代码 43 也不代表这张卡不能开核。

- **RTX 3050A Laptop `28e3` 的特别说明**：它挂 RTX 30 品牌但使用 **Ada AD107 die**（14 SM / 1792 CUDA，满 die 24 SM；RTX 3050A 非 GA10x），标准算力速率 / Quadro / ReBAR 路径按 Ada `ad102` 资产族处理。[#491](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491) 只读 TPC 扫描为 GPC0 整组 OPT/DEF/CP 关闭（`OPT_GPC_DISABLE=OPT_GPC_DEFECTIVE=GPC_DISABLE_CP=1`）+ GPC1.TPC2 DEF/CP，0 RECONF、0 fuse/OFF、5 个受保护 DEF → **无核心开核候选**（Ada `--ovr-race` 只取消 plain `[REC]`，不适用）。证据：[issue491-3050a-28e3-ad107-readonly-1231](docs/evidence/issue491-3050a-28e3-ad107-readonly-1231/README.md)。

- 所有解锁状态均易失，每次引导由 loader 重放，完全断电即复原。`tpc_unlock`/`gpc_unlock` 与 ReBAR 等拓扑改动不兼容 S3（S3 恢复不经过 loader），请用 S4 或冷启。
- 算力速率：20/30/40 系解除的是出厂半速的 FP32 累加张量路径；FP16（FP16acc）/INT8/INT16/INT32/FP32/FP64 本为全速，不在解锁范围。CMP 矿卡另有 ÷32 全路钳制（理论上限 32×）。
- 开核只回收健康 `[OFF]` TPC，保留工厂 `[DEF]`/DISABLE_CP；强开 `[DEF]` 会导致驱动崩溃或非法地址错误（见 [Turing TPC 解锁矩阵](docs/turing-tpc-unlock-matrix.md)）。40 系 OVR 由系统内 `ssdiag --ovr-race`（Linux `diag-unlock.py --ovr-race`，步骤见 [FAQ](docs/faq.md#ovr-linux)）在驱动启用窗口执行，只能取消 plain `[REC]` 切口，`[OPT]`/`[DEF]`/整 GPC 禁用不可回收。
- 16 系标准流程 = 四门 64 KB 金标 + 易失 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR（四门保持 OPEN；Windows 接受由下游 cmp30hx-unlocker 实测打通）；同时清三条 Gen3 禁用影子并应用 XVE/XP Gen3 策略/TLS。CMP 40HX 独立 Gen3 阶段默认关闭、仅离线实现（+2 SM/TPC 扩展延后），CMP 50HX Gen2 为研究档。
- Quadro 默认开启（20/30/40 系；16 系跳过），只影响 `GL_LINE_SMOOTH`、`GL_LIGHT_MODEL_TWO_SIDE`、CAD 线框等特定硬件路径（约 26–39×），不是通用算力提升；`quadro = false` 或 `\tx-no-quadro.txt` 可关闭。
- Pascal 解锁走主系统内 `ssdiag --pascal-unlock` / `diag-unlock.py --pascal-unlock`（易失 Row 0/1 zero-sense + PMU DEVINIT replay；无需 EFI loader；重启/断电即复原）；2027-01-02 起取消 device-ID allowlist，全量放行所有 Pascal die（10 系全 SKU、MX150/GP108、P104-100、P106、P100 等；非 Pascal die 拒绝）；参考卡与边界见 [Pascal 文档](docs/pascal-gp106-unlock.md)。GP104 支持整 GPC/PES/CP 释放（CP 镜像允许子集、容量不足 fail-closed）；P4000（1bb1，需 `--pascal-force-multi-tpc`）的 NVENC 两遍在 replay/full 自动（109+60 B payload、stage1 读回、Host XVE SW_RESET 保留态验证）；Windows `--pascal-delivery romoverride` 提供 nvoc 格式片段链（实验性、单遍、备份/恢复/整链读回）；P100/GP100 与 GP108 的物理 zero-sense 验证待做（P100 需 `--pascal-force-multi-tpc`，含只读 `0x211f8` 影子策略）；`OPT_*_DEFECTIVE=0` 不是健康证明。
- Volta（GV100）与 Maxwell 2（GM20x）为理论支持：BIP3/DEVINIT 结构同源但尚未实机审计，当前仅只读扫描/RAW `--fuse-window`；不支持族：Maxwell 1 / Kepler 及更早 / GA100 / Hopper / RTX 50（Blackwell 引导链无 SEC2 段，载具不存在）。

## 社区成功反馈与复现

以下 **硬件型号 / 形态分组** 用于大家直观查找自己的卡名字有没有成功先例（因为你第一时间可能不知道里面的pci id或者芯片代号!!!）
来源自[视频评论区](https://www.bilibili.com/video/BV1d6xN66ECM/)，部分选自[社区验证汇总](docs/community-reports.md)；评论区部分是观众报告，因为他们可能受相关限制无法访问github，我们帮助收集了他们的结果分享。同一型号多条报告时取信息量最大的一条。现行支持与已知限制仍以全量[兼容性矩阵](docs/compatibility.md)为准。

表中分别注明前后实测、只有解锁后截图和文字自述。基准算力增幅不等于实际应用增幅；同时超频或改变功耗条件的报告单独标注。

| 硬件型号 / 形态 | 社区报告的结果与条件 | 来源 |
| --- | --- | --- |
| RTX 2050 Laptop 4GB | EFI 全链通过且 Windows ssdiag 判 UNLOCKED（PLM 全开、SS 覆盖值在效）；初步 PyTorch 峰值 FP16 25.13 / BF16 25.33 TFLOPS，尚无严格锁定态 A/B | [#142](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/142) |
| RTX 3050 Laptop 6GB（MUXless） | GA107 家族第二个 in-OS 机型：v2.1.10 全链 + Windows ssdiag `UNLOCKED`；同机 A/B FP16 16.03 → 29.14（**+82%**）、BF16 +75%、TF32 +72%、FP32 双对照平；**驱动 init 存活但 S3/S5 清除**——混合本按"每引导重跑"使用 | [#188](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/188) |
| RTX 3050 Laptop 4GB（独显直连） | `25a2` 首个完整闭环（75 W 墙）：全链绿 + 同引导 ssdiag `UNLOCKED`/canary intact/双 D0；同机 A/B TF32 1.76×（每 GHz 2.03×）、BF16 1.77×、FP16 1.44–1.51×，FP32 对照 1.00×；新偏差形态 console rebind NOT_FOUND 不影响解锁 | [#236](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/236) |
| GTX 1650 / 1660 SUPER / CMP 30HX（TU117/TU116） | 16 系与 CMP 30HX 现走标准 TU11x 路径：四门 64 KB 金标 + 易失 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR（四门保持 OPEN；ReBAR 与 20 系标准 `tpc_unlock` 可用）；Windows 接受已由下游 [cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker) 实测打通。本仓库主线的 `1f82` placement 首证与 `21c4` EFI/系统内记录见 [#151](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/151)/[#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280)，逐卡实机记录继续累积 | [#151](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/151) · [#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280) |
| RTX 2060 12GB | 修复后通过；六轮单变量与 PROM 离线分析把 staging 钉在 4 GiB 边界（未给性能数值） | [#89](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/89) |
| RTX 2060 Super 8GB | 全链通过（[#12](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/12)）；同 die `1f06` 第二台（Z390，617.42/GSP 615.78.05）进系统 12 min + ComfyUI 重载扩散（1024²/30 步）后 `UNLOCKED`、0 TDR：55 s → 33 s/图 ≈ **1.67×**（[#99](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/99)） | [#12](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/12) · [#99](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/99) |
| RTX 2070 Laptop 8GB | v2.1.3 通过；首个 Turing 笔记本成功记录，跨芯片同签名推动 >4G 分配修复（未给性能数值） | [#16](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/16) |
| RTX 2070 8GB（开发者自测） | 全链通过（FWSEC → BOOT_DIRECT booter → PLM 全开 → SS0/SS1 读回）；FP32 累加 GEMM 36 → 60–63 TFLOPS（+67~75%），当时需 GSP 模式前置（small-WPR 后不再强制） | [最终结果](docs/evidence/m3-tu106/host-and-final-result.md) |
| RTX 2070 Super Max-Q（笔记本） | 首个 `1ed1` in-OS：同盘两轮 A/B——默认 HIGH staging 必 0x89，`\tx-low-staging.txt` 后全绿；PyTorch FP16 26.63 → 35.15 TFLOPS（**+32%**），FP32 对照持平；Linux 专有驱动下 `UNLOCKED` | [#191](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/191) |
| RTX 2070 SUPER 8GB（台式） | `1e84`：ssdiag `UNLOCKED (override values live)` + Forge Neo Qwen-Image 1024² 端到端跑通（215 W 169.4 s / 219 W 134.8 s，informal）；二次记录 PCIe x16 FP16 56.06 TFLOPS（早前 x8 尝试带宽受限）；无锁定态 A/B | [D#174](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/174) · [D#197](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/197) |
| RTX 2080 8GB | v2.1.8 修复后通过；报告者以 8 轮单变量和与成功机逐位 diff 定位 0x91（未给性能数值） | [#62](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/62) |
| RTX 2080 Super 8GB | 0x91 修复后复测通过：46 → 68 TFLOPS（+47.8%）；该修复链的首个成功验证 | [#14](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/14) |
| RTX 2080 Ti | 同卡精确 A/B：FP16（FP32 累加）持续 58.70 → 94.97 TFLOPS（+62%），每时钟 ×1.80，60 s 浸泡 30,287 次 GEMM、0 停顿、无 TDR/WHEA；FP32/INT8/带宽不变（300 W 墙、GSP 开启） | [#125](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/125) |
| RTX 2080 Ti 22GB 官改（PEX88000 switch） | v2.1.12-rc3、GSP 模式、零 marker；switch 下游（Gen3 x8）EFI 全链绿且 STAGING-FALLBACK 未触发，同引导 ssdiag `UNLOCKED`（PLM 开、canary intact、双 D0）；跨引导 A/B FP16 56.11 → 86.27（**1.54×**，每时钟 2.07×），对照组全平、每瓦 0.344 TF/W；rc3 在 Turing 的首个实机验证。260 W 墙、S3/S4 未测 | [#240](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/240) |
| RTX 3060 12GB | v2.1.11、无核显 H610M；30 s 零写负控后全链绿（PLM ~14.6 ms、POST-FLR 存活、canary intact、POST-GOP 门保持）；双独立 stock 基线范围式 A/B：FP16 1.63–1.76×、BF16 1.80–1.94×、TF32 2.05–2.10×，双 FP32 对照平。**读回未验**（等提权 ssdiag）；113 条描述符远低于 winload 1024 池 | [#238](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/238) |
| RTX 3060 Ti（联想 OEM 整机） | 首个逐精度锁定态 A/B：FP16 30.25 → 56.41（1.86×，按钟 1.96×）、BF16 1.84×、TF32 1.85×，FP32 SIMT 对照 0.95–1.01× 平；锁定态恰为理论峰值的 46.7%——"钳制=恰一半"的正向实证。另有 v2.1.0 全链通过（PLM 翻转读回、跨厂刷映众冰龙 VBIOS） | [#199](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/199) · [#11](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/11) |
| RTX 3070 8GB（台式机） | `2488` 首个实机、官方 v2.1.11、无超频；EFI 全链绿（claim guard 判竞态成功、POST-FLR 存活、canary intact、shadow ROM 重建 verification），完整 loader.log 在档；CLPeak FP16 43.3 → 88.1 / BF16 43.3 → 90.5 TFLOPS；无系统内读回 | [D#234](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/234) |
| RTX 3070 16GB（戴尔 OEM 魔改卡） | EFI 全链绿且读回全在日志（PLM 翻转、SS0/SS1、FLR 后选择器存活、native-GOP 重建）；同机四精度 A/B：FP16 +79.9%、BF16 +78.8%、TF32 +81.2%，FP32 对照 +3.9% 平；解锁后 SM 时钟反而更低＝发射率指纹。卡侧前提：**电源模式须"性能优先"，否则黑屏**；无系统内读回 | [#232](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/232) |
| RTX 3070 Ti（台式机） | v2.1.10 全链 + **进 Windows 保留**（ssdiag 读回 PLM 开、SS 在效）；同脚本 A/B：FP16 33.69 → 71.99（**2.14×**）、BF16 2.09×、TF32 2.20×，FP32/带宽对照平——GA10x TF32 出厂同钳的桌面实测点 | [#194](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/194) |
| RTX 3070 Laptop 8GB | FP16 42.05 → 82.06 TFLOPS；150W VBIOS + 超频环境 | [S12](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318487921761&comment_secondary_id=318487921761) · [截图](docs/community-success.md#s12) |
| RTX 3070 Ti Laptop | WMMA FP16 45.51 → 88.84 TFLOPS；cuBLAS FP16 基本不变 | [S36](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322484248128&comment_secondary_id=322484248128) |
| RTX 3080 10GB | `2206` 首个 Linux 裸机：全链绿 + 系统内 diag `UNLOCKED` 并保持 ≥1.5 h；同会话零写负控 + 同引导 A/B 60.42 → 106.89 TFLOPS（**1.77×**，每 SM 时钟 2.05×，280 W 档 99.67），340 W；无 ssdiag 读回、睡眠未测 | [#230](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/230) |
| RTX 3080 12G LHR | FP32-accum 限速器移除的最干净同形 A/B（同形状同钟 8192³，SM 1740 MHz）：FP16-accum 114.37 / FP32-accum 111.06 TFLOPS，比值 0.971（限速器仍在应约 57）；936 FLOP/clk/SM = 架构 1024 的 91%，350 W 原厂墙未动、无 OC | [D#227](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/227) |
| RTX 3080 20G | **安全启动常开下的首个完整闭环**（shim + 自签 MOK，`.sbat` 手工补节）：TF32 1.84–1.87×、FP16/BF16 1.65–1.74×、FP32 平，视频管线端到端 −30.0% 且**输出逐字节相同**；BF16 GEMM 65 → 110–113（275 W 墙） | [#210](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/210) |
| RTX 3080 Laptop | 自述成功，BF16 约 +33%；无前后绝对值 | [S18](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318503929089&comment_secondary_id=318523189905) |
| RTX 3080 Ti Laptop | v2.1.0 成功自述；另一报告 BF16 45 → 72 TFLOPS，另有超频 | [S04](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322101380288&comment_secondary_id=322138152256) · [S09](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322187811968&comment_secondary_id=322187811968) |
| RTX 3080 Ti 20G（同德原生） | 解锁成功；设备 ID/VBIOS 待回传（同德原生不等于 ES，可能为修卡或 ES 散片，未给性能数值） | [社区汇编](docs/community-reports.md) |
| RTX 3080 Ti（台式机，B850） | 同机同种子三对 PNG 逐字节一致：ComfyUI Krea 2 Turbo INT8 热跑 43.31 → 38.87 s（**−10.3%**）、KSampler −15.0%；B850 首个平台。应用侧层级，无 EFI log/读回，工具版本未记录 | [#231](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/231) |
| RTX 3090 | 无头四卡服务器（ASUS C621E + 断头 BMC）：事务 4/4 全绿（PLM ~72 ms、SS 写读、POST-FLR 存活、canary intact）；交棒后 bootmgr/grub 黑屏定谳为 GOP 句柄序，`673b8b9` 修复、rc3 默认开，`\tx-gop-no-reorder.txt` 可退 | [#228](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/228) |
| RTX 3090 20GB OEM（本人标注） | FP16 77.36 → 115.20 TFLOPS；本人另报睡眠唤醒后失效 | [S46](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322654906480&comment_secondary_id=322654906480) · [截图](docs/community-success.md#s46) |
| RTX 3090 Ti | v2.1.10 免 marker 全链 + **输出哈希级 A/B**（SM 1440→1015 MHz 同功耗做更多功）：BF16 **1.66×**、273 W 降压下 TF32 +58%/FP16 +44%、300 s 稳态 +38%；HWiNFO 对照解锁后无一更热。另有 H3 INT8 工作流同 418.5W，单条总耗时 123.47 → 108.08 秒 | [#195](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/195) · [S25](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322309028240&comment_secondary_id=322309028240) · [截图](docs/community-success.md#s25) |
| RTX 4050 Laptop 6GB | 成功自述；仅解锁后 FP16 39.15 TFLOPS，另有超频设置 | [S34](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322434523792&comment_secondary_id=322434523792) · [截图](docs/community-success.md#s34) |
| RTX 4060 Laptop | v2.1.11、混合输出、内置 ESP 型分区免 U 盘：全链绿 + ssdiag `UNLOCKED`/canary intact；A/B TF32 +81%、FP16 +77–84%、BF16 +78–87%、FP8 58.63 → 103.24（**1.76×**），FP32 对照 −0.3% 平；运行期掉锁以 CUDA context 保活+ASPM 关 6/6 采样 12 min 保持 | [D#229](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229) |
| RTX 4060 Ti 8GB | 首个 8GB `2803` 数据点：读回通过（PLM 开、SS0/SS1、READOUT_1=0）；cuBLAS 4096³ 中位 FP16 45.59 → 77.36（+69.7%）、BF16 45.64 → 77.74（+70.3%）、TF32 20.06 → 41.91（+108.9%），FP32 对照为噪声 | [PR #87](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/87) |
| RTX 4060 Ti 16GB | 两位观众报告成功及生图变快；含华硕 B550M 平台 | [S05](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318384860033&comment_secondary_id=318425336033) · [S50](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318780355665&comment_secondary_id=318780355665) |
| RTX 4060 8GB（形态未说明） | MOSS Image 1024×1536、30 步，约 240 → 200 秒 | [S31](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318678373665&comment_secondary_id=318678373665) |
| RTX 4070 Laptop（`2860` · ASUS TUF F16） | FP16 N=4096：33.296 → 64.005 TFLOPS；另有成功自述；`2860` 同样引导内 EFI 全绿 + ssdiag UNLOCKED（无 A/B） | [S21](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322273213728&comment_secondary_id=322273213728) · [S39](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322525434896&comment_secondary_id=322525434896) · [#202](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/202) · [截图](docs/community-success.md#s21) |
| RTX 4070 台式机 | FP16 61.99 → 76.32–87.82 TFLOPS（150W/200W 条件）；生图 35 → 27 秒 | [S13](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322202417520&comment_secondary_id=322202417520) · [截图](docs/community-success.md#s13) |
| RTX 4070（形态未说明） | Pony 1024²：11.1 → 9.0 秒；Wan2.2 5B / 49 帧：96 → 78.2 秒 | [S44](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318864603793&comment_secondary_id=318864603793) |
| RTX 4070M 魔改卡 | AD106 / 10de:2820；自述更新后成功，FP16 40 → 70（单位未标） | [S02](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322092618224&comment_secondary_id=322120397328) |
| RTX 4070 SUPER | 桥 BME 修复后 replay/unlock 通过，marker、SS0/SS1、FLR 后出口读回正确；cuBLAS 8192 七次中位 FP16→FP32 累加 70.5 → 100.1、BF16 71.0 → 107.0、TF32 35.5 → 48.4，FP16 累加与 FP32 SIMT 对照基本不变（220 W） | [#3](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/3#issuecomment-6434240012) |
| RTX 4070 Ti（华硕 TUF OC） | 本地修改版 v2.1.9 全链读回通过（POST-FLR verified、HANDOFF-OUT 全对）；cuBLAS 8192³：FP16 80.35 → 137.97（1.72×）、BF16 80.44 → 144.13（1.79×），FP32 对照 1.01× | [Discussion #140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140) |
| RTX 4070 Ti SUPER | 含系统侧 UNLOCKED 截图；57.00 → 150.93 TFLOPS 的报告同时超频 | [S07](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318434036593&comment_secondary_id=318434036593) · [S10](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322192703296&comment_secondary_id=322192703296) · [S23](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318588984337&comment_secondary_id=318588984337) · [S51](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318800216993&comment_secondary_id=318800216993) · [截图](docs/community-success.md#s23) |
| RTX 4080 Laptop | 自述 FP16 约 57 → 80 TFLOPS | [S08](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318467714081&comment_secondary_id=318467714081) |
| RTX 4080 16GB | 冷启动一次通过：WPR2 → marker → PLM 翻转 → 四写 → 选择器读回 → FLR 后 AON 存活 → bootmgfw 交棒；两次独立 A/B FP16 4096³ 100.53 → 185.50/185.24（1.85×）、BF16 4096³ 100.37 → 192.18/189.44（1.91×），FP32 对照不变（340 W 上限） | [#53](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/53) · [Discussion #72](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/72) |
| RTX 4080 SUPER | 成功自述、约 1.85×；未提供应用耗时 | [S24](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318597571313&comment_secondary_id=318597571313) |
| RTX 4080 SUPER 32GB 改卡 | 含 TRX40 双卡；BF16 107.1 → 191.1，prefill +16.4%/+19.1%、decode +5.5%。另：SUBSYS `8986` 形态 FP16 1.81×/BF16 1.83×/TF32 1.58×（跨引导对照）、**HVCI 开启下驱动 init 后不回锁** | [S11](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318394280177&comment_secondary_id=318482856705) · [S32](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318683830785&comment_secondary_id=318683830785) · [S43](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322585313104&comment_secondary_id=322585313104) · [#204](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/204) · [待补测上下文](docs/community-success.md#s32) |
| RTX 4090 | 截图 TF32 79.4 → 148.5（单位未标）；本人另报 MOSS BF16 约 +15%–20% | [S40](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322535665616&comment_secondary_id=322535665616) · [S45](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322634742704&comment_secondary_id=322634742704) · [截图](docs/community-success.md#s45) |
| RTX 4090 Laptop（`2757`，BIOS 独显直连） | v2.1.5：重启与断电冷启两次独立成功（HANDOFF 三布尔全对 + ssdiag `UNLOCKED`），同 OS 锁定基线存档；同脚本 A/B BF16 1.53×、TF32 1.47×、FP32 1.000× 对照。v2.1.10/11 在该机 logo 挂死（已翻默认关预载），issue 留开 | [#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198) |
| RTX 5060 Ti 16GB（作为显示主卡） | Blackwell `2d04` 无资产家族映射，双卡机中被安全跳过、系统正常（副卡 4060 Ti 全链通过）；**不能算 5060 Ti 自身的解锁**。自 [#168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168) 起 ssdiag / diag-unlock / EFI SAMPLE 会记录其 FEAT 块与熔丝（只读；门为 PL3-only，3/3 写入被丢），机理与探索现状见 [docs/blackwell-gb20x-status.md](docs/blackwell-gb20x-status.md) | [#56](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/56) · [#168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168) |
| GTX 1080 Ti（旧 EFI 路径负控） | 当时三张均被 EFI loader 跳过（Pascal 非 EFI 事务对象）；Pascal 现由系统内 `--pascal-unlock` 支持：GTX 1080 Ti 28→30 SM，8 卡 10 系服务器 30/30 实测，见 [证据](docs/evidence/gp102-1b06-30sm-ssdiag-0102/README.md) | [#69](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/69) · [证据](docs/evidence/gp102-1b06-30sm-ssdiag-0102/README.md) |
| Tesla V100-SXM2-16GB（负控） | 双卡机经 `tx-select-bdf.txt` 排除，目标卡正常解锁 | [Discussion #140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140) |
| Quadro P600（显示副卡） | X99 无核显双卡形态中作显示副卡，被正确跳过零写入（负控）；目标 3060 12GB 正常解锁 | [Discussion #131](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/131) |
| Quadro RTX 5000 | 报告者列为后续计划，尚无实测结果 | [S01](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318379087793&comment_secondary_id=318379087793) |

### 复现截图示例

点击图片查看来源与测试条件。[完整图集：15 位观众的 22 张图片及说明](docs/community-success.md) · [来源与 SHA-256 索引](docs/evidence/bilibili-2026-11-02/sources.json)。

<table>
<tr>
<td align="center" valign="top" width="50%">
<b>RTX 3060 12GB</b><br>
<a href="docs/community-success.md#s30"><img src="docs/evidence/bilibili-2026-11-02/318661261937-1.png" width="420" alt="RTX 3060 12GB community report"></a><br>
<a href="docs/community-success.md#s30">原图、来源与条件</a>
</td>
<td align="center" valign="top" width="50%">
<b>RTX 3080 10GB / UNLOCKED</b><br>
<a href="docs/community-success.md#s28"><img src="docs/evidence/bilibili-2026-11-02/322392362704-2.png" width="420" alt="RTX 3080 10GB / UNLOCKED community report"></a><br>
<a href="docs/community-success.md#s28">原图、来源与条件</a>
</td>
</tr>
<tr>
<td align="center" valign="top" width="50%">
<b>RTX 4060 Laptop</b><br>
<a href="docs/community-success.md#s16"><img src="docs/evidence/bilibili-2026-11-02/318513166865-1.png" width="420" alt="RTX 4060 Laptop community report"></a><br>
<a href="docs/community-success.md#s16">原图、来源与条件</a>
</td>
<td align="center" valign="top" width="50%">
<b>RTX 4070 Laptop</b><br>
<a href="docs/community-success.md#s21"><img src="docs/evidence/bilibili-2026-11-02/322273213728-1.png" width="420" alt="RTX 4070 Laptop community report"></a><br>
<a href="docs/community-success.md#s21">原图、来源与条件</a>
</td>
</tr>
</table>

## 实战案例

兼容矩阵之外，这几个已闭环的案例展示了本工具背后的工程深度——每个都附完整日志与证据链：

- **魔改 VBIOS 的计算负载 P8 锁（[#90](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/90)）**：2080 Ti 的 EFI 事务被 booter 明文反汇编证明**源码级成功**，Windows 里黑屏低频的真凶却是卡上刷过的 kingpin 类极限测试 BIOS（NV 发给 OEM 超频工作室的跑分特供，带 compute 负载独立 P-state 策略）。识别指纹：`nvidia-smi` 功耗读数远超零售墙。四层误导（判读假阴性/WHEA 硬件疑云/烤机正常/功率电路疑云）逐层剥开，最后一击来自多年改卡经验认出那个数字。→ [五层诊断链](docs/community-reports.md) · [机理开放问题](docs/open-questions.md)
- **X99 + CSM 交棒定律（[#35](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/35)/[#61](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/61)）**："事务全绿但 Windows 落 Code 12"历经四轮结论反转，最终定为交棒 console 归属链定律——与解锁/芯片族/拓扑无关，CSM off 即愈；后被 Zagitta 上游用户在 X99 上独立复现引证。→ [定律全文](docs/faq.md#recovery)
- **雷电解锁 = staging 低位化（[#74](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/74)）**：TB 平台 ≥4 GiB DMA 全链不可达的三死形定位 + 两机两实现单变量实锤，催生 v2.1.8 默认低位 staging（现零反例）。→ [取证矩阵](docs/tu10x-booter-0x91-matrix.md)

逐精度理论提升（简单分类口径；机理推导、三代 SM 架构图与 stressor 工具对账见[理论提升依据](docs/theoretical-uplift.md)）：

| 精度档 | 执行单元 | 出货钳制（RTX 20–40） | 理论上限 |
| --- | --- | --- | --- |
| FP16 · BF16 · TF32（FP32 累加张量路径） | 二~四代张量核 | 半速出货 | **2×** |
| FP8（E4M3/E5M2） | 四代张量核（SM89+） | 半速出货 | **2×** |
| FP16（FP16acc）/ INT8 / INT16 / INT32 / FP32 / FP64 | 张量核 / CUDA 核 / FP64 核 | 无（出厂全速） | 1× |

实际倍数受功耗墙、显存带宽与逐 die 分箱制约（典型 1.5–2×，同频归一化贴近 2×）；CMP 矿卡例外（÷32 全路钳制，上限 32×）。

[完整兼容性矩阵与逐卡实测](docs/compatibility.md)（含 4090M 2757 / Alienware m18 R1 约 2 倍） 

## 开始使用

### 1. 获取工具并检查前置条件

从 [Releases](https://github.com/physicsdolphin/nv-uefi-unlocker/releases) 下载并解压发布包。发布包不附带 NVIDIA 固件，制盘脚本会自动下载指定版本并校验、生成所需文件。

准备一个 FAT32 U 盘，先备份其中的文件。目标机器须使用 UEFI 启动，关闭 Secure Boot，或为 EFI 自签并信任证书（Secure Boot 开启时的路线 A/B/C 与 `make-secureboot-cert` 的 A/B/AB 自动化见 [FAQ Secure Boot](docs/faq.md#secureboot)）。笔记本优先使用独显直连，从系统选择“重启”后进入一次性启动菜单。

**Turing 用户（RTX 20 / GTX 16）：** 2.2.0 起默认 small-WPR（960 KiB 堆）**已移除“必须 GSP 模式”的硬前置**——TU106 台架（本机 2070 为显示输出卡）的系统内验证里，legacy（`EnableGpuFirmware=0`，`GSP Firmware: N/A`）与 GSP-ON 两种驱动栈都接受了解锁终态（legacy 下 stock / 六写 pivot 尾 / 纯 pivot 三种载荷终端均可用；GSP 用 pivot 系终端，六写 stocktail 终端勿用）；此前“legacy 初始化 TDR/Code 43”的矩阵全部产生于大 WPR 几何（回归对照用 `tx.ini` 的 `wpr = big`）。

GSP 仍是经过最多实机验证的推荐路径。若选择 GSP，先在目标 Windows 的管理员 PowerShell 运行一次并重启，确认 GSP 固件已运行后再制盘：

```powershell
.\enable-turing-unlock.ps1
```

选择 legacy 可跳过这一步。Linux Turing 目标同理：small-WPR 下 CPU-RM（`NVreg_EnableGpuFirmware=0`）不再是硬前置（Cyridd 40HX 的 Linux 610/615/620 CPU-RM 三版实测；本项目的系统内 legacy 验证在 TU106 Windows 台架）；仍应检查 [RTD3](docs/faq.md#linux)，避免进入系统后掉电丢失解锁。

### 2. 制作启动 U 盘

在**目标机**（要解锁的机器）的解压目录直接运行：脚本自动识别本机显卡代际，只生成并下载对应固件。脚本会在自身目录与其 `EFI/BOOT/` 子目录两处自动寻找 `BOOTX64.EFI`（发布包 zip 是后一种布局，仓库 checkout 是前一种；两处都没有时报错并列出这两个候选路径）。

Windows PowerShell：

```powershell
.\make-usbroot.ps1
```

Linux / WSL / Git Bash：

```bash
bash make-usbroot.sh
```

在另一台机器上制作时显式指定代际：40 系 `-Family 40`，30 系 `30`，20 系 `20`，16 系（GTX 16 / CMP 30HX / `tu11x`）用 `-Family 16`；**一台机器里有多个代际的卡时把代际逗号并列**（如 `-Family 30,40`，只打这两代、不拖无关资产；跨代含 16 系则如 `-Family 16,30,40`）。`-Family all` 覆盖全部四代（`tu10x,tu11x,ga102,ad102`）。漏掉某一代，那张卡启动时会被跳过并在 `loader.log` 里点名。

20 系 TU10x 制盘时可选两套已钉金标：默认 `-Tu10xPayload all-gates` / `--tu10x-payload all-gates`（12 写，含 SS0/SS1、Gen3/TPC/PMGR PLM 门与 WPR2；`tpc_unlock`/`tpc_lock` 必需），或用 `ss` 选历史 2 写保守金标（`FEAT_PLM`+`WPR2_HI`，host 再写 SS0/SS1；不需要任何额外 PLM 门，但不能与 TPC 阶段同用，否则 loader 在事务前拒绝）。选择结果记录在 `nvuu-stick.json` 的 `tu10x_payload`；40 系没有此选项，固定使用六写默认金标（`FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM`，SHA-256 `703f922c…`，FNV-1a32 `0xbb7366d9`；同时服务 SS/OVR/XVE/ECC 与 SR-IOV 去隐藏）。

30 系 GA102 制盘时可选两套金标：默认 `-Ga102Payload aon-all` / `--ga102-payload aon-all`（44 写 PLM-only all-AON 金标，SHA-256 `632b6828…`，FNV-1a32 `0x96010201`；#686 修复：移除旧 42 写里硬编码的 Quadro/SS0/SS1/witness，旧 42 写曾于 2027-01-02 实机验证 [#660](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/660)；由 `falcgen synth --family ga102 --gate aon-all` / `assets generate-ga102 --golden aon-all` 生成）：打开 GA102 AON 存活的 FEAT/XVE/XP3G/PTRIM/P2P/PMGR 共 44 道 PLM 门（新增 FEAT tail `0x823b04` GFX_SPEED_SELECT、`0x823b08` KFUSE、`0x823b0c`/`0x823b10` GPC reshift、`0x823b18` MEMQUAL、`0x823b1c` SECURITY_MONITOR；`0x823b14` 原厂已 open 故省略），不写任何非 PLM 值；SS0/SS1 与 Quadro 由 loader 在 FEAT 门打开后按配置写（`quadro = false` 生效），供 `ecc` / `rebar_cap` / `sriov` 等 opt-in 臂使用；它**不写** SR-IOV/ReBAR/ECC/row-remap 的值，功能仍由 `tx.ini` 显式开启并读回。也可用 `-Ga102Payload default` / `--ga102-payload default` 显式选择历史场证 1 写 `2a0aa1f8…` 回退金标。选择结果记录在 `nvuu-stick.json` 的 `ga102_payload`。

Windows 需要 PowerShell 5+；Linux 版需要 glibc ≥ 2.34（如 Ubuntu 22.04+ / Debian 12+）。首次生成需要联网，下载或校验失败时先处理错误，不要换固件版本。

生成的文件位于本地 `usbroot/`，其中已含 `EFI/BOOT/BOOTX64.EFI`，且只包含运行所需的文件。把 `usbroot/` 的**内容**复制到 U 盘根目录即可（不要连目录一起拷成 `U:\usbroot\`）。

```text
U 盘（FAT32）
├── EFI/BOOT/BOOTX64.EFI
└── 固件文件（脚本末尾列出的 .bin 文件）
```

保留脚本生成的 `v67-*.bin` 解锁文件。[完整文件清单与用途](docs/faq.md#usb)。

**免手动复制（可选）**：生成完成后脚本会探测本机**现有** FAT32 分区并询问是否一键安装——内置盘上**非引导**的数据 FAT32 分区提示"持久化安装"（此后只从主板一次性启动菜单选择该卷引导，无需 U 盘；部分主板不枚举内置盘 FAT 分区，U 盘仍是通用路径），U 盘上的 FAT32 分区提示"安装到 U 盘"。对陌生目标安装只追加文件：同内容文件跳过，同名异内容文件拒绝整个目标并逐个列出；只有盘根 `nvuu-stick.json` 标明是本项目先前安装的布局时才允许原地升级（覆盖旧文件并清理已淘汰的旧配置/中间产物）。绝不创建/调整/格式化分区、绝不写系统 ESP、绝不添加 NVRAM 启动项。

**内置盘持久化注意**：文件会留在内置盘上，拔掉 U 盘不会恢复原状——不再使用时请删除该数据分区上的本工具布局（至少 `EFI/BOOT/BOOTX64.EFI` 与盘根资产）；该 FAT32 分区在系统内可读写、不受完整性保护，勿让不可信用户或程序改动其内容；固件本身可能自动枚举或记住内置 FAT 卷的启动项（工具不写 NVRAM，但无法阻止固件添加），首次使用后请在固件启动菜单/启动顺序中核对并去掉不需要的条目，之后仍只从一次性启动菜单进入；自行缩容系统盘/新建分区前先备份数据并确认 BitLocker 恢复密钥，分区操作由用户自行完成。两处都没有可用目标时会打印两条路线的准备指引。脚本化场景用 `-NoInstallPrompt` / `--no-install-prompt` 跳过询问，或 `-InstallTo D:\` / `--install-to <挂载点>` 指定已存在的目标。

替换已有 `EFI/BOOT/BOOTX64.EFI` 前先备份。不要复制到系统 ESP，也不需要调整永久启动顺序。完整文件用途、异机制盘、多卡选择和其他选项见 [USB 文件与选项](docs/faq.md#usb)。

不确定机器或驱动状态？先跑一次只读预检：Windows 运行 release 页单独附带的 `ssdiag-x86_64-windows.exe --inventory`（免管理员），Linux 运行 `python3 tools/diag-unlock.py --inventory`（免 root）。它给出家族准入判定（IN-SCOPE/OUT-OF-SCOPE）和已知风险提示（Secure Boot、Turing GSP 模式、特定驱动族回锁等），也是 issue 报告里硬件信息的免手查来源。

### 3. 启动并验证

1. 从固件的一次性启动菜单选择 U 盘。
2. 版本屏按 **空格或回车**运行；其他键或 30 秒不操作会中止事务并交回系统引导器。目标 GPU 暂时黑屏或冻结末帧属正常现象。
3. 等待工具完成并自动链回系统，日志在 U 盘根目录 `loader.log`。
4. Windows 下用 release 页**单独附带的** `ssdiag-x86_64-windows.exe` 检查系统内状态（它不再打进 zip——内含内核驱动、宿主未签名，整包会被部分杀软引擎误报，见 [杀软误报](docs/faq.md#av-fp)），并用相同负载比较解锁前后的性能。Linux 可在源码仓库运行 `sudo python3 tools/diag-unlock.py`。详见 [验证与修复](docs/faq.md#ssdiag)。每次冷启动需要重放。

选了 U 盘一闪回到启动菜单（或直接进系统）、盘上没有 `loader.log`，说明 EFI 根本没被执行——此时也没有任何写入；多数是缺 `EFI/BOOT/BOOTX64.EFI` 或 Secure Boot 还开着，按 [无法启动排查](docs/faq.md#no-boot)逐条核对。

遇到 STOP、异常或黑屏卡死，**同会话不要重试**；完全断电后拔掉 U 盘、不走该一次性启动项（内置盘持久化安装则直接选原系统引导项，或先删除该数据分区上的本工具布局），再按 [恢复说明](docs/faq.md#recovery)检查。

解锁日志全绿、Windows 却起不来（`0xc000009a` 恢复屏）？机制与已默认的修复见 [交棒前的低位内存](docs/handoff-lowmem.md)。

想按“只读 → agitate-only → 真实 TX”分阶段验证或部署？见 [分阶段事务流程](docs/staged-tx-workflow.md)（社区实践；内部常驻形态非官方推荐）。

EFI 事务成功、进系统却没有解锁？**提 issue 前先看 [为什么解锁过的卡一进系统又被锁回去](docs/faq.md#relock)**——多数是平台侧的复位或掉电事件，不是驱动在反制；那一节有判据、该抄日志的哪几行、以及还能做什么。

## 自行构建（可选）

使用发布包可跳过本节。需要 Rust 工具链；Windows 选择 MSVC 版本。在仓库根目录运行：

```text
rustup target add x86_64-unknown-uefi
cargo build --release
cargo efi-tx
```

EFI 程序生成在 `target/x86_64-unknown-uefi/release/loader.efi`。用以下命令制作启动文件（40 系示例；30 系改 `-Family 30`，20 系改 `-Family 20`，16 系显式用 `-Family 16`）：

```powershell
.\release\make-usbroot.ps1 -Family 40 -AssetsExe .\target\release\assets.exe -BootEfi .\target\x86_64-unknown-uefi\release\loader.efi
```

```bash
bash release/make-usbroot.sh --family 40 \
  --assets ./target/release/assets \
  --boot-efi ./target/x86_64-unknown-uefi/release/loader.efi
```
**为什么必须带 `-AssetsExe`/`-BootEfi`（或 `--assets`/`--boot-efi`）**：省略这两个参数时，maker 会改用 `release/` 目录里的**发布随附副本**（只在发版打包时更新）。自行构建后不带参数，maker 可能运行**较旧的资产工具与 EFI**——maker 现在会检测这种过期（`[stale]` 黄色警告并给出正确参数），照警告加上参数即可。

之后按上面的布局复制到 U 盘。[只读诊断、测试与开发说明](docs/faq.md#layout)。

## falcgen：第一性原理 payload 生成器（开发向工具）

> **这是一台"写链进、payload 出"的全自动攻击面生成器。** 输入一行任意 `地址=值` 写链，输出可直接点火的 64000 字节 boot 载荷——帧文法、gadget 地址、canary 纪律、逐 die 帧预算全部由生成器自动解决，人只写政策。
> **对任何 PL0~3 任意层级可写的目标，理论上都能生成对应 payload**——无论 PLM 门把主机写挡在哪一层：落笔路径是签名固件自己在 heavy-secure 层内经熔丝窗写入，PLM 免疫、任意地址落点（3060 台架八类地址全落实证：0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc）。
> **一次引导攻打大量目标**：20 系单包至 **328 写**、30 系 **59 写**、40 系 **6 写** + 门开后宿主侧补写无限量——一次点火 = 整条链，不用循环多次引导。
> 四系 × 三模式矩阵逐格实跑验证、FIELD 状态逐格如实标注：见 [falcgen-manual §4.5](docs/falcgen-manual.md)——宣传语背后每一格都有硅证据或如实标注的空格。

[tools/falcgen](tools/falcgen/README.md) 是本仓库解锁载荷的研究/生成工具链：位置无关
fuc5 解码器 + 窄解释器 + gadget 扫描器 + payload 合成器——只吃解密 booter 明文、
自动推导栈几何，合成逐字节可验证的 V67 载荷（写链是 payload 唯一的政策输入）。
TU102/GA102/AD102 三张金标逐字节复现；GTX 16 系（TU116）是第一个没有上游表、完全
第一性原理产出的 die。各族 SS 解锁链与 AD102 BAR1（2^n 尺寸表）已做成门控预设
（产物被钉 SHA 逐字节自测），逐 die 写数预算（TU102/TU11x=2、GA102=1、AD102=4）
是机械边界，超链硬拒。

**全离线、零 GPU 接触**：synth 不需要任何 NVIDIA 资产；产物与金标不入库；普通解锁
用户不需要这个工具——实机执行始终是独立门控决策。深入阅读：
[falcgen README](tools/falcgen/README.md) · [操作手册](docs/falcgen-manual.md) ·
[门清单与砸烂边界总账](docs/gate-inventory.md)。

## pe-sbat：Secure Boot 路线 B 的原生 `.sbat` 补节器（开发向工具）

[tools/pe-sbat](tools/pe-sbat/README.md) 是零依赖的宿主侧工具：给未签名 loader
追加 shim ≥ 15.3 要求的 `.sbat`、做语义/逐字节校验，并按 shim `generate_hash`
口径打印 MokManager 哈希登记用的 PE image hash。`make-secureboot-cert.ps1`
优先自动探测 `pe-sbat.exe`（找不到才回退 WSL `objcopy`）；bash 用
`--pe-sbat PATH` 可选原生路径。它不签名、不碰密钥/MOK/shim/U 盘/NVRAM，也不接触
GPU/固件；签名仍由 `signtool`/`sbsign` 完成。构建：
`cargo build --release --manifest-path tools/pe-sbat/Cargo.toml`。详见
[立项书与实现记录](docs/development/native-pe-sbat-tool.md)。

## 与 nvoc 配合

本工具解除 Tensor 计算性能限制；[nvoc](https://github.com/Skyworks-Neo/nvoc) 在系统内提供功耗、电压和超频控制，两者可以叠加。

1. 先完成本工具的解锁，在系统内确认状态并记录基准。
2. 按 [nvoc 文档](https://github.com/Skyworks-Neo/nvoc#readme)选择适用于显卡的控制方式。kmd 功耗墙解锁在移动端可用，10/20 系桌面卡的效果尚待验证；`set-volt-rail-limit` 的电压墙控制适用于 10 系及之后 GPU。
3. 用 [cli-stressor-cuda-rs](https://github.com/Skyworks-Neo/nvoc/tree/main/cli-stressor-cuda-rs) 在相同负载下对比，监控功耗、Hot Spot 和限频原因。

组合后功耗和温度可能大幅超过原厂包络，需自行确认散热与供电余量。[组合测试结果与风险说明](docs/faq.md#nvoc-results)。

## 关于作者与团队

作者是一名长期硬件超频与显卡改装爱好者，经手超频魔改维修运维的 NVIDIA 显卡累计超过
数百 块（含大量矿卡与魔改卡），多年从事笔记本、桌面计算机、服务器运维、硬件维修、UEFI BIOS魔改逆向、硬件安全调试；

本项目是与同学一起进行的学生兴趣研究。正因如此，工具的每个写路径
都按"读回验证 + 证据归档"纪律设计，失败场景的恢复手段见
[安全约束与实现边界](docs/faq.md#safety)。

本项目的开发过程使用了 AI 编程助手。与所有代码相同，AI 产出不享受任何
默认信任：事务代码是上游 GPL-2.0 实现的行为级移植，须先通过行为级模拟器
全绿、再经实机读回验证才进入发布——这条规则对人类与 AI 写的每一行代码
一视同仁。

## 参考资料与仓库

本项目是社区工作的直接受益者与衍生者，完整致谢见
[docs/credits.md](docs/credits.md)（按仓库历史中的实际作用核对归类）。

**特别致谢 · 16 系（GTX 16 / CMP 30HX）Windows 接受路径**：

- **[cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker)（rommel193911）**：
  首个把 TU116 / CMP 30HX 的 Windows 接受路径做成可复现实证的公开项目——
  64,000 字节四门 V67 金标（`56e5addb…`，四写
  `DEBUGCTRL_PLM`/`FLOORSWEEP_PLM`/`XVE_B_PLM`/`XP3G_PLM0`，`$r3` 入口 +
  写型 D27 终端）、宿主 volatile fuse-shadow Row-0/1 re-sense（清三个 Gen3
  禁用与七个 `SM_SPEED_SELECT`）、XVE/XP Gen3 策略与 GPU/上游端口 TLS、
  原厂签名复原、clean post-Gen3 FLR 的完整顺序。本项目按 20 系标准把它并入
  主线（行为级独立 Rust 实现，GPL-2.0-only；四个 PLM 门按本项目默认保持
  OPEN、以 clean FLR 为接受判据），未复制其代码或资产。其上游方法学来自
  **[Cyridd/cmpunlocker](https://github.com/Cyridd/cmpunlocker)**；其 README
  推荐的驱动补丁项目为
  **[dartraiden/NVIDIA-patcher](https://github.com/dartraiden/NVIDIA-patcher)**
  （本项目流程不依赖该补丁，仅作生态致谢）。详见
  [credits.md](docs/credits.md) 16 系专节。

**三处单独点名**（完整名单见 [credits.md §6](docs/credits.md)）：

- **[8bit2qubit](https://github.com/8bit2qubit)（PR #5）**：确诊 booter `0x89`
  的真因——GPU 上游 PCI 桥 Bus Master 未使能，设备 DMA 收到 Master Abort——并给出
  修复（`BridgeMaster`：事务前使能、结束原样还原）与第四张验证卡。台式机群体性
  失败之谜由此闭环，该修复至今是每条事务的必备前置。issue #98 的记录勘误也由他
  核对全部 release tag 源码、在同一台机器上双构建重跑后钉死（守卫作用域缺陷引入于
  `4b7e955`，非初版）。见 [bridge-bme 根因记录](docs/bridge-bme-root-cause.md)。
- **[seti9585](https://github.com/seti9585)（#107）**：v2.1.10 起成为默认显示恢复
  路径的 native-GOP console 重建（从本卡影子 Option ROM 提取未改原厂 GOP 并显式
  启动）由其提出——其自有的
  [RTX4080SUPER-Tensor-Core-Unlocker](https://github.com/seti9585/RTX4080SUPER-Tensor-Core-Unlocker)
  先证了机制，其对首版实现的源码复审抓出了 `EFI_DECOMPRESS` 协议结构体的字段错位
  （#128 冻结点真因，`edecba5`）。发布说明同列署名；该方法是行为借鉴、代码独立
  实现（其仓库无许可头）。
- **[cmpunlocker](https://github.com/Cyridd/cmpunlocker)（Cyridd）**：Turing
  无 GSP（CPU-RM）路径的首个双 OS、可复现实证——40HX 用 960 KiB（Windows）/
  1 MiB（Linux）小堆把 WPR 起址抬出原生 ACR 落点；本仓库 2026-11-30 的
  small-WPR 默认化直接以该几何为先验（TU106 attempt8 legacy 系统内接受），
  `wpr = big` 是对这份先验的显式回退口。差距考察与几何对照见
  [docs/turing-cpu-rm-gsp-off-2026-11-30.md](docs/turing-cpu-rm-gsp-off-2026-11-30.md)。
  本仓库还参考了其另一条 CYA/CFG ReBAR 激活路线作为备选
  （`rebar_route = cya_cfg`）；ReBAR Stage B 在 ACPI `_CRS` 之外，也借用其
  DXE GCD 空闲 MMIO 分配探测作为可用放置空间的另一种探测方法；TPC 解锁参考其
  fuse-row re-sense 方法学，并用本仓库 `falcgen` 生成的 12 写 pivot/all-gates
  负载优化攻击预算、稳定解锁流程，厘清 TPC/GPC 的 `[DEF]`/`[OFF]` 屏蔽机制，
  验证并推广到整个 TU10X GPU 家族。

开发期实际研读与引用的仓库已 clone 至本地 `reference/`（不入库），按作用分组：

**事务链母本与一手权威**

- [gpu-unlock](https://github.com/Zagitta/gpu-unlock)（GPL-2.0）——事务链移植母本；
  `unlock_610.c` 逐段对照与 mock 测试蓝本
- [gpu-unlock-ada](https://github.com/JustAResearcher/gpu-unlock-ada)（GPL-2.0）——
  AD10x 四写链源头；28e1 报告（Windroid234）是本项目直接依据，并驱动本项目
  三处判据修正（FBPA `0xffffff0f` 接受、scrubber 非致命、EALREADY 不 FLR）
- [gpu-unlock-bar1](https://github.com/84634E1A607A/gpu-unlock-4090-48g-64g-bar1)——
  AD10x 大 BAR1 参考线（未并入主线）
- [cmp90hx-unlock](https://github.com/WildFlash1st/cmp90hx-unlock)——V67 载荷链源头
- [open-gpu-kernel-modules](https://github.com/NVIDIA/open-gpu-kernel-modules)（MIT）——
  引导路径一手权威：Turing 引导路径四处代际差异（BOOT_DIRECT、portal 直写、
  RM_RISCV_UCODE_DESC v4、FWSEC generic-BL）全部据此考据落进代码
- [AD103_win_unlocker](https://huggingface.co/TOTORONG/AD103_win_unlocker)（TOTORONG）——
  Windows EFI 载具工艺先例（GOP 断连/链式交接/事务日志范式）

**Turing 谱系与定址（0x4096xx FEAT 块）**

- [cmp170hx](https://github.com/Consensus-Protocol/cmp170hx)——PLM 语义、booter
  0x89/0x91 状态码字典与验证方法论
- [cmp50hx-unlock](https://github.com/xrip/cmp50hx-unlock)——Turing 谱系实机闭环
  源头：50HX（TU102）31.7× 实测，40HX/50HX 共用 TU102 booter 归档，是 TU106
  全链可行性的实机依据；FEAT 块 `0x409650/64/6c` 定址亦出自此
- [turing-unlock](https://github.com/nlzy/turing-unlock)（nlzy）——Zagitta kmod
  的 Turing 官方改编（Dell 2080 Ti 22GB，FP16 约 1.6×）；TU102 gadget/栈几何
  表与 GSP IDA 库来源；`TU_FEAT_READOUT 0x409668` 引用源（ssdiag 与 loader
  的 Turing readout 同源）
- [travis-mcdevitt/nv-uefi-unlocker](https://github.com/travis-mcdevitt/nv-uefi-unlocker)——
  本项目下游 fork，其 Turing 成功链记录进入 0x91 取证对照
- [tu102-22g-uefi-unlock](https://github.com/chenxluo/tu102-22g-uefi-unlock)——
  TU102 22G 改装卡 UEFI 方案（22G 支持线的同类对照）

**同类 Windows/UEFI 先行工作**

- [cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker)
  （rommel193911）——TU116 / CMP 30HX 的 Windows 接受路径实测：四门 64 KB
  金标、宿主 volatile fuse-shadow Row-0/1 re-sense、clean post-Gen3 FLR；
  本仓库 16 系标准流程的行为参照与特别致谢对象
- [rtx30-unlock](https://github.com/craftingmod/rtx30-unlock)——Zagitta kmod 的
  Windows/UEFI 移植（GA10x 同类先行）
- [rtx30-unlock-windows-toolkit](https://github.com/Siselea/rtx30-unlock-windows-toolkit)——
  上者的单卡单显伴侣工具
- [rtx3080-unlock-public](https://github.com/rough2515-hub/rtx3080-unlock-public)——
  RTX 3080 10GB UEFI 实验先行（韩文）
- [KohakUnlock](https://github.com/KohakuBlueleaf/KohakUnlock)——Turing 谱系
  （boot-hook 形态）与 4090 Windows/UEFI 的源码优先研究
- [Turing-unlock](https://github.com/haohervchb/Turing-unlock)（haohervchb）——
  2080 Ti（TU102）易失解锁，2026-10-22 单跑成功记录
- [nv_unlock_win](https://github.com/mirabarukaso/nv_unlock_win)——Titan RTX
  Windows 内核例试验（同目标的另一条路）
- [gpuunlock](https://github.com/miounet11/gpuunlock)——4090/4070 Ti SUPER
  合并发行版

**社区下游/伴侣工具（非官方，不背书）**

- [NV-Unlock View](https://github.com/Doc-Brown33/NV-Unlock-View)（Doc-Brown33，MIT）——独立 Windows 图形界面的伴侣工具：封装官方 release / `make-usbroot.ps1` / `ssdiag` 制作与更新启动 U 盘、解析 `loader.log` 与实时读回、按需 Tensor Core 基准和 AI/CUDA 设置；非本项目代码或官方发布，详见 [D#583](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/583)（作者自述硬件实测覆盖 RTX A4000/3060，Turing/Ada 路径待社区验证）。

**寄存器/熔丝侧线**

- [ReBarUEFI](https://github.com/xCuri0/ReBarUEFI)（xCuri0，MIT）——30 系+
  ReBAR 平台侧机制权威（枚举期 hook + PCIe ReBAR 扩展能力）与平台大 BAR
  限制补丁目录；[NvStrapsReBar](https://github.com/terminatorul/NvStrapsReBar)
  是其 Turing fork——推翻本项目此前"Turing BAR1 不可扩"的判断；M1 采样
  PSTRAPS 解码直接依据
- [ga100-fuse-re](https://github.com/ahnguyen17/ga100-fuse-re) ·
  [gpcprobe](https://github.com/matstatman/gpcprobe) ·
  [170hx-rir-tool](https://github.com/lixiangwuxian/170hx-rir-tool)——GA100
  熔丝/RIR 架构（熔丝语义参考线）
- [p104-gen2-unlock](https://github.com/skbskhud/p104-gen2-unlock)——P104 PCIe
  Gen2 链路工具（PCI 配置空间操作参考，与算力解锁正交）
- **CMP 钳制机制史前史**——[FluidX3D #8](https://github.com/ProjectPhysX/FluidX3D/issues/8)
  （2023-10-27，`FP_CONTRACT OFF` 禁 FMA 收缩：按指令类型降发射率的最早
  公开行为学证据）→ [NVIDIA-patcher #73](https://github.com/dartraiden/NVIDIA-patcher/issues/73)
  （2023-12-06，jetcat8848：170HX FP32 0.395→6.285 TFLOPS 15.9× + efuse
  1/2^n 分频假设——九路速率选择器模型雏形，通向 2026 寄存器级破解的源头
  线程）；详见 [docs/credits.md](docs/credits.md) 与
  [theoretical-uplift](docs/theoretical-uplift.md) §2 史前史注脚

**逆向工具链**

- [envytools](https://github.com/envytools/envytools)——envydis（fuc5 Falcon
  反汇编，量产 booter 安全段为密文、需密钥在场才可解）+ nvbios
- [faucon](https://github.com/vbe0201/faucon)——fuc5 反汇编备选（实测解不了
  量产 booter）

**解锁后软件栈适配研究**

- [unlocked-ada-gemm](https://github.com/Harry-Chen/unlocked-ada-gemm)（Harry Chen）
  与[配套博客](https://harrychen.xyz/2026/11/17/unlocked-rtx-4090-gemm-perf/)——
  8×RTX 4090 解锁态的首份系统 GEMM 性能分析：指令级翻倍坐实后端到端 cuBLAS
  仅 +12–34%，根因是 CUDA 库的 kernel 自动选择按出厂半速模型校准（完全静态
  启发式，感知不到解锁态；伪装设备属性无效），库内自带最优 kernel 只是排序
  靠后；按形状实测遍历候选择优（autotune）可回收 FP8 1.17–1.93×、非对称大
  矩阵 FP16/BF16 1.3–1.64×，超大 K 需 CUTLASS swizzle。调优方法与各精度推荐
  配置见其仓库与博客；本项目侧判读见
  [性能 FAQ](docs/faq.md#gain) 与 [theoretical-uplift §7 墙 4](docs/theoretical-uplift.md)

**平台侧伴侣工具（与本项目无关）**

- [gsetupmod](https://github.com/MikeWuPing/gsetupmod)（MikeWuPing，个人使用免费/
  商用联系作者）——UEFI 设置浏览器：解析固件 HII/IFR，把 `SUPPRESS_IF` 隐藏项以
  可编辑形式显示并经 UEFI 变量写回；本项目在丢锁对策（固件 ACPI D3 开关，含隐藏项）
  中引用其定位开关，G614JV 实测与解锁隐藏 BIOS 菜单等效（需 Secure Boot 关闭）。
  见 [FAQ 丢锁一节实例记录](docs/faq.md#relock-acpid3)

许可：**GPL-2.0-only**（`LICENSE`）。NVIDIA 固件与 VBIOS 版权归 NVIDIA，按其
原许可条款从钉版公开包本地再生，不在本仓库分发。

- 原理科普：[专业用户版](https://www.bilibili.com/opus/1264436370549506065) · [入门用户版](https://www.bilibili.com/opus/1264493051219279872)
- TPC核心解锁相关媒体报导（2026-12-24 之后；语言与发布日期随条目标注）：
  - **视频实测与游戏对比**：[NJ Tech「GTX 1650 Stock vs. Unlocked CUDA Cores (+35% FPS BOOST)」](https://www.youtube.com/watch?v=OMZ1aJK0KLU)（EN，2026-12-30） ·
    [NJ Tech「GTX 1650 Stock vs. Unlocked CUDA Cores (896 vs 1024 Benchmark)」](https://www.youtube.com/watch?v=jzzkj_-3fFA)（EN，2026-12-29） ·
    [NJ Tech「RTX 2070 SUPER: Stock vs. Unlocked CUDA Cores (2560 vs 2944 Benchmark)」](https://www.youtube.com/watch?v=rBBm32Pdm-Y)（EN，2026-12-30） ·
    [NJ Tech「RTX 4060 Ti Stock vs. Unlocked CUDA Cores (4352 vs 4608 Benchmark)」](https://www.youtube.com/watch?v=iZKnSbsAaDY)（EN，2026-12-31） ·
    [TechCat「GTX 1650 Unlock: Which €100 Card Hides an RTX 2070?」](https://www.youtube.com/watch?v=5VadDMC2kUI)（EN，2026-12-31） ·
    [Undocumented Behavior「Your GTX 1650 Might Be Hiding an RTX 2070 Chip」](https://www.youtube.com/watch?v=k1hOOPLVhgU)（EN，2026-12-31） ·
    [TechLinked「Your GPU Has Secret Cores」](https://www.youtube.com/watch?v=6kRqlStNnzg)（EN，2026-12-30） ·
    [Gamer Meld「Unlock FREE GPU Cores!」](https://www.youtube.com/watch?v=EA4-cmfLkGs)（EN，2026-12-28） ·
    [Amplify Imagination「NV UEFI Unlocker: GTX 1650 Gains 157% More CUDA Cores」](https://www.youtube.com/watch?v=OK1dHkxOiLc)（EN，2026-12-31） ·
    [Amplify Imagination「NV UEFI Unlocker: RTX 4050 Laptop Gains 512 CUDA Cores」](https://www.youtube.com/watch?v=s72vvU8D7Hk)（EN，2026-12-31） ·
    [Amplify Imagination「Modders Are Unlocking NVIDIA's Hidden GPU Power」](https://www.youtube.com/watch?v=ef5MosaTz6c)（EN，2026-12-30） ·
    [Repo_AI_Review「nv-uefi-unlocker: Free 2.6x NVIDIA RTX Unlock [2026]」](https://www.youtube.com/watch?v=aQ--epfzB2E)（EN，2026-12-31） ·
    [轻兵日记「N卡20系解锁核心！提升多少看你运气！40系也可以」](https://www.youtube.com/watch?v=x_76N7daStY)（ZH，2026-12-30） ·
    [芝士华莱士「多款N卡实现开核：核心数量最高增加20%｜显卡日报12月31」](https://www.youtube.com/watch?v=uarty_fdaOM)（ZH，2026-12-30） ·
    [二哈是個拆家能手「【遠古時代裝機猿】這次開核玩法有成磚的風險嗎？」](https://www.youtube.com/watch?v=mifQCkGzA8w)（ZH，2026-12-30） ·
    [Bilibili「两天前说整组GPC开不了，今天直接被打脸！nv-uefi-unlocker rc6/rc7全系开核最新战报」](https://www.bilibili.com/video/BV1PT2QzpE5B/)（ZH，2026-12-31） ·
    [Bilibili「被老黄刀掉的cuda开核优盘怎么做？4070TiS开核全步骤+踩坑实录」](https://www.bilibili.com/video/BV1Vv2kzGE96/)（ZH，2026-12-30） ·
    [Bilibili「nv-uefi-unlocker-显卡解锁算力工具,覆盖20到40系显卡」](https://www.bilibili.com/video/BV1gz2kzzEp7/)（ZH，2026-12-30） ·
    [InRecord「How Modders Unlocked Hidden Cores Inside Nvidia GPUs」](https://www.youtube.com/watch?v=7cY2b4Mptgk)（EN，2026-12-30） ·
    [The Off The Spec「Hackers Just Unlocked Hidden CUDA Cores on NVIDIA GPUs (Full Guide & Benchmarks)」](https://www.youtube.com/watch?v=d6Njs5v0WEI)（EN，2027-01-01） ·
    [Jitsumi「Free Tool Unlocks Hidden CUDA Cores on Nvidia RTX 40-Series GPUs」](https://www.youtube.com/shorts/3OvvK9lQrek)（EN，2026-12-31） ·
    [Mike Gaming「RTX 4070 SUPER - nv-uefi-unlocker - 256 shaders unlocked - 3.8% performance gained!」](https://www.youtube.com/watch?v=gB-vDme9Uxc)（EN，2026-12-31） ·
    [Inmersión Profunda「Nv Uefi Unlocker: Cómo Desbloquean Núcleos CUDA Ocultos en Tarjetas Nvidia」](https://www.youtube.com/watch?v=Ab-nB_MHuFA)（ES，2026-12-31） ·
    [每日开源要闻「老黄刀法被撤回！GitHub 榜首神器 nv-uefi-unlocker 实测让 GTX 1650 开核变 RTX，免刷 BIOS 算力翻倍！」](https://www.youtube.com/watch?v=50hsO6YRKRY)（ZH，2027-01-01）
  - **国内媒体与社区**：[IT之家「英伟达 GTX 1650 显卡上演“开核”奇迹：成功解锁 RT 与 Tensor 核心，2304 核追平 RTX 2070」](https://www.ithome.com/1/050/665.htm)（ZH，2026-12-31） ·
    [IT之家「AI 开核：英伟达 RTX 40 系列显卡现可解锁隐藏 SM，4090 核心数从 16384 个增至 16896 个」](https://www.ithome.com/1/049/406.htm)（ZH，2026-12-29） ·
    [少数派「三代四系 全民狂欢 N卡开核大赛开始了」](https://sspai.com/post/121968)（ZH，2026-12-30） ·
    [小众软件「破解 RTX 20 和 40 系显卡，不刷 VBIOS 就能开核，提升算力｜nv-uefi-unlocker」](https://www.appinn.com/nv-uefi-unlocker/)（ZH，2026-12-30） ·
    [Chiphell「nv-uefi-unlocker现已支持20系整组关闭GPC解锁和TU10x的16系解锁TensorCore和RTcore」](https://www.chiphell.com/thread-2929578-1-1.html)（ZH，2026-12-30） ·
    [知乎专栏「三代四系 全民狂欢 N卡开核大赛开始了」](https://zhuanlan.zhihu.com/p/2121712507261919549)（ZH，2026-12-30） ·
    [什么值得买「RTX显卡免费开核刷屏：核心最高+20%，功耗墙一瓦没涨」](https://post.smzdm.com/p/a955d660/)（ZH，2026-12-31） ·
    [腾讯新闻「免费工具解锁 GTX 1650 核心：CUDA 内核增至 2304 个」](https://news.qq.com/rain/a/20261231A073J800)（ZH，2026-12-31） ·
    [腾讯新闻「模组开发者成功解锁 RTX 40 系列显卡禁用单元」](https://news.qq.com/rain/a/20261228A0IWPY00)（ZH，2026-12-28） ·
    [阿里云开发者社区「显卡 Tensor 解锁工具 nv-uefi-unlocker 使用教程」](https://developer.aliyun.com/article/1809916)（ZH，2026-12-31） ·
    [掘金「显卡 Tensor 解锁工具 nv-uefi-unlocker 使用教程」](https://juejin.cn/post/7725308084436713491)（ZH，2026-12-31） ·
    [CSDN「nv-uefi-unlocker 工作原理全解：PLM 特权等级与 UEFI 预驱动时窗」](https://blog.csdn.net/gitblog_00104/article/details/170046727)（ZH，2026-12-30） ·
    [什么值得买「N卡开核刷屏：帧率没动，30系倒白捡一倍AI算力」](https://post.smzdm.com/p/a822oz4n/)（ZH，2027-01-01） ·
    [什么值得买「闲置N卡插个U盘就涨算力？开核谁该试、谁千万别碰」](https://post.smzdm.com/p/a822o6rn/)（ZH，2027-01-01） ·
    [什么值得买「开核追平2070的GTX1650：本就装着2070同款芯片」](https://post.smzdm.com/p/az88klq0/)（ZH，2027-01-01） ·
    [巴哈姆特「【討論】GTX1650被開核了，一張原本定位尷尬的卡忽然間變成刮刮樂」](https://forum.gamer.com.tw/C.php?bsn=60030&snA=689521)（ZH-TW，2027-01-01） ·
    [凤凰网科技「英伟达 GTX 1650 显卡上演开核：成功解锁 RT 与 Tensor 核心，2304 核追平 RTX 2070」](https://tech.ifeng.com/c/8zJWRLil1Fh)（ZH，2026-12-31） ·
    [搜狐/IT时代网「GTX 1650 上演开核奇迹 896 核心解锁至 2304 个追平 RTX 2070」](https://www.sohu.com/a/1122563946_121423427)（ZH，2027-01-01）
  - **国际媒体与社区**：[TweakTown「New update to UEFI unlocker successfully unlocks disabled cores on RTX 4090, RTX 4080 and RTX 2080 Ti」](https://www.tweaktown.com/news/115483/new-update-to-uefi-unlocker-successfully-unlocks-disabled-cores-on-rtx-4090-rtx-4080-and-rtx-2080-ti/index.html)（EN，2026-12-30） ·
    [TechPowerUp「"Ada Lovelace" Unlocked: Modders Enable Disabled CUDA Cores on Nvidia GeForce RTX 40 Series」](https://www.techpowerup.com/356194/ada-lovelace-unlocked-modders-enable-disabled-cuda-cores-on-nvidia-geforce-rtx-40-series)（EN，2026-12-29） ·
    [TechPowerUp「NVIDIA GTX 1650 Gets Its Disabled RT and Tensor Cores Back Through a Free Tool」](https://www.techpowerup.com/356276/nvidia-gtx-1650-gets-its-disabled-rt-and-tensor-cores-back-through-a-free-tool)（EN，2026-12-31） ·
    [Tom’s Hardware「Free tool unlocks disabled CUDA cores on RTX 40-series GPUs without a VBIOS flash」](https://www.tomshardware.com/pc-components/gpus/free-tool-unlocks-disabled-cuda-cores-on-rtx-40-series-gpus-without-a-vbios-flash-rtx-4080-hits-rtx-4080-super-core-count-while-rtx-4050-laptop-gains-20-percent-more-cores)（EN，2026-12-29） ·
    [Notebookcheck「Free tool unlocks 256 disabled CUDA cores on the Nvidia GeForce RTX 4080 without a BIOS flash」](https://www.notebookcheck.net/Free-tool-unlocks-256-disabled-CUDA-cores-on-the-Nvidia-GeForce-RTX-4080-without-a-BIOS-flash.1490308.0.html)（EN，2026-12-29） ·
    [Notebookcheck「Free tool unlocks all 2,304 CUDA cores on an Nvidia GTX 1650, as many as the RTX 2070 has」](https://www.notebookcheck.net/Free-tool-unlocks-all-2-304-CUDA-cores-on-an-Nvidia-GTX-1650-as-many-as-the-RTX-2070-has.1492325.0.html)（EN，2026-12-31） ·
    [Wccftech「NVIDIA GeForce RTX 4080 Gets 256 Extra CUDA Cores, Reaching RTX 4080 SUPER Spec」](https://wccftech.com/modder-unlocks-additional-256-cuda-cores-on-nvidia-geforce-rtx-4080/)（EN，2026-12-29） ·
    [VideoCardz「Modders successfully unlock disabled CUDA cores on NVIDIA GeForce RTX 40 GPUs」](https://videocardz.com/newz/modders-successfully-unlock-disabled-cuda-cores-on-nvidia-geforce-rtx-40-gpus)（EN，2026-12-29） ·
    [VideoCardz「Overclocker unlocks all 10,240 CUDA cores on GeForce RTX 4080」](https://videocardz.com/newz/overclocker-unlocks-all-10240-cuda-cores-on-geforce-rtx-4080)（EN，2026-12-30） ·
    [VideoCardz「Gamers are now unlocking CUDA cores to match higher-end GeForce GPUs, one RTX 2060 gains nearly 50% more cores」](https://videocardz.com/newz/gamers-are-now-unlocking-cuda-cores-to-match-higher-end-geforce-gpus-one-rtx-2060-gains-nearly-50-more-cores)（EN，2026-12-31） ·
    [HotHardware「GeForce GTX 1650 Mod Unleashes Hidden RTX Hardware And 157% More Cores」](https://hothardware.com/news/geforce-gtx-1650-mod-unleashes-hidden-rtx-hardware-and-157-more-cores)（EN，2026-12-31） ·
    [Gizmochina「Free tool unlocks all 2,304 CUDA cores on GeForce GTX 1650, matching RTX 2070」](https://www.gizmochina.com/2026/12/31/free-tool-unlocks-all-2304-cuda-cores-on-geforce-gtx-1650-matching-rtx-2070/)（EN，2026-12-31） ·
    [Overclocking.com「NVIDIA: Users Unlock CUDA Cores on GTX 1650 and RTX 4050 Laptop Graphics Cards」](https://en.overclocking.com/nvidia-users-unlock-cuda-cores-on-gtx-1650-and-rtx-4050-laptop-graphics-cards/)（EN，2026-12-31） ·
    [TheFPSReview「Gamers Continue to Post Success Stories in Activating Unused Cores on Older Cards, with One Unlocking the Full TU106 Die on GTX 1650 Matching the RTX 2070」](https://www.thefpsreview.com/2026/12/31/gamers-continue-to-post-success-stories-in-activating-unused-cores-on-older-cards-with-one-unlocking-the-full-tu106-die-on-gtx-1650-matching-the-rtx-2070/)（EN，2026-12-31） ·
    [Quasarzone「UEFI 언라커 업데이트, RTX 4090/RTX 4080/RTX 2080 Ti 비활성 코어 해제 성공」](https://quasarzone.com/bbs/qn_hardware/views/2114610)（KO，2026-12-31） ·
    [GameGPU「nv-uefi-unlocker utility enabled additional SM blocks on GeForce RTX 4090 and RTX 4080」](https://en.gamegpu.com/news/zhelezo/utilita-nv-uefi-unlocker-aktivirovala-dopolnitelnye-bloki-sm-na-geforce-rtx-4090-i-rtx-4080)（EN，2026-12-29） ·
    [Tom’s Hardware「Budget GTX 1650 unlocked to full RTX 2070 core count via USB tool — salvaged TU106 GPU hits up to 3.5X the performance in Cyberpunk 2077 with DLSS, 1.4X without」](https://www.tomshardware.com/pc-components/gpus/gtx-1650-owner-unlocks-full-rtx-2070-core-count-from-salvaged-tu106-silicon-on-budget-card-software-tool-takes-card-from-896-to-2-304-cuda-cores-and-wakes-up-dormant-tensor-cores)（EN，2026-12-31） ·
    [Andro-News「Old GTX 1650 unlocked to RTX 2070 cores」](https://andro-news.com/en/gtx-1650-unlocked-to-rtx-2070-cores-dlss-nv-uefi-unlocker/)（EN，2027-01-01） ·
    [Drone Association Thailand「Unlocking CUDA cores on RTX 40 Series with a free tool」](https://droneth.or.th/en/unlock-cuda-cores-rtx-40-series/)（EN，2027-01-01） ·
    [FPSNews「RTX 4080 et RTX 4090 : nv-uefi-unlocker réactive des CUDA Cores」](https://www.fpsnews.net/hardware/rtx-4080-et-rtx-4090-nv-uefi-unlocker-reactive-des-cuda-cores/)（FR，2026-12-31） ·
    [Reddit r/overclocking「NV UEFI unlocked all 2304 cores on my GTX 1650」](https://www.reddit.com/r/overclocking/comments/1yystgb/nv_uefi_unlocked_all_2304_cores_on_my_gtx_1650/)（EN，2027-01-01） ·
    [Reddit r/overclocking「NV UEFI Unlocker is a nice christmas present」](https://www.reddit.com/r/overclocking/comments/1yyfs5c/nv_uefi_unlocker_is_a_nice_christmas_present/)（EN，2027-01-01） ·
    [Reddit r/overclocking「Has anyone unlocked hidden CUDA cores for RTX 3060…」](https://www.reddit.com/r/overclocking/comments/1yxz0h0/has_anyone_unlocked_hidden_cuda_cores_for_rtx/)（EN，2027-01-01） ·
    [X/ZackShutt「It’s called nv-uefi-unlocker, free on GitHub」](https://x.com/ZackShutt/status/2139015054498336849)（EN，2027-01-01） ·
    [Facebook/Tom’s Hardware「A GeForce GTX 1650 owner has used the free nv-uefi-unlocker tool to enable 2,304 CUDA cores…」](https://www.facebook.com/tomshardware/posts/a-geforce-gtx-1650-owner-has-used-the-free-nv-uefi-unlocker-tool-to-enable-2304/1607923281372084/)（EN，2026-12-31）
- 张量核心UEFI解锁讨论与报导（语言随条目标注）：
  - **视频实测与讲解**：[YouTube/Max Herrera](https://www.youtube.com/shorts/AMhmWjjpgFk)（EN）
    [YouTube/究極完全体ガジェモン](https://www.youtube.com/watch?v=Lc9cadT9Qk0)（JA）
    [YouTube/Kempinator Gaming](https://www.youtube.com/watch?v=TulzjBvbdjo)（EN）
    [YouTube/duffytechnology – overview](https://www.youtube.com/watch?v=y11Pluqoqhg)（EN）
    [YouTube/duffytechnology – full walkthrough](https://www.youtube.com/watch?v=hrw1KBTM1EQ)（EN）
    [YouTube/TechSpark](https://www.youtube.com/watch?v=XowbBF98DW0)（EN）
    [YouTube/true visuals](https://www.youtube.com/watch?v=I77YCGEurxk)（EN，RTX 3060 vs 5050 ComfyUI 实测）
    [YouTube/Jake Bonbrake](https://www.youtube.com/watch?v=gzw_DaTXSQ4)（EN，1.4万+ 次观看）
    [YouTube/Dofu AI](https://www.youtube.com/watch?v=O8pV33e3_AY)（EN）
    [YouTube/Swarowsky Tech](https://www.youtube.com/watch?v=4IJes3iL2Os)（EN，1万+ 次观看）
    [YouTube/Star_Owal](https://www.youtube.com/watch?v=uOJfnTNOm1U)（ZH-TW）
    [YouTube/terminal-max（Shorts）](https://www.youtube.com/shorts/Uu8vnPtKroM)（EN）
  - **中文媒体与社区（含港台）**：[HKEPC](https://www.hkepc.com/27140/)（ZH-HK）
    [游民星空 GamerSky](https://www.gamersky.com/news/202611/2238729.shtml)（ZH）
    [滄者極限 Coolaler](https://www.coolaler.com/nv-uefi-unlocker-%E8%AE%93-rtx-20-30-40-%E9%A1%AF%E5%8D%A1-ai-%E6%95%88%E8%83%BD75%EF%BC%8C%E5%85%8D%E5%88%B7-vbios/)（ZH-HK）
    [XFastest](https://news.xfastest.com/169478/nvidia-rtx-20%ef%bc%8f30%ef%bc%8f40-%e9%a1%af%e5%8d%a1%e9%96%8b%e6%ba%90-uefi-%e5%b7%a5%e5%85%b7%e8%a7%a3%e9%8e%96-ai-%e7%ae%97%e5%8a%9b%ef%bc%9artx-4060-%e7%ad%86%e9%9b%bb-fp16-%e6%b8%ac%e8%a9%a6/)（ZH-HK）
    [GameApps.hk](https://www.gameapps.hk/news/71358/nvidia-rtx-gpu-uefi-unlocker-ai-performance-boost/)（ZH-HK）
    [HyperAI 超神经](https://hyper.ai/cn/stories/e969128a0f35dc33e44aeee493d8a16a)（ZH）
    [电玩帮](https://www.vgover.com/news/243692)（ZH） ·[夢想數位工坊](https://dreamdigi.tw/35957-2/)（ZH-HK）
    [WORLDTECH](https://worldtech.news/story/cluster:99a2191612e071705d677715e85a108e87a0c329b66b40e4d2b79d07284014b8?lang=zh)（ZH）
    [搜狐](https://m.sohu.com/a/1095783758_163726)（ZH） ·[网易](https://www.163.com/dy/article/LAM8N7DS05527PMU.html)（ZH）
    [网易](https://www.163.com/dy/article/LALVCN6L0556OH4N.html)（ZH）
    [TechNews 科技新報](https://technews.tw/2026/11/02/open-source-usb-tool-unlocks-nvidias-half-speed-gpu-ai-limiter-on-windows/)（ZH-HK）
    [電腦王阿達](https://www.kocpc.com.tw/archives/701745)（ZH-HK） ·[腾讯新闻](https://view.inews.qq.com/a/20261101A0AMKJ00)（ZH）
    [AHAN 格點全球](https://news.ahan.net/article/55430)（ZH）
    [知乎专栏「国人开源RTX 显卡解锁工具：AI 性能最高提升2.6 倍」](https://zhuanlan.zhihu.com/p/2100883316778053689)（ZH）
    [知乎专栏「RTX显卡算力提升75%！老黄的算力枷锁，被一张U盘破解了」](https://zhuanlan.zhihu.com/p/2100646007063236973)（ZH）
    [知乎问答「开源工具称不改驱动可解锁RTX 显卡75%算力」](https://www.zhihu.com/question/2100561991928760186/answer/2100657469844370279)（ZH）
    [搜狐「无需刷BIOS！开源工具NV UEFI Unlocker发布」](https://www.sohu.com/a/1095795487_100111861)（ZH）
    [搜狐「开发者发布NV UEFI Unlocker工具解锁NVIDIA显卡AI算力」](https://www.sohu.com/a/1095793774_122066678)（ZH）
    [凤凰网「RTX 20/30/40显卡一键提升75%性能！不刷BIOS、不改驱动」](https://feng.ifeng.com/c/8xhitqODZUN)（ZH）
    [新浪财经](https://finance.sina.cn/stock/jdts/2026-11-01/detail-inixfvpr2855473.d.html)（ZH）
    [360game](https://360game.360.cn/article/content?id=6ae7488ae1b470df104a7375)（ZH）
    [完美下载「nv-uefi-unlocker 解锁RTX 张量单元限速」](https://tech.wmzhe.com/article/nv-uefi-unlocker-tensor-unlock.html)（ZH）
    [宝藏星球屋](https://cbge.top/archives/196307)（ZH） ·[Cool3c 電腦王](https://www.cool3c.com/article/253681)（ZH-TW）
    [什么值得买「你的RTX一直"虚标半速"？这张U盘撬开了老黄的算力锁」](https://post.smzdm.com/p/aqrzlpev/)（ZH）
    [搜狐/简明科学指南「RTX显卡性能提升75%」](https://m.sohu.com/a/1096476767_120573081)（ZH）
    [UNIKO's Hardware](https://unikoshardware.com/2026/11/nv-uefi-unlocker-ai-compute.html)（ZH-TW）
  - **国际媒体与社区**：[TechPowerUp](https://www.techpowerup.com/354316/new-uefi-tool-lifts-nvidias-tensor-cap-on-rtx-20-to-40-series-cards-in-windows?type=Tools)（EN）
    [Wccftech](https://wccftech.com/new-nvidia-uefi-gpu-unlocker-brings-up-to-75-higher-ai-compute-performance-to-rtx-20-30-40-series-gpus-on-windows/)（EN）
    [NotebookCheck](https://www.notebookcheck.net/UEFI-level-pre-driver-Nvidia-GPU-unlocker-now-available-for-RTX-2xxx-3xxx-and-4xxx-GPUs-on-Windows-and-Linux.1438153.0.html)（EN）
    [Tom's Hardware](https://www.tomshardware.com/pc-components/gpus/open-source-usb-tool-unlocks-nvidias-half-speed-gpu-ai-limiter-on-windows-lifts-gpus-fp16-math-performance-up-to-65-percent-uefi-unlocker-covers-rtx-20-30-and-40-series-desktops-and-laptops)（EN）
    [VideoCardz](https://videocardz.com/newz/modders-create-automated-tool-to-unlock-ai-performance-on-nvidia-geforce-rtx-20-30-and-40-series-gpus)（EN）
    [Guru3D](https://www.guru3d.com/story/modders-report-up-to-higher-ai-compute-on-geforce-rtx-20-30-and-40-cards/)（EN）
    [Frandroid](https://www.frandroid.com/marques/3306125_ce-logiciel-debride-les-nvidia-geforce-rtx-20-30-et-40)（FR）
    [Mezha Media](https://mezha.net/eng/news/mezha-2ffa1478104cdc175bc0e096_uefi_pre-driver_nvidia/)（EN；[中文版](https://mezha.net/ch/news/mezha-2ffa1478104cdc175bc0e096_uefi-pre-driver-nvidia-gpu-unlocker/)）
    [Digg](https://digg.com/tech/vfyuouiy)（EN） ·[HotRepo](https://hotrepo.ai/physicsdolphin/nv-uefi-unlocker)（EN）
    [HardwareCooking](https://www.hardwarecooking.fr/nv-uefi-unlocker-tensor-cores-rtx-20-30-40-windows/)（FR）
    [Playground.ru](https://www.playground.ru/misc/news/novaya_utilita_pozvolyaet_uvelichit_proizvoditelnost_videokart_nvidia_rtx_do_75_v_zadachah_ii-1886614)（RU）
    [FanaticosDelHardware](https://fanaticosdelhardware.com/nv-uefi-unlocker-multiplica-hasta-265-veces-el-rendimiento-tensor-de-las-geforce-rtx-en-windows/)（ES）
    [OMGPU](https://www.omgpu.com/nvidia-luefi-gpu-unlocker-dope-de-75-lia-des-rtx-20-a-40-sur-windows/)（FR）
    [PauseHardware](https://pausehardware.com/nvidia-tensor-rtx-debridees-sous-windows/)（FR）
    [Gaming-ST](https://gaming-st.com/gpu/nv-uefi-unlocker-windows-rtx20-30-40-tensor-unlock/)（JA）
    [GECID](https://ua.gecid.com/news/novij_nstrument_podvoyu_produktivn_st_tenzornih_yader_dlya_v_deokart_rtx_20_40_u_windows/)（UK）
    [GPU-Unlock.net](https://gpu-unlock.net/windows)（EN） ·[IT-SVR](https://it-svr.com/svrforum-news-3234984/)（KO）
    [ShiftDelete](https://shiftdelete.net/en/nv-uefi-unlocker)（EN）
    [GizNewsDaily](https://giznewsdaily.com/nvidia-gpu-unlocker-at-uefi-pre-driver-level-released-for-rtx-2xxx-4xxx/)（EN）
    [PixLib](https://pixlib.ru/article/nv-uefi-unlocker-kak-uskorit-tenzornye-yadra-rtx-do-75-v-zadachakh-ii)（RU）
    [ShiftDelete 论坛](https://shiftdelete.net/forum/konular/eski-rtx-kartlara-yapay-zeka-takviyesi-nv-uefi-unlocker.5000006)（TR）
    [Telset.id](https://telset.id/laptop-pc/tool-usb-unlock-tensor-nvidia-rtx-20-30-40-tanpa-flash-vbios/)（ID）
    [Silicon Report](https://www.siliconreport.com/open-source-uefi-tool-unlocks-nvidia-gpu-tensor-performance)（EN）
    [Kantan.News](https://kantan.news/news/new-uefi-tool-removes-ai-speed-limitation-on-nvidia-graphics-cards)（EN）
    [digitalcitizen.life](https://www.digitalcitizen.life/new-nvidia-gpu-unlocker-boosts-rtx-20-30-and-40-series-ai-performance-by-up-to-75-on-windows/)（EN）
    [PC Test Bench](https://www.pctestbench.com/nv-uefi-unlocker-rtx-tensor-windows/)（EN）
    [Hooshware](https://hooshware.net/news/7b49fb54-b7ab-4779-b799-01958b7601c9)（EN）
    [XenoSpectrum](https://xenospectrum.com/en/nvidia-uefi-windows-tensor-unlock/)（EN）
    [HardwarePremium](https://www.hardwarepremium.com/noticias/78275/uefi-nvidia-desbloqueador-rtx-2000-3000-4000/)（ES）
    [Shahrsakhtafzar](https://www.shahrsakhtafzar.com/fa/news/graphic-card/62809-nvidia-geforce-rtx-tensor-unlock-windows-tool)（FA）
    [DicasPC](https://dicaspc.com.br/noticias/nv-uefi-unlocker-libere-ate-75-mais-ia-na-sua-rtx/)（PT-BR）
    [Diario da Midia](https://diariodamidia.com.br/autor/thiago-nogueira)（PT-BR）
    [ProfesionalReview](https://www.profesionalreview.com/2026/11/01/nv-uefi-unlocker-75-mas-rendimiento-ia-rtx-20-30-40/)（ES）
    [the9.pro](https://news.the9.pro/pt/models/nv-uefi-unlocker/)（PT-BR）
    [TrashExpert](https://trashexpert.ru/news/hardware-news/rtx-uefi-usb-tensor-unlocker-windows)（RU）
    [PBX Science](https://pbxscience.com/open-source-nv-uefi-unlocker-lifts-tensor-core-limits-on-rtx-20-30-and-40-gpus-with-gains-of-up-to-75-in-tests/)（EN）
    [Fosswire](https://fosswire.org/news/open-source-nv-uefi-unlocker-tool-removes-nvidia-tensor-limi)（EN）
    [SECNews](https://www.secnews.gr/en/745864/geforce-rtx-tensor-unlock/)（EN）
    [zod.kr](https://zod.kr/news/8983775)（KO）
    [ソフトアンテナ](https://softantenna.com/blog/nvidia-geforce-ai-performance-unlocker/)（JA）
    [Modders Inc](https://www.modders-inc.com/uefi-gpu-unlocker-rtx-windows/)（EN）
    [Pureinfotech](https://pureinfotech.com/nvidia-gpu-ai-performance-unlocker-rtx-20-30-40/)（EN）
    [remio](https://www.remio.ai/post/nvidia-tensor-unlock-reaches-windows-through-a-bootable-usb-tool)（EN）
    [Sesame Disk](https://sesamedisk.com/nvidia-rtx-20-30-40-firmware-linux-ai/)（EN）
    [Technwz](https://technwz.com/nvidia-gpu-unlocker-fp16-windows/)（EN）
    [IndieRaiders](https://indieraiders.com/en/products/nv-uefi-unlocker-5949)（EN）
    [PCGH 主站](https://www.pcgameshardware.de/Grafikkarten-Grafikkarte-97980/News/Nv-Uefi-Unlocker-Modder-schalten-zusaetzliche-KI-Leistung-bei-aelteren-Geforce-GPUs-frei-1558504/)（DE）
    [overclocking.com](https://overclocking.com/nv-uefi-unlocker-libere-puissance-ia-rtx-20-30-40/)（FR）
    [geekus.fr](https://geekus.fr/projets/nv-uefi-unlocker/)（FR）
    [LaRevueGeek](https://www.larevuegeek.com/articles/actualites-geforce-rtx-cet-outil-sur-cle-usb-debloque-certains-calculs-ia-sous-windows-article151918)（FR）
    [PCNews.ru](https://pcnews.ru/news/nv_uefi_unlocker_dla_windows_povysaet_ii_proizvoditelnost_rtx_20_rtx_30_i_rtx_40_do_75-1852242.html)（RU）
    [insidepc.tech](https://insidepc.tech/news/hardware-news/nv-uefi-unlocker-rtx-windows-tensor-unlock)（RU）
    [newgadget.club](https://newgadget.club/vidkrytyi-uefi-instrument-znimaie-polovynnyi-ai-limiter-na-gpu-nvidia-u-windows/)（UA）
    [streberi.rs](https://www.streberi.rs/nv-uefi-unlocker-do-75-vise-ai-performansi-na-rtx-20-30-40/)（SR）
    [Vmodtech](https://www.vmodtech.com/th/news/modder-nv-uefi-unlocker)（TH）
    [ChatNews.id](https://chatnews.id/nv-uefi-unlocker-gpu-nvidia)（ID）
    [KOCPC 英文版](https://en.kocpc.com.tw/archives/26737)（EN）
  - **论坛与社交平台讨论**：[Reddit](https://www.reddit.com/r/overclocking/comments/1xj5jp3/new_uefi_gpu_unlocking_tool_revealed_for_windows/)（EN）
    [PCGH Extreme 论坛](https://extreme.pcgameshardware.de/threads/nv-uefi-unlocker-modder-schalten-zusaetzliche-ki-leistung-bei-aelteren-geforce-gpus-frei.679185/)（DE）
    [eTeknix](https://www.eteknix.com/nv-uefi-unlocker-boosts-ai-performance-by-up-to-75-on-rtx-20-30-and-40-gpus/)（EN）
    [X/RoundtableSpace](https://x.com/RoundtableSpace/status/2115749232980140458)（EN）
    [X/Pirat_Nation](https://x.com/Pirat_Nation/status/2116303886604739008)（EN）
    [DNS Club](https://club.dns-shop.ru/amp/digest/187732-instrument-nv-uefi-unlocker-povyishaet-ii-proizvoditelnost-kart/)（RU）
    [Facebook/PCMR HUB](https://www.facebook.com/PCMRHUB/posts/nv-uefi-unlocker-is-an-open-source-uefi-level-pre-driver-tool-that-removes-nvidi/1546978424130406/)（EN）
    [Facebook/ComfyUI 群组](https://www.facebook.com/groups/comfyui/posts/1122947967144569/)（EN）
    [X/NFT_Chen](https://x.com/NFT_Chen/status/2116389085682241717)（ZH）
    [Instagram](https://www.instagram.com/p/DfKvpmvgUoO/)（ZH-HK）
    [X/xiax0603](https://x.com/xiax0603/status/2116550883018494257)（ZH）
    [WindowsForum](https://windowsforum.com/news/nv-uefi-unlocker-lifts-rtx-20-30-and-40-tensor-core-limits-ai-gains-and-secure-boot-risks.450453/)（EN）
    [Hacker News](https://news.ycombinator.com/item?id=50272846)（EN）
    [Facebook/老N顯示卡](https://www.facebook.com/61579313407097/posts/122190692660977113/)（ZH-HK）
    [Facebook/Coolaler 粉絲團](https://www.facebook.com/coolalerfans/posts/1706720778130729/)（ZH-HK）
    [FreeLLM](https://freellm.vip/sites/nv-uefi-unlocker)（EN）
    [Facebook/Fier De Mon PC](https://www.facebook.com/FierDeMonPC/posts/1457447876541008/)（FR）
    [Quasar Zone](https://quasarzone.com/bbs/qn_hardware/views/2085634)（KO）
    [GiggleHD](https://gigglehd.com/gg/hard/19358883)（KO）
    [Global Computer Community](https://globalcomputercommunity.com/index.php?/forums/topic/75-nv-uefi-unlocker-tensor-caps-lifted-in-windows-but-watch-the-board-power/)（EN）
    [Inven](https://www.inven.co.kr/board/party/6292/2046)（KO）
    [巴哈姆特「RTX 20／30／40 系列『AI 算力解鎖』整理」](https://forum.gamer.com.tw/C.php?bsn=85831&snA=66)（ZH-TW，持续更新帖）
    [Threads/so_budget_pc](https://www.threads.com/@so_budget_pc/post/DfRoUFpk_iA/)（ZH-TW）
    [Threads/PCDIY!](https://www.threads.com/@pc_market/post/DfPj-cQk4Kg/)（ZH-TW）
    [Threads/5min_ai](https://www.threads.com/@5min_ai/post/DfQgHJwmM9Q/)（ZH-TW，RTX 4060 笔电实测）
    [Instagram/PCDIY!](https://www.instagram.com/p/DfPj-eCE-HJ/)（ZH-TW）
    [Facebook/HKEPC](https://www.facebook.com/hkepc/posts/1573603334784893)（ZH-HK，2080+ 回应）
    [Facebook/唐電電腦](https://www.facebook.com/TangComputer/posts/1749128727213602)（ZH-TW）
    [Facebook/Vibe Coding Taiwan（3080Ti 实测）](https://www.facebook.com/groups/vibecodingtaiwan/posts/1102733862615084/)（ZH-TW）
    [X/hkepcmedia](https://x.com/hkepcmedia/status/2116590211350335552)（ZH-HK）
    [Reddit/r/DIY_Geeks](https://www.reddit.com/r/DIY_Geeks/comments/1xlbyh8/opensource_nv_uefi_unlocker_lifts_tensor_core/)（EN）
    [Reddit/r/NewMaxx](https://www.reddit.com/r/NewMaxx/comments/1xjratw/new_uefi_tool_lifts_nvidias_tensor_cap_on_rtx_20/)（EN）
    [Reddit/r/fosswire](https://www.reddit.com/r/fosswire/comments/1xl79do/opensource_nvuefiunlocker_tool_removes_nvidia/)（EN）
    [Reddit/r/Amd_Intel_Nvidia](https://www.reddit.com/r/Amd_Intel_Nvidia/comments/1xf014g/modders_unlock_hidden_ai_performance_on_nvidia/)（EN）
    [Reddit/r/LocalLLaMA「GPU unlocks (FP32 accumulation)」](https://www.reddit.com/r/LocalLLaMA/comments/1xgaapw/gpu_unlocks_fp32_accumulation_why_can_it_be/)（EN）
    [X/Pureinfotech](https://x.com/Pureinfotech/status/2117291128051700105)（EN）
    [X/qwerty__cs](https://x.com/qwerty__cs/status/2116136655719371131)（EN）
    [Instagram/ufd_tech](https://www.instagram.com/reel/De-ToVCgoRJ/)（EN，12万+ 赞）
    [Instagram/moddersinc](https://www.instagram.com/p/DfPiPqrG1CO/)（EN）
    [Instagram/code_signals](https://www.instagram.com/p/DfNV9ywFWPG/)（EN）
    [Instagram/classified.ai](https://www.instagram.com/reel/DfhO_Axgs2-/)（EN）
    [Guru3D 论坛帖](https://forums.guru3d.com/threads/modders-report-up-to-75-higher-ai-compute-on-geforce-rtx-20-30-and-40-cards.462390/)（EN）
    [Reddit/r/tomshardware](https://www.reddit.com/r/tomshardware/comments/1xl6s42/opensource_usb_tool_unlocks_nvidias_halfspeed_gpu/)（EN）
    [Reddit/r/HighVRAMHardwareWatch](https://www.reddit.com/r/HighVRAMHardwareWatch/comments/1xltzjg/opensource_usb_tool_unlocks_nvidias_halfspeed_gpu/)（EN）
    [Facebook/Tom's Hardware](https://www.facebook.com/tomshardware/posts/an-open-source-uefi-tool-nv-uefi-unlocker-lifts-nvidias-tensor-rate-cap-on-rtx-2/1542242557940157/)（EN）
    [Threads/@pzman3d](https://www.threads.com/@pzman3d/post/Df8zQyikyuj/)（ZH-TW）
  - **个人实操与独立记录**：[小萝卜の博客「在NVIDIA显卡上解锁FP16算力」](https://www.milobo.moe/2026/1966/)（ZH，个人实践记录）
    [bailu974「Secure Boot 笔记本实操记录」](https://github.com/bailu974/nv-uefi-unlocker-on-SecureBoot)（ZH，卡键补丁 + Insyde 按文件信任 + ESP 驻留部署）
    [shisa84「RTX 3060 解锁 vs RTX 5050：ComfyUI 实测」](https://shisa84.github.io/rtx3060-unlocked-vs-rtx5050-comfyui/)（EN，v2.1.11 实操指南 + 三工作流时间/能耗 A/B）
    [GitCode 博客「解锁后黑屏或蓝屏怎么办？恢复与排障完整指南」](https://blog.gitcode.com/bf3d0aaaa2d69cfd458f5cdbf0942826.html)（ZH，排障向）
    [Bilibili「RTX 3080 Ti算力解锁— 全流程与注意事项」](https://www.bilibili.com/opus/1266090375307591685)（ZH，观众实践记录）
    [GitCode 博客「nv-uefi-unlocker 的社区谱系与技术致谢」](https://blog.gitcode.com/378fd52307292b3b145d70b50deba70b.html)（ZH）
    [CSDN 博客「解锁后如何确认生效？性能验证全攻略」](https://blog.csdn.net/gitblog_00215/article/details/161440400)（ZH）

## Star History

<a href="https://www.star-history.com/?repos=physicsdolphin%2Fnv-uefi-unlocker&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&legend=top-left" />
 </picture>
</a>
