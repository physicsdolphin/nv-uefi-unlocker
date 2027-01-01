### 工具版本 / Tool version

v2.3.0-rc7（官方 release zip，未改源码）｜zip SHA-256 679641CC7588193A4F94A2CD80376BA98EB647175A001BBF61603A84E44ECC5F｜BOOTX64.EFI SHA-256 C1530CE3368BF8EAEED102B04A52AE08F01097D2F79943904AD3BBEED1AF3F47｜v67-tu10x-four-plm.bin SHA-256 91065D9543D3F35B41A9DFEF78ED6AFCF7599D2C0AA19BFD2FEB9AEDB388B123｜ssdiag-x86_64-windows-0.9.14-fix492-522.exe SHA-256 C368C9840C3EFBD0934DED741851D37B3221C35286FAF144B02CA2BFDF10FB30

### GPU 与平台 / GPU and platform

结果先说：官方 v2.3.0-rc7，tx.ini 里只加了一行 tpc_unlock = all-off，F11 从 U 盘一次性启动，第一次就成功。TPC 34→36、SM 68→72，同一次启动的 ssdiag 读回是 UNLOCKED。

GPU：RTX 2080 Ti 11GB，10de:1e07，SUBSYS 1B4C:A018，VBIOS 90.02.17.40.15（原厂，没改卡也没刷 VBIOS），11264 MiB，BDF 01:00.0。
主板：MSI Z790MPOWER（MS-7E01），BIOS P.60（2024-09-26）。
CPU：Genuine Intel(R) 0000（ES，24C/24T）。内存 48GB（2×24GB 7200）。
系统/驱动：Windows 11 26H2 26300.10253；NVIDIA 610.88（32.0.16.1088），GSP 模式，GSP 固件 610.57.01（EnableGpuFirmware=1）。
显示：单卡接显示器，同时有 Intel UHD 核显（8086:a788）。
启动/安全：UEFI，Secure Boot OFF（解锁前是开的，在 BIOS 里关掉了）；CSM 没单独记；VBS 在跑 / HVCI 关；SDEV 表 absent；EnableRuntimePowerManagement 没设（默认允许 runtime D3）。
ReBAR：没开，BAR1 256 MiB，can_rebar=no；平台桥 00:01.0 的 prefetchable 窗口 0x6000000000-0x60120fffff，约 289 MiB，ssdiag 报 PLATFORM-FIT ceiling 256 MiB，needs_rebar=yes 目标 14/8=16 GiB。
功耗墙（nvidia-smi，没动过）：默认/当前 400W，最大 450W，最小 100W。
PCIe：Gen3 x16。

ssdiag --inventory 的几行：
GPU 1 PCI: 10de:1e07 SUBSYS A0181B4C BDF 01:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.02.17.40.15 (nvapi)
GPU 1 driver: 32.0.16.1088 (610.88), dated 7-22-2026; EnableGpuFirmware = 1 (GSP firmware mode)
（磁盘和分区 GUID 这里省略了）

### 操作过程 / Procedure

1. 制盘：官方 release 的 make-usbroot.ps1 -Family tu10x -NoInstallPrompt -NoMarkerPrompt -ChainTarget windows。出来 12 个文件、约 29.9MB（EFI/BOOT/BOOTX64.EFI、booter_load_tu10x.bin、gsp_boot_desc_tu10x.bin、gsp_boot_tu10x.bin、fwimage_tu10x.bin、fwsignature_tu10x.bin、sec2_bl_tu10x.bin、v67-tu10x-four-plm.bin、v67-cmp40hx-gen3.bin、tx.ini、gsp-gate.txt、nvuu-stick.json）。tx.ini 里脚本写了 chain_target = \EFI\Microsoft\Boot\bootmgfw.efi，我又加了一行 tpc_unlock = all-off；没写 armed marker（保留 30 秒确认），没加 gpc_unlock、rebar 这些。
2. 开 GSP：管理员跑官方 tools/windows/enable-turing-unlock.ps1，显示 [+] 0000 NVIDIA GeForce RTX 2080 Ti : EnableGpuFirmware -> 1。然后完整重启。重启后 nvidia-smi -q 里 GSP Firmware Version 是 610.57.01。
3. BIOS 关 Secure Boot，保存重启。
4. 开机 F11 一次性启动菜单，选 UEFI: NVUEFI（FAT32 U 盘，卷标 NVUEFI），30 秒确认屏按了回车。
5. 跑完自动链回 \EFI\Microsoft\Boot\bootmgfw.efi，进 Windows。一次就成功了，中间没有报错，也没重试。
6. 进系统后管理员跑 ssdiag --select 1E07 验收。VBIOS、驱动、频率、功耗、风扇都没动。

过程中碰到的几个坑，记一下：
- Turing 最好先把 GSP 开了（enable-turing-unlock.ps1 + 完整重启，别用休眠恢复），我这次没试 LEGACY。
- Secure Boot 开着的时候 loader 不会执行，U 盘里也不会有 loader.log，就是启动菜单闪一下又回来。
- tx.ini 只加 tpc_unlock = all-off 就行；不要用 all-off-def。
- 动手前先只读跑一下 ssdiag --select 1E07 看 TPC 矩阵。我这张只有 GPC0.TPC0 和 GPC1.TPC0 两个健康 [OFF]，0 个 DEF，所以能到 72SM。同型号有 1 OFF + 1 DEF 的（70SM），也有 2 个 DEF 的（68SM），得看自己卡的读回，别按型号猜。
- 火绒会拦 ssdiag 的 pmxdrv（StartService failed: win32 1450），给火绒里 pmxdrv 的 SHA-1 9e5fcaea33c9a181c56f7d0e4d9c42f8edead252 加个信任例外就好了。EFI 解锁本身不经过火绒。
- 用 PowerShell 7 跑 make-usbroot.ps1 时 Get-FileHash 认不出来，是 5.1 子进程继承了 PS7 的 PSModulePath，把子进程 PSModulePath 清回系统默认就行了，脚本没动。
- 别用 S3 睡眠（和 TPC 改动不兼容），用 S4 或冷启。状态是易失的，重启/断电就没了，每次开机要重走一次 U 盘，F11 一次性启动就行，不要改默认启动顺序。遇到黑屏/STOP 就断电 5 秒以上、拔 U 盘、正常启动，同一次开机里不要重试。
- ReBAR 不是必需项。这块板子窗口只有 256MB，ssdiag 里 [FAIL] ReBAR 是正常的。输出里大片 0xbadf5040 [PRIV_VIOLATION] 是 Turing 读 Ampere/Ada 地址的跨代结果，XP3G_PLM0 的 0xbadf1100 [UNREADABLE] 也一样，不用管。
- 功耗墙没改，nvidia-smi 里是 400W 默认 / 450W 最大。

### EFI 执行结果 / EFI execution result

loader.log 的关键行（完整文件 71,162 B，留在本机没上传）：

```text
POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 (Turing 0x4096xx block)
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x00000080) READOUT_0 0x409660=0x000002f3->0x000003c0
TPC-EDIT: PLAN auto=all-off ... resolved_unlock=[0x1,0x1,0x0,0x0,0x0,0x0,0x0] ... changed=true
TPC-EDIT: GPC-UNLOCK requested=[false,...] all_off=false resolved=[false,...]
TPC-EDIT: STATUS before=[0x1,0x1,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] active_tpcs=34->36 active_sms=68->72 STAT_GPC before=0x0 after=0x0 PTOP_FS before=0x9 after=0x8
TPC-EDIT: DEFECTIVE before=[0x0,...] after=[0x0,...] DISABLE_CP before=[0x0,...] after=[0x0,...]
TPC-EDIT: SHADOWS restored=8 failed=0 non_overridable_dropped=2 ... EN_SW 0x0 -> 0x1 DSOV=0xbadf5040 (forced=true) ...
TPC-EDIT: RESULT OK - active TPC 34 -> 36, SM 68 -> 72; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
TPC-EDIT: GATE_KEEP_OPEN FEAT_PLM addr=0x00409650 value=0xffffffff open_bit=true
CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact(0x0164c0de/0x0165cafe)
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ... canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true ...
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
CHAIN-BOUNDARY: StartImage enter ...
```

解锁前用同一个只读 ssdiag 看过：active_tpcs=34 active_sms=68，只有 GPC0.TPC0 和 GPC1.TPC0 是 [OFF]，其余 34 格 [ ON]，cuts: 2 fuse/OFF, 0 RECONF, 0 protected defect DEF，STATUS_OPT_GPC=0x00000000（6/6 GPC），FEAT_PLM=0xffffff8f，SS0=0x00000110 SS1=0x00000001 READOUT=0x00400080，VERDICT [turing]: NOT_UNLOCKED。

### 系统内验证 / In-OS verification

Windows 正常进系统，显示正常，设备管理器没有 Code 12/43；nvidia-smi 正常，GSP 610.57.01。
同一次启动里管理员跑了 ssdiag --select 1E07（exit 0），关键行：

```text
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000
[PASS] PLM gates (7/8 OPEN, 1 UNREADABLE, 0 CLOSED): ... XP3G_PLM0=0xbadf1100 [UNREADABLE:UNDECODED] ...
[PASS] TPC reverse shadow: active_tpcs=36 active_sms=72 (EN_SW_OVERRIDE=0x00000001; TU102 full-die baseline 72 SM)
GPC0..GPC5 都是 6 TPC / 12 SM，全 [ ON]
total: 36/36 TPC active = 72/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
QUADRO 0x00409654=0x03900888 ... READOUT_0 0x00409660=0x000003c0 ... (QUADRO)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
[FAIL] ReBAR: BAR1 base=0x6000000000 aperture=256 MiB live_idx=8 ...
```

[FAIL] ReBAR 是因为没启用 ReBAR、BAR1 还是 256 MiB，正常。结果就是 34→36 TPC / 68→72 SM（4608 CUDA），SS0/SS1 解锁，Quadro 也出来了。

### 原始证据 / Raw evidence

完整原始文件都留在本机，没有上传；关键的读回和日志行贴在上面两栏。

- loader.log 是 U 盘根目录的 EFI 原始日志，71,162 B；GUID/sig 相关字段已经替换成 <redacted>/<GUID>，其余原样，脱敏版 70,788 B。
- ssdiag 解锁后输出 833 行（--select 1E07，NO_COLOR=1，exit 0）；解锁前基线 838 行。分区 GUID 已脱敏。
- ssdiag 临时加载的 pmxdrv 服务退出时已清理：driver service removed (remove-when-done)。
- 文件哈希放在工具版本栏里了。

### 性能对比 / Performance comparison

没验证。这次没有锁定态的同机基线，没跑 GEMM 或应用 benchmark，也没记时钟/功耗/温度。同型号别人测的（#125，Gigabyte 11GB，300W，GSP）：FP16（FP32 累加）持续 58.70 → 94.97 TFLOPS（+62%），只当参考，不是本次数据。

### 限制条件与相关记录 / Limitations and related reports

只跑了单卡一次冷启动，S3/S4、长测、多次冷启没测；性能没测；ReBAR 没开（256 MiB）；没测 LEGACY（按建议先开了 GSP 再解锁）。XP3G_PLM0 在 OS 侧读回是 0xbadf1100 [UNREADABLE:UNDECODED]，EFI 侧是 open，按已知形态记录。

相关的：#558（双机 2080 Ti：MSI Z690 11GB rc6 Legacy 72SM；X299 22GB 70SM）、#362（Gigabyte 11GB，rc5，LEGACY 610.88，同样缺 GPC0.TPC0 + GPC1.TPC0 → 72SM）、#363（1 OFF + 1 DEF → 70SM）、#474（MSI Duke OC 11GB → 70SM）、#125（SS A/B）、D#428（22GB 改卡 rc6 → 72SM + ReBAR 16 GiB）。

这张卡/这套平台之前没有记录：SUBSYS 1B4C:A018、VBIOS 90.02.17.40.15（400W 默认 / 450W 上限）、MSI Z790MPOWER（MS-7E01）配 ES CPU、v2.3.0-rc7 + GSP 610.57.01、同次启动 ssdiag 0.9.14 读到 UNLOCKED（36/36 TPC、72/72 SM、cuts 0）。在仓库里搜过 A0181B4C 和 Z790MPOWER，都是 0 条；2080 Ti 的 issue 一共 28 条，没有同 SUBSYS 或同主板。
