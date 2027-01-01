### 工具版本 / Tool version

v2.3.0-rc7

### GPU 与平台 / GPU and platform

- **GPU**：NVIDIA GeForce GTX 1660 SUPER，TU116（A1，12 nm，284 mm²，6600 M transistors），**`10de:21c4`**，SUBSYS `13D310DE`，BDF `2f:00.0`；6,144 MiB GDDR6（Micron，192-bit）；VBIOS `90.16.42.00.01`；原厂卡，无硬件/BIOS/VBIOS 修改，无超频；125 W 原厂功耗墙（default/max 125 W，min 70 W）。
- **CPU / 主板 / BIOS**：AMD Ryzen 9 5950X；MSI MEG X570 GODLIKE（MS-7C34）；BIOS `1.L0`（2023-06-30）；32,685 MiB RAM。
- **OS / 驱动**：Windows 11 26H2 Build **26300.10251**；NVIDIA 617.14（`32.0.16.1714`，WHQL，2026-09-17），**legacy 模式**（`EnableGpuFirmware` 未设置，GSP firmware N/A）。`EnableRuntimePowerManagement` = absent（driver default: runtime D3 allowed）。
- **显示 / 多卡**：单 dGPU；显示器直接连接 GTX 1660 SUPER；Ryzen 9 5950X 无 iGPU；无多卡、无 eGPU。平台：desktop/tower。
- **启动 / 安全**：从 MSI **F11 一次性启动菜单**选择 F 卷的 **UEFI OS**（`F:\EFI\BOOT\BOOTX64.EFI`）→ loader 链载 Windows Boot Manager。F: 是内部 NVMe 上的 **15.9 GiB FAT32 数据分区（disk 0 part 6，非 ESP）**，不是系统 ESP；工具未写 NVRAM/BootOrder，未修改系统 ESP。**Secure Boot OFF**；CSM 未检测到（loader preflight: `CSM not detected (pure UEFI boot)`）；**ReBAR 未启用**（BAR1 256 MiB；GPU-Z `Resizable BAR Disabled`；无 `rebar` arm）；VBS unverified；HVCI ON（runtime clear）；Vulnerable-driver blocklist ON。
- **启动入口**：固件自行枚举的 UEFI OS 项；只通过一次性菜单选择，未设为默认启动项。
[ssdiag-unlocked.txt](https://github.com/user-attachments/files/37043357/ssdiag-unlocked.txt)


### 操作过程 / Procedure

部署（2026-12-30 21:55 +08:00）：在目标机用 rc7 的 make-usbroot.ps1 生成 tu11x 资产并安装到内部 FAT32 F:\（非 ESP、非系统/启动卷；未改 BootOrder/NVRAM/系统 ESP）。
命令要点：
`make-usbroot.ps1 -Out .\staging-tu11x -InstallTo F:\ -NoMarkerPrompt -AutoRun off`；
maker 自动识别 10de:21c4 -> tu11x
；本地用了 `fw-source route=badge `当前安装驱动 32.0.16.1714。安装后 F: 仅保留 TU11x 运行时资产 + tx.ini（清理了之前旧卡资产与旧 loader.log）。

配置：F:\tx.ini 为：
```
# nv-uefi-unlocker v2.3.0-rc7 standard TU11x flow
# Target: healthy GPC0.TPC0 on this GTX 1660 SUPER (22 -> 24 SM).
# Manual confirmation remains enabled; no auto-run marker.
quadro = false
tpc_unlock = GPC0.TPC0
```
没有 gpc_unlock / tpc_lock / ReBAR arm / all-off；没有 i_know_what_i_am_doing、tx-quiet、tx-ultrafast、chain-target 等 marker；保持手动确认（Space/Enter，30 秒超时零写）。quadro = false 为有意设置，减少变量。

事务模式：rc7 TX build 的 TU11x 标准流程——四门 64 KB payload → 易失 fuse-shadow Gen3 host stage（Row-0/1 re-sense）→ 原厂签名复原 → clean post-Gen3 FLR → POST-FLR 读回；不写 FEAT/SS 选择器，不写 OTP/NVRAM/VBIOS。

启动（本次唯一一次解锁运行）：完全关机后上电，按 MSI F11 → 选择 F 卷的 UEFI OS → 出现 loader 版本屏 → 按 Space（日志 6.052 s，CONFIRM: Space pressed, proceeding）→ 事务完成并链回 Windows Boot Manager。Windows LastBootUpTime = 2026-12-30 22:19:32；F:\loader.log 时间 22:19:30，689 行 / 81,683 字节。无失败重试。

锁定态基准（解锁前）：在同一 Windows 安装的上一启动（2026-12-30 21:48:33；无 loader、22 SM）先采集 FurMark、3DMark 与 PyTorch 基准及 ssdiag 基线。之后才通过 F: 冷启动完成上述解锁。
解锁后：同一 22:19:32 启动内依次做 ssdiag（22:25）、FurMark（22:26/22:27）、PyTorch GEMM/D2D（22:28 左右）、3DMark Time Spy（22:31:54–22:35:24）和 GPU-Z 导出（22:28）。第二天（2026-12-31 14:15:43）直接从 Windows Boot Manager 普通启动，未经过 loader，CUDA 回到 22 SM；F: 布局和成功 loader.log 未动


### EFI 执行结果 / EFI execution result

关键日志如下
```text
CONFIRM: Space pressed, proceeding
TX: payload fnv1a32=0xe85c5bef matches the pinned image (tu11x)
TPC-EDIT: ARMED for 10de:21c4: auto=None unlock=[0x1,0x0,0x0,0x0,0x0,0x0,0x0] ...
TPC-EDIT: early validation ok - die TU116 (die_id=0x168 PMC_BOOT_0=0x168000a1) bank Turing; continuing transaction
TX: BEGIN (phases: detach claim pre-flr scrub gfw layout fwsec booter verify selectors restore flr)
TX-TU11X: standard unlock flow ... NO FEAT/SS selector writes, NO gate-close writes, NO FEAT relock
FWSEC-TU10X: WPR2 verified (FRTS at 0x17fe00000) [GSP-HALT gate]
TX: booter fired
POST-BOOT: TU11X-GEN3 four-gate payload verified (all four PLM gates open)
TX: execution verified
TU11X-GEN3: SUCCESS - volatile PCIe Gen3 x16 capability active, four PLM gates open (ready for clean FLR handoff)
TPC-EDIT: DIE TU116 (die_id=0x168 PMC_BOOT_0=0x168000a1) 3 GPC x 4 TPC = 12 TPC / 24 SM full-die
TPC-EDIT: PLAN auto=none requested_unlock=[0x1,0,0,0,0,0,0] resolved_unlock=[0x1,0,0,0,0,0,0] changed=true
TPC-EDIT: GPC-UNLOCK requested=[false,false,false,false,false,false,false] all_off=false ...
TPC-EDIT: GPC-LEVEL DISABLE before=0x0 after=0x0 CP before=0x0 after=0x0 DEF before=0x0 after=0x0 CTRL before=0x0 after=0x0 touched=false
TPC-EDIT: STATUS before=[0x31,0x30,0x30,0x0,0x0,0x0,0x0] after=[0x30,0x30,0x30,0x0,0x0,0x0,0x0] active_tpcs=11->12 active_sms=22->24 STAT_GPC before=0x38 after=0x38 PTOP_FS before=0x1 after=0x0
TPC-EDIT: GR-TOPO 0x409604 before=0x6030003 after=0x6030003 RING_ENUM_GPC before=0x3 after=0x3 ... readback_topo=0x6030003
TPC-EDIT: REGS OPT before=[0x1,0x0,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] CTRL before=[0x0,...] after=[0x0,...]
TPC-EDIT: DEFECTIVE before=[0x0,...] after=[0x0,...] DISABLE_CP before=[0x0,...] after=[0x0,...]
TPC-EDIT: RESULT OK - active TPC 11 -> 12, SM 22 -> 24; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)
CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok
POST-GOP: TU11X-GEN3 unlock intact after the console rebuild
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ... canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffff8f ss0=0x00000002 ss1=0x00000007 readout=0x00000000 | tu10x:unlock=false ...
CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```
目标 GPC0.TPC0：STATUS 0x31 → 0x30、OPT 0x1 → 0x0，活动 TPC 11 → 12、SM 22 → 24；PTOP_FS 0x1 → 0x0。GR_TOPO / RING_ENUM_GPC 保持 3 GPC，符合只回收 1 个 TPC、无整 GPC 操作。
其他 11 个 TPC 原本全 ON；DEFECTIVE/DISABLE_CP 全 0；这是健康的 [OFF] 候选。
四门 payload、FWSEC/WPR2、Booter、TPC-EDIT、clean post-Gen3 FLR、POST-FLR 读回、canary、POST-GOP 和链载全部通过。
说明：TU11x 标准流程 不写 FEAT/SS，因此 HANDOFF-OUT 中的 tu10x: plm=0xffffff8f / ss0=0x2 / ss1=0x7 / readout=0 以及 tu10x:unlock=false 是预期（FEAT SS 不是 TU11x 的载体）；本卡的解锁判据是 EN_SW_OVERRIDE=1 + fuse-shadow/TPC 读回和系统内 ssdiag。quadro=false，因此没有 Quadro 覆盖。



### 系统内验证 / In-OS verification

启动 / 驱动 / 显示：链载进入 Windows 11 正常登录；nvidia-smi 识别 NVIDIA GeForce GTX 1660 SUPER，驱动 617.14、VBIOS 90.16.42.00.01、6144 MiB；没有 Code 43、TDR、Xid，显示正常。驱动为 legacy（GSP N/A）；maker 的 legacy TDR 警告未在本次出现。

CUDA（nvcuda 属性 + %smid 探针，同一解锁启动）：driver_sm_count=24，distinct_smid_count=24，范围 0..23，实际执行覆盖 0..23。锁定态基线为 22 SM / 0..21。

ssdiag 0.9.14 系统内读回（同一 22:19:32 启动，运行于 22:25:23；完整 826 行见附件 ssdiag-unlocked.txt）：
`
CANARY_A/B (loader-written) = 0x0164c0de/0x0165cafe -> intact
EN_SW_OVERRIDE 0x00021040 = 0x00000001
GPC0 STATUS=0x30 OPT=0x0 CTRL=0x0 DEFECTIVE=0x0 DISABLE_CP=0x0
GPC1 STATUS=0x30 OPT=0x0 ...     GPC2 STATUS=0x30 OPT=0x0 ...
GR_UNIT_TPC sum=12 (readable 3/3 GPCs)  STATUS_OPT_TPC_GPC active=12/12 (MATCH)
[PASS] TU11x fuse-shadow: EN_SW_OVERRIDE=0x00000001 GEN3_SPEED_DISABLE=0x00000000 ... GSP_DEBUG_DIS=0x00000001 FUSE_WDATA=0x00000000
[PASS] TU11x Gen3 policy: XP3G_OVR0=0x00000001 ... LNKCAP=0x00453d03 LNKCAP2=0x0000000e
[PASS] TPC reverse shadow: active_tpcs=12 active_sms=24 (EN_SW_OVERRIDE=0x00000001; TU116 full-die baseline 24 SM)
GPC0  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
GPC1  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
GPC2  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
total: 12/12 TPC active = 24/24 SM (TU116: 3 GPC x 4 TPC x 2 SM; 1 TPC = 2 SM)
VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; FEAT SS0/SS1 are not the carrier; effective SM rate needs a benchmark)
CANARY: intact + TU11x fuse-shadow state live - no reset since handoff; FEAT SS0/SS1 factory values are expected (not the carrier)
`
GPU-Z 2.72.0 对照（原始报告见附件）：解锁前 1408 Unified Shaders / 88 TMU / 48 ROP；解锁后 1536 Unified Shaders / 96 TMU / 48 ROP；GPU-Z 总线 PCIe x16 3.0 @ x16 3.0；显存 6144 MiB GDDR6 Micron 192-bit，理论带宽 336.0 GB/s；核心 1530 MHz / Boost 1785 MHz / 显存 1750 MHz；Resizable BAR Disabled；驱动 617.14。

3DMark SystemInfo（解锁后）：GPU 10DE:21C4，NUM_SHADERS_UNIFIED=1536，NUM_TMUS=96，PCIe x16 3.0 @ x16 3.0，Resizable BAR Disabled。

稳定性边界：本次解锁启动中 FurMark、FP32 GEMM、3DMark 全部完成，无 Code 43/TDR；未做长时间压力、S3/S4、逐 SM 长稳或 GSP 模式测试。当前下一日普通启动回到 22 SM（见限制条件）。

### 原始证据 / Raw evidence

- **`loader.log`** — 成功解锁运行完整日志：689 行，81,683 bytes，SHA-256 `c609d0edce11cb18cd86ad0b5647a5771a7776c7dd2e5a07bfd205989939be70`。
- **`ssdiag-unlocked.txt`** — 同一 `22:19:32` 启动的完整 `ssdiag 0.9.14` 输出：826 行，61,842 bytes（磁盘/分区 GUID 替换为 `<redacted>`；未红化原文件 62,001 bytes），SHA-256 `3c0df8984464483d1280ef967611dcbbeacfc114f820bf6ba4dfb7d899a975fd`。
- **`compat-profile.json`** — 由项目 `tools/collect_compat.py --log loader.log --log ssdiag-unlocked.txt --out compat-profile.json` 生成（只读解析；1 GPU、80 fields、18 verdicts、10 platform keys；`sources` 指向上述两文件），SHA-256 `a886de83e76959e6a9741e0ef4d8cafb55bd567ad6ec45072bca82fa29dc60db`。
- **`ssdiag-inventory-redacted.txt`** — 当前普通启动的 `--inventory`（GUID 已红化）；内容见上。
- **`gpuz/gpuz-pre.txt`、`gpuz/gpuz-post.txt`** — GPU-Z 2.72.0 解锁前/后原始 dump（SHA-256 `1b794d4b…` / `7f3f8a33…`）。
- **`issue-1660s-evidence.zip`** — 打包了上述原始日志/兼容性 JSON、GPU-Z、FurMark/GEMM 原始数据、两份 3DMark `.3dmark-result`、四张图表和 `stick/tx.ini`、`stick/nvuu-stick.json`，便于一次下载；不替代单独的 `loader.log` / `ssdiag-unlocked.txt` 附件。

未上传：原始 BIOS/固件 dump（不涉及修改）；S3/S4、长稳或 GPU 硬件改卡记录（未做/无）。`loader.log` 未包含 hostname/用户名；`ssdiag` 中磁盘/分区 GUID 已红化。当前 2026-12-31 普通启动的 `ssdiag --inventory` 是平台采集，不是解锁态读回；解锁态读回来自 2026-12-30 22:19:32 的启动。

[issue-1660s-evidence.zip](https://github.com/user-attachments/files/37043181/issue-1660s-evidence.zip)

### 性能对比 / Performance comparison

**条件与同启动说明**：锁定基线来自解锁前同一 Windows 安装的上一启动（`2026-12-30 21:48:33`）；解锁后的 EFI 读回、`ssdiag`、FurMark、PyTorch、3DMark 均在 `2026-12-30 22:19:32` 启动的同一会话内。两者驱动同为 617.14、同一 BIOS/系统、**125 W 原厂功耗墙**、无超频、同原厂风扇曲线。基线/解锁为跨启动比较（非同一 boot 内切换）；FurMark 的最高温度在前后一致（66 °C / 73 °C），3DMark 最高温度均为 75 °C。未控制环境温度。

**1) FurMark 2.11（OpenGL，`furmark-gl`，窗口 1920×1080，AA Off，60 s，`--benchmark --no-score-box`）**

| 轮次 | 锁定分数 | 解锁分数 | 变化 | 平均 FPS（前→后） | 最高温度（前→后） | 最高核心时钟（前→后） |
|---|---:|---:|---:|---:|---:|---:|
| 第 1 轮 | 4950 | **5250** | **+6.06%** | 83 → 88 | 66 → 66 °C | 1606 → 1560 MHz |
| 第 2 轮 | 4855 | **5174** | **+6.57%** | 81 → 86 | 73 → 73 °C | 1576 → 1530 MHz |
| 两轮算术平均 | 4902.5 | **5212** | **+6.31%** | — | — | — |

**2) 3DMark Time Spy（3DMark 2.32.8919 s64 Advanced，Time Spy v1.2，Performance 预设，全屏，默认分辨率 GT1 2560×1440 / GT2 1920×1080，VSync Off）**

| 项目 | 锁定 | 解锁 | 变化 |
|---|---:|---:|---:|
| Time Spy 总分 | 6405 | **6698** | **+4.57%** |
| 显卡分数 | 5970 | **6279** | **+5.18%** |
| CPU 分数（对照） | 10925 | 10782 | -1.31% |
| Graphics Test 1 | 39.38 FPS | **41.39 FPS** | **+5.10%** |
| Graphics Test 2 | 33.87 FPS | **35.65 FPS** | **+5.26%** |
| CPU 测试 | 36.70 FPS | 36.22 FPS | -1.31% |
| GPU 最高温度 | 75 °C | 75 °C | 持平 |
| 负载 ≥90% 时平均温度 | 66.1 °C | 66.6 °C | +0.5 °C |
| 满载核心时钟中位 / 最高 | 1830 / 1905 MHz | 1800 / 1890 MHz | -30 / -15 MHz |
| 最高风扇 | 1881 RPM | 1881 RPM | 持平 |
| 显存时钟（GPU-Z 传感器） | 1750 MHz | 1750 MHz | 持平 |

- 运行 ID：锁定 `25ba43c0-2cf8-43bd-8691-77ee4ab59e79`（22:03:04–22:06:34）；解锁 `4bcb63f9-dc6d-48ed-9dc8-91ac3e643acb`（22:31:54–22:35:24）。两份原始 `.3dmark-result` 在证据包内。
- CPU 分 -1.31% 视为跨启动波动/对照；GPU 指标一致提升约 5.1%–5.3%。

**3) PyTorch 2.11.0+cu128 / CUDA 12.8，FP32（无 Tensor，`allow_tf32=False`）**

| 测试 | 锁定 | 解锁 | 变化 | 遥测（锁定→解锁） |
|---|---:|---:|---:|---|
| GEMM 4096³ | 4.635 TFLOP/s（中位 29.65 ms） | **4.939 TFLOP/s（27.83 ms）** | **+6.57%** | SM 时钟中位 1785→1710 MHz；功耗中位 118.8→116.7 W；最高温 61→67 °C |
| GEMM 8192³ | 4.388 TFLOP/s（250.55 ms） | **4.625 TFLOP/s（237.75 ms）** | **+5.38%** | SM 时钟中位 1710→1650 MHz；功耗中位 124.1→124.1 W；最高温 64→69 °C |
| D2D copy 256 MiB | 285.88 GB/s（1.878 ms） | **285.73 GB/s（1.879 ms）** | **-0.05%** | 输出逐位一致；显存带宽未变 |
| 1024³ FP32 正确性 | rel L2 2.107e-7 | rel L2 2.603e-7 | 正常 | 有限值；对照 CPU double |

- 遥测由脚本在计时期间每 0.25 s 采 `nvidia-smi` 汇总（4096³ 采样较少）；功耗与时钟只作条件参考。
- 固定 125 W 下，GEMM 4096³ / FurMark / 3DMark 的时钟均略降；提升来自 22→24 SM（+9.09% 理论 SM 数），实测约 +5%–6.6%，与功耗墙限制一致。
- D2D 基本持平、显存 192-bit 带宽不变；未观察到性能回退或计算错误。

### 限制条件与相关记录 / Limitations and related reports

- **未验证/限制**：单卡、单平台、单次解锁运行（一次成功 EFI 事务）；FurMark 每状态 2 轮、GEMM 每规格 1 批、3DMark 每状态 1 轮；未做 S3/S4、长时间 AI/烤机稳定、逐 SM 穷举校验、GSP 模式（本机 legacy）、Secure Boot ON、ReBAR arm 或其他超频/电压测试。解锁是**易失**的：`2026-12-31 14:15:43` 未经 loader 的普通启动回到 22 SM（`%smid` 0–21）；F: 布局与成功 `loader.log` 保留，未在该会话重试。`EnableRuntimePowerManagement` 未设置（runtime D3 允许）；长期保留可按项目 FAQ 设置 `disable-rtd3.ps1`，但本次没有做该项。
- **相关记录**：同一 `10de:21c4` 的 [#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280)（GTX 1660 SUPER，v2.1.11，EFI 全绿/系统内 UNLOCKED 但 Windows GSP-RM init Code 43）；不同 TU116 SKU 的 [#413](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/413)（Dell OEM GTX 1650 SUPER `10de:2187`，rc6，20→24 SM + 4 GB ReBAR + UV/OC 的 3DMark 数据）。
- **本报告新增的信息**：`10de:21c4` 在 **v2.3.0-rc7 TU11x 标准四门流程**（`tpc_unlock=GPC0.TPC0`，`quadro=false`，legacy 617.14）下的 EFI + 同启动 `ssdiag 0.9.14` + CUDA 24 SM + GPU-Z 1536 Shaders/96 TMU 完整链路；并提供同机锁定→解锁的 FurMark、3DMark、PyTorch FP32 定量 A/B 和“断电后回锁”的下一日对照。与 #280 相比，本机使用 legacy 模式，未出现 GSP-RM Code 43/TDR；与 #413 相比，本卡是 1660 SUPER 21c4、未启用 ReBAR、无超频/调压。