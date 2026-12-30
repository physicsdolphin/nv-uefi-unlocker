# Issue #409 — HP Victus 16（RTX 4050 Laptop `28a1`）RC6：ACPI anchor 漏检（GPP0 `_ADR=0x00010001`）与 PnP disable 后 BAR0 全 1

来源：[Issue #409](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/409)（报告者 `milo376-xD`，2026-12-29T17:12:24Z 提交；评论：`KenSoft` 2026-12-29T18:11:24Z、`milo376-xD` 2026-12-29T21:57:47Z；归档日期 2026-12-30）

## 结论先行

- 报告者在 **HP Victus 16-s0xxx（board `8BD4`，BIOS F.32）/ Ryzen 7 7840HS / Windows 11 / 驱动 621.47（WDDM）** 的 **RTX 4050 Laptop GPU（AD107 `10DE:28A1`，SUBSYS `103C:8BD4`，VBIOS `95.07.2B.00.36`，6 GB GDDR6 Hynix 96-bit，2560 CUDA 标称，混合输出，ReBAR 8192 MiB）** 上测试 **v2.3.0-rc5 / rc6 + ssdiag 0.9.12**：
  - RC5 EFI 事务完成并进入 Windows；同 boot ssdiag `VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact + SS live - no reset`；拓扑 **10/12 TPC = 20/24 SM**（1 个 RECONF-disabled、1 个 protected defect），`CUDA cores GPU-Z 2560`，**未验证任何 active CUDA core 增加**；
  - RC5/RC6 只读 ACPI 扫描均返回 `EXPLICIT RESULT: no GPU-anchored _EJ* explicit path found` / `NOTE no GPU anchor found (no _ADR match, no PEGx name) - targeting refused` / `# END tables 33 cands 0`；33 张 ACPI 表 checksum 全部有效；
  - Windows PnP 实验：`pnputil /disable-device` 后 BAR0 读回全 `0xffffffff`，`ssdiag --ovr-race` 身份门报 `PMC_BOOT_0=0xffffffff expected 0x197000a1` → `refusing to arm OVR`，cleanup `pnputil /enable-device succeeded`；抑制 RTD3 无效。
- **ACPI 漏检的直接原因（已由代码与附件复核）**：`tools/acpi_autoscan.py:968-971` 与 `loader/src/acpi_scan_core.rs:2490-2496` 的 flat-bus 强锚定假设是 `_ADR == (bus << 16)`（即根口 **function 0**）；本机 Windows PCI location 为 `PCIROOT(0)#PCI(0101)#PCI(0000)`，ACPI `_SB_.PCI0.GPP0` 的 `_ADR = 0x00010001`（device 1 / **function 1**），故不匹配；弱回退只认 `PEGx` 名字，本机路径 `GPP0.PEGP` 也不匹配，最终 0 candidates、fail-closed 拒绝。
- **BAR0 全 1 问题仍待定位**：报告者按 `KenSoft` 建议在 NVIDIA 621.47 上测试 `DisableD3ColdOnStopDevice=1`（确认字符串存在于 `nvlddmkm.sys`），正常重启、无解锁、无外接显示器条件下：Windows 电源数据显示 GPU D3 / root port D0，ssdiag 0.9.13 显示 GPU PMCSR D0 / root port PMCSR D0，PCI config 空间可读、BAR0 地址可恢复，但 BAR0 MMIO 仍全 1；接外接 HDMI 到 NVIDIA 后重复测试结果相同。**“电源轨完全掉电”未被证实；更像 disable/stop 路径下的 memory decode/电源状态门控，但无 PCI COMMAND/ACPI `_PR3` 状态证据，不能定论。**
- 报告者本地准备了离线只读诊断 + `tools/acpi_autoscan.py` 只读 reporting patch（`RC6-ACPI-readonly-report.zip`），**未构建/执行修改后的 EFI，未改现有目标选择/写入逻辑**；附件两个 zip 的原始字节已归档。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `milo376-xD` |
| Issue | [#409](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/409)（2026-12-29，open；标签 `report`） |
| GPU | NVIDIA GeForce RTX 4050 Laptop GPU，AD107（A1），`10DE:28A1`，SUBSYS `103C:8BD4`，6 GB GDDR6（Hynix）96-bit，VBIOS `95.07.2B.00.36`，标称 2560 CUDA，无硬件改动报告 |
| CPU / 整机 / 主板 / BIOS | AMD Ryzen 7 7840HS；HP Victus 16-s0xxx；board `8BD4`；BIOS `F.32` |
| OS / 驱动 | Windows 11；NVIDIA `621.47`（WDDM）；Secure Boot 测试时关闭；CSM 未检出（pure UEFI） |
| 显示 / 电源 | 混合输出（AMD iGPU + NVIDIA dGPU）；ReBAR Enabled，8192 MiB aperture |
| 入口 / 工具 | USB 手动 Boot From EFI File；v2.3.0-rc5 与 v2.3.0-rc6；`ssdiag 0.9.12`（评论区测试用 0.9.13） |
| Windows 设备位置 | `PCIROOT(0)#PCI(0101)#PCI(0000)`；`ACPI(_SB_)#ACPI(PCI0)#ACPI(GPP0)#ACPI(PEGP)` |

## 证据一：ACPI 扫描与离线定位

### RC5/RC6 ACPI 扫描（报告者内联）

```text
EXPLICIT RESULT: no GPU-anchored _EJ* explicit path found
NOTE no GPU anchor found (no _ADR match, no PEGx name) - targeting refused
# END tables 33 cands 0
```

33 张导出 ACPI 表全部 checksum 有效（`HP-Victus-ACPI.zip` 内 `index.txt`/`scan.txt`；本仓复跑 `python tools/acpi_autoscan.py --corpus <dump> --gpu 01:00.0` 复现 `OBSERVE: 0 target(s)`、`no GPU anchor found ... targeting refused`）。

### 报告的参数对照

| 参数 | 值 |
| --- | --- |
| 原扫描器假设 | `0x00010000` |
| 实际 `GPP0._ADR` | `0x00010001` |
| Windows PCI root-port location | `PCI(0101)` |
| ACPI root-port path | `SB.PCI0.GPP0` |
| ACPI GPU endpoint | `SB.PCI0.GPP0.PEGP` |

报告者离线只读诊断输出：

```text
Tables: 33; checksums valid
Root port: _SB_.PCI0.GPP0
expected=0x00010001
observed=0x00010001
MATCH

Endpoint: _SB_.PCI0.GPP0.PEGP
expected=0x00000000
observed=none
UNRESOLVED
```

`RC6-ACPI-readonly-report.zip` 内 `README.txt` 明确：该 patch 只给 `tools/acpi_autoscan.py` 增加只读 `--inspect-windows-path` 模式，**不是 runtime unlocker 修复，不改 target selection/fail-closed 检查，不生成 EFI、无硬件更改**；`tests.txt` 列 8 项 PASS（含 33 个 AML 文件 SHA-256 未变、patch 干净应用到未修改 RC6 源码）；`report.txt` 即上面的输出。

### 与当前代码的对照（归档时复核）

- `tools/acpi_autoscan.py:957-971`：`gpu_anchor_scans_detailed()` 注释写明“flat-bus assumption: GPU bus == root-port device number”，`want.add((bus << 16) | 0)`；`01:00.0`（bus=1）期望 `0x00010000`，与 `GPP0._ADR=0x00010001` 不等。
- `loader/src/acpi_scan_core.rs:2490-2496`：`find_anchors_buses()` 同样的 `let want = (bus as u64) << 16;` 强锚定；`docs/faq.md` 的 ACPI patch 路线同样依赖该锚点。
- 本机 ACPI 表结构中，`GPP0` 为 `Device`（`_ADR=0x00010001`），`PEGP` 是 `GPP0` 下的 `Device`（本仓解析 `adr_map` 无 `PEGP` 的 `_ADR`）；`ssdt-07.aml` 含 `\_SB_.PCI0.GPP0.PowerRes:PG00`（`_PR3`/`_OFF`/`_ON`）以及 `GC6I` 调用，但未被任何强锚点覆盖。
- 该问题同时影响 Ollama/主机端 `tools/acpi_autoscan.py` 与 loader 的 `acpi_patch` 目标选择（同一 flat-bus 假设）；是否仅改根口 `_ADR` 的设备号比较（忽略 function nibble）即可安全覆盖，需要评估多 function/多端口歧义，报告者的 patch 未改这一点。

## 证据二：Windows PnP disable 后 BAR0 全 1

前瞻（rc5 期间）：设备管理器/PnP 实验禁用后 GPU 不可访问，工具安全中止；抑制 RTD3 无效。`ssdiag --ovr-race` 输出：

```text
PMC_BOOT_0=0xffffffff expected 0x197000a1
refusing to arm OVR
cleanup: pnputil /enable-device succeeded
```

后续 `KenSoft` 评论（同型号其他机器与对照）：

- 另一台 hybrid AD107 笔记本（Dell Precision 5680 + RTX 2000 Ada Laptop）：Windows 禁用 GPU 后，GPU、音频功能与 PCIe root port 均进入 D3，工具找不到卡；#237 的 headless desktop 报告相似；
- 同型号笔记本的 AD103 RTX 5000 Ada 配置则在 disable 后 BAR0 可读（3/3 races，其中 2 次 NVIDIA 无显示器连接，#379）；
- 关闭 RTD3 可能无效：`EnableRuntimePowerManagement=0` 管空闲掉电，device stop 时掉电可能是另一条路径；其建议的 `DisableD3ColdOnStopDevice` 未证实。

报告者对 `DisableD3ColdOnStopDevice` 的实验（621.47，正常重启、无解锁、无外接显示器）：

- Windows 电源数据：GPU D3、root port D0；
- ssdiag 0.9.13：GPU PMCSR D0、root port PMCSR D0；
- PCI config space 仍可访问；BAR0 地址恢复成功；**BAR0 MMIO 读仍全 1**；GPU 随后可正常 re-enable；
- 追加测试：Hybrid 模式 + 外接 HDMI 直连 NVIDIA 显示器，结果不变（GPU/root port PMCSR D0、config 可读、BAR0 全 1）。

**机制待查**：为何 pnputil 禁用/停止后 BAR0 全 1，而其他平台（如 #237/#390/#406/#410/#414）disable 后 BAR0 仍可读写；在本机 PMCSR 与 root port 均为 D0、config 可访问，因此仅凭现有数据不能区分（a）PCI COMMAND MEM decode 被清、（b）GPU 内部被置 D3/power-gated、（c）ACPI `_PR3`/`_OFF` 轨切换导致下游失效。需要 PCI command register（offset 0x04）disable 前后值、`Get-PnpDevice`/`CM_POWER_DATA`、ACPI `_PR3` 电源资源状态等只读证据。报告者问“是否更像内存解码问题而非完全断电”，当前证据**倾向于不是整卡完全掉电**（PCI config 可读、PMCSR D0），但无法钉死；`DisableD3ColdOnStopDevice=1` 也未能解除。

## 附件

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`HP-Victus-ACPI.zip`](HP-Victus-ACPI.zip) | 33 张 ACPI 表（DSDT + 32 SSDT，AML 原始字节）+ `index.txt` + `scan.txt` + `acpi-scan.txt`（105,348 B） | `03702c3a0ae357fa6698035db5e0815dc80f174508f4cacf43552b47ab212052` |
| [`RC6-ACPI-readonly-report.zip`](RC6-ACPI-readonly-report.zip) | 报告者离线只读报告：`README.txt`、`report.txt`、`tests.txt`、`RC6-ACPI-readonly-report.patch`（3,031 B） | `d161e62499178be359663f677ae5531df3b0a1d40428e454b4803a33ff80bac9` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上两个 zip 的 SHA-256 清单 | — |

**脱敏检查**：两个 zip 均为报告者在公开 issue 中直接附上的原文附件，未追加或修改；抽查 AML 字符串仅见 `HPQOEM8BD4` 等平台标识、Windows/ACPI 方法名与调试串，未见用户名/邮箱/序列号；报告者称“Additional raw loader logs, ssdiag output and ACPI table exports are available upon request”，未上传的原始日志不在本档。**不要执行 attachment 中任何脚本**（本档只归档；`patch` 只读引用，未应用）。

## 判读与限制

1. **ACPI anchor 漏检是确定的代码行为**（flat-bus `_ADR == bus<<16` 对 function 1 root port 不匹配），不是 ACPI 表损坏；报告者的离线只读 patch 只能报告，不修复。
2. **未验证 ACPI patch 的用户收益**：本机是否能靠 ACPI `_ON/_OFF`/GC6 方法补丁保住混合模式解锁尚未测试；报告者只做了只读扫描。
3. **BAR0 全 1 是平台/停止路径问题，未定位**；已知在部分 hybrid 笔记本/headless desktop 出现，非普遍。`--ovr-race` 的默认 `pnputil /disable-device` 路线在本机安全拒绝（无 OVR 写），未造成持续设备故障。
4. **无性能/稳定性数据**；10/12 TPC = 20/24 SM 为未开核基线，1 RECONF + 1 DEF 是否可由 OVR 回收未测试（因 race 被 BAR0 阻断）。报告者称 GPU-Z 2560 CUDA，未附 GPU-Z 截图。
5. **报告者自报**：本机 GPU 可正常 re-enable；未看到 Code 43/TDR；附着 Ubuntu/macOS 未测。

## 关联

- `docs/faq.md#ssdiag`、`docs/ssdiag-platform-gates.md` §2a（SDEV/VBS 门，另一个 #418 主题，与本 issue 不同）
- 同类 PnP / BAR0 / 电源状态讨论：#237、#379、#188、#266
- 相关 ACPI 自动扫描与补丁：#331、`docs/acpi-autoscan-study.md`、`docs/acpi-patch-fine-grained-surgery.md`
