# Discussion #612 — ASUS GTX 1650 SUPER（TU116-A1 `10de:2187`）：v2.3.0-rc7 10→11 TPC / 20→22 SM / 1280→1408 CUDA（2027-01-01）

来源：[Discussion #612](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/612)（Show and tell；报告者 `Mich7784`，2027-01-01T20:33:38Z 提交；1 条评论；labels `documentation`, `report`, `desktop`, `TU11X`；正文英文；附件 `loader.log` 与 GPU-Z 截图已归档；归档 2027-01-02）。

## 结论先行

- **卡与平台**：ASUS GeForce GTX 1650 SUPER 4GB，**TU116-A1**，`10de:2187`（GPU-Z：SUBSYS `1043:874B`，VBIOS `90.16.46.00.47`，4 GB GDDR6 Micron 128-bit 211.2 GB/s，ROP/TMU 32/88）；ASUS ROG STRIX B550 Gaming F，Windows 11，驱动 621.47，**GSP enabled**，Secure Boot disabled。
- **配置与流程**：官方 `v2.3.0-rc7`；`tx.ini`：`gpc_unlock = all-off`、`tpc_unlock = all-off`。报告称先测 v2.2.1 时 UEFI 事务完成（`tu10x:unlock=true`）但 Windows 在登录前硬冻结（即使空 `tx.ini`）；v2.3.0-rc7 正常启动进 Windows、无异常。
- **EFI 结果（`loader.log`，676 行）**：payload `v67-tu11x` 64,000 B `fnv1a32=0xe85c5bef` 匹配钉版；TU11x 标准流程（四门金标 → fuse-shadow/Gen3 host stage → 原厂签名恢复 → clean post-Gen3 FLR）；`FWSEC-TU10X` WPR2 verified；`TPC-EDIT`：`STATUS before=[0x32,0x31,0x30]` → `after=[0x32,0x30,0x30]`，`active_tpcs=10->11`、`active_sms=20->22`（解锁 `GPC1.TPC0`）；`POST-FLR: verified`（TU11X-GEN3 fuse shadows、四门保持）；`FINAL: transaction complete`；canary intact、`CHAIN-BOUNDARY: StartImage enter`。`HANDOFF-OUT` 的 `tu10x:unlock=false` 属 TU11x 标准流程不写 FEAT/SS selector 的预期（fuse-shadow 载体，与 #670 一致）。
- **系统内验证（正文，GPU-Z 2.72.0）**：解锁规格 `1280 -> 1408 Unified Shaders`、`80 -> 88 TMUs`、Texture Fillrate `143.7 -> 156.0 GTexel/s`（截图显示 156.5）；通过 3DMark Time Spy、FurMark2、Unigine Heaven。截图显示 `10DE 2187 - 1043 874B`、1408 Shaders、88 TMU、VBIOS `90.16.46.00.47`、驱动 621.47、ReBAR Disabled、PCIe x16 3.0 @ x16 2.0。无独立 `ssdiag` 读回。
- **快速基准（锁定 / 解锁；单次、未控频/温）**：FurMark2 `3503 / 3424`；Unigine Heaven `3105 / 3224`；3DMark Time Spy `5049 / 5266`。数值幅度小且非受控 A/B，仅作报告者口径保留。
- **ReBAR 备注**：该 AM4 板在 Above 4G Decoding 开启时尝试 `rebar = 11/9`、`10/9`、`9`，均黑屏/BIOS fallback；未把 ReBAR 作为成功路径。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `discussion-612-body.md` | 讨论正文快照（含系统、tx.ini、结果与基准数字） |
| `loader.log` | 完整 EFI loader.log（676 行；归档副本对分区签名 GUID 追加脱敏） |
| `gpuz.png` | 报告者 GPU-Z 2.72.0 截图（1408 Shaders / 88 TMU / `10DE 2187`） |
| `comments.md` | 1 条评论原文（非技术性闲谈） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 单机单次；无同 boot `ssdiag` 寄存器读回，EFI 证据来自 loader.log，系统内仅 GPU-Z/跑分。
- 未做受控、重复的锁定/解锁 A/B；FurMark2 反而下降，Time Spy/Heaven 幅度小，不能量化稳定收益。
- 未测长稳、S3/S4、PROM hash；v2.2.1 冻结原因未定位（仅报告 rc7 正常）。
- ReBAR 方案在该平台失败（`11/9`/`10/9`/`9` 黑屏）；`rebar` 与 TPC 解锁是独立臂。
- 评论不含技术信息。

## 关联

- 同 TU116 `2187`：#413（Dell OEM GTX 1650 SUPER 20→24 SM）、#533（同卡 ASUS 兼容性提问，未改）。
- 文档：`docs/compatibility{,.en}.md` TU116 节、`docs/community-reports{,.en}.md`。
