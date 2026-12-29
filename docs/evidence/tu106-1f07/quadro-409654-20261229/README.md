# TU106 RTX 2070 Quadro hardware-graphics override（`0x409654`）A/B 实证（2026-12-29）

## 问题

[#373](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/373) / [PR #372](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/372)
确认了 Ampere/Ada 的硬件 Quadro 图形机制：`NV_FUSE_FEATURE_OVERRIDE_QUADRO`
（`0x00823808`）位于 `FEAT_OVR_PLM`（`0x00823804`）门后，写
`0x03900888` 可把 `SETUP_SMOOTHLINE` / `SETUP_POLYMODE` /
`SETUP_TWOSIDED_LIGHT` 全部强制为 `QUADRO` 并打开 `TFQ` / `SM_TTU`，
把消费级 OpenGL 的 `GL_LINE_SMOOTH` / `GL_LIGHT_MODEL_TWO_SIDE` / CAD
线框路径恢复为硬件快路径（GA102 RTX 3080 Ti FE 同 boot A/B：
27.95× / 25.68× / 30.50×）。

当时 PR #372 在 Turing（`0x4096xx` FEAT 块）上**零写跳过**（后续 Turing
opt-in EFI arm 已接入主线，见结论第 2/4 条）。本轮的问题：
Turing 是否存在同构 Quadro override，且能否在 EFI 阶段 FEAT 门打开后由
普通权限（PL0）多写一笔完成——和 `SS0`/`SS1` 一样。

## 台架与前提

- 卡：NVIDIA GeForce RTX 2070，TU106 `10de:1f07`（SUBSYS `86711043`，
  BDF `01:00.0`，VBIOS `90.06.18.00.ee`，`PMC_BOOT_0=0x166000a1`）。
- 平台/系统：ASUS Z170-A，Intel Xeon E3 v5 8C/16T，Windows 11 25H2
  build 26200.10253；NVIDIA 驱动 `32.0.16.2101`（621.01），LEGACY 模式。
- 测试脚本：`hawtmale-oss/ga102-3080ti-research` 的
  `benchmarks/bench_opengl_quadro.py`（1920×1080 FBO，640k tris / 960k
  lines；sha256 `84e16f594d8b72b5fc29da372c50fddad9125fac40317a513163297d7db59070`）。
- 入态：卡片前一引导的 Turing SS 事务已解锁，`0x409650=0xffffffff`（FEAT
  gate OPEN）、`SS0=0x88888888`、`SS1=0x8`；本轮**未新开任何 PLM/载荷**。

Turing FECS FEATURE 块与 Ampere 0x8238xx 的对应（相对布局一致）：

| Turing BAR0 | Ampere BAR0 | 语义 |
|---:|---:|---|
| `0x00409650` | `0x00823804` | `FEAT_OVR_PLM`（门，入态已 OPEN） |
| `0x00409654` | `0x00823808` | `FEAT_OVR_QUADRO`（本轮验证对象） |
| `0x00409658` | `0x0082380c` | `FEATURE_OVERRIDE_ECC`（`0x00888888`） |
| `0x0040965c` | `0x00823810` | ECC override 1（`0x002aaaaa`） |
| `0x00409660` | `0x00823814` | `FECS_FEATURE_READOUT`（本轮读回对象） |
| `0x00409664` / `0x0040966c` | `0x0082381c` / `0x00823820` | `SS0` / `SS1` |
| `0x00409668` | `0x00823818` | 速率 readout |

目标值 `0x03900888` 的位义（与 GA102 `dev_fuse.h` 的
`NV_FUSE_FEATURE_OVERRIDE_QUADRO` 完全同构）：
bits 3/7/11 = SMOOTHLINE/POLYMODE/TWOSIDED_LIGHT override，且三字段值
均为 0 (`QUADRO`)；bit20/23 = `TFQ` + override；bit24/25 = `SM_TTU` +
override。

## 操作与读回

### 1) 写前读出（`ssdiag --raw-io`，管理员）

```text
read 0x409650 = 0xffffffff   # FEAT gate OPEN (prior SS transaction)
read 0x409654 = 0x00100080   # Turing Quadro override (stock)
read 0x409658 = 0x00888888
read 0x409660 = 0x000002f3   # FECS_FEATURE_READOUT (stock)
read 0x409664 = 0x88888888
read 0x409668 = 0x00000000
read 0x40966c = 0x00000008
```

完整日志：[`ssdiag_before_read.txt`](ssdiag_before_read.txt)。

### 2) 普通权限写一笔

```text
ssdiag.exe --raw-io --target-offset 0x409654 --value 0x03900888 --select 1f07
```

读回：

```text
poke 0x409654 <- 0x3900888 -> readback OK
read 0x409654 = 0x03900888
read 0x409660 = 0x000003c0   # 0x2f3 -> 0x3c0
```

`0x409660` 变化：低 6 位从 `0x33`（SMOOTH=C3 / POLY=QUADRO /
TWOSIDED=C3）变成 `0x00`（三项全 `QUADRO`），bit8/9 从 `TFQ=0/SM_TTU=1`
变为 `TFQ=1/SM_TTU=1`，Turing 的 bits6/7 保持置位。完整日志：
[`ssdiag_write_quadro.txt`](ssdiag_write_quadro.txt)。

### 3) 恢复原值

```text
ssdiag.exe --raw-io --target-offset 0x409654 --value 0x00100080 --select 1f07
```

读回 `0x409654 = 0x00100080`、`0x409660 = 0x000002f3`。完整日志：
[`ssdiag_restore_quadro.txt`](ssdiag_restore_quadro.txt)。

## OpenGL A/B（同 boot，两次采样）

`renderer = NVIDIA GeForce RTX 2070/PCIe/SSE2`，`OpenGL 4.6.0 NVIDIA 621.01`，
`fbo = 1920x1080`。A = stock `0x409654=0x00100080`，B = `0x409654=0x03900888`。

| Workload | A run1 fps | A run2 fps | B run1 fps | B run2 fps |
|---|---:|---:|---:|---:|
| `baseline_flat_tris`（控制） | 1857.7 | 1498.4 | 1472.8 | 1464.2 |
| `smooth_lines_960k`（`GL_LINE_SMOOTH`） | 17.3 | 17.5 | 470.6 | 451.4 |
| `polymode_wire_640k`（控制，stock 已 QUADRO） | 667.5 | 739.3 | 588.2 | 662.9 |
| `twosided_lit_640k`（`GL_LIGHT_MODEL_TWO_SIDE`） | 63.7 | 63.0 | 2000.4 | 2294.6 |
| `cad_twosided_smooth_wire` | 11.7 | 11.8 | 375.1 | 423.0 |

- `GL_LINE_SMOOTH`：约 **26–27×**（A 均值 17.4 → B 均值 461.0 fps）。
- `GL_LIGHT_MODEL_TWO_SIDE`：约 **32–36×**（A 均值 63.4 → B 均值 2147.5 fps）。
- `cad_twosided_smooth_wire`：约 **32–36×**（A 均值 11.75 → B 均值 399.1 fps）。
- 两个控制项均无提速（flat 在噪声内；`polymode_wire_640k` stock 读回本就是
  `QUADRO`，与 #373 的 0.8× 钟差量级一致）。

原始前瞻输出：[`result_A_run1.json`](result_A_run1.json)、
[`result_A_run2.json`](result_A_run2.json)、
[`result_B_run1.json`](result_B_run1.json)、
[`result_B_run2.json`](result_B_run2.json)。

## 结论与边界

1. **Turing 20 系确实有同一套 Quadro hardware-graphics override**：
   `0x00409654` = `FEAT_OVR_QUADRO`，与 Ampere/Ada `0x00823808` 同位域、
   同字段布局；旧文档/CMP50HX 只称其 unnamed，本轮由读写+readout+A/B 钉死。
2. **EFI 阶段实现方式和 SS0/SS1 完全相同**：`0x409650`（FEAT gate）打开后，
   在 selector 阶段由普通权限（PL0）多写一笔 `0x409654 = 0x03900888`，
   读回 `0x409660`（预期 `0x000003c0`，或按低 10 位掩码检查），不匹配则恢复
   原值并回滚。**无需新 PLM、无需改 V67 载荷**。Turing 的熔丝总开关活副本在
   移位 bank `0x213f0`（冷态实测 `0`；`0x8203f0` 在 TU10x 被 PLM 挡
   `badf5040`，不能作为 Turing 守卫）；Ampere/Ada 仍用 `0x8203f0`。
3. **复位语义**：Turing FEAT 块不活过 FLR（FEAT PLM FLR 后回锁
   `0xffffff8f`；见 [`docs/faq.md`](../../../faq.md)），Turing loader 默认/
   自动路径跳过 FLR（no-FLR handoff），所以该写是 no-FLR-only 状态，本轮
   不需要也不应把 post-FLR 生存性当作判据；若走 `\tx-force-flr.txt` 控制臂，
   按回锁处理。
4. PR #372 已合并（`70bea33d`）；Turing opt-in EFI arm 已按第 2 条接入主线
   （`tx.ini` `quadro` / `\tx-quadro.txt`，默认 OFF；Turing 写
   `0x409654 = 0x03900888`、验证 `0x409660`、以 `0x213f0` 为总开关守卫，
   并在无 FLR 交棒前重新读回）。本轮 `0x409654`/`0x409660` 未做 FLR 单独测试。
   （v2.3.0-rc6 起 Quadro override 改为默认 ON，`quadro = false` /
   `\tx-no-quadro.txt` 显式关闭；本档案记录的是变更前的 opt-in 实证。）

## 贡献

- **hawtmale-oss**（issue [#373](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/373)、
  PR [#372](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/372)）：
  发现并实机验证 Ampere/Ada 的 `FEAT_OVR_QUADRO` + `FEAT_OVR_PLM` 机制
  （GA102 RTX 3080 Ti FE 同 boot A/B 与 opt-in `quadro` loader/sim/ssdiag
  实现）；本证据的 Turing 方向由此延伸。
- **physicsdolphin**（本仓维护者）：RTX 2070（TU106）上的 Turing
  `0x409654`/`0x409660` 读写、readout 与 OpenGL A/B 实证及本档案。

## 文件哈希

| 文件 | sha256 |
|---|---|
| `result_A_run1.json` | `6dab4892bd0fca438e0fbaa8936a3d9be426735c846b5314972d0cb60a9e79db` |
| `result_A_run2.json` | `af8408e61c45181d6a549bd4b25d05085d7fd112e8762db47db8e43b3a888e73` |
| `result_B_run1.json` | `e9cbc7a0698b9cb583cca1fb05abe22c8d06fef0db880a90242d79393a1aef09` |
| `result_B_run2.json` | `e52791ce9b85f77b5b43edf302b48bf2de6c578fc3d2749c06f148bd9d7faa2c` |
| `ssdiag_before_read.txt` | `935901d11ff4dcf0e26b59b8beea5b8d3c7895b5479b76e71748563aa96a6a2f` |
| `ssdiag_write_quadro.txt` | `e492c6d04407d9e7a2fe8bcf218b74d1960c7105c38f121d6fad05f83d327457` |
| `ssdiag_restore_quadro.txt` | `c140c58a1f861d005d79cbca43b1592541b4510714f07dd808cc5501aef30422` |
| `bench_opengl_quadro.py`（上游，未入库） | `84e16f594d8b72b5fc29da372c50fddad9125fac40317a513163297d7db59070` |
