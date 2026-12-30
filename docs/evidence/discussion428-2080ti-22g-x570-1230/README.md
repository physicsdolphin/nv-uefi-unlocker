# Discussion #428 — RTX 2080 Ti 22GB（TU102 `1e07`）X570：v2.3.0-rc6 免 U 盘、68→72 SM、ReBAR 16 GiB、Quadro override（2026-12-30）

来源：[Discussion #428](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/428)（报告者 `TinyTitanPro`，2026-12-30；归档日期 2026-12-30）

## 结论先行

- **平台**：ASUS ROG CROSSHAIR VIII HERO (WI-FI)（BIOS 5601）+ Ryzen 9 5900X + 64 GB DDR4-3200；Windows 11 Pro Insider Preview `26320`；NVIDIA 621.47（`32.0.16.2147`，GSP 模式 `EnableGpuFirmware=1`）；Secure Boot OFF / HVCI OFF；PCIe Gen3 x16（平台上限）。GPU 为 **RTX 2080 Ti 22GB 魔改**，`10de:1e07`，SUBSYS `11017377`，BDF `0b:00.0`，TU102 `die_id=0x162`（`PMC_BOOT_0` 同），VBIOS `90.02.17.40.7c`；默认 320 W / 驱动上限 415 W，SM 上限 2250 MHz。
- **引导方式（免 U 盘）**：系统盘划出 1 GiB FAT32 分区（隐藏盘符），放 `BOOTX64.EFI` + 12 写 all-gates 金标 payload + `tx.ini`；每次冷启动 F8 → `UEFI OS`，5 秒自动执行并链载 `bootmgfw.efi`。该方式作为社区常驻引导分区记录，非本项目官方交付路径。
- **工具/配置**：v2.3.0-rc6（2026-12-29 19:08:06 +08:00 构建）；payload `v67-tu10x-four-plm.bin` all-gates 12 写金标，SHA-256 `91065d95…`（旧 2 写 ss 金标 `b0ec9029…` 在 TPC 阶段前会被拒绝）；`tx.ini`：`i_know_what_i_am_doing = 5`、`chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`、`rebar = 14/9`、`rebar_realloc = best-effort`、`rebar_then_tx = true`、`tpc_unlock = all-off`；rc6 默认 Quadro override ON。
- **TPC / CUDA**：`tpc_unlock = all-off` 把 **34→36 TPC / 68→72 SM**（满血 TU102，理论上限 +5.9%）；`OPT/STATUS before=[0x1,0x1,0,0,0,0,0]` → after 全 0；`CTRL/DEFECTIVE/DISABLE_CP` 前后全 0（GPC0/GPC1 各一个干净 `[OFF]`，无 DEF/CP）；`SHADOWS restored=8 failed=0 non_overridable_dropped=2`、`EN_SW 0x0→0x1`；`GR_TOPO=0x0b060006` 与 `RING_ENUM_GPC=6` 不变；CUDA `cuDeviceGetAttribute(MULTIPROCESSOR_COUNT)=72` 交叉证实。
- **ReBAR**：`rebar=14/9` + `rebar_realloc=best-effort` → **16 GiB 孔径 + 32 GiB 广告顶档**（`ctl 0x00000e01`，`nvidia-smi` `BAR1=16384 MiB`）；Stage B 将父桥 prefetch 扩到 `[0x1800000000, 0x7ff20fffff]` 并把 BAR1 重定位到 `0x1800000000`。
- **Quadro override（rc6 默认 ON）**：`0x409654=0x03900888`（was `0x01100080`），`READOUT_0 0x409660=0x000002f3→0x000003c0`（`& 0x33f == 0x300`）；Turing no-FLR 交棒前读回保持。
- **all-gates 12 写 payload**：FEAT SS0/SS1 + 8 个 PLM 门全开 + WPR2 清零；交棒前 `CANARY intact(0x0164c0de/0x0165cafe)`；`HANDOFF-OUT ... tu10x:unlock=true`。
- **Windows 侧交叉验证**：`MULTIPROCESSOR_COUNT=72`、`WARP_SIZE=32`、`BAR1 Total=16384 MiB`、PCIe Gen3 x16。

## 判读与限制

1. **第二个 `1e07` 2×健康 OFF → 36/36 TPC / 72 SM 的明确现场样本**（另一份为 #362，LEGACY 610.88、ReBAR 256 MiB）；本样本同时展示 rc6 的 `tpc_unlock=all-off` + 16 GiB ReBAR + Quadro override 三项共存于同一 boot。
2. **Windows 侧 ssdiag 探针驱动失败**：`ssdiag 0.9.5 / 0.9.13` 提权运行报 `StartService failed: win32 1450`（签名 Valid Intel、Secure Boot/HVCI OFF、blocklist 未命中，原因未定）；故 TPC 矩阵取自 EFI `loader.log`，系统侧仅由 CUDA 驱动/`nvidia-smi` 交叉证实，无同 boot ssdiag UNLOCKED 读回。
3. **无性能 A/B、无长稳/温度/功耗、无 S3/S4 测试**；报告者注明全部状态易失（断电 / S3 后需重放引导，ReBAR 亦不兼容 S3）。
4. **不要用 `rebar=15/9`**：报告者引官方 D#324 记录 TU10x 22GB 低基址交棒失败；14/9（16 GiB 孔径 + 32 GiB 广告顶档）在本机稳定。TPC 逐卡看熔丝：本卡两处是干净 OFF，若为 DEF 则 `all-off` 无收益，切勿用 `all-off-def`。
5. **免 U 盘引导分区**：属社区内部 FAT32 分区 + 固件启动项形态（非官方 installer，不背书、不承诺兼容）；常驻启动项风险模型由使用者自担，参见 `docs/community-reports.en.md` §Community no-USB tool records。
6. 无原始 `loader.log`/`tx.ini` 文件附件，本目录为报告正文的归档摘要。

## 关联

- 同卡型：`docs/evidence/issue362-1e07-2080ti-tpc-legacy/README.md`（#362）、`docs/evidence/issue363-1e07-2080ti-1off-1def/README.md`（#363）、`docs/evidence/d358-1e07-2080ti-alloffdef-1227/README.md`（D#358 评论 20808230）
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（TU102 节）、`docs/turing-tpc-unlock-matrix.md`
- 原始讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/428>
