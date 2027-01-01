# Issue #517 — RTX 2060 TU104（`10de:1e89`，0 DEF）+ MSI B450M MORTAR MAX / Win10：rc7 30→48 SM（6/6 GPC），ReBAR+SBR 挂死已被修复目标覆盖（2026-12-31）

来源：[Issue #517](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/517)（报告者 `a1785917204-dotcom`，2026-12-31T14:55:28Z 提交；labels `bug`/`documentation`/`report`/`worked-around`/`TU10X`/`desktop`；归档 2027-01-01，4 条评论）

## 结论先行

- **全 die 30→48 SM 成功（0 DEF / 0 CP）**：retail RTX 2060 6 GB TU104-150（`10de:1e89`，SUBSYS `1E8910DE`，BDF `26:00.0`，VBIOS `90.04.63.40.28`，160 W）在 MSI B450M MORTAR MAX（BIOS 2.N2）+ Ryzen 5 3600 + 32GB DDR4-3600、Win10 22H2 `19045.6466` + NVIDIA 580.88 LEGACY、pure UEFI/SB off/HVCI off/A4G on/ReBAR on 下，用官方 **v2.3.0-rc7** + 全门金标 `fnv=0xa3e49685`、`ssdiag 0.9.14` 完成。
- **原厂与切口**：15/24 TPC = 30/48 SM；`OPT_GPC_DISABLE=0x1`（GPC0 整组关闭 4 TPC）、`GPC1–5.TPC0` 各 OFF；0 `[DEF]`/0 `[CP]`（仅 `ROP_L2_DEFECTIVE=0x80`、`FBP_DISABLE=0x8`）；Run 1 `tx.ini`：`gpc_unlock=all-off`、`tpc_unlock=all-off`、`output=normal`、`preserve_log=true`。
- **Run 1 全绿**：`GPC-LEVEL DISABLE 0x1→0x0`、`PES OPT 0x3→0x0`、`STATUS [0x3f,0x31×5,0]→[0x30×6,0]`、`active_tpcs 15→24`、`active_sms 30→48`、`EN_SW_OVERRIDE 0→1`；TU104 PCIe FLR + `POST-FLR-TU10X GPC-TPO VERIFIED active_gpcs=6`；Pass 2 WPR2/Booter、`FEAT_PLM=0xffffffff`、SS0/SS1 `0x88888888/0x8`、Quadro `0x03900888`/`READOUT_0=0x3c0`、canary intact、native GOP 3840×2160、`POST-GOP unlock intact`、`StartImage enter`（约 6.7 s）。系统内 ssdiag：`UNLOCKED`、canary intact、24/24 TPC 全 `[ON]`、48 SM / 3072 CUDA、0 cuts；2×60 s FurMark 51–53°C、0 花屏/0 `nvlddmkm`/0 WHEA。
- **Run 2（仅加 `rebar=auto` + `rebar_realloc=best-effort`）**：TX 到 `HANDOFF-OUT` 都成功，但 `GPU-SBR` 后卡在 `CHAIN: reconnect pass`（最后行 `CHAIN: reconnect skipped on NVIDIA display`），未到 `StartImage`；复现两次；断电恢复 stock 30 SM/256MiB。维护者定位为 SBR 只恢复 fn0、sibling `26:00.2` xHCI 的 BAR/ROM/COMMAND 被复位，`main@ea484587` 已修；release 页附预编译 rc7 测试二进制 `eff9db65…`。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `a1785917204-dotcom` |
| Issue | [#517](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/517)（2026-12-31T14:55:28Z；labels `bug`/`documentation`/`report`/`worked-around`/`TU10X`/`desktop`；4 条评论） |
| GPU | RTX 2060 6 GB，TU104-150 `10de:1e89`（SUBSYS `1E8910DE`，BDF `26:00.0`，VBIOS `90.04.63.40.28`，160 W；siblings `10f8` audio / `1ad8` USB-C xHCI / `1ad9` PPC；PCIe DEVCAP `0x112c8de1` FLReset+） |
| 平台/系统 | MSI B450M MORTAR MAX（MS-7B89，BIOS 2.N2，2024-09-02），Ryzen 5 3600，32GB DDR4-3600；Win10 22H2 `19045.6466`；NVIDIA 580.88 LEGACY（`EnableGpuFirmware` unset）；pure UEFI、SB off、HVCI off、A4G on、ReBAR on；单 GPU 直连 3840×2160；内部 512MiB FAT32 分区 `Z:` `NVUNLOCK` 经 MSI UEFI OS 项一次性启动（原 SSD 由 MBR 转 GPT）；`ssdiag` 曾因 ACE-BOOT `win32 31`，停 ACE-BOOT 后可用 |
| 工具 | 官方 `v2.3.0-rc7`（zip `679641cc…`，EFI `c1530ce3…`，payload `fnv 0xa3e49685`，fwimage 自 DriverStore 566.03）；`ssdiag 0.9.14`（`28173cce…`）；Run 1 无 ReBAR；Run 2 加 `rebar=auto`/`rebar_realloc=best-effort` |
| 结果 | Run 1：30→48 SM（6/6 GPC，0 DEF），SS+Quadro，FLR/Pass2/GOP 全绿，FurMark 0 异常；Run 2：TX 成功后 `CHAIN: reconnect pass` 挂死（SBR sibling xHCI 复位），复现两次；修复 `ea484587` + 测试二进制 `eff9db65…` 待报告者复测 |

## 判读与限制

1. **两项结果需分开**：Run 1 的 48 SM 全链成功与 Run 2 的 ReBAR 挂死是同一卡不同配置；Run 2 的挂死已被维护者解释为 SBR sibling 状态恢复缺失（不是 BAR1 大小、不是 TX 失败），需用修复版验证。
2. **单卡/短测**：FurMark 2×60 s 仅温度/花屏/事件日志，没有性能 A/B、Tensor 基准、长稳/S3/S4；Run 1 未开 ReBAR，Run 2 未进 Windows。
3. **日志附件**：4 份脱敏日志（before/after ssdiag、Run1/Run2 loader 日志）在 issue 附件中，列有 SHA-256，本归档只保存正文与评论快照。
4. **与 #415 的关系**：#415 为 TU104-150 `1e89` 有 2 DEF 的 44 SM 上限；本卡 0 DEF 达到 48/48 SM，是同一 TU104 路径的第二个独立 retail 成功样本，但逐卡切口/缺陷不同。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-517-body.md`](issue-517-body.md) | Issue #517 正文快照（UTF-8，LF） | 12,899 | `7adf973e300b37737cceeea457f105b8ee860ab1f6ebf89eaf2634c8c1d68730` |
| [`issue-517-comments.md`](issue-517-comments.md) | Issue #517 评论快照（4 条，UTF-8，LF） | 5,347 | `7d79fcb62394687e0dda600960a429941c35781af649febca78dd9af772bffa3` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/517>
