# D#358 评论 20936896 — GTX 1650 4 GB TU116 `10de:2188` 摘要：整 GPC0 + GPC1.TPC0 回收，14→24 SM（2026-12-31）

来源：[Discussion #358 评论 20936896](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20936896)（报告者 `Shiori514`，2026-12-31T05:52:28Z；归档 2026-12-31）

## 结论先行

- **内容性质**：这是报告者在 D#358 贴出的中英双语摘要，指向同日的完整报告 [Issue #487](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/487)；原始 `loader.log`、`ssdiag` 摘录、30 分钟 CUDA 日志与证据包已归档在 [`issue487-2188-tu116-gpc0-24sm-1231`](../issue487-2188-tu116-gpc0-24sm-1231/README.md)，本文件夹只保存该评论原文快照，不重复归档同一批证据。
- **摘要数据**：GTX 1650 4 GB（非 SUPER）/ TU116 A1 / `10de:2188` / `v2.3.0-rc7`：
  - 原厂：GPC0 0、GPC1 3、GPC2 4 = **14 SM / 896 CUDA**（7/12 TPC）；
  - 另一次启动：GPC0 0、GPC1 4、GPC2 4 = **16 SM / 1024 CUDA**（仅 GPC1.TPC0 回收，无该次日志）；
  - rc7：GPC0 4 + GPC1 4 + GPC2 4 = **24 SM / 1536 CUDA**（12/12 TPC，整 GPC0 + GPC1.TPC0 一次回收）。
- **验证**：30 分钟 CUDA 数值校验覆盖全部 24 个 SM，整数与 FP32 零错误；测试后读回仍 24 个 SM。
- 评论同时提供英文一句话摘要和完整报告链接。

## 判读与关联

- 该评论与 #487 为同一报告者、同一张卡、同一批数据；完整原始证据、GPC/TPC 读回、`loader` 摘录、CUDA 30 分钟校验日志与限制说明均见 [issue487 归档 README](../issue487-2188-tu116-gpc0-24sm-1231/README.md)。
- 无新增附件或独立原始日志；本档用于保留 D#358 评论快照与回答链接来源。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Shiori514` |
| 评论 | [D#358 评论 20936896](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20936896)（2026-12-31T05:52:28Z） |
| GPU | GeForce GTX 1650 4 GB（非 SUPER），TU116 A1 `10de:2188`（完整身份见 #487：SUBSYS `218810DE`，BDF `01:00.0`，VBIOS `90.16.5b.00.82`） |
| 工具 | nv-uefi-unlocker `v2.3.0-rc7`；`ssdiag 0.9.14` |
| 结果 | 14→24 SM（896→1536 CUDA）；30 分钟 CUDA 全 24 SM 整数/FP32 0 错误；测后仍 24 SM |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`comment-20936896.md`](comment-20936896.md) | 评论正文原始快照（GraphQL `body`，中英双语摘要 + 矩阵表） | 1,102 | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 文件 SHA-256 清单 | — | — |

原始评论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20936896>。

## 关联

- 完整现场报告与证据包：[issue487-2188-tu116-gpc0-24sm-1231](../issue487-2188-tu116-gpc0-24sm-1231/README.md)。
- 兼容性矩阵与社区报告表已包含 #487；本评论作为同数据 D#358 交叉引用记录。
