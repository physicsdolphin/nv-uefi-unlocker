# Issue #455 — 铭瑄 RTX 4060 8GB（AD106 `10de:2808`）：只读体检 24/36 SM，6 个 OPT/OFF、0 RECONF、0 DEF（2026-12-30）

来源：[Issue #455](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/455)（报告者 `QWENDKDJDH`，2026-12-30T14:03:22Z 提交；归档日期 2026-12-31）

## 结论先行

- **只读样本，不是解锁成功报告**：没有制作启动盘、没有运行 EFI loader/TX、没有 OVR 或其他写入、没有改 VBIOS。仅管理员运行 `ssdiag 0.9.13 --select 2808`（SHA-256 `12ba7dac…`）并附完整 659 行只读输出与 GPU-Z 截图。
- **平台**：铭瑄 iCraft OC8G 瑷珈 S0 RTX 4060 8GB（AD106-255 / 报告为 AD106），`10de:2808`，SUBSYS `187710DE`，BDF `01:00.0`，VBIOS `95.06.36.00.6d`，3072 流处理器，8GB GDDR6 128-bit；i5-12490F / 华硕 TX GAMING B760M WIFI D4（BIOS 1846，2026-10-16）/ Win11 26H2 `26300.10251` / NVIDIA `621.47`（32.0.16.2147）Legacy；Secure Boot ON、HVCI ON（runtime clear）、ReBAR 8192 MiB、PCIe Gen4 x8。
- **只读拓扑（ssdiag 0.9.13）**：AD106 `PMC_BOOT_0=0x196000a1`（die `0x196`），满 die 3 GPC × 6 TPC = 18 TPC / 36 SM；`STATUS=OPT=[0x5,0x5,0x5]`，`DEFECTIVE=DISABLE_CP=RECONF=OVR=0`，`OPT_GPC_DISABLE=0`。**12/18 TPC 活动 = 24/36 SM**：每个 GPC 的 `TPC0` 与 `TPC2` 均为 `[OFF]`，共 6 个 fuse/OPT 切口，0 RECONF，0 DEF。
- **Ada 门控状态**：`SECURE_FUSE_RESENSE_DISABLE (0x821058)=1`，`DISABLE_SW_OVR_STAT (0x820084)=1`；LTC[0..3] 活动（每 3/4 slices，合计 24 MiB），LTC[4..11] floorswept（满血 AD106 32 MB）。`VERDICT [ada]: NOT_UNLOCKED`（出厂态；canary cleared + SS gone 为冷启动匿名回锁的正常形态，不代表 TPC 状态）。
- **相关评论**：`relaynoir` 指向 #414（AD104 4070 SUPER OPT 层实测：`OPT_DIS` 跨四态不可变、DSOV=1、resense-disable=1、OVR[0] 写 1 后 STATUS 仍 1；证据 zip 见 #414 评论 `8227688695`），并指出 Ada OPT 切口目前无软件回收路径，SS 张量解锁是这类全 OPT 卡可得的收益。

## 限制与价值

- 只读、单次启动、单卡；`DEF=0` 仅表示无缺陷标记，不等于证明 6 个 TPC 全部健康；无写入/解锁、无性能或长稳数据。
- 2808 的零售桌面 4060 样本较罕见；报告者另提到 B 站评论者（无日志）同布局，未验证。对后续 Ada OPT 研究是有价值的切口分布样本。

## 文件

| 文件 | 说明 |
| --- | --- |
| `issue-455-body.md` | Issue 正文快照 |
| `comments.md` | 评论快照（`relaynoir`） |
| `ssdiag-0.9.13-2808-readonly.txt` | 完整只读 ssdiag 输出（已脱敏磁盘/分区信息） |
| `attachment-0f587135-67c6-43be-91a3-eb868fe3f7b3.png` | GPU-Z 2.72.0 主界面截图（388×539） |
| `SHA256SUMS.txt` | 归档文件 SHA-256 清单 |
