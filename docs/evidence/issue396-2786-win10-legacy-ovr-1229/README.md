# Issue #396 — RTX 4070（AD104 `10de:2786`）Win10 22H2 + Legacy：rc6 默认六写载荷 + ssdiag 0.9.13 OVR 23→24 TPC / 46→48 SM；火绒拦截 1450 根因（2026-12-29）

来源：[Issue #396](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/396)（报告者 `leoncjgjk`，2026-12-29T12:46:51Z 提交；归档日期 2026-12-30）
报告者完整日志 gist：<https://gist.github.com/leoncjgjk/183f6ffb0567f95738965db3f1f71d18>

## 结论先行

- **ASUS RTX 4070 12GB（AD104 `10de:2786`，SUBSYS `180010DE`，BDF `10:00.0`，VBIOS `95.04.3e.40.43`，12282 MiB）** 在 **ASUS PRIME X570-P（BIOS 5031，2025-01-13）+ Ryzen 7 5700X + 32 GB（4×8 GB @3800 MT/s）**、**Windows 10 22H2 `19045.6937` + NVIDIA `617.42` Legacy**（`EnableGpuFirmware` 未设、`EnableRuntimePowerManagement` 缺失=运行期 D3 允许）、Secure Boot off、纯 UEFI、ReBAR 16 GiB 上：
  - **v2.3.0-rc6 官方 build**（`built Tue 2026-12-29 19:08:06 +08:00`；`BOOTX64.EFI.2.3.0-rc6` SHA-256 `2fae1de296e2893abf3449875ff8a752cf6bb6e105afe693b906d12f354a67af`；release zip SHA-256 `d5791793de5dd36eee5cfc8e539c4330c2cea7a3aad8136addcc870b05dabb7c`）经 **rEFInd 默认项 → 独立 480 MiB FAT32 分区 `NVUNLOCK`（disk 0 part 4）→ `\EFI\NVUNLOCK\BOOTX64.EFI`** 一次性进入，`chain-target.txt` 指回 `\EFI\Microsoft\Boot\bootmgfw-orig.efi`；无 `tx.ini`，保留 legacy 标记 `i_know_what_i_am_doing.txt = 0`（0 s 自动运行，任意键中止）。未写系统 ESP、未改 BootOrder。
  - 默认 **`v67-ad102-four-plm.bin`**（`assets.exe generate-ad102`，falcgen `--gate ss` 六写；SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`，`fnv1a32=0x88990799`）在 loader 中通过金标 parity；`-UtilsSource local`（badge 模式）从本机 DriverStore `617.42` GSP ELF 取 `fwimage_ad102.bin`（26,992,640 B，SHA-256 `37390aee…`）与 `fwsignature_ad102.bin`（`2c134a01…`），`fw_source.driver = 09/30/2026, 32.0.16.1742, route = badge`；与钉版 610.43.03 的 18,227,200 B 不同（**非钉金标固件组合**）。`booter_load_ad102.bin` `6ee05b20…`、`gsp_boot_ad102.bin` `45d6335a…`、`gsp_boot_desc_ad102.bin` `83f8f3f1…`、`scrubber_ad10x.bin` `1cfc7813…` 与旧盘逐字节一致。
  - EFI 事务全绿：`fb_mib=0x2ffa`（12282 MiB），`WPR2 low=0x2ff8000 high=0x2ff8e00` verified；`POST-BOOT: FEAT_PLM=0xffffffff`、`SEC2 MAILBOX0=0x67b00001`、`Ada gates FEAT_PLM=0xffffffff XVE_PLM(0x88ff4)=0xffffffff RECONFIG_PLM(0x8200d8)=0xffffffff`；`SS0/SS1=0x88888888/0x8`；`QUADRO 0x823808=0x03900888 (was 0x00100382) READOUT_0 0x823814=0x00000233->0x00000300`；`PCIe FLR triggered` → `POST-FLR selectors ... verified` → `POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`；`CANARY-SET ... intact`；`CHAIN-BOUNDARY: StartImage enter` 进 Windows。
  - 系统内 **`ssdiag 0.9.13`**（SHA-256 `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea`）**只读基线**：`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact + SS live`、`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`、`QUADRO 0x03900888 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] READOUT_0=0x00000300`、`[PASS] ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14`、`TPC die: AD104 (PMC_BOOT_0=0x194000a1)`、**23/30 TPC = 46/60 SM**；`GPC0.TPC0` 为唯一 plain `[REC]`，`GPC1` 整组 `OPT_GPC_DISABLE=0x2` 禁用且含 1 DEF，1 个受保护 DEF，5 TPC 在被禁 GPC 行；`cuts: 0 fuse/OFF, 1 RECONF, 1 DEF`。
  - **一次 `--ovr-race --sync-wpr --select 10de:2786` 成功**（Legacy 默认锚点 `0x1fa818`，`--drop-ms 90`、`--restore-ms 1`）：PnP live `status=0x0180200a problem=0`；先 `pnputil /disable-device`（`problem=22`）在 stock `OVR=0` 下触发；Phase 1 `GPC0 OVR←1 readback=1/STATUS=0`；`WPR sync(0x1fa818) 0x08000000→0x08000800`（`+351.010 ms`），`T_gsp DETECTED`；Phase 2 drop `T_gsp+90.002 ms`（`OVR=0/STATUS=1`）；`WPR1 LOCK DETECTED`（`+463.510 ms`，**drop→lock margin 22.500 ms**；`WPR1_LO 0x1ffffe00→0x03f34000`）；Phase 3 restore `WPR1-lock+1.002 ms`（`OVR=1/STATUS=0`）；`final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 OK`；after PnP `problem=0`；`RESULT=RACE-OK`。
  - **OVR 后只读复验**：`RECONF=[0x00000001,0,0,0,0]`、`OVR=[0x00000001,0,0,0,0]`、`GPC0` 6 TPC/12 SM、**24/30 TPC = 48/60 SM（6144 CUDA，stock 5888）**；`cuts: 0 fuse/OFF, 0 RECONF, 1 DEF`、5 TPC in GPC-disabled rows；`VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live`。驱动接受：`Get-PnpDevice` Status=OK / `CM_PROB_NONE`；`nvidia-smi` 正常（617.42，12282 MiB）；race 后 System 日志无 4101（TDR）/ `nvlddmkm` / Kernel-PnP 错误。
- **可复现的 1450 根因（对 #388/#83 家族有价值）**：本机火绒 6.0.13.5 的「系统防护 → 漏洞驱动拦截」每次阻止 `ssdiag-pmxdrv-<pid>.sys` 加载，使得每次 `ssdiag` 都以 `StartService failed: win32 1450` 退出（连试 2 次 1450）。把 exe/文件夹加入火绒信任区**不够**（拦的是漏洞驱动，不是文件扫描）；在火绒「漏洞驱动拦截 → 例外驱动 → 添加例外驱动 → SHA1」填入 **`9e5fcaea33c9a181c56f7d0e4d9c42f8edead252`**（对应 SHA-256 `b1a8ee1222eea5f199028d90b9b77c2acf46d6d84a9e125403b2888c6f681c72`，即 #388 中作者给出的 pmxdrv 哈希，0.9.13 相同）后，火绒保持开启，`ssdiag --select 10de:2786` 正常完成并输出 `VERDICT [ada]: UNLOCKED`（exit 0）。
- **边界**：无性能 A/B（只确认 46→48 SM 与驱动无异常）；无长稳/游戏/S3/S4；仅完成 1 次冷启闭环；RTD3 键缺失（运行期 D3 允许）；badge `fwimage_ad102.bin` 非钉金标 610.43.03，需严格对照时应用 `-UtilsSource arch/run` 重建复测；本档系统为 Win10 22H2 + rEFInd 内置 FAT32 分区 + 0 s marker 形态（非默认 U 盘）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `leoncjgjk` |
| Issue | [#396](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/396)（open） |
| GPU | ASUS RTX 4070 12GB，AD104 `10de:2786`，SUBSYS `180010DE`，BDF `10:00.0`，VBIOS `95.04.3e.40.43`（原厂未刷），12282 MiB，`PMC_BOOT_0=0x194000a1` |
| 平台 | ASUSTeK PRIME X570-P（BIOS 5031，2025-01-13）+ AMD Ryzen 7 5700X（8C/16T）+ 32 GB（4×8 GB @3800 MT/s） |
| OS / 驱动 | Windows 10 22H2 `19045.6937` + NVIDIA `32.0.16.1742`（617.42，2026-09-30）LEGACY（`EnableGpuFirmware` unset）；Secure Boot OFF、纯 UEFI（未检出 CSM）、HVCI runtime clear、VBS unverified、Secure Launch not provisioned；`EnableRuntimePowerManagement` 缺失（运行期 D3 允许） |
| 显示 | 单卡单显（输出在 4070）；另装 Parsec Virtual Display Driver |
| 工具 / 载荷 | 官方 `v2.3.0-rc6`（TX build，`BOOTX64.EFI.2.3.0-rc6` `2fae1de…`；release zip `d5791793…`）；`ssdiag 0.9.13` `12ba7dac…`；payload `v67-ad102-four-plm.bin` `4964b490…`/`fnv1a32=0x88990799`（rc6 默认六写）；`-UtilsSource local`（badge，617.42 DriverStore） |
| 入口 | rEFInd（ESP `\EFI\refind\refind_x64.efi` 复制为 `\EFI\Microsoft\Boot\bootmgfw.efi`）默认项 `Unlock GPU + Windows`（timeout 3）→ 独立 480 MiB FAT32 分区 `NVUNLOCK`（disk 0 part 4）→ `\EFI\NVUNLOCK\BOOTX64.EFI` → 链回 `\EFI\Microsoft\Boot\bootmgfw-orig.efi`；legacy marker `i_know_what_i_am_doing.txt=0`、`chain-target.txt`，无 `tx.ini` |
| 自动化 | 任务计划在系统启动后 20 s 以 SYSTEM 运行 `--ovr-race` 命令（每启动一次性去重；本次只验证手动调用） |

## EFI 执行记录（`loader-rc6.log` 关键行）

- 版本/入口：`nv-uefi-unlocker v2.3.0-rc6 (built Tue 2026-12-29 19:08:06 +08:00)`；`CONFIRM: armed mode ... 0s countdown auto-runs`；`TX-ROOT-DIR: i_know_what_i_am_doing.txt size=1`。
- 布局/固件：`fb_mib=0x00002ffa vga=0x00000001 mmu_plm=0x0045cb8f ...`；`FWSEC: WPR2 low=0x2ff8000 high=0x2ff8e00 expected_page=0x2ff800 end=0x2ff900000`；`FWSEC: WPR2 verified`。
- 载荷/自检：`TX: V67 present ... payload 64000 bytes fnv1a32=0x88990799`；`payload fnv1a32=0x88990799 matches the pinned image (ad102)`；`POST-BOOT: SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x2ff8e00`；`WPRCFG=0x4cb8f FBPA=0xffffff0f WPR=0x4cb8f`（Ada default）。
- 选择器/FLR/交棒：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0`（stock selectors）→ `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x00100382) READOUT_0 0x00000233->0x00000300`；`PCIe FLR triggered`；`POST-FLR selectors: ss0=0x88888888 ss1=0x8`；`POST-FLR: verified (selectors survive AON)`；`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)`；`POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x0 feat_plm=0xffffffff ... canary=intact ... dstate=D0`；`CHAIN-BOUNDARY: StartImage enter`。

## 系统内验证（`ssdiag 0.9.13`，同 boot）

- 基线（附 `ssdiag-before-race.txt`，670 行）：`VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live`、`QUADRO 0x03900888`/`READOUT_0 0x00000300`、`[PASS] ReBAR ... 16384 MiB`、`TPC die: AD104 (PMC_BOOT_0=0x194000a1 die=0x194; 5 GPC × 6 TPC × 2 SM = 30 TPC / 60 SM)`；`RECONF=[1,0,0,0,0] OVR=[0,0,0,0,0]`；`GPC0 [REC] [ON]×5`（5 TPC / 10 SM）；`OPT_GPC_DISABLE=0x2`、1 DEF、5 TPC 在被禁 GPC 行；**23/30 TPC = 46/60 SM**、`GR_UNIT_TPC sum=23`、`STATUS_OPT_TPC_GPC active=23/30 (MATCH)`。
- OVR（附 `ovr-race-win10-legacy.txt`，40 行）：见上；关键 `drop→lock margin 22.500 ms`、`RESULT=RACE-OK`、after PnP `problem=0`。
- 后态（附 `ssdiag-after-race.txt`，669 行）：`RECONF=[1,0,0,0,0] OVR=[1,0,0,0,0]`；`GPC0 [ON]×6`（6 TPC / 12 SM）；**24/30 TPC = 48/60 SM**；`cuts: 0 fuse/OFF, 0 RECONF, 1 DEF, 5 TPC in GPC-disabled rows`；`GR_UNIT_TPC sum=24`、`STATUS_OPT_TPC_GPC active=24/30 (MATCH)`；`VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live`。
- NVIDIA Inspector 截图（评论附件，`nvidia-inspector-post-race.png`）：RTX 4070，AD104-A Rev A1，VBIOS `95.04.3E.40.43`，`10DE 2786`，ROPs 64，**6144 cc / 48 rt / 48 tm**（48 SM，解锁后），12282 MB GDDR6X，192-bit 558.9 GB/s，驱动 617.42，49.4 °C / 25.89 W / 0.910 V，P0。

## 1450 根因记录（火绒漏洞驱动拦截）

- 现象：`ssdiag` 每次 `StartService failed: win32 1450`；初看与 #388/#83 的瞬时 1450 相同（连试 2 次 1450）。
- 火绒 6.0.13.5 安全日志：`系统防护 | 漏洞驱动拦截 | ssdiag-pmxdrv-<pid>.sys尝试加载，已阻止`（每次 PID 不同，文件内容相同）。
- 无效处置：把 `ssdiag-x86_64-windows-0.9.13.exe`/目录加入火绒**信任区**（“病毒查杀与病毒防护的扫描功能将跳过”）——拦的是“漏洞驱动拦截”，与文件扫描无关。
- 有效处置：火绒「漏洞驱动拦截 → 例外驱动 → 添加例外驱动」按 **SHA1** 加入 `9e5fcaea33c9a181c56f7d0e4d9c42f8edead252`（SHA-256 `b1a8ee1222eea5f199028d90b9b77c2acf46d6d84a9e125403b2888c6f681c72`，0.9.13 与 #388 的 pmxdrv 相同）。加完例外后火绒保持开启，`ssdiag --select 10de:2786` 正常输出 `VERDICT [ada]: UNLOCKED`（exit 0）。
- 建议：对 1450 报告先查安全软件拦截日志/例外驱动；再按 #388 的 `sc query SSDIAG_PMXDRV`、`%TEMP%\ssdiag-pmxdrv-*.sys`、CodeIntegrity/Defender 事件顺序排查，不要默认当瞬时资源问题。

## 判读与限制

1. **首个 rc6 默认六写 payload + ssdiag 0.9.13 的 AD104 `2786` Windows/LEGACY 完整闭环**：发布说明中该 SKU 此前只有 Linux 46→48 SM 先例（#237 评论 8157925166）；本例补齐同 boot 前/后 ssdiag、race 全文、完整 loader.log 与 GPU-Z/Inspector 读数。
2. **OVR 仅回收 plain RECONF**：本卡唯一可回收位是 `GPC0.TPC0`；`GPC1` 整组 `OPT_GPC_DISABLE=0x2` 禁用 + 1 DEF、另一 DEF、其余 5 TPC 在被禁 GPC 行均不可由 OVR 回收，符合文档边界。
3. **固件来源非默认**：`-UtilsSource local` badge 模式使用本机 617.42 DriverStore 的 GSP ELF，`fwimage_ad102.bin` 26,992,640 B 与钉金标 610.43.03 的 18,227,200 B 不同；booter/gsp/scrubber 与旧盘逐字节一致。该组合通过本次实测，但不能当作钉金标固件组合的验证；严格复测应 `-UtilsSource arch/run` 重建。
4. **入口与持久性**：rEFInd 默认项自动进内置 FAT32 分区（`NVUNLOCK`，480 MiB）+ legacy `i_know_what_i_am_doing.txt=0` 0 s 自动运行；未写系统 ESP、未改 BootOrder；任务计划自动重跑 `--ovr-race`，但本报告只验证 1 次冷启闭环 + 手动 race。
5. **未测**：性能 A/B、长时间游戏/推理压力、S3/S4、多次冷启稳定性；RTD3 键缺失（运行期 D3 允许），后续回锁需按 FAQ `#relock-winrtd3` 处理。
6. **脱敏/原始性**：gist 文件与附件为报告者公开原始字节；`loader-rc6.log`、`ssdiag` 含磁盘/分区 GUID 与 PnP 实例路径（均已在公开 gist/issue 中），未额外改动。评论区 NVIDIA Inspector 截图为 PNG。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`loader-rc6.log`](loader-rc6.log) | 报告者 gist 的完整 v2.3.0-rc6 `loader.log`（727 个换行，另有 3 处 `` 进度分隔） | 76757 | `6836ab6263796143430bfd6d8ceb025ca7c0eb95d36575e0e7ed07a52211f2ac` |
| [`ovr-race-win10-legacy.txt`](ovr-race-win10-legacy.txt) | `ssdiag --ovr-race --sync-wpr --select 10de:2786` 完整输出（40 行） | 3126 | `314094b67cb0ab95a8cf2b8fd0acf71a5dc639834d117e9ef09236c756569da6` |
| [`ssdiag-before-race.txt`](ssdiag-before-race.txt) | 开核前 `ssdiag 0.9.13 --select 10de:2786` 完整输出（670 行） | 49545 | `db7b89468b7d5b800b859088fb81b3998f6738b10b002c54995e8679f8a49390` |
| [`ssdiag-after-race.txt`](ssdiag-after-race.txt) | 开核后 `ssdiag 0.9.13 --select 10de:2786` 完整输出（669 行） | 49254 | `b6485a5bd9e1130bf4631dfb5564bd5934369080a05fe5040fd90740518936f6` |
| [`nvidia-inspector-post-race.png`](nvidia-inspector-post-race.png) | 评论附件：NVIDIA Inspector 1.9.8.7（6144 cc / 48 rt / 48 tm） | 52921 | `bfd31798d58ca27b13b62bd871e3eb1f05a486b182a28fa282de4577179bfb1c` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上五文件 SHA-256 清单 | — | — |

原始附件/gist 链接：<https://gist.github.com/leoncjgjk/183f6ffb0567f95738965db3f1f71d18>；评论截图 `https://github.com/user-attachments/assets/97850a38-181b-4000-bd6e-2e2d5cc22600`。

## 关联

- 同一 `2786` 的既有记录：#305、#334、#339、#279、Linux CachyOS #237 评论 8157925166
- `ssdiag` 1450 家族：#388、#83；pmxdrv SHA-256 见 #388
- 同周 AD103/AD104 OVR 数据点：#390（2705）、#391（2805 Linux）、#401（2805 Win11 SB ON）
- FAQ：`#quant`（量化负载 0%）、`#relock-winrtd3`（RTD3）
