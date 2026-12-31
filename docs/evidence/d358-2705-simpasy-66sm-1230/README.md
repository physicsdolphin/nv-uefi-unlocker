# D#358 评论 20905257 — RTX 4070 Ti SUPER（AD103 `2705`）`ssdiag 0.9.13` 汇总图：33/40 TPC = 66/80 SM，SS/Quadro override 生效、未执行 OVR（2026-12-30）

来源：[Discussion #358 评论 20905257](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20905257)（报告者 `Simpasy`，2026-12-30T09:28:38Z；归档日期 2026-12-30）

## 结论先行

- **材料性质**：评论只有一张 1600×2558 图片（原 alt 文本 `ssdiag_result`），内容为标题“nv-uefi-unlocker • ssdiag 0.9.13 结果汇总”的**整理卡片**，副标题明确写“RTX 4070 Ti SUPER / AD103 · 只读诊断报告字段提取（仅汇总已有数据）”；卡片第 06 节也写明“日志不含 tx.ini / loader.log；以下为由读回值反推的配置”。**不是原始 `ssdiag` 文本、`loader.log` 或 `tx.ini`**，没有原始日志/报告附件，也没有解锁前（stock）基线。
- **卡与平台**：NVIDIA GeForce RTX 4070 Ti SUPER，AD103 `10de:2705`（SUBSYS `141C196E`，BDF `01:00.0`，PnP DeviceID `PCI\VEN_10DE&DEV_2705&SUBSYS_141C196E&REV_A1\4&d0bdf66&0&0009`，`PMC_BOOT_0=0x193000a1`）；VBIOS `95.03.45.80.cb`（nvapi），驱动 `32.0.15.9186`（591.86，2026-01-20）**LEGACY**（`EnableGpuFirmware` 未设）。平台细节未给；卡片标注 Secure Boot OFF、SDEV absent、RTD3 policy absent。
- **满 die / 当前拓扑**：AD103 满 die 7 GPC（6/6/6/4/6/6/6 TPC/GPC）×2 SM = **40 TPC / 80 SM**；当前 **33/40 TPC = 66/80 SM**（该卡官方 66 SM 规格）。卡片明确 `before → after = 66 → 66 SM`、`before 基线未提供，Ada SS 解锁不改 TPC 矩阵`。
- **缺口构成**：
  - `GPC0.TPC0` `[OFF]`：OPT 层关闭（`OPT_TPC_GPC_DISABLE` bit0=1），非 OVR 可恢复层；
  - `GPC1.TPC0` `[REC]`：plain RECONF 切口（`OPT_TPC_GPC_RECONFIG` bit0=1，`CTRL=0`，`OVR=0`），卡片称其为**唯一可争取的 RECONF 切口**（`+1 TPC / +2 SM` → 68/80 SM），但**本次未执行 OVR-race**；
  - `GPC3` 整组 `[OFF][OFF][OFF][OFF]`：`STATUS_OPT_GPC disabled_mask=0x8`、`OPT_GPC_DISABLE 0x820350=0x8`、`active_mask=0x77`（6/7 GPC 活动），整 GPC 禁用（4 个 TPC 行，`STATUS_OPT_TPC_GPC[3]=0x3f`）；
  - `GPC5.TPC4` `[DEF]`：受保护缺陷（`OPT_TPC_GPC_DISABLE` bit4=0x10），不应强开。
- **解锁/选择器状态（按卡片）**：徽标 `UNLOCKED (override values live)`、`ReBAR 16 GiB`、`CANARY intact`、`66 / 80 SM`；`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT_1=0x00000000 [full speed]`、`QUADRO 0x823808=0x03900888` / `READOUT_0=0x00000300`（Quadro override 生效）、`AD1X_XVE_PLM / FUSECTRL_PLM / FUSEOPT_PLM=0xffffffff (OPEN)`、`EN_SW_OVERRIDE=1`；ReBAR `BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14 (cap_idx=14/14)`，配置反推为 `size_idx 14/14, target pair 14/8 → 16 GiB (xve_pair)`；canary `0x0164c0de/0x0165cafe intact`。这里的 `UNLOCKED` 指 **SS/Quadro override 值在效**，不是 TPC 解锁；TPC 仍 66 SM。
- **边界**：无原始 `ssdiag` 文本、无 `loader.log`/`tx.ini`、无 stock 基线原始 dump、无 CUDA `%smid` 测试、无负载/性能数字、未执行 OVR；卡片部分中文字符因字体缺字形显示为方框（数值仍可读）。本档按“图像+转录”归档，不将其视为原始固件证据。

## 图片转录

原图：1600×2558 PNG，详见 [`ssdiag-summary-4070tis-2705.png`](ssdiag-summary-4070tis-2705.png)（SHA-256 `1e6afc3e99c332d38ea684c5cd403f5eb0e1a30a8a3234fdb8585f25ba42ad7c`）。

### 01 型号 / PCI ID

| 字段 | 值 |
| --- | --- |
| 型号 | NVIDIA GeForce RTX 4070 Ti SUPER |
| PCI ID | `10de:2705` |
| SUBSYS / BDF | `141C196E` · `01:00.0` |
| PnP DeviceID | `PCI\VEN_10DE&DEV_2705&SUBSYS_141C196E&REV_A1\4&d0bdf66&0&0009` |

### 02 VBIOS / 驱动

| 字段 | 值 |
| --- | --- |
| VBIOS | `95.03.45.80.cb`（nvapi） |
| 驱动 | `32.0.15.9186`（591.86）· 2026-01-20 |
| GSP 状态 | `EnableGpuFirmware unset`（LEGACY 模式，非 GSP） |

### 03 Die / 满 die SM

| 字段 | 值 |
| --- | --- |
| PMC_BOOT_0 / die | `0x193000a1` → `die=0x193`（AD103） |
| 满 die 拓扑 | 7 GPC（6/6/6/4/6/6/6 TPC/GPC）× 2 SM = 40 TPC / 80 SM |
| 当前活跃 | **33/40 TPC = 66/80 SM**（该卡官方 66 SM 规格） |

### 04 Ada TPC 寄存器数组（顺序：GPC0 → GPC6）

| 寄存器 | 值 |
| --- | --- |
| `OPT_TPC_GPC_DISABLE` | `[0x00000001, 0x00000000, 0x00000000, 0x0000000f, 0x00000000, 0x00000010, 0x00000000]` |
| `OPT_TPC_GPC_RECONFIG` | `[0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000]` |
| `CTRL_OPT_TPC_GPC` | `[0x00000000 × 7]` |
| `GPC_OVR`（`0x820a40+4g`） | `[0x00000000 × 7]` |
| `STATUS_OPT_TPC_GPC` | `[0x00000001, 0x00000001, 0x00000000, 0x0000003f, 0x00000000, 0x00000010, 0x00000000]` |

卡片附注：

- `STATUS_OPT_GPC 0x820c1c`：`disabled_mask=0x8`，`active_mask=0x77`，`6/7 GPC`；
- `OPT_GPC_DISABLE 0x820350=0x00000008`；`OPT_GPC_DEFECTIVE 0x8205c4=0x00000000`；
- `STATUS = OPT | (RECONF & ~OVR) | CTRL`（GPC3 `STATUS=0x3f` 对应整组 GPC 禁用行）。

### 05 TPC 矩阵（after）

卡片标注：`before → after = 66 → 66 SM`；`before 基线未提供`；`Ada SS 解锁不改 TPC 矩阵`。

```text
      TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
GPC1  [REC] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC3  [OFF] [OFF] [OFF] [OFF] [  -] [  -]   0 TPC / 0 SM (GPC disabled)
GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC5  [ ON] [ ON] [ ON] [ ON] [DEF] [ ON]   5 TPC / 10 SM
GPC6  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
total: 33/40 TPC active = 66/80 SM | cuts: 1 fuse/OFF, 1 RECONF, 1 DEF (protected), 4 in GPC-disabled rows
唯一可争取的 RECONF 切口：GPC1.TPC0 (+1 TPC / +2 SM)，本次未执行 OVR-race
```

- 账目核对：缺失 7 TPC = 1（GPC0 OPT）+ 1（GPC1 RECONF）+ 4（GPC3 整组禁用，该 GPC 只有 4 个 TPC 槽）+ 1（GPC5 DEF）= 7；40 − 7 = 33 TPC = 66 SM。
- `GPC3` 在满 die 拓扑中为 4 TPC/GPC，因此矩阵 TPC4/TPC5 显示 `-`；整 GPC 被 `OPT_GPC_DISABLE=0x8` 禁用后，`STATUS_OPT_TPC_GPC` 该行读回 `0x3f`（卡片按整组禁用行标注）。

### 06 解锁配置 / 命令（卡片反推）

| 字段 | 卡片内容 |
| --- | --- |
| 诊断命令 | `.\ssdiag-x86_64-windows-0.9.13.exe` |
| 配置来源 | 日志不含 `tx.ini` / `loader.log`；以下为由读回值反推的配置 |
| FEAT / SS | `FEAT_PLM=0xffffffff`；`SS0=0x88888888`；`SS1=0x00000008`；`READOUT_1=0x00000000 [full speed]` |
| Quadro | `QUADRO 0x823808=0x03900888`；`READOUT_0=0x00000300` → Quadro override 已开（卡片注明 rc6；中文缺字形） |
| Ada PLM gates | `AD1X_XVE_PLM / FUSECTRL_PLM / FUSEOPT_PLM = 0xffffffff (OPEN)`；`EN_SW_OVERRIDE=1` |
| ReBAR | `BAR1 16384 MiB`，`size_idx 14/14`，`target pair 14/8` → `16 GiB (xve_pair)` |
| CANARY | `CANARY_A/B=0x0164c0de/0x0165cafe intact` |
| 平台 | Secure Boot OFF · SDEV absent · LEGACY（后接缺字形）· RTD3 policy absent |

### 07 结果（读回 SM / CUDA `%smid` / 负载）

| 字段 | 卡片内容 |
| --- | --- |
| 读回 SM | 66 SM（`33/40 TPC active; GR_UNIT_TPC sum=33 MATCH`） |
| VERDICT | `UNLOCKED (override values live)` |
| CANARY | `intact + SS live - no reset, nothing rewrote the state after handoff` |
| ReBAR | `BAR1 base 0xf800000000` · `aperture 16384 MiB` · `live_idx=14 (cap_idx=14/14)` |
| CUDA `%smid` | 未提供（日志中无 CUDA 测试） |
| 负载 / 性能 | 未提供（需另做解锁前后对比） |

页脚：数据来源 `ssdiag-x86_64-windows-0.9.13.exe 只读报告 · 仅整理已有字段，缺失项如实标注 · 2026-12-30`。

## 判读与限制

1. **不是原始读回件**：本评论只有整理后的汇总 PNG；无原始 `ssdiag` stdout、`loader.log`、`tx.ini`、截图对应终端或哈希。卡片本身也声明配置为“由读回值反推”，且未给 `before` 基线——`66 → 66 SM` 只能说明汇总时 TPC 矩阵仍为 66 SM，不能反推解锁前的原始缺口状态。
2. **`UNLOCKED` 指 SS/Quadro override，不是 TPC 解锁**：`FEAT_PLM=0xffffffff`、`SS0/SS1`、`QUADRO=0x03900888` 读回在效，但 TPC 仍为原厂 33/40 = 66 SM；本卡未做 OVR-race。`VERDICT UNLOCKED` 是 ssdiag 对 override 在效的判定，不能被写成“66→68/80 SM”或“TPC 已回收”。
3. **可回收切口判断**：按 `STATUS = OPT | (RECONF & ~OVR) | CTRL` 与卡片给出的数组，`GPC1.TPC0` 是唯一 plain RECONF（`OPT=0, RECONF=1, CTRL=0, OVR=0`），理论 `+1 TPC / +2 SM`（66→68 SM / 68/80）可交给标准 Ada OVR race；但这需要真实执行并读回 `OVR=1` / `STATUS` 清位 / GPU-Z/CUDA 复核，本卡尚未做。`GPC0.TPC0` 是 OPT 层、`GPC3` 是整组 GPC 禁用（`OPT_GPC_DISABLE=0x8`）、`GPC5.TPC4` 是受保护 DEF，均不属标准 OVR 可回收范围；尤其不要尝试强开 `GPC5.TPC4`。
4. **与已知 AD103 样本的关系**：`2705` 已在兼容性矩阵中（#410 / #237 等）；本卡的 stock 形状（1 OPT + 1 RECONF + 1 整 GPC 禁用 + 1 DEF，66 SM）是又一个逐卡缺口样本，说明 4070 Ti SUPER 的 66 SM 并非都只有单一 plain REC 切口。该图像本身不能证明卡的实际运行稳定，也没有性能 A/B。
5. **缺失项如实记录**：平台/主板/CPU/Windows build 未给；CUDA `%smid`、GEMM、负载/功耗/温度、S3/S4/长稳均未提供。卡片部分中文字符在源 PNG 中就是缺字形方框（如“开/默认/模式”等位置），本档仅转录可辨数值并在必要处标注，未猜补原文。
6. **归档边界**：本目录只保留原始 PNG 与逐字节 SHA-256；不包含任何 NVIDIA 固件、密钥、解密产物或生成的 payload。图片元数据为空（无内嵌个人信息）。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD103 节）
- 同 `2705` 的 OVR 现场样本：[issue410-2705-gigabyte-ovr-gpc1-1230](../issue410-2705-gigabyte-ovr-gpc1-1230/README.md)（Gigabyte，`GPC1.TPC0` RECONF → 68/80 SM）；其他 `2705` 样本见 `docs/community-reports{,.en}.md` 与 `docs/compatibility{,.en}.md`，均不改变本评论未执行 OVR 的事实
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20905257>
