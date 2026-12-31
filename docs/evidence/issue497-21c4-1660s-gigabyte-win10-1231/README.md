# Issue #497 — 技嘉 GTX 1660 SUPER（TU116 `10de:21c4`）：v2.3.0-rc6 + `tpc_unlock=all-off` 22→24 SM，GSP 620.85.01 / Win10，Time Spy 显卡 +6.98%（同时提高功耗墙 125→150 W，2026-12-31）

来源：[Issue #497](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/497)（报告者 `mizuo-svg`，2026-12-31T10:41:45Z 提交；归档 2026-12-31，无评论；labels: documentation, report, desktop, TU11X）

## 结论先行

- **卡与平台**：Gigabyte NVIDIA GeForce GTX 1660 SUPER，TU116 A1，`10de:21c4`，SUBSYS `1458:4012`，BDF `01:00.0`，6 GB GDDR6 Micron 192-bit / 336 GB/s，VBIOS `90.16.42.00.8A`，`PMC_BOOT_0=0x168000a1`（die `0x168`，3 GPC × 4 TPC × 2 SM = 12 TPC / 24 SM 满 die）；无 VBIOS 刷写与物理硬件修改。平台：Intel Core i5-13600KF / MSI MPG B760I EDGE WIFI DDR4（MS-7D40，ssdiag 读到 BIOS `1.H0`，2026-03-04）/ 32,534 MiB；Windows 10 22H2 build `19045.6466`；NVIDIA 621.47 DCH WHQL（`32.0.16.2147`，`EnableGpuFirmware=1`，GSP 620.85.01）；PCIe 3.0 x16；ReBAR Disabled（BAR1 256 MiB）；`EnableRuntimePowerManagement` absent（默认允许 RTD3）。正文称 BIOS 与 Secure Boot/CSM“未单独记录”，但归档的 `ssdiag.txt` 补读为 **BIOS `1.H0`、Secure Boot ON**；`loader.log` `PREFLIGHT: CSM not detected (pure UEFI boot)`。
- **工具与资产**：`nv-uefi-unlocker v2.3.0-rc6`（built 2026-12-29 19:08:06 +08:00，官方 Release，未改源码）；`make-usbroot.ps1 -Family 16 -InstallTo D:\` 生成 tu11x 资产到 FAT32 U 盘；`tx.ini` 22 B（未附原文，正文给出的内容为 `tpc_unlock = all-off`；`loader.log` 确认 `INI present and honored`、`TPC-EDIT: ARMED auto=Some("all-off")`、`resolved_unlock=[0x1,0,...]`）；`v67-tu11x-four-plm.bin` 64,000 B，`fnv1a32=0xe85c5bef`，与 pinned gold 匹配；无 `tx-select-bdf`；一次性 UEFI USB 菜单启动，`CONFIRM: no armed marker`，按 Enter 确认（约 13 s 处），交接链回 `bootmgfw.efi`。
- **EFI 事务**（`loader.log` 670 行 / 77,649 B，CRLF）：
  - SAMPLE：`PMC_BOOT_0=0x168000a1`、`GSP_CPUCTL 0x110100=0x00000010`、`SEC2_CPUCTL=0x00000010`、`GFW_SCRATCH 0x118234=0x000003ff`、`FUSE_EN_SW_OVERRIDE=0x0`、`FUSE_SS_PLM 0x8200fc=0xffffffff`、`FEAT sweep 0x823800-0x82382f+0x823b00` 为 `0 ok / 13 badf`（**FEAT `0x823xxx` 簇在 TU116 PL0 不可读**）、`FEAT_READOUT_1=0xbadf5040`、`TU10x FEAT_PLM 0x409650=0xffffff8f`、`TU10x FEAT_SS0 0x409664=0x04002024`、`TU10x FEAT_READOUT 0x409668=0x00000000`、`XP3G PLM0 0x8e1b0=0xffffff8f`、`XP3G OVR0 0x8e110=0x00000000`；`WPR2_LO=0x1ffffe00`、`WPR2_HI=0x0`（冷态）；`SAMPLE NV_PROM` crc32 `0xf7e50d10`、magic `0xeb76aa55`。
  - 首次 HIGH staging：FWSEC 成功（`WPR2 verified`，FRTS `0x17fe00000`，GSP-HALT gate）→ booter fired，但 `SEC2 MAILBOX0=0x89`，`POST-BOOT` 四门仍 `0xffffff8f`、payload 未落地；日志判读为 `>=4GiB staging read did not deliver`。loader 自动执行 function-level FLR + FWSEC 重新点火后，以 LOW band（`meta dev=0x6aae9000`）重试：`MAILBOX0=0x0`、`POST-BOOT` 四门 `DEBUGCTRL_PLM/FLOORSWEEP_PLM/XVE_B_PLM/XP3G_PLM0 = 0xffffffff`，`TU11X-GEN3 four-gate payload verified`、`TX: execution verified`、`STAGING-FALLBACK: LOW-band retry verified`。
  - `TX: stock signature restored (TU11X-GEN3)`；宿主易失 fuse-shadow 阶段 `SHADOWS restored=8 failed=2 changed=16`、`RESULT Ok(())`、`EN_SW_OVERRIDE=1`、`GEN3_SPEED_DISABLE=0`、`XP3G_OVR0=1`；`TPC-EDIT` 清 `GPC0.TPC0`：`STATUS [0x31,0x30,0x30]→[0x30,0x30,0x30]`、`active_tpcs 11→12`、`active_sms 22→24`、`PTOP_FS 1→0`、`GR-TOPO`/`RING_ENUM_GPC=3` 保持、`RESULT OK`；`POST-FLR: verified`；`CANARY-SET 0x0164c0de/0x0165cafe readback ok`；`POST-GOP: unlock intact ... CANARY=intact`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ... tu10x: plm=0xffffff8f ss0=0x04002024 ss1=0x00000006 readout=0x00000000`、`tu10x:unlock=false`（TU11x 标准流程预期，非失败）；随后链回原厂 bootmgfw（`StartImage`）。
- **系统内读回**（`ssdiag.txt`，807 行 / 60,872 B；输出开头标明 `ssdiag inventory v0.9.13`）：
  - `CANARY_A/B = 0x0164c0de/0x0165cafe -> intact`；`EN_SW_OVERRIDE=0x00000001`、`GEN3_SPEED_DISABLE=0x00000000`、`BOOT_GEN23_DIS=0`、`BOOT_GEN3_DIS=0`、`SM_SPEED_SELECT_OR=0`、`XP3G_OVR0=0x1`、`LNKCAP=0x00454d03`、`LNKCAP2=0x0e`。
  - `TPC die: TU116`，`STAT_OPT_GPC active=3/3`，GPC0/GPC1/GPC2 各 4 TPC（`STATUS=0x30`、`OPT/DEF/CP=0`），`total: 12/12 TPC active = 24/24 SM`，`GR_UNIT_TPC sum=12` 与 `STATUS_OPT_TPC_GPC active=12/12` MATCH，`TOPO CHECK ... consistent`；`VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; ... effective SM rate needs a benchmark)`；`CANARY: intact + TU11x fuse-shadow state live`。
  - `GPU 1 PCI: 10de:21c4 SUBSYS 40121458`；VBIOS `90.16.42.00.8a`；driver `32.0.16.2147 (621.47)`，`EnableGpuFirmware=1 (GSP firmware mode)`；`ReBAR: [FAIL] BAR1 base=0x4000000000 aperture=256 MiB live_idx=8`（与 ReBAR Disabled 一致）；`Secure Boot = ON`；`PLATFORM: ...`；Windows 10 22H2 `19045.6466`；BIOS `1.H0 (03/04/2026)`。`ssdiag` 末尾 `driver service removed (remove-when-done)`。
- **计算/稳定性验证**（正文报告；归档仅有脚本与截图）：
  - CUDA：24/24 SM 执行覆盖；FP32 逐 SM 正确性测试 1000 轮无错误；扩展 CUDA 计算测试 1800 秒无错误。正文提到的逐 SM JSON 报告（8/100/1000 轮）与扩展测试 JSON 报告**未作为 GitHub 附件上传**，归档中只有 `cuda_sm_probe.py`、`cuda_sm_check.py`、`cuda_sm_stress_v2.py` 三个脚本。
  - OCCT：3D Adaptive Steady (Extreme) 30 min、Variable 30 min、Switch 30 min、VRAM 60 min，共 150 min，0 errors（四张截图已归档）；正文称结合 30 min CUDA 扩展测试共 180 min 无错误。
- **GPU-Z 与性能**（GPU-Z 2.71.0 前后截图已归档）：CUDA Cores 1408→1536、TMU 88→96、ROP 48 不变、Texture Fillrate 158.4→172.8 GTexel/s、Pixel Fillrate 86.4 不变、显存带宽 336 GB/s 不变。Time Spy v1.2（两组均 621.47、无核心/显存 OC；单次、跨启动）：原始 125 W：总分 6640 / Graphics 6004 / CPU 16651；解锁 + 150 W（120%）：总分 7069 / Graphics 6423 / CPU 16441；变化 **+6.46% 总分 / +6.98% Graphics / −1.26% CPU**。资源增幅 TPC/SM/CUDA/TMU 均 +9.09%，实际 Graphics 增幅低于资源增幅，正文归因于 Boost 频率、显存带宽及其他未同步增加资源。
- **性能归因边界**：该 A/B **同时包含 TPC 解锁与功耗墙 125→150 W 提高**，不能把 +6.98% 单独归因于 SM 解锁；两组为各自配置单次测试、跨启动，且“性能测试与底层寄存器 read-back 是否同一次启动”未记录。

## 判读与限制

1. **单卡 / 单次 / 跨启动 A/B**：仅一张技嘉 GTX 1660 SUPER，不能保证其他 TU116 卡具有相同解锁能力；性能两组各单次、未重复取均值，且同时改了功耗上限，无“仅解锁不变功耗墙”的隔离组；性能与寄存器读回是否同 boot 未记录。
2. **旧版工具与 ssdiag**：loader 为 `v2.3.0-rc6`（当前主线已到 rc7 及以后），`ssdiag` 输出为 `v0.9.13`（当前 0.9.14）；`tx.ini` 原文、`gsp-gate.txt`、`nvuu-stick.json` 未在附件中，`tx.ini` 内容由正文与 `loader.log` 互证。
3. **EFI 日志中的非致命重试**：第一次 HIGH staging 返回 `0x89`（`WprMeta` DMA 回读类拒绝），loader 自动 FLR + 重新 FWSEC 点火并在 LOW band 重试成功；最终四门 payload 验证、`TX execution verified`、`POST-FLR verified`、`POST-GOP intact` 与 Windows `ssdiag UNLOCKED` 一致，但报告正文未提及这次重试，归档 README 如实记录。
4. **CUDA 原始 JSON 缺失、截图未做逐图 OCR**：正文声称的逐 SM/扩展 CUDA JSON 报告未上传；OCCT 与 GPU-Z/3DMark 截图已原样归档，本归档只按文件哈希与正文表格记录，未独立复核截图中的每个数值。
5. **Secure Boot 状态有正文与 ssdiag 的补充关系**：正文说 SB/CSM 未单独记录；`ssdiag.txt` 在 Windows 侧读到 **Secure Boot ON**，`loader.log` 读到 **CSM not detected (pure UEFI boot)**。EFI 事务当时是否关闭过 Secure Boot、以及 Secure Boot ON 下该 U 盘如何启动，未记录，不能据此推断其他 SB ON 平台。
6. **其他未测项**：未验证所有 CUDA 指令/硬件功能；扩展 CUDA 测试未独立记录全程 GPU 利用率；VRAM 测试仅 80% 容量；未做长期日常使用/多游戏稳定性、S3/S4、睡眠唤醒、不同驱动版本、ReBAR 或不同复位方式验证；解锁为易失性修改，不涉及 VBIOS/熔丝永久修改。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `mizuo-svg` |
| Issue | [#497](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/497)（open；labels: documentation, report, desktop, TU11X） |
| GPU | Gigabyte GeForce GTX 1660 SUPER，TU116 A1 `10de:21c4`（SUBSYS `1458:4012`，BDF `01:00.0`，VBIOS `90.16.42.00.8A`，`PMC_BOOT_0=0x168000a1`） |
| 平台 | Intel Core i5-13600KF / MSI MPG B760I EDGE WIFI DDR4（MS-7D40，BIOS `1.H0` 2026-03-04）/ 32,534 MiB；Windows 10 22H2 `19045.6466`；NVIDIA 621.47 DCH WHQL（`32.0.16.2147`，`EnableGpuFirmware=1`，GSP 620.85.01）；Secure Boot ON（ssdiag）；PCIe 3.0 x16；ReBAR Disabled |
| 工具 | `nv-uefi-unlocker v2.3.0-rc6`（官方 Release）；`ssdiag v0.9.13`；`v67-tu11x-four-plm.bin` 64,000 B fnv `0xe85c5bef`；`tx.ini` 22 B（`tpc_unlock = all-off`） |
| 结果 | EFI 全链成功（含 HIGH→LOW staging fallback）；Windows `ssdiag` `UNLOCKED`/canary intact/12/12 TPC 24/24 SM；Time Spy Graphics 6004→6423（+6.98%，同时 125→150 W）；无锁定态评测隔离 |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-497-body.md`](issue-497-body.md) | Issue 正文原始快照（`body` 原字节，无结尾换行） | 10,502 | `d3cdea6f0745027de1bc2447074841647a30d5750623af0455cc47247139bfe5` |
| [`loader.log`](loader.log) | 报告者附件：EFI 事务完整日志（670 行，CRLF） | 77,649 | `cbe2172faa8a2153fc659a491763276be4ea5b50553db19f7ad3b20d6eff47e5` |
| [`ssdiag.txt`](ssdiag.txt) | 报告者附件：Windows 内 ssdiag v0.9.13 输出（807 行，CRLF，UTF-8） | 60,872 | `b69da0bc5c0788e6f825138f8b05e1058ea0fe428f0e45e23a3be6553250e21f` |
| [`cuda_sm_probe.py`](cuda_sm_probe.py) | 报告者附件：CUDA SM 探针脚本 | 5,235 | `f2ef336e8a928196ba7004d30782f059ff32cef731779f534c898232ac425cca` |
| [`cuda_sm_check.py`](cuda_sm_check.py) | 报告者附件：CUDA SM 检查脚本 | 5,827 | `8eefd6fd9f7fd90fdcc138c8231c3eb5dd033208ff86d85690ea708043212482` |
| [`cuda_sm_stress_v2.py`](cuda_sm_stress_v2.py) | 报告者附件：CUDA SM 压力脚本 | 9,163 | `87ebf2dd4e70a0cb0ecd95c12bcc417e117c9a31cfca65489e5bf27f5ddad45e` |
| [`gpuz-before.png`](gpuz-before.png) | GPU-Z 2.71.0 解锁前截图（387×540） | 45,612 | `d5d9ed89468d0e796db86015e942ae75ac0afcc523f7bd02e6d9fef4273bfab8` |
| [`gpuz-after.png`](gpuz-after.png) | GPU-Z 2.71.0 解锁后截图（387×538） | 42,675 | `174bb0357678fc0ae9defb5ae3b931ad786a5d84c6b6bb83aee173f302e7ad90` |
| [`occt-steady.png`](occt-steady.png) | OCCT 3D Adaptive Steady (Extreme) 30 min 截图 | 1,145,277 | `925315c8ab1e1f0baaa66c04c2df407b639e10f947c65e741f47cbf67cc0ea7c` |
| [`occt-variable.png`](occt-variable.png) | OCCT 3D Adaptive Variable 30 min 截图 | 1,077,324 | `91d0c965958bbd80612329008c9b3ecf9f144ab58285e90e2e659c9fbc6e0184` |
| [`occt-switch.png`](occt-switch.png) | OCCT 3D Adaptive Switch 30 min 截图 | 1,069,178 | `27d30f76220885004a5aed7a82c9ed68cf2dee2a93bf0b3e7fdd550c855b8840` |
| [`occt-vram.png`](occt-vram.png) | OCCT VRAM 80% 60 min 截图 | 1,112,755 | `5a0a7119da539e198bf750eb5bf615995cb05edae5a625d1339decb28b960cfe` |
| [`3dmark-before-a.png`](3dmark-before-a.png) | 3DMark Time Spy 解锁前截图（正文首次引用） | 779,871 | `7b7839909e26366e367150f9a586a883e5e0e358dd0973a66c631527e5ec3865` |
| [`3dmark-before-b.png`](3dmark-before-b.png) | 3DMark Time Spy 解锁前截图（正文限制节重复引用；与 `-a` 逐字节相同） | 779,871 | `7b7839909e26366e367150f9a586a883e5e0e358dd0973a66c631527e5ec3865` |
| [`3dmark-after-a.png`](3dmark-after-a.png) | 3DMark Time Spy 解锁+150 W 截图（正文首次引用） | 965,257 | `1bcb9813f64015d7f3f437e1e51a16ba2aab8518a5db87942874edd5ba1d6767` |
| [`3dmark-after-b.png`](3dmark-after-b.png) | 3DMark Time Spy 解锁+150 W 截图（正文限制节重复引用；与 `-a` 逐字节相同） | 965,257 | `1bcb9813f64015d7f3f437e1e51a16ba2aab8518a5db87942874edd5ba1d6767` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始附件链接：`ssdiag.txt` <https://github.com/user-attachments/files/37048387/ssdiag.txt>，`loader.log` <https://github.com/user-attachments/files/37048388/loader.log>，`cuda_sm_probe.py` <https://github.com/user-attachments/files/37048402/cuda_sm_probe.py>，`cuda_sm_stress_v2.py` <https://github.com/user-attachments/files/37048400/cuda_sm_stress_v2.py>，`cuda_sm_check.py` <https://github.com/user-attachments/files/37048401/cuda_sm_check.py>；图片附件为正文 `https://github.com/user-attachments/assets/...` 链接按显示顺序下载并命名。

## 关联

- 同 ID `21c4` 的上一份成功现场：[#490](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/490)（GTX 1660 SUPER `21c4` + MSI X570 GODLIKE，rc7 `tpc_unlock=GPC0.TPC0` 22→24 SM，跨启动 FurMark/Time Spy/PyTorch A/B，125 W 未改）；本报告补 **rc6 + `tpc_unlock=all-off` + Win10 + GSP 620.85.01 + 150 W 功耗墙** 的样本，但 Time Spy 增幅与功耗墙变化混杂。
- 其他 TU116 样本：[#487](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/487)（GTX 1650 `2188` 整 GPC0 + TPC0 回收 14→24 SM）、[D#358 评论 20914798](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20914798)（GTX 1660 `2184` 单 DEF，不可作日常解锁）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU116 `21c4` 行与 TU116 小节；社区报告表：`docs/community-reports{,.en}.md`；TPC 矩阵：`docs/turing-tpc-unlock-matrix.md`。
