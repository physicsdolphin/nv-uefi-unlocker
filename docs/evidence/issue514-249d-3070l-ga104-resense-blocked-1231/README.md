# Issue #514 — RTX 3070 Laptop（GA104 `10de:249d`）GA104 TPC-EDIT：6写/59写/强制 resense 全部 `ResenseBlocked` / `ResenseNoEffect`（2026-12-31）

来源：[Issue #514](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/514)（报告者 `YMSWSWDZ`，2026-12-31T14:00:06Z 提交；labels `documentation`/`report`/`ampere`/`mobile`；归档 2027-01-01，1 条补充证据评论）

## 结论先行

- **GA104 首个 TPC-EDIT 逐路径负结果**：MECHREVO GM7AG7N（i7-12700H，Win11 26H2，driver 596.21 LEGACY，SB off/CSM off，ReBAR 8192）上的 RTX 3070 Laptop（`10de:249d`，SUBSYS `11891D05`，VBIOS `94.04.83.00.5d`，`PMC_BOOT_0=0xb74000a1`，die `0xB74` = GA104 6 GPC × 4 TPC × 2 SM）原厂 **20/24 TPC = 40/48 SM**（GPC0/1/2.TPC0 为健康 OPT OFF，GPC3.TPC1 为 DEF，GPC4/5 全开；`DSOV=1`、`SECURE_FUSE_RESENSE_DISABLE=1`、`EN_SW_OVERRIDE=1`）。
- **实验链**：基于 `v2.3.0-rc-ampere-diag`（commit `fb9cf5c1…`）加本地 GA104 die 表 + sense probe（本地修改，非上游）：
  - Run A 官方 diag loader + 六写：`DIE unknown (die_id=0x000)` → Preflight 拒绝，零 TPC 写。
  - Run B 本地 v1（GA104）+ 六写 payload（fnv `0x03f94c46`）：`DIE GA104`，`0x821058=1` → **ResenseBlocked**，20→20 TPC。
  - Run C v1 + 59 写回退（所有 12 OPTB PLM 打开，fnv `0x16c1113d`）：仍 `0x821058=1` → **ResenseBlocked**，20→20。
  - Run D v2 sense-probe + 59 写：host L0 写 0 到 `0x821058`/`0x820084` 被拒（读回 1）；强制 host Row-0/1 sense 后 `DEBUGCTRL bit5` 不 latch、`FUSE_CTRL after_cmd=0xe0040000 nonidle=false`、`shadows_changed=0`、`DSOV=1` → **ResenseNoEffect**；TPC/OPT/DEF 不变。
- **结论（观察）**：该 GA104 样本的软件可达 TPC re-sense 路径闭合；恢复=完全断电冷启（易失状态，VBIOS/ESP/NVRAM 未动）。本地修改与 59 写 fallback 不作为上游建议。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `YMSWSWDZ` / `YMSWSWDZ_tj` |
| Issue | [#514](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/514)（2026-12-31T14:00:06Z；labels `documentation`/`report`/`ampere`/`mobile`；1 条评论） |
| GPU | RTX 3070 Laptop GPU，GA104 `10de:249d`（SUBSYS `11891D05`，BDF `01:00.0`，VBIOS `94.04.83.00.5d`，`PMC_BOOT_0=0xb74000a1`，die `0xB74`，6 GPC×4 TPC×2 SM=48 SM full die） |
| 平台/系统 | MECHREVO Kuangshi X Series GM7AG7N（BIOS N.1.13MRO16，2022-06-24），i7-12700H；Win11 26H2 `26300.10251`；NVIDIA 596.21 LEGACY；SB off、CSM off、ReBAR 8192（size_idx 13）；FAT32 SD 读卡器 U 盘一次性启动；双显混合但 nvidia-smi display_active=Enabled |
| 工具 | `v2.3.0-rc-ampere-diag`（`fb9cf5c1…`）+ 本地 v1/v2 loader（GA104 表 / L0 probes / sense probe）；六写 `d2a536b0…` fnv `0x03f94c46`；59写 `ede94c35…` fnv `0x16c1113d`；`ssdiag 0.9.13` 只读 |
| 结果 | 原厂 20/24 TPC=40/48 SM（3 OPT OFF + 1 DEF）；六写/59写均 `0x821058=1` → ResenseBlocked；强制 sense `DSOV=1`、shadows_changed=0 → ResenseNoEffect；20→20 TPC 不变；证据 zip `nvuu-ga104-249d-evidence-issue514.zip`（95,019 B，SHA-256 `2d2a7f81…`）未镜像 |

## 判读与限制

1. **非成功解锁记录**：这是 GA104 TPC-EDIT 失败路径的完整记录，证明 30 系消费卡/移动卡上 `0x821058=1` + `DSOV=1` 同时阻断六写、59 写与强制 host sense；与 #482（GA104 `2487` 只读）、#169/#404/#421/#470（GA102 同样 ResenseBlocked）同族。
2. **本地修改**：GA104 die 表、L0 probe、sense probe 均为报告者本地修改，非上游发布；本报告也不提议合并。59 写 fallback 的 FNV 不匹配警告是预期。
3. **性能/持久性未测**：无性能 A/B、无 S3/S4、无驱动重载/RTD3 后持久性；`OVR` 对本卡不适用（3 个 OFF 是 OPT 层 `[OFF]`，不是 plain RECONF）。
4. **附件未镜像**：证据 zip 的哈希与文件清单在评论中给出；本归档保存正文与评论快照，不包含二进制 zip/日志。Run A–D 的关键寄存器行已在正文/评论列出。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-514-body.md`](issue-514-body.md) | Issue #514 正文快照（UTF-8，LF） | 13,377 | `e6d85505bc4f4b40365eb2e42331486e17cdebafea20821ba3424b30035f791d` |
| [`issue-514-comments.md`](issue-514-comments.md) | Issue #514 评论快照（1 条，UTF-8，LF） | 1,574 | `2aee6d61c95d7131979aee03628eff7ea6cb0aebe1769e8938788d8a46354cbc` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/514>
