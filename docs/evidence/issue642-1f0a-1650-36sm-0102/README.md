# Issue #642 — GTX 1650 TU106 `10de:1f0a` 桌面：rc8 满 14→36 SM / 896→2304 CUDA，loader + ssdiag + clpeak A/B（2027-01-02）

来源：[Issue #642](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/642)（报告者 `stinxts`，2027-01-02T01:03:25Z 提交；原无 labels，归档时补 `documentation`, `report`, `TU10X`, `desktop`；0 条评论；正文英文）。Gist 5 个文件已全部下载归档：`loader.log`、`ssdiag-redacted.txt`、`clpeak-before.txt`、`clpeak-after.txt`、`compat-profile.json`（Gist https://gist.github.com/stinxts/37681f2114c36beace09b108586fead7）。

## 结论先行

- **卡与平台**：NVIDIA GeForce GTX 1650，`10de:1f0a`（TU106），SUBSYS `145C10DE`，BDF `01:00.0`，4 GB，VBIOS `90.06.6f.00.14`；AMD Ryzen 5 5600G + ASUS PRIME A520M-E（BIOS `2806`，2022-10-27）+ 16 GB DDR4-3200；Windows 11 26H2 `26300.10251` + NVIDIA **621.40**（`32.0.16.2140`，**GSP**，`EnableGpuFirmware=1`）；单 dGPU、桌面、Secure Boot OFF、纯 UEFI（CSM 未检测到）、ReBAR 未启用、Fast Startup 关闭。
- **过程**：官方 **v2.3.0-rc8**（`BOOTX64.EFI` SHA-256 `cac3d08f2389c835d1129c3dbf61b3acbfccf23f5ec08973bc87dd77bf32ceac`；zip `8db401af803b3cb2959b07609f132f9182cb1316f2fdf25b0fcd1a74f23aaf40`）；GSP 固件本地 DriverStore 621.40 BADGE（pin waived）。`make-usbroot.ps1 -Family tu10x -Out G:\ -BootEfi BOOTX64.EFI.2.3.0-rc8 -NoInstallPrompt -NoMarkerPrompt` 制盘，`tx.ini`：
  ```ini
  gpc_unlock = all-off
  tpc_unlock = all-off
  i_know_what_i_am_doing = 5
  ```
  一次性启动菜单进入，5 s armed 倒计时自动执行并链回 Windows。
- **EFI 执行（`loader.log` 89,379 B）**：`TPC-EDIT: DIE TU106 ... 3 GPC x 6 TPC = 18 TPC / 36 SM full-die`；`STATUS before=[0x3f,0x15,0x5,...] after=[0x0,...] active_tpcs=7->18 active_sms=14->36`；`GPC-LEVEL DISABLE before=0x1 after=0x0`（GPC0 整行复活）、`resolved_unlock=[0x3f,0x15,0x5,...]`；`TU10X-PASS2: POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008`；`GPC-FLR: two-pass whole-GPC commit complete (active GPCs=3 verified after FLR)`；`SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x01100080) READOUT_0 0xf3->0x3c0`；`FINAL: transaction complete`；`HANDOFF-OUT ... tu10x:unlock=true`；`StartImage enter`。
- **系统内验证（`ssdiag 0.9.16` elevated，`ssdiag-redacted.txt` 58,513 B）**：`VERDICT [turing]: UNLOCKED (override values live)`；`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000`；`GR_UNIT_TPC sum=18 (readable 3/3 GPCs)`、`STATUS_OPT_TPC_GPC active=18/18 (MATCH)`；GPC0/GPC1/GPC2 全 `[ON]` = **18/18 TPC / 36/36 SM**；Windows 正常、显示正常、无 Code 43/12；报告确认该 SKU 需 GSP 模式（legacy 会 Code 43，与 #449 一致）。
- **性能（clpeak 3.1.1 Vulkan 后端，同机 stock vs unlocked）**：compute units 14→36（+157%）；FP32 **2.54→6.43 TFLOPS（+153%）**、FP16 **4.46→10.9（+144%）**、FP64 **69.8→177 GFLOPS（+154%）**、mixed fp16+fp32 **2.25→5.60（+149%）**；匹配条件：同卡/同驱动/同 clpeak 构建与后端、stock 90 W 功耗限制、无手动超频。中间参考轮（默认 U 盘无 `tx.ini`，仅 FEAT/SS）14 SM、FP32 3.59 TFLOPS。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-642-body.md` | 5,084 | Issue 正文全文（英文） |
| `loader.log` | 89,379 | 完整 UEFI loader 日志 |
| `ssdiag-redacted.txt` | 58,513 | 解锁后 `ssdiag 0.9.16` 完整输出（磁盘/分区/RAM 标识脱敏） |
| `clpeak-before.txt` | 2,904 | 锁定态 clpeak Vulkan 输出 |
| `clpeak-after.txt` | 11,264 | 解锁态 clpeak Vulkan 输出 |
| `compat-profile.json` | 15,680 | `collect_compat.py` 生成的兼容性档案 |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- 单机单卡；无 S3/S4（按文档回避）、无长时间游戏/稳定性拷机；4 GB 显存/128-bit 总线不变。
- clpeak A/B 为同机跨 boot（stock vs unlocked）单组结果，无频率/功耗全程采样；GSP 固件来自本地 BADGE（pin waived），非官方完整钉扎包。
- 未测其他驱动/发行版、未测 OVR 34→36 SM、未测 Tensor/RT 应用级负载；`ssdiag` 为报告者脱敏版。

## 关联

- 同 `1f0a`：#449（首个 14→36 SM）、#538（24 SM）、#637（14→24 SM，GSP-off Code 43）、#647（B85 + ReBAR 4 GiB + 3-GPC 解锁）；#569 声称同 SKU 36 SM 但缺原始证据，本报告补齐了其缺失的完整 loader/ssdiag/A/B 证据形态（不同机器）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU106 节；社区报告：`docs/community-reports{,.en}.md`。
