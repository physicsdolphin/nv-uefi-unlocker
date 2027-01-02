# Issue #550 — ASUS RTX 2070 SUPER TU104（`10de:1e84`）+ ASUS ROG STRIX Z370-F：rc8 修复 ReBAR 黑屏，40→46 SM + 8 GiB ReBAR；鲁大师/Time Spy 性能分享（2027-01-02）

来源：[Issue #550](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/550)（报告者 `StormAlexZhang`，2027-01-01T06:22:14Z 创建；2027-01-02T04:00:14Z 最终成功报告；issue 已由作者关闭为 completed；labels `bug`, `documentation`, `TU10X`, `desktop`, `UEFI`, `OS/Platform`；归档 2027-01-02）。

## 结论先行

- **卡与平台**：ASUS GeForce RTX 2070 SUPER 8G，TU104 A1，`10de:1e84`（SUBSYS `1043:8708`，VBIOS `90.04.76.00.C4`，`PMC_BOOT_0=0x164000a1`，8192 MB Samsung GDDR6）；Intel Core i7-8700K + ASUS ROG STRIX Z370-F GAMING（BIOS 3004）+ 32 GB DDR4-3200；Windows 10 64-bit + NVIDIA `32.0.16.2147`（621.47 DCH）；纯 UEFI、CSM off、Secure Boot off（报告正文）；native BAR1 256 MiB。
- **问题（rc7）**：`tpc_unlock = all-off` + `rebar = auto` + `rebar_realloc = best-effort` + `rebar_then_tx` 组合在进入系统时黑屏；只开 TPC unlock 则正常。rc7 日志显示 ReBAR 窗口排布/读回本身成功，但 SBR 后同级功能 `01:00.2`（USB-C xHCI `10de:1ad8`）的 COMMAND 被复位成 `0x0000`，且 Stage B 将 sibling BAR 搬迁到 `0x2202000000/0x2202040000`；随后 `CHAIN: reconnect pass` 对复位/搬迁后的 xHCI 重新绑定驱动时挂死（最后一行 `reconnect skipped on NVIDIA display`，没有 `pass done`）。与 #508/#517 同签名。
- **rc8 修复确认（作者最终报告）**：使用官方 **v2.3.0-rc8**（`nv-uefi-unlocker-v2.3.0-rc8.zip`，SHA-256 `8db401af803b3cb2959b07609f132f9182cb1316f2fdf25b0fcd1a74f23aaf40`），配置保留默认 ReBAR 路线：

```ini
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
i_know_what_i_am_doing = 5
tpc_unlock = all-off
rebar = auto
rebar_route = xve_pair
rebar_realloc = best-effort
rebar_then_tx = true
reconnect = on
output = normal
```

  rc8 日志确认 SBR sibling 快照/恢复生效（`01:00.2 cmd=0x0006` 读回 OK），且 Stage B 走 **`PRESERVE-SELECT: validated downward expansion base=0x2c00000000 ... zero sibling relocations`**，所有 sibling BAR 保持原地址；随后 `CHAIN: reconnect pass done` → `CHAIN-BOUNDARY: StartImage enter`，Windows 正常启动。
- **rc8 成功结果**：`RESULT OK - active TPC 20 -> 23, SM 40 -> 46`（46 SM = 2944 shader），SS0=`0x88888888`、SS1=`0x8`、Quadro/READOUT 正常，BAR1 写入 `size_idx 13`（8192 MiB）读回 OK；GPU-Z 显示 **2944 Unified Shaders / Resizable BAR Enabled**，设备管理器无 Code 43；30 分钟内无 `nvlddmkm`/WHEA/显示错误；`FINAL: transaction complete, all DMA released, bridge BME restored`。
- **性能分享（作者报告，同机三状态对比）**：

  **鲁大师显卡分数**

  | 状态 | SM | ReBAR | 显卡分数 | 相对未解锁 |
  | --- | ---: | --- | ---: | --- |
  | 未解锁（状态 A） | 40 | off | 383,861 | — |
  | 仅 TPC 解锁（状态 B） | 46 | off | 405,555 | **+5.65%** |
  | 解锁 + ReBAR（状态 C） | 46 | 8 GiB | 419,377 | **+9.25%**（相对仅解锁 +3.4%） |

  **3DMark Time Spy（v1.2）Graphics Score**

  | 状态 | SM | ReBAR | Graphics Score | 备注 |
  | --- | ---: | --- | ---: | --- |
  | 未解锁 | 40 | off | **10,183** | 单次运行 |
  | 仅 TPC 解锁 | 46 | off | **11,282** | 单次运行，相对未解锁约 **+10.79%** |
  | 解锁 + ReBAR | 46 | 8 GiB | **11,377** | 单次运行，相对仅解锁约 **+0.84%**，相对未解锁约 **+11.73%** |

  **3DMark Time Spy 压力测试（Stress Test v1.2）**：状态 C（46 SM + 8 GiB ReBAR）帧率稳定度 **98.8%**、**20 轮通过**（阈值 97%），核心/显存频率曲线平稳，无掉频或驱动重置（截图 `timespy-stress-98.8.png`）。
- **限制**：鲁大师/3DMark 均为单次运行，非锁频/功耗归一化；ReBAR 与核心解锁同时开启，只有“状态 B vs C”隔离了 ReBAR 叠加在解锁上的增益；未验证更长稳定性、热点/VRM 温度、Tensor 吞吐、S3/S4、反作弊兼容性（仅试玩三角洲行动）。最终报告称驱动为 LEGACY 模式（`EnableGpuFirmware` 未设置），但 issue 正文初始 ssdiag inventory 曾显示 `EnableGpuFirmware = 1 (GSP firmware mode)`，该不一致未在 issue 中进一步核实。另：最终报告正文称日志摘录在 `POST-BOOT: FACTORY FEAT...` 处被截断，但归档附件 `loader-rc8.log`（818 行）实际完整包含后续 TPC-EDIT/SELECTOR RESULT/FINAL/CHAIN 直到 `StartImage enter`。

## 关键日志行（归档附件 `loader-rc8.log`）

```text
GPU-SBR: sibling 0000:01:00.2 config restored (readback OK): cmd=0x0006 ...
REBAR-PLACE: PRESERVE-SELECT: validated downward expansion base=0x2c00000000 ... zero sibling relocations
REBAR-PLACE: BAR1 wrote 0x2c00000000 ... readback 0x0000000c/0x0000002c OK
REBAR-PLACE: sibling-fn cmd at 0x10 restored 0x0006 (readback 0x0006) OK
REBAR: mmio 0x88610 wrote 0x00000b80 -> readback 0x00000b80 OK
REBAR: mmio 0x88bc0 wrote 0x00000d01 (BAR1, size_idx 13) -> readback 0x00000d01 OK
SELECTOR RESULT: rebar pair written and readback-verified ...
TPC-EDIT: RESULT OK - active TPC 20 -> 23, SM 40 -> 46 ... EN_SW_OVERRIDE=1 ...
FINAL: transaction complete, all DMA released, bridge BME restored
CHAIN: reconnect pass done
CHAIN-BOUNDARY: StartImage enter
```

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `README.md` | — | 本文件（结论先行 + 文件清单 + 限制） |
| `issue-550-body.md` | 6,335 | Issue 初始正文（rc7 黑屏、ssdiag inventory、复现配置、附件链接） |
| `issue-550-comments.md` | 15,342 | 全部 7 条评论（含维护者根因分析、复测指导、作者最终成功报告） |
| `loader-rc8.log` | 97,638 | rc8 成功轮完整 loader 日志（原始附件，CRLF） |
| `gpuz-stock-40sm-rebar-off.png` | 37,247 | 状态 A GPU-Z：2560 shaders（40 SM），ReBAR Disabled（原 `Snipaste_2026-12-31_13-09-53.png`） |
| `lushou-stock-40sm-383861.png` | 103,853 | 状态 A 鲁大师显卡 383,861（原 `Snipaste_2026-12-31_13-24-53.png`） |
| `gpuz-tpc-only-46sm-rebar-off.png` | 38,886 | 状态 B GPU-Z：2944 shaders（46 SM），ReBAR Disabled（原 `Snipaste_2026-12-31_14-12-09.png`） |
| `lushou-tpc-only-405555.png` | 107,916 | 状态 B 鲁大师显卡 405,555（原 `Snipaste_2026-12-31_14-19-07.png`） |
| `gpuz-rc8-46sm-rebar-on.png` | 37,723 | 状态 C GPU-Z：2944 shaders（46 SM），ReBAR Enabled（原 `Snipaste_2027-01-02_10-54-07.png`） |
| `lushou-rc8-419377.png` | 105,475 | 状态 C 鲁大师显卡 419,377（原 `Snipaste_2027-01-02_11-00-04.png`） |
| `timespy-tpc-only-11282.png` | 503,956 | 状态 B Time Spy Graphics 11,282 / 总分 10,573（原 `Snipaste_2027-01-02_11-01-31.png`） |
| `timespy-rc8-rebar-11377.png` | 510,289 | 状态 C Time Spy Graphics 11,377 / 总分 10,668（原 `Snipaste_2027-01-02_11-08-03.png`） |
| `timespy-stress-98.8.png` | 658,036 | 状态 C Time Spy Stress Test 98.8% / 20 轮通过（原 `Snipaste_2027-01-02_11-29-22.png`） |
| `timespy-stress-98.8-duplicate.png` | 658,036 | 附件包内重复截图（原 `Snipaste_2027-01-02_11-37-07.png`，与上项字节相同） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件：[loader.log](https://github.com/user-attachments/files/37093156/loader.log)、[RC82070S解锁证据_PNGS.zip](https://github.com/user-attachments/files/37093538/RC82070S._PNGS.zip)（解包为上面 10 张 PNG；重复截图保留两份以保持附件完整性）。

## 关联

- rc8 ReBAR 修复：无 SBR 的 `rebar_route = config`（#640 使用）与默认 `xve_pair` 路线的 SBR sibling snapshot/restore + `PRESERVE-SELECT` downward expansion（本 issue 使用）；相关旧 issue #508/#517。
- 同卡 `1e84` 其他记录：#587（B550 + shim/MOK Secure Boot ON，40→48 SM，Time Spy +9.6%，用 NvStrapsReBar 不走 loader ReBAR 臂）。
- 兼容性矩阵/社区报告：`docs/compatibility{,.en}.md` TU106 节、`docs/community-reports{,.en}.md`。
