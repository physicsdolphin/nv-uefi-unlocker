# Issue #594 — MSI MPG Z890 EDGE TI WIFI + RTX 4070（AD104 `10de:2786`）：v2.3.0-rc7 标准解锁 + OVR 46→48 SM，Anima 90 s→57 s（2027-01-02）

来源：[Issue #594](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/594)（报告者 `Washerl`，2027-01-01T17:44:00Z 提交，2027-01-02 01:44 +08；labels `documentation`, `report`, `ada`, `desktop`；0 条评论；正文中英双语）。附件 `attachments.zip`（71,843 B，SHA-256 `f91d60b3599e74361aa096418734a28ebc1396ba688a695bb9e560e49142fbd1`）已解包归档；其中 `loader.log` 与失败轮日志的字节数/SHA-256 与正文声明完全一致。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 4070 12 GB（台式机，AD104），`10de:2786`，SUBSYS `180010DE`，BDF `02:00.0`，VBIOS `95.04.3e.08.b7`，功耗墙 200 W，非改卡；Intel Core Ultra 7 270K Plus（24C/24T）+ MSI MPG Z890 EDGE TI WIFI（MS-7E19，BIOS `2.AB0` 2026-07-16）+ 48 GiB RAM；Windows 11 26H2 `26300.10253` + NVIDIA 621.47（32.0.16.2147，LEGACY，`EnableGpuFirmware` 未设）；`EnableRuntimePowerManagement` 未设（默认允许 runtime D3）；单受支持 NVIDIA 卡（Intel iGPU 未接显示器），显示器直连 4070，2560×1600 @165 Hz；纯 UEFI，Secure Boot OFF，ReBAR 已启用 BAR1 16 GiB（原本生效，非 loader 所改）。
- **制盘/过程**：官方 v2.3.0-rc7，`.\make-usbroot.ps1 -NoMarkerPrompt` 自动识别 `10de:2786 -> ad102`（9 文件 / 19.3 MB，无 `tx.ini`/marker，未武装，30 s 内按 Enter 确认）。
  - 第 1 次（Ventoy 链式加载）失败：loader 跑到 `TX: BEGIN -> DETACH -> DIAG PCIIO-OPENERS`（3 个 opener）后停住，未进入 `GOP-TOPOLOGY`/写入阶段；日志尾 158 B 未写完残留；记录为 `loader-fail-ventoy.log`（21,372 B，SHA-256 `ffdec661…845abd`）。
  - 第 2 次（成功）：清空 Ventoy、U 盘重格为单个 MBR FAT32 分区（卷标 `NVUU`），重跑 `make-usbroot.ps1 -NoMarkerPrompt -InstallTo I:\`（9 文件，SHA-256 回读）；F11 选择 UEFI USB 直接启动；~14.1 s 按 Enter，完整跑至 `CHAIN: StartImage`（125.2 s），无 WARN/ERROR/FAIL 行；链回系统 ESP 的 `\EFI\Microsoft\Boot\bootmgfw.efi`。
- **EFI 结果（成功轮 `loader.log` 658 行 / 67,699 B，SHA-256 `a01f9a8e95e71db480cec6cc3eb65593789f7d81318187ac01ff75c116970ad4`）**：GOP 与 PCI disconnect 成功、PciIo EXCLUSIVE claimed、config baseline `10de:2786 cmd=0x0007`；`SCRUB: handoff DONE`；`FWSEC: WPR2 verified`；`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x2313146 SS1=0x4`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x00100381) READOUT_0 0x823814=0x00000233->0x00000300`；`FLR: PCIe cap @0x78 DEVCAP=0x112c8de1`；`POST-FLR: verified (selectors survive AON)`；`NATIVE-GOP: verified (2560x1600)`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0 WPR2=0x1ffffe00/0 CANARY=intact(0x0164c0de/0x0165cafe)`；Ada gates `XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。
- **系统内标准解锁（OVR 前，ssdiag 0.9.14-fix492-522 `--select 2786`）**：`UNLOCKED`、canary intact；**23/30 TPC = 46/60 SM**（GPC0 5 TPC/10 SM，GPC1–4 各 6 TPC/12 SM，GPC2 整组禁用；cuts: 0 fuse/OFF、1 RECONF、1 protected defect DEF、5 TPC in GPC-disabled rows）；`ReBAR BAR1 aperture=16384 MiB live_idx=14`。首次 ssdiag 运行被火绒（HipsDaemon）漏洞驱动拦截报 `StartService failed for SSDIAG_PMXDRV: win32 1450`（FAQ 已知），关防护后重跑成功并清理临时服务。
- **OVR race**：`ssdiag-x86_64-windows-0.9.14-fix492-522 --ovr-race --sync-wpr --select 2786 --gpc 0` 退出码 0：`RECONFIG_PLM(0x008200d8)=0xffffffff`；GPC0 `OPT_DIS=0 RECONF=1 CTRL=0 OVR=0 STATUS=1`；PHASE 1 arm OVR=1/STATUS=0；`T_gsp +1047.802 ms`；PHASE 2 drop `T_gsp+90.009 ms` → OVR=0/STATUS=1；`WPR1 lock` `+1161.802 ms`（drop→lock margin **24.000 ms**）；PHASE 3 restore `WPR1-lock+1.009 ms` → OVR=1/STATUS=0；`RESULT=RACE-OK`；PnP before/after `problem=0`。
- **OVR 后 ssdiag**：`RECONF=[1,0,0,0,0]`、`OVR=[1,0,0,0,0]`、GPC0 6 TPC/12 SM，**24/30 TPC = 48/60 SM**（AD104；GPC2 仍 `[DEF][OFF] x5`；cuts 0 fuse/OFF、0 RECONF、1 DEF、5 TPC in disabled rows）；`PASS TPC scan active=24/30 TPC = 48/60 SM`；ReBAR 16 GiB；`UNLOCKED`、canary intact。设备管理器 `OK / CM_PROB_NONE`，显示仍 2560×1600@165 Hz，`nvidia-smi` P0 / 200 W / 闲置约 40 °C；未单独验证 CUDA `%smid`/应用级 SM 计数。
- **性能**：Anima 1920×1600 多 LoRA 生图，锁定态约 90 s → 解锁态约 57 s（节省 33 s，耗时 −36.7%，吞吐 ~1.58×，+57.9%）。**单次/user 计时，非严格同 seed 同条件重复 A/B**；提升来自组合解锁状态（48 SM + Tensor 全速 + Quadro），不能全归因于 OVR 的 +2 SM；AD10x OVR +2 SM 单独收益通常约 1–3%（#440 在 2786 上 fp16bench 约 +1–2%）；未做分项消融。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-594-body.md` | — | 正文全文（中英双语） |
| `loader.log` | 67,699 | 成功轮完整 loader 日志（SHA-256 `a01f9a8e…6970ad4`，与正文一致） |
| `loader-fail-ventoy.log` | 21,372 | Ventoy 链式加载失败轮日志（SHA-256 `ffdec661…845abd`，与正文一致） |
| `ssdiag-after-standard.txt` | 51,811 | 标准解锁、OVR 前完整 ssdiag --select 2786 |
| `ssdiag-after-ovr.txt` | 103,327 | OVR 后完整 ssdiag（含最终 24/30 TPC） |
| `ssdiag-ovr-race.txt` | 5,740 | OVR race 完整输出 |
| `ssdiag-inventory.txt` | 11,396 | 解锁前 `--inventory` 采集块（UTF-16LE 原样） |
| `compat-profile.json` | 17,469 | `tools/collect_compat.py --redact-local` 生成分诊附件 |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件与观察

- **未验证**：长稳/浸泡；S3/S4（OVR 后按文档禁止 S3，本次未用睡眠）；CUDA 应用级 SM/`%smid` 计数；驱动更新/重装后的行为；OVR 独立性能贡献；多次重复的性能方差；仅单次运行与单机。
- **Ventoy 兼容性观察**：同一 v2.3.0-rc7 TX `BOOTX64.EFI` 经 Ventoy 菜单链式加载时，在 `DETACH` 的 `DIAG GOP-TOPOLOGY` 前停住（`DIAG PCIIO-OPENERS` 仅 3 个 opener、日志尾部 158 B 非文本残留），未执行任何 GPU 写入；清空 Ventoy 改单分区 FAT32 由主板 UEFI 直启后，同一位置列出 6 个 opener 并全链成功。**Ventoy 链式加载不在支持路径内，优先纯 FAT32 U 盘 UEFI 直连**（失败日志已归档）。
- **火绒备注**：ssdiag 临时驱动被火绒漏洞驱动拦截导致 `win32 1450`，关闭防护后正常，非 GPU/解锁问题（FAQ 已记录）。
- **OVR 运行时注意**：成功后 GPC_OVR/RECONF 保持置位；不得普通禁用/启用设备、`pnputil /restart-device` 或重装/更新驱动，否则 Code 43；需重初始化必须重跑同一条 `--ovr-race --sync-wpr --select 2786 --gpc 0`；重启/断电后 OVR 状态消失，需重新 loader + OVR race，+2 SM 不会自动重放。
- 相关记录：同 `2786` OVR 46→48 SM #396/#440；`2786` 成功解锁 #305/#334/#339；RTX 4070 只读/性能 #543/#525/#545。

## 关联

- 兼容性矩阵：`docs/compatibility{,.en}.md` AD104 节；社区报告：`docs/community-reports{,.en}.md`。
