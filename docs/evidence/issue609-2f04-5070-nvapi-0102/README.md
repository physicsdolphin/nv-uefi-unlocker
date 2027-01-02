# Issue #609 — MSI RTX 5070（GB205 `10de:2f04`）NVAPI 拓扑掩码与 #237 `TPC_GPC` 反转一致；621.47 实测 `GetRawFuseData`/FloorSweep/`GetTPCMask` 为 unsupported stub（2027-01-01）

来源：[Issue #609](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/609)（报告者 `kikuomiku727`，2027-01-01T19:26:12Z 提交；labels `documentation`/`report`/`desktop`/`Blackwell`；归档 2027-01-02；正文 + 2 条评论，无附件）

## 结论先行

- **只读 NVAPI 拓扑核对，不是解锁报告**：MSI GeForce RTX 5070 Ventus 2X（GB205，12 GB，`10de:2f04` / SUBSYS `1462:5323`，VBIOS `98.05.4A.00.11`，BDF `07:00.0`）；Ryzen 7 5700X3D / ASUS TUF GAMING B550M-PLUS（BIOS 3636）/ Windows 11 26H2 `26300.10251` / NVIDIA 621.47 / Secure Boot Enabled。未运行 EFI loader、未写入、未尝试解锁。
- **方法**：`ssdiag --dry-run` 做 inventory（GB205 被判族外 `OUT-OF-SCOPE`，未加载驱动/未读 BAR0）；Windows 用户态自写软件经未文档化 NVAPI 入口 `GetGPCMask` / `GetTPCMaskOnGPC` 查询 GPC 0–4，Pass A 正序、Pass B 逆序且输出字初始值不同。
- **NVAPI 结果（两遍一致）**：GPC mask `0x1F`；GPC0 TPC mask `0x1E`（4 个置位），GPC1–4 各 `0x1F`（5 个置位）；按“置位=活跃 TPC”解释 => `4 + 5×4 = 24 TPC = 48 SM`，与 CUDA 报告的 48 SM / 6,144 CUDA cores 以及 CUDA 调度测试看到的 `8,10,10,10,10` SM 五组（8-SM 组 affinity label 0）一致。
- **与 #237 的 `TPC_GPC` 对照**：#237 归档的 ASUS RTX 5070（`1043:89E7`，VBIOS `98.05.28.00.99`，驱动 617.42）`TPC_GPC`（`0x820c38`）为 GPC0=`0xE1`、GPC1–4=`0xE0`；该寄存器 **1 = TPC 被关闭/缺席，0 = 活跃**，低 5 位取反 `(~value) & 0x1F` 得 GPC0=`0x1E`、GPC1–4=`0x1F`，与本卡 NVAPI 结果完全一致。高位 `0xE0` 是 5-TPC/GPC 的缺席槽标记（TPC5–7），不是活跃位。
- **不是矛盾，但也不是同卡逐位证明**：两者是不同物理卡（MSI `1462:5323` / 621.47 vs ASUS `1043:89E7` / 617.42），且本卡只做了 `ssdiag --dry-run`，没有本卡 BAR0 dump；因此只能证明“可见活跃拓扑类一致”，不能证明 GB205 上 NVAPI bit n 等于物理 TPC n，也不能排除驱动重映射或同厂同 SKU 切口。需要同卡同 boot 的 NVAPI + 完整 BAR0/`ssdiag` 对照（最好选 clear bit 位置不同的卡）才能钉死。
- **新增实验回复（评论 8304835487，2027-01-02T10:32:58Z）**：报告者对驱动 621.47（`32.0.16.2147`）的 `nvapi64_impl.dll`（SHA-256 `ef1299ce201da48d63ca3341c1877a103a1510ee6c77c3572caa3b0ac5a4acb2`）做静态检查：
  - `NvAPI_GPU_GetRawFuseData`（`0xE0B1DCE9`）虽有独立 handler，但实际是带日志的 unsupported stub——16 条指令，可选诊断路径解析到 `TraceMessage`，所有正常路径返回 `NVAPI_NOT_SUPPORTED`（`-104`），未观察到任何 fuse 读取或输出缓冲写入。
  - `GetPSFloorSweepStatus`、`GetVSFloorSweepStatus` 与 `GetTPCMask`（不带 OnGPC）也解析到同一条两指令 unsupported stub。
  - 静态检查期间未调用任何私有函数。
- **维护者回复（评论 8298006885，2027-01-02T03:39:17Z）**：已知 NVAPI 拓扑 getter 只返回 enabled/effective mask，不暴露 `OPT_TPC_GPCn_DEFECTIVE` / `DISABLE_CP`；开源内核模块的 RM `GET_GPC_MASK`/`GET_TPC_MASK` 从缓存 `floorsweepingMasks`（`gpcMask`/`tpcMask[]`/`tpcCount[]`/`physGpcMask`/`physGfxGpcMask`/`numGfxTpc`）返回，没有缺陷原因字段。内部 `GR_GET_TPC_RECONFIG_MASK` 只是 reconfigurable 掩码，且非标准 NVAPI；GB205 主机 BAR0 读 `OPT_TPC_GPCn_DEFECTIVE`/`DISABLE_CP` 在 #237 样本中为 `0xbadf5040 [PRIV_VIOLATION]`。因此这些读数不能建立 fuse 状态、缺陷分类或可解锁性。
- **限制**：本 issue 无任何附件/原始 NVAPI 输出/反汇编字节；静态检查结论是报告者正文摘要；同卡 NVAPI + BAR0 对照仍缺失；单卡、只读、未跑 EFI/解锁；NVAPI 私有入口的 RM 命令与 bit 映射仍未独立解码。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `kikuomiku727` |
| Issue | [#609](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/609)（2027-01-01T19:26:12Z；labels `documentation`/`report`/`desktop`/`Blackwell`；2 评论） |
| GPU | MSI GeForce RTX 5070 Ventus 2X，GB205 12 GB，`10de:2f04` / SUBSYS `1462:5323`，VBIOS `98.05.4A.00.11`，BDF `07:00.0` |
| 平台/系统 | AMD Ryzen 7 5700X3D / ASUS TUF GAMING B550M-PLUS（BIOS `3636`）/ Windows 11 26H2 x64 `26300.10251` / NVIDIA 621.47 / Secure Boot Enabled |
| 工具 | `ssdiag --dry-run`（0.9.14；仅 inventory，族外 `OUT-OF-SCOPE`，未加载/未写）；自写 NVAPI 软件（`GetGPCMask` / `GetTPCMaskOnGPC`）；静态检查 621.47 `nvapi64_impl.dll`（SHA-256 `ef1299ce…a4acb2`） |
| 结果 | 两遍 NVAPI 掩码一致：GPC mask `0x1F`；GPC0=`0x1E`，GPC1–4=`0x1F`（24 TPC = 48 SM）；与 #237 `TPC_GPC` `0xE1`/`0xE0` 取反低 5 位后一致；621.47 `GetRawFuseData`/`GetPSFloorSweepStatus`/`GetVSFloorSweepStatus`/`GetTPCMask` 均为 unsupported stub |

## 判读与限制

1. **“不一致”只是位极性相反**：`TPC_GPC` 是有效状态字（1=关闭/缺席，高位含缺席槽标记），NVAPI 返回的是 active-high enabled mask；`(~raw) & 0x1F` 完全对上。两遍不同初值/不同遍历顺序得到相同结果，也排除了未初始化输出字被误读的简单可能。
2. **跨卡对照边界**：#237 是另一张 ASUS 5070（`1043:89E7`，VBIOS `98.05.28.00.99`，617.42），本卡只跑了 `ssdiag --dry-run`；两者的相同不能区分“物理 TPC 编号一致”与“驱动/SKU 统一切口/逻辑重映射”。需同卡同 boot 的 NVAPI + BAR0 逐位对照。
3. **NVAPI 私有入口未解码**：报告者的静态比较未能确认 `GetTPCMaskOnGPC` 背后的 RM 命令或是否存在 bit 重映射，只能由行为与开源 RM 掩码语义作旁证；`GetRawFuseData` 的新静态检查（见下）仅确认 621.47 下它是 unsupported stub，未给出其原本设计用途。
4. **缺陷位不可由这些 NVAPI 读到**：`GetTPCMaskOnGPC`/`GetGPCMask` 只给 enabled/effective 拓扑；`OPT_TPC_GPCn_DEFECTIVE` / `DISABLE_CP` 在 GB205 主机 BAR0 上为 `PRIV_VIOLATION`（#237 dump）；内部 reconfig mask 只表示可重配置 TPC，不是 DEF/CP。不能据本报告推断缺陷类型或解锁可能性。
5. **评论 8304835487 的覆盖范围**：只静态检查了 621.47 `nvapi64_impl.dll` 中四个入口的 stub 行为，未调用私有函数、未上传反汇编字节或脚本；`GetRawFuseData` 在不同驱动版本/架构上是否可能有实现、以及 `GetTPCMaskOnGPC` 的上游 RM 命令，仍是开放问题。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`issue-609-body.md`](issue-609-body.md) | Issue #609 正文快照（UTF-8，LF） | 5,249 | 见 `SHA256SUMS.txt` |
| [`issue-609-comments.md`](issue-609-comments.md) | 评论快照（2 条：维护者极性/缺陷位说明 + 621.47 NVAPI stub 静态检查实验） | 3,628 | 见 `SHA256SUMS.txt` |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/609>
新增实验回复：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/609#issuecomment-8304835487>

## 关联

- 同型 GB205 只读寄存器批次：[issue237-0821-batch](../issue237-0821-batch/README.md)（5070 `10de:2f04`，`TPC_GPC` `0xe1/0xe0`）。
- Blackwell 现状总览：`docs/blackwell-gb20x-status.md`。
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（Blackwell 行）。
