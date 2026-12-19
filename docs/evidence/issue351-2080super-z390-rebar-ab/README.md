# Issue #351 — NVIDIA RTX 2080 SUPER Founders Edition（TU104-450 `1e81`）+ ASUS PRIME Z390-A_H10：v2.3.0-rc3 `rebar=auto` + 解锁，全链 + A/B

来源：[issue #351](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/351)（2026-12-19 报，报告者 `akemin-dayo`，与 [#349](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/349) 同一报告者/近似平台）
归档日期：2026-12-19

## 结论先行

- 官方 **v2.3.0-rc3**（`4c6fea97…`）在 NVIDIA RTX 2080 SUPER Founders Edition（TU104-450，`10de:1e81`）上完成 **ReBAR 8192 MiB + 张量解锁**；EFI 全链 739 行日志、锁/解锁 ssdiag、bench_v2 与 clamp_eval A/B 齐全。
- `1e81` 已有早期成功点（[#14](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/14)，v2.1.3，46→68 TFLOPS），本条补上 **ReBAR 8192 MiB + 完整 EFI 读回 + 锁/解锁系统内读回 + 双基准 A/B**。
- 与 [#349](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/349) 同为 Z390/i9-9900K/621.47/rc3、同一套内部 200 MB FAT32 分区与 `rebar=auto` 配置；本条板卡为 `PRIME Z390-A_H10` + TU104-450 8 GB，且没有再使用 `log_commit = lines`（`log-commit=0`，日志完整）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| GPU | NVIDIA RTX 2080 SUPER Founders Edition，TU104-450 Rev. A1，`10de:1e81`，SUBSYS `13A010DE`，BDF `01:00.0`，VBIOS `90.04.79.00.03` [UEFI]，8061 MB GDDR6（Samsung），48 SM（clamp_eval `sm_count=48`） |
| 主机 | Intel Core i9-9900K (Coffee Lake)，ASUS PRIME Z390-A_H10，AMI BIOS `2004`（2021-11-02），32 GB RAM；UHD 630 与 dGPU 均在 PCI 枚举中 |
| OS / 驱动 | Windows 10 22H2 `19045.7943`（日语）；NVIDIA 621.47 DCH（`32.0.16.2147`），**GSP 模式**（`EnableGpuFirmware = 1`）；`EnableRuntimePowerManagement = 0`（suppressed） |
| 平台设置 | UEFI Secure Boot off、CSM off、BIOS ReBAR enabled、Above 4G Decoding enabled |
| 工具 | 官方 **v2.3.0-rc3**（`4c6fea97…`）；`sudo ./make-usbroot.sh --family all --out /x/ --no-install-prompt` |
| 启动布局 | 在每块 Windows 启动盘末尾缩出 200 MB FAT32 分区；原 200 MB EFI ESP 不动。loader 从该内部 FAT32 分区启动并链回 Windows |

`tx.ini`：

```ini
i_know_what_i_am_doing = 5
output = normal
rebar = auto
rebar_realloc = best-effort
rebar_then_tx
reconnect = on
chain_target_disk = redacted
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```

## EFI 全链读回（完整 `loader.log`，739 行，默认 log-commit=0）

- 冷态/枚举：BAR1 base `0x6050000000`，256 MiB（idx 8）；ReBAR cap 256/128/64M；`PMC_BOOT_0 = 0x164000a1`。
- 规划：`REBAR-AUTO: usable FB 8192 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 13, advertise field 7 (aperture 8192 MiB...)`；`PLATFORM-FIT ... fits=false limit=WindowTooSmall (base 0x6050000000 factor 0x10000000)`，`PLATFORM-FIT-OS ... fits=true enforceable=true place_base=Some(420906795008)`。
- Stage B `best-effort` **Expand**：`expanding parent pf [0x6050000000..0x60ffffffff] -> [0x6200000000,0x64020fffff], moving BAR1 0x6050000000 -> 0x6200000000`；迁移 3 个 sibling BAR（`0x6060000000→0x6400000000`、`0x6062000000→0x6402000000`、`0x6062040000→0x6402040000`），读回 OK；`placed base=0x6200000000 aperture=0x200000000 live window=... expanded=true contained=true`。
- XVE pair：`0x88610` `0x00000000→0x00000b80`；`0x88bc0` `0x00000801→0x00000d01`（BAR1 size_idx 13）读回 OK；`FINAL mask 0x0003fc00 -> 0x0003fc00`。
- TX：`v67-tu10x-four-plm.bin` 64000 B；`payload fnv1a32=0xeaaacf5a` 与 pinned image 匹配。
- FWSEC：`WPR2 UP lo=0x1ffe000 hi=0x1ffee00`；GSP-HALT 97 ms；`WPR2 verified`。
- BOOTER：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0`；shape B → `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`stock signature restored`；`FLR skipped`；`CANARY-SET 0x0164c0de/0x0165cafe`。
- 显示/交棒：`NATIVE-GOP: LoadImage ok`（1024×768）；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x01fec000 WPR2_HI=0x0 CANARY=intact`；`FINAL`；`HANDOFF-OUT ... tu10x:unlock=true`；`CHAIN-BOOT: firmware's first Windows target = [1] Boot0000` → `StartImage enter`。

## 系统内读回（ssdiag 0.8.33）

| 项 | 锁定态（另一次 boot） | 解锁态（同次 boot） |
| --- | --- | --- |
| 判定 | `VERDICT [turing]: NOT_UNLOCKED` | `VERDICT [turing]: UNLOCKED (override values live)` |
| Canary | `0x00000000/0x00000000 -> cleared` | `0x0164c0de/0x0165cafe -> intact` |
| Turing FEAT | PLM `0xffffff8f` closed；SS0 `0x00000000`；SS1 `0`；READOUT `0x00400080` | PLM `0xffffffff` OPEN；SS0 `0x88888888`；SS1 `0x8`；READOUT `0x00000000` full speed |
| BAR1 | `256 MiB (size_idx 8)` base `0x6050000000`；bridge PF `0x6050000000-0x60ffffffff` | `8192 MiB (size_idx 13)` base `0x6200000000`；bridge PF `0x6200000000-0x64ffffffff` |
| 平台 | `PLATFORM-REBAR ... usable FB 8192 MiB ... target pair 13/7` | `PLATFORM-FIT base factor 0x200000000 -> ceiling 8192 MiB (size_idx 13), fits=true` |
| RTD3 | `EnableRuntimePowerManagement = 0 (suppressed)` | `EnableRuntimePowerManagement = 0 (suppressed)` |

## 性能 A/B（torch 2.16.0+cu135 / CUDA 13.5，跨 boot）

**bench_v2（4096²，3 预热 + 400 次，中位）**

| 精度 | locked | unlocked | 变化 | SM clock med/peak (MHz) | power med/peak (W) |
| --- | ---: | ---: | ---: | ---: | ---: |
| FP16 | 2.98 ms / 46.11 TFLOPS | 1.89 ms / 72.86 TFLOPS | **+58.0% (1.58×)** | 1995/2010 → 1815/1950 | 259/270 → 209/279 |
| BF16 | 21.31 ms / 6.45 TFLOPS | 21.30 ms / 6.45 TFLOPS | ~1.00× | 1995/1995 → 1995/1995 | 278/288 → 279/288 |
| TF32 | 12.36 ms / 11.12 TFLOPS | 12.36 ms / 11.12 TFLOPS | 1.00× | 1905/1995 → 1905/1995 | 278/282 → 277/282 |
| FP32 | 12.40 ms / 11.09 TFLOPS | 12.39 ms / 11.10 TFLOPS | ~1.00× | 1890/1965 → 1890/1965 | 279/282 → 278/282 |

**clamp_eval（8192²）**

| Case | locked TFLOPS | unlocked TFLOPS | 比值 | clock locked → unlocked (MHz) | ratio_of_full locked → unlocked |
| --- | ---: | ---: | ---: | ---: | ---: |
| fp16_fp16acc | 76.75 | 77.84 | 1.014× | 1807.5 → 1830 | 0.864 → 0.865 |
| fp16_fp32acc | 47.35 | 76.11 | **1.607×** | 1980 → 1792.5 | 0.973 → 1.728 |
| bf16_fp32acc | 6.42 | 6.49 | 1.011× | 1965 → 1995 | — |
| tf32_fp32acc | 11.22 | 11.38 | 1.014× | 1890 → 1920 | — |
| int8 | 32.84 | 33.37 | 1.016× | 1890 → 1920 | 0.177 → 0.177 |
| fp32_control | 11.18 | 11.32 | 1.012× | 1875 → 1905 | — |

**读法**：增益只落在 `fp16_fp32acc`（bench_v2 +58.0%，clamp_eval 1.607×），时钟中位反而从 1995/1980 降到 1815/1792.5 MHz；解锁后 `fp16_fp32acc` 76.11 达到 `fp16_fp16acc` 77.84 的 97.8%，`ratio_of_full` 0.973→1.728。其余精度/INT8/FP32 对照基本 1.00–1.01×（约 1% 级噪声）；280 W 墙（`power_limit` 280.00 W / max 280.00 W）未动。锁/解锁为跨 boot 对照。

## 限制与未验证

- 锁定/解锁基准跨 boot、各一条采集；无同会话单变量与方差统计。
- 未测 S3/S4、睡眠恢复、重启持久性与长时稳定性；`EnableRuntimePowerManagement=0` 已设置。
- `chain_target_disk` 由报告者 redacted；日志确认链回固件首选 Windows 目标 `Boot0000`。
- 与 #349 的板/卡不同（`PRIME Z390-A_H10` + TU104-450 8 GB vs `PRIME Z390-A` + TU106-200 6 GB），报告者自注“similar to #349, but with a different logic board and GPU board”。

## 附件校验

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.log`（739 行） | 80644 | `c8e47de0489d873dfc3e2d4398a16e400c468ee5a4965245f85e57d2ebf65646` |
| `locked-ssdiag.txt` | 45866 | `b3035e7d454b0308ea279d6d962927d70e7e1f8580230d210ac0275fbdc8d865` |
| `unlocked-ssdiag.txt` | 45752 | `c0fb4debc8a5479d01a1dd5f5098b424eee82cd70b50be73402c07f717c4c986` |
| `locked.txt` | 617 | `4e5946b0be65d940bcc03f274a1cdf60742c0e449b713e8107196bbcbdb9bd9e` |
| `unlocked.txt` | 621 | `e611c422c5fb68c8819d59ce7bfe0a0bbf05060a7fcea574ae8b68dad75b64c7` |
| `locked-eval.json` | 8871 | `c6006becfd3ddf9fbdd838368de015cc286cae4d716de1cc2d59f8305234faae` |
| `unlocked-eval.json` | 8851 | `c1ad033e5162b03a2c4d17a2efdaf125730cc766b9aa6e5ebaf73cedde167364` |
