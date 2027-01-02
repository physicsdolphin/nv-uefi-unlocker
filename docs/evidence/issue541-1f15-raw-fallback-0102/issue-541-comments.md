## Comment 1 — physicsdolphin @ 2027-01-01T03:51:52Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/541#issuecomment-8272466683

这个问题的关键点和修复方案如下。

## 机制判断

从日志看，UEFI 阶段并不是整张 TU106 卡都不见了：同一 PCIe endpoint 上的非显示功能 `01:00.1`（HDA）、`01:00.2`（USB xHCI）、`01:00.3`（USB-C Policy Controller）都被枚举到了。这说明：

- PCIe link 是 up 的，TU106 endpoint 及其 PCIe/IO 域处于上电状态；
- firmware 只是没有把 display function `01:00.0` 以及它的上游根端口 `00:01.1` 暴露成 UEFI `PciIo` handle；
- 因此这不是“GPU 核心完全没电所以完全无法访问”，而是 UEFI 句柄表隐藏了 fn0 / root port。之前在 #484 的 MECHREVO 日志里也出现过同样的“只有 NVIDIA 辅助功能、看不到 dGPU display fn0”形态。

`SLOT-REVIVE` 对此无效：它需要存在一个 dead function 的 `PciIo` handle 和对应父端口 handle；这里 fn0 和根端口都没有 handle，所以之前会直接在 `ENUMERATE` 后判定无目标。

## 已实现的 raw GPU fallback

已提交到 `main`，commit：`23e21e21`（`feat(loader): add raw PciRootBridgeIo fallback for hidden GPU targets`）。

核心机制是绕过缺失的 `PciIo` handle，直接使用固件仍然提供的 `EFI_PCI_ROOT_BRIDGE_IO_PROTOCOL`：

1. **定位隐藏 fn0**
   - 从可见的 NVIDIA 辅助功能收集 `(seg, bus, dev)` 提示（本机就是 `0000:01:00`）。
   - 通过覆盖该总线段的 `PciRootBridgeIo` 直接读同设备 fn0 的原始 PCI config space。
   - 如果没有 NVIDIA 辅助功能提示，则回退到 root bridge 总线范围的原始扫描。
   - 只有 `vendor == 10de`、class base == `03`、BAR0 已解码且落在 root bridge memory aperture 内时，才把它作为 GPU 候选。
   - 日志会打印隐藏 fn0 的 `vendor/device/class/cmd/status/PMCSR/PCIe LnkCap/LnkSta/BAR0/BAR1`，并原始扫描打印上游 bridge（如 `00:01.1`）的 `vendor/device/buses/cmd/PMCSR/LnkCap/LnkSta/BCR`。

2. **合成无 handle 的 `PciIo` 后端**
   - 在 loader 内部构造一个指向 `PciRootBridgeIo` 的合成 `PciIoRaw` vtable，不注册为新的 UEFI protocol handle。
   - config 读写转发到 root bridge config access；
   - BAR0/BAR1 MMIO 读写转发到 root bridge memory access；
   - DMA buffer 通过 UEFI boot-services 页面分配，并按 x86_64 UEFI 的 identity mapping 提供设备地址；
   - Attributes Get/Enable 映射到 PCI `COMMAND` 的 IO/MEM/BME 位；
   - 原有 `tx` / `SAMPLE` 代码通过同一个 `PciIo` 接口继续工作。

3. **事务路径差异**
   - `SAMPLE` 可以直接通过 raw 后端读取 BAR0 寄存器。
   - `tx` 路径无 handle 时不再调用 `DisconnectController` / GOP 断开（本来也没有绑定到该隐藏 function 的 UEFI 驱动栈），而是执行 raw claim：设置并读回校验 `IO|MEM|BME`、抓取 config baseline。
   - 上游隐藏根端口（`00:01.1`）由 raw bridge scan 找到并开启/恢复 BME。
   - FLR、FWSEC、Booter、selectors 等后续事务仍然通过合成 `PciIo` 走原有代码路径。
   - 两个明确限制：**ReBAR arm 在 raw 目标上拒绝并零写入**（raw 路径没有 PciIo handle）；**native-GOP 重建跳过**（控制台本来在 AMD iGPU 上，不重建未绑定的 dGPU GOP）。
   - ACPI widen 也会跳过 raw 目标，避免参与窗口 sizing。

4. **安全边界**
   - 只读构建中新增路径仍然只有 config/BAR 读取，没有新增写路径。
   - raw config 写、BAR 写、DMA 分配只在 `diag` / `tx` 构建中编译；正常 M3 事务门控不变。
   - 如果 `01:00.0` 的 raw config 读回为 `0xffff` / 读失败，或 BAR0 未分配/不在 root bridge aperture，fallback 会明确记录原因并拒绝该目标，不会盲写。

## 下一个 rc / diag 版本复测

已合入 `main`（`23e21e21`），等下一个 rc / diag 版本发布后用新版本复测即可。预期在 `loader.log` 中看到：

```text
RAW-PCI: NVIDIA auxiliary function hint at 0000:01:00 - probing hidden fn0 0000:01:00.0 via raw config
RAW-PCI: hidden NVIDIA display 10de:1f15 @ 0000:01:00.0 ... PMCSR=... LnkCap=... LnkSta=... BAR0=0x... BAR1=0x...
RAW-PCI: parent bridge 0000:00:01.1 1022:1633 ... buses=... cmd=... PMCSR=... LnkCap=... LnkSta=... BCR=...
ENUMERATE: raw-config fallback target 10de:1f15 @ 0000:01:00.0 (handle-less: PciRootBridgeIo config + BAR memory path)
SAMPLE: using RAW PciRootBridgeIo backend
```

如果这些 `RAW-PCI` 行是正结果（fn0 是 `10de:1f15`、BAR0 有效、`00:01.1` 可见），说明 raw fallback 成功定位到 GPU；`diag` 构建会继续做只读采样，`tx` 构建则会在资产/门控条件满足时继续走原有事务路径。若 raw config 读不到或 BAR0 无效，日志也会直接给出具体是哪一层被固件挡住，再据此决定下一步。

麻烦下一个版本发布后用上述日志复测并贴一下新的 `loader.log`（尤其是 `RAW-PCI` 相关的几行），谢谢。


## Comment 2 — functionsmiku @ 2027-01-01T21:54:21Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/541#issuecomment-8291836192

## rc8 实机复测：raw `PciRootBridgeIo` fallback 成功，TX 完成，30 → 36 SM

感谢修复。这台机器就是 #541 里 UEFI 阶段只能看到 `01:00.1/.2/.3`、看不到 `01:00.0` 和根端口 `00:01.1` 的 MECHREVO GK5NR0O。rc8 已按预期通过 raw config 找到隐藏的 display function，完成事务并链回 Windows。

### 环境与配置

- MECHREVO Jiaolong GK5NR0O，AMD Ryzen 7 4800H（Renoir iGPU，MUXless hybrid）
- GPU：NVIDIA GeForce RTX 2060 Laptop，`10de:1f15`，SUBSYS `11001D05`，BDF `01:00.0`，VBIOS `90.06.5c.00.12`，TU106（`PMC_BOOT_0=0x166000a1`）
- Windows 11 23H2 build 22631.4169；NVIDIA 驱动 621.47（`32.0.16.2147`）；GSP 固件 620.85.01；Secure Boot Off；HVCI Off；`EnableRuntimePowerManagement=0`
- 工具：`nv-uefi-unlocker v2.3.0-rc8`（built 2027-01-02 03:40:38 +08:00），`EFI/BOOT/BOOTX64.EFI` SHA-256 `cac3d08f2389c835d1129c3dbf61b3acbfccf23f5ec08973bc87dd77bf32ceac`
- 制盘：rc8 官方 zip → `make-usbroot.ps1 -Family tu10x -Tu10xPayload all-gates`；`tx.ini` 只设 `tpc_unlock = all-off`，没有 `gpc_unlock`、没有 `rebar`、没有自动执行 marker；GSP 620.85.01 生效后普通重启，再从 `UEFI OS` 进入并确认事务
- 未修改 VBIOS、固件或 NVRAM；本次没有尝试 ReBAR

### loader.log 关键行（脱敏完整日志见附件）

```text
RAW-PCI: NVIDIA auxiliary function hint at 0000:01:00 - probing hidden fn0 0000:01:00.0 via raw config
RAW-PCI: hidden NVIDIA display 10de:1f15 @ 0000:01:00.0 (no PciIo handle) class=030000 cmd=0x0000 status=0x0010 PMCSR=0x0008(D0) lnkcap=0x01454d03 lnksta=0x1083 (spd=x3 w=x8 LA=1) BAR0=0xfb000000 BAR1=0xb0000000
RAW-PCI: parent bridge 0000:00:01.1 1022:1633 class=060400 buses=0x00010100 cmd=0x0007 pmcsr=Some(0) lnkcap=Some(24342659) lnksta=Some(28803) bcr=Some(16) (raw config, handle may be absent)
ENUMERATE: raw-config fallback target 10de:1f15 @ 0000:01:00.0 (handle-less: PciRootBridgeIo config + BAR memory path)
SAMPLE: GPU 10de:1f15 @ 0000:01:00.0
RAW-PCI: opened 0000:01:00.0 via PciRootBridgeIo (vendor=10de device=1f15 class=030000 cmd=0x0000 BAR0=0xfb000000 BAR1=0xb0000000)
SAMPLE: using RAW PciRootBridgeIo backend (target has no PciIo handle)
...
SAMPLE: BAR0 not decoding at sample time (all-ones) - MEM enable happens in the claim; a card that stays all-ones after it is powered off (D3cold)
...
TX: ===== target 1/1: 10de:1f15 @ 0000:01:00.0 =====
TX: target 10de:1f15 @ 0000:01:00.0 is a RAW-config fallback target (no PciIo handle; PciRootBridgeIo config + BAR path)
TPC-EDIT: ARMED for 10de:1f15: auto=Some("all-off") ... (GPC/TPC layers; Turing needs the all-gates 12-write golden)
...
TX: detach+claim ok
TPC-EDIT: early validation ok - die TU106 (die_id=0x166 PMC_BOOT_0=0x166000a1) bank Turing; continuing transaction
...
TX: payload fnv1a32=0xa3e49685 matches the pinned image (tu10x all-gates 12-write)
...
TPC-EDIT: PLAN auto=all-off ... resolved_unlock=[0x1,0x1,0x1,0x0,0x0,0x0,0x0] resolved_lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] changed=true
TPC-EDIT: STATUS before=[0x1,0x1,0x1,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] active_tpcs=15->18 active_sms=30->36 STAT_GPC before=0x38 after=0x38 PTOP_FS before=0x1d after=0x1c
TPC-EDIT: RESULT OK - active TPC 15 -> 18, SM 30 -> 36, expected_active_gpcs=3 lock_emptied_gpcs=0x0 refresh_pending=false; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
...
TX: stock signature restored
TX-tu10x: FLR skipped (Turing FEAT PLM does not survive FLR - the unlock ships as-is; booter sanitize was the cleanup)
TX: NO-FLR: QUADRO=0x03900888 READOUT_0=0x000003c0 (pre-handoff, Turing FEAT block 0x409654/0x409660)
...
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
TX: FINAL: transaction complete, all DMA released, bridge BME restored
SELECTOR RESULT: transaction complete
HANDOFF-OUT: ... tu10x:unlock=true ... pmcsr=0x0008 dstate=D0
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
CHAIN-BOUNDARY: StartImage enter
```

补充：`SAMPLE` 阶段寄存器读回是全 `0xffffffff`，claim 后恢复正常；`ACPI-WIDEN: AUTO skipped` 是因为没有启用任何 ReBAR 臂。raw bridge 定位和隐藏 fn0 访问是这次成功的关键。

### Windows 内确认

- 两个显示设备均为 `OK / CM_PROB_NONE`；启动后没有 `nvlddmkm` 错误
- `cuda_sm_probe.py`：`driver_sm_count=36`、`distinct_smid_count=36`、`smids=0..35`（锁态是 30 个 SM）
- 同机自写 PTX 微基准 `mma_clamp_probe.py`，三个样本（非锁频基准）：

| 状态 | SM | FP16→FP32acc TFLOPS | FP16→FP16acc TFLOPS | FP32 SIMT TFLOPS | f32acc / f16acc |
|---|---:|---:|---:|---:|---:|
| 锁态（三次） | 30 | 13.39 / 21.21 / 24.79 | 42.07 / 47.34 / 49.42 | 4.66 / 5.97 / 5.96 | 0.32 / 0.45 / 0.50 |
| rc8 解锁后（三次） | 36 | **47.87 / 51.68 / 56.36** | **60.27 / 62.30 / 62.44** | 6.95 / 7.46 / 7.42 | 0.79 / 0.83 / 0.90 |

FP16→FP32acc 相对锁态对应三次读数为约 2.3–3.6 倍（非锁频，时钟/功耗波动会影响单次读数）；FP16→FP16acc 约 1.26–1.43 倍、FP32 SIMT 约 1.25–1.49 倍，与 SM 数从 30 增至 36（+20%）及跑分时时钟波动相符。

### ssdiag 0.9.16（提升权限后，节选）

```text
GPU 1: NVIDIA GeForce RTX 2060
GPU 1 PCI: 10de:1f15 SUBSYS 11001D05 BDF 01:00.0
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware = 1 (GSP firmware mode)
GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed) - the driver will not park this card; the unlock-retaining shape (#254/#266)

turing 0x4096xx  PLM        0x00409650= 0xffffffff (OPEN)
turing 0x4096xx  QUADRO     0x00409654= 0x03900888 [request: smooth=QUADRO(ovr=ON) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=ON) tfq=ON(ovr=ON) ttu=ON(ovr=ON)]
turing 0x4096xx  READOUT_0  0x00409660= 0x000003c0 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] (QUADRO)
turing 0x4096xx  SS0        0x00409664= 0x88888888
turing 0x4096xx  READOUT    0x00409668= 0x00000000 [full speed]
turing 0x4096xx  SS1        0x0040966c= 0x00000008
turing fuse bank EN_SW_OVERRIDE 0x00021040= 0x00000001
...
GR_UNIT_TPC sum=18 (readable 3/3 GPCs)  STATUS_OPT_TPC_GPC active=18/18 (MATCH)
TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent

[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000
[PASS] PLM gates (7/8 OPEN, 1 UNREADABLE, 0 CLOSED):
    FEAT_PLM       = 0xffffffff [OPEN]
    DEBUGCTRL_PLM  = 0xffffffff [OPEN]
    XVE_B_PLM      = 0xffffffff [OPEN]
    XP3G_PLM0      = 0xbadf1100 [UNREADABLE:UNDECODED]
    FLOORSWEEP_PLM = 0xffffffff [OPEN]
    PMGR_E5C8_PLM  = 0xffffffff [OPEN]
    PMGR_E2B0_PLM  = 0xffffffff [OPEN]
    PMGR_E2B4_PLM  = 0xffffffff [OPEN]
TPC die: TU106 (PMC_BOOT_0=0x166000a1 die=0x166; 3 GPC x 6 TPC x 2 SM = 18 TPC / 36 SM full die)
[FAIL] TPC reverse shadow: active_tpcs=18 active_sms=36 (EN_SW_OVERRIDE=0x00000001; TU106 full-die baseline 36 SM)
...
GPC0  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
total: 18/18 TPC active = 36/36 SM (TU106: 3 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
[FAIL] ReBAR: BAR1 base=0xb0000000 aperture=256 MiB live_idx=8 (0xbc0=0x00000801 cap_idx=8/8)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

`XP3G_PLM0` 在系统内不可读（`0xbadf1100 UNDECODED`）；EFI 侧读回是 open：`TPC-EDIT: GATE_KEEP_OPEN XP3G_PLM0 ... value=0xffffffff open_bit=true`，日志中没有把它标为 closed。

### 两条 `[FAIL]` 想请你确认

1. one-shot 段打印了 `[FAIL] TPC reverse shadow: active_tpcs=18 active_sms=36 ...`，但同一输出中的矩阵是 18/18 ON、`cuts: 0`，最终 `VERDICT [turing]: UNLOCKED` 且 canary intact。这个 `[FAIL]` 在 TPC unlock / 30→36 SM 状态下是预期结果，还是还需要我补哪一项读回？
2. `[FAIL] ReBAR: ... aperture=256 MiB live_idx=8` —— 这次 `tx.ini` 没有启用 ReBAR，BAR1 仍是 stock 256 MiB，这条失败应是预期；请确认。

### 追加 A/B：移除 `tx.ini` 后（同一 rc8 loader）

在 36 SM 运行之后，我把 U 盘根目录的 `tx.ini`（`tpc_unlock = all-off`）移除，又走了一次同样的 `UEFI OS` loader：

- raw config 仍找到隐藏 fn0，基础 TX 仍完整成功；`POST-GOP` 仍为 `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`，`CANARY intact`。
- Windows/CUDA：`driver_sm_count=30`（`smids=0..29`）。
- ssdiag 0.9.16：`VERDICT [turing]: UNLOCKED`、`[PASS] SS ...`、`CANARY intact + SS live`；TPC 矩阵为 `15/18 TPC = 30/36 SM`、`cuts: 3 fuse/OFF`、`EN_SW_OVERRIDE=0`。
- 这说明 **FEAT/SS 的 Tensor-rate 解锁独立于 TPC 解锁**；36 SM 的额外 3 个 TPC 确实来自 `tpc_unlock = all-off`。同样，`[FAIL] TPC reverse shadow` 在这次 30 SM 状态也出现（`active_tpcs=15 active_sms=30; EN_SW_OVERRIDE=0`），所以它不是 36 SM 解锁引入的；如果这是 ssdiag one-shot 在该 30-SM SKU 上的预期表现，麻烦确认一下即可。

附件：`loader-20270102-rc8-raw-fallback.redacted.log`（完整 loader.log，仅将分区 GUID 替换为 `<redacted>`）。上面是 ssdiag 相关节选；完整 ssdiag 输出如需可另附。

---

**English TL;DR:** v2.3.0-rc8's raw `PciRootBridgeIo` fallback works on this MECHREVO GK5NR0O (RTX 2060 Laptop `10de:1f15`, MUXless, Windows 11 23H2, driver 621.47, GSP 620.85.01). The loader found the hidden `01:00.0` and parent bridge `00:01.1` via raw config, completed a tx-only run with `tpc_unlock = all-off` (FEAT/SS + three TPC0s), and handed off to Windows: `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`, canary intact, TPC/SM **15→18 / 30→36**. CUDA reports **36 distinct SMs**, and ssdiag 0.9.16 reports `VERDICT [turing]: UNLOCKED`, `CANARY intact + SS live`, **18/18 TPC active = 36/36 SM**. A matched local PTX benchmark shows FP16→FP32acc throughput rising from ~13–25 to ~48–56 TFLOPS. ReBAR was not enabled. A follow-up control run with `tx.ini` removed still completed the SS unlock and reported 30 SM (15/18 TPC), confirming `tpc_unlock` is the source of the extra 6 SMs. The redacted loader.log is attached; the ssdiag excerpt, A/B control, and a question about the one-shot `[FAIL] TPC reverse shadow` line are above.

[loader-20270102-rc8-raw-fallback.redacted.log](https://github.com/user-attachments/files/37088732/loader-20270102-rc8-raw-fallback.redacted.log)