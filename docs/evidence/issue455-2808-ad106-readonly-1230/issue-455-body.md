## 摘要 / Summary

这是一张罕见的桌面版 RTX 4060、使用 AD106 核心（AD106-255，10de:2808）的**只读**数据。ssdiag 0.9.13 报告 12/18 TPC 活动（24/36 SM），缺口非常整齐：三个 GPC 都是 TPC0 和 TPC2 为 OPT/OFF，共 6 个 TPC；RECONF=0、DEF=0，没有整组被禁用的 GPC 行。

**本次只运行了只读 ssdiag，没有制作启动盘、没有运行 EFI loader / TX、没有执行 OVR 或其他写入，也没有改 VBIOS；这不是解锁成功报告。** 提交这个样本，是因为 2808 的 4060 很罕见，兼容性表把它列在 AD106 家族下，但我找不到 2808 的专门报告；我想知道是否还有其他 2808 样本，以及 Ada 的 OPT 是否有任何实验性路径。

## 工具版本 / Tool version

- `ssdiag-x86_64-windows-0.9.13.exe`，SHA-256 `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea`（v2.3.0-rc6 发布版）
- 管理员终端运行：`ssdiag-x86_64-windows-0.9.13.exe --select 2808`
- 没有 loader，没有 TX payload，没有 `--ovr-race`，没有 `--target-offset`；没有本地修改

## GPU 与平台 / GPU and platform

（以下为 `ssdiag --inventory` 相关字段；为保护隐私，已从附件中省略磁盘/分区信息）

- GPU：铭瑄 iCraft OC8G 瑷珈 S0（RTX 4060 8GB，白色三风扇），AD106-255 / 报告为 AD106，`10de:2808`，子系统 `187710DE`，BDF `01:00.0`；3072 流处理器，8GB GDDR6（海力士），128-bit
- VBIOS：`95.06.36.00.6d`（GPU-Z 显示 `95.06.36.00.6D`）
- CPU / 主板 / BIOS：i5-12490F / 华硕 TX GAMING B760M WIFI D4 / BIOS 1846（2026-10-16）
- 操作系统 / 驱动：Windows 11 26H2 build 26300.10251 / NVIDIA 621.47（32.0.16.2147，2026-11-28），Legacy 模式（`EnableGpuFirmware` 未设置）
- 显示 / 链路：单独显直连显示器；PCIe Gen4 x8；ReBAR 已开启，BAR1 8192 MiB
- 启动 / 安全：UEFI；Secure Boot 开启；HVCI 开启（运行时清除）；RTD3 `EnableRuntimePowerManagement` 不存在（驱动默认允许 D3）
- 内存：16 GiB（2×8GB DDR4-3300）
- 10de:2808 的 AD106-255 是零售/OEM 变体（铭瑄规格列出 AD106/AD107；Zagitta/gpu-unlock#385 中也有 Acemagic OEM 与 KFA2 AD106 10de:2808 的报告），不是 ES 或魔改卡

## 操作过程 / Procedure

2026-12-29，在正常出厂启动状态下：先运行 `ssdiag --inventory`（免管理员，只读），再在管理员终端运行 `ssdiag --select 2808`（默认寄存器 dump + TPC floorsweep）。工具临时驱动服务在退出时已移除。没有执行写入/解锁步骤，也没有重启前后的对比。

## EFI 执行结果 / EFI execution result

**未进行 / not performed。** 本次没有制作启动盘、没有运行 EFI loader / TX，因此没有 `loader.log`；扫描前为出厂 stock 状态。

## 系统内验证 / In-OS verification

`ssdiag 0.9.13 --select 2808`（完整 659 行只读报告见附件）关键输出：

```text
TPC die: AD106 (PMC_BOOT_0=0x196000a1 die=0x196; 3 GPC x 6 TPC x 2 SM = 18 TPC / 36 SM full die)
STATUS=[0x00000005, 0x00000005, 0x00000005] OPT=[0x00000005, 0x00000005, 0x00000005] CTRL=[0x00000000, 0x00000000, 0x00000000] STAT_GPC=0x00000ff8
DEFECTIVE=[0x00000000, 0x00000000, 0x00000000] DISABLE_CP=[0x00000000, 0x00000000, 0x00000000]
RECONF=[0x00000000, 0x00000000, 0x00000000] OVR=[0x00000000, 0x00000000, 0x00000000]
OPT_GPC_DISABLE=0x00000000 (bit per GPC)  OPT_GPC_DEFECTIVE=0x00000000 (bit per GPC)
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5  active
GPC0    [OFF] [ ON] [OFF] [ ON] [ ON] [ ON]   4 TPC / 8 SM
GPC1    [OFF] [ ON] [OFF] [ ON] [ ON] [ ON]   4 TPC / 8 SM
GPC2    [OFF] [ ON] [OFF] [ ON] [ ON] [ ON]   4 TPC / 8 SM
total: 12/18 TPC active = 24/36 SM (AD106: 3 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
cuts: 6 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
verdict: 12/18 TPC active = 24/36 SM; 6 fuse/OFF, 0 RECONF, 0 DEF (protected)
VERDICT [ada]: NOT_UNLOCKED
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
```

同一份只读报告里的补充观察：

- `SECURE_FUSE_RESENSE_DISABLE`（0x821058）读回 **1**；`DISABLE_SW_OVR_STAT`（0x820084）读回 **1**
- L2 视图：LTC[0..3] 活动，每个 3/4 slices（合计 24 MiB）；LTC[4..11] 为 floorswept（满血 AD106 是 32 MB）
- `VERDICT [ada]: NOT_UNLOCKED` 只指出厂默认的 FEAT SS / 张量速率状态，不表示 TPC/SM 状态

## 原始证据 / Raw evidence

- 附件：`ssdiag-0.9.13-2808-readonly.txt`（完整只读输出；已省略磁盘/分区信息）
- 附件：`GPU-Z-4060-AD106-2808-621.47.png`（GPU-Z 2.72.0 主界面截图，当前驱动 621.47 WHQL；核心 AD106 / Device ID 10DE 2808 - 10DE 1877 / 3072 shaders / 8192 MB / 128-bit / ReBAR enabled）
- 没有 `loader.log`（没有跑 EFI）

## 性能对比 / Performance comparison

**未测 / not measured。** 本次只做拓扑诊断，没有解锁前后性能、烤机或游戏对比。

## 限制条件与相关记录 / Limitations and related reports

- 只读、单次启动、单卡；没有写入/解锁尝试。`DEF=0` 仅表示没有打上缺陷标记，不等于证明这 6 个 TPC 全部健康
- 2808 在兼容性表里列在 AD106 家族下；我在 GitHub 搜索没找到 2808 专门的 issue/报告（#101 是 4070 笔记本）
- 相关：#369（Ada RECONF TPC 通过 OVR 解锁）、#383（非 RECONF 的 OPT cut 请求，暂无评论）、#391 / #401（AD106 4060 Ti）、#414（4070 SUPER RECONF 现场）、#415（Turing 通过两段 FLR 复活整组 GPC0）、`docs/cmp-fuse-shadow.md` §12.2（AD107 re-sense 闸门）
- 另有一位 B 站评论者（未提供日志）报告其桌面 2808 4060 也是同样的 TPC0/TPC2 OFF 布局；未验证，仅供参考
- 想请教作者/社区：**是否还有其他 10de:2808 4060 样本，它们是否都呈现同样的 6× OPT/OFF 布局？除了 RECONF 的 OVR-race，Ada 是否有任何实验性的 OPT 平面检查或路径？这个样本对未来的 Ada OPT 研究是否有用？**

[ssdiag-0.9.13-2808-readonly.txt](https://github.com/user-attachments/files/37013695/ssdiag-0.9.13-2808-readonly.txt)

<img width="388" height="539" alt="GPU-Z-4060-AD106-2808-621 47" src="https://github.com/user-attachments/assets/0f587135-67c6-43be-91a3-eb868fe3f7b3" />