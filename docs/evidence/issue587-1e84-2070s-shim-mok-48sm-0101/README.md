# Issue #587 — 技嘉 RTX 2070 SUPER（TU104 `10de:1e84`）+ B550：rc7 + shim/MOK 哈希注册在 Secure Boot ON 下 40→48 SM，Time Spy +9.6%（2027-01-01）

来源：[Issue #587](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/587)（报告者 `Retried`，2027-01-01T16:56:00Z 提交；labels `documentation`, `report`, `TU10X`, `desktop`；1 条评论为报告者自己的 30 分钟 OCCT 稳定性补充，2027-01-01T17:16:59Z）。正文内联关键日志；完整 `loader.log`（boot B）与 `ssdiag`（boot A）托管于 [Gist `1c53dca66e9c6e66c9a954f42403e894`](https://gist.github.com/Retried/1c53dca66e9c6e66c9a954f42403e894)（归档时版本 `49dbcce0`/`79e8b000`，gist updated `2027-01-01T16:55:59Z`；2 个文件全部下载归档）。

## 结论先行

- **卡与平台**：技嘉 GeForce RTX 2070 SUPER Gaming OC 8G，TU104 `10de:1e84`，SUBSYS `3FEB1458`，`PMC_BOOT_0=0x164000a1`，VBIOS `90.04.76.40.49`（默认 215 W / 最大 240 W），美光 GDDR6；技嘉 B550 AORUS ELITE V2（BIOS F20a）+ Ryzen 7 5800X3D + Windows 11 26H2 `26300.10251` + 驱动 621.47（`32.0.16.2147`，`EnableGpuFirmware` 未设 = LEGACY 模式，无 Code 43）；双显示器；**Secure Boot ON**（CSM off）。
- **工具**：官方 **v2.3.0-rc7**（`BOOTX64.EFI` SHA-256 `c1530ce3…f47`）**仅追加 `.sbat` 节**（无代码改动，sections 5→6，`SizeOfImage 0x1bf000→0x1c0000`，PE image hash `1f76a197cfe2732bc9386fa78999ceba2eddd71cf7da072c5a49ad96165d4c01`）；`ssdiag` 0.9.14。
- **Secure Boot 路线 B（哈希注册变体）**：Debian `shim-signed 15.8` 作 `BOOTX64.EFI` + `mmx64.efi`（shim-helpers 15.8）+ 追加 `.sbat` 的 loader 改名 `grubx64.efi`；首次引导 MokManager `Enroll hash from disk` 注册 `grubx64.efi` 哈希；未动 PK/KEK/db。**刻意选 shim 15.8**：rc7 不含 #408 的 shim≥16 GOP 修复。
- **事务与读回**：`tx.ini` 仅 `tpc_unlock = all-off` + `quadro = false`；无 `gpc_unlock`、无 loader 自带 `rebar` 臂。两次引导同结果：`TPC-EDIT: PLAN auto=all-off resolved_unlock=[0x1,0x1,0x1,0x1,0x0,0x0,0x0]`，`STATUS before=[0x31,0x31,0x31,0x31,0x30,0x30,0x0] after=[全 0x30]`，**`RESULT OK - active TPC 20 -> 24, SM 40 -> 48`**（收割切痕为 GPC0–GPC3 各一个 TPC，`DEFECTIVE`/`DISABLE_CP` 全零）。链载 Windows 两次成功（`CHAIN-MEMMAP` 描述符 boot A 925 / boot B 409）。
- **系统内验证（boot A，ReBAR 关，ssdiag 0.9.14 于 Secure Boot ON 下加载）**：`PLATFORM: Secure Boot = ON`；`total: 24/24 TPC active = 48/48 SM`；`GR_UNIT_TPC sum=24 (readable 6/6 GPCs) STATUS active=24/24 (MATCH)`；`SS0=0x88888888 SS1=0x8 READOUT=0 [full speed] PLM=0xffffffff (OPEN)`；`VERDICT [turing]: UNLOCKED (override values live)`；`CANARY: intact + SS live`；PCIe Gen3 x16（`[FAIL] ReBAR` 为预期——该次 ReBAR 关）。
- **boot B（ReBAR 开）**：`nvidia-smi` 报 BAR1 8192 MiB；该次未采 ssdiag（证据为 `loader.log` 与跑分）；boot B 后约 40 分钟系统日志无 nvlddmkm/WHEA/Display 事件。
- **性能（3DMark Time Spy v1.2，每配置一次，无超频）**：Graphics 10,309（出厂 100% PL）→ **11,294（+9.6%）**（48 SM + 8 GiB ReBAR，100% PL）→ 11,542（+12.0%，111% PL）；CPU 分 8,223/8,585/8,229（噪声内）；GPU 峰温 ~64→~67 °C。
- **稳定性补充（评论，boot B 同引导 48 SM / ReBAR 8 GiB / LEGACY / 215 W）**：OCCT **3D Adaptive 30 分钟 0 错误**；HWiNFO GPU 均值/峰值 59.2/68.0 °C、热点 70.9/**79.5 °C**、功率 130.0/222.4 W、核心 1325/1815 MHz、风扇 1218/1768 RPM；系统日志无 nvlddmkm/WHEA/Display；PCIe Gen3 x16；`nvidia-smi` 0 replays 0 rollovers（HWiNFO 折叠组 PCIe 错误计数最大 11，未展开，类型未知）。限制：3D Adaptive 非恒定满载，VRM 温度未测，多日稳定性与 S3/S4 未验证。
- **本报告新增**：`1e84` 在 **Secure Boot ON（shim+MOK 哈希）** 下的完整 48 SM 结果（此前 FAQ 路线 B 案例多为 30 系）；`tpc_unlock` 与 NvStrapsReBar 8 GiB 在 B550 共存且**不走 loader 自带 rebar 臂**（黑屏报告 #495/#508/#550 都涉及该臂）；Turing LEGACY 模式又一数据点。

## 文件清单

| 文件 | 来源 | 说明 |
| --- | --- | --- |
| `issue-587-body.md` | issue 正文 | 原文全文 |
| `comments.md` | issue 评论 | 报告者 OCCT 30 分钟稳定性补充（2027-01-01T17:16:59Z） |
| `loader-rebar-boot.log` | Gist `49dbcce0` | boot B 完整 `loader.log`（boot A 的被 boot B 覆盖；盘/分区标识已脱敏） |
| `ssdiag-first-unlock-boot.txt` | Gist `79e8b000` | boot A 完整 `ssdiag` 0.9.14 输出（Secure Boot ON 下加载） |

## 限制条件

- ReBAR 与核心数同变，核心单项增益未隔离；单次跑分无重复统计。
- 未验证：长期稳定性（除 30 分钟 OCCT 外）、热点/VRM 温度（OCCT 轮已补热点，VRM 未测）、张量吞吐、S3/S4、反作弊软件。
- boot A 的 `loader.log` 缺失（被 boot B 覆盖）；boot B 无 ssdiag。
- 相关：#495、#508、#550（同 GPU 黑屏案例）、#524（TU104 + Secure Boot 经 db）、#474（Turing + NvStrapsReBar）、#408（shim≥16 GOP）。
- 报告者自述：U 盘制作、日志分析与行文有 Claude Code 协助；硬件操作为本人完成。
