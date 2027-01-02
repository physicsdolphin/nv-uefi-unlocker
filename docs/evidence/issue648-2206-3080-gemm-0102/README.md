# Issue #648 — RTX 3080 10GB（GA102 `10de:2206`）+ ASUS TUF B450M-PLUS / Windows 10：rc8 USB EFI Tensor GEMM A/B +62%（2027-01-02）

来源：[Issue #648](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/648)（报告者 `GabrielSchula`，2027-01-02T01:49:40Z 提交；原无 labels，归档时补 `documentation`, `report`, `ampere`, `desktop`；0 条评论；正文英文）。**没有附件**：正文内嵌两轮完整基准输出与 EFI 日志摘录，完整 `loader.log` 未上传（报告者称可按需提供）。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 3080 10GB，GA102，`10de:2206`，BDF `0000:07:00.0`，VBIOS `94.02.42.40.3b`；AMD Ryzen 5 3600X + ASUS TUF B450M-PLUS GAMING（BIOS `4622`，2024-09-28）+ Windows 10 Pro（`19045`）+ NVIDIA **621.47**；FAT32 U 盘 UEFI，手工 Enter 确认；注册表显示 Secure Boot off，loader preflight 记录 CSM present；ReBAR 与显示拓扑未记录；未报告硬件修改。
- **过程与配置**：`nv-uefi-unlocker v2.3.0-rc8` TX 构建，源码 checkout commit `ab026a5e2e06f22f589b29679d7cb2837c2c118e`；基准用同 checkout 的 `tools/bench/bench_v2.py`，PyTorch `2.11.0+cu128` / CUDA runtime `12.8`。先正常进 Windows（不插 U 盘）跑 stock 基准（`BENCH_TAG=stock`）；随后从 FAT32 EFI U 盘重启、按 Enter、由 loader 链回 Windows，再跑同一基准（`BENCH_TAG=unlock`）。同机同卡同 Windows/驱动/脚本：`N=4096`、每精度 400 次计时迭代、3 次预热；**未使用任何 TPC/SM 解锁设置**。
- **EFI 结果（正文摘录）**：`CONFIRM: Enter pressed, proceeding`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`POST-FLR: verified (selectors survive AON)`；`POST-GOP: unlock intact after the console rebuild`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；链回 Windows。
- **系统内验证**：Windows 启动，PyTorch 检测到 RTX 3080 且 CUDA 可用；四精度 GEMM 全部 `ok=True`；**未另行采集系统内 `ssdiag` 寄存器读回**；完整 loader.log 未随附。
- **性能（4096³ GEMM，400 次中位；stock → USB boot）**：

| 精度 | Stock TFLOPS | USB-boot TFLOPS | 变化 | 中位时间 stock→unlock |
| --- | ---: | ---: | ---: | ---: |
| FP16 | 56.11 | 90.93 | **+62.06%** | 2.45 → 1.51 ms |
| BF16 | 57.02 | 92.29 | **+61.86%** | 2.41 → 1.49 ms |
| TF32 | 28.19 | 45.79 | **+62.43%** | 4.88 → 3.00 ms |
| FP32 对照 | 18.78 | 18.78 | 0.00% | 7.32 → 7.32 ms |

三条 Tensor 路径提升约 62%，FP32 对照完全不变；原始输出含时钟/功耗采样（例如 unlock 轮 FP16 中位时钟 1680/1725 MHz、BF16 1560/1965 MHz），但**时钟/功耗限制未独立控制或记录**。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-648-body.md` | 5,241 | Issue 正文全文（英文，含两轮基准输出与 EFI 摘录） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- 无系统内寄存器/ssdiag 读回；EFI 证据为正文日志摘录（完整 loader.log 未附），系统侧证据为 PyTorch A/B。
- 单机、每状态 1 个 boot/session；无频率/功耗匹配；无 GPU-Z shader 计数、无游戏/其他应用、无睡眠/恢复/长稳测试。
- 不声称 TPC/SM 数量增加；ReBAR 与显示拓扑未记录；非官方 release 二进制（rc8 TX build，源码 commit `ab026a5e`）。
- 报告者自述同机同驱动/同脚本，但 A/B 为跨 boot（普通启动 vs U 盘解锁启动）。

## 关联

- 同 `2206`：#470（另一张 3080 10GB：SS+Quadro 成功、OPT 探针 `ResenseBlocked`）、#346（2206+2216 双卡 Windows 解锁态吞吐）、#341（20GB 魔改 + 0x47 载荷来源）、#404/#421（GA102 OPT cut 复现）、#323（`2216` Z690 双态）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` GA102 节；社区报告：`docs/community-reports{,.en}.md`。
