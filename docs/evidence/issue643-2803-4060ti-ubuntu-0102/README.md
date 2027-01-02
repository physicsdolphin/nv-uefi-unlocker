# Issue #643 — ASUS RTX 4060 Ti 16GB（AD106 `10de:2803`）/ ASUS ROG STRIX B550-A / Ubuntu 26.04：rc7 解锁成功，FP16 1.65× / BF16 1.63× / TF32 1.67×（2027-01-02）

来源：[Issue #643](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/643)（报告者 `XieyangLy`，2027-01-02T01:05:16Z 提交；原 labels `report`，归档时补 `documentation`, `ada`, `desktop`；0 条评论；正文中英双语）。附件 4 个已全部归档：`loader.log`、`diag-first-run-redacted.txt`、`compat-profile.json`、`bench-results-redacted.json`。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 4060 Ti 16GB，`10de:2803`，SUBSYS `15007377`，BDF `0000:09:00.0`，VBIOS `95.06.34.00.70`，AD106 **17/18 TPC = 34/36 SM**，16380 MiB，165 W 上限，无改卡/超频；AMD Ryzen 7 5800X（无核显）+ ASUS ROG STRIX B550-A GAMING（BIOS `3405`，2023-12-13）+ 30 GiB RAM；Ubuntu 26.04.1 LTS，kernel `7.0.0-56-generic` x86_64，NVIDIA **595.112.13**（open kernel module 与用户态一致，GSP active）；Secure Boot disabled、lockdown `[none] integrity confidentiality`；dGPU 直连（DP-2、HDMI-A-1），单卡；UEFI、ReBAR 开启（`[PASS] ReBAR ... aperture=16384 MiB live_idx=14`），CSM/Above 4G Decoding 未单独记录；Secure Boot 路线为关闭 SB + 未签名 loader，未走 MOK。
- **Linux RTD3 观察**：已写 `/etc/modprobe.d/nvidia-runtimepm.conf`（`options nvidia NVreg_DynamicPowerManagement=0x00`）并 `update-initramfs -u`；重启后 `/proc/driver/nvidia/params` 的 `DynamicPowerManagement: 0`，`disable-rtd3.sh --check` 报 `STATE: fixed in config`，但 sysfs 仍 `power/control=auto`、`runtime_status=active`、`power_state=D0`（diag 对 auto 给黄色提醒）；约 5 分钟空闲 + 两次基准期间保持 D0，未观察到 D3cold。
- **过程**：官方 **v2.3.0-rc7** 无本地修改（zip SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`；EFI `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`；`v67-ad102-four-plm.bin` `fnv1a32=0x88990799`；`diag-unlock.py` 0.9.12）。`make-usbroot.sh` 生成 `ad102` 布局（10 文件约 20 MB）；制盘时旧内核模块 595.112.07 与用户态 595.112.13 不一致导致 `nvidia-smi` 不可用，maker 经 `lspci` 回退识别 `10de:2803 -> ad102`；`nvuu-stick.json` 记录 `families: ad102`、`markers: ["tx.ini"]`、`fw_source.route=badge`。U 盘 hp x796w，3.7 GiB FAT32 GPT 单分区，写前为空，仅将分区类型改为 EFI System，未格式化、未动系统 ESP/NVRAM BootOrder/常驻项；10 文件逐 SHA-256 校验通过。BIOS 关闭 Secure Boot，一次性菜单启动，`tx.ini` unarmed（无自动执行 marker），空格/回车确认，无 STOP/FAULT；链回 `\EFI\ubuntu\shimx64.efi`。
- **EFI 执行（`loader.log` 683 行，71,960 B，SHA-256 `24e49c634bfa40655c9cdc3d28637d23793e74092db5ab2502ab97be2402a875`；STOP/FAULT/ERROR/WARN 计数全 0）**：`TX: device 10de:2803 -> asset family 'ad102'`；payload `fnv1a32=0x88990799` 匹配；`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x40026070 SS1=0x3`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x00100180) READOUT_0 0x823814=0x00000233->0x00000300`；`POST-FLR: verified (selectors survive AON)`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；`CHAIN: chain-target.txt pins '\EFI\ubuntu\shimx64.efi'` → LoadImage/StartImage enter。
- **系统内验证（`diag-unlock.py 0.9.12`，`diag-first-run-redacted.txt` 40,715 B，仅移除 20 行 DISK/PART）**：`SS0=0x88888888`、`SS1=0x00000008`；`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`；`[PASS] TPC scan: active=17/18 TPC = 34/36 SM (AD106; 3 GPC x 6 TPC x 2 SM)`，1 个 RECONF，未跑 `--ovr-race`；`[PASS] ReBAR ... aperture=16384 MiB live_idx=14`；**`VERDICT: UNLOCKED (override values live)`**；`CANARY: partial`（A/B `0x0164c0de/0x016a4619` vs EFI 阶段 intact `0x0164c0de/0x0165cafe`，diag 提示 devinit 改写或窄域复位）；仍判 UNLOCKED。解锁后至基准完成保持 D0/active，无回锁。
- **性能（8192³ cuBLAS 自建 harness，同二进制/库 cuBLAS 12.4.5.8、CUDA driver API 13020；前后各测两次；30 次中位，4096³ 预热 5 次；默认 165 W 无超频）**：

| 模式 | 锁前均值 TFLOPS | 锁后均值 TFLOPS | 均值比 |
| --- | ---: | ---: | ---: |
| FP16 A/B→FP16，FP32 累加 | 44.702 | 73.906 | **1.653×** |
| FP16 A/B→FP32，FP32 累加 | 44.387 | 65.040 | **1.465×** |
| BF16 A/B→BF16，FP32 累加 | 44.784 | 73.133 | **1.633×** |
| BF16 A/B→FP32，FP32 累加 | 44.005 | 65.344 | **1.485×** |
| TF32（FAST_TF32） | 22.047 | 36.766 | **1.668×** |
| FP32 SIMT 对照 | 13.421 | 13.587 | **1.012×** |

  锁后负载单次快照：`nvidia-smi` 132.9 W / 165 W、49 °C、SM 2745 MHz、显存 8751 MHz、util 100%（非全程采样）。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-643-body.md` | 11,775 | Issue 正文全文（中英双语） |
| `loader.log` | 71,960 | 完整 683 行 UEFI loader 日志 |
| `diag-first-run-redacted.txt` | 40,715 | 完整 `diag-unlock.py --bdf` 输出（仅移除 20 行 DISK/PART） |
| `compat-profile.json` | 14,540 | `collect_compat.py --redact-local` 生成档案 |
| `bench-results-redacted.json` | 10,643 | 四次基准完整 JSON（锁前/锁后各两次，仅替换 hostname） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件：`loader.log` https://github.com/user-attachments/files/37091256/loader.log ，`diag-first-run-redacted.txt` https://github.com/user-attachments/files/37091255/diag-first-run-redacted.txt ，`compat-profile.json` https://github.com/user-attachments/files/37091257/compat-profile.json ，`bench-results-redacted.json` https://github.com/user-attachments/files/37091258/bench-results-redacted.json 。

## 限制条件

- **A/B 环境存在混杂**：锁前加载旧内核模块 595.112.07（用户态 595.112.13）、Secure Boot ON、`DynamicPowerManagement=3`、临时 `power/control=on`；锁后 595.112.13、Secure Boot OFF、`DynamicPowerManagement=0`、`power/control=auto`；锁前 `nvidia-smi` 不可用所以无时钟/功耗采样。FP32 SIMT 对照仅 +1.2% 提示整体影响较小，但严格归因仍含这些变量。
- `CANARY partial` 与 Linux `power/control=auto` 为观察项，不影响本次 `UNLOCKED` 判定；无阻塞故障。
- 未验证 S3/S4、D3cold、多次冷启重放、长稳、34→36 SM OVR、FP8、其他驱动/发行版及该 harness 之外的负载；Secure Boot 关闭路线（未走 MOK）。
- 单卡、单机、单次引导；1 个 RECONF 切口未 OVR。

## 关联

- 同 `2803`：#51（RTX 4060 Ti 16GB Windows，tf32 +75% / fp16 +64% / bf16 +77%）、#88（ASUS B550M Windows，8192³ 44→70–73 TFLOPS）、#33（MSI B550M Windows，8192³ FP16 45.72→67.30 / BF16 46.06→69.00 / TF32 22.20→32.47）、#433（34 vs 36 SM / 175 W）；Linux + SB 链载：#422（rc6 其他卡）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` AD106 节；社区报告：`docs/community-reports{,.en}.md`。
