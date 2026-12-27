# D#358 — MSI RTX 2070 SUPER Gaming X 8GB（TU104 `1e84`）：v2.3.0-rc5 SS 解锁 + `tpc_unlock = all-off` 回收 3 个健康 OFF（40→46 SM）

来源：[Discussion #358 评论 20789009](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20789009)（2026-12-27，报告者 `Talgitian`；Phase 2 更新见[回复 20795799](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358?discussioncomment=20795799#discussioncomment-20795799)）
归档日期：2026-12-28

## 结论先行

- **完整成功解锁分享（两阶段）**：MSI RTX 2070 SUPER Gaming X 8 GB（TU104 `10DE:1E84`，SUBSYS `373E1462`，VBIOS `90.04.86.00.62`，原厂卡），官方 **v2.3.0-rc5** + `tpc_unlock = all-off`，EFI/Windows 双读回 + CUDA `%smid` 全覆盖证实：
  - 厂态 **20/24 TPC = 40/48 SM**（3 个健康 `[OFF]` + 1 个 `[DEF]`，**无整 GPC 关闭**；GPC1/2/3 的 TPC0 OFF，GPC0.TPC3 为 DEF）。
  - **Phase 1（仅 SS 解锁，40 SM）**：FP16 4096² 38.271→61.403 TFLOPS（+60.4%）、8192² 38.618→62.204（+61.1%）；15 分钟稳定测试 900.9 s / 862 采样 / 62/62 正确性检查 PASS，无 CUDA 错误/mismatch。
  - **Phase 2（SS + TPC，46 SM）**：`all-off` 回收 3 个 `[OFF]`（GPC1.TPC0 / GPC2.TPC0 / GPC3.TPC0），保留 GPC0.TPC3 `[DEF]`；20→23 TPC、40→46 SM（+15%），CUDA `%smid` 观测到全部 46 个 ID（0–45）。FP16 4096² 较 SS-only 60.225→63.737 TFLOPS（**+5.8%**），较 stock 38.271→63.737（**+66.5%**）；FP32 较 SS-only 8.945→9.950（**+11.2%**），较 stock 9.050→9.950（+9.9%）。15 分钟复测 PASS（900.9 s / 957 采样 / 62/62 正确性）。
- **ReBAR 未解锁**：本卡 BAR1 aperture 仍为 **256 MiB**，`tx.ini` 只有 `tpc_unlock = all-off`，未配置 loader ReBAR 臂。本文末尾按请求给出 **ReBAR 建议**（8 GB / usable FB 8192 MiB → `rebar = auto` 选 **8 GiB / 8 GiB（13/7）**；ASUS PRIME Z270-A 老平台需 BIOS Above 4G/Re-Size BAR，并可能需要 `rebar_realloc = best-effort`；注意易失 XVE 的 S3 风险）。
- **与原表假设的重要修正**：`docs/turing-tpc-unlock-matrix.md` 原先写“2070 SUPER 40 SM 典型是 5 个完整 GPC（整 GPC 被裁），当前基本无法补回”；本卡实测 **6/6 GPC 全活、3 个活 GPC 内分散 OFF**，说明 40 SM 的缺口形态并非只有整 GPC 裁切；**必须逐卡读回**，不能仅凭 40 SM 标称推断不可恢复。
- **限制**：单卡单机测试；BAR1 未放大；长稳只做到 15 分钟；报告者自述更长时稳定性与 AI 推理待测；Phase 1 的 15 分钟原始文本未在 zip 中（CSV 与 loader 日志随 zip 归档），Phase 2 有完整 60 s/15 min 文本和 CSV；SM-ID 结果为控制台抄录，未附 HWiNFO 热点截图（报告者口述峰值 95 °C hotspot）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Talgitian` |
| GPU | MSI RTX 2070 SUPER Gaming X 8 GB，TU104 `10DE:1E84`（SUBSYS `373E1462`），BDF `01:00.0`，PCIe Gen3 x16；VBIOS `90.04.86.00.62` |
| Die 满配 | TU104：6 GPC × 4 TPC × 2 SM = 24 TPC / 48 SM（`PMC_BOOT_0=0x164000a1`） |
| 主机 | ASUS PRIME Z270-A + i7-7700K + 32 GB DDR4；Win11 Pro 24H2 |
| 驱动 | 621.47，GSP 620.85.01，PyTorch 2.14.1+cu130，CUDA 13.0 |
| 功耗 | 215 W（100%），OC disabled；SS 解锁后 FP16 负载约 195–200 W 采样 |
| 工具 | 官方 **v2.3.0-rc5**；`ssdiag 0.9.0`；USB UEFI 引导；all-gates 12 写载荷（64,000 B，`fnv1a32=0xa3e49685`） |
| 配置 | `tpc_unlock = all-off`（Phase 2）；未配置 `rebar`；未使用 marker |

## 厂态 TPC 矩阵与读回（Phase 1，v2.3.0-rc5）

`ssdiag 0.9.0` 基线（2026-12-27，同 boot，SS 解锁后、TPC 解锁前）：

```text
STATUS_OPT_GPC 0x00021c1c = 0x00000000 disabled_mask=0x0 active_mask=0x3f active_gpc=6/6
GPC fuse masks: OPT_GPC_DISABLE 0x00020350 = 0xbadf5040 [PRIV_VIOLATION]
                OPT_GPC_DEFECTIVE 0x000205c4 = 0xbadf5108 [BADF]
GR_UNIT_TPC sum=20  STATUS_OPT_TPC_GPC active=20/24 (MATCH)
TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent
GPC0  [ ON] [ ON] [ ON] [DEF]   3 TPC / 6 SM
GPC1  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
GPC2  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
GPC3  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
GPC4  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
GPC5  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
total: 20/24 TPC active = 40/48 SM
```

- 缺口构成：**3 个健康 `[OFF]`**（GPC1.TPC0、GPC2.TPC0、GPC3.TPC0；`DEF=0 / DISABLE_CP=0`）+ **1 个 `[DEF]`**（GPC0.TPC3，保留不动）；`GR_UNIT_TPC sum=20`、`STATUS_OPT_TPC_GPC active=20/24 MATCH`、拓扑一致。
- 6/6 GPC 均活动：**不是**整 GPC 裁切，因此 `all-off` 可处理活动 GPC 内的健康 OFF。

Phase 1 EFI 日志（`loader-redacted.log`，549 行；v2.3.0-rc5 built 2026-12-25 22:54:30 +08:00）：

- 载荷：`TX: V67 present ... payload 64000 bytes fnv1a32=0xa3e49685`（all-gates 12 写金标）。
- `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`；`FACTORY FEAT_READOUT_1=0x00000000`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；8 个 PLM gate 读回 `0xffffffff`。
- `FLR skipped`；`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`；`POST-GOP` 读回 `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`；`HANDOFF-OUT ... canary=intact ... tu10x:unlock=true`。
- `PREFLIGHT: CSM PRESENT`（ASUS PRIME Z270-A 的 CSM 仍存在但本次通过 UEFI 入口启动，链回正常）；`PSTRAPS decode: BAR1 index 0 = 64MiB ... override_en=0 (0 = ROM straps win on reset)`；`usable FB = 8192 MiB`。

## Phase 1（SS-only，40 SM）性能与 15 分钟稳定

报告者 PyTorch `torch.mm()` CUDA event 计时，固定 seed，10 次 warmup，取 5 次中位，NaN/Inf 检查通过：

| 矩阵 | FP16 stock (TFLOPS) | FP16 RC5 SS-only | 变化 | FP32 stock | FP32 RC5 SS-only | 变化 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2048² | 35.140 | 55.535 | +58.0% | 8.948 | 8.682 | −3.0% |
| 4096² | 38.271 | 61.403 | +60.4% | 9.050 | 8.874 | −1.9% |
| 8192² | 38.618 | 62.204 | +61.1% | 8.908 | 8.756 | −1.7% |

- 8192² 遥测（stock→RC5）：38.618→62.204 TFLOPS；时钟 1935→1740 MHz；显存 6801 MHz 不变；温度 60.9→62.4 °C；采样功耗 200.76→195.43 W（**非时间平均**）。
- **15 分钟稳定**（库存散热/原厂硅脂，900.9 s，862 采样，62/62 准确度检查 PASS，0 CUDA 错误/0 mismatch）：最大 GPU 75.2 °C、平均 71.63 °C；HWiNFO 记录 hotspot 峰值 **102.5 °C**；平均功耗 195.84 W / 最大 218.8 W；平均时钟 1778 MHz。
- 稳态 FP16 min/median/max = 51.254 / **59.069** / 60.649 TFLOPS；FP32 = 7.565 / 8.792 / 9.081；首 10 次平均 FP16 60.196 / FP32 8.974，末 10 次 59.364 / 8.829。
- 风扇手动 80% 后核心 74.6→70.3 °C，末段持续 FP16 约 59.4 TFLOPS；报告者原厂硅脂为 2019/2020 年出厂状态。
- **仅 SS 的 FP32 小幅下降 1.7–3.0%** 也被报告者保留并提示；Phase 2 加回 6 SM 后 FP32 高于 stock（见下）。

## Phase 2（SS + TPC，46 SM）

配置仍为官方 v2.3.0-rc5、all-gates 12 写载荷、`tpc_unlock = all-off`，EFI/Windows 读回：

- `46SM-EFI-extract.txt`：
  ```text
  [  90555ms] INFO : loader::tx: TX: execution verified
  [  94475ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 20 -> 23, SM 40 -> 46; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
  [  96885ms] INFO : loader::tx: CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
  ```
- `46SM-ssdiag-extract.txt`：`STATUS_OPT_GPC=0x00021c1c=0x0 disabled_mask=0x0 active_mask=0x3f active_gpc=6/6`；`GR_UNIT_TPC sum=23 (readable 6/6)`；`STATUS_OPT_TPC_GPC active=23/24 MATCH`；`TOPO CHECK consistent`；`PASS SS`、`PLM gates 7/8 OPEN 1 UNREADABLE 0 CLOSED`、`TPC reverse shadow active_tpcs=23 active_sms=46 EN_SW_OVERRIDE=1`；逐 GPC：GPC0 `0x38 0x08 0 0x08 0x08`（GPC0.TPC3 仍 DEF），GPC1–5 `0x30 0x00 0x00 0x00 0x00`；矩阵 GPC0 ON ON ON DEF / GPC1–5 全 ON；`total: 23/24 TPC active = 46/48 SM`；`VERDICT [turing]: UNLOCKED`；`CANARY intact`。
- 3/3 可回收 TPC 全部恢复：GPC1.TPC0、GPC2.TPC0、GPC3.TPC0 `OFF→ON`；GPC0.TPC3 `DEF` 保留；`CUDA SM Count 46`。

Phase 2 性能（4096² PyTorch GEMM 中位；stock 为 5 次短测；RC5 两列为 100% 风扇、60 s 交替测试，215 W 墙、无超频）：

| 指标 | Stock | SS only（40 SM） | SS + TPC（46 SM） | 相对 stock |
| --- | ---: | ---: | ---: | ---: |
| Active TPC | 20/24 | 20/24 | 23/24 | +3 |
| CUDA SM | 40 | 40 | 46 | +15% |
| CUDA cores（推算） | 2560 | 2560 | 2944 | +384 |
| FP16 TFLOPS | 38.271 | 60.225 | **63.737** | **+66.5%** |
| FP32 TFLOPS | 9.050 | 8.945 | **9.950** | **+9.9%** |
| Active GPC | 6/6 | 6/6 | 6/6 | 不变 |

- 同负载 SS-only→SS+TPC（40→46 SM）直接对比：FP16 60.225→63.737（**+5.8%**），FP32 8.945→9.950（**+11.2%**）；GPU CSV 峰值 62.6→61.8 °C，HWiNFO 热点峰值 89.3→91.7 °C（+2.4 °C）。
- 验证：
  - CUDA `%smid` 探针（`SMID-Check.py`，PTX `sm_75`，1024×32 threads × 8 rounds）：**第 1 轮即覆盖全部 46 个 SM ID（0–45）**；每线程采样点稳定（`changed_id=0`），FP32 校验 **0 mismatch**；控制台结果报告者抄录归档。
  - 60 s 测试：6/6 CPU/GPU 检查 PASS；15 分钟测试：**900.9 s / 957 采样 / 62/62 正确性 PASS**，无报告 CUDA 错误；长稳中位 **63.328 TFLOPS FP16 / 9.840 TFLOPS FP32**；CSV GPU 峰值 66.1 °C，平均 64.46 °C；平均采样功耗 198.12 W（最大 218.66 W），平均时钟 1733 MHz。
  - 报告者另观察到 46-SM 耐久测试时 **hotspot 95 °C**（100% 风扇，HWiNFO 记录；CSV 测温为 GPU 边缘温度），故标注散热余量需关注；周期正确性检查用 1024² 小整数矩阵对 CPU 参考。
- 限制：报告者自述“longer-term stability and inference pending / one card tested”；Phase 1/2 均无锁定态与解锁态同会话严格交替 A/B（stock 为早期短测，功耗墙同为 215 W）；未测 S3/S4/热重启。

## ReBAR 现状与建议（2026-12-28 回复补充）

- 报告中 BAR1 aperture 仍为 **256 MiB**，`tx.ini` 只有 `tpc_unlock = all-off`，没有 `rebar` 键；loader 日志显示 `usable FB = 8192 MiB`、`PSTRAPS decode: BAR1 index 0 = 64MiB ... override_en=0`，`PREFLIGHT: CSM PRESENT`。即 **TPC 解锁与 ReBAR 无关**，当前只解锁了算力/速率。
- 建议在保留 `tpc_unlock = all-off` 的基础上尝试 loader ReBAR 臂：
  ```ini
  tpc_unlock = all-off
  rebar = auto
  rebar_realloc = best-effort
  ```
  - 8 GB / `usable FB 8192 MiB` → `rebar = auto` 按最小 2 的幂档应选 **8 GiB / 8 GiB（size pair `13/7`）**（可对照 #351 的 `1e81`：usable FB 8061 MiB，`REBAR-AUTO 8192 MiB -> 13/7`，BAR1 升至 8192 MiB）。
  - 平台是 ASUS PRIME Z270-A（BIOS 老平台）：先在 BIOS 开 **Above 4G Decoding** 与 **Re-Size BAR / Resizable BAR Support**（若有隐藏项 **Above 4GB MMIO BIOS assignment** 按 D#324 经验打开），关闭 CSM；若 8 GiB MMIO 窗口仍放不下，依赖 `rebar_realloc = best-effort` 的 Stage B Expand/Move 规划（放不下会按护栏零写/回滚，不静默降档）；也可显式退回 `rebar = 13/7`。默认活动臂 `rebar_then_tx`、`reconnect = on`，保持 `tpc_unlock = all-off`。
  - 验证：同 boot `ssdiag` / GPU-Z 看 BAR1 是否到 **8192 MiB**；若出现 Code 12/43 或窗口放不下，先改回 `rebar = 0/0` 恢复当前已成功的 TX-only 配置。
  - **S3 风险**：loader ReBAR 是易失 XVE/枚举期覆盖（本机 `PSTRAPS` 默认仍 64 MiB 档；stock cap top 256 MiB），S3 恢复不经过 UEFI/loader，不能重放 BAR 几何；同族 TU106 台架在 8 GiB `rebar=auto` 下 S3 恢复曾触发 `0x116` 挂死（[tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)）。在验证 S3 前避免 S3 睡眠，优先 S4（恢复引导经过 loader 重放）。

## 归档附件

报告者附件（GitHub user-attachments）：

| 文件 | 来源 | SHA-256 |
| --- | --- | --- |
| `RTX2070SUPER-RC5-40SM.zip`（25,360 B） | `https://github.com/user-attachments/files/36884813/RTX2070SUPER-RC5-40SM.zip` | `890b11d2fa8a29d120ba9151e0363417b47fdf77d1078be9c5edd19e32bd5c64` |
| `RTX2070SUPER-RC5-46SM.zip`（29,650 B） | `https://github.com/user-attachments/files/36887905/RTX2070SUPER-RC5-46SM.zip` | `5a32a129304d5f392093e3a1ecb68f03ce44b10b23595e2d897ebdff0c7f1bac` |

解压后归档文件（本目录）：

| 文件 | 字节 | SHA-256 | 说明 |
| --- | ---: | --- | --- |
| `loader-redacted.log` | 57147 | `1a83146f44a07621e7b52b102b9bc393db31c67d67301fe0fb0c1fc2b3e822b6` | Phase 1 v2.3.0-rc5 脱敏 EFI 日志（549 行） |
| `Stability-RC5-20261227-152018.csv` | 43248 | `fe30c3df9947efd1d8d3db825496345ce4774335a8006eaada8a0959113b10ef` | Phase 1 40-SM SS-only 15 min 遥测 CSV（862 采样） |
| `40SM-ssdiag-extract.txt` | 1486 | `d523c06ba8b58ce9b92d8f5f06a9dd06b391c328a112da5ea7ab7c30a07baa80` | Phase 1 ssdiag 关键节选（厂态矩阵/SS/PLM/canary） |
| `40SM-100fan-60s.csv` | 3009 | `a83e5f0798facbfdb8b005e03961e3e3d17f11ad61c9784cff7f71d9a4a709f7` | Phase 2 同负载 40-SM 对照 60 s CSV |
| `46SM-100fan-15min.csv` | 48024 | `483ef988ff04062cf57b80d721fd202f7e1717e49025702d1029cb5cc3a64554` | Phase 2 46-SM 15 min CSV（957 采样） |
| `46SM-EFI-extract.txt` | 339 | `59ac763444707ecbeea5a247a4962a315bcbf0277fcf4d12d8d8ae0e5b4212ae` | Phase 2 EFI TPC 结果摘录 |
| `46SM-ssdiag-extract.txt` | 1616 | `5ba11fcd2a7b7e136814eeb7ff312cb2bb7307291acff4c8239f120ab09ad7a9` | Phase 2 ssdiag 关键节选（23/24 TPC、46 SM） |
| `Phase-2-46SM.md` | 3780 | `a4f8cc4775746cfbf152b6368526b836ba4aecb065166db3337e94131c0484ef` | 报告者 Phase 2 总结 |
| `SMID-Check.py` | 4467 | `de09873e61897af5449a25e007c0583ed3b9adc8cd7f69ffdf861a53e295ccba` | CUDA `%smid` 探针脚本（归档文本，未在本机执行） |
| `Stability-RC5-46SM-100FAN-60s.txt` | 5249 | `127bbadd406734ec31d9d05a2adb254d427cf86274c0d61439a1d31747abba62` | Phase 2 46-SM 60 s 稳定测试日志（6/6 PASS） |
| `Stability-RC5-46SM-15min.txt` | 64815 | `f2804ae1109f08050d326d6b3c8b851d1b6d33006d410e47b3a949d39aeeed57` | Phase 2 46-SM 15 min 稳定测试日志（62/62 PASS） |

## 关联

- 讨论原帖：[Discussion #358（RTX 20 系 TPC 开奖帖）](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358)
- 同 `1e84` 既有记录：`docs/compatibility{,.en}.md` TU104 节（D#174 / D#197）；`docs/turing-tpc-unlock-matrix.md` RTX 2070 SUPER 行（本条修正“整 GPC 裁切”单一假设）
- ReBAR 成功对照：[#351 2080 SUPER = 8192 MiB](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/351)（`rebar = auto` + `best-effort` → 13/7）；S3 风险：[tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)
