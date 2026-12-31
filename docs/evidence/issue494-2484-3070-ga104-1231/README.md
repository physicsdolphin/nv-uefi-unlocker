# Issue #494 — RTX 3070（GA104 `10de:2484`）+ ASUS PRIME B760M-A WIFI D4：v2.2.1 全链解锁与同 boot FP16/BF16 FP32-accum 78.15 TFLOPS（2026-12-31）

来源：[Issue #494](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/494)（报告者 `mateus-choma-lucena`，2026-12-31T09:53:51Z 提交；归档 2026-12-31，无评论）

## 结论先行

- **卡与平台**：MSI RTX 3070（GA104，`10de:2484`，SUBSYS `39031462`，BDF `01:00.0`，VBIOS `94.04.3a.80.32`，`PMC_BOOT_0=0xb74000a1`，die `0xb74`，满 die 48 SM）；ASUS PRIME B760M-A WIFI D4（BIOS `1825`，2025-10-09）+ Intel Core i5-12600KF（10C/16T）+ 32 GiB DDR4-3600（2×16 GiB Corsair CMW32GX4M2D3600C18）；Windows 11 26H2 `26300.10253` + NVIDIA 621.47（`32.0.16.2147`，`EnableGpuFirmware` unset / LEGACY）；Secure Boot OFF、HVCI OFF（runtime clear）、VBS unverified、ACPI SDEV absent、vulnerable-driver blocklist ON；RTD3 `EnableRuntimePowerManagement=0`；ReBAR BAR1 8192 MiB（size_idx 13）。
- **工具与资产**：`nv-uefi-unlocker v2.2.1`（built 2026-12-08 00:24:41 +08:00，TX build）+ `ssdiag 0.8.24`（read-only）；FAT32 U 盘 470 MiB，根目录 `booter_load_ga102.bin`、`fwimage_ga102.bin`、`fwsignature_ga102.bin`、`gsp_boot_desc_ga102.bin`、`gsp_boot_ga102.bin`、`scrubber_ad10x.bin`、`v67-ga102-four-plm.bin`（64,000 B，`fnv1a32=0x0fe485ba`）、`nvuu-stick.json`、`tx.ini`（180 B）、`EFI/`；`\tx.ini` 被加载并生效（armed 模式 0 s 自动运行）；无 `tx-select-bdf`/`tx-native-gop`/`tx-gop-hide`/`tx-prom-sha256`/`v67-direct-ss`；`chain-target.txt` 钉 `\EFI\Microsoft\Boot\bootmgfw.efi`；纯 UEFI、无 CSM，Boot0004（UEFI Flash Disk part1）一次性启动，native GOP 用卡上 shadowed ROM 重建后链回 Boot0000。
- **EFI 事务**（报告正文与 `loader.log` 相互对应；日志 622 行 / 63,398 B）：
  - SAMPLE：`PMC_BOOT_0=0xb74000a1`、`FB_SIZE_MIB=0x2000`（8192 MiB）、`FUSE_VER=3`、`FUSE_SS_PLM=0xffffffff`、WPR2 `0x1ffffe00/0x0`；冷态 `FEAT 0x823804=0xffffff8f`、`SS0=0x0`、`SS1=0x0`、`READOUT_1=0x00400080`；`WPR_PLM/WPRCFG_PLM=0x0004cb8f`、`FBPA_PLM=0x9a0148=0xffffff0f`；PROM crc32 `0xca19314d`、magic `0xeb7faa55`。
  - Detach/claim、BME `0x0000→0x0007`、PMCSR D0；`scrubber_ad10x.bin` 在 SEC2 上约 5 s 超时（`handoff` 卡 1，`ETimeout { tolerated: false }`），按社区链形态继续。
  - FWSEC/WPR2：`WPR2 verified`（`low=0x1ffe000` / `high=0x1ffee00`）；Booter：payload `fnv1a32=0x0fe485ba` 匹配，WprMeta 发布，SEC2 点火；`BOOTER wait_plm` 首次读到 `FEAT_PLM=0xffffffff`（#6/#11/#37 竞态：payload 跑在 verdict 读之前；入口 claim guard 为 closed → 判成功），`POST-BOOT FEAT_PLM=0xffffffff SS0=0 SS1=0 READOUT_1=0x00400080`、`TX execution verified`。
  - 选择器：`SS0 0x0→0x88888888`、`SS1 0x0→0x8`；stock signature restored；PCIe FLR；`POST-FLR: verified (selectors survive AON)`、`ss0=0x88888888 ss1=0x8`；`CANARY-SET 0x0164c0de/0x0165cafe readback ok`。
  - Native GOP：shadow ROM 解压（156,672 B → PE32+ 180,048 B），Supported/Start SUCCESS，console 1920×1080 EDID 256 B；非致命 `GOP-REORDER: [0] no PCI parent - skipped, READBACK FAILED - console child at Some(1) of 2 GOP(s); state NOT rolled back`。
  - `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 CANARY=intact`；桥 BME `0x0007→0x0003`；`FINAL: transaction complete`（22,790 ms）；`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；27,349 ms `StartImage enter`。
- **系统内读回**（`ssdiag 0.8.24`，与性能同 boot）：`CANARY_A/B = 0x0164c0de/0x0165cafe intact`；`0x823804=0xffffffff (OPEN)`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0x00000000 [full speed]`；CAPABILITY 46/48 SM（23 TPC on, 1 off，5,888 shaders 不变，符合仅 SS/Tensor 解锁预期）；ReBAR BAR1 8192 MiB；Win11 正常启动、显示输出正常。
- **同 boot 性能（无锁定基线）**：`bench_tflops.py`（8192×8192 `torch.matmul`，5 warmup + 20 timed，CUDA event/synchronize）：FP32 15.62 TFLOPS、FP16 78.74 TFLOPS、BF16 77.46 TFLOPS；严格 matmul（禁用 reduced-precision reduction，FP32 累加）FP16 与 BF16 均 **78.15 TFLOPS**；TF32 未测；功耗/时钟/温度未记录；锁定态基线未验证。报告者未给倍率声明。

## 判读与限制

1. **单卡 / 单次 / 无锁定基线**：没有同卡 Stock（未解锁）同 boot 或跨 boot 基准，因此 78.15 TFLOPS 只能作为解锁态绝对吞吐，不能作为“提升 ×N”证据。`bench_tflops.py` 的 FP16/BF16 数值为默认路径，严格 FP16/BF16 FP32-accum 为单独口径；未记录功耗/时钟/温度，无法判断是否受功耗墙影响。
2. **旧版本样本**：loader 为 `v2.2.1`（2026-12-08 构建），ssdiag 为 `0.8.24`（当前为 0.9.14）；ssdiag 输出在 `APP08_SRC_B` 处被截断（`0x822a68` 之后未附），建议后续用当前 ssdiag 取完整 dump；TPC 矩阵/解锁路径仍是标准 Ampere SS 解锁，未做 TPC 回收（CAPABILITY 46/48 SM 未变）。
3. **缺失配置**：`\tx.ini` 与 `nvuu-stick.json` 内容未在 `loader.log` 转储（日志仅给出存在/大小）；报告者只附 `loader.log`，未附独立 `ssdiag` 原始文件、`tx.ini`、锁定态 dump、TF32、S3/S4、长稳或精确功耗/时钟日志。
4. **非致命异常**：`scrubber_ad10x.bin` 约 5 s 超时（`handoff stuck at 1`，按社区链继续）；`GOP-REORDER` 报 console child `Some(1) of 2` 读回失败、未回滚；`BOOTER wait_plm` 首读 `FEAT_PLM=0xffffffff` 为 #6/#11/#37 race 形态（入口 claim guard closed，loader 判成功）。这些在日志中均为非致命，最终 `POST-GOP`/`HANDOFF-OUT` 与 Windows 正常启动一致。
5. **平台环境**：SB OFF、HVCI OFF、RTD3=0、SDEV absent、vulnerable-driver blocklist ON；Windows 11 26H2 `26300.10253`；只验证了独显直连单卡桌面，不外推到其他平台/混合输出。`EnableGpuFirmware` 未设（LEGACY RM），与 GSP 模式的持久性规律不可混用。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `mateus-choma-lucena` |
| Issue | [#494](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/494)（open；labels: documentation, report, ampere, desktop） |
| GPU | MSI GeForce RTX 3070，GA104 `10de:2484`（SUBSYS `39031462`，BDF `01:00.0`，VBIOS `94.04.3a.80.32`，`PMC_BOOT_0=0xb74000a1`，die `0xb74`） |
| 平台 | ASUS PRIME B760M-A WIFI D4（BIOS `1825`，2025-10-09）+ Intel Core i5-12600KF（10C/16T）+ 32 GiB DDR4-3600 |
| 系统/驱动 | Windows 11 26H2 `26300.10253`；NVIDIA 621.47（`32.0.16.2147`，LEGACY，`EnableGpuFirmware` unset）；SB OFF / HVCI OFF / SDEV absent / RTD3=0 / ReBAR 8192 MiB |
| 工具 | nv-uefi-unlocker `v2.2.1`（2026-12-08 built，TX）；`ssdiag 0.8.24`；`v67-ga102-four-plm.bin` fnv `0x0fe485ba` |
| 结果 | EFI 全链 + 同 boot ssdiag `OPEN`/`full speed` + canary intact；FP16/BF16 FP32-accum 78.15 TFLOPS（无锁定基线） |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`issue-494-body.md`](issue-494-body.md) | Issue 正文原始快照（GraphQL/REST `body`） | 11,605 | `b9230036bc1e42f19a989c6734936abcc698d331c35ad7f4b1fc88264e265f04` |
| [`loader.log`](loader.log) | 报告者附件：成功解锁完整 `loader.log`（622 行，CRLF 原始字节） | 63,398 | `5e7bea30b43e54bff35b5fbe5a01e22ea996523aed0ee767adf7fba21efed7cb` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始附件链接：[loader.log](https://github.com/user-attachments/files/37047004/loader.log)。`loader.log` 关键行：SAMPLE `PMC_BOOT_0=0xb74000a1`、`TX: device 10de:2484 -> asset family 'ga102'`、payload `fnv1a32=0x0fe485ba`、`TX: fwsec ok (WPR2 verified)`、`TX: booter fired`、`TX: execution verified`、`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、`POST-FLR: verified`、`POST-GOP: ... READOUT_1=0x00000000 ... CANARY=intact`、`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。

## 关联

- 同 ID `2484` 既有实机点：#194（2484 首个桌面点）、D#287（Secure Boot ON/shims）、#169 评论 8183484512/8216334856（本地扩展探针/Zotac 基线）；本评论补 **v2.2.1 + ASUS B760M-A WIFI D4 / i5-12600KF + 621.47 LEGACY + ReBAR 8192 MiB** 的完整 loader.log + 同 boot ssdiag + 78.15 TFLOPS 绝对吞吐样本。
- 兼容性矩阵：`docs/compatibility{,.en}.md` GA104 `2484` 行；社区报告表：`docs/community-reports{,.en}.md`。
