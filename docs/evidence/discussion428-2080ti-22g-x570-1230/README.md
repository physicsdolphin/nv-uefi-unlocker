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
2. **Windows 侧 ssdiag 探针驱动失败**：`ssdiag 0.9.5 / 0.9.13` 提权运行报 `StartService failed: win32 1450`（签名 Valid Intel、Secure Boot/HVCI OFF、blocklist 未命中，报告者未确认根因）；故 TPC 矩阵取自 EFI `loader.log`，系统侧仅由 CUDA 驱动/`nvidia-smi` 交叉证实，无同 boot ssdiag UNLOCKED 读回。**维护者说明（2026-12-30）**：1450 是 `ERROR_NO_SYSTEM_RESOURCES`，含义是 Windows SCM/内核拒绝启动临时探针驱动，不是 GPU/解锁失败，也未必是内存不足；常见根因是安全软件的“驱动漏洞利用拦截”（如火绒会拦下 `ssdiag-pmxdrv-<pid>.sys`，信任 exe/目录不够，需给 pmxdrv SHA1 `9e5fcaea33c9a181c56f7d0e4d9c42f8edead252` 加信任例外），其余可查残留服务/设备、并发占用、AV/EDR 隔离日志或重启后再试。ssdiag 新版已把 1450/31/577/1275/1084 等 `StartService` 错误翻译为英文含义与排查提示。
3. **无性能 A/B、无长稳/温度/功耗、无 S3/S4 测试**；报告者注明全部状态易失（断电 / S3 后需重放引导，ReBAR 亦不兼容 S3）。
4. **`rebar=14/9` vs `15/9`（含维护者更正，2026-12-30）**：报告者认为不开 32G 是为了避免影响解锁，这是**误判**。SS/TPC/Quadro 解锁在 PLM/FEAT/TPC 事务阶段完成，与 ReBAR pair / Stage B 无因果；D#324 的低基址/高位失败都发生在 BAR1 放置与 Windows 交棒阶段，不是解锁阶段失败：低基址 `0x50000000` 下 `11/9` 扩容被对齐截断为 0，EFI 读回仍全绿（PLM `0xffffffff`/SS0 `0x88888888`），但 Windows 启动硬死锁；`Above 4GB MMIO BIOS assignment` 打开后 BAR1 到 `0x6000000000`，`11/9` 正常交棒并由 Windows arbiter 扩到 32G（size_idx 15）；一步 `15/9` 仍交棒失败。本机 `14/9` 已给 16 GiB 孔径并保留 32 GiB 广告顶档（`ctl 0x00000e01`），它规避的是交棒/BAR1 放置风险，而不是“32G 会破坏解锁”。TPC 逐卡看熔丝：本卡两处是干净 OFF，若为 DEF 则 `all-off` 无收益，切勿用 `all-off-def`。
5. **免 U 盘引导分区**：属社区内部 FAT32 分区 + 固件启动项形态（非官方 installer，不背书、不承诺兼容）；常驻启动项风险模型由使用者自担，参见 `docs/community-reports.en.md` §Community no-USB tool records。
6. 无原始 `loader.log`/`tx.ini` 文件附件，本目录为报告正文的归档摘要。

## 关联

- 同卡型：`docs/evidence/issue362-1e07-2080ti-tpc-legacy/README.md`（#362）、`docs/evidence/issue363-1e07-2080ti-1off-1def/README.md`（#363）、`docs/evidence/d358-1e07-2080ti-alloffdef-1227/README.md`（D#358 评论 20808230）
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（TU102 节）、`docs/turing-tpc-unlock-matrix.md`
- 原始讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/428>
