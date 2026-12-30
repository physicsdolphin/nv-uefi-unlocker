## 摘要 / Summary

本报告新增一个 **HUANANZHI X11D-16D（AMI BIOS 5.14）** 平台上的 RTX 3080 20GB（`10de:2206`）Linux 实测。首次启动时 loader 卡在 `EARLY: reconnect pass over 456 PciIo handles (NVIDIA display skipped)`，没有到达 GPU 事务；与 #277 的 `ConnectController` 活锁同类，但 456 个 handle 远多于已有的 32/36 记录。加上 `tx-no-early-reconnect.txt` 和 `tx.ini` 的 `output = ultrafast` 后（前者只跳过 EARLY，后者跳过仍会重复同一 `ConnectController` 的 CHAIN pass），loader 全链绿并成功解锁；Ubuntu 26.04.1 + NVIDIA open 620.70.10 进入系统后，FEAT 读回仍为解锁态。另附 320W/240W 的 PyTorch GEMM 数据（解锁态，无锁定基线）；以及一条与“只读全量 diag 扫描”时间重合的 Xid 62/154 观察（见末尾，可能应另开 Bug report）。

## 工具版本 / Tool version

- Loader：v2.3.0-rc7 release zip；`EFI/BOOT/BOOTX64.EFI` SHA-256 `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`；USB MBR FAT32；在目标机上 `make-usbroot.sh --family 30`。
- Payload：`v67-ga102-four-plm.bin` 64,000 B，loader 读回 fnv1a32 `0x0fe485ba`；`fwimage_ga102.bin` 来自本机驱动 620.70.10 的 badge 模式；`nvuu-stick.json` 记录 `fw_source.route=badge`。
- Markers/config：`i_know_what_i_am_doing.txt` = `5`；`tx-no-early-reconnect.txt`（空文件）；`tx.ini`：`chain_target = \EFI\ubuntu\shimx64.efi`、`output = ultrafast`。
- 诊断/基准：repo main `tools/diag-unlock.py`（commit `ac83c4a`）；最小只读 FEAT 读取脚本；PyTorch `2.11.0+cu128`、CUDA 12.8。
- 解锁事务本身没有源码修改。

## GPU 与平台 / GPU and platform

- GPU 1：NVIDIA GeForce RTX 3080 20GB，`10de:2206`，SUBSYS `146D10DE`，VBIOS `94.02.27.00.14`，BDF `0000:af:00.0`，GA102，68 SM，20,480 MiB（20GB 改卡形态；与 #235/#210/[D#211](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/211)/#109 同 ID/子系统/VBIOS）。
- GPU 2：NVIDIA GeForce RTX 5060 Ti 16GB，`10de:2d04`，BDF `0000:d8:00.0`；out-of-scope，loader 跳过。
- 主板：HUANANZHI X11D-16D，AMI BIOS 5.14（2024-10-19）；2× Intel Xeon Platinum 8259CL（48C/96T）；510 GiB RAM；ASPEED BMC；无 iGPU。
- OS：Ubuntu 26.04.1，kernel `7.0.0-56-generic`；NVIDIA UNIX Open Kernel Module `620.70.10`，GSP firmware active。
- 显示：ASPEED BMC 是主/引导 console；3080 `Display Active: Disabled`，无显示输出连接；没有 iGPU。loader 的 console 在 ASPEED（BMC KVM）上。
- 启动：USB MBR FAT32（卷标 `NVUNLOCK`），固件一次性启动菜单；Secure Boot OFF；CSM OFF（loader 预检：`CSM not detected (pure UEFI boot)`）；ReBAR 未改（此前只读扫描显示 BAR1 256 MiB）。
- 固件自动创建了一个 USB UEFI 启动项，并把它放到 BootOrder 第一（BootCurrent=0002）；loader/工具没有写 NVRAM。U 盘保持插入；每次带 U 盘启动都会 auto-run（`i_know=5`）后链回 Ubuntu；解锁仍是易失的。
- `diag-unlock.py --inventory` 相关输出：`PLATFORM: Secure Boot = OFF`；`NVIDIA driver: Open Kernel Module 620.70.10`；`PLATFORM: GSP firmware = active`；GPU 1 family ga102 IN-SCOPE；GPU 2 OUT-OF-SCOPE；设备级 `RTD3: power/control=on`；模块参数 `DynamicPowerManagement=3`（工具打印的是通用 D3 advisory）。

## 操作过程 / Procedure

所有运行：v2.3.0-rc7、USB MBR FAT32、`--family 30`、`chain_target = \EFI\ubuntu\shimx64.efi`、Secure Boot off；固件一次性启动菜单；之后固件自动加 U 盘项到 BootOrder 第一。

**Run A（2026-12-30 ~22:32，未加绕过 marker）**：没有 `tx-no-early-reconnect.txt`，也没有 `output=ultrafast`。loader 卡在：

```
[  629ms] INFO : loader::chainload: EARLY: reconnect pass over 456 PciIo handles (NVIDIA display skipped)
```

之后无 `EARLY ... done`；`loader.log` 只有 27 行；没有 `TX` 段，没有 GPU 写；随后断电重启。该 log 的 banner 显示 armed 5s（当次 `i_know` 文件来源未追踪；Run B 显式加了 marker）。

**Run B（2026-12-30 23:37，成功）**：加入 `tx-no-early-reconnect.txt` 和 `tx.ini` 的 `output = ultrafast`，并显式写入 `i_know_what_i_am_doing.txt=5`。loader 日志出现：

- `EARLY: \tx-no-early-reconnect.txt present - reconnect pass SKIPPED this boot`
- `CHAIN: reconnect pass skipped (ultrafast - nothing it binds was ever detached)`
- 事务与链回 Ubuntu 正常（见下）。

**为什么两个都要**：`tx-no-early-reconnect.txt` 只跳过 EARLY 这一次调用（源码 `loader/src/main.rs:197-201`）；CHAIN pass 仍会调用 `chainload::reconnect_block_devices`（`loader/src/chainload.rs:227-241, 256-265`）。D#297 的日志也显示，只加 early marker 时 CHAIN pass 仍然运行。`output=ultrafast`（`loader/src/config.rs:245-246`、`loader/src/main.rs:118`）让 CHAIN pass 跳过 reconnect；代价是 ultrafast 同时减少诊断输出。只加 early marker 预计只会把挂死点移到 CHAIN 阶段，因此这是当前绕过方式。

## EFI 执行结果 / EFI execution result

成功 Run B（完整日志在 gist）：

- `TX: ===== target 1/2: 10de:2206 @ 0000:af:00.0 =====`；`V67 present - unlock mode`；payload fnv1a32 `0x0fe485ba` 匹配。
- `FWSEC: WPR2 verified`；`BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff after ~30300us - payload executed`；`TX: execution verified`。
- `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x00000280) READOUT_0 0x823814=0x00000233->0x00000300`。
- `POST-FLR selectors: ss0=0x88888888 ss1=0x8`；`POST-FLR: verified (selectors survive AON)`。
- `CANARY: intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete, all DMA released, bridge BME restored`。
- `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。
- `target 2/2: 10de:2d04 @ 0000:d8:00.0` → `no asset family mapping - skipping`；`multi-GPU pass complete (1 attempted, 1 skipped)`。
- `CHAIN: pinned loader found ... \EFI\ubuntu\shimx64.efi`；`CHAIN-BOUNDARY: LoadImage ok`；`StartImage enter`。
- 已知容忍形态：`SCRUB: SEC2 fired but handoff stuck at 1` / `scrubber did not complete (ETimeout { tolerated: false }) - proceeding...`；其后的 FWSEC WPR2、booter、selector、POST-FLR、HANDOFF 读回全部通过。
- `TX: native-GOP rebuild skipped - the target had no GOP child at detach (console lives on another GPU, or none was bound)`；console 在 ASPEED BMC。

## 系统内验证 / In-OS verification

- 链回 Ubuntu 26.04.1 正常启动；kernel `7.0.0-56-generic`；Open Kernel Module `620.70.10`，GSP active；Secure Boot off。
- 系统内只读 FEAT 读回（2026-12-31 00:42 +08:00，在 240W 基准之后）：`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0x00000000`、`QUADRO=0x03900888`、`READOUT_0=0x00000300`，与 loader `HANDOFF-OUT` 一致；driver init 未回锁。
- 23:37 启动后没有 Xid、没有驱动错误；3080 空闲（P8，15 W / 320 W 或 240 W 限制）。
- **没有跑完整的 `diag-unlock.py` verdict**：见末尾的全量扫描 Xid 观察；系统内状态由只读 FEAT 寄存器读取确认（使用相同 FEAT offset）。
- `diag-unlock.py --inventory`：Secure Boot OFF；GSP active；GPU 1 `10de:2206` ga102 IN-SCOPE；GPU 2 `10de:2d04` OUT-OF-SCOPE；每卡 `power/control=on`；`DynamicPowerManagement=3` advisory。`ssdiag` 不适用（Linux）。

## 原始证据 / Raw evidence

Secret gist（已脱敏分区 GUID；未附完整 inventory diag 日志）：

https://gist.github.com/KirbyScarlet/95a0a7d64bfe0dd7bc997ad3541d20aa

包含：成功 `loader.log`（331 行）、失败 `loader.log`（27 行）、PyTorch 320W/240W 输出、系统内 FEAT 输出、全量扫描 Xid 摘录、`compat-profile.json`。

失败 Run A 的最后一行：

```
[  629ms] INFO : loader::chainload: EARLY: reconnect pass over 456 PciIo handles (NVIDIA display skipped)
```

成功 Run B 的关键行：

```
[  269ms] INFO : loader: EARLY: \tx-no-early-reconnect.txt present - reconnect pass SKIPPED this boot ...
[ 12395ms] INFO : loader::tx_booter: BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff after ~30300us ...
[ 12476ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[ 13153ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[ 13379ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter ...
```

## 性能对比 / Performance comparison

仅解锁态；没有同机锁定基线。320W 与 240W 两次都在 23:37 的同一解锁 boot 上；240W 是之后将 `nvidia-smi power.limit` 设为 240 W（默认 320 W）再跑。GPU 空闲后再开始；ComfyUI（223 MiB）未停；未测试 5060 Ti。

- PyTorch `2.11.0+cu128`，CUDA 12.8；方阵 `torch.matmul`，无 autograd；5 warmup + 20 timed，取中位数；`out` 预分配；FP32/TF32/FP16/BF16 用 8192³，FP64 用 4096³；FP32 `allow_tf32=False`，TF32 `allow_tf32=True`；FP16/BF16 用默认设置（`allow_fp16_reduced_precision_reduction=True`）。
- 负载下 SM 时钟未采样；功率墙由 `nvidia-smi` 核实；跑完后温度约 44–46 °C。

| 精度 | 320 W TFLOP/s | 240 W TFLOP/s |
| --- | ---: | ---: |
| FP64 (4096³) | 0.46 | 0.46 |
| FP32, TF32 off (8192³) | 21.72 | 18.71 |
| TF32, TF32 on (8192³) | 54.41 | 46.50 |
| FP16 (8192³) | 105.58 | 91.07 |
| BF16 (8192³) | 109.41 | 92.06 |

FP32/FP64 是对照；FP64 受 3080 的 1:64 规格限制。240 W 限制使 FP32/TF32/FP16/BF16 下降约 14–16%，FP64 不变。解锁态 FP16/BF16/TF32 相对 FP32 约 2.5–5×；项目 #235 的同卡 Linux（595.99.02）记录是相对锁定态 1.71–1.93×。本报告没有锁定 A/B。

## 限制条件与相关记录 / Limitations and related reports

- 新平台：首个 HUANANZHI X11D-16D 报告，也是目前记录的 **456 PciIo handle** early reconnect 挂死；绕过是 `tx-no-early-reconnect.txt` + `output=ultrafast`。ultrafast 会减少诊断；early marker 单独不够（CHAIN pass 仍会调 `ConnectController`；源码与 D#297）。更干净的做法是给 CHAIN pass 加一个只跳过 reconnect 的 marker，或像 #277 那样本地改 loader 仅在 `reconnect_block_devices` 跳过 `ConnectController`；当前没有做这样的修改。
- 固件自动把 U 盘项加入 BootOrder 并排第一（BootCurrent USB）；loader 没有写 NVRAM。U 盘需保持插入；解锁是易失的，断电/睡眠会清除。
- 5060 Ti（`10de:2d04`）out-of-scope，按预期跳过（#56）。
- 解锁后没有跑完整 `diag-unlock.py`；全量扫描触发过下面的 Xid；系统内状态用最小只读 FEAT 读取确认。
- 未做锁定基线；两次性能都是解锁态；驱动 620.70.10 比 #235 的 595.99.02 新。S3/S4、20 分钟 soak、Windows 未测。
- 相关记录：#235（同卡 2206 20GB Linux、X99、595.99.02）、#230（3080 10GB Linux）、#227（3080 12GB）、#210 / [D#211](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/211)（20GB 改卡）、#277（EARLY reconnect 活锁）、#133（B350M-A 的 ConnectController deadlock）、[D#297](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/297)（CHAIN pass / early marker）、#56（5060 Ti skip）、#425（no-iGPU + ultrafast 的 verify_gop_child；本例 target 无 GOP child、链载成功）、#109（Windows GSP devinit 回锁；本 Linux 运行未观察到）。检索未见 HUANANZHI X11D-16D 或 456 PciIo 的重复报告。

### 附带观察（独立于解锁）：全量只读 diag 扫描触发 Xid 62/154

2026-12-30 20:52:10 +08:00，运行 repo main 的 `tools/diag-unlock.py --bdf 0000:af:00.0` **全量只读扫描** 时，3080（ComfyUI pid 363835，当时占 18,747 MiB VRAM）记录到 Xid 62（GSP PMU halted）、Xid 154（PF FLR recovery）、Xid 45（ComfyUI channels）；该次 boot 自 2026-12-23 起此前没有 Xid。扫描在 20:52:13 结束（Xid 后 3 s）；随后 `nvidia-smi` 显示 `ERR! / GPU requires reset`，普通重启后恢复。默认扫描路径经代码审计是只读的（写辅助只在 `--reapply/--fuserows/--ovr-race` 路径使用，本次均未传）；因此这里记录为时间相关性，不证明因果。全量扫描日志 `/tmp/diag-3080.log` 有 1309 行并含完整 inventory，未附；Xid 摘录在 gist。这条可能应另开 Bug report。
