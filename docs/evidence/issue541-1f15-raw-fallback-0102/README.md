# Issue #541 — MECHREVO Jiaolong GK5NR0O + RTX 2060 Laptop（TU106 `10de:1f15`）：rc8 raw `PciRootBridgeIo` fallback 成功，30→36 SM + PTX A/B（2027-01-02）

来源：[Issue #541](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/541)（报告者 `functionsmiku`，2027-01-01T01:37:06Z 创建；维护者 `physicsdolphin` 机制回复 2027-01-01T03:51:52Z；rc8 复测回复 2027-01-01T21:54:21Z；归档 2027-01-02）。labels `bug`, `documentation`, `report`, `TU10X`, `mobile`, `UEFI`, `OS/Platform`。

## 结论先行

- **问题（rc7）**：MECHREVO Jiaolong GK5NR0O（AMD Ryzen 7 4800H + Radeon iGPU，**hybrid/MUXless**）上，UEFI 阶段只枚举到同一 PCIe endpoint 的非显示功能 `01:00.1`（HDA）、`01:00.2`（USB xHCI）、`01:00.3`（USB-C PPC），看不到 display function `01:00.0`（`10de:1f15`）及其上游根端口 `00:01.1`（`1022:1633`）；loader 报 `no transaction target`，零写入链回 Windows。Windows 内卡健康、驱动正常绑定。
- **修复**：rc8 增加 **raw `PciRootBridgeIo` config + BAR memory fallback**（隐藏/无 `PciIo` handle 目标也可 probing）。报告者在官方 **v2.3.0-rc8** 上确认：`RAW-PCI: NVIDIA auxiliary function hint at 0000:01:00 - probing hidden fn0` → `RAW-PCI: opened 0000:01:00.0 via PciRootBridgeIo`，成功执行 TU10x 事务并链回 Windows。
- **平台/卡**：RTX 2060 Laptop，`10de:1f15`，SUBSYS `11001D05`，BDF `01:00.0`，VBIOS `90.06.5c.00.12`，TU106（`PMC_BOOT_0=0x166000a1`）；Windows 11 23H2 `22631.4169`，NVIDIA 621.47（`32.0.16.2147`），GSP 620.85.01，Secure Boot Off，HVCI Off，`EnableRuntimePowerManagement=0`；未改 VBIOS/固件/NVRAM。
- **rc8 配置**：官方 zip + `make-usbroot.ps1 -Family tu10x -Tu10xPayload all-gates`；`tx.ini` 仅 `tpc_unlock = all-off`（无 `gpc_unlock`、无 `rebar`、无自动 marker），`UEFI OS` 启动并按确认事务；`BOOTX64.EFI` SHA-256 `cac3d08f2389c835d1129c3dbf61b3acbfccf23f5ec08973bc87dd77bf32ceac`。
- **EFI 结果（rc8，完整脱敏日志见目录）**：`RAW-PCI` 定位隐藏 fn0 与父桥 `00:01.1`；`TX: target 10de:1f15 ... RAW-config fallback target`；`TPC-EDIT: PLAN auto=all-off resolved_unlock=[1,1,1,0,0,0,0]`；`STATUS before=[0x1,0x1,0x1,0,0,0,0] after=[0,0,0,0,0,0,0]`；**`RESULT OK - active TPC 15 -> 18, SM 30 -> 36`**（`EN_SW_OVERRIDE=1`）；`SS0=0x88888888 SS1=0x8`；`QUADRO=0x03900888 READOUT_0=0x3c0`；`POST-GOP: FEAT_PLM=0xffffffff ... CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL`；`CHAIN-BOUNDARY: LoadImage ok` / `StartImage enter`。
- **系统内验证**：两个显示设备 `OK / CM_PROB_NONE`，无 `nvlddmkm` 错误；`cuda_sm_probe.py`：**`driver_sm_count=36`、`distinct_smid_count=36`、`smids=0..35`**（锁态 30）；`ssdiag 0.9.16`：`VERDICT [turing]: UNLOCKED (override values live)`、`CANARY: intact + SS live`、`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT=0`、**18/18 TPC active = 36/36 SM**、cuts 0 fuse/OFF / 0 RECONF / 0 DEF。
- **控制 A/B（同 rc8 loader，移除 tx.ini）**：基础 SS/FEAT 仍 `UNLOCKED`（`FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`、canary intact），但 CUDA `driver_sm_count=30`（`smids=0..29`）、ssdiag **15/18 TPC = 30/36 SM**、`cuts: 3 fuse/OFF`、`EN_SW_OVERRIDE=0` → 额外 6 SM 确实来自 `tpc_unlock = all-off`，且 Tensor-rate 解锁独立于 TPC 解锁。

### 性能分享（PTX 微基准，同机锁定 vs rc8 解锁，非锁频）

同机自写 `mma_clamp_probe.py`（FP32 累加 / FP16 累加 / FP32 SIMT 路径；每状态 3 次独立样本；非锁频，时钟/功耗波动会影响单次读数）：

| 状态 | SM | FP16→FP32acc TFLOPS | FP16→FP16acc TFLOPS | FP32 SIMT TFLOPS | f32acc / f16acc |
| --- | ---: | --- | --- | --- | --- |
| 锁态（3 次） | 30 | 13.39 / 21.21 / 24.79 | 42.07 / 47.34 / 49.42 | 4.66 / 5.97 / 5.96 | 0.32 / 0.45 / 0.50 |
| rc8 解锁后（3 次） | 36 | **47.87 / 51.68 / 56.36** | **60.27 / 62.30 / 62.44** | **6.95 / 7.46 / 7.42** | 0.79 / 0.83 / 0.90 |

- FP16→FP32acc 相对同表锁态三次读数约 **2.3–3.6×**；FP16→FP16acc 约 **1.26–1.43×**；FP32 SIMT 约 **1.25–1.49×**；与 SM 从 30 增至 36（+20%）及跑分时时钟波动相符。
- 限制：非锁频微基准、单机 n=1、仅寄存器驻留 PTX 指令率；未做大矩阵 cuBLAS、长稳、S3/S4；本次未尝试 ReBAR。

### `[FAIL]` 行判读（维护者答复）

1. **`[FAIL] TPC reverse shadow`**（36 SM 时 `active_tpcs=18 active_sms=36 (EN_SW_OVERRIDE=1; TU106 full-die baseline 36 SM)`）：ssdiag 的 TU106 历史 reverse-probe 检查要求 **`active_sms < 36`**（需要切痕低于 full die）且 `EN_SW_OVERRIDE=1`；满血 18/18、cuts 0 时该检查自然为 `[FAIL]`，不是读回失败——同一输出 `total: 18/18 TPC = 36/36 SM`、`cuts: 0`、`VERDICT UNLOCKED`、canary intact 才是判据。移除 `tx.ini` 的 30 SM 对照里同时 `active_sms=30<36` 但 `EN_SW_OVERRIDE=0`，因此该行也为 `[FAIL]`（stock 未武装状态的预期结果）。
2. **`[FAIL] ReBAR`**（`aperture=256 MiB live_idx=8`）：本次未启用任何 ReBAR 臂，BAR1 保持 stock 256 MiB，属于预期失败行，不是解锁/事务问题。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-541-body.md` | — | Issue 正文（英文/中文混合） |
| `issue-541-comments.md` | — | 维护者机制回复 + rc8 复测评论（含全部性能数据与 A/B 说明） |
| `loader.log.redacted.txt` | 18,174 | rc7 原始失败轮 loader 日志（脱敏） |
| `ssdiag.redacted.txt` | 9,908 | rc7 阶段 Windows 内只读 ssdiag（脱敏） |
| `loader-20270102-rc8-raw-fallback.redacted.log` | 65,656 | rc8 raw fallback 成功轮完整 loader 日志（脱敏） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件：[loader.log.redacted.txt](https://github.com/user-attachments/files/37067658/loader.log.redacted.txt)、[ssdiag.redacted.txt](https://github.com/user-attachments/files/37067662/ssdiag.redacted.txt)、[loader-20270102-rc8-raw-fallback.redacted.log](https://github.com/user-attachments/files/37088732/loader-20270102-rc8-raw-fallback.redacted.log)。

## 限制条件

- 单机单卡；仅测 `tx.ini` 的 `tpc_unlock = all-off` 与无 `tx.ini` 控制，未测 ReBAR、gpc_unlock、S3/S4、长稳。
- 性能为同机自写 PTX 寄存器驻留微基准、非锁频、每状态 3 个样本；不是严格温控/锁频 A/B，绝对值不作频率/功耗主张。
- 原始 rc7 日志已脱敏（分区 GUID 替换等）；完整 ssdiag 输出仅在评论中节选，原始文件见附件。

## 关联

- `1f15` 相关：#547（rc7 30→36 SM + GPU-Z 2304）；#467（1f15 TPC-EDIT 触发 0x116 的旧记录）。
- rc8 raw `PciRootBridgeIo` fallback 修复同时覆盖隐藏/无 `PciIo` 目标平台（见 rc8 release notes）。
- 兼容性矩阵/社区报告：`docs/compatibility{,.en}.md` TU106 节、`docs/community-reports{,.en}.md`。
