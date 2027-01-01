# Issue #557 — GTX 1650 Mobile（TU117 `10de:1f99`）+ rc7 `tpc_unlock=GPC0.TPC0`：14→16 SM / 896→1024 CUDA（2027-01-01）

来源：[Issue #557](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/557)（报告者 `sancnepobedim`，2027-01-01T10:12:44Z 提交；labels `documentation`、`report`、`mobile`、`TU11X`；归档 2027-01-01，0 条评论，7 个附件 + 1 张截图）

## 结论先行

- **成功报告（EFI 读回 + 系统内 `ssdiag 0.9.14` + GPU-Z + AIDA64 A/B）**：Lenovo IdeaPad Gaming 3 15ARH05（LENOVO 82EY / LNVNB161216，BIOS `FCCN21WW`）/ Ryzen 5 4600H / Windows 10 22H2 `19045.7943` / 驱动 `32.0.16.2147`（621.47，GSP 模式，RTD3 关闭）上的 **RTX 1650 Mobile（TU117 A1 `10de:1f99`，SUBSYS `17AA:3A45`，VBIOS `90.17.72.00.50`，4 GB Hynix GDDR6）**。官方 **v2.3.0-rc7**（loader.log built 2026-12-30 17:47:17 +08:00）USB，`tx.ini` 只有一行 `tpc_unlock = GPC0.TPC0`。
- **EFI 读回**：TU117 满 die 2 GPC × 4 TPC = 8 TPC / 16 SM；原厂 `STATUS=[0x31,0x30,...]`、`OPT=[0x1,0,...]`、`DEFECTIVE=DISABLE_CP=0`（`GPC0.TPC0` 单个健康 OFF，无整 GPC 禁用）；GPC 层未动，`resolved_unlock=[0x1,0,...]`；`STATUS` 后 `[0x30,0x30,...]`、`OPT=[0,...]`，**active TPC 7→8、SM 14→16**；`EN_SW 0x1→0x1`、`RESULT OK`、clean post-Gen3 FLR 后 `POST-FLR verified`、canary intact、BME 恢复、`FINAL transaction complete`。
- **系统内**：同 boot `ssdiag 0.9.14` `[PASS] TU11x fuse-shadow`、`[PASS] TU11x Gen3 policy`、`[PASS] TPC reverse shadow`（`active_tpcs=8 active_sms=16`，两 GPC 全部 `[ ON]`，0 cuts）与 `VERDICT [turing]: UNLOCKED`（TU11x fuse-shadow state live；FEAT SS0/SS1 不是载体，SS0=`0x27043040`/SS1=`0x6` 为厂值）；`CANARY: intact`；GPU-Z 2.72.0 截图 1024 Shaders / 64 TMUs / 32 ROPs / 4 GB Hynix / ReBAR disabled。
- **性能 A/B**：AIDA64 v7.35.7000，Run A（锁定，正常启动，896 CUDA）vs Run B（解锁，USB，1024 CUDA），同机同驱动同日：FP32 3189→3650 GFLOPS（+14.5%）、FP64 99.53→114.1（+14.6%）、24-bit INT 3189→3652（+14.5%）、32-bit INT 3190→3652（+14.5%）、64-bit INT 788.3→909.4（+15.4%）、AES-256 7531→8615 MB/s（+14.4%）、Julia 1035→1180 FPS（+14.0%）、Mandel 29.85→34.23 FPS（+14.7%）；与核心数比 1024/896=+14.3% 一致。Memory Read/Copy 基本持平（−0.4% / +0.1%；报告者已排除 SHA-1 大 block 坍塌的测量伪影）。推断两轮时钟均约 1.78 GHz（由 GFLOPS/核心数反推，未直接测钟）。
- **限制**：锁定态 7/8 TPC 的只读诊断只在正文叙述，未附锁定态 `ssdiag`；初始 sample 窗口 `PMC_BOOT_0`/多寄存器读到 `0xffffffff [NO_DECODE]`，后续 early validation 读到 `0x167000a1`；`IDENTITY: PROM not measured`，NV_PROM 前 64 KiB 为全 1，无 ROM/PROM hash；显示连接/混合/独显直连未记录（ssdiag 显示 AMD iGPU 1003:1636 在列，EFI 报 target 无 GOP child，推断混合输出）；A/B 跨 boot、单轮、未记录功耗/温度/实测频率、无同会话锁定基线；无长稳/S3/S4/游戏 FPS；ReBAR 未尝试（且 ssdiag 显示 BAR1 256 MiB、cap 256/128/64M、`can_rebar=no`）；TU117 无 Tensor Core。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `sancnepobedim` |
| Issue | [#557](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/557)（2027-01-01T10:12:44Z；labels `documentation`/`report`/`mobile`/`TU11X`；0 评论；7 个附件 + 1 张 GPU-Z 截图） |
| GPU | NVIDIA GeForce GTX 1650 Mobile，TU117 A1 `10de:1f99`，SUBSYS `17AA:3A45`（Lenovo），BDF `01:00.0`，`PMC_BOOT_0=0x167000a1`（early validation；初始 sample 全 1），VBIOS `90.17.72.00.50`，4 GB Hynix GDDR6 128-bit，32 ROPs / 64 TMUs |
| 平台/系统 | Lenovo IdeaPad Gaming 3 15ARH05 / LENOVO 82EY（LNVNB161216），BIOS `FCCN21WW`（2023-09-20），AMD Ryzen 5 4600H，23933 MiB RAM；Windows 10 22H2 `19045.7943`，驱动 `32.0.16.2147`（621.47，GSP enabled，`EnableRuntimePowerManagement=0`）；Secure Boot OFF、HVCI OFF、VBS unverified、SDEV absent；loader preflight `CSM not detected`；ReBAR 未尝试 |
| 工具 | 官方 `nv-uefi-unlocker v2.3.0-rc7`（loader.log built 2026-12-30 17:47:17 +08:00），USB；`tx.ini` 单行 `tpc_unlock = GPC0.TPC0`（22 B）；日志显示 Space 手动确认 |
| 结果 | EFI：TU11x 四门金标 + volatile fuse-shadow + clean post-Gen3 FLR，`GPC0.TPC0` 回收，7→8 TPC / 14→16 SM / 896→1024 CUDA；系统内 `ssdiag UNLOCKED` + GPU-Z 1024 Shaders；AIDA64 计算 +14.0~15.4% |

## 读回与判读

1. **切口与回收**：`TPC-EDIT` 原厂 `STATUS=[0x31,0x30]`、`OPT=[0x1,0x0]`、`DEFECTIVE=DISABLE_CP=0`、GPC 层 `DISABLE/CP/DEF/CTRL=0`；请求与解析均为 `[0x1,0,0,0,0,0,0]`（`GPC0.TPC0`）。回收后 `STATUS=[0x30,0x30]`、`OPT=0`、`GR-TOPO 0x4020002` 与 `RING_ENUM_GPC=2` 不变、`PTOP_FS 1→0`，`active_tpcs=7→8`、`active_sms=14→16`。`ssdiag` 确认两 GPC 各 4 TPC 全 ON，`cuts: 0 fuse/OFF, 0 RECONF, 0 DEF`，`GR_UNIT_TPC sum=8` 与 `STATUS_OPT_TPC_GPC active=8/8` 一致。
2. **TU11x 标准路线**：日志明确 `TX-TU11X: standard unlock flow`：四门金标 payload → volatile fuse-shadow Gen3 host stage（四门保持 OPEN）→ 原厂签名复原 → clean post-Gen3 FLR → post-FLR 读回；`selector/Quadro/FEAT stages skipped`，`EN_SW_OVERRIDE=1`。因此本报告**不包含 SS/Tensor 速率解锁或 Quadro 解锁**：FEAT_PLM 交棒后为 `0xffffff8f`（closed），SS0=`0x27043040`/SS1=`0x6` 是厂值，READOUT_1=0；`ssdiag` 注明 TU11x FEAT SS 不是载体、`UNLOCKED` 指 fuse-shadow state live，有效 SM 速率需基准验证。AIDA64 的 +14.5% 与新增 SM 核心数比例一致，符合 TPC 回收语义。
3. **读回链路**：`SENSE DEBUGCTRL ... polls=6 shadows_changed=15 resense_cleared=false`，`SHADOWS restored=8 failed=0 non_overridable_dropped=0`；四门 `DEBUGCTRL_PLM`/`XVE_B_PLM`/`XP3G_PLM0`/`FLOORSWEEP_PLM` 均为 `0xffffffff`，`FEAT_PLM`/PMGR 门保持原状。post-FLR `TU11X-GEN3 SHADOWS en=0x1 ...`、`WPR2=0x1ffffe00/0x0`、`POST-FLR verified`；`POST-GOP` canary intact `(0x0164c0de/0x0165cafe)`、BME 已清、桥 BME 恢复、`FINAL: transaction complete, all DMA released`，链回 `\EFI\Microsoft\Boot\bootmgfw.efi`。
4. **OS 侧探针背景**：`ssdiag 0.9.14` 显示 2/8 PLM gates open（DEBUGCTRL/XVE_B）、XP3G_PLM0 为 `0xbadf1100` unreadable、其余 closed；这是 OS 读回（交棒后门态仅信息性，TU11x 标准流不要求门开）。`[FAIL] ReBAR` 为只读判定（BAR1 256 MiB，cap 仅 256/128/64M，`can_rebar=no`）；GPU-Z 也显示 Resizable BAR Disabled，报告者未尝试 ReBAR。
5. **A/B 与限制**：AIDA64 两轮均为单次导出（1.txt/2.txt），Run A 为正常启动、Run B 为 USB 启动，跨 boot 且未记录功耗/温度/实测时钟；报告者由 GFLOPS 反推两轮时钟约 1.78 GHz 并解释 SHA-1 大 block 行为测量伪影（已从证据表排除）。无锁定态 `ssdiag` 附件、无 `ssdiag` 前后同 boot 对照、无长稳/S3/S4、无游戏 FPS。`inventory.txt` 显示 RTD3=0、GSP mode、Secure Boot OFF、HVCI OFF；`loader.log` 初始 sample 多寄存器全 1 属读取窗口噪声（后续 early validation 正常），PROM 未测量故无 ROM hash 钉定。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-557-body.md`](issue-557-body.md) | Issue #557 正文快照（UTF-8，LF） | 6,747 | `68746f623267a409331399ecf73c4ac33a9e6180c5f457ba0328718cdb3db674` |
| [`loader.log`](loader.log) | 报告者附件 `loader.log` 原始字节（CRLF，584 行） | 71,191 | `7a44009fab1858193b216cf076ffab8206cf1d3bc6dd5708c1450b3b09ea061e` |
| [`ssdiag.txt`](ssdiag.txt) | 报告者附件解锁态 `ssdiag 0.9.14` 原始字节（CRLF，804 行） | 59,656 | `bf6b0f9c5a724a338db91d8b705ffdd5b5a806f3cbce306acece1cf07674c837` |
| [`inventory.txt`](inventory.txt) | `ssdiag --inventory` 原始字节（CRLF，61 行） | 4,796 | `2f83b9e335c678025ff4aa4aae523781b630dfe3f1fc263c04c58049fb6d29fa` |
| [`1.txt`](1.txt) | AIDA64 Run A（锁定）导出（CRLF，111 行） | 6,993 | `1e780811718f49cdad17364c8e205c7ae891616d55c67801d3eac999dde11636` |
| [`2.txt`](2.txt) | AIDA64 Run B（解锁）导出（CRLF，111 行） | 6,993 | `659e14cc382f0379145e805c09f477abdfde07f33154fd3b01111bd1f05c56d2` |
| [`txini.txt`](txini.txt) | `tx.ini` 内容 `tpc_unlock = GPC0.TPC0`（22 B，无换行） | 22 | `8021ee010c46d70851eb1c1116fc42b593e4a8039ba64cdb8b109af8b7be5575` |
| [`gpu-z.gif`](gpu-z.gif) | GPU-Z 2.72.0 截图（GitHub 返回 GIF 89a，388×539） | 24,439 | `4d78d77d225bcfe3d3d6aef267dc5bc6c552b9dcf17bf0f379f279b854d7b0d8` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/557>
