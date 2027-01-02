# Issue #661 — Pascal GP104 P104-100（`10de:1b87`）×2 只读拓扑：同为 15/20 SM，TPC/PES 切口不同，GPC0 GPCCS 读 `0xbadf1300`（2027-01-02）

来源：[Issue #661](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/661)（报告者 `clfr41`，2027-01-02T05:31:21Z 提交；2 条评论；原 labels `documentation`, `report`, `desktop`, `pascal`；正文英文；归档 2027-01-02）。

## 结论先行

- **样本与工具**：两张 NVIDIA P104-100（PCI `10de:1b87` rev A1，SUBSYS `10de:1237`，`PMC_BOOT_0=0x134000a1` GP104，均报 VBIOS `86.04.7A.00.19`，8192 MiB）分别在两台 Linux x86-64 `7.0.0-48-generic` 主机上单次只读扫描，工具为官方 `v2.3.0-rc8` 的 Linux `diag-unlock.py`（SHA-256 `8b9d915f…504c`）中的未修改 `pascal_scan`，由本地只读 wrapper 调用。采集时驱动模块 580.196.07 / 用户态 NVML 580.196.11 版本不一致（扫描未使用 NVML）；之后对齐到 580.196.11 另行核对 VBIOS、容量和链路，矩阵来自对齐前。
- **链路/平台差异（非匹配性能测试）**：A 为 Gen1 ×4；B 为 Gen2 ×1 且已有 Gen2 link-hold 服务，LnkCap 报 ×16 而非协商宽度，B 上有两个 model-server 进程占用设备。仅将各自 16 MiB BAR0 以 `O_RDONLY`/`MAP_SHARED`+`PROT_READ` 映射，降权后只读；无寄存器写入、强制 unbind/复位或链路改动，采集窗口内无新 Xid/PCIe 错误。
- **只读结果**：两张卡均为 4 个活动 GPC、15/20 SM（3+4+4+4），每个 GPC 的 TPC0 均关闭。第五个切口不同：A 为 `GPC0.TPC1 [OFF]`（5 fuse/OFF，0 DEF），B 为 `GPC0.TPC4 [DEF]`（4 fuse/OFF，1 protected DEF）。PES 掩码也不同：A `OPT_PES_DISABLE=1`、CP/DEF=0、`STATUS_OPT_PES_GPC[0..3]=1,0,0,0`；B 为 4/4/4、`4,0,0,0`。TPC 掩码 A `OPT_TPC_DISABLE=0x8423` / CP=0 / DEF=0 / STATUS `0x03,1,1,1`；B `0x8431` / CP=`0x10` / DEF=`0x10` / STATUS `0x11,1,1,1`。共享读数与原始矩阵见正文快照。
- **未解问题**：两张卡 GPC0 的所有 GPCCS 字段都读 `0xbadf1300`，而状态矩阵显示 GPC0 有 3 个活动 TPC；GPC1–3 可读。报告者询问这是否为 GP104 该寄存器窗口的预期表现，或需在驱动对齐后补一次只读样本；归档按“BADF = 不可读，不是物理损坏证据”记录，`docs/pascal-gp106-unlock.md` 仍将其列为开放解码问题，不构成解锁实证。
- **评论区补充（非主报告证据）**：`kagenoureal-ops` 贴出一张 1920×1080 截图并留言 "done." / "thanks all for information."。截图显示 GPU-Z 2.70.0 中 P104-100（显示名 GTX 1070，`10DE 1B87 - 10DE 1237`，VBIOS `86.04.7A.00.19`，8192 MiB，驱动 582.99）为 2560 Shaders / 20 SM，配文（印尼语）称“成功：P104-100 现在 20 SM（从 15），驱动正常，未刷写/OTP/VBIOS”。该评论没有 loader.log、diag 输出、机制或完整配置，不能作为已验证的解锁样本；如需入选应另开独立报告。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-661-body.md` | Issue 正文快照（含两张卡的矩阵、寄存器表与问题） |
| `comments.md` | 两条评论原文（含截图链接与说明） |
| `p104-20sm-comment.png` | 评论者截图（GPU-Z 20 SM/2560 CUDA + 说明文字；仅评论证据） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 纯只读、单次、无 EFI 事务、无写入、未尝试解锁；不是成功后报告，无性能/正确性/长稳测试。
- 两张样本不能建立 SKU 级模式；`[OFF]` 不等于已知健康硅片；CP mirror 不是独立缺陷标志；ROM 字节同一性/改卡历史未验证。
- A/B 链路不一致（Gen1 ×4 vs Gen2 ×1）、B 有模型进程占用；驱动/NVML 采集时版本不一致，不能作匹配性能对比。
- GPC0 `0xbadf1300` 原因未定；按不可读处理，不作损坏判断。
- 评论截图没有原始日志，仅作独立线索保留。

## 关联

- 文档：`docs/pascal-gp106-unlock.md`（#661 条目）、`docs/pascal-gp104-status.md`、`docs/compatibility{,.en}.md` Pascal 节；`docs/community-reports{,.en}.md`。
