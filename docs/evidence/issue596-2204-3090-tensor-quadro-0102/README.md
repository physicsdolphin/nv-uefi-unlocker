# Issue #596 — RTX 3090 24 GB（GA102 `10de:2204`）+ MSI MEG X570 GODLIKE：v2.3.0-rc7 张量 + Quadro 双解锁（82/84 SM 核心不变；GEMM +59–66%；Quadro OpenGL 28–33×）（2027-01-02）

来源：[Issue #596](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/596)（报告者 `ChangTan123`，2027-01-01T18:05:01Z 提交，2027-01-02 02:05 +08；原无 labels，归档时补 `documentation`, `report`, `ampere`, `desktop`；2 条评论：功能请求 + 图表预览）。附件 `3090-ga102-tensor-quadro-feedback.zip`（3,530,801 B，SHA-256 `e82dfd670b5736e31bf97226fba4ff6e58369ad7c4dd951ec3947f144a2e0c6d`，与正文声明一致）已完整解包到 [`3090-ga102-tensor-quadro/`](3090-ga102-tensor-quadro/)；包内 `SHA256SUMS.txt` 108 项逐字节校验 **108/108 通过**（`attachments/` 共 105 个文件 / 4,211,659 B，与正文一致）。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 3090 24 GB，GA102 A1，`10de:2204`，BDF `2f:00.0`，VBIOS `94.02.59.00.05`，24,576 MiB GDDR6X（Micron，384-bit）；ReBAR Enabled BAR1 32,768 MiB；功耗墙 350 W；未改卡/未刷 VBIOS；核心拓扑出厂 **41/42 TPC = 82/84 SM**（`GPC0.TPC0` fuse/OPT 关闭，`OVR=[0,...]`，**无核心解锁**）；AMD Ryzen 9 5950X + MSI MEG X570 GODLIKE（MS-7C34，BIOS `1.L0`）+ 32 GiB；Windows 11 26H2 Build 26300.10251 + NVIDIA 617.14（32.0.16.1714，legacy，2026-09-17）；Secure Boot OFF，HVCI ON / runtime clear；系统盘 NVMe 上的 15.9 GiB FAT32 数据分区 `F:`（非 ESP），一次性启动菜单 `UEFI OS (F:)`，不设常驻项、不改 ESP。
- **工具与配置**：官方 **v2.3.0-rc7** GA102 布局（`BOOTX64.EFI` 1,816,576 B，SHA-256 `c1530ce3…af3f47`；`v67-ga102-four-plm.bin` 64,000 B，SHA-256 `2a0aa1f8…ffb7e197`，`fnv1a32=0x0fe485ba`；资产 `families=ga102`，badge 源驱动 32.0.16.1714）；`tx.ini`（561 B，SHA-256 `44e4054c…396a4ac4`）唯一有效键 `quadro = true`，未启用 `tpc_unlock`/`tpc_lock`/`gpc_unlock`、ReBAR、relock、no-FLR、force-continue 或自动运行；无 marker，手动 Enter 确认；本地未改 EFI/payload/源码。
- **EFI 结果（Boot B，`loader.log` 714 行 / 75,586 B，SHA-256 `fbe6f4f67a0d876e1d75334eaf7a208504dd9d923c29734764715a8318dcced8`）**：`CSM not detected (pure UEFI boot)`；`CONFIRM: no armed marker - Space/Enter/30s` → 17.3 s 按 Enter；`SAMPLE FEAT 0x823808 = 0x01000380`；payload fnv 匹配；`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x57420063 SS1=0x3`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x01000380) READOUT_0 0x823814=0x00000233->0x00000300`；`POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`；`POST-FLR: verified (selectors survive AON)`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0 WPR2=0x1ffffe00/0 CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`CHAIN` 链回 Windows。日志无 `TPC-EDIT`/`GPC_OVR`/`tpc_unlock`/`gpc_unlock` 写入。
- **系统内验证（ssdiag 0.9.14，三 boot 对照）**：Boot B 解锁态 `UNLOCKED`、`FEAT_PLM=0xffffffff`、`SS0/SS1=0x88888888/0x8`、`READOUT_1=0`、`0x823808=0x03900888`、`READOUT_0=0x300`、核心 **41/42 TPC = 82/84 SM**、`OVR` 全 0、canary intact + SS live；CUDA 探针 `driver_sm_count=82`、`distinct_smid_count=82`、SM ID 0..81（测试前后一致）。Boot A（00:23 stock 通用基线）与 Boot C（01:34 重启后 stock）均 `NOT_UNLOCKED`、`FEAT_PLM=0xffffff8f`、`READOUT_1=0x00400080`、`READOUT_0=0x00000233`、canary cleared；A 的 `SS0/SS1=0x57420063/0x3`、C 为 `0/0`，raw `0x823808` A=`0x01000380`、C=`0x01100080`（有效 READOUT 相同，不把 raw 波动当解锁证据）。所有状态 PnP `OK / CM_PROB_NONE`、无 Code 12/43/TDR、`gpu_error_events=0`；当前机器回到 stock（Boot C）。
- **性能（风扇 100% 用户设定、350 W、驱动 617.14、核心 82/84 SM 不变；跨 boot 观测：A stock 通用/计算基线，B 解锁态，C 重启后 stock 用于 Quadro A/B；每组读回与测试同 boot；不是同 boot 动态切换）**：

### 张量 GEMM（PyTorch 2.11.0+cu128 / CUDA 12.8 `bench_v2.py`）

| 规模 | 精度 | stock | 张量+Quadro 解锁 | 变化 |
| --- | --- | ---: | ---: | ---: |
| 4096³ | FP16 | 67.10 TFLOPS | **111.10** | **+65.57%** |
| 4096³ | BF16 | 68.01 | **113.11** | **+66.31%** |
| 4096³ | TF32 | 33.79 | **55.64** | **+64.66%** |
| 4096³ | FP32 strict（对照） | 22.81 | 22.80 | −0.04% |
| 8192³（两轮均值） | FP16 | 66.89 | **106.14** | **+58.68%** |
| 8192³（两轮均值） | BF16 | 68.595 | **109.57** | **+59.73%** |
| 8192³（两轮均值） | TF32 | 36.525 | **60.64** | **+66.02%** |
| 8192³（两轮均值） | FP32 strict（对照） | 23.525 | 23.70 | +0.74% |

  其他对照：INT8 4096³ 两态均 65.408 TOPS（0.00%）；256 MiB D2D 837.52→832.86 GB/s（−0.56%）；FP8 E4M3 不适用（sm_86 低于 `torch._scaled_mm` 要求的 8.9，不是 0 TFLOPS）。

### 通用图形

- **FurMark 2** 六轮均值两态均 **14,044.833**（0.000%）；Run 3–6 平台均值 13,985.75→13,989.25（+0.025%）；温度/功率基本一致。
- **3DMark Time Spy**（2.32.8919 s64）Graphics **18,935→18,928.5（−0.034%）**，总分 +0.032%；CPU +0.235%。无通用图形收益。

### Quadro 专用 OpenGL A/B（上游未修改 `bench_opengl_quadro.py`；5 次独立进程均值/中位）

| 工作负载 | 类别 | 解锁态（FPS） | stock（FPS） | 均值加速 | 中位加速 |
| --- | --- | ---: | ---: | ---: | ---: |
| `smooth_lines_960k` | 目标 `GL_LINE_SMOOTH` | 1380.08 / 1386.2 | 44.34 / 44.4 | **31.12×** | **31.22×** |
| `twosided_lit_640k` | 目标 `GL_LIGHT_MODEL_TWO_SIDE` | 4434.90 / 4510.0 | 157.00 / 156.7 | **28.25×** | **28.78×** |
| `cad_twosided_smooth_wire` | 目标 CAD 双面 + 平滑线框 | 913.66 / 911.1 | 27.68 / 27.7 | **33.01×** | **32.89×** |
| `baseline_flat_tris` | 对照：平坦三角形 | 4398.10 / 4310.0 | 4451.12 / 4392.3 | 0.99× | 0.98× |
| `polymode_wire_640k` | 对照：stock 已 `poly=QUADRO` | 1362.54 / 1347.9 | 1611.28 / 1619.0 | 0.85× | 0.83× |

结论：收益分为两块且相互独立——张量 GEMM FP16/BF16/TF32 约 **+59–66%**；Quadro 专用 OpenGL 三条目标路径 **+28.25–33.01×**；通用图形、FP32 strict、INT8、D2D 无实质提升；不是核心数、功耗墙或频率设置带来的收益。

## 文件清单

| 路径 | 说明 |
| --- | --- |
| `issue-596-body.md` | Issue 正文全文（中英双语） |
| `issue-596-comment-8287483137.md` | 评论 1：功能请求——引入独立开关分别控制开核与张量性能 |
| `issue-596-comment-8287637008.md` | 评论 2：五张结果图表预览 |
| `3090-ga102-tensor-quadro/` | 原附件包完整解包（README、manifest.json、SHA256SUMS.txt、`01-tensor-quadro.md`、`attachments/` 105 文件：loader.log、tx.ini、nvuu-stick.json、build-ga102.log、inventory.txt、gpuz.txt、ssdiag/×8、cuda-sm/×8、nvidia-smi/×8、gemm/×12、furmark/×24、quadro/×22、3dmark/×6、summary/×2、charts/×5、reports/×4；其中 `reports/` 下 4 个原始 `.md` 以 `.md.txt` 后缀保存，内容逐字节不变——仅为避免仓库文档链接检查器扫描作者本机路径相对链接；包内原始 `SHA256SUMS.txt` 仍记录原 `.md` 文件名，原始 zip SHA-256 见上） |
| `SHA256SUMS.txt` | 本目录（含 `3090-ga102-tensor-quadro/` 内全部文件）SHA-256 清单 |

包内原始 `SHA256SUMS.txt` 108 项校验通过；原始附件：[3090-ga102-tensor-quadro-feedback.zip](https://github.com/user-attachments/files/37085092/3090-ga102-tensor-quadro-feedback.zip)。

## 限制条件

- **单卡、单平台、单机**：通用/计算性能仅一个解锁 boot 与一个 stock 基线；4096³ GEMM 单次、8192³ 两轮、FurMark 六轮、3DMark 两次、INT8/D2D 各单次；Quadro A/B 每状态 5 次独立运行但每状态仅一个 boot。无长稳/热浸、显存压力、S3/S4/休眠/断电复测、Linux、其他驱动/VBIOS、其他风扇/功耗曲线、多 GPU/eGPU 数据。
- 对照为跨 boot 观测、未随机化顺序；Quadro A/B 先测解锁态、正常重启后测 stock。目标路径 28–33× 效应量远大于控制项与漂移，但不外推到实际 CAD 应用。
- 仅验证官方 rc7 GA102 的**张量 + Quadro 双解锁**，无核心解锁、无 OVR race、无 VBIOS 刷写、未改频/功耗/风扇控制；风扇 100% 为用户设定；更早 2027-01-01 00:37 的 `quadro=false` 仅张量运行**未并入本报告**。
- Quadro 仅覆盖三条合成 OpenGL 路径；未跑真实 CAD 应用、未加载 Quadro 驱动，不声称通用 3D/游戏加速；stock raw 值跨重启有差异（0x823808 `0x01000380` 或 `0x01100080`；SS raw `0x57420063/0x3` 或 `0/0`），以有效 READOUT/VERDICT/核心读回/A-B 判定；解锁为每 boot 易失状态，当前已回 stock。
- **遗留请求**：报告者在评论中提出"引入独立开关分别控制开核与张量性能"的功能请求；本报告本身为已完成的分享，无待复测问题。

## 关联

- 同报告引用：#373（Quadro override 实现/讨论）、#421（`2216` rc6 SS+Quadro 及 Quadro 隔离 A/B）、#404/#169（GA10x/GA102 OPT 与实验臂）、`tu106-1f07/quadro-409654-20261229`、rc7 release notes。
- 兼容性矩阵：`docs/compatibility{,.en}.md` GA102 节；社区报告：`docs/community-reports{,.en}.md`。
