# Issue #647 — JGINYUE B85M VH PLUS（Haswell，A4G-off/CSM）+ GTX 1650 TU106 `10de:1f0a`：`acpi_widen=auto` + `rebar_route=auto`（ECAM）→ 4 GiB BAR1 + 3-GPC 解锁（2027-01-02）

来源：[Issue #647](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/647)（报告者 `rasfsaf`，2027-01-02T01:42:43Z 提交；原无 labels，归档时补 `documentation`, `report`, `TU10X`, `desktop`；0 条评论；正文英文）。Gist `loader.log`（108,831 B，https://gist.github.com/rasfsaf/b3fb81d6ae312b4621e4395ab5a694be ）已下载归档。

## 结论先行

- **卡与平台**：JGINYUE B85M VH PLUS（Intel B85 / Haswell 根 `8086:0c08`，BIOS `4.6.5` 2019-07-06，**A4G off / 无 ReBAR 选项**，CSM present）；Intel Xeon E3-1231 v3（39-bit physical，8 启用线程，MTRR UC/WC OK）；NVIDIA GeForce GTX 1650 **TU106**（`10de:1f0a`，SUBSYS `145C10DE`，`PMC_BOOT_0=0x166000a1`）；Windows 10 Home 22H2（`19045`）+ NVIDIA 驱动 **617.14**（`32.0.16.1714`）。
- **构建**：`main` commit `a284f28`（`cargo efi-tx`, release），`BOOTX64.EFI` SHA-256 `6E607FA2C13C5F7CCB7ABE366934D00EA1911818A1F7F73E4B7835839C9FAF27`；**本地 main 构建，非官方发布包**。
- **`tx.ini`**：
  ```ini
  i_know_what_i_am_doing = 3
  output = quiet
  gpc_unlock = all-off
  tpc_unlock = all-off
  rebar = auto
  rebar_route = auto
  rebar_realloc = auto
  acpi_widen = auto
  preserve_log = true
  ```
- **首次尝试成功**：在无 A4G/无 ReBAR 的 B85 老平台上同时完成 ACPI 窗口扩宽、ReBAR 重分配（ECAM Config 路线，无 SBR）和 3-GPC 核心解锁，`nvidia-smi` 确认 **BAR1 256 MiB → 4096 MiB** 且解锁保持。
- **Stage C `acpi_widen=auto`**：`AUTO target 0000:01:00.0 usable FB 4096 MiB (LOCAL_MEMORY_RANGE) -> ReBAR rung 12/6 demand 0x100000000 (4096 MiB)`；选中窗口 `[0x500000000, +0x104100000)`（`TOUUD raw=0x41f000001`，65 次采样 `page_tables_identity_writable=Some(true)`，8 CPU MTRR UC/WC）；生成 SSDT `len=469 sha256 c022802eb1155469`，DSDT `_CRS -> WCRS`（`sha256 58962ca9a03f4c6f -> 08d188167171c7dc`），读回校验通过。
- **Stage B `rebar_realloc=auto`**：扩父窗 `pf [0xe0000000, 0xf1ffffff] -> [0x500000000, 0x601ffffff]`，BAR1 `0xe0000000 -> 0x500000000`，兄弟 BAR3 `0xf0000000 -> 0x600000000`；`witness BAR1[0]` @`0x500000000` marker `0xa5c35a3c` 读回/恢复 Pass。
- **`rebar_route=auto`（Config via ECAM，无 SBR）**：`PciIo extended config 0x100 unavailable - probing validated ECAM fallback` → `transport = validated ECAM at 0xf8100000`；cfg `0x610: 0x00001001 -> 0x00001b01`，cfg `0xbbc` mask `0x0001fc00`，cfg `0xbc0: 0x00000801 -> 0x00000c01`（`size_idx 12` = 4096 MiB）；post-pair base marker 验证 PASS @`0x500000000`。
- **两段式整 GPC 解锁 + FLR 后 ReBAR 重放**：`POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=3 (GR_TOPO=0x4020003 RING_ENUM_GPC=0x3 STAT_GPC=0x38)`；`TU10X-PASS2: POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008`；`GPC-FLR: ReBAR pair re-applied and readback-verified after the two-pass FLR`（witness Pass）；`QUADRO 0x409654=0x03900888 (was 0x01100080) READOUT_0 0xf3->0x3c0`；`HANDOFF-OUT ... tu10x:unlock=true`（canary intact，native GOP `1920x1080` 重建）。
- **Windows 验证**：`nvidia-smi -q -d MEMORY` 显示 `FB Memory Usage: Total 4096 MiB`、**`BAR1 Memory Usage: Total 4096 MiB`（原 256 MiB）**；Windows PCI 内存资源显示 BAR3 重定位到 `0x600000000 - 0x601FFFFFF`（32 MiB）。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-647-body.md` | 3,832 | Issue 正文全文（英文） |
| `loader.log` | 108,831 | 完整 UEFI loader 日志（Gist 镜像） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- S3/S4 睡眠/休眠未测；仅单机单卡单次。
- 使用本地 `main` commit `a284f28` 构建（非官方 release 二进制）。
- 无性能基准、无长稳/功耗/温度测试；`preserve_log = true` 与 `i_know_what_i_am_doing = 3` 属报告者自选配置。
- 4 GiB BAR1 来自本工具 `acpi_widen/rebar_realloc/route` 路径，非平台 BIOS 原生 ReBAR。

## 关联

- 同 `1f0a`：#449（首满 36 SM）、#538（24 SM）、#637（24 SM + GSP-off Code 43）、#642（rc8 满 36 SM）；ReBAR 老平台路线：#88（A4G/ReBAR 非硬前提）、rc8 ReBAR 自动多路线文档。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU106 节；社区报告：`docs/community-reports{,.en}.md`。
