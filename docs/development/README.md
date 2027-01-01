# 开发文档索引

[文档导航](../README.md) · [研究索引](../research/README.md) · [项目 README](../../README.md)

面向构建、工具维护和载荷/事务开发的入口。用户安装与恢复流程不在这里，见 [文档导航](../README.md)。

## 本目录

- [原生 PE 补节工具（pe-sbat）——立项书与实现记录](native-pe-sbat-tool.md)
- [第一性原理 V67 payload 生成器——调研报告](first-principles-payload-generator.md)

## 根目录稳定路径的开发手册

以下文档被 `evidence/`、AGENTS 或发布说明直接引用，因此保留在 `docs/` 根目录；内容仍属开发/工具文档：

- [falcgen：第一性原理 V67 payload 生成器设计文档与操作手册](../falcgen-manual.md)
- [门清单与砸烂边界：横向扩展盘点](../gate-inventory.md)
- [开放问题清单](../open-questions.md)

## 构建与测试

- 构建、CI 与提交约定：[CONTRIBUTING](../../CONTRIBUTING.md)（[English](../../CONTRIBUTING.en.md)）、[AGENTS](../../AGENTS.md)
- 用户侧构建步骤：[README：自行构建](../../README.md#自行构建可选)（[English](../../README.en.md#build-from-source-optional)）
- 工具自身说明：[tools/falcgen](../../tools/falcgen/README.md)、[tools/pe-sbat](../../tools/pe-sbat/README.md)、[tools/ssdiag](../../tools/ssdiag/README.md)
- 回归检查：`cargo xt --locked`、`python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py" -v`、`python tools/check_docs_links.py`

## 相关参考

- [平台资源窗口预检（ReBAR Stage A）](../platform-window-preflight.md)
- [ssdiag 平台门与 MAP 被拒排查](../ssdiag-platform-gates.md)
- [PLM 与速率字段位级解码](../plm-and-rate-decode.md)
- [寄存器冷值表](../cold-values.md)
- [寄存器/平台参考与原始证据](../evidence/)
