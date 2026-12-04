# RTX 3060 Ti（GA104 `10de:2489`）D#320：v2.2.0 解锁后约 1.8×（benchmark-only）

来源：[discussion #320](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/320)，
2026-12-04，作者 betechyou。正文为 HTML（作者披露使用了 AI 辅助整理/计算/翻译）；
**第 2–7 节在导入中丢失**，本档案只覆盖现存的第 1、8、9 节。

## 配置

| 项 | 值 |
|---|---|
| GPU | Gigabyte RTX 3060 Ti 8 GB，GA104 `10de:2489`，SUBSYS `1458:405E`，BDF `06:00.0` |
| VBIOS | `94.04.46.80.ad` |
| 主板 / BIOS | Gigabyte B450M DS3H V2 / `F64a` |
| CPU / RAM | Ryzen 5 5600X / 48 GB DDR4 |
| OS / 驱动 | Windows 10 Pro 22H2 `19045.6466`，驱动 `621.40`（WDDM），Secure Boot 关 |
| 工具 | NV-UEFI-Unlocker **v2.2.0**；Python 3.12.10、PyTorch 2.9.1+cu128、CUDA 12.8 |

## 报告数字

- 解锁后（报告称 stock）：**TF32 1.81×、FP16 1.78×、BF16 1.74×**。
- “With additional tuning”后的绝对值：**TF32 32.689 / FP16 64.056 / BF16 62.443 TFLOPS**。
- 未给出锁定态绝对值、迭代次数、时钟/功耗、矩阵规模，也未说明是否同一 boot。

## 判读与边界

- **没有 EFI 读回或 ssdiag 判词**。报告者明确写道：脚本里的 `LOCKED` 是硬编码
  标签，不是硬件状态检测；`ssdiag` 的 boot 后读回尚未做。因此本档案把它记为
  **benchmark-only**，不进入“已验证解锁”档。
- 1.8× 是吞吐比，不是读回证据；“additional tuning”是否是超频（核心/显存）
  未说明。若含 OC，32.689/64.056/62.443 与 1.8× 不是同一状态，必须分列。
- 单卡单系统；长期稳定性、睡眠/休眠、驱动重载都未测。
- 量级自洽（条件性）：64.056 FP16 ≈ 3060 Ti 标称稠密张量峰值 64.8 TFLOPS 的 99%
  （TF32 32.689 vs 32.4；按 1.665 GHz boost），与“门开、张量路径回到满速”的形状
  一致——但这要求基准是 FP32 累加且时钟为 stock，二者都还缺方法学；不能当证明。
- 与 `2489` 首样本 #199（Lenovo OEM，FP16/FP32acc 30.25→56.41 = 1.86×，锁定态
  = 64.8 峰值的 46.7%）相比，本报告的 1.78× 略低；若其锁定基线确实更高，更可能
  是时钟/平台/boot-age 差异——需要锁定态绝对值才能定位。

## 待补（回复中已请求）

1. 正文第 2–7 节：基准方法、矩阵规模、迭代/预热、锁定与解锁绝对值、时钟/功耗、
   是否同一 boot。
2. 解锁 boot 的 `ssdiag 0.8.24 --select 2489` 输出（`CANARY`/`VERDICT`/`PLM`/
   `SS0`/`SS1`），以及一次正常引导的锁定态对照。
3. “additional tuning”是否 OC；若是，给出 stock 解锁与 OC 解锁两组数值。
4. 基准脚本或 gist，便于复算。

## 边界

- 本档案只记录报告者提供的数值与自述，不重新测量。
- 单次报告、单卡；不代表 `2489` 全 SKU 或全部 B450 平台。
