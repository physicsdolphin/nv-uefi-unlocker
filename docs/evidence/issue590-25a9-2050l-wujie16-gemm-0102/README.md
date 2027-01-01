# Issue #590 — 机械革命 WUJIE16 Pro + RTX 2050 Laptop 4GB（GA107 `10de:25a9`，hybrid 无 MUX）：v2.2.1 全绿 + ssdiag UNLOCKED + 同引导 GEMM A/B（2027-01-02）

来源：[Issue #590](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/590)（报告者 `bg2019`，2027-01-01T17:23:19Z 提交；labels `documentation`, `report`, `ampere`, `mobile`；0 条评论；正文中文）。完整 `loader.log`/`ssdiag.txt`/`inventory.txt`/`compat-profile.json`/GEMM 原始数据托管于 [Gist `e727c23a72f4b2e63025532f10372763`](https://gist.github.com/bg2019/e727c23a72f4b2e63025532f10372763)（归档时 updated `2027-01-01T17:22:41Z`；8 个文件全部下载归档）。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 2050 Laptop 4 GB，GA107 `10de:25a9`，SUBSYS `551D1B50`，BDF `01:00.0`，VBIOS `94.07.5e.00.39`；机械革命 WUJIE16 Pro（i7-12700H + 64 GB DDR4-3200，BIOS `Q3ANWJ.16`）+ Windows 11 25H2 `26200.10253` + 驱动 621.47（legacy）。**混合输出（Intel Iris Xe `8086:46a6` + RTX 2050，无 MUX、非独显直连）**；纯 UEFI；解锁前 BIOS 关 Secure Boot；BitLocker Off、快速启动关、AC 供电；ReBAR `current 4096 MiB`（size_idx 12）。
- **保留条件**：该机 NVIDIA 适配器注册表键设 **`EnableRuntimePowerManagement = 0`**（RTD3 suppressed；FAQ `#relock-winrtd3` 路线，#254/#266 实证形态），ssdiag 读回 `RTD3 policy = 0 (suppressed)`；未设该键的对照轮未做。
- **工具**：**v2.2.1**（`BOOTX64.EFI` SHA-256 `3aa2b2c3…ba976`，656,384 B，2026-12-08 构建；kit `make-usbroot.ps1` badge 模式自动识别 family `ga102`，GSP 取自本地 DriverStore 621.47）+ `ssdiag 0.8.24`。
- **过程**：1 TB U 盘尾缩 2.9 GiB FAT32；第 1 次引导在确认屏误按 F8 → `CONFIRM: Special(FUNCTION_8) - ABORT to Windows, NOTHING was unlocked this boot (zero GPU writes)`（零写中止已留档）；U 盘根放 `i_know_what_i_am_doing.txt`（内容 `5`）后重引导 → armed 5 s 倒计时自动执行；无 `tx.ini`、无其他 marker；事务后自动链回 Windows Boot Manager。
- **EFI 结果（v2.2.1，target `10de:25a9`，family `ga102`，V67 64000 B）**：事务全绿（完整 53,779 B `loader.log` 见档案）。
- **系统内验证（ssdiag 0.8.24）**：`UNLOCKED (override values live)`、`CANARY intact`；解锁前一轮 inventory 时 SB ON、RTD3 absent（前后状态均有留档）。
- **性能（同一引导内锁定/解锁 A/B，未重启）**：PyTorch 2.16.0+cu135 / Python 3.13.12，`torch.matmul`，FP16/BF16 关约简累加（纯 FP32 acc）、TF32 开、FP32 SIMT 对照；每态测量前后 ssdiag 校验。**锁定态非冷启动基线**，而是同引导内用 `ssdiag --target-offset` 写回引导早期冷态（SS0=`0x27702012`、SS1=`0x0`、`READOUT_1=0x00400080`），测后 `--reapply` 恢复（`0x88888888`/`0x8`、`READOUT_1=0`）。功耗/频率（负载中 8 次采样）：SM 1620–1732 MHz、45.0–48.8 W、P0、68–73 °C。
  - 固定尺寸（中位 TFLOPS）：N=4096 FP16 11.79→13.86（1.18×）、**BF16 14.23→22.32（1.57×）**、TF32 6.90→9.86（1.43×）、FP32 对照 3.39→3.32（0.98×）；N=8192 BF16 1.05×/TF32 1.45×。
  - Shape 扫描：BF16 2048–6144 均 1.51–1.88×（最佳 21.5–22.6 TFLOPS ≈ 同时钟 16 SM 理论 27 TFLOPS 的 80–84%）；FP16 部分 shape（4096/5120/7168/8192/10240）与 BF16 大 shape 为 ~1.0×——与 FAQ"cuBLAS kernel 按出厂半速硬件校准，解锁后部分 shape 选中次优 kernel（差 1.2–1.9×）"一致；测量期间 ssdiag 始终 `UNLOCKED`，非回锁。
- **与既有记录的关系**：#554 为同 `25A9`（Lenovo 21CX，v2.3.0-rc6 `tx.ini` 的 `tpc_unlock = all-off` 触发 `ETpcEdit`——GA107 TPC-EDIT 不支持，非本机形态）；#142 为 `25ad` 首个 in-OS UNLOCKED（无严格 A/B）；本报告为 **`25a9` 首个 in-OS UNLOCKED + 同引导锁定/解锁 GEMM A/B 数据点**，也是 v2.2.1 默认盘（无 `tx.ini`）全链通过的无 MUX hybrid 样本。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-590-body.md` | — | 正文全文（中文） |
| `loader.log` | 53,779 | v2.2.1 完整 loader 日志 |
| `ssdiag.txt` | 36,916 | 解锁后 ssdiag 0.8.24 完整输出 |
| `inventory.txt` | 4,131 | 解锁后只读 inventory（RTD3=0 suppressed） |
| `compat-profile.json` | 12,410 | `collect_compat.py --redact-local` 生成（79 字段） |
| `gemm_bench_locked.json` / `gemm_bench_unlocked.json` | 2,027 / 2,029 | 固定尺寸 GEMM 原始数据 |
| `sweep_locked.txt` / `sweep_unlocked_after.txt` | 1,504 / 1,504 | Shape 扫描原始数据 |

## 限制条件

- 单机 n=1；hybrid 无 MUX、内屏在核显；保留只靠驱动级 RTD3 键，**未做不设键对照轮**，未测 BIOS 隐藏 ACPI D3 开关或 HDMI 欺骗器。
- 未测：S3/S0ix、S4、长时烤机、真实应用负载（仅合成 GEMM）、驱动升级/重装后键与解锁的存活性。
- A/B 的"锁定态"为同引导寄存器写回模拟（方法见上），非冷启动基线；无跨引导 A/B。
- 相关：#554（同 25A9 失败形态）、#142（25ad）、#383（25a2 hybrid A/B）、#321/#266/#254/#126（hybrid RTD3 键保留实证）。
