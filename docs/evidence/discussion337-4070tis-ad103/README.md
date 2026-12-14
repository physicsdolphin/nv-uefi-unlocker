# Discussion #337 — ASUS ProArt RTX 4070 Ti SUPER（AD103 `2705`）+ ReBAR 16G + Secure Boot ON

来源：[discussion #337](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/337)（2026-12-11 首发；2026-12-13 补身份/Secure Boot/GPU-Z/ssdiag；2026-12-14 补 EFI 侧 `loader.log` 与进入方式）
补充回复：[discussioncomment-20364900](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/337#discussioncomment-20364900)、[discussioncomment-20391587](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/337#discussioncomment-20391587)
原始附件：[LocalThumb](https://github.com/user-attachments/assets/96e1b5cb-8056-4a99-b7c0-362f5770612c) · [GPU-Z ReBAR](https://github.com/user-attachments/assets/bccafcb1-9c47-4017-8e94-e4831682f2ab) · [GPU-Z IDs](https://github.com/user-attachments/assets/59c3bec1-e376-4080-8a9c-9d50aea4cd5c) · [ssdiag-out.txt](https://github.com/user-attachments/files/36290567/ssdiag-out.txt) · [loader.log](https://github.com/user-attachments/files/36329169/loader.log)
归档日期：2026-12-14

## 为什么单独立档

- 这是一个 **ASUS ProArt RTX 4070 Ti SUPER**（不是首发正文早先写的 TUF；GPU-Z Subvendor=ASUS，具体型号按报告者补充为 ProArt）。
- **Secure Boot ON**：报告者用自签 CodeSigning 证书签名 `BOOTX64.EFI`，把 DER 证书 Append 进固件 **db**；不是 MOK/shim 路线。
- **ReBAR 是主板 BIOS 已开启的 Resizable BAR**（GPU-Z 显示 `Resizable BAR Enabled`、`BAR1 16384 MiB`），不是本项目的 BAR1 解锁；报告者明确说“已经工作多年，不需要改”。
- **同 boot ssdiag 0.8.24 读回 `VERDICT [ada]: UNLOCKED`**：PLM/SS0/SS1/READOUT_1/canary 全对，补上了首发时缺的系统侧证据。
- 性能侧还补了 **同机 STOCK 合成基线**；BF16/FP16/FP8 分别 1.85×/1.87×/1.75×，INT8 0.95×，FP32 1.00× 对照。
- **2026-12-14 起 EFI 侧闭环**：报告者补交同 boot `loader.log`（663 行），EFI 全链逐步读回 + 同 boot ssdiag = **完整 EFI+系统双证**，且是 **Secure Boot Route A 的首个双证点**。进入方式确认：老 U 盘 FAT32（B550 根口 `1022:149c` 锚定）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| OS | Windows 11 Pro 26H2，build `26300.10253` |
| CPU / 主板 | Ryzen 7 5700X3D；ASUS TUF GAMING B550M-PLUS（BIOS `3621`，2025-01-13） |
| RAM | 64 GB（2×32 GB DDR4-3600） |
| GPU | ASUS ProArt RTX 4070 Ti SUPER 16 GB，AD103 `10de:2705`，SUBSYS `1043:8954`，BDF `08:00.0`，Rev. A1 |
| VBIOS | `95.03.45.80.89` |
| 驱动 | `32.0.16.2147`（NVIDIA 621.47，2026-11-28），DCH / Win11 64；`EnableGpuFirmware` 未设 = LEGACY |
| 工具 | nv-uefi-unlocker **v2.2.1**；ssdiag **0.8.24** |
| 固件 | Secure Boot **ON**；ReBAR **ON**（GPU-Z 2.71.0） |
| 进入方式 | **老 U 盘 FAT32**（报告者 12-14 补充；B550 根口锚 `1022:149c`） |

## GPU-Z 读回

**ReBAR 页（GPU-Z 2.71.0）**：

- `Resizable BAR` = **Enabled**
- GPU Hardware Support = Yes
- Above 4G Decode enabled in BIOS = Yes
- Resizable BAR enabled in BIOS = Yes
- CSM disabled = Yes；Boot from GPT = Yes
- 64-Bit OS = Yes；Windows running in UEFI Mode = Yes
- Graphics Driver Support = Yes
- BAR0 **16 MB**；BAR1 **16384 MB**；BAR2 **32 MB**

**Graphics Card 页**：

- Name `NVIDIA GeForce RTX 4070 Ti SUPER`；GPU `AD103`，Revision `A1`
- BIOS `95.03.45.80.89`；Subvendor `ASUS`
- Device ID `10DE 2705 - 1043 8954`
- Driver `32.0.16.2147 (NVIDIA 621.47) DCH / Win11 64`
- Memory `16384 MB GDDR6X`，256-bit；Bus `PCIe x16 4.0 @ x16 1.1`（空闲）
- `Resizable BAR` = **Enabled**

## Secure Boot 路线（报告者自述命令）

报告者在回复中给出的步骤：

1. 生成自签代码签名证书：
   `New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=NVUU-SB" -KeyAlgorithm RSA -KeyLength 3072 -NotAfter (Get-Date).AddYears(10) -CertStoreLocation "Cert:\CurrentUser\My"`
2. `Export-Certificate -Cert $cert -FilePath .\NVUU-SB.cer -Type CERT`
3. 用该证书签名 U 盘上的 `H:\EFI\BOOT\BOOTX64.EFI`：
   `Set-AuthenticodeSignature -FilePath H:\EFI\BOOT\BOOTX64.EFI -Certificate $cert -HashAlgorithm SHA256`
4. 把 `NVUU-SB.cer` 复制到 U 盘根。
5. 进 BIOS：`Boot > Secure Boot > Key Management > DB Management > Append`，选择 `NVUU-SB.cer`，确认后 F10 保存退出。

**路线归类**：自签证书直接 Append 到 **db**（Route A），不是 MOK/shim（Route B）。ssdiag 平台行读回 `Secure Boot = ON`；报告未单独贴 `Confirm-SecureBootUEFI` 输出。

## ssdiag 0.8.24 读回

关键行（完整附件见下）：

```text
PLATFORM: Secure Boot                 = ON
config-space ReBAR (bus 8 dev 0 fn 0): cap @0x0bb0 - 3 resizable BAR(s)
  BAR0 supported [16M] current 16 MiB (size_idx 4)
  BAR1 supported [16G/8G/4G/2G/1G/512M/256M/128M/64M] current 16384 MiB (size_idx 14)
  BAR3 supported [32M] current 32 MiB (size_idx 5)
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffffff (OPEN)
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

其它读回：`PMC_BOOT_0=0x193000a1`、`WPR2_LO=0x1ffffe00`、`WPR2_HI=0`、`FUSE_VER_DECODE=0x1`；`HVCI=OFF`、vulnerable-driver blocklist `OFF`；GPU 处于 D0，根口 D0。`ssdiag` 在 Secure Boot ON 下经 `pmxdrv` transport 完成读回，文件末尾 `driver service removed (remove-when-done)`。`RTD3` 策略读回为 absent（驱动默认允许 runtime D3）；本机是桌面平台，不把 RTD3/电源事件当作实际回锁路径。

## EFI 侧 loader.log（2026-12-14 补，663 行，与 ssdiag 同 boot）

v2.2.1（built 2026-12-08），`\tx.ini`（152 B）在位并被采信、根目录无 legacy marker 文件（TX-ROOT-DIR 全清单佐证）；U 盘根同时有 `NVUU-SB.cer` 与 `v67-ad102-four-plm.bin`（64000 B）+ `scrubber_ad10x.bin`。关键行：

```text
[   3525ms] PHASE: ENUMERATE … [   3531ms] NVIDIA GPU? 0000:08:00.0 device 2705
[   7520ms] TX: BEGIN (phases: detach claim pre-flr scrub gfw layout fwsec booter verify selectors restore flr)
[  11573ms] FWSEC: WPR2 low=0x3ff6000 high=0x3ff6e00 expected_page=0x3ff600 end=0x3ff700000
[  11583ms] FWSEC: WPR2 verified
[  11602ms] TX: booter bundle ok (image 56832 sigs 768) ; booter sig fuse_ver=1 (payload_mode=true)
[  13092ms] TX: booter fired ; MAILBOX0=0x67b00001
[  13130ms] POST-BOOT: WPRCFG=0xfffff0ff FBPA=0xffffff0f WPR=0xffffffff   <- Ada 四写链回读
[  13159ms] SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[  13168ms] TX: stock signature restored
[  13187ms] PCIe FLR triggered → FLR: pci state restored (cmd=0x0003)
[  13673ms] POST-FLR: GFW halted the cores ; WPR2=0x1ffffe00/0x0 ; POST-FLR selectors: ss0=0x88888888 ss1=0x8
[  16626ms] NATIVE-GOP: verified GOP child (2560x1440) … [  17112ms] complete (display path verified)
[  18590ms] POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000
            WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
[  18687ms] FINAL: transaction complete, all DMA released, bridge BME restored
[  18728ms] HANDOFF-OUT: … ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[  23955ms] CHAIN-BOUNDARY: StartImage enter
```

EFI 链与同 boot ssdiag 互证：EFI 侧 `POST-GOP`/`HANDOFF-OUT` 的 PLM/SS/READOUT/canary 与系统侧 ssdiag 读回逐值一致。**结论升级：完整 EFI+系统双证，且是 Secure Boot Route A（db 自签）的首个双证点。**

报告者补充：**睡眠模式已关闭、未测**（"No suspend mode tested. I turn it off."）——S3/S4 风险项被用户侧主动排除。

## 性能

### 合成峰值（同机 STOCK / UNLOCKED，8192³ CUDA event matmul）

| 精度 | STOCK | UNLOCKED | 倍数 |
| --- | ---: | ---: | ---: |
| BF16 | 87.8 TFLOPS | 162.4 TFLOPS（峰值 169.4） | 1.85× |
| FP16 | 87.8 TFLOPS | 164.1 TFLOPS | 1.87× |
| FP8 | 175.7 TFLOPS | 307.5 TFLOPS | 1.75× |
| INT8 | 340.6 TOPS | 323.9 TOPS | 0.95× |
| FP32 | 32.1 TFLOPS | 32.1 TFLOPS | 1.00× |

BF16/FP32 比：STOCK 2.74× → UNLOCKED 5.05×（报告数字；复算 5.06×）。INT8 的 -4.9% 原样保留。

### 端到端出图（1344×768）

| 工作流 | Stock | Unlocked | 加速 |
| --- | ---: | ---: | ---: |
| Flux.1 Dev FP16/BF16 25 步，第 1 次 | 33.65 s | 22.91 s | 1.47× |
| Flux.1 Dev FP16/BF16 25 步，第 2 次 | 28.82 s | 19.55 s | 1.47× |
| Flux.1 Dev Lumiere FP8 25 步，第 1 次 | 28.65 s | 20.97 s | 1.37× |
| Flux.1 Dev Lumiere FP8 25 步，第 2 次 | 25.97 s | 15.92 s | 1.63× |
| Flux.1 Dev Turbo FP16 8 步，第 1 次 | 18.55 s | 11.52 s | 1.61× |
| Flux.1 Dev Turbo FP16 8 步，第 2 次 | 11.68 s | 8.77 s | 1.33× |
| Krea Editorial 8 步，第 1 次 | 12.33 s | 10.51 s | 1.17× |
| Krea Editorial 8 步，第 2 次 | 6.79 s | 5.87 s | 1.16× |

### LocalThumb 截图

`LocalThumb 1.5.8` 截图显示 `UNLOCKED` 标签和 BF16 162.4 / FP16 167 / FP8 310.9 / INT8 333.5 / FP32 32.1、BF16/FP32 5.06×（`Checked 14:47:26`）。这是应用层状态标签与一次重复测量，不是寄存器读回；与正文数字的差异属运行间波动。

## 限制

- 单机单卡，不构成 `2705` 全体结论。
- 桌面平台，RTD3/电源事件清除 canary 不作为本记录的风险项；S3/S4 与长时间 idle/长稳仍未测（报告者称 Windows 睡眠已关闭、未测）。
- 未提供 ACPI 表（DSDT/SSDT）；平台侧细节只能靠 GPU-Z 与 ssdiag 读回。
- 无显式 `Confirm-SecureBootUEFI` 命令输出；Secure Boot ON 来自 ssdiag 平台行与 BIOS 配置。
- 性能没有方差/重复统计；首次/第二次运行混有模型装载/缓存/换页差异。
- ReBAR 是 BIOS 平台配置（GPU-Z 读回），不是本项目的 BAR1 解锁；本记录不把它当作 BAR1 功能验证。

## 附件校验

附件已镜像到本目录；下载后可用 SHA-256 逐字节核对。

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.log` | 68297 | `28565646e96a19abd50359eaf8e241ebcf41263eed446b30bd8d891f51898adf` |
| `LocalThumb-1.5.8-unlocked.png` | 1173336 | `31f60526c01c8be3827cc2f157cd47daa18c6f412e16c02aa1c65c87a8fb70c4` |
| `gpu-z-rebar.gif` | 16810 | `6188bde7c630ebb9d9796d59247a476ee6fe792be76643f8f29b969f2c1f3203` |
| `gpu-z-info.gif` | 24913 | `7d9c678450fa6547472800d6c294bce15087c0340f93b1e1fe4fa0cb3d512b9b` |
| `ssdiag-out.txt` | 33830 | `b29f048fc34213808ed494e43525c0503b9edc2478b65e86cc56759bc3b53413` |
