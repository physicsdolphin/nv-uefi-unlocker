# Issue #579 — ASUS GTX 1650 TU117（`10de:1f82`）声称 896→1024 CUDA（1 TPC），附件 loader.log/截图 404（2027-01-01）

来源：[Issue #579](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/579)（报告者 `Bejay19`，2027-01-01T14:04:52Z 提交；labels `documentation`、`report`、`desktop`、`TU11X`；0 条评论；正文链接 1 个 loader.log + 1 张截图）

## 结论先行

- **声称成功（证据不完整：原始附件 404，仅正文快照）**：**ASUS GTX 1650 TU117-A1（`10DE:1F82`，SUBSYS `1043:86BA`，VBIOS `90.17.1C.00.CC`，4 GB GDDR5 Micron 128-bit）**；AMD Ryzen 5 2600 / ASUS AM4 主板（型号未填）/ 纯 UEFI（CSM disabled，Secure Boot OS Type = Other OS）；Windows 10 x64，驱动 `32.0.15.6094`（560.94），`EnableGpuFirmware=1`；v2.3.0-rc7 追加构建 `bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`（2,017,280 B）。
- **配置**：`tx.ini`：`chain_target=\EFI\Microsoft\Boot\bootmgfw.efi`、`reconnect=off`、`tpc_unlock=all-off`、`gpc_unlock=all-off`。正文声称 TU117 解锁后 **896→1024 CUDA（+1 TPC）**，未提供核心数截图/`ssdiag`/性能数据。
- **归档时附件状态**：正文链接的 `loader.log`（`user-attachments/files/37079777/loader.log`）与截图（`assets/6cd2963a-…`）在 2027-01-01 归档时均返回 **HTTP 404**，无法下载；本档仅保存正文快照。由于缺少 `loader.log`、`ssdiag --select 1f82` 与截图原件，无法验证 1024 CUDA/1 TPC 回收；`#579` **保持打开**，等待报告者重新上传日志与截图（或正文中直接粘贴 `ssdiag` 摘要）。
- **限制**：无附件原始字节、无系统内读回、无 `ssdiag`、无性能/长稳/S3/S4；主板型号缺失；`reconnect=off` 与追加 rc7 构建为社区分支（含 ReBAR/noA4G 修复），非主发布 rc7 zip；无法确认是否与 TPC 路径/显示链相关。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Bejay19` |
| Issue | [#579](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/579)（2027-01-01T14:04:52Z；labels `documentation`/`report`/`desktop`/`TU11X`；0 评论；2 个附件链接均 HTTP 404） |
| GPU | ASUS GTX 1650，TU117-A1 `10de:1f82`，SUBSYS `1043:86BA`，VBIOS `90.17:1c.00.cc`，4 GB GDDR5 128-bit |
| 平台/系统 | AMD Ryzen 5 2600 / ASUS AM4（型号未填）；Windows 10 x64，驱动 560.94（`32.0.15.6094`），`EnableGpuFirmware=1`；纯 UEFI，CSM disabled，SB Other OS |
| 工具 | `bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`（2,017,280 B）；`tx.ini` `chain_target`、`reconnect=off`、`tpc_unlock=all-off`、`gpc_unlock=all-off` |
| 结果（声称） | 896→1024 CUDA（1 TPC）；无 ssdiag/性能；`loader.log` 与截图附件 404 |

## 读回与判读

1. **附件不可得**：报告正文含 `[loader.log](https://github.com/user-attachments/files/37079777/loader.log)` 与 `<img src="https://github.com/user-attachments/assets/6cd2963a-...">`，归档时多次请求均 404（同批其他附件 URL 正常 302），因此不能保存原始日志或截图；也不排除作者删除/附件被隔离。正文仅称使用追加 rc7 构建及 `reconnect=off`，未给出 EFI 读回。
2. **声称合理性**：TU117 满 die 2 GPC × 4 TPC = 8 TPC / 16 SM；GTX 1650 `1f82` 常见为 14 SM（7 TPC），回收 1 个 TPC 至 16 SM / 1024 CUDA 与 #382 等同族报告形态一致；但本报告缺少 TPC 矩阵与 `loader.log`，不能确认切口为健康 OFF 还是 RECONF/DEF，也不能确认 `tpc_unlock=all-off` + `gpc_unlock=all-off` 是否由 rc7 分支正确执行。
3. **后续**：已在 issue 评论请求补发 `loader.log`、`ssdiag --select 1f82` 输出或截图片段；收到后升级归档并关闭。当前保持打开。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/579>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-579-body.md`](issue-579-body.md) | Issue #579 正文快照（UTF-8，LF） | 1,365 | `0c3088f29602c231259ae9d18036f7ce6c55cfc35164634926577ddaf97b7745` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
