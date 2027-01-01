# Issue #567 — GIGABYTE G6X 9MG RTX 4050 Laptop（AD107M `10de:28a1`）CachyOS + Limine + Secure Boot ON：SS/OVR 20→22 SM（2816 CUDA），`--drop-ms 665` 时序与 AD107M 只读追查（2027-01-01）

来源：[Issue #567](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/567)（报告者 `DanielVfjjj`，2027-01-01T12:26:16Z 提交；labels `documentation`、`report`、`ada`、`mobile`；3 条评论；0 个附件，完整 `loader.log` 未从 U 盘拷出）

## 结论先行

- **成功报告（EFI + Linux OVR + 同 boot 读回；`loader.log` 未附）**：**GIGABYTE G6X 9MG（Clevo/Kapok `1558:0353`，BIOS `FD13`）**，**RTX 4050 Laptop AD107M rev a1（`10de:28a1`，SUBSYS `1558:0353`，`PMC_BOOT_0=0x197000a1`，VBIOS `95.07.41.00.AA`，6 GB GDDR6 96-bit，ReBAR 8192 MiB）**；i7-13650HX / 16 GB DDR5；**CachyOS Linux 7.3.6-3-cachyos + Limine 12.11.1 + NVIDIA Open 620.73.04 GSP + Secure Boot ON（sbctl 自签 + TPM2 LUKS 保持）**。
- **Stage 1（EFI）**：官方 `v2.3.0-rc7`（未改 `BOOTX64.EFI`/`make-usbroot.sh`/`diag-unlock.py`，zip SHA-256 `679641cc…ecc5f`，`v67-ad102-four-plm.bin` SHA-256 `4964b490…c9a994`）；`tx.ini` `chain_target=\EFI\limine\limine_x64.efi`、`chain_target_disk=<esp-part5-guid>`、`quadro=false`。`sbctl sign` 签名 U 盘 EFI；EFI 打开 `FEAT_PLM`、`XVE_PLM`、`RECONFIG_PLM`（`0xffffffff`），写入 `SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0x0`，`quadro=false`；链回 Limine。
- **Stage 2（Linux OVR）**：`GPC0.TPC0` 为 `[OFF]`（`OPT=1`，0 DEF/0 CP），`GPC1.TPC0` 为 `[REC]`（`RECONF=1`）；OVR race 回收 `GPC1.TPC0` → **11/12 TPC = 22/24 SM / 2816 CUDA**，`GPC0.TPC0` 保持未动；`diag-unlock.py` `VERDICT: UNLOCKED (override values live)`、`CANARY: intact`、`GR_UNIT_TPC sum=11`、`STATUS_OPT_TPC_GPC active=11/12 (MATCH)`；0 NVIDIA Xid。**能达到的软件上限为 22 SM（OPT 分配档不可回收）**。
- **关键时序**：本机 AD107M + 620.73.04 上 `T_gsp → WPR1_lock` 为 **695–724 ms**（约为桌面 AD103 的 2 倍）；默认 `--drop-ms 335` 提前 360 ms drop，`RESULT=RACE-OK` 但触发 **Xid 109 CTX SWITCH TIMEOUT**、CUDA 卡在 20 SM（硬件 `tpc_sum=11`）；改用 `--drop-ms 665 --restore-ms 1` 后两次 `RACE-OK`（margin **58.923 / 34.328 ms**，22 SM，0 Xid），并做成 `efibootmgr --bootnext` + `i_know_what_i_am_doing = 5` + pre-display-manager `nvuu-auto.service` 无人值守流程。
- **Linux/AD107M 三个坑**：① CachyOS `/etc/mkinitcpio.conf.d/10-chwd.conf` 在 initramfs 里预加载 `nvidia nvidia_modeset nvidia_uvm nvidia_drm`，使 `/etc/modprobe.d` 黑名单失效；② 无 nvidia 模块时 `0000:01:00.0` 处于 `D0 (active)` 但 `enable=0`（`I/O- Mem- BusMaster-`），BAR0 读全 1，需写 `enable=1`；③ `nvidia-powerd`/Dynamic Boost 与 `NVreg_DynamicPowerManagement=0x00` 的交互记录（MAX 模式用 `0x00`，普通启动保留 `0x02`）。
- **追评与线缆**：报告者后续两条评论附 `AD107GL.EFI v0.1.0–v0.5.0` 只读 PCH-GPIO/POR 调查（`FUSEWDATA=0`、`CMD_WRITE=0`、`OTP=0`）与完整原始遥测，主张 `GPC0.TPC0` 的 `OPT=1` 在无焊改下不可达（`DSOV=1`、`RECONF`/`RESENSE` 相关门控、`FUSEWDATA_PLM=0xffffff8f` 等）；该部分为报告者自研只读诊断，不是本仓 EFI 解锁验证，已原样归档其两条评论。评论 `unthinkabie` 询问 Acer ANV15-51 RTX 4050 解锁后 GPU-Z 仍 2560；报告者在追评中回复（EFI 只开 Tensor/PLM，OVR 需在 OS 里跑 `ssdiag --ovr-race --sync-wpr`，并区分 `RECONF` 与 `OPT`）。**该 issue 仍有活跃问答与研究追查，暂不关闭**。
- **限制**：完整 `loader.log` 未从 U 盘拷贝，仅正文/追评摘录；单机 Linux-only；无 Windows 侧 ssdiag；无长稳/S3/S4/游戏；只读 PCH-GPIO 调查为第三方自研工具，未经本仓审计；`GPC0.TPC0` OPT 不可回收的结论仅该卡证据。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `DanielVfjjj` |
| Issue | [#567](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/567)（2027-01-01T12:26:16Z；labels `documentation`/`report`/`ada`/`mobile`；3 评论；0 附件） |
| GPU | RTX 4050 Laptop，AD107M rev a1 `10de:28a1`，SUBSYS `1558:0353`，`PMC_BOOT_0=0x197000a1`，VBIOS `95.07.41.00.AA`，6 GB GDDR6 96-bit，ReBAR 8192 MiB；满 die 12 TPC / 24 SM |
| 平台/系统 | GIGABYTE G6X 9MG（Clevo `1558:0353`，BIOS `FD13`），i7-13650HX，16 GB DDR5；CachyOS 7.3.6-3-cachyos / Limine 12.11.1 / NVIDIA Open 620.73.04 GSP；Secure Boot ON（sbctl + TPM2 LUKS） |
| 工具 | 官方 `v2.3.0-rc7`；`ad102` 资产（badge mode 620.73.04）；`sbctl sign` U 盘 EFI；`tx.ini` `chain_target=limine`、`chain_target_disk=<GUID>`、`quadro=false`、`i_know_what_i_am_doing=5` |
| 结果 | EFI 三门 + SS/READOUT 解锁，`quadro=false`；Linux OVR 回收 `GPC1.TPC0 [REC]` → 20→22 SM / 2816 CUDA；`GPC0.TPC0 [OFF]` 不可回收；`--drop-ms 665 --restore-ms 1` 两次 `RACE-OK`，0 Xid |

## 读回与判读

1. **EFI 与 Secure Boot**：报告确认 `sbctl` 签名后 U 盘 EFI 在 Secure Boot ON 下可启动，TPM2 LUKS 自动解锁未受影响；EFI 阶段只写算力/PLM 门，不增加 SM（Stage 1 仍为 10/12 TPC = 20 SM）。`loader.log` 未附，故 EFI 阶段仅有正文摘要与 U 盘日志未拷出说明。
2. **OVR 回收与上限**：库存拓扑 `GPC0.TPC0 [OFF]`（OPT=1）、`GPC1.TPC0 [REC]`、`GPC2 4/4`；OVR 只针对 `GPC1` mask 0x1，回收后 `GPC1 OVR=1 / STATUS=0x30`，硬件 `GR_UNIT_TPC sum=11`，CUDA 22 SM / 2816 CUDA。`GPC0.TPC0` 为 OPT 分配/非 RECONF，本机软件路径不可回收；与 #555 同型（1× RECONF + 1× OPT，上限 22 SM）。
3. **时序与 Xid 109**：三次运行数据完整列出：Run 1 默认 335（`T_gsp +692.445ms`、`tpc_sum=11`、CUDA 20 SM、Xid109、margin 360.000ms）→ Run 2 校准 665（margin 58.923ms、22 SM、0 Xid）→ Run 3 无人值守（margin 34.328ms、22 SM、0 Xid）。说明 `RESULT=RACE-OK` 并不等于 CUDA 接受；在 `T_gsp→WPR1` 更慢的移动 AD107M/620.73.04 上必须按实测校准 drop 阈值。
4. **追评的只读研究**：报告者用自研 AD107GL.EFI 在零 `FUSEWDATA`/零 `CMD_WRITE`/零 OTP 条件下读 PCH GPIO/POR 与保险丝状态，提出 `GPC0.TPC0` 的 `OPT=1` 受 `DSOV`/`resense`/`FUSEWDATA_PLM` 等门控；这些是报告者推断，未在本仓 EFI loader 上复现，不能当作本仓支持的能力。评论 1 还明确回复了 Acer ANV15-51 用户的“EFI 显示 UNLOCKED 但 GPU-Z 仍 2560”问题。
5. **限制**：无完整 `loader.log`、无 Windows 侧交叉验证、无性能 A/B/长稳；OVR 只验证单次/短流程；`GPC0.TPC0` 不可回收仅此卡；只读 PCH-GPIO 工具与结论待独立复核。由于 issue 内有活跃问答与后续研究，本归档不关闭 issue。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/567>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`comment-8282944393.md`](comment-8282944393.md) | 评论 `unthinkabie`（2027-01-01T14:15:23Z）快照：Acer ANV15-51 RTX 4050 求助 | 198 | `bcca8007200f3da0599ff0151ff1c8f9b0aa84891eaae4d30cc607cb4be7c6b3` |
| [`comment-8283828549.md`](comment-8283828549.md) | 报告者追评 1（2027-01-01T15:03:13Z）快照：AD107M 子系统审计 + 只读 PCH-GPIO/POR 调查 + 回复 unthinkabie | 51,555 | `ed5e19d70a3e0bd2db7ecd084c2cd7ef63d8c73fd6c231b2f811057272aa6ceb` |
| [`comment-8283828951.md`](comment-8283828951.md) | 报告者追评 2（2027-01-01T15:03:14Z）快照：AD107GL.EFI v0.5.0 裸机 PCH-GPIO/POR 完整遥测 | 38,294 | `2f0dd5193348c066dd21b3e1fb3f4a405f7513a661438e403f257ba58d179528` |
| [`issue-567-body.md`](issue-567-body.md) | Issue #567 正文快照（UTF-8，LF） | 21,755 | `4df7ee7e9e49ca293da70b4e877b6b9e20bdf6beba63c9f797db834c3eb54c33` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
