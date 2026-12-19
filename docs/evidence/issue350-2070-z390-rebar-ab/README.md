# Issue #350 — RTX 2070（TU106 `1f02`）+ ASUS PRIME Z390-A：v2.3.0-rc3 ReBAR 8192 MiB + 解锁，全链日志 + 锁定/解锁 A/B（#335 修复的完整确认）

来源：[issue #350](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/350)（2026-12-18 报）
归档日期：2026-12-19

## 结论先行

- 报告者 `comfiestsofa`（即 [#335](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/335) 的同机报告者）在官方 **v2.3.0-rc3** 上完成 **ReBAR 8192 MiB + 张量解锁**，并补上锁定/解锁双态 ssdiag、完整 740 行 `loader.log`、`bench_v2` 与 `clamp_eval` A/B；`reconnect = on` 也通过。
- 平台/卡与 #335 一致（RTX 2070 `10de:1f02`，SUBSYS `37341462`，VBIOS `90.06.18.40.27`，ASUS PRIME Z390-A BIOS 2004 + i9-9900KF），但工具从 #335 的 rc1/rc2 前进到 rc3；本条是 Stage B 修复后带完整锁态对照与性能数据的确认轮。
- 安装方式为内部 SATA SSD 末尾的 FAT32 分区 `U:/`（`make-usbroot.ps1 -Family all -InstallTo "U:/"`），不是外部 U 盘；Windows 仍从原磁盘正常引导。

## 平台与身份

| 项 | 值 |
| --- | --- |
| GPU | NVIDIA GeForce RTX 2070 8 GB，TU106 `10de:1f02`，SUBSYS `37341462`，BDF `01:00.0`，VBIOS `90.06.18.40.27`，36 SM（clamp_eval `sm_count=36`），usable FB 8192 MiB |
| 主机 | Intel Core i9-9900KF + ASUS PRIME Z390-A（AMI BIOS `2004`，2021-11-02），32 GB（4×8 GB Corsair DDR4-3200） |
| OS / 驱动 | Windows 10 22H2 `19045.7943`；NVIDIA 621.47 DCH（`32.0.16.2147`），**GSP 模式**（`EnableGpuFirmware = 1`）；`EnableRuntimePowerManagement = 0`（suppressed） |
| 平台设置 | Secure Boot off、CSM off、BIOS ReBAR enabled、Above 4G Decoding enabled；`reconnect = on`（tx.ini 保留注释掉的 `# reconnect = off`） |
| 工具 | 官方 **v2.3.0-rc3**（build `Fri 2026-12-18 18:01:32 +08:00`）；`sudo pwsh make-usbroot.ps1 -Family all -InstallTo "U:/"` |
| 启动布局 | 在 OS 内建 SATA SSD 末尾新建 FAT32 分区 `U:/`；不从外部 U 盘启动 |

`tx.ini`：

```ini
i_know_what_i_am_doing = 5
output = normal
rebar = auto
rebar_realloc = best-effort
rebar_then_tx
reconnect = on
# reconnect = off
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```

## EFI 全链读回（完整 `loader.log`，740 行，默认 log-commit=0）

- 冷态/枚举：BAR1 base `0x4050000000`，256 MiB（idx 8）；ReBAR cap 256/128/64M。
- 规划：`REBAR-AUTO: usable FB 8192 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 13, advertise field 7 (aperture 8192 MiB...)`；`PLATFORM-FIT ... fits=false limit=WindowTooSmall (base 0x4050000000 factor 0x10000000)`，`PLATFORM-FIT-OS ... fits=true enforceable=true place_base=Some(283467841536)`（Stage B 重定位依据）。
- Stage B `best-effort` **Expand**：`expanding parent pf [0x4050000000..0x40ffffffff] -> [0x4200000000,0x44020fffff], moving BAR1 0x4050000000 -> 0x4200000000`；迁移 3 个 sibling BAR（`0x4060000000→0x4400000000`、`0x4062000000→0x4402000000`、`0x4062040000→0x4402040000`），读回 OK；`placed base=0x4200000000 aperture=0x200000000 live window=... expanded=true contained=true`。
- XVE pair：`0x88610` `0x00000000→0x00000b80`；`0x88bc0` `0x00000801→0x00000d01`（BAR1 size_idx 13）读回 OK；`FINAL mask 0x0003fc00 -> 0x0003fc00`。
- TX：`v67-tu10x-four-plm.bin` 64000 B；`payload fnv1a32=0xeaaacf5a` 与 pinned image 匹配。
- FWSEC：`WPR2 UP lo=0x1ffe000 hi=0x1ffee00`；GSP-HALT 166 ms；`WPR2 verified`。
- BOOTER：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0`；shape B → `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`stock signature restored`；`FLR skipped`；`CANARY-SET 0x0164c0de/0x0165cafe`。
- 显示/交棒：`NATIVE-GOP: LoadImage ok`（1024×768）；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x01fec000 WPR2_HI=0x0 CANARY=intact`；`FINAL`；`HANDOFF-OUT ... tu10x:unlock=true`；`CHAIN-BOOT: firmware's first Windows target = [1] Boot0000` → `StartImage enter`。

## 系统内读回（ssdiag 0.8.33）

| 项 | 锁定态（另一次 boot） | 解锁态（同次 boot） |
| --- | --- | --- |
| 判定 | `VERDICT [turing]: NOT_UNLOCKED` | `VERDICT [turing]: UNLOCKED (override values live)` |
| Canary | `0x00000000/0x00000000 -> cleared` | `0x0164c0de/0x0165cafe -> intact` |
| Turing FEAT | PLM `0xffffff8f` closed；SS0 `0x00000000`；SS1 `0`；READOUT `0x00400080` | PLM `0xffffffff` OPEN；SS0 `0x88888888`；SS1 `0x8`；READOUT `0x00000000` full speed |
| BAR1 | `256 MiB (size_idx 8)` base `0x4050000000`；bridge PF `0x4050000000-0x40ffffffff` | `8192 MiB (size_idx 13)` base `0x4200000000`；bridge PF `0x4200000000-0x44ffffffff` |
| 平台 | `PLATFORM-REBAR ... usable FB 8192 MiB ... target pair 13/7` | `PLATFORM-FIT base factor 0x200000000 -> ceiling 8192 MiB (size_idx 13), fits=true` |
| RTD3 | `EnableRuntimePowerManagement = 0 (suppressed)` | `EnableRuntimePowerManagement = 0 (suppressed)` |

GPU-Z 2.72.0 Advanced → PCI Resizable BAR 截图（附件 `image.png`）：Resizable BAR **Enabled**，GPU Hardware Support / Above 4G Decode / Resizable BAR enabled in BIOS / CSM disabled / Boot from GPT / 64-Bit OS / Windows UEFI / Graphics Driver Support 全 Yes；BAR0 16 MB、**BAR1 8192 MB**、BAR2 32 MB。

## 性能 A/B（torch 2.16.0+cu135 / CUDA 13.5，跨 boot）

**bench_v2（4096²，3 预热 + 400 次，中位）**

| 精度 | locked | unlocked | 变化 | SM clock med/peak (MHz) | power med/peak (W) |
| --- | ---: | ---: | ---: | ---: | ---: |
| FP16 | 4.40 ms / 31.22 TFLOPS | 2.82 ms / 48.70 TFLOPS | **+56.0% (1.56×)** | 1845/1860 → 1605/1860 | 199/200 → 174/201 |
| BF16 | 31.24 ms / 4.40 TFLOPS | 31.54 ms / 4.36 TFLOPS | ~0.99× | 1800/1860 → 1785/1860 | 201/202 → 201/202 |
| TF32 | 18.08 ms / 7.60 TFLOPS | 18.08 ms / 7.60 TFLOPS | 1.00× | 1725/1845 → 1725/1845 | 197/198 → 196/198 |
| FP32 | 18.16 ms / 7.57 TFLOPS | 18.14 ms / 7.58 TFLOPS | ~1.00× | 1710/1845 → 1710/1845 | 196/198 → 196/197 |

**clamp_eval（8192²）**

| Case | locked TFLOPS | unlocked TFLOPS | 比值 | clock locked → unlocked (MHz) | ratio_of_full locked → unlocked |
| --- | ---: | ---: | ---: | ---: | ---: |
| fp16_fp16acc | 52.13 | 52.16 | 1.001× | 1620 → 1612.5 | 0.873 → 0.877 |
| fp16_fp32acc | 32.47 | 51.02 | **1.571×** | 1800 → 1590 | 0.979 → 1.741 |
| bf16_fp32acc | 4.33 | 4.33 | 1.00× | 1770 → 1770 | — |
| tf32_fp32acc | 7.69 | 7.68 | 0.999× | 1725 → 1725 | — |
| int8 | 25.19 | 25.09 | 0.996× | 1672.5 → 1665 | 0.204 → 0.204 |
| fp32_control | 7.69 | 7.68 | 0.999× | 1725 → 1725 | — |

**读法**：增益只落在 `fp16_fp32acc`（bench_v2 +56.0%，clamp_eval 1.57×），时钟中位反而从 1845/1800 降到 1605/1590 MHz（反向时钟证据）；`fp16_fp16acc`、BF16/TF32/FP32、INT8 全平。200 W 功耗墙（`power_limit` 199.50 W / max 200.00 W）未动；`fp16_fp32acc` 解锁轮功耗中位反降（197.2→188.7 W，clamp_eval），符合固定工作量在更短时间完成。锁/解锁为跨 boot 对照，非同一会话单变量。

## 限制与未验证

- 锁定/解锁基准跨 boot、各一条采集；无同会话单变量与方差统计。
- 未测 S3/S4、睡眠恢复、重启持久性与长时稳定性；`EnableRuntimePowerManagement=0` 已设置。
- 报告者只给出截图/`ssdiag`/`loader.log`/基准文件，无独立 ACPI/ROM 哈希；VBIOS 与 #335 一致未改。

## 附件校验

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.log`（740 行） | 80771 | `edb043718c92ba1d25c3a79d8bfdb19586517412087b810899265ef290a64c47` |
| `ssdiag-locked.txt` | 46157 | `9558625751de0144e430818f41f3132524b43a41751b2a054c5d0d2b72f349e1` |
| `ssdiag-unlocked.txt` | 46043 | `bb7a155fe33c99685fe3d9a8d92d185f863ccd54a6da1d10075a1a32be84f397` |
| `locked.txt` | 567 | `bb3beb75e8b93121fe8bbb4c45358c21bfb056aa007951e2c823b69c77f3a31c` |
| `unlocked.txt` | 567 | `b6ac52ff4eb0d4a76030d3324bef541e8c2f838a0e2e600b0d8fef2d38f41544` |
| `locked.json` | 8829 | `bc3adeb828e770ddb3c8f29e8f2a1a1834f94d4271cacbcae053e770b26a4b33` |
| `unlocked.json` | 8843 | `f598a9de19b206643a645f0b4549da2e55df4819b22b13cf4041025225185bd3` |
| `image.png`（GPU-Z 2.72.0 截图） | 107700 | `f7beabae658338947ea2caa73bc713e63b361516929caa9823e0e2fa4413bd02` |
