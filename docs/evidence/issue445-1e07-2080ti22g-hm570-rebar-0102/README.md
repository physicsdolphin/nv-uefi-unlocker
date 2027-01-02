# Issue #445 — 魔改 RTX 2080 Ti 22G（`10de:1e07`）+ Intel HM570：rc6 内置 SBR 挂死 → rc8 `rebar_route = config` 32 GiB BAR1 成功（2027-01-02）

来源：[Issue #445](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445)（报告者 `clfr41`，2026-12-30T09:37:02Z 创建；7 条评论；归档 2027-01-02）。

## 结论先行

- **原始问题（rc6）**：`v2.3.0-rc6` 在 Intel HM570（根端口 `8086:9a01`）+ 魔改 RTX 2080 Ti 22G（`10de:1e07`，22 GB 改卡）上启用 `rebar = 14/9` + `rebar_realloc = best-effort` + `rebar_then_tx = true` 时，内置 SBR 等待 2 s 后读 `01:00.0` vendor 返回 `0xffff`，事务中止且不链载。去掉 ReBAR 后同一配置 `tpc_unlock = all-off` 稳定完成 **34→36 TPC / 68→72 SM（4352→4608 CUDA）**：原文为 `active TPC 34 -> 36, SM 68 -> 72`、`STATUS` GPC0/GPC1 两个健康 `[OFF]` 回收，SS0/SS1/Quadro/canary 读回通过。
  - 原文 `nvcuda.dll` 报 `SM=72 | CUDA_CORES=4608 | CC=7.5 | MEM=22210.25 MiB`，`ssdiag` 报 `36/36 TPC active = 72/72 SM`。
- **rc8 修复确认（Config route，无 SBR）**：报告者用官方 **`v2.3.0-rc8`** 测试 `rebar_route = config`（PciIo extended config，绝不发 SBR），最终确认 **32 GiB（`rebar = 15/9`）可用**：
  - 冷断电后启动：**Code 0**，`nvlddmkm` 运行，`nvidia-smi` BAR1 **32768 MiB**，FB **22528 MiB**，CUDA **72 SM**；
  - 成功后立即正常重启：同样成功（含 NVML 与 CUDA）；
  - EFI 读回：`rebar = 15/9` → `0xbc0=0x00000f01`（`size_idx 15`）；`68→72 SM`；`REBAR-CONFIG: FINAL mask 0x000ffc00 -> 0x000ffc00, ctl 0x00000f01 - config-space override verified`；全文见评论 7 的 `loader.log` 节选。
- **可用配置（报告者最终保留在盘上）**：

```ini
i_know_what_i_am_doing = 5
tpc_unlock = all-off
rebar = 15/9
rebar_route = config
rebar_realloc = best-effort
rebar_then_tx = true
```

- **8/16 GiB rung 的 Windows 侧失败（同一 rc8 / 同一 EFI 几何）**：8 GiB（`13/9`）与 16 GiB（`14/9`）仍出现 Windows **Code 43**（8 GiB 的 `ssdiag` 仍能读到 `UNLOCKED`、BAR1 8192 MiB；`PnPUtil` 为 `CM_PROB_FAILED_POST_START (43)`；16 GiB 首次 boot 有 `VIDEO_MINIPORT_FAILED_LIVEDUMP 0x1B0 / STATUS_INSUFFICIENT_RESOURCES` 说明，后续一次 16 GiB 冷启 BSOD 为 `PFN_LIST_CORRUPT 0x4E/7`，报告者指出旧 dump 也有同 GPU-Z 驱动栈，不能直接归因 ReBAR）。报告者称五次运行的 supported mask（`0x000ffc00`）、BAR1 base（`0x4800000000`）、父窗（`0x4800000000–0x50020fffff`）与三个 sibling 目标地址相同；因此当前更应关注「所选 aperture 相对 VRAM/最大 advertised 值」的 Windows 驱动接受条件，而不是地址本身。**32 GiB 是报告者确认可用的 rung。**
- **原 SBR 挂死路径不再需要复测**：`rebar_route = config` 在 Turing 上绕过 SBR，不触碰 reset-gated BAR0 XVE 页；本 issue 的原始 SBR `vendor 0xffff` 中止路径已被 Config route 绕开，且 32 GiB config 实测成功。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `clfr41` |
| Issue | [#445](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445)（2026-12-30T09:37:02Z；labels `bug`/`documentation`/`report`/`TU10X`/`desktop`/`modded`/`UEFI`；7 条评论） |
| GPU | ASUS DUAL-RTX2080TI-A11G 魔改 22GB，TU102 `10de:1e07`，SUBSYS `86681043`，VBIOS `90.02.0b.00.90`，`PMC_BOOT_0=0x162000a1`，BDF `0000:01:00.0`；报告者称当前 VBIOS 含 Samsung 16 Gbit GDDR6 profile（RAMCFG 0x06），改卡历史/ROM 是否与工厂 stock 逐字节相同无法核实 |
| 平台 | INTEL HM570，AMI BIOS `THM570111`（2023-06-09），Intel 11th-gen ES（`Genuine Intel(R) CPU 0000 @ 2.60GHz`），根端口 `0000:00:01.0`（`8086:9a01`），~24 GiB RAM |
| OS / 驱动 | Windows 10 IoT Enterprise LTSC 19044，Secure Boot OFF、HVCI OFF；NVIDIA 582.99（`32.0.15.8299`），GSP mode（`EnableGpuFirmware=1`，GSP `580.196.03`） |
| 工具 | 原始失败轮 `v2.3.0-rc6`（12-write all-gates payload `v67-tu10x-four-plm.bin`，SHA-256 `91065d95…`，BADGE 来自主机 582.99）；成功轮官方 **`v2.3.0-rc8`**；`ssdiag 0.9.13` |

## rc8 结果表（报告者评论 7，全部走 PciIo extended config，无 SBR）

| Requested BAR1 | Boot | EFI control readback | Windows result |
| --- | --- | --- | --- |
| 16 GiB (14/9) | Original report (rc6) | — | rc6 SBR `vendor 0xffff` 中止；rc8 原 16 GiB 轮 Code 43；BOOT resource 16 GiB，有 graphics live dump |
| 8 GiB (13/9) | rc8 follow-up | `0xd01` | Code 43；`ssdiag` 仍读到 `UNLOCKED`、BAR1 8192 MiB |
| **32 GiB (15/9)** | **Full power-off, then boot** | `0xf01` | **Code 0，`nvlddmkm` 运行，BAR1 32768 MiB，FB 22528 MiB，CUDA 72 SM** |
| **32 GiB (15/9)** | **Normal restart immediately following success** | `0xf01` | **同样成功（NVML + CUDA）** |
| 16 GiB (14/9) | Full power-off, then boot | `0xe01` | EFI 通过；登录阶段 BSOD；`nvlddmkm` 已在 unloaded list，无确认 PnP code |

报告者说明：五次运行都有相同 supported mask `0x000ffc00`、BAR1 base `0x4800000000`、父 PF window `0x4800000000–0x50020fffff` 和三个 sibling 目标地址（`0x5000000000`、`0x5002000000`、`0x5002040000`）；`loader.log` 节选展示 16 GiB 原始失败轮的 Stage B 与 config 写入细节（`REBAR-CONFIG: cfg 0x610 read 0x00001001` → `wrote 0x00001c81`，`0xbbc mask 0x000ffc00`，`0xbc0 read 0x00000801` → `wrote 0x00000e01` 等）。未做去掉 `tpc_unlock` 的对照，也未验证 8/16 GiB Windows Code 43 的根因。

## 判读与限制

1. **Config route 是解决原始 SBR 挂死的有效路径**：rc8 在 `rebar_route = config` 下跳过 SBR，EFI `REBAR-CONFIG` 与 BAR1 witness 读回均通过；MSI X299/Z690 的同类 `GPU-SBR` 挂点（见 #558）也由同一路线绕过。
2. **32 GiB 可用、8/16 GiB 在 Windows 失败**：这是一张 22 GB 改卡，BAR1 32 GiB 大于实际 VRAM；8/16 GiB 的 Code 43 仍是待解释的 Windows/驱动行为，但用户目标（可用大 BAR1）已通过 `15/9` 达成。不能把 8/16 GiB 失败外推为普适规律。
3. **未归档原始完整日志**：报告者明确表示完整日志保留在本地；归档里只有评论 7 的 `loader.log` 节选（含 placement/config readback）。无 ROM/PROM hash、无锁定态 ssdiag、无性能 A/B、无长稳/S3/S4；VM 功率/温度/时钟未测，改卡硬件可靠性未知。
4. **非默认组合**：22 GB 改卡、`i_know_what_i_am_doing = 5`、`tpc_unlock = all-off`、`rebar_route = config`、`rebar_realloc = best-effort`、`rebar_then_tx = true` 均为报告者显式配置；原始 SBR 路径本身未在 rc8 重测。

## 归档文件

| 文件 | 内容 |
| --- | --- |
| [`README.md`](README.md) | 本归档说明 |
| [`issue-445-body.md`](issue-445-body.md) | Issue #445 正文快照（UTF-8，LF，去 BOM） |
| [`issue-445-comments.md`](issue-445-comments.md) | Issue #445 7 条评论快照（含 rc8 最终结果与 `loader.log` 节选） |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 本目录文件 SHA-256 清单 |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445>
