# Issue #527 — MSI RTX 4080 SUPRIM 16GB（AD103 `10de:2704`）+ Gigabyte X870E AORUS PRO X3D ICE / Win10 22H2：rc7 内置 FAT32 分区 SS+Quadro 解锁，BF16 1.76×，Krea 2 LoRA 训练 1.43–1.45×（2026-12-31）

来源：[Issue #527](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/527)（报告者 `tom63001`，2026-12-31T19:34:22Z 提交；归档 2027-01-01，0 条评论）

## 结论先行

- **官方 v2.3.0-rc7 完整闭环 + 同 boot ssdiag 读回**：MSI GeForce RTX 4080 SUPRIM 16GB（AD103 `10de:2704`，SUBSYS `1462:5110`，BDF `01:00.0`，VBIOS `95.03.0e.40.cf`，原厂 320 W PL / 最大 400 W）在 Gigabyte X870E AORUS PRO X3D ICE（BIOS F4）+ Ryzen 9 9950X3D + Win10 22H2 `19045.5608` + NVIDIA 617.42 LEGACY / ReBAR 16384 MiB / pure UEFI 下完成；`ssdiag 0.9.14` 同 boot 报 `VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live`、`SS0=0x88888888`/`SS1=0x8`/`READOUT_1=0`、Quadro `0x823808=0x03900888`/`READOUT_0=0x300`。
- **TPC 只读矩阵**：38/40 TPC = 76/80 SM（0 fuse/OFF、1 个 plain RECONF `GPC0.TPC0`、1 个受保护 DEF `GPC5.TPC0`）；未运行 `--ovr-race`，本次只做 SS + Quadro 默认解锁。
- **启动形态**：内部 1 GiB FAT32 GPT 数据分区（`NVUNLOCK`，原 ESP 未动）挂载到 `C:\nv-uefi-unlocker`（无盘符）+ `bcdedit /copy {bootmgr}` 创建独立启动项；双 ESP 机器上 `CHAIN-BOOT` 以 short-form HD identity 命中 `Boot0002` 的活动 Windows ESP（`LoadImage ok`/`StartImage enter`）。Run 1 未设 marker 时 30 s 超时零写 ABORT 并正常链回；Run 2 `i_know_what_i_am_doing=3` 自动执行，EFI 共 6.1 s。
- **EFI 读回**：`POST-BOOT` SEC2 MAILBOX0 `0x67b00001`、WPR2_HI `0x3ff6e00`、Ada 三门 `0xffffffff`；`SS0=0x88888888`/`SS1=0x8`；Quadro `0x01100280→0x03900888`、READOUT_0 `0x233→0x300`；POST-FLR verified、POST-GOP canary intact、FINAL clean、双 ESP 链回。
- **性能（同机同驱动 617.42 / PyTorch 2.13.0+cu130 / 原厂时钟 / 320 W PL，Run 1 锁定基线与 Run 2 解锁同 boot 配对）**：
  - `bench_v2.py` 4096³ ×400：FP16 101.95→**174.35 TFLOPS（1.71×）**、BF16 102.14→**180.15（1.76×）**、TF32 51.41→**77.98（1.52×）**、FP32 对照 34.37→31.11（0.91×）。
  - 8192³ ×100（320 W 墙）：FP16 104.69→**160.26（1.53×，按钟 1.70×）**、BF16 99.93→**156.88（1.57×，1.72×/clk）**、TF32 53.65→**78.23（1.46×，1.67×/clk）**、FP32 对照 33.53→31.29（0.93×）。
  - 真实负载 `ostris/ai-toolkit` Krea 2 Raw FP8 12.9B DiT LoRA（W8A16 BF16 GEMM，75% layer offload，320 W）：锁定 5.84–5.90 s/it → 解锁 **4.07 s/it**，**1.43–1.45×（+43–45%）**。
- **Secure Boot 旁证**：Run 0 在 Secure Boot ON、HVCI runtime clear、SDEV absent 的 Win10 22H2 下 `ssdiag 0.9.14` 的 `pmxdrv.sys` 成功加载并读出 `0x823xxx`；Run 1/Run 2 为关闭 Secure Boot 后执行（未测试 SB ON 链式解锁）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `tom63001` |
| Issue | [#527](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/527)（2026-12-31T19:34:22Z；0 评论） |
| GPU | MSI GeForce RTX 4080 SUPRIM 16GB，AD103 `10de:2704`（SUBSYS `1462:5110`，BDF `01:00.0`，VBIOS `95.03.0e.40.cf`，320 W stock / 400 W max；原厂未改） |
| 平台/系统 | Gigabyte X870E AORUS PRO X3D ICE（BIOS F4）+ Ryzen 9 9950X3D + 32GB DDR5-4800；Win10 22H2 `19045.5608`；NVIDIA 617.42 (`32.0.16.1742`) LEGACY；pure UEFI、CSM off、ReBAR 16384 MiB（`live_idx=14`）、BitLocker off；SB Run 0 ON，Run 1/2 OFF；单 dGPU 输出（iGPU `1002:13c0` 在 bus `7a:00.0`） |
| 工具 | 官方 v2.3.0-rc7（EFI `C1530CE3…`、payload `v67-ad102-four-plm.bin` `4964B490…` fnv `0x88990799`、无本地修改）；`ssdiag 0.9.14`；`tools/bench/bench_v2.py` + `collect_compat.py`（main 2026-12-31）；内部 1 GiB FAT32 GPT 分区 + `bcdedit /copy` 启动项 |
| 结果 | 76/80 SM（0 fuse/OFF, 1 RECONF GPC0.TPC0, 1 DEF GPC5.TPC0）；SS/Quadro/PLM/canary 全绿；BF16 1.76×（4096³）、FP16 1.71×；8192³ FP16 1.53×/BF16 1.57×/TF32 1.46×；Krea 2 LoRA 1.43–1.45× |

## 判读与限制

1. **TPC 未动**：`GPC0.TPC0` 为唯一 plain RECONF，未执行 `--ovr-race`；`GPC5.TPC0` 为 DEF 保留；本报告只证明 SS + 默认 Quadro + 启动链/性能，不证明 76→78 SM。
2. **Quadro 应用级未测**：寄存器读回 `0x03900888`/`READOUT_0=0x300` 成功，但没有 OpenGL 应用基准；不能把 Tensor/训练收益归因于 Quadro。
3. **性能口径**：4096³ 与 8192³ 为 `bench_v2.py` 单次/同配置输出（无多轮统计），FP32 对照 0.91×/0.93× 属于功耗/时钟波动范围；Krea 2 训练对比是 Run 0 的 steps 0–250 与 Run 2 的 steps 250–280（同配置/同 320 W，但非同一 step 区间/同 boot），只能作真实负载量级证据。
4. **未测**：S3/S4 睡眠保持、Secure Boot ON 链式解锁（Run 1/2 关闭 SB）、Quadro OpenGL 应用、多卡、长稳/温度。
5. **原始证据**：Gist `b6bf1bbb996a0f34676874d4a43a23a7` 含未修改 loader/ssdiag/bench 日志；正文亦内联关键行与原始 bench 输出。Run 1 bench 文件 `TAG=` 误写为 `unlocked`（采集时未先看 30 s ABORT 日志），正文说明以配对的 `loader_locked_timeout.log` + `ssdiag_locked_sboff.txt` 证明为锁定基线。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-527-body.md`](issue-527-body.md) | Issue #527 正文快照（UTF-8，LF） | 20,472 | `eb7b411d3dcf79cddffab4321f2b0a9132432579c3f12bff8ef6decb78bdafa2` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/527
