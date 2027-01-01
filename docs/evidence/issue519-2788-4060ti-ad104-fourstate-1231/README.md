# Issue #519 — RTX 4060 Ti 8GB（AD104 `10de:2788`）四状态对照：张量+Quadro 解锁 ≈ +62–70%，核心 34→36 SM 使 3DMark +3% 但 FurMark −3.7–4.8%（2026-12-31）

来源：[Issue #519](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/519)（报告者 `ChangTan123`，2026-12-31T15:25:08Z 提交；labels `documentation`/`report`/`ada`/`desktop`；归档 2027-01-01，5 条评论，全部作者补充四状态详细报告）

## 结论先行

- **四状态对照（官方 v2.3.0-rc7 + 本地 core-only 补丁）**：RTX 4060 Ti 8 GB AD104 `10de:2788`（SUBSYS `187610DE`，BDF `2f:00.0`，VBIOS `95.04.6c.00.00`）在 Ryzen 9 5950X / MSI MEG X570 GODLIKE / Win11 26H2 `26300.10251` / NVIDIA 617.14 LEGACY / 160 W 下，原厂 17/30 TPC = **34/60 SM**，唯一 plain RECONF 为 `GPC1.TPC0`（GPC0/GPC2 整组禁，GPC2.TPC1 `[DEF]`）。
  - A 默认：34 SM / stock tensor / stock Quadro。
  - B 仅核心：36 SM（本地 core-only TX loader + Windows `ssdiag --ovr-race --gpc 1`，`RESULT=RACE-OK`，margin 27.0 ms），tensor/Quadro stock。
  - C 仅张量+默认 Quadro：34 SM；官方 rc7 默认路径（`SS0/SS1` 写、Quadro `0x03900888`、FLR/POST-GOP/FINAL 全绿，EFI 不写 GPC OVR）。
  - D 核心+张量+Quadro：36 SM，OVR[GPC1]=1 / RECONF[GPC1]=1，CUDA `%smid` 0–35。
- **性能（4096³ 400 iters / 8192³ 100 iters；中位 TFLOPS）**：
  - A→C（张量+Quadro，34 SM）：FP16 44.91→72.91（+62.35%）、BF16 45.04→74.31（+64.99%）、TF32 22.24→37.24（+67.45%）、FP8 90.20→131.97（+46.31%）；FurMark +0.05%、3DMark 显卡分 −0.02%（图形基本不变）。
  - A→B（核心 34→36，tensor/Quadro stock）：3DMark 显卡 13349→13751（**+3.01%**），FurMark 11964→11517（**−3.74%**），4096³ FP16/BF16/TF32/FP8 +6.59/+6.73/+5.98/+6.90%。
  - C→D（核心 34→36，张量+Quadro 已开）：3DMark 显卡 13346→13754（**+3.06%**），FurMark 11970→11400.75（**−4.76%**），FP16 78.30（+7.39%）、BF16 80.18（+7.90%）、TF32 39.97（+7.33%）、FP8 133.55（+1.20%）。
  - A→D：FP16 78.30（+74.35%）、BF16 80.18（+78.02%）、TF32 39.97（+79.72%）、FP8 133.55（+48.06%）、3DMark 显卡 13754（+3.03%）、FurMark 11400.75（−4.71%）。
- **结论**：核心解锁是 DirectX 图形 +3% 的来源，但 FurMark 反向 −3.7–4.8%；张量+Quadro 主导计算增益（+62–70%），对图形无稳定提升；没有单一支配状态。四状态中张量总与默认 Quadro ON 同时出现，不能分离 Quadro 独立贡献。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `ChangTan123` |
| Issue | [#519](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/519)（2026-12-31T15:25:08Z；labels `documentation`/`report`/`ada`/`desktop`；5 条评论，全部作者） |
| GPU | GeForce RTX 4060 Ti 8 GB，AD104 `10de:2788`（SUBSYS `187610DE`，BDF `2f:00.0`，VBIOS `95.04.6c.00.00`，8188/8192 MiB 128-bit GDDR6，无改卡/改 VBIOS） |
| 平台/系统 | Ryzen 9 5950X / MSI MEG X570 GODLIKE（MS-7C34，BIOS 1.L0）/ 32GB RAM；Win11 26H2 `26300.10251`；NVIDIA 617.14 LEGACY（`32.0.16.1714`），160 W；单 GPU 直连、无核显；内部 NVMe 16GiB FAT32 `F:` 数据分区（非 ESP）F11 一次性启动，不改 BootOrder/ESP；SB off、HVCI on/runtime clear、ReBAR 8192、CSM 未知 |
| 工具 | 官方 `v2.3.0-rc7`（zip `679641cc…`，EFI `c1530ce3…`，ad102 payload `4964b490…` fnv `0x88990799`）；`ssdiag 0.9.14`；本地 core-only loader 补丁（改 `config.rs`/`tx.rs`/`tx_booter.rs`/`main.rs` 四文件）与高完整性 OVR helper 脚本（非上游） |
| 结果 | A→C 张量+Quadro FP16/BF16/TF32 +62–67%、FP8 +46%，图形平；34→36 SM 使 3DMark 显卡 +3.0%、FurMark −3.7–4.8%、三张量精度 +6–8%；A→D FP16 +74.35%、BF16 +78.02%、TF32 +79.72%、FP8 +48.06%；无支配状态 |

## 判读与限制

1. **Quadro 与张量未隔离**：C/D 都是 `rc7` 默认“张量 SS + Quadro override ON”，不能量化 Quadro 单独贡献；A/B 的 Quadro 保持 stock。
2. **本地 core-only 补丁与 helper 非上游**：EFI 默认 v2.3.0-rc7 不含仅核心模式；B 状态需要本地改 4 个 loader 源文件（跳过 SS 写入 + 强制 Quadro off + pre/post-FLR SS 校验）并在 Windows 跑高完整性 OVR。该补丁是研究实验，不应视为已合入主线；对应 `core-only.patch` 与包装脚本在 issue 附件中。
3. **单卡/单平台/短测**：每个状态一次短测（3DMark 1 次主表 + 额外复测、FurMark 2–4 轮、张量 400/100 iters）；没有长稳、S3/S4、游戏场景、跨驱动/跨机器重复；CPU 分在不同状态波动（D 总分被 CPU 分拉低，比较 GPU 应看显卡分）。
4. **OVR 权限/单显示 GPU 坑**：报告者前两次 OVR 因单显示 GPU 的 PnP/权限/时序失败并回滚，第三次用 High Mandatory Level helper 才成功；与 #503 同类环境问题；普通用户不能直接复现自动化。
5. **附件未镜像**：`loader.log`、`ssdiag.txt`、`inventory.txt`、`core-only.patch`、`ovr-wrapper.ps1`、`ovr-high-enable-helper.ps1` 等附件在 issue/评论中，本归档保存正文 + 全部评论快照。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-519-body.md`](issue-519-body.md) | Issue #519 正文快照（UTF-8，LF） | 2,428 | `2993a75791e7fa9630c3314074f976da17967f1f4f5a4225630cd8b49450f40d` |
| [`issue-519-comments.md`](issue-519-comments.md) | Issue #519 评论快照（5 条，UTF-8，LF） | 76,540 | `430dfcd5f51e1b29fef3ddf01530b7c8b21311b3c6778fca586b18d230a54646` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/519>
