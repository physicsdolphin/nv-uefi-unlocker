# Issue #506: [Report] RTX 3070 Laptop (10de:249d, GA104M / Insyde AMD hybrid): S0ix lock-loss root-caused to ACPI PG00._OFF rail-off — in-memory PG00._OFF → Return(0)+NoOp patch: 6/6 sleep retention vs control 3/4 (lost after 171 s)

- Author: @AKnight67
- Created: 2026-12-31T12:48:27Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/506
- State: OPEN
- Labels: `bug`, `documentation`, `report`, `ampere`, `mobile`, `UEFI`, `OS/Platform`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

nv-uefi-unlocker **v2.3.0-rc3**（`BOOTX64.EFI` sha256 `2cd5827ee9c2c30f89b2470f38858fd11a3157f5076c88d51907b7ffdb1961b0`），ESP 驻留（`\EFI\nv-uefi-unlocker\BOOTX64.EFI`，固件 Boot2077 排第一，开机 5 s 自动确认）。补丁描述符用仓内 `tools/acpi_patch_gen.py` 对 rc3 scan 转储的 `ssdt-04.aml` 离线生成。`ssdiag` 从固定盘运行（精简档：有 PLM/SS0/SS1/READOUT_1，**无 CANARY 行**）。睡眠事实取自 `powercfg /sleepstudy` 与事件日志。

### GPU 与平台 / GPU and platform

- GPU: RTX 3070 Laptop GPU (GA104M) `10de:249d`, subsystem `1558:50f2`；AMD iGPU + 独显 混合无 MUX；BDF `01:00.0`，固件阶段独显 headless（GOP 无独显句柄，同 #326）。
- 笔记本: Clevo NH5xEPER；BIOS: Insyde 1.07.09 (16 MB)；CPU: AMD Ryzen (Cezanne)。
- Windows 11；睡眠能力：只有 S0 低电量待机（S1/S2/S3 固件不支持），休眠可用。
- 同一天、同一机器、同一 loader（rc3）做了两个 boot 的单变量 A/B：唯一差别 = ESP 上是否有 `\tx.ini` 的 `acpi_patch = patch` + `\tx-acpi-patch.txt`。

### 补丁（descriptor，patch 档）

由 `tools/acpi_patch_gen.py --aml ssdt-04.aml --noop-method _OFF --parent PG00 --pick 1 --no-iasl --force` 生成：

```text
table SSDT EDK2
sha256 9dccf1cf74a7d4f3be106393754e576e8719bf717538f487684955961f480313
edit 0x737 <152 B 旧字节> <A4 00 + A3×150>   # Return(0)+NoOp
```

- 表：`SSDT/EDK2` (ssdt-04) len=7529；PowerResource `PG00`（`\_SB.PCI0.GPP0.PowerRes:PG00`，obj 0x5d7..0x7cf），方法 `PG00._OFF` op@0x72f、体 0x737..0x7cf（152 B）。
- **只改 `_OFF`**；`PEGP._PR0/_PR2/_PR3 → PG00` 引用保持原厂，`_ON`、`_STA`、`GC6I` 不动。
- 生成器静态检查在 `_OFF` 体 0x7AD 发现嵌套 BufferOp 告警；复核为方法局部数据（无外部引用），`--force` 放行。loader 读回：`ACPI-PATCH: PASS SSDT/EDK2 sha256 9dccf1cf74a7..->72f1e5b9391e.., 1 edit(s), verified by read-back` / `FINAL 1/1`。
- 说明：rc3 的 `acpi_patch = scan` 在本机报 **0 targets**（18 表），所以用了描述符档；0 靶原因见 #507（占位 SSDT `P010` 抢锚），上游修好后 `PG00._OFF` 会成为 rule-a 靶、可用 descriptor-free 档。

### 消融结果（S0ix 睡眠：手动 开始→电源→睡眠，Input Mouse 唤醒）

判定「纯 S0ix」三项全满足：① 事件日志无 `Kernel-Boot [27] 引导类型 0x2`；② ESP 的 `\loader.log` 时间戳整轮不变（loader 未重跑）；③ `sleepstudy` 会话 in=`Transition To Sleep`、out=`Input Mouse`。唤醒后立刻读回 ssdiag。

**A）有补丁（`tx.ini`: `i_know_what_i_am_doing = 5` + `acpi_patch = patch`；`tx-acpi-patch.txt` 在位）**

| # | 睡眠会话（sleepstudy） | 时长 | 唤醒后读回 |
|---|---|---|---|
| 1 | S20 20:12:38→20:13:24 | 46 s | UNLOCKED |
| 2 | S23 20:16:28→20:17:14 | 46 s | UNLOCKED |
| 3 | S26 20:17:47→20:18:32 | 45 s | UNLOCKED |
| 4 | S29 20:19:11→20:21:59 | 168 s | UNLOCKED |
| 5 | S32 20:23:38→20:26:26 | 168 s | UNLOCKED |
| 6 | S35 20:27:05→20:29:51 | 166 s | UNLOCKED |

UNLOCKED 读数均为 `PLM 0xffffffff / SS0 0x88888888 / SS1 0x8 / READOUT_1 0`（`VERDICT [ampere]: UNLOCKED`）。**6/6 存活**；3 次长睡（168/168/166 s）全过。

**B）无补丁对照（同 loader rc3；`tx.ini` 只留 `i_know_what_i_am_doing = 5`，`tx-acpi-patch.txt` 已删；该 boot `loader.log` 中 `ACPI-PATCH`/`ACPI-SCAN` 行数 = 0 → `PG00._OFF` 为原厂字节）**

| # | 睡眠会话 | 时长 | 唤醒后读回 |
|---|---|---|---|
| 1 | S40 20:33:58→20:34:42 | 44 s | UNLOCKED |
| 2 | S43 20:35:50→20:36:37 | 47 s | UNLOCKED |
| 3 | S46 20:37:22→20:38:43 | 81 s | UNLOCKED |
| 4 | S49 20:39:20→20:42:11 | 171 s | **NOT_UNLOCKED**：`PLM 0xffffff8f (stock)` / `SS0 0x03000141` / `SS1 0x00000007` / `READOUT_1 0x00400080` |

第 4 次唤醒后无 `Kernel-Boot`、`loader.log` 未变（没走固件/loader）→ 解锁是在这次 S0ix 里被抹掉的。随后写回补丁配置并重启，loader 重放解锁 + `ACPI-PATCH: FINAL 1/1`，回到 UNLOCKED（FP16 55.99 TFLOPS）。

**（排除项）** 用 `SetSuspendState` / `rundll32 powrprof.dll,SetSuspendState` 触发的 3 次尝试都变成 S4 休眠（sleepstudy in=`Application API`，随后 `Kernel-Boot 0x2` 恢复、loader 重跑），已排除，不计入样本；期间临时改过 `混合睡眠 AC 1→0`、`RTCWAKE AC 0→1`、`powercfg /h off/on`（只影响唤醒/休眠判定，已全部恢复原值）。

### 判读与局限

- 与 #99 里此前的「S0ix 间歇丢锁」现象对上：丢锁时 `PLM` 回 stock `0xffffff8f`（不是「门开但 SS 被重置」），即 ACPI D3 路径上的 `PG00._OFF` 断了独显电源轨。把 `PG00._OFF` 改成 `Return(0)+NoOp`（堵死 ACPI 核心经 `_PR3` 调用 `_OFF` 的入口）后，同机同 loader 的长睡 3/3 存活，而无补丁对照在 171 s 长睡后丢锁。
- 局限：补丁侧 6 次、对照侧 4 次；对照只丢 1 次（长睡），短睡两侧都存活；`ssdiag` 为精简档无 CANARY（未观测）；非双盲。
- 看起来与 rc7 `guard` 的机理一致（只 no-op 公开 `_OFF`、不碰 `_PRx/_ON/_STA`），本机 AMD Insyde 表集（`PowerRes` 作用域在根口下、不在 PEGP 内）同样吃这一套。

### 证据 / Evidence

Gist: https://gist.github.com/AKnight67/228129f73d2e565a56b358b79ab8ff4f

- `sleep-ab-patched-README.md` / `.log`、`sleep-control-README.md` / `.log`、`sleepstudy-sessions-20261231.txt`、`ssdiag-degraded-all.txt`、`loader-rc3-patched-boot-2043.log`、`acpi-scan-rc3-20261220.txt`
- ACPI 表（base64）：`dsdt.aml.b64`、`ssdt-04.aml.b64`、`ssdt-07.aml.b64`（其余 15 张 OEM SSDT 未附）

