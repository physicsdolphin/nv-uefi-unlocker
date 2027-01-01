# TU106 config-space ReBAR（无 SBR）+ Z170-A S4 休眠恢复真机记录（2027-01-02）

**范围声明：本记录是 Z170-A + RTX 2070（TU106 `10de:1f07`）上的单卡真机记录，包含 GPU 写操作；所有结论以 loader 日志读回和 Windows 系统事件为准，不替代其他平台/其他卡的验证。**

## 结论先行

- **部署**：H 盘 `EFI\BOOT\bootx64.efi` 为 2027-01-02 00:09:58 构建的 TX loader，
  SHA-256 `6a0e3cc13ea0d108c7676843b90974f4dea1ce68efa7aa0fb397822778cdffb3`；
  `tx.ini` 使用 `rebar = auto` + `rebar_route = config` + `rebar_realloc = best-effort` +
  `acpi_widen = auto`。
- **无 SBR config 路线成功**：PciIo 扩展配置 `0x100` 返回 `UNSUPPORTED`，自动回退到
  `validated ECAM at 0xe0100000`；写 `0x610/0xbbc/0xbc0` 后读回
  `mask 0x0003fc00 -> 0x0003fc00, ctl 0x00000d01`，post-pair base marker 复验 PASS；
  全程 `SBR skipped by route policy`、`no BAR0 XVE, no SBR`。
- **稳定布局**：两份 config 路线日志（`loader-20270102-0031.log` 与 `loader.log`）选中
  完全相同的自动窗口和 BAR 落点：
  - `acpi_widen auto` 窗口：`[0x1200000000, 0x1404200000)`，长度 `0x204200000`（8258 MiB）
  - BAR1：`0x1200000000`，aperture `0x200000000`（8192 MiB，size_idx 13 / advertise 7）
  - 同端口重定位：`0xd0000000 -> 0x1400000000`、`0xd2000000 -> 0x1402000000`、
    `0xd2040000 -> 0x1402040000`
  - ECAM 校验通过（公共 dword 交叉比对、页表 identity+writable、`0x100` 合理性）；
    far boundary `0x13fffffffc` 页表 identity+writable 检查通过（不写超出 VRAM 的远端 MMIO）
- **S4 休眠恢复成功**：Windows System 日志显示 `00:32:32` 进入睡眠，
  `00:33:19` 以 `BootType=0x2`（hibernate resume）恢复；Power-Troubleshooter
  `TargetState=5 / EffectiveState=5`（S4），`HiberWriteDuration=3209 ms`、
  `HiberReadDuration=1912 ms`、`HiberPagesWritten=661178`、`BiosInitDuration=29671 ms`。
  恢复后 `nvidia-smi` 仍报 `BAR1 Memory Usage Total = 8192 MiB`，GPU 设备
  `LastArrivalDate` 仍为 `00:31:17`（没有重新枚举/到达）。
- **首轮挂死判读（归因而非寄存器证明）**：旧构建日志 `loader-20270102-0030.log`
  （build 2027-01-01 01:44:27，早于 auto widening 与 config 路线提交）使用
  `cya_cfg`（XVE 页 CFG 激活）+ 内置 SBR 路线，窗口是旧的固定
  `[0x2000000000, +0x1000000000)`（128–192 GiB），把 BAR1 放在
  `0x2000000000` 并把 sibling 放在 `0x2200000000` 一带；新 config 路线把布局换到
  `0x1200000000` 且 sibling 落到 `0x1400000000` 一带。Windows System 日志在上次
  00:31 启动时记录 `Kernel-Power 41` / `EventLog 6008`（上一次关机 `2027-01-01 23:57:13`
  意外），没有对应失败轮的 loader 日志或 bugcheck。**因此“首轮休眠恢复挂死 = 旧
  hiberfile/设备资源状态与切换后的 ReBAR/BAR 布局不一致”是合理归因，不是本记录的
  直接寄存器证明；同一布局下重新休眠再恢复成功是正向证据。**

## 部署身份与 tx.ini

- 机器：ASUS Z170-A，Windows 主机名 `YLW-DORM`，OS Windows 11（事件日志见下）
- GPU：NVIDIA GeForce RTX 2070 `10de:1f07`，BDF `0000:01:00.0`，驱动 `32.0.16.2101`
  （`nvidia-smi` 621.01）
- 部署 loader SHA-256：`6a0e3cc13ea0d108c7676843b90974f4dea1ce68efa7aa0fb397822778cdffb3`
  （2,174,464 字节，built `Sat 2027-01-02 00:09:58 +08:00`，对应 ReBAR 提交
  `7f78299f` 的干净构建）
- `tx.ini`（SHA-256 `d20e742c462efb5cbadc919d6fd50d428ed5a58f686fb59ef6067ac03c7c5ae9`）：
  ```
  i_know_what_i_am_doing = 0
  output = ultrafast
  wpr = small
  rebar = auto
  rebar_route = config
  rebar_realloc = best-effort
  acpi_widen = auto
  # acpi_patch = all
  preserve_log
  chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
  ```
- 部署前配置备份：`tx.ini.pre-config-route`
  （SHA-256 `335e04ac653fdd50639de38890bd8e1a3ebf3670f12e45736bc454fed2cb2008`），
  仅把 `rebar_route = cya_cfg` 改为 `config`；旧 loader 备份为
  `H:\EFI\BOOT\bootx64.efi.bak-20270102-pre-config-route`
  （SHA-256 `b015183930ad15c12da05017a6f7940eb4ef34576ae522b22d7022ccd2dc43a3`）。

## 日志与读回摘录

### config 路线（`loader.log`，最近一次成功 boot）

```text
ACPI-WIDEN: AUTO target 0000:01:00.0 usable FB 8192 MiB (LOCAL_MEMORY_RANGE) -> ReBAR rung 13/7 demand 0x200000000 (8192 MiB)
ACPI-WIDEN: AUTO selected window [0x1200000000, +0x204200000) - first free slot with base alignment 0x200000000, above floor 0x1080000000, below ceiling 0x7fffffffff
REBAR-PLACE: expanding parent pf ... moving BAR1 0xc0000000 -> 0x1200000000 for demand 0x200000000, relocating 3 sibling BAR(s) 0xd0000000->0x1400000000 0xd2000000->0x1402000000 0xd2040000->0x1402040000
REBAR-CONFIG: PciIo extended config 0x100 unavailable - probing validated ECAM fallback
REBAR-CONFIG: transport = validated ECAM at 0xe0100000
REBAR: SBR skipped by route policy (config-space route does not touch the reset-gated BAR0 XVE page)
REBAR-CONFIG: BEGIN (... transport ecam; size_idx 13, advertise field 7; no BAR0 XVE, no SBR)
REBAR-CONFIG: FINAL mask 0x0003fc00 -> 0x0003fc00, ctl 0x00000d01 - config-space override verified
REBAR-CONFIG: post-pair far boundary 0x13fffffffc page-table identity+writable OK (no MMIO write beyond VRAM issued; oversized BAR1 apertures can exceed VRAM)
REBAR-CONFIG: post-pair base marker verification PASS at 0x1200000000 (aperture 0x200000000)
```

同一次 boot 的解锁事务随后全绿：`POST-BOOT FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`，
`QUADRO=0x03900888`，`FLR skipped`（Turing unlock ships as-is），
`FINAL: transaction complete, all DMA released, bridge BME restored`，
`HANDOFF-OUT ... tu10x:unlock=true`，最后链载 `\EFI\Microsoft\Boot\bootmgfw.efi`。

### 旧构建对照（`loader-20270102-0030.log`）

```text
ACPI-WIDEN: armed - requested window [0x2000000000, +0x1000000000) (Stage C research arm)
REBAR-PLACE: expanding parent pf ... moving BAR1 0xc0000000 -> 0x2000000000 ...
             relocating 3 sibling BAR(s) 0xd0000000->0x2200000000 0xd2000000->0x2202000000 0xd2040000->0x2202040000
REBAR: BEGIN (CFG activation via XVE, CYA left untouched, ...)
REBAR: CFG 0x88dcc wrote 0x80000007 -> readback 0x80000007 OK
REBAR: CTL 0x88bc0 wrote 0x00000d01 (BAR1, size_idx 13) -> readback 0x00000d01 OK
...
TX: refused (EBUSY: WPR2 already initialized this power cycle) ...
```

该旧构建日志展示了旧路线/旧布局与当前 config 路线的地址差异（`0x2000000000` vs
`0x1200000000`），以及旧轮因热复位残留 WPR2/GFW_BOOT 状态被拒的现场。

## Windows S4 事件证据

完整摘录与 XML 见 `windows-system-s4-events.txt`。核心字段：

| 事件 | 时间 / 值 |
|---|---|
| Kernel-Power 42（进入睡眠） | `2027-01-02 00:32:32.619`，Reason `Button or Lid` |
| Kernel-Power 107（resume API 记录） | `2027-01-02 00:32:34.953` |
| Kernel-Boot 27（BootType） | `00:33:19.652`，`BootType=0x2`（hibernate resume） |
| Kernel-Boot 30（固件指标） | `00:33:19.652`，`LoadOSImageStart=26901`、`StartOSImageStart=27187`、`ExitBootServicesEntry=31194` |
| Power-Troubleshooter 1 | `00:33:20.683`，`SleepTime=00:32:31.786`、`WakeTime=00:33:19.895`、`TargetState=5`、`EffectiveState=5`、`HiberWriteDuration=3209`、`HiberReadDuration=1912`、`HiberPagesWritten=661178`、`BiosInitDuration=29671`、`WakeDuration=1394`、`DriverInitDuration=1151` |
| 上一次异常关机记录 | `00:31:19 Kernel-Power 41`；`00:31:26 EventLog 6008`：上一次关机 `2027-01-01 23:57:13` 为意外；本窗口无 BugCheck/1001 |

恢复后检查（`gpu-after-resume.txt`，采集于 `2027-01-02 00:45:28 +08:00`）：

```text
NVIDIA GeForce RTX 2070, 621.01, 00000000:01:00.0, 8192 MiB
BAR1 Memory Usage
    Total : 8192 MiB
    Used  : 2 MiB
    Free  : 8190 MiB
Device: NVIDIA GeForce RTX 2070
LastArrivalDate: 01/02/2027 00:31:17
Driver: 32.0.16.2101
Location: PCI 总线 1、设备 0、功能 0
BaseBoard: ASUSTeK COMPUTER INC. Z170-A
```

## 判读与限制

1. **正向结论**：`rebar_route = config` 在 Z170-A/TU106 上完成了无 SBR、ECAM 回退、
   写读回验证、post-pair base marker 复验，并与解锁事务组合成功；S4 休眠恢复后
   `nvidia-smi` 仍显示 BAR1 8192 MiB，设备未重新到达（`LastArrivalDate` 保持
   `00:31:17`）。
2. **本次 S4 恢复没有产生新的 loader 日志**：`H:\loader.log` 的最后写入时间仍为
   `00:31:14`，恢复 boot 的日志是 Windows `BootType=0x2`；该次恢复没有从 H 盘 loader
   重新进入。因此这里的恢复成功依赖休眠前同一布局和该机 S4 资源保留行为；若更换
   ReBAR 路线、BAR 基址/尺寸或 `acpi_widen` 窗口，不要恢复旧 hiberfile，先正常冷启动
   一次建立新布局再休眠。
3. **首轮挂死**：本归档没有失败轮的直接 loader 日志（旧 `0030` 日志是旧构建/旧布局
   对照）；Windows 只留下 `Kernel-Power 41` 与 `EventLog 6008`（上次关机
   `23:57:13` 意外），没有 BugCheck。归因为“旧 hiberfile/设备资源状态与切换后
   ReBAR/BAR 布局不一致”与现场一致，但属于推断，不应当作寄存器级证明。
4. **单卡单机单轮**：仅 Z170-A + RTX 2070 TU106，单次 S4 周期；未覆盖其他主板、
   Ampere/Ada、`acpi_widen_map = direct`、`rebar_route = sec2_cfg`、持久启动项或
   S3 睡眠；未做性能 A/B。
5. **状态边界**：ReBAR 与解锁都是每 boot 重放的易失状态；S3 仍受既有 XVE 丢失问题
   约束（见 [tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)）。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`loader.log`](loader.log) | 最近一次 config 路线完整 boot 日志（含解锁与链载） | 26400 | `3a654abeb312a8513aeb0e1b1439cc129bdd002c0fc9cbf9b1b3246477c9bd53` |
| [`loader-20270102-0031.log`](loader-20270102-0031.log) | 前一次 config 路线成功 boot 日志（布局复现） | 26399 | `b151063f87fd50ee9bcf1c7b4fab58bbfcb2d8f0adea8ac45a6f811194dbc09e` |
| [`loader-20270102-0030.log`](loader-20270102-0030.log) | 旧构建 `cya_cfg`+SBR 对照日志（固定 128–192 GiB 窗口 + EBUSY 拒绝） | 20599 | `85550590b4ac5a284dad496e6fdee8010a2508f13fcb81755c2decb7a0aa22dd` |
| [`windows-system-s4-events.txt`](windows-system-s4-events.txt) | Windows System 事件摘录 + Power-Troubleshooter XML | 7265 | 见 `SHA256SUMS.txt` |
| [`gpu-after-resume.txt`](gpu-after-resume.txt) | 恢复后 nvidia-smi / PnP / 主板信息 | 670 | 见 `SHA256SUMS.txt` |
| [`tx.ini`](tx.ini) | 本次部署配置 | 228 | `d20e742c462efb5cbadc919d6fd50d428ed5a58f686fb59ef6067ac03c7c5ae9` |
| [`tx.ini.pre-config-route`](tx.ini.pre-config-route) | 部署前配置备份 | 229 | `335e04ac653fdd50639de38890bd8e1a3ebf3670f12e45736bc454fed2cb2008` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |
