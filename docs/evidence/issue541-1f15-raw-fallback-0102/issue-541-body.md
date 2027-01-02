### 工具版本 / Tool version

v2.3.0-rc7

### 问题组件 / Affected component

EFI 执行 / EFI execution

### 实际与预期行为 / Actual and expected behavior

**实际 / Actual：**
loader 在 UEFI 阶段枚举 PCI 时，只看到 NVIDIA 卡的 3 个非显示功能：

- `01:00.1`（`10de:10f9`，HD Audio）
- `01:00.2`（`10de:1ada`，USB xHCI）
- `01:00.3`（`10de:1adb`，USB-C Policy Controller）

**没有 `01:00.0`（`10de:1f15`，VGA/display function）**；上游根端口 `00:01.1`（`1022:1633`）也没有出现在 `PORT-DIAG` 里。唯一 GOP 是 AMD iGPU 的 1920×1080。最终：

```
SAMPLE: no NVIDIA GPU selected or present, skipped
TX: no transaction target (selection marker refused, or no supported GPU) - chain-loading unchanged Windows
```

loader 直接链回 Windows，**没有任何 GPU 写入**。

**预期 / Expected：**
loader 应枚举到 `01:00.0` 并执行 `tu10x` 事务。

**观察与推测（分开） / Observations vs hypothesis:**

- 观察（loader.log + ssdiag）：UEFI 阶段无 `01:00.0`；Windows 内 ssdiag 能读到 `01:00.0` 的 BAR0，卡健康、驱动正常绑定。
- 推测（非结论）：该机型固件在 UEFI/DXE 阶段不上电/不枚举 dGPU 的 VGA function（MUXless 混合输出平台），而不是卡本身故障。

### 运行环境 / Environment

- GPU: NVIDIA GeForce RTX 2060，PCI `10de:1f15`，SUBSYS `11001D05`，6 GiB，TU106（`PMC_BOOT_0=0x166000a1`），BDF `01:00.0`，30 SM / 15 TPC
- VBIOS: `90.06.5c.00.12`
- 整机: MECHREVO Jiaolong Series GK5NR0O，AMD Ryzen 7 4800H（iGPU `1002:1636`，Renoir），BIOS `N.1.20MRV15`（AMI，2020-12-18）
- OS: Windows 11 23H2 build 22631.4169，驱动 621.47，GSP 固件 620.85.01（`EnableGpuFirmware=1`）
- 显示: hybrid / MUXless（内屏走 AMD iGPU，外接 4K 走 NVIDIA；`EnableRuntimePowerManagement=0` 已设）
- Secure Boot: off；CSM: disabled；ReBAR: 无原生 ReBAR（stock BAR1 cap top 256 MiB）

### 复现步骤 / Reproduction steps

1. 解压 v2.3.0-rc7，`make-usbroot.ps1`（默认 localhost → tu10x，12-write all-gates payload），写入 FAT32 USB 分区。
2. 固件一次性启动菜单选该 UEFI 条目（`UEFI OS`）。
3. loader 文字确认屏按 Space（日志记录 `CONFIRM: Space pressed, proceeding`）。
4. loader 枚举 32 个 PciIo 句柄，无 `01:00.0` → `no transaction target` → 链回 Windows。

已做过的变体（每次日志均为 `no transaction target`、零写入）：

- 冷启动（完全关机再开）vs 重启；
- USB 介质接 NVIDIA USB-C 控制器（`01:00.3`）vs AMD xHCI（`1022:1639`）USB-A 口；
- 用 gsetupmod 查看/修改隐藏 BIOS 项：`NVIDIA DGPU Power Enable`（原已 Enabled，未改）、`D3Cold Support`（原已 Disabled，未改）、`Primary Video Adaptor`（IGD → PEG → IGD）、`Special Display Features`（Disabled → HybridGraphics）。均不改变 `01:00.0` 缺失。

最后完成阶段 / Last completed phase: `PHASE: ENUMERATE` 之后即判定无目标，未进入事务。

### 原始日志与证据 / Raw logs and evidence

（关键行；完整 loader.log 可作附件）

```
[ 26262ms] INFO : loader::pci: ENUMERATE: 32 PciIo handles
[ 26273ms] INFO : loader::pci: PCI 0000:01:00.1 10de:10f9 class 000403
[ 26296ms] INFO : loader::pci: PCI 0000:01:00.2 10de:1ada class 000c03
[ 26328ms] INFO : loader::pci: PCI 0000:01:00.3 10de:1adb class 000c80
[ 26355ms] INFO : loader::pci: PORT-DIAG: 0000:00:01.2 ...
[ 26374ms] INFO : loader::pci: PORT-DIAG: 0000:00:01.3 ...
[ 26393ms] INFO : loader::pci: PORT-DIAG: 0000:00:02.1 ...
[ 26408ms] INFO : loader::pci: PORT-DIAG: 0000:00:02.4 ...
[ 26427ms] INFO : loader::pci: PORT-DIAG: 0000:00:08.1 ...
[ 26495ms] INFO : loader::gop: GOP-PROBE: 1 GOP handles (1920x1080)
[ 26499ms] INFO : loader: SAMPLE: no NVIDIA GPU selected or present, skipped
[ 26525ms] INFO : loader: TX: no transaction target (selection marker refused, or no supported GPU) - chain-loading unchanged Windows
```

注意 `PORT-DIAG` 列出 `00:01.2/01.3/02.1/02.4/08.1`，但**没有 `00:01.1`**（dGPU 上游根端口）。

[loader.log.redacted.txt](https://github.com/user-attachments/files/37067658/loader.log.redacted.txt)

### 系统侧诊断 / In-OS diagnostics

（关键输出；完整 ssdiag 输出可作附件。Windows 内 ssdiag 能正常读到 `01:00.0`，证明卡健康、驱动正常绑定。）

```
GPU 1 PCI: 10de:1f15 SUBSYS 11001D05 BDF 01:00.0
PMC_BOOT_0 = 0x166000a1  (TU106)
BAR0 = 0xfb000000

GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
GPC0   0x00000001  0x00000001  0x00000000  0x00000000  0x00000000
GPC1   0x00000001  0x00000001  0x00000000  0x00000000  0x00000000
GPC2   0x00000001  0x00000001  0x00000000  0x00000000  0x00000000
  GPC0 [OFF][ON][ON][ON][ON][ON]  5 TPC / 10 SM
  GPC1 [OFF][ON][ON][ON][ON][ON]  5 TPC / 10 SM
  GPC2 [OFF][ON][ON][ON][ON][ON]  5 TPC / 10 SM
total: 15/18 TPC = 30/36 SM
cuts: 3 fuse/OFF, 0 RECONF, 0 DEF

FEATURE_FUSES_OVERRIDE_DISABLE 0x000213f0 = 0x00000000
VERDICT [turing]: NOT_UNLOCKED
```

[ssdiag.redacted.txt](https://github.com/user-attachments/files/37067662/ssdiag.redacted.txt)

### 已尝试措施与相关记录 / Attempts and related reports

- 冷启动 / 重启、换 USB 端口、gsetupmod 隐藏项（见复现步骤），均无 `01:00.0`。
- 该机型 BIOS（AMI Aptio 2020）无 Fast Boot、无 Graphics/Display Mode、无 MUX / dGPU-direct 选项。
- 未做 raw MMIO、强制上电或绕过 guard（遵循 safety 规则）。
- 尚未验证的部分：无（问题发生在 EFI 枚举阶段，未进入事务）。