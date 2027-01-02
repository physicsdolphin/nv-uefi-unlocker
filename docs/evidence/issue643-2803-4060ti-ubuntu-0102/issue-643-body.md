### 工具版本 / Tool version

v2.3.0-rc7（官方 release，无本地修改；`nv-uefi-unlocker-v2.3.0-rc7.zip` SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`；`EFI/BOOT/BOOTX64.EFI` SHA-256 `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`；`v67-ad102-four-plm.bin` `fnv1a32=0x88990799`；`diag-unlock.py` 0.9.12）。

### GPU 与平台 / GPU and platform

- GPU：NVIDIA GeForce RTX 4060 Ti 16GB，`10de:2803`，SUBSYS `15007377`，BDF `0000:09:00.0`，VBIOS `95.06.34.00.70`；AD106 17/18 TPC = **34/36 SM**；显存 16380 MiB；165 W 功耗上限；无改卡/超频。
- CPU / 主板 / BIOS：AMD Ryzen 7 5800X（无核显）/ ASUS ROG STRIX B550-A GAMING / BIOS 3405 (2023-12-13)，30 GiB RAM。
- OS / 驱动：Ubuntu 26.04.1 LTS，kernel `7.0.0-56-generic`，x86_64；NVIDIA **595.112.13**（open kernel module 与用户态一致），`nvidia-smi` 正常，GSP active；`Secure Boot disabled`，lockdown `[none] integrity confidentiality`。
- 显示：dGPU 直连（DP-2、HDMI-A-1），单卡，无混合输出。
- 启动 / 固件：UEFI；ReBAR 开启（`diag-unlock.py` `[PASS] ReBAR ... aperture=16384 MiB live_idx=14`）；CSM 与 Above 4G Decoding 未单独记录；Secure Boot 路线为关闭 SB + 未签名 loader，未走 MOK。
- Linux RTD3：已写 `/etc/modprobe.d/nvidia-runtimepm.conf`（`options nvidia NVreg_DynamicPowerManagement=0x00`）并 `update-initramfs -u`。重启后 `/proc/driver/nvidia/params` 为 `DynamicPowerManagement: 0`；`disable-rtd3.sh --check` 报 `STATE: fixed in config (merged config pins DynamicPowerManagement=0)` 且 `live power/control: not forced to on`。sysfs 仍为 `power/control=auto`、`runtime_status=active`、`power_state=D0`，diag 对 auto 给出黄色 RTD3 提醒。约 5 分钟空闲加两次基准期间保持 D0，未观察到 D3cold。完整 inventory 见附件 `diag-first-run-redacted.txt`（仅移除了无关的 DISK/PART 行）。

### 操作过程 / Procedure

**摘要**：在 RTX 4060 Ti 16GB（`10de:2803`）/ ASUS ROG STRIX B550-A GAMING / Ryzen 7 5800X（无核显）/ Ubuntu 26.04.1（kernel `7.0.0-56-generic`，595.112.13 open module，Secure Boot OFF）上完成一次 U 盘人工确认解锁：EFI `ad102` 全链完成并经 FLR/POST-GOP 读回 `SS0=0x88888888` / `SS1=0x8`，成功交接 `\EFI\ubuntu\shimx64.efi`；OS `diag-unlock.py` 判定 `UNLOCKED (override values live)`（34/36 SM，ReBAR 16 GiB PASS，CANARY partial）；8192³ cuBLAS 两次 A/B 均值 FP16 1.65×、BF16 1.63×、TF32 1.67×，FP32 SIMT 对照 1.01×（+1.2%）。锁前为 595.112.07 + Secure Boot ON + DynamicPowerManagement=3（临时 `power/control=on`），锁后为 595.112.13 + Secure Boot OFF + DynamicPowerManagement=0（`power/control=auto`）；锁后读回与基准为同次启动。性能测试用自建 `cublas_bench`（从 Ubuntu 包本地解包的 cuBLAS 12.4.5.8，`cublas_version=120405`，CUDA driver API 13020；未装入系统；前后同一二进制/库）。

1. 制盘：在目标机用 release 的 `make-usbroot.sh` 生成 `ad102` 布局（10 个文件，约 20 MB）。制盘时旧内核模块为 595.112.07、用户态 595.112.13，版本不一致导致 `nvidia-smi` 不可用；maker 通过本机默认探测路径（含 `lspci` 回退）识别 `10de:2803 -> ad102`；`nvuu-stick.json` 记录 `families: ad102`、`markers: ["tx.ini"]`、`fw_source.route=badge`。
2. U 盘：hp x796w，3.7 GiB FAT32，GPT 单分区；写前为空，仅将分区类型改为 EFI System，未格式化。U 盘不是系统 ESP（系统 ESP 在内部盘，全程未写）；未修改 NVRAM BootOrder，未添加常驻启动项。写入的 10 个文件逐文件 SHA-256 校验通过。
3. 启动：BIOS 关闭 Secure Boot；重启按一次性启动菜单选择 U 盘（`UEFI: hp x796w ... Partition 1`）；确认界面按空格/回车继续（`tx.ini` unarmed，无自动执行 marker）；loader 完成后按 `\EFI\ubuntu\shimx64.efi` 交接回 Ubuntu，无 STOP/FAULT 或需要恢复的事件。
4. 进系统后在解锁后的同一次启动中执行只读验收：`post-boot-check.sh` 只读复制 U 盘 `loader.log`，并运行 `diag-unlock.py --bdf 0000:09:00.0`；随后执行解锁后基准。
5. 解锁前基准取自解锁前一次启动（Secure Boot ON、旧内核模块 595.112.07（用户态 595.112.13）、`DynamicPowerManagement=3`、临时 `power/control=on`，`nvidia-smi` 不可用但 CUDA/cuBLAS 正常）；解锁后基准取自上述解锁启动（595.112.13、Secure Boot OFF、`DynamicPowerManagement=0`、`power/control=auto`）。前后使用同一 harness / 库 / 尺寸 / 精度 / 功耗上限。

### EFI 执行结果 / EFI execution result

`loader.log`（683 行）中 `STOP` / `FAULT` / `ERROR` / `WARN` 计数均为 0。关键读回：

```text
TX: ===== target 1/1: 10de:2803 @ 0000:09:00.0 =====
TX: device 10de:2803 -> asset family 'ad102'
TX: payload fnv1a32=0x88990799 matches the pinned image (ad102)
POST-BOOT: FEAT_PLM=0xffffffff SS0=0x40026070 SS1=0x3
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x00100180) READOUT_0 0x823814=0x00000233->0x00000300
POST-FLR selectors: ss0=0x88888888 ss1=0x8
POST-FLR: verified (selectors survive AON)
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
CHAIN: chain-target.txt pins '\EFI\ubuntu\shimx64.efi'
CHAIN: pinned loader found ... \EFI\ubuntu\shimx64.efi
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```

所有 ad102 资产加载字节数完整；v67 payload 为 64,000 字节并与钉扎 `fnv1a32=0x88990799` 一致；EFI 阶段 FLR 与 GOP 重建后选择器都在，canary intact；完整日志见附件。

### 系统内验证 / In-OS verification

- 正常进入 Ubuntu 桌面，`nvidia-smi` 恢复：驱动 `595.112.13`，16380 MiB，165 W 上限，GSP active。
- `diag-unlock.py`（0.9.12）只读结果（完整输出见附件）：
  - `0x0082381c (SS0) = 0x88888888`
  - `0x00823820 (SS1) = 0x00000008`（低半字节 `0x8`）
  - `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`
  - `[PASS] TPC scan: active=17/18 TPC = 34/36 SM (AD106; 3 GPC x 6 TPC x 2 SM)`；1 个 RECONF，未执行 `--ovr-race`
  - `[PASS] ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)`
  - **`VERDICT: UNLOCKED (override values live)`**
  - `CANARY: partial`：`CANARY_A/B = 0x0164c0de/0x016a4619`（EFI 阶段为 intact `0x0164c0de/0x0165cafe`；diag 提示可能为 devinit 改写或窄域复位）。verdict 仍为 UNLOCKED；未做长期稳定性测试。
- 解锁后至基准完成保持 `power_state=D0`、`runtime_status=active`，未观察到回锁。

### 原始证据 / Raw evidence

附件（本次启动原始输出）：

- `loader.log` — 完整 683 行，71,960 B，SHA-256 `24e49c634bfa40655c9cdc3d28637d23793e74092db5ab2502ab97be2402a875`（未修改；已检查不含用户名/主机名/网络信息，但含启动项与卷签名）
- `diag-first-run-redacted.txt` — 完整 `diag-unlock.py --bdf 0000:09:00.0` 输出，仅移除 20 行无关的 `DISK:`/`PART:` 存储清单，SHA-256 `e3cacbc272b6feb864625e867e30c36e1638233b3693c6dfb41a85a3bdce3db5`
- `compat-profile.json` — `collect_compat.py --redact-local` 由上述两份文件生成，SHA-256 `9bb4521e0b1146b81997a119b2c6b13e64b6aff59e560fcc1addc68f81560e77`
- `bench-results-redacted.json` — 四次基准完整 JSON（锁前/锁后各两次），仅将 hostname 替换为 `<redacted>`，SHA-256 `9dd96c63d3fc4543f4f8ebda4028980e0b3f6c577f2c0a8d412a5c1a6757a090`

[loader.log](https://github.com/user-attachments/files/37091256/loader.log)
[diag-first-run-redacted.txt](https://github.com/user-attachments/files/37091255/diag-first-run-redacted.txt)
[compat-profile.json](https://github.com/user-attachments/files/37091257/compat-profile.json)
[bench-results-redacted.json](https://github.com/user-attachments/files/37091258/bench-results-redacted.json)

### 性能对比 / Performance comparison

**条件与方法**：前后相同自建 cuBLAS benchmark（CUDA Driver API events；cuBLAS 12.4.5.8，`cublasGemmEx`），`N=8192` 方阵，A/B 全 1.0，β=0；每模式先 4096³ 预热（5 次计时，warmup 3），再 warmup 8 + 计时 30 次取中位数；所有模式 `C[0]` 读回正确。默认 165 W 功耗上限，无超频，桌面轻载。锁前与锁后各测两次；锁后基准与系统内读回属于同一次启动（读回先于基准采集）。锁前环境：595.112.07 内核模块、Secure Boot ON、`DynamicPowerManagement=3`、临时 `power/control=on`；锁后环境：595.112.13、Secure Boot OFF、`DynamicPowerManagement=0`、`power/control=auto`。

**结果（TFLOPS，30 次中位数）**：

| 模式 | 锁前 #1 | 锁前 #2 | 锁后 #1 | 锁后 #2 | 锁前均值 | 锁后均值 | 均值比 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| FP16 A/B → FP16，FP32 累加 | 44.801 | 44.604 | 73.494 | 74.318 | 44.702 | 73.906 | **1.653×** |
| FP16 A/B → FP32，FP32 累加 | 44.379 | 44.395 | 64.427 | 65.652 | 44.387 | 65.040 | **1.465×** |
| BF16 A/B → BF16，FP32 累加 | 44.758 | 44.810 | 73.054 | 73.213 | 44.784 | 73.133 | **1.633×** |
| BF16 A/B → FP32，FP32 累加 | 43.664 | 44.346 | 64.851 | 65.837 | 44.005 | 65.344 | **1.485×** |
| TF32（FAST_TF32） | 22.119 | 21.974 | 36.756 | 36.776 | 22.047 | 36.766 | **1.668×** |
| FP32 SIMT 对照 | 13.460 | 13.382 | 13.625 | 13.549 | 13.421 | 13.587 | **1.012×** |

- 已知差异：锁前加载旧内核模块 `595.112.07`（用户态 595.112.13）、Secure Boot ON、`DynamicPowerManagement=3`、临时 `power/control=on`；锁后加载 `595.112.13`、Secure Boot OFF、`DynamicPowerManagement=0`、`power/control=auto`；锁前因 `nvidia-smi` 不可用未采集时钟/功耗。FP32 SIMT 对照仅 +1.2%，提示重启/驱动/电源管理配置差异的整体影响较小，但严格归因仍含这些混杂因素。
- 锁后一次负载快照（非全程采样）：`nvidia-smi` 132.9 W / 165 W 上限，49 °C，SM 2745 MHz，显存 8751 MHz，GPU util 100%。

### 限制条件与相关记录 / Limitations and related reports

- 相关记录：#51（RTX 4060 Ti 16GB 2803 / Windows，4096³ TF32 +75%、FP16 +64%、BF16 +77%）、#88（ASUS B550M + 4060 Ti 16GB / Windows，8192³ 44→70–73 TFLOPS）、#33（MSI B550M + 4060 Ti 16GB / Windows，8192³ FP16 45.72→67.30、BF16 46.06→69.00、TF32 22.20→32.47）、#433（同卡 34 vs 36 SM / 175 W）、#422（Linux + Secure Boot chainload rc6，其他卡）。
- 本报告新增：官方 `v2.3.0-rc7` 在 Linux / Ubuntu 26.04（kernel 7.0、595.112.13 开源内核模块）上的 `2803` 16GB 实测；ASUS ROG STRIX B550-A（无核显，dGPU 直连）样本；Secure Boot OFF + 未签名 U 盘 loader + `chain_target = \EFI\ubuntu\shimx64.efi` 的完整 EFI 交接；同机 8192³ 双重复 A/B（FP16/BF16 各两种输出精度 + TF32 + FP32 SIMT 对照）；以及 Linux RTD3 `DynamicPowerManagement=0` 但 `power/control=auto` 的实测观察。
- 未验证：S3/S4 睡眠/休眠、D3cold、多次冷启动重放、长时间浸泡、34→36 SM OVR、FP8、其他驱动/发行版、以及本 harness 之外的 CUDA/cuBLAS 负载。
- 备注：`CANARY partial` 与 Linux `power/control=auto` 是观察项，不影响本次 `UNLOCKED` 判定；没有阻塞性故障。解锁易失，冷启动/断电后需重放 U 盘。
