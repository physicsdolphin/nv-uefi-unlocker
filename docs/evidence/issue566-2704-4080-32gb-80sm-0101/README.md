# Issue #566 — 改卡 32 GB RTX 4080（AD103 `10de:2704`）v2.3.0-rc7 内置 FAT32 双系统：SS + Quadro + OVR 76→80 SM / 10240 CUDA，Linux 595 `--drop-ms 505` 时序发现（2027-01-01）

来源：[Issue #566](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/566)（报告者 `Nyporte`，2027-01-01T12:14:53Z 提交；labels `documentation`、`report`、`ada`、`desktop`、`modded`；0 条评论；7 个附件 + 1 张 GPU-Z 截图）

## 结论先行

- **成功报告（EFI 全链 + Windows/Linux 双系统 OVR 读回 + CUDA 检查）**：**硬件改卡 32 GB NVIDIA GeForce RTX 4080（AD103 A1，`10de:2704`，SUBSYS `10de:1795`，BDF `01:00.0`，`PMC_BOOT_0=0x193000a1`，VBIOS `95.03.33.40.5E`）**，clamshell 16×2 GB Micron GDDR6X = **32,760 MiB** / 256-bit（716.8 GB/s），VBIOS 功耗墙 320 W；ASUS PRIME B650M-K（BIOS 3042）/ Ryzen 7 7800X3D / 32 GB DDR5-6000；双系统 Ubuntu 24.04.4 LTS（内核 7.0.0-42-generic，NVIDIA Open 595.99.02 GSP，RTD3 关闭）与 Windows 11（驱动 610.88 WHQL）。
- **工具与引导**：官方 **v2.3.0-rc7**（zip SHA-256 `679641cc…ecc5f`，未改 loader/EFI/payload）；`make-usbroot.sh` 生成 `ad102` 资产（`v67-ad102-four-plm.bin` SHA-256 `4964b490…c9a994`），铺到系统盘独立 1 GiB FAT32 分区 `nvme0n1p3`（卷标 `NVUNLOCK`，非系统 ESP）；UEFI `Boot0001 NVUnlock` → 链载 `Boot0002` rEFInd 0.13.2 → Ubuntu/Windows；`tx.ini` 仅 `i_know_what_i_am_doing = 3`。Secure Boot OFF、CSM off、ReBAR ON（BAR1 16,384 MiB，`live_idx=14/14`）。
- **EFI 读回**：三门前开 `FEAT_PLM=0xffffffff`、`XVE_PLM=0xffffffff`、`RECONFIG_PLM=0xffffffff`；`SELECTOR RESULT`：`SS0=0x88888888`、`SS1=0x8`、`QUADRO 0x823808=0x03900888`（was `0x01100080`）、`READOUT_0 0x823814=0x233→0x300`；`POST-FLR: verified`（选择器 AON 存活）、`POST-GOP` 仍 intact；Quadro 只做寄存器读回，未跑 OpenGL 应用基准。
- **拓扑与 OVR**：原厂 **38/40 TPC = 76/80 SM**（AD103 7 GPC `6/6/6/4/6/6/6`，两个 plain `RECONF`：`GPC0.TPC0`、`GPC1.TPC0`）；Windows 两次 `ssdiag 0.9.14 --ovr-race --sync-wpr --select 10de:2704` 均 `RESULT=RACE-OK`：W1 `T_gsp+90.005ms` drop、`WPR1 LOCK +1078.732ms`（margin **20.500ms**），W2 AtStartup SYSTEM 任务 margin **21.504ms**；GPU-Z 确认 **10240 Shaders（stock 9728）、112 ROP / 320 TMU、32768 MB**，`ssdiag` `[PASS] TPC scan: active=40/40 TPC = 80/80 SM`。
- **Linux 时序发现**：Ubuntu 595.99.02 Open 上 `T_gsp → WPR1 LOCK` 6 次引导稳定在 **521.1–529.6 ms**；默认 `--drop-ms 335` 虽打印 `RESULT=RACE-OK`（drop→lock margin 187.741ms），但过早 drop 触发 NVRM **Xid 109 CTX SWITCH TIMEOUT**、GDM 失败、CUDA 只认 76 SM；改用 `--drop-ms 505 --restore-ms 1` 后连续 **5/5**（L2–L6，冷启+热启）干净启动、0 Xid、80/80 SM，margin **16.083–24.666 ms**。Linux 侧 `--drop-ms 505` 校准是本次重要新数据点：`RACE-OK` 仅表示读写回成功，仍可能因 drop 过早导致 CUDA 76 SM。
- **性能（仅解锁态，无同 boot 锁定基线）**：Ubuntu 24.04.4 / PyTorch 2.8.0+cu128 / 320 W 上限、80 SM 解锁态、`-pl 320` 下 4096³/8192³：FP32 34.80/33.03；TF32(FP32acc) 81.46/77.78；FP16(FP32acc) 169.51/146.78；FP16(FP16acc) 168.68/160.93；BF16(FP32acc) 177.13/173.06；FP8(FP32acc) 297.05/276.54；FP8 fast_accum 328.05/313.77 TFLOPS；512 MiB VRAM copy 602.8 GB/s（84.1% 标称）。报告者按官方 4080 76 SM 理论峰值比较，受限路径超 1.5–1.8×，但**无锁定态 A/B**，不能把绝对吞吐全部归因于本次解锁。
- **限制**：无同 boot 锁定态 A/B；未测 S3/S4（按 OVR 限制禁用）；未做 Quadro OpenGL 应用基准；未做多小时长稳/游戏；GPU-Z/shell 日志为附件但无 PROM hash；内置 FAT32 分区 + UEFI 持久 BootEntry，与无常驻 U 盘一次性流程不同；Linux 自动化 wrapper 为本地脚本（不改 loader/diag）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Nyporte` |
| Issue | [#566](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/566)（2027-01-01T12:14:53Z；labels `documentation`/`report`/`ada`/`desktop`/`modded`；0 评论；7 附件 + 1 截图） |
| GPU | 改卡 32 GB RTX 4080，AD103 A1 `10de:2704`，SUBSYS `10de:1795`，BDF `01:00.0`，`PMC_BOOT_0=0x193000a1`，VBIOS `95.03.33.40.5E`，32,760 MiB Micron GDDR6X / 256-bit，320 W |
| 平台/系统 | ASUS PRIME B650M-K（BIOS 3042）/ Ryzen 7 7800X3D / 32 GB DDR5-6000；Ubuntu 24.04.4（7.0.0-42-generic，NVIDIA Open 595.99.02 GSP，RTD3 off）+ Windows 11（610.88 WHQL）；Secure Boot OFF，CSM off，ReBAR ON 16 GiB |
| 工具 | 官方 `v2.3.0-rc7`（未改二进制）；`ad102` 资产；内部 1 GiB FAT32 `NVUNLOCK` 分区 + rEFInd；`tx.ini` `i_know_what_i_am_doing=3` |
| 结果 | EFI 三门 + SS + Quadro 解锁；Windows 76→80 SM / 10240 CUDA；Linux `--drop-ms 505 --restore-ms 1` 5/5 干净启动、80/80 SM；解锁态 FP16 169.51 / BF16 177.13 / FP8 297.05 TFLOPS（4096³） |

## 读回与判读

1. **身份与工具链**：报告给出官方 rc7 zip/EFI/payload 和 Windows ssdiag 的 SHA-256；`diag-inventory.txt` 与 `loader.log` 确认 AD103 32 GB 改卡、VBIOS `95.03.33.40.5E`、三门前开、SS/Quadro 写读回与 FLR/POST-GOP 存活。未提供 PROM hash。
2. **拓扑与切口**：原厂 `38/40 TPC`，两个切口均为 plain `RECONF`（`GPC0.TPC0`、`GPC1.TPC0`，无 DEF），因此 `--ovr-race` 可回收至 `40/40 TPC = 80/80 SM`；`cuda_sm_probe_verify.json` / Windows GPU-Z / Linux diag 的 80 SM 读数互相印证（`[PASS] TPC scan: active=40/40 TPC = 80/80 SM`）。
3. **OVR 时序**：Windows W1/W2 均有 `T_gsp`、drop、`WPR1 LOCK`、restore 与 margin 记录（20.500 / 21.504 ms），且 `RESULT=RACE-OK`。Linux L1 说明默认 `--drop-ms 335` 的 `RACE-OK` 仍可能过早导致 Xid 109/CUDA 76 SM；L2–L6 校准 `505` 后 5/5 无 Xid、80/80 SM，`nv-ovr-boot.log` 保存了原始阶段日志。
4. **基准边界**：仅解锁态、单轮、无同 boot 锁定基线；`FP16(FP32acc)` 与 `FP16(FP16acc)` 在 4096³ 接近（169.51 vs 168.68），符合 SS 解除受限路径后两者趋同；但 320 W 功耗墙/时钟变化与缺乏锁定态 A/B 使绝对值只能作参考。Quadro 仅寄存器读回（0x03900888 / READOUT_0 0x300），未做应用层验证。
5. **稳定性与缺失**：Windows AtStartup 自动化解决桌面启动期 PnP 冲突；Linux 5 次连续干净启动但未做多小时长稳/游戏/S3/S4；无 PROM hash、无锁定态 `loader.log`/diag、无 Quadro 应用基准。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/566>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`cuda_sm_probe_verify.json`](cuda_sm_probe_verify.json) | 附件 `cuda_sm_probe_verify.json` 原始字节（80/80 SM 校验） | 10,351 | `cc2d34917c2a0b766705d7f7abe5e7a452a359cfc207eebf42d8948bd6188d0d` |
| [`diag-inventory.txt`](diag-inventory.txt) | 附件 `diag-inventory.txt` 原始字节（Linux 只读 inventory） | 4,837 | `4e3e8988e16b0f76d59aa7f70894441e30c2222473922c66c9b1681fb73dc905` |
| [`diag-unlocked-80sm.txt`](diag-unlocked-80sm.txt) | 附件 `diag-unlocked-80sm.txt` 原始字节（解锁态 Linux 只读 diag） | 46,880 | `55093a67daae28a74c487ba9afb9c7f55160260f4d5142ab6e4959df6b7f5c3b` |
| [`gpu-z-4080-80sm-32gb.png`](gpu-z-4080-80sm-32gb.png) | 附件 GPU-Z 2.61.0 截图（PNG，10240 Shaders / 32768 MB / ReBAR Enabled） | 153,672 | `393a98b82d2212cb152ccec664523be8dcb9f916809015e81e89b49305b504a7` |
| [`issue-566-body.md`](issue-566-body.md) | Issue #566 正文快照（UTF-8，LF） | 13,482 | `c1ab836174947dae5ff908f4826cbabbc6b145882dadb9e49cef30157f7ac230` |
| [`loader.log`](loader.log) | 附件 `loader.log` 原始字节（CRLF） | 70,392 | `957b14eed379e7971401e50e8bad420a984fb0d903bd1876cc1925df2f9a942b` |
| [`nv-ovr-boot.log`](nv-ovr-boot.log) | 附件 `nv-ovr-boot.log` 原始字节（Linux OVR 启动日志） | 22,633 | `54dd2ab9151c424228ff2d1f1ed408bd8cb4678665f5055389953c0913bc4570` |
| [`nvuu-stick.json`](nvuu-stick.json) | 附件 `nvuu-stick.json` 原始字节（U 盘/启动卷元数据） | 415 | `1dc0c8407ff0bbc28a68c880735fcadeb3279f47f62e3033448c6ea4e9a3be1a` |
| [`windows-last-ovr.log`](windows-last-ovr.log) | 附件 `windows-last-ovr.log` 原始字节（Windows OVR 运行日志） | 6,064 | `38884ca48b0dbb6ae1bfdddfd889ef08fb74af938f446fcd03e06990dfeec270` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
