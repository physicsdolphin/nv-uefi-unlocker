## 摘要 / Summary

官方 **v2.3.0-rc7** 的 GA102 TX 流程在这块 RTX 3090 24 GB（GA102 `10de:2204`）上成功。F 盘使用官方 GA102 布局，`tx.ini` 显式设置 `quadro = true`，无自动运行或 Quadro marker，由用户手动按 **Enter**；EFI 同时写入张量/SS 选择器与 Quadro override，正常链回 Windows。Windows 侧 `ssdiag 0.9.14` 在解锁测试前后均读到 `UNLOCKED`：`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT_1=0x00000000`；`0x823808=0x03900888`、`READOUT_0=0x00000300`，canary intact。核心始终为 **41/42 TPC = 82/84 SM stock**，`OVR` 全 0，**没有核心解锁**。

在风扇 100%、350 W、驱动 617.14、核心 82/84 SM 的共同条件下：

- **张量计算：** 4096³ FP16/BF16/TF32 GEMM 从 67.10 / 68.01 / 33.79 提升到 **111.10 / 113.11 / 55.64 TFLOPS**（**+65.57% / +66.31% / +64.66%**）；8192³ 两轮均值从 66.89 / 68.595 / 36.525 提升到 **106.14 / 109.57 / 60.64 TFLOPS**（**+58.68% / +59.73% / +66.02%**）。FP32 strict（-0.04% / +0.74%）、INT8（0.00%）、D2D（-0.56%）控制项基本不变。
- **通用图形：** FurMark 六轮全均值相同（**14,044.833**），Run 3–6 平台均值 13,985.75 → 13,989.25（+0.025%）；3DMark Time Spy Graphics **18,935 → 18,928.5（-0.034%）**、总分 +0.032%。没有通用图形收益。
- **Quadro 专用 OpenGL：** 与重启后的出厂态做同脚本 A/B，三条目标路径实测 **31.12× / 28.25× / 33.01×**（均值；中位 31.22× / 28.78× / 32.89×），两个控制路径为 **0.99× / 0.85×**。收益具有明确的路径特异性。

**本次是“张量 + Quadro 双解锁”，不是纯张量隔离，也不是核心解锁。** 通用与计算性能比较的是 00:23:42 的 stock 通用基线与 01:01:34 的解锁 boot；Quadro A/B 比较的是 01:01:34 的解锁 boot 与 01:34:05 正常重启后的 stock boot。四组测试与各自读回属于同一 boot，但解锁/出厂之间是**跨 boot 观测性对照**，不是同一 boot 内动态切换。风扇 100% 是用户手动设定，全流程未修改风扇控制、功耗墙、频率、VBIOS、驱动或系统 ESP。解锁状态易失；最后一次正常重启后当前已回到出厂 stock。

## 工具版本 / Tool version

- **nv-uefi-unlocker：v2.3.0-rc7**，官方 TX 构建；loader banner 为 `v2.3.0-rc7 (built Wed 2026-12-30 17:47:17 +08:00)`。**没有本地 EFI、payload 或源码修改。**
- `F:\EFI\BOOT\BOOTX64.EFI`：1,816,576 B，SHA-256 `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`；与官方 v2.3.0-rc7 GA102 布局一致。
- F 盘布局：`nvuu-stick.json` 记录 `families=ga102`、`maker=make-usbroot.ps1`、`built=2027-01-01T00:30:22.9230128+08:00`、`fw_source.route=badge`、驱动 `09/17/2026, 32.0.16.1714`；`markers` 为空。保留的构建日志记录 `DONE (ga102)`、9 个文件、27.6 MB；**完整 argv 未保留**，因此不补造具体开关。
- GA102 payload：`v67-ga102-four-plm.bin`，64,000 B，SHA-256 `2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197`；EFI 日志 `fnv1a32=0x0fe485ba` 与 pinned image 匹配。
- `tx.ini`：561 B，SHA-256 `44e4054c7e921dbe29fb30e3dce0c052a7b3bc0b5273c2f0d8258e32396a4ac4`；有效键只有 `quadro = true`。未启用 `tpc_unlock` / `tpc_lock` / `gpc_unlock`、ReBAR、relock、no-FLR、force-continue 或自动运行。
- 系统内只读工具：`ssdiag-x86_64-windows-0.9.14`。显示驱动 **NVIDIA 617.14**（`32.0.16.1714` legacy，2026-09-17）。
- 性能工具：PyTorch `2.11.0+cu128` / CUDA 12.8（`bench_v2.py`）；FurMark 2 / OpenGL 3.2.0；3DMark `2.32.8919 s64`；上游未修改的 `bench_opengl_quadro.py`（SHA-256 `84e16f594d8b72b5fc29da372c50fddad9125fac40317a513163297d7db59070`）。

## GPU 与平台 / GPU and platform

- **GPU：** NVIDIA GeForce RTX 3090 **24 GB**，**GA102 A1**，`10de:2204`，BDF `2f:00.0`；VBIOS `94.02.59.00.05`；24,576 MiB GDDR6X Micron，384-bit；GPU-Z 标称带宽 936.2 GB/s；10,496 shader / 328 TMU / 112 ROP；未改卡、未改 VBIOS、无硬件修改。
- **链路与功耗：** PCIe x16 4.0 @ x16 4.0；ReBAR Enabled，BAR1 32,768 MiB；当前 / 默认 / 最大功耗墙均 350 W。
- **核心拓扑：** 出厂 41/42 TPC = **82/84 SM**；GPC0.TPC0 仍为 fuse/OPT 关闭；`OVR=[0,0,0,0,0,0,0]`。没有 iGPU；单张 NVIDIA GPU 直接驱动显示器；无多卡、SLI 或 eGPU。
- **CPU / 主板 / BIOS：** AMD Ryzen 9 5950X；MSI MEG X570 GODLIKE（MS-7C34）；BIOS `1.L0`（06/30/2023）；32 GiB RAM（OS 报告 32,685 MiB）。
- **OS / 启动：** Windows 11 26H2 Build 26300.10251；Windows Boot Manager 默认从内部 NVMe 启动。F 是同一块 WD_BLACK SN770 1 TB 上的 15.9 GiB FAT32 数据分区，**不是 ESP**；通过固件一次性启动菜单选择 `UEFI OS (F:)`，不设常驻引导项、不改默认 BootOrder、不写系统 ESP。Secure Boot **OFF**；HVCI ON / runtime clear；loader 报 `CSM not detected (pure UEFI boot)`；ReBAR Enabled。
- **平台采集：** 完整 `ssdiag --inventory`（4,925 B，来自 01:34 出厂 boot，未删改）见附件 `inventory.txt`；GPU-Z 原始 XML 见 `gpuz.txt`。`ssdiag` 对该机给出 `ADVISORY: none of the known pre-flight cautions apply`。

## 操作过程 / Procedure

1. **布局与配置。** 使用官方 v2.3.0-rc7 GA102 资产和 `make-usbroot.ps1` 生成 F 盘布局；本地 maker 从已安装驱动 617.14 的 DriverStore 以 badge 路径抽取 GSP。该布局最初为此前仅张量运行生成，构建时间 2027-01-01 00:30:22；本次双解锁前只把 `F:\tx.ini` 从显式 `quadro = false` 改为显式 `quadro = true`，未改 loader、payload、fwimage 或其他资产，也未新增 marker。完整构建日志见附件 `build-ga102.log`。
2. **启动。** 正常重启后，在 POST 的一次性启动菜单中选择 **UEFI OS（F:）**，不选择 Windows Boot Manager。loader 日志：
   - `CONFIRM: no armed marker - Space/Enter/30s confirm semantics`；
   - 约 17.3 s 时用户按 **Enter**：`CONFIRM: Enter pressed, proceeding`；
   - `F:\loader.log` 在 2027-01-02 **01:01:32** 写入，Windows 启动时间为 **01:01:34**。
3. **状态与测试时序。** 共三次 boot，没有在同一个 boot 内切换解锁状态：

| 会话 | Boot 时间（+08:00） | 是否从 F 盘启动 | 状态与用途 |
|---|---|---|---|
| A：stock 通用基线 | 2027-01-02 00:23:42 | 否 | 出厂 stock；FurMark 六轮、GEMM、INT8、D2D、Time Spy ×2；测试前后 `ssdiag` |
| B：张量 + Quadro 解锁 | 2027-01-02 01:01:34 | **是**；`loader.log` 01:01:32 | 本次 EFI 日志、系统内读回、通用性能；01:31:40–01:31:59 完成 Quadro 解锁态 5 次运行 |
| C：重启后的出厂 stock | 2027-01-02 01:34:05 | 否；`F:\loader.log` 仍是 01:01:32 | 用于 Quadro 出厂态 A/B；01:37:18–01:37:47 完成 5 次运行；**当前仍是此状态** |

4. **测试隔离与条件。** 三次 boot 均保持风扇 **100%**（用户预先手动设定，测量过程未改风扇控制）、功耗墙 350 W、驱动 617.14、核心 82/84 SM；未锁频。Quadro A/B 运行前关闭 3DMark、Steam 和 FurMark。每个阶段的状态读回与性能测试均在同一次 boot 内完成。
5. **相关但独立的先前运行。** 2027-01-01 00:37 同卡使用 `quadro = false` 的仅张量运行成功。它不属于本次双解锁，也没有把它的数据混入本报告的性能表或 Quadro A/B。

## EFI 执行结果 / EFI execution result

完整 F 盘 `loader.log`：**714 行，75,586 B，SHA-256 `fbe6f4f67a0d876e1d75334eaf7a208504dd9d923c29734764715a8318dcced8`**，见附件 `loader.log`。关键原文节选（`...` 表示省略）：

```text
PREFLIGHT: CSM not detected (pure UEFI boot)
CONFIRM: no armed marker - Space/Enter/30s confirm semantics
CONFIRM: Enter pressed, proceeding
SAMPLE FEAT 0x823808 = 0x01000380 [ok]
TX: payload fnv1a32=0x0fe485ba matches the pinned image (ga102)
TX: Quadro override enabled (default ON; opt out with quadro = false or \tx-no-quadro.txt) - will write NV_FUSE_FEATURE_OVERRIDE_QUADRO (0x823808=0x03900888) behind FEAT_PLM and verify FEAT_READOUT_0 (0x823814)
POST-BOOT: FEAT_PLM=0xffffffff SS0=0x57420063 SS1=0x3
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000380) READOUT_0 0x823814=0x00000233->0x00000300
POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300
POST-FLR: verified (selectors survive AON)
...
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
...
FINAL: transaction complete, all DMA released, bridge BME restored
```

执行与读回要点：

- 启动前采样为 `0x823808=0x01000380`、`READOUT_0=0x00000233`；`SS0/SS1` 的启动前原始值为 `0x57420063/0x3`，不能把 `POST-BOOT` 这一瞬态值当解锁结果。
- EFI 写入并验证张量/SS：`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`；写入后 Quadro raw 为 `0x03900888`，有效 `READOUT_0` 从 `0x00000233` 变为 `0x00000300`。
- Quadro override 与张量 selector 是不同写入；Quadro 仅覆盖 `NV_FUSE_FEATURE_OVERRIDE_QUADRO`，不是 PCI ID 伪装，也不加载 Quadro 驱动。
- 事务通过 `POST-FLR`（selectors survive AON）、GOP 重建后的 `POST-GOP`（FEAT_PLM 仍为 `0xffffffff`、SS 仍为 `0x88888888/0x8`、READOUT_0 仍为 `0x300`、canary intact）和 `FINAL: transaction complete, all DMA released, bridge BME restored`，随后链回 Windows Boot Manager。
- 日志中没有 `TPC-EDIT`、`GPC_OVR`、`tpc_unlock` 或 `gpc_unlock` 写入记录。核心未改由下一节的 `ssdiag`（82/84 SM、OVR 全 0）确认。**仅有 FINAL 不构成解锁证明；系统侧读回与性能对照见下。**

## 系统内验证 / In-OS verification

Windows 正常启动，显示工作正常。解锁态和最终出厂态的 PnP 检查均为 `Status=OK` / `CM_PROB_NONE`，无 Code 12、Code 43、TDR 或 GPU 错误事件（Quadro 两阶段记录的 `gpu_error_events=0`）。`ssdiag` 的完整、未截断输出见附件 `ssdiag/` 的八份文件；下表是各 boot 的测试前/后共同读回（各阶段 pre 与 post 一致）：

| 项目 | B：张量 + Quadro 解锁（01:01） | A：stock 通用基线（00:23） | C：重启后 stock（01:34） |
|---|---|---|---|
| `ssdiag` verdict | **`UNLOCKED`** | `NOT_UNLOCKED` | `NOT_UNLOCKED` |
| `FEAT_PLM` | `0xffffffff` | `0xffffff8f` | `0xffffff8f` |
| `SS0` / `SS1`（raw） | `0x88888888` / `0x00000008` | `0x57420063` / `0x00000003` | `0x00000000` / `0x00000000` |
| `READOUT_1` | `0x00000000` | `0x00400080` | `0x00400080` |
| Quadro `0x00823808`（raw） | `0x03900888` | `0x01000380` | `0x01100080` |
| `READOUT_0` | **`0x00000300`** | `0x00000233` | `0x00000233` |
| 有效 Quadro 字段 | smooth/poly/twosided=`QUADRO`，tfq/ttu=`ON` | smooth=C3，poly=`QUADRO`，twosided=C3，tfq=off，ttu=ON | 同 A |
| 核心 / TPC | **41/42 TPC = 82/84 SM** | 82/84 SM | **82/84 SM** |
| `OVR` | 全 0 | 全 0 | 全 0 |
| canary | **intact + SS live** | cleared | cleared |

补充说明：

- **`ssdiag` 在解锁态的 PASS 行原文：** `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`；Quadro 行原文：`QUADRO 0x00823808=0x03900888 [request: smooth=QUADRO(ovr=ON) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=ON) tfq=ON(ovr=ON) ttu=ON(ovr=ON)]  READOUT_0 0x00823814=0x00000300 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] (QUADRO)`。`VERDICT [ampere]: UNLOCKED (override values live)`。
- **核心独立确认：** `ssdiag` 报 `total: 41/42 TPC active = 82/84 SM`，`OVR=[0x00000000,...,0x00000000]`；CUDA 探针报告 `driver_sm_count=82`、`distinct_smid_count=82`、SM IDs 0..81；测试前后一致。没有新增 SM，也不是核心解锁。
- **canary 与重置：** 解锁 boot 中 canary intact、SS live；重启后的 stock canary cleared，`ssdiag` 解释为 EFI handoff 后发生了 reset（预期的匿名回锁）。`READOUT_1=0x00400080` 与 `NOT_UNLOCKED` 同时出现，表明选择器没有保持解锁。
- **stock 的 raw 值波动，避免误判：** `0x823808` 在 00:23 stock boot 为 `0x01000380`、在 01:34 stock boot 为 `0x01100080`；两 boot 的有效 `READOUT_0` 都为 `0x00000233`，`ssdiag` 都判 `NOT_UNLOCKED`，且 `poly` 在 stock 本来就是 `QUADRO`。同样，stock 的 `SS0/SS1` raw 可见 `0x57420063/0x3` 与 `0/0` 两种值，但有效 `READOUT_1` 都为 `0x00400080`。因此本报告以**有效 READOUT、VERDICT 和 matched A/B** 判定，不把 raw 差异当作解锁证据。
- **当前状态：** 最后一次正常重启后为 C（01:34:05，未用 F 盘）。若需要再次解锁，必须重新从 F 盘启动并手动确认；没有把解锁写进 VBIOS、固件或常驻启动项。

## 原始证据 / Raw evidence

全部附件位于本反馈包的 `attachments/`，为本地证据的逐字节副本；仅部分文件名加上状态前缀便于辨认。共 **105 个文件 / 4,211,659 B**，大小与 SHA-256 见 `manifest.json`，逐文件校验清单见 `SHA256SUMS.txt`。完整 ZIP 为 `3090-ga102-tensor-quadro-feedback.zip`。

| 附件路径 | 内容 |
|---|---|
| `loader.log`、`tx.ini`、`nvuu-stick.json`、`build-ga102.log` | 完整 714 行解锁 boot EFI 日志；实际 `quadro = true` 配置；F 盘 maker/family/built/fw_source 元数据；rc7 GA102 构建日志 |
| `inventory.txt`、`gpuz.txt` | 01:34 出厂 boot 的完整 `ssdiag --inventory`；GPU-Z XML |
| `ssdiag/`（8） | 解锁张量阶段 pre/post、解锁 Quadro 阶段 pre/post、stock 通用基线 pre/post、stock Quadro 阶段 pre/post，全部完整输出 |
| `cuda-sm/`（8）、`nvidia-smi/`（8） | 四阶段 pre/post CUDA SM 探针与 nvidia-smi 状态 CSV |
| `gemm/`（12） | stock 与解锁态的 4096³ 单次、8192³ 两轮原始 `.log` / `.txt` |
| `furmark/`（24） | stock 与解锁态各六轮的 console 结果和原始 GPU CSV |
| `quadro/`（22） | 未修改上游 `bench_opengl_quadro.py`（12,782 B，SHA-256 与上游记录一致）、上游 metadata、`analysis.json` / `.csv`、两状态各 5 个 `bench-run*.json`、`bench-events.txt`、`boot.json`、`gpu-errors.txt`；`quadro/tools/` 含采集与分析脚本副本 |
| `3dmark/`（6） | stock / 解锁态 3DMark Time Spy 摘要各一份，以及四个原始 `.3dmark-result`（17,183、17,044、17,098、17,140 分） |
| `summary/`（2）、`charts/`（5） | 风扇 100% 全部测试的汇总数据 JSON/CSV；GEMM、FurMark、Time Spy、Quadro、总览比值五张 PNG |
| `reports/`（4） | 本反馈包复用的四份本地完整报告：风扇 100% 汇总、张量+Quadro 解锁复测、Quadro A/B、stock 通用基线 |

**完整性与脱敏：**

- 原始 `loader.log` 与八个完整 `ssdiag` 均已附，不是只给摘要。日志含本机用户名（`Administrator`）、机器名、本机工作区路径和 PCI 实例 ID；`inventory.txt` 还含磁盘/分区 GUID。模板允许分享前脱敏；本包保留未改写原件，公开上传前请按自身要求检查或脱敏。正文没有写本机工作区绝对路径。
- 可选的 `python tools/collect_compat.py --log loader.log --log ssdiag.txt --out compat-profile.json` **未运行**，因此没有 `compat-profile.json`；不声称已生成该分诊文件。
- Quadro 的五个负载来自上游 `hawtmale-oss/ga102-3080ti-research` 的 [`bench_opengl_quadro.py`](https://github.com/hawtmale-oss/ga102-3080ti-research/blob/main/benchmarks/bench_opengl_quadro.py)，未修改；其 SHA-256 与项目证据 README 记录一致。
- `analysis.json` / `summary/*.json` 是分析产物；图表由 summary JSON 重绘。原始数据与派生图表分开存放。

## 性能对比 / Performance comparison

### 条件、工具与归属

- **共有条件：** 风扇 **100%**（用户设定）、功耗墙 **350 W**、驱动 **617.14**、VBIOS `94.02.59.00.05`、核心 **82/84 SM stock**；未锁频。风扇 100% 的默认曲线历史数据不混入。Quadro 专用测试时关闭 3DMark、Steam、FurMark。
- **对照归属：** 张量/通用性能是 A（stock，00:23:42）对 B（张量+Quadro，01:01:34）的跨 boot 对照。Quadro 专用测试是 B（01:01:34）对 C（重启后 stock，01:34:05）的跨 boot A/B。每组读回与性能测试均属于同一 boot；不是同一 boot 内切换。
- **组合态边界：** A/B 的通用与计算比较是“张量+Quadro 组合”对 stock，不是纯张量隔离。GEMM 的归因另由 FP32 strict、INT8、D2D 控制项支持；Quadro 的独立效应由专门的 OpenGL A/B 分离。更早的 `quadro = false` 仅张量运行不并入本表。
- **软件与计时：** PyTorch `2.11.0+cu128` / CUDA 12.8 的 `bench_v2.py`。4096³ 为 3 次预热后 **400 次计时中位**（单次）；8192³ 为两轮、每轮 3 次预热后 **100 次计时中位**，表中为两轮均值。INT8 为 `torch._int_mm`（5 次预热、50 次中位）；D2D 为 256 MiB。FurMark 2 / OpenGL 3.2.0，1920×1080、AA Off、每轮 60 s、连续六轮；3DMark `2.32.8919 s64` Time Spy Performance 预设 P、全屏、VSync Off、图形 2560×1440、CPU 测试 1920×1080，每状态两次。Quadro 计时见下文。

### 张量 GEMM

| 规模 | 精度 | 出厂 stock | 张量+Quadro 解锁 | 变化 |
|---|---|---:|---:|---:|
| 4096³ | FP16 | 67.10 TFLOPS | **111.10** | **+65.57%** |
| 4096³ | BF16 | 68.01 | **113.11** | **+66.31%** |
| 4096³ | TF32 | 33.79 | **55.64** | **+64.66%** |
| 4096³ | FP32 strict（控制） | 22.81 | 22.80 | -0.04% |
| 8192³（两轮均值） | FP16 | 66.89 | **106.14** | **+58.68%** |
| 8192³（两轮均值） | BF16 | 68.595 | **109.57** | **+59.73%** |
| 8192³（两轮均值） | TF32 | 36.525 | **60.64** | **+66.02%** |
| 8192³（两轮均值） | FP32 strict（控制） | 23.525 | 23.70 | +0.74% |

其他控制项：INT8 4096³ 两状态均为 **65.408 TOPS**（0.00%）；256 MiB D2D 从 837.52 到 832.86 GB/s（-0.56%，单次波动）；FP8 E4M3 **不适用**（sm_86 低于 `torch._scaled_mm` 要求的计算能力 8.9，未得到数值，不是 0 TFLOPS）。FP16/BF16/TF32 的约 **59–66%** 提升集中在张量速率选择器路径；FP32 strict 与 INT8/D2D 基本不变，未显示 GPU 频率或功耗墙被改变。

### 通用图形：FurMark 与 3DMark Time Spy

**FurMark 2** 六轮连续运行（含冷启动，无主动冷却）：

| 指标 | 出厂 stock | 张量+Quadro 解锁 | 变化 |
|---|---:|---:|---:|
| 全六轮均值 | **14,044.833** | **14,044.833** | **0.000%** |
| 六轮 CV / 极差 | 0.791% / 2.115% | 0.618% / 1.289% | — |
| Run 3–6 平台均值 / CV | 13,985.75 / 0.174% | 13,989.25 / 0.100% | **+0.025%** |
| 最高温 / Hotspot | 55–59 / 69–73 °C | 55–59 / 69–73 °C | 基本一致 |
| 高负载平均功率 | 345.6–348.1 W | 346.2–348.0 W | 基本一致 |

stock 六轮：14,258 / 14,068 / 14,010 / 13,969 / 13,961 / 14,003；解锁六轮：14,156 / 14,156 / 14,006 / 13,995 / 13,975 / 13,981。没有可测的 FurMark 收益。

**3DMark Time Spy（2.32.8919 s64）**：

| 指标 | stock 两次均值 | 解锁态两次均值 | 变化 |
|---|---:|---:|---:|
| 总分 | 17,113.5 | 17,119 | +0.032% |
| Graphics score | **18,935** | **18,928.5** | **-0.034%** |
| CPU score | 11,079 | 11,105 | +0.235% |
| Graphics Test 1 | 124.08 FPS | 124.315 FPS | +0.189% |
| Graphics Test 2 | 108.045 FPS | 107.805 FPS | -0.222% |
| CPU test | 37.225 FPS | 37.31 FPS | +0.228% |

stock 两次为 17,183 / 17,044（Graphics 18,943 / 18,927），解锁为 17,098 / 17,140（Graphics 18,921 / 18,936）。最高 GPU 温度约 58–59 °C、高负载均温约 54–55 °C，两状态基本一致。Time Spy 与 FurMark 都没有显示通用图形收益。

### Quadro 专用 OpenGL A/B

Quadro 覆盖不是 PCI ID 伪装，也不加载 Quadro 驱动；它把 `SETUP_SMOOTHLINE`、`SETUP_POLYMODE`、`SETUP_TWOSIDED_LIGHT` 强制为 QUADRO 并打开 `TFQ` / `SM_TTU`。因此这里测对应的 OpenGL 固定功能路径，而不是用 Time Spy/FurMark 代替。使用上游**未修改**的 `bench_opengl_quadro.py`：OpenGL 4.6 / NVIDIA 617.14、1920×1080 FBO、640,000 三角形 / 960,000 线条；每负载 5 帧预热 + 30 帧计时，`glFinish()`；每个状态 **5 次独立 Python 进程**，同一脚本、同一参数、同一采集脚本。

| 工作负载 | 类别 | 解锁态 5 次均值 / 中位 | 出厂 stock 5 次均值 / 中位 | 均值加速 | 中位加速 |
|---|---|---:|---:|---:|---:|
| `smooth_lines_960k` | **目标：`GL_LINE_SMOOTH`** | 1380.08 / 1386.2 FPS | 44.34 / 44.4 FPS | **31.12×** | **31.22×** |
| `twosided_lit_640k` | **目标：`GL_LIGHT_MODEL_TWO_SIDE`** | 4434.90 / 4510.0 FPS | 157.00 / 156.7 FPS | **28.25×** | **28.78×** |
| `cad_twosided_smooth_wire` | **目标：CAD 双面 + 平滑线框组合** | 913.66 / 911.1 FPS | 27.68 / 27.7 FPS | **33.01×** | **32.89×** |
| `baseline_flat_tris` | 控制：平坦三角形 | 4398.10 / 4310.0 FPS | 4451.12 / 4392.3 FPS | 0.99× | 0.98× |
| `polymode_wire_640k` | 控制：stock 已是 `poly=QUADRO` | 1362.54 / 1347.9 FPS | 1611.28 / 1619.0 FPS | 0.85× | 0.83× |

三个目标路径获得 **28.25–33.01×**（中位 28.78–32.89×）提升，而两个控制路径没有同量级收益。尤其 `polymode_wire_640k` 在 stock 的 `0x823808` 请求位中本已是 `poly=QUADRO`（有效 `READOUT_0=0x233`），所以不把它算作本次新增收益；它反而回落到 0.85×，说明整卡并非普遍变快。解锁态 `twosided_lit_640k` 有一个偏低样本 4,119.4 FPS（CV 3.99%），故同时给出均值与中位。该测试只覆盖三条合成 OpenGL 路径，未验证实际 CAD 应用。

### 结论与复用的图表

**解锁的收益分成两块且相互独立：** 张量 GEMM FP16/BF16/TF32 约 **+59–66%**；Quadro 专用 OpenGL 三条路径 **+28.25–33.01×**。通用图形（FurMark、Time Spy Graphics）、FP32 strict、INT8、D2D 没有实质提升。核心保持 82/84 SM，收益不是来自核心数、功耗墙或频率设置。

五张图作为附件 `charts/` 提供：`01-gemm.png`、`02-furmark.png`、`03-3dmark.png`、`04-quadro-opengl.png`、`05-overview-ratio.png`（对数轴解锁/出厂总览）。图由 `summary/fan100-all-tests-summary-data.json` 重绘；本报告中的所有表格数字均可在该 JSON/CSV、四个 3DMark 原始结果、GEMM/FurMark 原始输出和 `quadro/analysis.json` 中追溯。

## 限制条件与相关记录 / Limitations and related reports

**限制与未验证：**

- 单卡、单平台、单机。通用/计算性能只有一个解锁 boot 与一个 stock 基线；4096³ GEMM 单次、8192³ 两轮、FurMark 六轮、3DMark 两次、INT8/D2D 各单次。Quadro A/B 每状态 5 次独立运行，但每个状态只有一个 boot。没有长时间稳定性/热浸、显存压力、S3/S4 睡眠恢复、休眠或完全断电复测、Linux、其他驱动/VBIOS、其他 Fan/功耗曲线、多 GPU/eGPU 数据。
- 对照是跨 boot 观测，未随机化顺序；Quadro A/B 先测解锁态、正常重启后再测 stock。状态读回与测试同 boot，但解锁/stock 之间不是同 boot 动态切换。目标路径 28–33× 的效应量远大于控制项和运行漂移；仍不把这些结果外推到未测的实际 CAD 工作负载。
- 本次只验证官方 rc7 的 GA102 双解锁组合。没有核心解锁、没有 OVR race、没有 VBIOS 刷写、没有修改频率/功耗墙/风扇控制。风扇 100% 是用户设定，因此结果不代表默认风扇曲线。Quadro override 默认 ON；本次显式 `quadro = true`，没有单独的纯张量隔离数据。更早的 `quadro = false` 仅张量运行单独记录，不与本报告合并。
- Quadro 只能限定为这三条 OpenGL 路径的硬件覆盖；未运行真实 CAD 应用、未加载/对比 Quadro 驱动，也不声称通用 3D 或游戏会加速。INT8/D2D 无收益，FP8 在 sm_86 不适用。
- stock raw 值跨重启有差异（`0x823808=0x01000380` 或 `0x01100080`；SS raw 可为 `0x57420063/0x3` 或 `0/0`）；两状态的有效 READOUT 相同且 `ssdiag` 均判 `NOT_UNLOCKED`。本报告只用有效读回、VERDICT、核心读回和 A/B 判定；原始附件保留差异，不据此声称 unlock 残留。
- 当前机器处于最后一次 stock boot（01:34:05）；解锁为每 boot 易失状态。若重启/断电后需要再次解锁，需重新执行 F 盘流程。

**相关记录及本报告新增的信息：**

- 上游模板：[02-hardware-report.yml](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/.github/ISSUE_TEMPLATE/02-hardware-report.yml)。相关讨论：[#373](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/373)（Quadro override 相关实现/讨论）、[#421](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/421)（`2216` 上 rc6 SS + Quadro 及 Quadro 隔离 A/B）、[#404](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/404) / [#169](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169)（GA10x/GA102 OPT 与实验臂记录）；上游 Quadro 证据档：[tu106-1f07/quadro-409654-20261229](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/evidence/tu106-1f07/quadro-409654-20261229/README.md)；[rc7 release notes](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/release/RELEASE-NOTES-2.3.0-rc7.md)。
- 本报告补充的数据点是 **RTX 3090 24 GB GA102 `10de:2204` + MSI MEG X570 GODLIKE + 官方 v2.3.0-rc7**：EFI 中张量与 Quadro 两类写入的完整日志、Windows 侧同 boot pre/post 读回、核心保持 82/84 SM 的独立 CUDA/OVR 确认，以及带控制项的专用 OpenGL A/B。它还给出了风扇 100%/350 W 下通用图形、FP32 strict、INT8、D2D 的定量无收益对照，帮助区分“张量/Quadro 专项收益”与“整卡普遍提速”。先前仅张量运行未并入本报告，也未随本包附带其日志；`reports/` 保存了风扇 100% 汇总、本次解锁复测、Quadro A/B 和 stock 通用基线报告。本报告只使用 2027-01-02 这次双解锁及其 A/B 数据。

## 附录 / Attachments
sha-256 e82dfd670b5736e31bf97226fba4ff6e58369ad7c4dd951ec3947f144a2e0c6d
[3090-ga102-tensor-quadro-feedback.zip](https://github.com/user-attachments/files/37085092/3090-ga102-tensor-quadro-feedback.zip)
