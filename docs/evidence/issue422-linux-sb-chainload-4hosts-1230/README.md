# Issue #422 — Linux + Secure Boot + systemd-boot 链式交接：4 台桌面机 / 6 张卡（RTX 3090、2× RTX 3060 Ti、3× RTX 4060）rc6 SS + Quadro 默认开启

来源：[issue #422](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422)（2026-12-30T00:00:03Z 报，报告者 `reverb256`）
原始（报告者脱敏）证据 gist：<https://gist.github.com/reverb256/5980c50ffc03de043a11b971257b54dd>
归档日期：2026-12-30（2026-12-31 补录评论 8211797678、8212965932）

## 结论先行

- **4 台 Linux 桌面主机、6 张 GPU** 在 **Secure Boot 开启（各机本地 sbctl `db` 密钥签名，Route A）**、Omarchy / kernel `7.3.11-2-omarchy`、NVIDIA open `620.85.02`（GSP active）、systemd-boot `262.2-1-omarchy` 上，用未改动的 **v2.3.0-rc6 TX loader** 一次性完成事务并链回 `\EFI\systemd\systemd-bootx64.efi`：
  - 所有 6 卡：`FINAL: transaction complete, all DMA released, bridge BME restored`；`POST-BOOT: FEAT_PLM=0xffffffff`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 … feat_plm=0xffffffff … canary=intact(0x0164c0de/0x0165cafe) … ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；各机 `phase=committed`、`last_verify.ok=true`，fresh `/boot/loader.log`，0 条 REFUSED/FAILED/ERROR/CRITICAL。
  - **rc6 默认 Quadro override 开启**，6 卡全部读回：`QUADRO 0x823808=0x03900888`（写前值 A `0x00000283`；B `0x00100282`；C `0x00100083`/`0x01100281`/`0x00100181`；D `0x01100080`），`READOUT_0 0x823814=0x00000233->0x00000300`，`POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`。
  - `chain_target_disk` 在 **双 ESP 的 host D** 上把扫描从 3 个 SimpleFileSystem 卷收窄到 1 个（`1 of 3 volume(s)`），A–C 为 `1 of 1`；随后 `LoadImage ok` / `StartImage enter`。
- **系统内验证只做到“正常引导 + 驱动枚举”**，**没有 in-OS 寄存器读回**：`diag-unlock.py`（rc6 release asset）读完 inventory / PCI ReBAR caps / power 后停在 `BAR0 unavailable: [Errno 1] Operation not permitted`。**2026-12-30 补录（评论 8211797678）已隔离根因**：Secure Boot ON 且内核配置 `CONFIG_LOCK_DOWN_IN_EFI_SECURE_BOOT=y` 强制进入 integrity lockdown，PCI sysfs resource `mmap` 路径的 `LOCKDOWN_PCI_ACCESS` 检查返回 `EPERM`（与 `CONFIG_IO_STRICT_DEVMEM` 的 `EINVAL` 不同）；报告者在 host B 实测 `lockdown=none iomem=relaxed` 仍无法覆盖、`/sys/kernel/security/lockdown` 仍为 `[integrity]`；连用本机已登记 `db` 密钥签名的测试模块也被拒绝（内核只信内建模块签名密钥，`insmod: Key was rejected by service`）。详情见 [#435](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/435)。
- **重复重启/入口（评论 8212965932）**：A/B 多次普通重启均落到 NVUnlock entry（`BootCurrent`=NVUnlock、BootOrder 首位），每次 fresh `loader.log` 都 `phase=committed`、`DPM=0`、telemetry 绿；C 首次普通重启跳过 NVUnlock——AMI Aptio V 5.13 的 `FQ0001` quirk 在 POST 重置 `BootOrder` 为 `DefaultBootOrder`，新项总排末尾，`fix-bootorder`（新建再删旧项）也未粘住（新 `Boot0001` 仍最后，drift counter / `bootorder_renumber.failed` 如实记录）。C 的 workaround：`efibootmgr -n 0001` 设 `BootNext` 可靠生效；boot 后 unit（`After=omarchy-gpu-unlock-autocommit.service`，因 repair service 会清 `BootNext`）在每次启动后重新 arm `BootNext`，下一次 `systemctl reboot` 也走 NVUnlock（3 targets），但固件每 boot 在 repair unit 前重置 `BootOrder`，`bootorder_drift.count` 仍递增。D 未重启；D 首轮日志未保留。
- **RTD3 差异**：初始快照 A、D 的 `diag-unlock.py` 报 `DynamicPowerManagement=3`（idle D3cold 可能清除易失态，#9，未实测）；B、C 为 `NVreg_DynamicPowerManagement=0x00` 且 `power/control=on`。**2026-12-30 补充评论更新**：`NVreg_DynamicPowerManagement=0x00` 现已在 **A、B、C** 生效；D 的该设置已 staged、待报告者下次重启生效。
- **基准/正确性（2026-12-30 补充评论）**：用未改动的 rc6 TX build 跑 `nvu-bench --n 8192 --iters 7`（cuBLAS GEMM，FP16/BF16/TF32/FP32；3 次 warmup、7 次 median；计时前先做 N=256 对 double 参考的正确性检查），**5 张卡（A、B、C×3）四种精度正确性全 PASS**；D（RTX 3090）因是报告者桌面并承载在跑推理任务**未测**。该数据是 cuBLAS、非 PyTorch；**无锁定态 A/B 基线**，C 因矿卡 profile 把显存锁 810 MHz（A/B 为 5001 MHz）而不可与 A/B 横比。

## 平台与身份

| Host | CPU / 主板 / BIOS | GPU（PCI ID）@ BDF | VBIOS | 固件入口 |
|---|---|---|---|---|
| A | Ryzen 7 1700 / ASRock B450M-HDV R4.0 / P4.80 (08/03/2021) | RTX 4060 `10de:2882`（AD107）@ `0000:08:00.0` | `95.07.31.00.3F` | NVUnlock entry 0000，BootCurrent 0000 |
| B | Ryzen 9 3900X / Gigabyte X470 AORUS ULTRA GAMING-CF / F64a (02/09/2023) | RTX 3060 Ti `10de:2486`（GA104）@ `0000:0a:00.0` | `94.04.38.80.6B` | NVUnlock entry 0001，BootCurrent 0001 |
| C | i5-9500 / MSI B360-F PRO (MS-7B25) / 1.C0 (07/10/2024) | RTX 3060 Ti `10de:2486` @ `0000:01:00.0`；RTX 4060 `10de:2882` @ `0000:0b:00.0`；RTX 4060 `10de:2882` @ `0000:0d:00.0` | `94.04.38.80.6B` / `95.07.31.00.3F` ×2 | NVUnlock entry 0006，BootCurrent 0006 |
| D | Ryzen 9 5950X / MSI MAG X570 TOMAHAWK WIFI (MS-7C84) / 1.K1 (09/10/2025) | RTX 3090 `10de:2204`（GA102）@ `0000:2d:00.0` | `94.02.42.80.C2` | NVUnlock entry 0000，BootCurrent 0000 |

- 单卡机：A、B、D；三卡机：C。无 hybrid、无 eGPU；**显示连接未记录**（因此 A/B/D 是否由 dGPU 持有 console 未确认）。Host D 有两个 ESP（loader 看到 3 个 SimpleFileSystem 卷），A–C 各 1 个。
- 工具哈希：release zip `nv-uefi-unlocker-v2.3.0-rc6.zip` SHA-256 `d5791793de5dd36eee5cfc8e539c4330c2cea7a3aad8136addcc870b05dabb7c`；loader `BOOTX64.EFI.2.3.0-rc6` SHA-256 `2fae1de296e2893abf3449875ff8a752cf6bb6e105afe693b906d12f354a67af`；`diag-unlock.py`（rc6 asset）SHA-256 `ede1fdc72203aeff2c0f8fde02df686f4df6310f6aa11ec44f380b928eed2b27`。loader 用各机 sbctl `db` 私钥签名；同 ESP 保留 `v2.2.1` rollback 布局；未改 loader/payload。
- 入口：本地 `omarchy-gpu-unlock` 辅助脚本按钉版 rc6 布局安装到 `\EFI\nvunlock\BOOTX64.EFI`（active ESP），建固件项 `NVUnlock`；每机重启一次；回滚布局 `\EFI\nvunlock\v2.2.1-rollback`。直接 systemd-boot 链式交接，**不用 shim**（shim ≥16 GOP #407 / PR #408 不适用）。

## 共同 `tx.ini` 与 EFI 结果

A–D 使用相同键，仅 `chain_target_disk` 值不同（各机 active ESP GPT 分区 GUID，日志中已脱敏）：

```ini
i_know_what_i_am_doing = 0
chain_target = \EFI\systemd\systemd-bootx64.efi
chain_target_disk = <active ESP GPT partition GUID>
output = ultrafast
console = off
```

`quadro` 未设置（rc6 默认 ON）；`rebar` 未设置。`output=ultrafast`、`console=off`：无 loader 屏幕，但仍写文件日志。

- 6 卡事务：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0` → selector `SS0=0x88888888 SS1=0x8` → Quadro override → `POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300` → `FINAL: transaction complete…` → HANDOFF（canary intact）。
- Host D 首轮无 `chain_target_disk` 时，loader 先命中另一 ESP 的 `\EFI\systemd\systemd-bootx64.efi`，Secure Boot 下 `LoadImage` 报 `ACCESS_DENIED`；加 `chain_target_disk`（#347）后成功。**该首轮原始日志未保留**（重装覆盖 `/boot/loader.log`），此项仅报告者文字说明。
- `POST-BOOT` 后所有卡 `SS0=0`、`SS1=0` 是 factory 读回（selector 之前），不是失败；selector 之后才变为 `0x88888888/0x8`。

## 系统内验证与边界

- 4 机均经 systemd-boot 正常进入 Linux，Secure Boot 保持 enabled；`nvidia-smi` 列出预期 GPU（A 1、B 1、C 3、D 1），驱动 `620.85.02`。
- **in-OS BAR0 读回未完成（根因已隔离，评论 8211797678）**：`diag-unlock.py` 输出 `BAR0 unavailable: [Errno 1] Operation not permitted`。dmesg：`Lockdown: python3: direct PCI access is restricted; see man kernel_lockdown.7`；`/sys/kernel/security/lockdown` 为 `none [integrity] confidentiality`。内核配置 `CONFIG_SECURITY_LOCKDOWN_LSM=y`、`CONFIG_LOCK_DOWN_IN_EFI_SECURE_BOOT=y`、`CONFIG_LOCK_DOWN_KERNEL_FORCE_NONE=y`、`CONFIG_STRICT_DEVMEM=y`、`CONFIG_IO_STRICT_DEVMEM=y`。根因=`LOCKDOWN_PCI_ACCESS` 在 PCI sysfs resource mmap 路径返回 `-EPERM`（不是 #246 的 `iomem_is_exclusive` `-EINVAL`）；该检查不依赖驱动是否绑定，故 driver-unload 读也会同样失败（报告者为不打断桌面未重测）。Host B 改为 `lockdown=none iomem=relaxed` 重启后 Secure Boot 仍开、`/proc/cmdline` 含两参数，但 sysfs lockdown 仍显示 `[integrity]`、同一 `mmap` 仍 EPERM（随后恢复入口）。报告者用本机已登记 `db` 密钥签名的测试模块也被拒（`insmod: Key was rejected by service`，dmesg `Loading of module with unavailable key is rejected`，内核只信内建模块签名密钥）。详见 [#435](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/435)；工具/FAQ 已针对 EPERM 更新提示（commit `443c1109`）。**SS/Quadro 是否活过驱动 init 和 RTD3 未有系统内读回证据**。
- **RTD3**：初始快照 A/D `DynamicPowerManagement=3`（运行时 D3 允许）、B/C `NVreg_DynamicPowerManagement=0x00` + `power/control=on`；2026-12-30 评论更新（8211797678 / 8215180081）为 **A/B/C 均为 `NVreg_DynamicPowerManagement=0x00` 生效**：A 已重建 initramfs 并重启（`phase=committed`），D 的同一 option 已写入 `/etc/modprobe.d/nvidia.conf` 但 initramfs rebuild + reboot 仍待 operator 桌面；D 的 idle D3cold 风险仍未实测。
- **基准/正确性（补充评论）**：`nvu-bench --n 8192 --iters 7` 为 cuBLAS GEMM（FP16/BF16/TF32/FP32），3 warmup + 7 次 median；N=256 对 double 参考检查在计时前运行。结果（TFLOPS median）：

| alias | GPU | PCI | FP16 | BF16 | TF32 | FP32 |
|---|---|---|---:|---:|---:|---:|
| A | RTX 4060 8 GB | `0000:08:00.0` | 35.48 | 36.33 | 20.99 | 7.36 |
| B | RTX 3060 Ti | `0000:0a:00.0` | 51.81 | 55.78 | 29.54 | 12.16 |
| C | RTX 3060 Ti | `0000:01:00.0` | 5.35 | 12.21 | 3.10 | 7.87 |
| C | RTX 4060 8 GB | `0000:0b:00.0` | 5.73 | 5.73 | 3.05 | 2.41 |
| C | RTX 4060 8 GB | `0000:0d:00.0` | 5.73 | 5.73 | 3.04 | 2.41 |

  - 正确性：FP16/BF16/TF32/FP32 在以上 5 张卡全部 PASS。
  - 限制：C 运行矿卡 profile，显存锁 810 MHz（A/B 5001 MHz），其 GEMM 数字受显存时钟限制、不能与 A/B 比较；D（RTX 3090，`0000:2d:00.0`）是桌面推理工作机，未 benchmark（仅 loader log + telemetry 验证解锁）；这是 cuBLAS 而非 PyTorch；**无锁定态同负载 A/B**，不能算解锁增益倍数。
- **重复重启/入口（评论 8212965932）**：A/B 普通重 boots 仍落 NVUnlock entry（`BootCurrent` = NVUnlock，BootOrder 首位），fresh `loader.log` 含 `HANDOFF-OUT`、`phase=committed`、`DPM=0`、telemetry `loader_current_boot=1 / transaction_complete=1 / chainload_failed=0 / targets_unlocked=1 / card_unlocked=1`。C 首次重启跳过 NVUnlock：AMI Aptio V 5.13 `FQ0001` quirk 在 POST 把 `BootOrder` 重置为 `DefaultBootOrder`；新 boot entry 追加在末尾，`fix-bootorder` 新建的 `Boot0001` 仍排在 `DefaultBootOrder` 最后（`0002,0004,0000,0001`），下次普通 boot 仍去 0002，drift counter 与 `bootorder_renumber.failed` 如实记录。C workaround=`BootNext`（`efibootmgr -n 0001`；boot 后 unit 在 repair service 清 `BootNext` 后重 arm），3 targets 全部 fresh log + telemetry 绿；固件每 boot 在 repair unit 前仍重置 BootOrder，故 `bootorder_drift.count` 持续递增。D 自 rc6 首启后未重启，D 首轮日志未保留（报告者可复现 #347 的 redacted capture）。
- **Linux 特定证据**：`diag-unlock.py --inventory` 的 `PLATFORM: Secure Boot = unknown`（Linux 侧未识别 SB 状态），报告者另行确认固件中 SB enabled、使用本地 sbctl 密钥；`compat.json`/`inventory.txt` 为对应只读快照。
- 未做：锁定态性能 A/B、D 的 benchmark、多日长稳/睡眠/S3/S4、重复冷启全矩阵、ReBAR arm、display connection 记录、旧/新 loader 对照；in-OS BAR0 读回仍缺。
- 报告者脱敏声明：hostname、username、partition GUID 已移除，其它内容不变；本档复核未发现邮箱/用户目录路径/真实姓名；`gist-files.tsv` 中保留公开 GitHub handle `reverb256` 与 gist raw URL。

## 归档文件与哈希

原始 gist（16 个文件，按 host a–d × loader.log / inventory.txt / compat.json / nvidia-smi.csv）已原字节归档；`gist-files.tsv` 为下载时的文件名/大小/raw URL 清单，`issue-422-body.md` 为 issue 正文快照。

| 文件 | SHA-256 |
|---|---|
| [`host-a-loader.log`](host-a-loader.log) | `054f3488e5abe49f545aceccc06ee71bf31345b69e8e7ed9390c0e70502155ec` |
| [`host-a-inventory.txt`](host-a-inventory.txt) | `f01b26a9ab92e1b387e1c2e531b16d498a040b34d4f6456413cd0e236007cf0b` |
| [`host-a-compat.json`](host-a-compat.json) | `88f4873a1cd9a1b31fc9cb9d3cf2761f6eeb51d3502905f5c5874f32cea36daa` |
| [`host-a-nvidia-smi.csv`](host-a-nvidia-smi.csv) | `c8f1dd9d712ec1ac8be607bf115c7c0cb574c238aa62a5eaad2598baab0236bb` |
| [`host-b-loader.log`](host-b-loader.log) | `683a73be30d636f1ec3cb57c206c27859eed15b926651f7c00b7d6da11c3d1d0` |
| [`host-b-inventory.txt`](host-b-inventory.txt) | `7decdb19644563de88883e1298d88b5ef1f7a222a8f937f64bbd8f9bbb16f1c2` |
| [`host-b-compat.json`](host-b-compat.json) | `cdd7c9702af3f84fe0ab9bca7bd34fafd76ce400827dfac4b812d70a0139e1c4` |
| [`host-b-nvidia-smi.csv`](host-b-nvidia-smi.csv) | `750e9fe7a9373773aa97cfa44e8994294778dd92de21fa1acd40786d192a5da7` |
| [`host-c-loader.log`](host-c-loader.log) | `fc9450e3206c64f11f19e1c22b285327402a0a15a067037e3af2abba238e63d1` |
| [`host-c-inventory.txt`](host-c-inventory.txt) | `0adf177107dc041c455c5d1b061cc23dec949b8524cf6db24ad64a5733710ae3` |
| [`host-c-compat.json`](host-c-compat.json) | `78e0a44a0c30a32245794fb6e466f77a058c637b98a1dfa88833cb426167f3d7` |
| [`host-c-nvidia-smi.csv`](host-c-nvidia-smi.csv) | `2de209c409d303329966b29d8fde0ada0916f09d03a5a38c042088e90a0b12b5` |
| [`host-d-loader.log`](host-d-loader.log) | `a621df0e38bdb1917a9c45c33ac1c641eff0fd6f76067088a137074b5ff1b48e` |
| [`host-d-inventory.txt`](host-d-inventory.txt) | `df7eb418c39bc9806edefb95a2b216ba47330a6161043c4b1b0bab2bc27501cc` |
| [`host-d-compat.json`](host-d-compat.json) | `b1efc916fccc250a1fb8cec7a998d4248a632ac552fdd4455a46ee1b03cdb37e` |
| [`host-d-nvidia-smi.csv`](host-d-nvidia-smi.csv) | `671b071bba269513c5b877600970b2f7e279c27061a4d013f3d2af14d169e68e` |
| [`gist-files.tsv`](gist-files.tsv) | `dbe0bdb31914f4f865b09a1aa6448a8a7a04e49f8a4f9551c8206e3f0d901d75` |
| [`issue-422-body.md`](issue-422-body.md) | `5b29e8ef1ec386f1aa5cebb87f835b37468f07243a2f9d84ee926ade8c224e30` |
| [`comment-8211797678.md`](comment-8211797678.md) | `1f03e7ec9849b4b39583bd7c9c820eca984da50444f14074a7707bab16ecc7a8` |
| [`comment-8212965932.md`](comment-8212965932.md) | `3dcff7e48106aee9f8e8204bce7a545db648ee9122ab9aff6280d981fc27302e` |
| [`comment-8215180081.md`](comment-8215180081.md) | `7aa9ce647bc8e865a294476271cc04f8a50dfd8ff5ca23ed2627df2279948e7b` |

`SHA256SUMS.txt` 覆盖上述 21 个文件（不含 README/SHA256SUMS 自身）。评论正文另在 issue 页：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422#issuecomment-8211797678>、<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422#issuecomment-8212965932>、<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422#issuecomment-8215180081>。

## 关联

- #347（`chain_target_disk` 需求）、#370（Linux 内部分区 BootNext）、#391（Linux CachyOS 4060 Ti）、#401（4060 Ti 16GB）、#124（4060 桌面 Windows）、#423（同报告者紧随的 TX chainload 失败日志 bug）。
- 本次无共享文档改动；社区记录/兼容性草稿见 triage 报告。
