# Issue #589 — 七彩虹 iGame RTX 3070 Ultra W OC LHR（GA104 `10de:2488`）+ B550-F：rc7 解锁 + 同引导 ssdiag UNLOCKED + PyTorch GEMM A/B 1.78–1.83×（2027-01-02）

来源：[Issue #589](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/589)（报告者 `PengichisOmni`，2027-01-01T17:19:26Z 提交；labels `documentation`, `report`, `ampere`, `desktop`；0 条评论）。正文内联关键日志；14 个文件（loader/ssdiag/inventory 脱敏版、compat-profile、bench 脚本与 12 份 GEMM 原始结果）托管于 [Gist `d3af31440fa38fcdfad9d8dbc78ed882`](https://gist.github.com/PengichisOmni/d3af31440fa38fcdfad9d8dbc78ed882)（归档时 updated `2027-01-01T17:17:40Z`；**全部下载并逐文件 SHA-256 核对，14/14 与正文表格一致**）。

## 结论先行

- **卡与平台**：七彩虹 iGame RTX 3070 Ultra W OC LHR，GA104 `10de:2488`，SUBSYS `15017377`，8 GB，BDF `07:00.0`，无硬件改动；VBIOS `94.04.46.40.d6`（早期解锁采集报 `.d5`，原因未查明）；ASUS ROG STRIX B550-F GAMING (WI-FI)（BIOS 3636，Flashback 从 1202 升级）+ Ryzen 5 5600X + 32 GB DDR4-3200 + Windows 11 25H2 `26200.10251` + 驱动 621.47（LEGACY）；纯 UEFI（CSM off）、**Secure Boot OFF**、BIOS ReBAR ON（BAR1 8192 MiB，`live_idx=13`）、Gen4 x16；HVCI ON、漏洞驱动 blocklist ON、VBS 未验证、BitLocker XTS-AES 128（测试引导无恢复提示）。
- **工具与形态**：官方 **v2.3.0-rc7**（zip SHA-256 `679641cc…ecc5f`，无本地改动）+ `ssdiag-x86_64-windows-0.9.14-fix492-522.exe`（GA104 冻结修复版，SHA-256 `c368c984…fb30`）；SanDisk U 盘（干净 MBR + FAT32）；rc7 默认 TX 形态、`ga102` 资产族、V67 `fnv1a32=0x0fe485ba` 钉校验、Quadro 默认 ON、**未武装**（无 `i_know_what_i_am_doing.txt`/`tx.ini`），F8 菜单一次性 U 盘引导，确认屏 Enter（1745 ms）；每次引导重放，不持久写卡。
- **EFI 事务（同引导 `loader.log` 664 行）**：目标 `10de:2488 @ 07:00.0` family `ga102`，资产 1:1；PM `PMCSR=0x0008 D0`；**唯一非绿行**：scrubber 加载 8264/8264 B 后 `ETimeout { tolerated: false } - proceeding without it (community chain shape)`（行 347）后事务继续；FWSEC `WPR2 0x1ffe000/0x1ffee00` 验证；Booter `wait_plm 0xffffff8f→0xffffffff`（~14100 µs）；选择器 `SS0 0x66373107→0x88888888`、`SS1 0x7→0x8`、`QUADRO 0x823808 0x01000181→0x03900888`、`READOUT_0 0x233→0x300`；FLR 触发、`cmd=0x0003` 读回、选择器 AON 存活；CANARY-SET 读回 ok；native GOP ok；`FINAL: transaction complete, all DMA released`；链载 `Boot0000` Windows Boot Manager 解析成功。
- **系统内验证（同引导 ssdiag 0.9.14 fix，716 行）**：`VERDICT [ampere]: UNLOCKED (override values live)`、`CANARY: intact + SS live`；`EN_SW_OVERRIDE=1`、`OPT_FEATURE_FUSES_OVERRIDE_DISABLE=0`、`FUSECTRL/FUSEOPT=0xffffffff (OPEN)`、`FUSEWDATA_PLM=0xffffff8f`（出厂）；QUADRO 读回 `0x03900888`/`0x300`；TPC：**23/24 active = 46/48 SM**（GA104 满片 24 TPC；`GPC0 TPC0` fuse/OFF、0 RECONF、0 DEF——SS 解锁不加 SM，未请求 TPC 解锁）；`[PASS] ReBAR 8192 MiB`；三次解锁态 ssdiag 采集（00:45/00:46/00:57）均 `UNLOCKED`。非标准 PLM（`XVE_D0/D4/D8=0xffffffcf`、`WPR_PLM=0x0004cb8f`、`FBPA_PLM=0xffffff0f`）ssdiag 标注"not a verdict"。
- **性能（PyTorch 2.11.0+cu128 `torch.matmul` 8192³，3 warmup + 15 计时取中位，CUDA events，FP32 对照）**：同一机器锁定（冷启动正常引导，U 盘拔除，采用 00:30:10 稳定轮）vs 解锁（同引导 01:01:00）：FP16 44.13→80.95（**1.83×**）、BF16 45.12→80.36（**1.78×**）、TF32 22.48→40.06（**1.78×**）、FP32 对照 15.61→16.19（1.04×）；早期解锁簇（00:12/00:20/00:46）1.79×/1.73–1.74×/1.74–1.75×，对照平（+0.2–0.9%）；排除轮 00:45:17（后台 GPU 负载，对照 7.61）已披露并保留文件。
- **功耗/超频告诫（如实保留）**：MSI Afterburner 在跑；跑后 `nvidia-smi` 260 W（默认 240）；Afterburner 存档 profile `PowerLimit=108`/`CoreClkBoost=100000`/`MemClkBoost=800000`——各轮活动 profile 与锁定侧 PL/频率**未捕获（unverified）**，不声称出厂频率结果；FP32 对照为守护。
- **对齐 #234（同卡）**：#234（X99/Win10/v2.1.11）报 PyTorch 40→72（1.80×）与 CLPeak 峰值；本报告 44.13→80.95（1.83×）= #234 FP16 峰的 91.9%、解锁 PyTorch 值 +12.4%；工具不同非同类峰值比较。
- **本报告新增**：AM4/B550 + Win11 25H2 + 621.47 上 rc7（比 #234 新的栈）的 loader+ssdiag+跑分同引导三方配对、可复现 PyTorch 脚本与原始文件、FP32 对照 + 排除轮披露、以及一次**被容忍的 scrubber ETimeout** 出现在其余全绿 rc7 事务中的记录。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-589-body.md` | — | 正文全文（双语） |
| `loader-redacted.log` | 69,086 | 同引导 loader 日志脱敏版（664 行；行 25/651/652/659/660 设备路径/盘签名/分区 GUID） |
| `ssdiag-redacted.txt` | 56,472 | 同引导 ssdiag 脱敏版（716 行；DISK/PART 12–21 行与 PDI 行 130） |
| `inventory-redacted.txt` | 4,184 | 只读 inventory 脱敏版（77 行） |
| `compat-profile.json` | 14,497 | `collect_compat.py --redact-local` 生成（`nvuu-compat-profile/2`，94 字段） |
| `bench-tensor.py` | 2,020 | GEMM 基准脚本（跑后未改） |
| `unlocked-*.txt` ×7 | 648 | 解锁态 GEMM 原始结果（00:12:48/00:20:00/00:45:17†/00:46:53/00:57:27/00:57:51/01:01:00） |
| `stock-*.txt` ×2 | 648 | 锁定态 GEMM 原始结果（00:28:18 首轮 / 00:30:10 稳定基线） |

†00:45:17 为被排除轮（后台负载，FP32 对照 7.61），保留以供审计。

原始未脱敏文件（未发布）：`E:\loader.log` 69,228 B `FA59F851…1AA41D`；`ssdiag-latest.txt` 57,316 B `2A99BB20…96903`；`inventory-raw.txt` 5,012 B `DE28CAB1…5603439`（正文记录，报告者保留）。

## 限制条件

- 未测：Linux/`diag-unlock.py`、CLPeak、TPC/SM 解锁（未请求）、S3（刻意回避）、长时稳定性、活动 Afterburner profile 与锁定侧 PL/频率、VBIOS `.d5`/`.d6` 差异原因、无键/30 s 超时与 marker 自跑路径、显示端口/VRR 细节。
- 跑分为单机 n=1；绝对值受 PL/Afterburner 影响（见上告诫）；比率以 FP32 对照守护。
- 相关：D#234（同卡）、#494（2484）、#492（GA104 ssdiag 冻结，本报告用 fix 版）、#164/#384/#169（开放中的 GA104 议题）、#232（Dell OEM 16 GB 3070）。
