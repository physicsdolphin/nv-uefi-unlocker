# Issue #508 — Palit RTX 2070 SUPER（TU104 `10de:1e84`）：rc7 20→23 TPC / 40→46 SM，ReBAR 8192 MiB，`preload = true` 绕过 reconnect 黑屏（2026-12-31）

来源：[Issue #508](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/508)（报告者 `Rainy-Scenes`，2026-12-31T12:50:34Z 提交；labels `documentation`/`report`/`TU10X`/`desktop`；归档 2027-01-01，3 条维护者回复）

## 结论先行

- **rc7 解锁成功 + ReBAR 8192 MiB**：Palit RTX 2070 SUPER 8 GB（TU104 A1 `10de:1e84`，VBIOS `90.04.76.80.3B`，Micron GDDR6）用官方 **v2.3.0-rc7**（无源码修改）+ `ssdiag 0.9.14`；`tpc_unlock = all-off`、`quadro = true`、`rebar = auto`、`rebar_realloc = best-effort`、`preload = true`。
- **结果**：20 → **23 TPC**，40 → **46 SM**，2560 → **2944 CUDA**；Quadro `0x03900888`、`READOUT_0 0x2f3→0x3c0`、SS0 `0x88888888`、SS1 `0x8`、`FEAT_PLM=0xffffffff`、canary intact、BAR1 8192 MiB（`size_idx 13`）；GPU-Z 2944 CUDA / 184 TMU / ReBAR Enabled。仍有 1 个原厂禁用 TPC 保持禁用。
- **ReBAR 黑屏与 workaround**：未加 `preload = true` 时，512 MiB 与 8192 MiB BAR1 配置都在 `CHAIN: reconnect pass` 黑屏（最后日志 `CHAIN: reconnect skipped on NVIDIA display`）；加 `preload = true` 后两种 BAR1 均正常进 Windows。报告者未定位根因（维护者回复已定位为 SBR 只恢复目标函数、兄弟函数 BAR/ROM/COMMAND 被复位，见下）。
- **维护者回复（2026-12-31）**：`main@ea484587` 已加入 SBR 前快照/后恢复所有 sibling 的 BAR/ROM/COMMAND + post-SBR settle polling；release 页附预编译 `bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`（SHA-256 `eff9db65…`），请报告者用 `preload = false` 复测并回传 `loader.log`。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Rainy-Scenes` |
| Issue | [#508](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/508)（2026-12-31T12:50:34Z；labels `documentation`/`report`/`TU10X`/`desktop`；3 条评论，均维护者） |
| GPU | Palit RTX 2070 SUPER 8 GB，TU104 A1 `10de:1e84`（VBIOS `90.04.76.80.3B`，Micron GDDR6） |
| 平台/系统 | ASUS TUF GAMING B660M-PLUS WIFI D4（BIOS 4003），i9-12900K，32GB DDR4；Win11 26H2 `26300.10251`；NVIDIA 610.88（GSP 610.57.01）；A4G on、ReBAR on、CSM off、SB off；内部 SSD 512MB FAT32 分区（Samsung SSD 980）+ 固件第一启动项（0 秒倒计时）；未改 ESP/VBIOS |
| 工具 | 官方 `v2.3.0-rc7`，无源码修改；`ssdiag 0.9.14`；最终 `tx.ini`：`tpc_unlock=all-off`、`quadro=true`、`rebar=auto`、`rebar_realloc=best-effort`、`preload=true`、`chain_target`、`i_know_what_i_am_doing=0` |
| 结果 | 20→23 TPC / 40→46 SM / 2560→2944 CUDA；Quadro `0x03900888`、READOUT_0 `0x2f3→0x3c0`；BAR1 8192 MiB；`preload=true` 解决 512/8192 MiB 的 reconnect 黑屏 |

## 判读与限制

1. **根因与修复**：rc7 的 `GPU-SBR` 只恢复目标函数（fn0），SBR 复位所有 sibling（audio / USB-C xHCI / PPC），其 BAR/ROM/COMMAND 被清零；`CHAIN: reconnect pass` 重新绑定 xHCI 等 sibling 时卡死。`main@ea484587` 的 sibling 快照/恢复 + settle polling 是修复；本报告 `preload=true` 只是绕过整个 reconnect pass 的 workaround。仍需在修复版上用 `preload=false` 复测。
2. **单卡/单次**：未做长时间稳定性、Tensor 性能 A/B、Quadro 应用级验证、S3/S4；仍留 1 个原厂禁用 TPC；未给出 `loader.log` 附件文本。
3. **非 ReBAR 独立变量**：报告者先后验证 512 MiB 与 8192 MiB 均在无 preload 时挂，说明与 BAR1 大小无关，支持 SBR sibling 复位解释。
4. **启动项**：报告者把内部 SSD loader 设为固件第一启动项、0 秒倒计时；这是其自担的常驻/免 U 盘用法，项目主线文档只记录不背书。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-508-body.md`](issue-508-body.md) | Issue #508 正文快照（UTF-8，LF） | 7,557 | `999418d5242b0babdd3b09ce8cda7065b1f293cd3ae174914f0ad01e9ecace66` |
| [`issue-508-comments.md`](issue-508-comments.md) | Issue #508 评论快照（3 条，UTF-8，LF） | 4,438 | `8704785dcca80f277c87e4d0da6720def8ad7f6252ec69cb1f04e749d1606417` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/508>
