# 文档导航

[中文](README.md) | [English](README.en.md) · [项目 README](../README.md) · [FAQ](faq.md) · [兼容性矩阵](compatibility.md) · [Wiki 导航](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki)

本目录是仓库的权威文档。按任务先看下表；深度机制、研究记录和逐卡证据再进入对应索引。版本敏感内容、安全约束和恢复流程以仓库文档为准。

## 我想……

| 我要做什么 | 先看 |
| --- | --- |
| 查显卡是否支持、能解锁什么 | [兼容性矩阵](compatibility.md) · [Turing TPC 解锁潜力表](turing-tpc-unlock-matrix.md) · [Blackwell 现状](blackwell-gb20x-status.md) |
| 第一次安装、制盘、启动 | [README：开始使用](../README.md#开始使用) · [FAQ：USB 文件和高级选项](faq.md#usb) |
| 确认是否真的解锁、判断性能收益 | [FAQ：解锁后没有提升](faq.md#gain) · [理论提升依据](theoretical-uplift.md) |
| 进系统后又被锁回去 | [FAQ：回锁](faq.md#relock) · [Linux](faq.md#linux) · [睡眠](faq.md#sleep) · [雷电/USB4](faq.md#thunderbolt) · [交棒前的低位内存](handoff-lowmem.md) |
| Secure Boot、CSM 或启动失败 | [FAQ：Secure Boot](faq.md#secureboot) · [FAQ：无法启动](faq.md#no-boot) · [CSM 兼容](csm-compat.md) |
| 黑屏、STOP 或驱动异常后恢复 | [FAQ：恢复](faq.md#recovery) · [休眠恢复与交棒排障](warm-resume-entry.md) |
| 配置解锁项、无人值守或分阶段验证 | [tx.ini](tx-ini.md) · [分阶段事务流程](staged-tx-workflow.md) · [无头 / 无人值守复放](headless-operations.md) |
| 开发、构建或使用 falcgen / pe-sbat | [开发文档](development/README.md) · [CONTRIBUTING](../CONTRIBUTING.md) |
| 查研究依据、方向或原始证据 | [研究索引](research/README.md) · [归档](archive/README.md) · [evidence/](evidence/) |

## 文档地图

- **用户入口（保持稳定路径）**：[FAQ](faq.md) / [English](faq.en.md)、[兼容性矩阵](compatibility.en.md)、[社区成功反馈](community-success.md)、[社区硬件与第三方记录](community-reports.md)、[致谢](credits.md)、[GSP 兼容性](gsp-compatibility.md)、[CSM 兼容](csm-compat.md)、[Linux OVR 指南](linux-ovr-guide.md)、[Linux OVR 热重载](linux-ovr-hot-reload.md)、[理论提升依据](theoretical-uplift.md)、[休眠恢复](warm-resume-entry.md)。
- **配置与排查参考**：[tx.ini](tx-ini.md)、[cold values](cold-values.md)、[PLM 与速率解码](plm-and-rate-decode.md)、[平台资源窗口预检](platform-window-preflight.md)、[ssdiag 平台门](ssdiag-platform-gates.md)、[Blackwell 现状](blackwell-gb20x-status.md)、[Turing TPC 矩阵](turing-tpc-unlock-matrix.md)。
- **开发**：[开发文档索引](development/README.md)、[falcgen 手册](falcgen-manual.md)、[门清单与边界](gate-inventory.md)、[开放问题](open-questions.md)；工具自身的说明见 [tools/falcgen/README.md](../tools/falcgen/README.md) 与 [tools/pe-sbat/README.md](../tools/pe-sbat/README.md)。
- **研究**：[研究索引](research/README.md)、[归档索引](archive/README.md)、[evidence 原始证据](evidence/)（体量大，按目录名/issue 号查找）。
- **资产与展示**：`tools/` 存放 Pages 使用的 HTML/SVG/图片；不要移动该目录，公开 URL 与 README 图片依赖它。

## 维护约定

- **入口路径稳定**：README、issue 模板、release 脚本、历史 release zip、`evidence/` 回链和 Pages 依赖的文档保留在 `docs/` 根目录。迁移前先检查这些引用，不要只改 Markdown 链接。
- **新增文档分类**：用户入口放根目录（或对应的 `.en.md` 配对）；开发/工具说明放 `development/`；专题研究放 `research/`；已被取代的材料放 `archive/`。不移动 `evidence/`、`tools/`、`images/`。
- **不重复权威内容**：GitHub Wiki 只是任务导航入口；新增说明优先更新仓库文档，并保持 Wiki 链接指向这里的稳定路径。每次发版核对 Wiki 的 `Current-Release` 与入口页；`GPU-Lookup` 从兼容性矩阵生成，不要手工改表：`python tools/gen_wiki_gpu_lookup.py --verified <version> --date <YYYY-MM-DD> --out <wiki>/GPU-Lookup.md`。
- **链接检查**：提交前运行 `python tools/check_docs_links.py`。它会检查本地路径和锚点；历史证据中的已知坏链记录在 `tools/docs-link-baseline.txt`。
