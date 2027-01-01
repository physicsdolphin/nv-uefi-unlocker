# Issue #546 — PNY RTX 5070 Ti 16GB（GB203 `10de:2c05`）只读采样 + Blackwell clamp A/B：35/42 TPC = 70/84 SM（2027-01-01）

来源：[Issue #546](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/546)（报告者 `micnorian14`，2027-01-01T02:57:14Z 提交；labels `documentation`/`report`/`desktop`/`Blackwell`；归档 2027-01-01，2 条评论）

## 结论先行

- **只读样本，不是解锁报告**：仅 `ssdiag-x86_64-windows-0.9.14-fix492-522.exe`（v2.3.0-rc7 资产，SHA-256 `c368c9840c3efbd0934ded741851d37b3221c35286faf144b02ca2bfdf10fb30`，与发布摘要一致）的 `--inventory` 与管理员 `--select 2C05` 只读运行；没有 UEFI loader、`tx`、`--ovr-race`、`--reapply`、刷写。Blackwell 事务路径族外（`outside the tu10x/ga10x/ad10x families - OUT-OF-SCOPE`）。
- **卡与平台**：PNY RTX 5070 Ti 16 GB（GB203，原厂未改，`10de:2c05`，SUBSYS `143C196E`，BDF `0d:00.0`，VBIOS `98.03.58.00.23`，`PMC_BOOT_0=0x1b3000a1` die `0x1b3`）；Ryzen 5 5600X / ASUS TUF GAMING X570-PLUS (WI-FI) / BIOS 4408 / 32 GB；Windows 10 22H2 `19045.7943`；驱动 621.47（`32.0.16.2147`，LEGACY）；双 GPU（另 RX 6500 XT `1002:743f`）；Secure Boot ON；VBS/HVCI 未运行（HVCI runtime clear、SDEV absent）；PCIe Gen4 x16（GPU max Gen5 x16）；ReBAR BAR1 16384 MiB。
- **只读拓扑**：GB203 满 die 7 GPC × 6 TPC × 2 SM = 42 TPC / 84 SM；**35/42 TPC = 70/84 SM（6/7 GPC active）**。`STATUS_OPT_GPC=0x00000f88`（disabled mask `0x8` → GPC3 整组 6 TPC）；GPC0 5 TPC（TPC0 OFF，且该 GPC 的 `OPT/DEF/CP` 映射为 `badf5040`，ssdiag 明确标 `[DEF/CP map n/a]`，**不是已证健康候选**）；GPC1/2/4/5/6 各 6 TPC。cuts 摘要：`0 fuse/OFF, 0 RECONF, 0 DEF (protected), 6 in GPC-disabled rows, 1 OFF with DEF/CP map n/a`；`GR_UNIT_TPC sum=35 (readable 6/6 GPCs)` 与 `STATUS_OPT_TPC_GPC active=35/42 (MATCH)`。`OPT_GPC_DISABLE/DEFECTIVE` 等 fuse 字在 PLM 后读为 `badf5040`。
- **FEAT / 熔丝读回**：`0x823xxx` `FEAT_PLM=0xfffffb8f`（closed，PL3-only）；`SS0=0x13777066`、`SS1=0x00003007`、`READOUT_1=0x00c36180`（9 字段 `0 0 3 0 3 3 0 3 0`，非 Ada 速率律）；`FUSE_SS_FMLA32=3`（约半速），`FUSE_SS_IMLA1/2/4=3`、`FMLA16/FFMA/DP=0`；`FUSE_FEAT_OVR_DIS=0`、`FUSE_EN_SW_OVERRIDE=0`、`FUSE_SS_PLM=0xfffffbff`、`SEC2_PLM=0x00000b0f`；无 SEC2 / 无 GB20x booter；`VERDICT [blackwell-gb2]: NOT_UNLOCKED`；`CANARY: cleared + SS gone`（无先验解锁，预期匿名回锁形态）。
- **Blackwell clamp 性能摘录（评论 2，`tools/bench/blackwell_clamp_eval.py`，PyTorch 2.14.1+cu130/CUDA 13.0，stock 70 SM/300 W）**：`fp16_fp32acc` 94.65 TFLOPS / 0.49 full（`fp16_fp16acc` 对照 152.20 / 0.82）；`bf16_fp32acc` 95.78 / 0.49；`tf32_fp32acc` 50.18 / 0.48；`fp8_fp32acc` 203.26 / 0.49；`fp32_control` 33.16（不受影响）。顺序平衡 FP16 累加 A/B（off→on→on→off）1.62× raw / 1.66× clock-normalized（on 151.0–151.1 vs off 93.5–94.1 TFLOPS），与既有 GB20x 半速钳制形态一致；Blackwell 无法做解锁态对照。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `micnorian14` |
| Issue | [#546](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/546)（2027-01-01T02:57:14Z；labels `documentation`/`report`/`desktop`/`Blackwell`；2 评论） |
| GPU | PNY RTX 5070 Ti 16 GB，GB203 `10de:2c05`（SUBSYS `143C196E`，BDF `0d:00.0`，VBIOS `98.03.58.00.23`，`PMC_BOOT_0=0x1b3000a1`，die `0x1b3`）；原厂未改 |
| 平台/系统 | AMD Ryzen 5 5600X / ASUS TUF GAMING X570-PLUS (WI-FI)（BIOS 4408）/ 32 GB；Windows 10 22H2 `19045.7943`；NVIDIA 621.47（`32.0.16.2147`，LEGACY）；双 GPU（RX 6500 XT）；Secure Boot ON；VBS/HVCI 未运行；PCIe Gen4 x16；ReBAR BAR1 16384 MiB |
| 工具 | `ssdiag 0.9.14-fix492-522.exe`（SHA-256 `c368c984…fb30` 匹配发布）；`--inventory` + `--select 2C05` 只读；无 UEFI/TX/写入 |
| 结果 | 只读 35/42 TPC = 70/84 SM（GPC3 整组禁用 + GPC0.TPC0 OFF 且 DEF/CP 不可读，非健康候选）；`FEAT_PLM=0xfffffb8f`、`FUSE_SS_FMLA32=3`、`NOT_UNLOCKED`；clamp eval 四个 FP32-acc 路径 0.48–0.49，FP16-acc 对照 0.82 |

## 判读与限制

1. **只读、无解锁路径**：Blackwell 无 SEC2 阶段与 GB20x booter，事务不可运行；non-zero SS0/SS1 是 pre-driver shadow，不是解锁。无 EFI 读回/写入/性能解锁对照；所有结论仅为只读采样。
2. **候选不确定性**：GPC0.TPC0 的 OFF 所在 GPC 的 DEF/CP 映射不可读（`badf5040`），ssdiag 明确标 `[DEF/CP map n/a]`，不能当作健康可回收 TPC；GPC3 是整组禁用（`STATUS_OPT_GPC=0x8`），也不属于 plain 单 TPC 切口。故“35/42 active”不等于“可回收 7 TPC”。
3. **性能为 stock 单态**：只有 stock（70 SM，300 W）一次 clamp-eval 采样，无解锁态对照（Blackwell 无路径）；顺序平衡 FP16 累加 A/B 只有 4 个 block、每个 2.0 s 以上，存在时钟/功耗波动；FP8/INT8 的 PyTorch kernel/shape 依赖未细分；`FUSE_SS_FMLA32=3` 与 0.49 比例一致是观察相关，不构成事务证明。
4. **数据取舍**：报告者已裁剪非 GPU 行并脱敏 device instance ID / PDI 行；归档保留其正文与两条评论（评论 1 完整只读 dump、评论 2 clamp eval + `clamp-eval.json` SHA-256 `5c350e39…9d55`）。
5. **定位**：补充桌面 GB203 `10de:2c05` 只读样本，与 #463（GB203M 移动 30/42）、D#216（GB206 Linux 只读）等构成 Blackwell 跨 SKU FEAT/fuse/clamp 参考；不能据此宣称 Blackwell 可解锁。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-546-body.md`](issue-546-body.md) | Issue #546 正文快照（UTF-8，LF） | 6,861 | `c64fce27085f1a72a779c7f757a3160358bfc4342d9490db61e6921cec726876` |
| [`issue-546-comments.md`](issue-546-comments.md) | Issue #546 评论快照（2 条：完整只读 dump + clamp eval，UTF-8，LF） | 73,354 | `ab0dd10b873a9ff243e76c6a5fac3427bf438f7c171cab0f39bed17efc9508de` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/546>
