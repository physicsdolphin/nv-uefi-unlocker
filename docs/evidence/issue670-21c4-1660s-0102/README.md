# Issue #670 — 铭瑄 GTX 1660 SUPER（TU116 `10de:21c4`）：v2.3.0-rc8 TU11x UNLOCKED，GPC0.TPC0 fuse-DEF，`all-off` 保持 22/24 SM（2027-01-02）

来源：[Issue #670](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/670)（报告者 `853372929`，2027-01-02T06:29:49Z 提交；0 条评论；原 label `report`，归档时补 `documentation`, `TU11X`, `desktop`；正文中文；附件 3 个已归档；归档 2027-01-02）。

## 结论先行

- **卡与平台**：铭瑄 MAXSUN GeForce GTX 1660 SUPER（`10de:21c4`，SUBSYS `21C410DE`，BDF `0b:00.0`，6 GiB，VBIOS `90.16.42.00.c6`，未改卡）；ASUS CROSSHAIR VI HERO（X370，BIOS `8002`）+ Ryzen 5 3600 + 32 GiB DDR4-3200；Windows 11 26H2 `26300.10251` + NVIDIA 610.88，**GSP 模式**（`EnableGpuFirmware=1`，GSP 610.57.01）。单卡直连 2560×1440，UEFI + CSM present，Secure Boot OFF，VBS/Secure Launch 未启用，ReBAR 未开（BAR1 256 MiB，cap 仅 256/128/64M），RTD3 按默认允许。
- **构建与启动**：官方 `v2.3.0-rc8` 本地 tu11x 资产（`make-usbroot.ps1 -Family tu11x`，loader build 2027-01-02 03:40:38 +08:00，无本地修改）；`tx.ini` 仅 `tpc_unlock = all-off`，保留 30 s/Enter 手动确认，无 armed marker、未写 ESP/NVRAM；F8 选 U 盘（首次菜单未见 U 盘，改插后置 USB 2.0 后出现）。
- **EFI 结果（`loader-20270102-141110.log`，646 行）**：`v67-tu11x-four-plm.bin` 64,000 B `fnv1a32=0xe85c5bef` 匹配钉版；四门全开（`DEBUGCTRL_PLM/FLOORSWEEP_PLM/XVE_B_PLM/XP3G_PLM0=0xffffffff`）；TU116 `3 GPC × 4 TPC = 12 TPC / 24 SM`；`GPC0.TPC0` 为熔丝 `[DEF]`（`OPT/DEF/CP=0x2`），`all-off` 保护缺陷位：`resolved_unlock=[0,0,0,0,0,0,0]`、`STATUS [0x32,0x30,0x30,…]` 不变、`active_tpcs=11->11` / `active_sms=22->22`；`POST-FLR: verified`，canary intact，BME 恢复，`CHAIN-BOOT` 链回 `Boot0000`。
- **系统内验证（`ssdiag-0.9.16-unlocked-20270102-1415.txt`）**：首次启动报 `StartService failed for SSDIAG_TS: win32 31`，定位为腾讯 ACE 反作弊内核驱动 `ACE-BOOT`（`C:\Program Files\AntiCheatExpert\ACE-BOOT.sys`，SYSTEM_START，RUNNING）拦截；按 `docs/ssdiag-platform-gates.md` / FAQ #388 临时 `sc stop ACE-BOOT` 后重跑成功，随后立即 `sc start ACE-BOOT` 恢复 RUNNING（未卸载、未改 ACE 文件）。判定 `VERDICT [turing]: UNLOCKED` + canary intact；TU11x fuse-shadow（`EN_SW_OVERRIDE=1`、Gen3 disable 位 0、`SM_SPEED_SELECT_OR=0` 等）与 Gen3 policy 全 PASS；TPC 矩阵 GPC0 `[ON][DEF][ON][ON]`=3 TPC/6 SM，GPC1 4/8，GPC2 4/8，总 **11/12 TPC = 22/24 SM**，0 fuse/OFF、0 RECONF、**1 protected DEF**；`TOPO CHECK` 一致；ReBAR FAIL（256 MiB 上限，预期）。
- **性能**：未测；预期无实际提升（未恢复任何 OFF TPC），未强开 DEF（未用 `all-off-def` / 显式 `GPC0.TPC0`）。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-670-body.md` | Issue 正文快照（含所选 `ssdiag --inventory` 与操作细节） |
| `loader-20270102-141110.log` | 完整 loader.log（646 行；归档副本对分区/引导签名 GUID 追加脱敏） |
| `ssdiag-0.9.16-unlocked-20270102-1415.txt` | 完整 ssdiag 输出（831 行；磁盘/分区 GUID 已脱敏） |
| `compat-profile.json` | `collect_compat.py --redact-local` 生成；未运行其内容 |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 未测性能/游戏/长稳；预期 22/24 SM 不变，不代表其他 `21c4` 样本；`all-off` 设计上保留 DEF。
- 仅一次解锁启动会话；未做第二次启动、重启/关机、S3/S4 或 RTD3 掉锁/重放测试。
- GSP 610.57.01 + 610.88 未复现 #280 的 Code 43，但只代表本机驱动组合。
- ACE-BOOT 拦截只做了临时停止/恢复并确认 RUNNING；未卸载/修改 ACE 文件，不等于对反作弊软件做豁免。
- 无 PROM hash；ReBAR 不可用属平台/卡上限，不是解锁故障。

## 关联

- 同 `21c4`：#636（22→24 SM 成功）、#497（Gigabyte 1660 SUPER +1 TPC）、#490（22→24 SM）、#280（GSP 621.14 Code 43 反例）。
- 文档：`docs/ssdiag-platform-gates.md` / FAQ #388（ACE 与 `win32 31`）、`docs/compatibility{,.en}.md` TU116 节、`docs/community-reports{,.en}.md`。
