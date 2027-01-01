# 研究索引

[文档导航](../README.md) · [归档](../archive/README.md) · [原始证据](../evidence/)

本目录收存专题研究、机制分析和历史报告。另有一批研究文档因被 `evidence/` 中的记录直接引用，必须保留在 `docs/` 根目录；这里一并列出，查找时不必先猜它在哪里。

## 本目录

### 平台、实机与方案评估

- [RTX 4060 Ti（AD106, 10de:2803）ASUS Z790 Windows 解锁报告](ad106-asus-z790-windows-unlock.md)
- [RTX 4060 Laptop（10de:28e0）Windows UEFI 预驱动四写解锁](ada28e0-uefi-report.md)
- [CMP PCIe Gen2 / SM 开核 / AD102 BAR1+L2 功能评估](cmp-gen2-sm-unlock-assessment.md)
- [S3 / Thunderbolt / USB4 / eGPU 调研](s3-tb-egpu-research.md)
- [FFS（DXE driver）形态可行性调研](dxe-driver-ffs-feasibility.md)

### Booter、引导链与工具方法

- [EFI 内存图描述符数量上限的跨引导链调研](bootloader-memmap-limits.md)（[English](bootloader-memmap-limits.en.md)）
- [六写文法的终端继承：GA102/AD102 与 TU10x 的差异](six-terminal-inheritance-2026-12-03.md)
- [TU10x booter NS 桩反汇编与 mailbox/EXCI 语义](tu10x-booter-nsstub-disasm.md)
- [TU10x 成功实现 × main 差分清单](tu10x-c-parity-diff.md)
- [第三轮：全量失败案例复核与 booter 安全段语义图](tu10x-round3-conclusions.md)

### 寄存器、家族对照与外部实现

- [GA102（10de:2208）Full BAR0 AON PLM Census 与 ECC/XVE 记录](ga102-ecc-xve-aon-report.md)
- [THERM 块寄存器记载与证据分级](therm-block-registers.md)
- [TOTORONG AD103_win_unlocker 对照](totorong-comparison.md)

## 根目录稳定路径的研究

这些文档仍从 `docs/` 根目录链接，以保持 `evidence/` 回链、README 引用和既有书签有效。

### Turing / TU10x

- [TU10x booter 0x91 成败矩阵与缺口清单](../tu10x-booter-0x91-matrix.md)
- [Pivot 重排研究](../pivot-research.md)
- [Fuserow appendable-FF 记录文法](../fuserow-ff-grammar.md)
- [FUC4 GP102 SEC2 bootloader 审计](../fuc4-gp102-sec2-audit.md)
- [Booter 安全段 RE 钥匙链与状态码结构](../booter-secure-re-keychain.md)
- [链条分步对照：本项目 / TOTORONG / Linux kernel](../chain-walkthrough.md)
- [Turing 无 GSP（CPU-RM）交棒考察](../turing-cpu-rm-gsp-off-2026-11-30.md)

### Pascal GP104

- [GP104（GTX 1070, 10de:1b81）解锁研究状态](../pascal-gp104-status.md)
- [Pascal GP104 启动链与特权模型](../pascal-gp104-boot-chain.md)
- [Pascal GP104 冷值与基线](../pascal-gp104-cold-values.md)
- [Pascal GP104 熔丝与功能开关语义参考](../pascal-gp104-fuse-reference.md)
- [GP104 熔丝全表](../pascal-gp104-fuse-catalog.md)
- [GP104 GPC2 GPCCS IMEM 缺陷与复位层级](../pascal-gp104-gpc2-defect.md)
- [Pascal GP104 研究方法与复现](../pascal-gp104-methods.md)
- [Pascal GP104 开放问题与关闭路径](../pascal-gp104-open-questions.md)

### ACPI、平台与现场分析

- [ACPI 断轨路径自动识别研究](../acpi-autoscan-study.md)
- [ACPI 补丁：从整方法 no-op 到精细手术](../acpi-patch-fine-grained-surgery.md)
- [ASUS GHelper 热切换的 ASUS WMI ACPI 逆向](../asus-gpu-hotswitch-research.md)
- [混合模式 D3 回锁研究：Legion Y9000K 2022](../hybrid-d3cold-relock-research.md)
- [Y9000K 2022 纯核显热切换与 D3 档分析](../y9000k-331-hotswitch-d3-analysis.md)
- [Booter status 0x89 根因：GPU 上游 PCI 桥 Bus Master](../bridge-bme-root-cause.md)
- [Blackwell（GB20x / RTX 50）为什么不能解锁](../blackwell-gb20x-status.md)

## 阅读顺序

1. 先看对应家族的**状态文档**与**开放问题**（例如 [GP104 状态](../pascal-gp104-status.md)、[开放问题清单](../open-questions.md)），再展开机制研究。
2. 机制结论要回到 [evidence/](../evidence/) 找原始读回、日志和复现记录；没有读回/负控的结论不应当作已验证事实。
3. 已被取代的旧协议与阶段性调研见 [归档索引](../archive/README.md)。新增研究放本目录；不要移动根目录稳定路径文档，除非同时更新 `evidence/` 引用。
