# Issue #407 — RTX 4080 16 GB（AD103 `2704`）/ ASRock B650 / Win11 26H2：Secure Boot ON（shim 16.1）+ OVR `GPC0.TPC0` 76→78 SM；shim 16 native-GOP 与双屏 GOP 发现

来源：[Issue #407](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/407)（报告者 `Parideboy`，2026-12-29T16:36:18Z 提交；归档日期 2026-12-30）
配套 PR：[#408](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/408)（`fix(gop): support shim >= 16 Secure Boot and multi-display target cards`，截至 2026-12-30 为 OPEN / CHANGES_REQUESTED）

## 结论先行

- 报告者在 **RTX 4080 16 GB（AD103 `10de:2704`，SUBSYS `F2961569`，BDF `01:00.0`，VBIOS `95.03.2b.00.74`）** + ASRock B650 / Ryzen 7 9800X3D / Windows 11 26H2 `26300.10253` / 驱动 621.47 LEGACY 上，用 **本地 fork 构建**（`Parideboy/nv-uefi-unlocker@f4d3b07`，基于 upstream main `3a2144d`）完成 **Secure Boot ON（Debian shim 16.1 + MOK hash）** 的解锁与同 boot OVR-race：
  - EFI SS + Quadro 解锁存活进 Windows：`VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live - no reset`、`FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x0`、`QUADRO 0x823808=0x03900888`（原 `0x01000281`）；
  - `ssdiag 0.9.13 --ovr-race --sync-wpr --select 2704` 回收 `GPC0.TPC0` plain `[REC]`：**76 → 78 SM / 9,984 shaders**（`RESULT=RACE-OK`、PnP `status=0x0180200a problem=0`、`GPC1.TPC1 [DEF]` 保留）；
  - **未有性能 A/B、恢复后计算正确性/负载稳定性、S3/S4、Quadro 功能 A/B 或长稳验证**（报告者明确标注）。
- **shim 16.1 Secure Boot 发现（实机验证的修复）**：Debian shim 16.1 通过 `SHIM_IMAGE_LOADER` 接管 `gBS->LoadImage`/`StartImage`，只在 EFI application 入口返回时卸载并释放镜像；默认 native-GOP 路径新加载 GOP **driver** 会把 Driver Binding 留在已释放内存。修复改为**重绑固件 POST 时已驻留的 option-ROM GOP driver**（仅对目标卡唯一匹配；本机 `binding Supported=SUCCESS` → `binding Start=SUCCESS` → `console rebound` → `complete (display path verified)`）。PR #408 还检测 shim hook 并在不匹配/有歧义时拒绝。
- **AD103 双显示器 GOP 发现**：两块显示器接 4080、无 iGPU 输出时，卡 UEFI GOP（`version=0x7000b`）只暴露 **1 个 child handle**（`2560x1440`, `edid=yes(384B)`）；`binding Start=SUCCESS` 后 `Mode->Info`/EDID 已填充，但 `FrameBufferBase`/`FrameBufferSize` 在 `ConnectController` 之前未置位（或 `BltOnly=false` 空 fb），使 `lit` 判据在 3 次探针（~500 ms 等待）均为 false；PR #408 增加 EDID fallback 与探针日志。
- **证据边界**：无原始附件；`loader.log`（76,555 B）未附，issue 内联 13 行关键脱敏摘录与 `ssdiag`/`ovr-race` 全文。报告者是本地 fork 构建，不是未修改的官方 release 二进制；PR #408 尚在 review（CHANGES_REQUESTED）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Parideboy` |
| Issue | [#407](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/407)（2026-12-29，open；self-comment 指向 PR #408） |
| GPU | NVIDIA GeForce RTX 4080，AD103 `10de:2704`，SUBSYS `F2961569`，`PMC_BOOT_0=0x193000a1`，REV A1，BDF `01:00.0` |
| VBIOS | `95.03.2b.00.74`（nvapi） |
| CPU / 主板 / BIOS | AMD Ryzen 7 9800X3D（8C/16T）/ ASRock B650 PG Lightning / BIOS `4.43`（2026-06-24） |
| RAM | 32,374 MiB（2×16 GiB Patriot 6000 C36 @ 6000 MT/s） |
| OS / 驱动 | Windows 11 26H2 build `26300.10253`；NVIDIA `32.0.16.2147`（621.47，2026-11-28），`EnableGpuFirmware` unset（LEGACY mode） |
| 功耗 / RTD3 | 自定义 ~449 W（默认 340 W）；`EnableRuntimePowerManagement` absent（driver default 允许） |
| 显示 | 两块显示器接 4080、无 iGPU 输出；固件 GOP 仅 1 个 child handle（`2560x1440`, `edid=yes(384B)`） |
| PCIe / ReBAR | Gen4 x16；既有 16,384 MiB BAR1（`live_idx=14`，未改） |
| 启动 / SB | 内部 512 MiB FAT32 分区 `NVUNLOCK`（disk 5 part 2）经 `Boot0001` 启动，链 `\EFI\Microsoft\Boot\bootmgfw.efi`（`Boot0000`）；**Secure Boot ON**：Debian 未修改 shim 16.1 + `mmx64.efi` + MOK hash（无自定 PK/KEK/db、无 FFS）；CSM 未检出；HVCI OFF、blocklist OFF、VBS unverified、Secure Launch not provisioned、ACPI SDEV absent |
| 构建 / 载荷 | Base upstream main `3a2144d`（post-v2.3.0-rc6）+ fork branch `ssd-secureboot-multidisplay` @ `f4d3b07`（SSD 分区 + shim 16.1 installer、shim 16 native-GOP fix、多屏 GOP）；`cargo efi-tx`，`loader.efi` 1,736,704 B，banner `v2.3.0-rc6 (built Tue 2026-12-29 16:46:08 +01:00)`，`.sbat` 经 `tools/pe-sbat` 附加并按镜像 hash 入 MOK；payload 默认 `v67-ad102-four-plm.bin` 64000 B，`fnv1a32=0x88990799` 匹配钉值（ad102）；固件资产由本机驱动 621.47 + 钉版 `NVIDIA-kernel-module-source-610.43.03.tar.xz` 本地生成 |
| 系统内工具 | 上游 v2.3.0-rc6 `ssdiag-x86_64-windows-0.9.13.exe`（pmxdrv transport） |

## 运行过程与证据（issue 内联）

- Run 1：用 `tools/windows/install-ssd-partition.ps1` 将 `ad102` 布局装到内部 512 MiB FAT32 分区（Debian shim 16.1 + `mmx64.efi` + `pe-sbat` 处理过的 `loader.efi`（作 `grubx64.efi`））；MokManager 登记 `grubx64.efi` hash（`3797c0e3...`）；`Boot0001` 启动（`Space` 在 5498 ms 确认）；默认 `tx.ini`/markers（`quadro=true`，无 `tx-native-gop`/`tx-gop-hide`/`tx-no-quadro`/`tx-prom-sha256`）。进 Windows 同 boot elevated 跑 `ssdiag`。
- Run 2（同 boot）：`ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select 2704`；之后仅 idle 检查 Device Manager/CUDA SM/monitors/event logs（无压力测试）。
- 报告者注明：早前一次误安装了只读 `cargo efi` 二进制，在 boot 前发现并换为 TX build；继发 `bootmgfw` 链载成功。

### EFI 日志摘录（`loader.log` 76,555 B，未附原文件）

```text
[  5498ms] INFO : loader::keywait: CONFIRM: Space pressed, proceeding
[  7039ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0
[  7039ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00410080 (0 = full speed; badf5040 = PLM still closed)
[  7040ms] INFO : loader::tx_booter: POST-BOOT: Ada gates FEAT_PLM=0xffffffff XVE_PLM(0x88ff4)=0xffffffff RECONFIG_PLM(0x8200d8)=0xffffffff
[  7041ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[  7041ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000281) READOUT_0 0x823814=0x00000233->0x00000300
[  7532ms] INFO : loader::tx: POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300
[  7532ms] INFO : loader::tx: POST-FLR: verified (selectors survive AON)
[  7532ms] INFO : loader::tx: CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
[  7540ms] INFO : loader::gop_native: NATIVE-GOP: shim image loader owns LoadImage/StartImage (Secure Boot via shim >= 16) - it frees an image when its entry returns, so a fresh GOP driver cannot stay resident; re-binding the card's resident option-ROM GOP driver instead
[  7541ms] INFO : loader::gop_native: NATIVE-GOP: resident option-ROM driver binding Handle(0x7ef08718) (image Handle(0x7ef08718))
[  7541ms] INFO : loader::gop_native: NATIVE-GOP: unique binding Handle(0x7ef08718) version=0x7000b - Supported next
[  7541ms] INFO : loader::gop_native: NATIVE-GOP: binding Supported=SUCCESS
[  7727ms] INFO : loader::gop_native: NATIVE-GOP: binding Start=SUCCESS
[  7727ms] INFO : loader::gop_native: NATIVE-GOP: probe 0: GOP handle Handle(0x7c9eb898) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  7728ms] INFO : loader::gop_native: NATIVE-GOP: probe 0: 1 target GOP child(ren), none lit yet - settling before the next probe
[  7978ms] INFO : loader::gop_native: NATIVE-GOP: probe 1: GOP handle Handle(0x7c9eb898) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  7978ms] INFO : loader::gop_native: NATIVE-GOP: probe 1: 1 target GOP child(ren), none lit yet - settling before the next probe
[  8229ms] INFO : loader::gop_native: NATIVE-GOP: probe 2: GOP handle Handle(0x7c9eb898) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  8229ms] INFO : loader::gop_native: NATIVE-GOP: verified GOP child Handle(0x7c9eb898) (2560x1440) after 2 probe(s)
[  8569ms] INFO : loader::gop_native: NATIVE-GOP: console rebound to the native GOP child
[  8570ms] INFO : loader::gop_native: NATIVE-GOP: complete (display path verified)
[  8571ms] INFO : loader::gop_order: GOP-REORDER: console child already first - nothing to do
[  8582ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[  8596ms] INFO : loader::tx_booter: POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)
[  8626ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
[  8640ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[ 10521ms] INFO : loader::chainload: CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
[ 10530ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```

### 同 boot ssdiag 0.9.13（race 前）

- `CANARY_A/B (loader-written) = 0x0164c0de/0x0165cafe -> intact`
- `0x823804=0xffffffff (OPEN)`、`SS0 0x82381c=0x88888888`、`SS1 0x823820=0x00000008`、`READOUT_1 0x823818=0x00000000`
- `QUADRO 0x00823808=0x03900888`、`READOUT_0 0x00823814=0x00000300`（QUADRO）
- `AD1X_XVE_PLM 0x00088ff4=0xffffffff (OPEN)`；`FUSE PLM block 0x8200d0..0x8200f0: 0x008200d8=0xffffffff (OPEN)`；`FUSEWDATA(0x8200f4)=0xffffff8f (closed stock)`，`FUSECTRL(0x8200f8)=0xffffffff`，`FUSEOPT/FUSE_SS(0x8200fc)=0xffffffff`
- `[PASS] TPC scan: active=38/40 TPC = 76/80 SM (AD103; 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM)`；矩阵 `GPC0.TPC0 [REC]`、`GPC1.TPC1 [DEF]`；`TOPO WARN reflects numbering-order mismatch while totals match`
- `[PASS] ReBAR: BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14`
- `VERDICT [ada]: UNLOCKED (override values live)`；`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`

### 同 boot `--ovr-race --sync-wpr --select 2704`

- 厂态 cuts：`GPC0 OPT_DIS=0 RECONF=0x1 CTRL=0 OVR=0 STATUS=0x1`（`GPC0.TPC0` plain `[REC]`，目标）；`GPC1 OPT_DIS=0x2 RECONF=0 CTRL=0 OVR=0 STATUS=0x2`（`GPC1.TPC1 [DEF]`，保留）；`GPC2/4/5/6` 全 0；`GPC3 STATUS=0x30`（4-TPC GPC）；`GPC7..11 STATUS=0x3f`（absent）。
- plan：`GPC0 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0`。
- 时序：`T_gsp +479.009 ms`；`PHASE 2 drop (T_gsp+90.000 ms)` `+569.009 ms`；`WPR1 lock +589.025 ms`（**drop→lock margin 20.017 ms**）；`PHASE 3 restore (WPR1-lock+1.002 ms)` `+590.027 ms`；`final OVR=0x1 STATUS=0x0 PMC_BOOT_0=0x193000a1 OK`；PnP `status=0x0180200a problem=0`；`RESULT=RACE-OK`。
- race 后 idle 检查：`CUDA device 0: NVIDIA GeForce RTX 4080 SMs=78 shaders=9984`；`nvidia-smi` 621.47/P0/45.57 W/448.80 W cap/340.00 W/630 MHz/11201 MHz/844 MiB；设备 `CM_PROB_NONE`；活动显示器 2；boot 后无 GPU/驱动 warning/error。

## 判读与限制

1. **本地 fork build 警告**：实测二进制不是上游 release；base `3a2144d` + 本地分支 `f4d3b07` 多了 SSD 分区+shim16 installer、shim16 native-GOP fix、多屏 GOP handling。无本地修改的 rc6 release 不包含这些修复；PR #408 截至归档日 OPEN 且 `CHANGES_REQUESTED`。归档证据只证明 fork build 的行为，不能读作官方产物已验证。
2. **shim 16.x 机理与修复**：shim 16.1 用 `SHIM_IMAGE_LOADER` hook `LoadImage/StartImage` 并在 entry 返回时释放 EFI application image；`gop_native` 重新加载 GOP driver 会留下 UAF。报告者的修复路径是重绑固件 POST 时已驻留的 option-ROM GOP driver；PR #408 增加了唯一匹配/拒绝和一轮 review 修正（见 #408 评论）。
3. **双屏 GOP 行为**：本机两块显示器但 UEFI GOP 仅暴露 1 个 child handle（`2560x1440`, EDID 384B），且 Start 后 `FrameBufferBase/Size` 直到 `ConnectController` 才置位；报告者说明 `lit` 3 次探针均 false（约 500 ms settle），PR #408 的 EDID fallback 是在此日志后加入、仅经过 host 测试/`check_efi.py`，**尚未上真机**。因此“多屏镜像”在真机未验证；本机实际只绑定 1 个控制台输出。
4. **OVR 成功但缺性能/正确性**：78 SM 仅由 CUDA SM 数、`nvidia-smi`/Device Manager idle 检查与 `ssdiag` 拓扑读回支撑；无 GEMM/数值校验/持续负载/游戏/S3/S4；`GPC1.TPC1 [DEF]` 未动。
5. **报告数据缺失**：无 `loader.log` 原始文件（76,555 B）、`ssdiag` 原始输出文件、`tx.ini`；仅 issue 内联摘录；`FUSEWDATA` closed 等值来自 ssdiag 摘要。无 `--inventory` 全文脱敏 GUID 输出（issue 有折叠块）。
6. **相关背景**：2704 AD103 已有多个 OVR 点（#365 的 `1043:8900` GPC1.TPC0 76→78、D#358 的 `1043:88a1` 双 RECONF 38→40 TPC）；本机 `SUBSYS F2961569` 与 `GPC0.TPC0` REC + `GPC1.TPC1` DEF 属新切口组合，与上述不同机器。

## 归档说明

本目录含 `README.md`、issue 正文快照 [`issue-407-body.md`](issue-407-body.md) 与 [`SHA256SUMS.txt`](SHA256SUMS.txt)；**无原始附件可下载**（报告者未附 `loader.log`/ssdiag/截图）。如后续收到原始文件，应补入并更新 SHA-256 清单。

维护者回复：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/407#issuecomment-8215981964>

## 关联

- 同卡型 AD103 4080 OVR：[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)、[d358-2704-4080-ovr-2cut-1228](../d358-2704-4080-ovr-2cut-1228/README.md)
- 同卡型 #365 / #379 / #401 / #228 / #237
- Secure Boot 路线 B 记录：[docs/faq.md](../../faq.md) 路线 B（现有记录均为 shim ≤15.8）；PR #408（shim ≥16 修复，OPEN）
- 多显示 GOP 重排：#228、#407、PR #408
