# Issue #640 — ASUS RTX 2060 TU106（`10de:1f08`）+ ASUS PRIME B760-PLUS D4：rc8 `rebar_route = config` 解决 EBS 挂死；Steel Nomad Light ReBAR 性能回退观察（2027-01-02）

来源：[Issue #640](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/640)（报告者 `Azhares44`，2027-01-02T00:34:05Z 创建；rc8 成功 + 性能回归更新 2027-01-02T02:07:16Z；issue 已关闭；labels `bug`；归档 2027-01-02）。

## 结论先行

- **卡与平台**：ASUS GeForce RTX 2060 6GB，TU106 A1，`10DE:1F08`，SUBSYS `1043:86F0`，VBIOS `90.06.69.00.34`（未改），6GB Hynix GDDR6 192-bit；CPU Intel Core i5-14600KF（无 iGPU），ASUS PRIME B760-PLUS D4（BIOS 1836），24GB DDR4-2933；Windows 11 26H2 + NVIDIA 621.47（GSP enabled）；Secure Boot **ON**（自签证书入 UEFI db），CSM off，Above 4G on，BIOS ReBAR on；native BAR1 256 MiB。
- **问题（rc7 / PackOrder）**：`rebar = auto` 成功写入 8192 MiB aperture 且寄存器读回正常，但系统在 **ExitBootServices** 阶段挂死（黑屏、USB 键鼠灯灭）；EBS-WATCH 最后记录 `BEFORE-EBS`。TPC unlock alone 正常（1920→2304 CUDA）；换 PackOrder 测试镜像、ReBAR-only、`rebar_gop=false`、ultrafast 均未解决；`exit_fw=true` 黑屏。
- **rc8 修复确认**：**`rebar_route = config`（无 SBR 的 PCIe config-space 路线）解决挂死**。可用 `tx.ini`：

```ini
tpc_unlock = all-off
rebar = auto
rebar_route = config
rebar_realloc = best-effort
rebar_then_tx = true
```

- **rc8 成功结果**：CUDA cores **2304**（TPC unlock），Resizable BAR **Enabled**，**BAR1 8192 MiB**，Secure Boot ON，Windows 正常启动；初始稳定性测试/benchmarks 无错误；长期稳定性未测。GPU-Z 2.72.0 截图：2304 Unified / 48 ROP / 144 TMU / ReBAR Enabled / VBIOS `90.06.69.00.34` / 621.47。
- **性能分享（ReBAR 回退观察，作者报告）**：Steel Nomad Light（DX12），同 GPU/同显存 OC/同功耗墙/同双屏，配置每项 2 次：

| ReBAR | Run 1 | Run 2 | 平均 |
| --- | ---: | ---: | ---: |
| Enabled（rc8 config route） | 7153 | 7185 | **7169** |
| Disabled | 8469 | 8515 | **8492** |

  - 开 ReBAR 后 Steel Nomad Light 平均分 **低约 15.58%**；关闭 ReBAR 后恢复（相对开启约 **+18.45%**）。
  - **Time Spy 3DMark 几乎无差异**；无崩溃/图形伪影；**原因未明**；游戏性能未评估。
  - 该数据仅为单机两轮观察，不能外推为所有 TU106/B760 平台的普遍结论，值得后续复测/调查。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-640-body.md` | — | Issue 正文（中英双语） |
| `issue-640-comments.md` | — | rc8 成功配置、结果与 Steel Nomad Light 性能观察 |
| `loader.log` | 16,322 | rc7/B760 原始问题轮 loader 日志 |
| `loader-rebar-echec.log` | 88,434 | rc7 ReBAR 失败轮（echec）日志 |
| `loader-rebar-fix-echec.log` | 92,611 | rc7 PackOrder 测试镜像失败轮日志 |
| `ebs-watch.log` | 274 | EBS-WATCH 记录（last = BEFORE-EBS） |
| `ssdiag.txt` | 121,278 | 系统侧只读诊断 |
| `loader-rc8-combined-success.log` | 99,806 | rc8 `tpc_unlock + rebar config` 联合成功轮完整日志 |
| `loader-rc8-rebar-success.log` | 60,126 | rc8 ReBAR-only 成功轮完整日志 |
| `gpuz-rc8-2304-rebar.png` | 49,635 | GPU-Z 2.72.0 rc8 成功截图（2304 / ReBAR Enabled） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件：[ebs-watch.log](https://github.com/user-attachments/files/37090934/ebs-watch.log)、[loader.log](https://github.com/user-attachments/files/37090935/loader.log)、[loader-rebar-fix-echec.log](https://github.com/user-attachments/files/37090932/loader-rebar-fix-echec.log)、[loader-rebar-echec.log](https://github.com/user-attachments/files/37090933/loader-rebar-echec.log)、[ssdiag.txt](https://github.com/user-attachments/files/37090953/ssdiag.txt)、[loader-rc8-combined-success.log](https://github.com/user-attachments/files/37092129/loader-rc8-combined-success.log)、[loader-rc8-rebar-success.log](https://github.com/user-attachments/files/37092130/loader-rc8-rebar-success.log)、[GPU-Z 截图](https://github.com/user-attachments/assets/4ae83311-fe7b-44fc-8815-b30e7d11a00e)。

## 限制条件

- 单机、单卡、rc8 配置路线；长期稳定性未测；未测游戏性能；Steel Nomad Light 仅每配置 2 次且原因未明。
- TPC unlock + ReBAR 在该 B760 + Secure Boot ON 平台确认可用；不同主板/固件/BAR 窗口仍可能不同。
- 性能数据是 ReBAR 开/关的观察性对比（非解锁性能 A/B），不构成频率/功耗归一化结论。

## 关联

- rc8 ReBAR 多路线/回退：`rebar_route = config`（Turing，无 SBR），`auto` 在 Turing 优先 `config`；见 [docs/rebar-routes.md](../../rebar-routes.md)（路径以仓库实际为准）与 rc8 release notes。
- 同 ID `1f08` 其他记录：#338/#349/#516/#523/#569 等；#517（B450M xHCI sibling reconnect hang，rc8 已含修复）；#550（Z370-F sibling preservation，待 rc8 复测）。
- 兼容性矩阵/社区报告：`docs/compatibility{,.en}.md` TU106 节、`docs/community-reports{,.en}.md`。
