# Y9000K 331：LLT 热切换路径 + D3 档可行性分析（2026-12-16）

研究对象：issue #331 Luvric0574（Lenovo Legion Y9000K 2022 / 82TD，GA104S
`10de:2460`，BIOS K1CN48WW，混合模式）。触发为报告者 2026-12-15 在 v2 三路
ACPI patch 成功解锁后报告：同一状态下 `SetIGPUModeStatus(mode=1)` 切纯核显
被拒/失败，需退解锁重启回未打补丁混合态才能切；并追问 `PEG1.POFF` 是否
共享公共出口、caller-only patch 是否可行。

完整分析：[docs/y9000k-331-hotswitch-d3-analysis.md](../../y9000k-331-hotswitch-d3-analysis.md)。

## 原始材料

| 文件 | 来源 | 说明 |
|---|---|---|
| [raw/issue-331-latest-reply.txt](raw/issue-331-latest-reply.txt) | GitHub issue #331 `issuecomment-7746132811`（2026-12-15T18:51:38Z） | 报告者最新回复原文，含 v2 成功状态、WMI 切纯核显失败、归因假设与三问 |
| [raw/llt-hotswitch-excerpts.txt](raw/llt-hotswitch-excerpts.txt) | `LenovoLegionToolkit-Team/LenovoLegionToolkit` commit `ab16eb1b7972eee998cd845a7ca0b2c5c5e67997`（2026-11-19，GPL-3.0） | 82TD 机型映射、HybridModeFeature/IGPUModeFeature/GameZone WMI 调用链、AbstractWmiFeature/AbstractDGPUNotify、Compatibility 支持探测 |
| [raw/y9000k-hybrid-asl-excerpts.txt](raw/y9000k-hybrid-asl-excerpts.txt) | 报告者第二轮混合模式 runtime ACPI dump（`c66b14dd…`，本地 `.y9000k-acpi-hybrid/acpi/`，不入库） | 表 hash + `_OSC`、`WMAA 0x41`、`HTPL`、`VDOF`、`PXP._OFF`、`PEG1.POFF`、`PEGP._EJ0`、305B `PEGP._OFF` 包装、`GC6I`/`NVJT` 关键 ASL |
| [raw/autoscan-y9000k-hybrid.txt](raw/autoscan-y9000k-hybrid.txt) | `python -I tools/acpi_autoscan.py --corpus .y9000k-acpi-hybrid/acpi --gpu 01:00.0` | 3 靶：`PXP._OFF` 0x7739..0x790c（rule-a）、`POFF` 0x7c02..0x7d12（rule-b）、`GC6I` 0xe00..0xe8a（rule-c） |
| [raw/owner-reply-20261216.md](raw/owner-reply-20261216.md) | GitHub issue #331 `issuecomment-7746750730`（2026-12-16） | 业主回复正文：LLT 路径、`_EJ0→PXP._OFF` 根因、D3/all 二选一约束与精细手术 S0/L1/L1.5/L2/L3 路线 |

## 关键结论（详见正文）

1. LLT 默认（无 `--experimental-gpu-working-mode`）纯核显模式 =
   `LENOVO_GAMEZONE_DATA.SetIGPUModeStatus(mode=1)`，与报告者调用同一 WMI；
   LLT 无独立 EC/AML 断电路径。
2. 该 WMI → DSDT `WMAA 0x41` → `HTPL` → `Notify(PEGP, 0x03)` →
   `ssdt-0c PEGP._EJ0` → `PXP._OFF` → `POFF`（=`PEG1.POFF`）。Y9000K 的
   `_EJ0` 调 `PXP._OFF`（ASUS G614JV 的 `_EJ0` 直接调 `PEG1.POFF`），
   因此 v2/D3 封 `PXP._OFF` 后热切换直接失效；报告者只归因 `PEG1.POFF`
   不完整。`PXP._OFF` 被 no-op 还使 `M239` 无法清零，`HTPL` 第一阶段
   门控返回 0，表现为 WMI 失败。
3. 进系统回锁与热切换不是同一条完整调用链：前者有绕过 `PXP._OFF` 的
   `_SB._OSC` → 305B `PEGP._OFF` 包装 → `PEG1.POFF`（以及 `VDOF` 直呼
   `PEG1.POFF`、驱动 `NVJT` DSM → `GC6I`）；后者必经 `_EJ0 → PXP._OFF`。
   两者共用末端 `PEG1.POFF` 硬件断轨序列。
4. Y9000K hybrid dump 上自动扫描与 v2 三靶逐偏移一致；`D3` 档只打
   `PXP._OFF` + `PEG1.POFF`，不碰 `GC6I`。静态上覆盖 `_OSC`/`POFF` 与
   `PXP._OFF` 两条回锁路，但 `GC6I` 是否被 nvlddmkm 在混合态调用未消融；
   **需现场 `acpi_patch = D3` 10s/70s/190s + 睡眠/唤醒测试裁决**。
   D3 档不恢复纯核显热切换（`PXP._OFF`/`PEG1.POFF` 均被封），当前自动档
   下 Y9000K 的"保解锁 vs 纯核显真断电"二选一仍成立。
