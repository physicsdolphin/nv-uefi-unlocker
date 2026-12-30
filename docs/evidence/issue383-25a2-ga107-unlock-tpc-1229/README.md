# Issue #383 — RTX 3050 Laptop 4GB（GA107 `25a2`）/ Firebat T5：正常解锁全链绿 + 同机 A/B + GA107 `0xb77` TPC 只读矩阵（2026-12-29）

来源：[issue #383](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/383)（报告者 `leehe-byte`，2026-12-29T08:10:26Z；归档日期 2026-12-30）

## 结论先行

- **正常解锁（SS/Tensor）成功并保留到 Windows**：
  - 平台：NVIDIA GeForce RTX 3050 Laptop GPU 4GB，GA107 `10de:25a2`（SUBSYS `5E001558`，BDF `01:00.0`，VBIOS `94.07.3b.40.33`，`PMC_BOOT_0=0xb77000a1` die `0xb77`，2 GPC × 5 TPC × 2 SM = 10 TPC / 20 SM 满 die）；Firebat T5 Series（Clevo NH50/NH55 参考设计，BIOS `1.07.05THQE`）+ Ryzen 5 5600H + Radeon iGPU `1002:1638`（hybrid 输出、无 MUX）；Windows 10 22H2 `19045.7807` + NVIDIA 621.24（`32.0.16.2124`，LEGACY，GSP 固件 N/A）；SB off、HVCI runtime clear、ReBAR on（BAR1 4096 MiB）、`EnableRuntimePowerManagement=0`。
  - 工具：官方 **v2.2.1** EFI（zip SHA-256 `581fb410…5b84e`，`BOOTX64.EFI` `3aa2b2c3…da976`，`v67-ga102-four-plm.bin` `2a0aa1f8…e197`）+ `ssdiag 0.9.12`（`2de4295620d1a6f2280f6566b07f9bc256f888e2a81d45ee239effecea57be1f`，来自 `v2.3.0-rc-ampere-diag`）。
  - EFI 链：`claim -> scrub -> gfw -> fwsec -> booter -> selectors -> flr` 全通过；`FWSEC: WPR2 verified`；`BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff`（~3975 µs）；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`POST-FLR: verified (selectors survive AON)`；canary `0x0164c0de/0x0165cafe` intact；`POST-GOP ... unlock intact after the console rebuild`；`HANDOFF-OUT ... ss0=0x88888888 ss1=0x8 ... feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；`CHAIN-BOUNDARY: StartImage enter`。
  - 系统内读回：`VERDICT [ampere]: UNLOCKED (override values live)`，`CANARY: intact`（报告者内联，无 raw ssdiag 附件）。
- **同机 A/B（4096³ GEMM，60 W 原厂上限，5 warm-up / 20 event 中位数）**：

| 路径 | Stock | Unlocked | 倍数 |
|---|---:|---:|---:|
| FP16 · FP32 acc | 13.82 | 23.18 | **1.68×** |
| BF16 · FP32 acc | 14.38 | 24.65 | **1.72×** |
| TF32 · FP32 acc | 7.16 | 11.83 | **1.65×** |
| FP32（对照） | 3.72 | 3.75 | 1.01× |

- **首次公开的 GA107 `0xb77` TPC 只读矩阵**（同一 issue，只读、无 TPC 写入）：
  - `STATUS=OPT=[0x21,0x21]`、`CTRL=RECONF=OVR=0`、`DEFECTIVE=DISABLE_CP=0`、`STAT_GPC=0x7c`；**8/10 TPC = 16/20 SM**；`GPC0.TPC0` 与 `GPC1.TPC0` 两个健康 `[OFF]`（`OPT_TPC_GPC0_DISABLE=0x820760=1`、`OPT_TPC_GPC1_DISABLE=0x820764=1`），cuts **2 fuse/OFF, 0 RECONF, 0 DEF**。
  - `SECURE_FUSE_RESENSE_DISABLE (0x821058)=1`、`DISABLE_SW_OVR_STAT (0x820084)=1`、`EN_SW_OVERRIDE (0x820040)=1`、`FUSECTRL=0xe0040000`；FEAT/SS 已正常解锁（`0x823804=0xffffffff`、`0x82381c=0x88888888`、`0x823820=0x8`、`0x823818=0`）。
  - 当前 loader 的 `tpc_die_layout` 尚无 GA107 `0xb77` 条目；且 30 系 TPC/OPT 层被同一道 `0x821058`/DSOV 门阻挡（见 rc6 notes §2.6、#404/#421），故 TPC 开核请求未执行；**不影响上述正常 SS/Tensor 解锁**。维护者回复：#383 comment 8213570347。

## 附件

- [`loader.log`](loader.log)：v2.2.1 冷启完整 `loader.log`（64,485 B，CRLF 原样保留），SHA-256 `b57c02a62be95b1569a14039ecb404bb125494c947c5c1f4f2f061e9b0bd7ae1`。
- 无 ssdiag 原始附件；TPC 矩阵、寄存器原值、系统内 VERDICT 与 GEMM 表均在 issue 正文内联，本档转录。
- [`SHA256SUMS.txt`](SHA256SUMS.txt)。

## 判读与限制

1. **正常解锁是本节主结论**：这是 `25a2` 在 Clevo/Firebat T5 + Ryzen 5 5600H 这一 hybrid 平台上的新形态；此前同 ID 已有独显直连（#236）、纯 MUXless（#266）、ASUS TUF A15 hybrid（#321）。`loader.log` 与 `HANDOFF-OUT` 读回、系统内 `VERDICT [ampere]: UNLOCKED`、canary intact 和 A/B 方向一致（FP32 对照 1.01× 平）。
2. **A/B 限制**：同机但跨引导（stock vs unlocked），未固定时钟；只给中位数，未附原始 JSON/CSV；无长稳、温度/功耗和 S3/S4 测试。60 W 原厂功率上限会限制绝对倍数，但 FP32 对照平坦，张量路径增益指纹清晰。
3. **TPC 部分仅为只读请求/样本**：没有 TPC/GPC 写入，没有 OVR/重感应尝试；2 个 OPT cut 在当前软件路径下不可回收，不能把本档当作 TPC 开核成功证据。`0xb77` 的 die 几何与 OPT/RECONF 分层读数是后续研究的有用基线。
4. **系统内 UNLOCKED 为报告者内联文本**：没有附 raw `ssdiag` 输出；EFI `loader.log` 已核验，`HANDOFF-OUT` 与 canary 字段齐全。

## 关联

- 同 ID 其他形态：[3050-25a2-321](../3050-25a2-321/README.md)（#321）、#236（独显直连）、#266（MUXless）
- 30 系 TPC 现状：rc6 notes §2.6、#169、#368、#404、#421
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（GA107 节）
- 原 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/383>
- 维护者回复（TPC 请求）：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/383#issuecomment-8213570347>
