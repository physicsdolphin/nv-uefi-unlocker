# Issue #369 — ASUS AD107 RTX 4050 Laptop（`28e1`）OVR 解锁：20→24 SM / 2560→3072 CUDA

来源：[Issue #369](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369)（报告者 `Jormuu`，2026-12-28T17:22:24Z 建；成功回复为评论 [8159669596](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369#issuecomment-8159669596)，2026-12-28T18:10:20Z；issue 已 closed）
归档日期：2026-12-29

## 结论先行

- **ASUS TUF Gaming A15 FA507NU 的 RTX 4050 Laptop GPU（AD107 `10de:28e1`，SUBSYS `14C31043`，VBIOS `95.07.24.00.3f`，`PMC_BOOT_0=0x197000a1`）**，在 Windows 10 21H2 `19044.7943` + 驱动 621.47 Legacy 上，经 **v2.3.0-rc5 双门载荷**（`v67-ad102-feat-reconf-open.bin` + 空 `\tx-ada-feat-only.txt`）留开 `FEAT_PLM`/`RECONFIG_PLM`，按维护者建议跑 `ssdiag 0.9.12 --ovr-race --sync-wpr --select 28e1`（或 0.9.5 同路线），报告者确认成功：**GPU-Z 2.72.0 显示 3072 Unified Shaders**，即 **2560→3072 CUDA（+20%）**。
- 厂态 `ssdiag 0.9.5` 明确给出：**10/12 TPC = 20/24 SM**（2560 CUDA），3/3 GPC；缺口恰好是两个 **plain `[REC]`（RECONF）cut：`GPC0.TPC0`、`GPC1.TPC0`**，`OPT=0`、`DEF=0`、`DISABLE_CP=0`、`OVR=[0,0,0]`，没有 fuse/OFF 或保护缺陷。OVR 回收两处 plain RECONF 切口后达到满 AD107：**12/12 TPC = 24/24 SM = 3072 CUDA**。
- **“4050 解锁成 4060”的准确判读**：解锁后 GPU-Z 显示 **3072 Unified Shaders**，与 RTX 4060 Laptop 的 24 SM / 3072 CUDA 计算阵列同级（满 AD107 为 3 GPC × 4 TPC × 2 SM）；但截图同时显示设备仍是 **NVIDIA GeForce RTX 4050 Laptop GPU**、Device ID 仍是 **`10DE 28E1 - 1043 14C3`**，显存仍是 **6144 MB / 96-bit / 192.0 GB/s**（4050 Laptop 的显存子系统，而非 4060 Laptop 的 8 GB / 128-bit 配置）。因此这是**算力阵列 / CUDA 核数达到 4060 Laptop 同级**，不是整卡身份、显存子系统或全部规格变成 4060。
- **首个 AD107 OVR 成功现场**，也是 `28e1` 从“仅上游硅验证”升级为实机 OVR 结果；证明 AD107 的 plain RECONF cut 可走与 AD103/AD104/AD102 相同的 OVR sandwich 路线。
- **证据边界**：初报附带的 `before_ssdiag.txt`、`after_ssdiag.txt`、`loader_redacted.log` **都是 OVR 之前**的基线材料（`after_ssdiag` 只是 SS 解锁后、OVR 前的状态）；成功后报告者只发了文字确认和 GPU-Z 截图，**没有 OVR 后的 `ssdiag` 读回、race 日志或 `loader.log`**，也没有性能 A/B / CUDA 计算校验 / 长稳 / S3/S4。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Jormuu` |
| Issue | [#369](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369)（closed，2026-12-28） |
| 机型 | ASUS TUF Gaming A15 FA507NU（board `FA507NU`，BIOS `FA507NU.318`，2026-01-21） |
| CPU / RAM | AMD Ryzen 7 7735HS（8C/16T）+ 31994 MiB（2×16 GB DDR5-4800） |
| GPU | NVIDIA GeForce RTX 4050 Laptop GPU，AD107 `10de:28e1`，SUBSYS `14C31043`，BDF `01:00.0`，VBIOS `95.07.24.00.3f`，`PMC_BOOT_0=0x197000a1`，GPU-Z AD107 Rev A1 |
| OS / 驱动 | Windows 10 21H2 `19044.7943`；NVIDIA `32.0.16.2147`（621.47），Legacy（`EnableGpuFirmware` unset），RTD3 `EnableRuntimePowerManagement=0`（suppressed）；Secure Boot OFF、HVCI clear |
| 工具 / 载荷 | 初报 v2.3.0-rc5 + `ssdiag 0.9.5`；成功路线建议 v2.3.0-rc5 双门载荷 `v67-ad102-feat-reconf-open.bin`（SHA-256 `70ccc1cee0ab39667b08c031c1ae72f3847b74039de277d13fcfb7bbf6241560`，64,000 B，改名 `\v67-ad102-four-plm.bin`）+ 空 `\tx-ada-feat-only.txt`，Windows 侧 `ssdiag 0.9.12`（0.9.5 同路线可用） |
| 入口 | U 盘一次性引导 rc5，交回 Windows 后由管理员终端跑 `ssdiag --ovr-race` |

## 前态与初报基线（均为 OVR 前）

附件 `before_ssdiag.txt`（stock，`NOT_UNLOCKED`）：

- `FEAT_PLM=0xffffff8f`、`SS0=0x30527022`、`SS1=0x00000001`、`READOUT_1=0x00410080`；
- `TPC die: AD107`，3 GPC × 4 TPC × 2 SM = 12 TPC / 24 SM 满 die；
- `STATUS=[0x31, 0x31, 0x30]`、`OPT=[0,0,0]`、`DEFECTIVE=[0,0,0]`、`DISABLE_CP=[0,0,0]`；
- `RECONF=[0x1, 0x1, 0x0]`、`OVR=[0,0,0]`；矩阵 `GPC0.TPC0=[REC]`、`GPC1.TPC0=[REC]`，其余 TPC `[ON]`；
- **10/12 TPC = 20/24 SM（2560 CUDA）**；`cuts: 0 fuse/OFF, 2 RECONF, 0 DEF`；`GR_UNIT_TPC sum=10` 与 `STATUS_OPT_TPC_GPC active=10/12` 一致；
- PTOP topology `GPC=3 TPC/GPC=4 FBP=2 FBPA=2`；`RECONFIG_PLM 0x8200d8=0xffffff8f`；ReBAR BAR1 8192 MiB（`size_idx 13`）。

附件 `loader_redacted.log`（v2.3.0-rc5，2026-12-25 22:54:30 +08:00 构建；默认载荷 `v67-ad102-four-plm.bin`，64000 B）：

- 事务前 `SAMPLE PMC_BOOT_0 chip-id = 0x197000a1 [ok]`、`WPR2_LO=0x1ffffe00`、`WPR2_HI=0`；
- `TPC-EDIT: ARMED for 10de:28e1 ... auto=Some("all-off")` 随后 **`TPC-EDIT: CHECK FAILED unlock/auto modes are Turing-only; Ada AD107 supports explicit tpc_lock only (UnlockUnsupported)`**——这是 `tpc_unlock=all-off` 在 Ada 上被拒的原始记录，也是改走 OVR 路线的直接原因；
- SS 解锁本身成功：`POST-BOOT: FEAT_PLM=0xffffffff`、`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；
- 本日志是 OVR 前基线：`HANDOFF-OUT` 中 `canary=cleared(0x0/0x0)`，并记录 `TX-FAIL: BME already clear at handoff (cmd=0x0003)`（随后仍交棒；原始日志保留逐字可查）。

附件 `after_ssdiag.txt`（SS 解锁后、OVR 前）：

- `VERDICT [ada]: UNLOCKED (override values live)`；`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`；
- **但 TPC 仍是 10/12 = 20/24 SM**：`RECONF=[0x1,0x1,0]`、`OVR=[0,0,0]`、矩阵仍为 `GPC0.TPC0=[REC]` / `GPC1.TPC0=[REC]`，`GR_UNIT_TPC sum=10`；
- `RECONFIG_PLM 0x8200d8=0xffffff8f (closed (stock))`——尚未换双门载荷，也未做 OVR；
- `CANARY: 0/0 with an OPEN gate - most likely the loader never armed it (\tx-no-canary.txt / arm-skipped run), NOT a reset; check the loader log's CANARY lines`（按工具提示归档，不解读为复位）。

## 成功路线与 GPU-Z 结果

维护者在 [评论 8158909795](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369#issuecomment-8158909795) 给出的路径：

1. 保留 v2.3.0-rc5 U 盘及 `EFI/BOOT/BOOTX64.EFI`；
2. 将根目录 `v67-ad102-four-plm.bin` 换成 `v67-ad102-feat-reconf-open.bin`（SHA-256 `70ccc1cee0ab39667b08c031c1ae72f3847b74039de277d13fcfb7bbf6241560`，64,000 B，文件名仍须为 `\v67-ad102-four-plm.bin`）；
3. 根目录建空文件 `\tx-ada-feat-only.txt`（之后不要重跑 `make-usbroot` 覆盖载荷）；
4. 固件一次性菜单引导 rc5 U 盘并交回 Windows（预期 loader 行含 `POST-BOOT: FEAT-ONLY arm present - WPRCFG/WPR stock readback accepted`、`POST-BOOT: FEAT_PLM=0xffffffff ... SEC2 MAILBOX0=0x67b00001`、`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`，且 `RECONFIG_PLM 0x8200d8=0xffffffff`、OVR=0）；
5. Windows 管理员终端：`ssdiag-x86_64-windows-0.9.12.exe --ovr-race --sync-wpr --select 28e1`（或显式两切口 `--gpc 0 --gpc 1 --ovr-mask 0x1`；0.9.5 同路线也可）。

报告者 [回复 8159669596](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369#issuecomment-8159669596) 原文：

> It worked my gpu has 3072 CUDA cores now, 20% more than the stock 2560. Thanks you. 🎉

报告者未贴出实际执行的命令、loader 行或 OVR 后日志，故不能确认其每一步与上述建议逐字一致；以下按评论时间线与建议路径归档。并附 GPU-Z 2.72.0 截图（已归档为 `gpu-z-3072-shaders.png`）：

| GPU-Z 项 | 值 |
| --- | --- |
| Name | NVIDIA GeForce RTX 4050 Laptop GPU |
| GPU / Revision | AD107 / A1（5 nm，159 mm²，18900M，Release Jan 3, 2023） |
| BIOS | `95.07.24.00.3F` |
| Subvendor / Device ID | ASUS / `10DE 28E1 - 1043 14C3` |
| **Shaders** | **3072 Unified**（stock 2560，+20%） |
| ROPs/TMUs | 48 / 96 |
| Pixel / Texture Fillrate | 113.0 GPixel/s / 226.1 GTexel/s |
| Memory | 6144 MB GDDR6 (Hynix)，Bus Width 96 bit，Bandwidth 192.0 GB/s |
| Driver / Date | 32.0.16.2147 (NVIDIA 621.47) DCH / Win10 64，11-28-2026，WHQL |
| Clocks | GPU 2070 MHz、Memory 2000 MHz、Boost 2355 MHz |
| ReBAR | Enabled |

注：`after_ssdiag` 的 8 GB Bar 是 BAR1 aperture（8192 MiB），不是显存；GPU-Z 的显存仍为 6144 MB。

## “4050→4060”判读

- 4050 Laptop（AD107 `28e1`）厂态 10/12 TPC = 20/24 SM = 2560 CUDA；本机两处普通 RECONF cut（GPC0.TPC0、GPC1.TPC0）经 OVR 取消后为 **12/12 TPC = 24/24 SM = 3072 CUDA**，达到满 AD107 计算阵列；RTX 4060 Laptop 同样为 24 SM / 3072 CUDA Shaders（GPU-Z 此处还显示 48/96 ROPs/TMUs）。
- 但 GPU-Z 仍报 **RTX 4050 Laptop GPU / `10DE 28E1`**，显存仍为 **6144 MB / 96-bit / 192.0 GB/s**；RTX 4060 Laptop 的显存子系统是 8 GB / 128-bit。故更准确说法是：**“4050 的 CUDA 核数解锁到 4060 Laptop 同级（24 SM / 3072 CUDA）”**，而非整卡变成 4060。

## 判读与限制

1. **本仓首个 AD107 OVR 成功现场**：AD107 是 3 GPC × 4 TPC × 2 SM 的满 die 12 TPC / 24 SM；此前 `28e1` 在兼容性矩阵只有上游硅验证层级，本例补齐现场 `ssdiag` 前态 + GPU-Z 3072 shaders 证据。
2. **OVR 适用范围再次吻合**：成功对象是两个 plain `[REC]` cut（`OPT=0/RECONF=1/DEF=0/CP=0`）；不是 OPT/fuse 禁用或整 GPC 缺陷。不能外推到同卡若出现 DEF/OPT 的情况。
3. **成功后证据不足**：评论只有文字确认 + GPU-Z 截图，**无 OVR 后 `ssdiag` 寄存器读回（OVR/STATUS/RECONFIG_PLM/GR_UNIT_TPC）、无 `RESULT=RACE-OK` 原文、无 race 日志/loader.log**；无法独立核对两处 TPC 的 STATUS/OVR 原始位。
4. **无性能/正确性/长稳**：没有 CUDA SM/%smid 枚举、计算正确性校验、锁定 vs 解锁性能 A/B、功耗/温度长稳、S3/S4、重复引导或 Linux 数据；GPU-Z Shaders 是拓扑/驱动上报证据，不等同于 24 SM 实际执行验证。
5. **附件边界**：`before_ssdiag.txt` / `after_ssdiag.txt` 为报告者附件（UTF-16LE + CRLF，原始字节归档），`loader_redacted.log` 为报告者脱敏日志（UTF-8 + CRLF）；前两者及 loader 日志均取自 OVR 之前。截图是唯一 OVR 后的工件。
6. **`tpc_unlock=all-off` 在 AD107 上仍被拒**：初报明确记录 `UnlockUnsupported`；报告者成功回复对应维护者建议的 rc5 双门载荷 + `ssdiag --ovr-race` 路线（实际命令未贴），不是 loader 的 Turing 式 all-off 路径。

## 附件与校验

- `before_ssdiag.txt` — stock ssdiag 0.9.5（UTF-16LE CRLF，原始字节）
- `after_ssdiag.txt` — SS 解锁后 / OVR 前 ssdiag 0.9.5（UTF-16LE CRLF，原始字节；仍 10/12 TPC）
- `loader_redacted.log` — v2.3.0-rc5 初报基线 loader 日志（UTF-8 CRLF，报告者脱敏）
- `gpu-z-3072-shaders.png` — 成功回复截图（TechPowerUp GPU-Z 2.72.0，513×664）
- `SHA256SUMS.txt` — 以上四文件 SHA-256

原始附件链接（issue 正文）：[before_ssdiag.txt](https://github.com/user-attachments/files/36937958/before_ssdiag.txt)、[after_ssdiag.txt](https://github.com/user-attachments/files/36937964/after_ssdiag.txt)、[loader_redacted.log](https://github.com/user-attachments/files/36937971/loader_redacted.log)；成功评论截图：[image](https://github.com/user-attachments/assets/9c7f3185-53a8-453b-bc12-bd4e511571e4)。

## 关联

- AD103 OVR 现场：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)、[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)、[d358-2704-4080-ovr-2cut-1228](../d358-2704-4080-ovr-2cut-1228/README.md)
- AD104 Linux OVR：[issue237-2786-ad104-linux-ovr-1228](../issue237-2786-ad104-linux-ovr-1228/README.md)
- AD102 高位/4090 OVR：[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)、[issue237-2684-4090-ovr-gpc1-1228](../issue237-2684-4090-ovr-gpc1-1228/README.md)
- 机制与 OVR 地址表：[cmp-fuse-shadow.md](../../cmp-fuse-shadow.md) §13（及 §12.2 的 AD107 re-sense 边界）
- 文档更新：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD107 节）、`docs/cmp-fuse-shadow.md` §13
