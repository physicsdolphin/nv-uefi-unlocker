# Issue #398 — Palit RTX 4070 Ti SUPER（`10de:2705`）ssdiag 读出 AD102 die（72 TPC / 144 SM）：GPC8.TPC0 plain RECONF OVR 33→34 TPC / 66→68 SM，Time Spy 图形分 26,430→26,488（2026-12-29）

来源：[Issue #398](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/398)（报告者 `UPOaktreesup`，2026-12-29T13:21:59Z 提交；归档日期 2026-12-30）

## 结论先行

- **Palit（同德）RTX 4070 Ti SUPER 16GB GameRock**（GPU-Z：AD103 A1、379 mm²、45900M、16 GB GDDR6X 256-bit、`10DE 2705`、VBIOS `95.03.45.00.18`；GPU-Z 将其标为 AD103，但 **ssdiag 截图的总计行按 `AD102: 12 GPC × 6 TPC × 2 SM = 72 TPC / 144 SM` 解析**：`total: 33/72 TPC active = 66/144 SM (AD102: 12 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)`）上，用 **v2.3.0-rc5 + `ssdiag`（版本正文未注明）** 做了一次 plain RECONF 的 OVR 回收，**8448 → 8704 CUDA（+256，+3.03%）**：
  - 开前矩阵：**33/72 TPC active = 66/144 SM**，`GPC8.TPC0` 为唯一 plain `[REC]`（`RECONF=1`）；另有 2 fuse/OFF、1 protected DEF（GPC6 行内）、35 TPC 在整组禁用的 GPC 行（GPC0–4 整组 OFF）；
  - 开后矩阵：`GPC8.TPC0 [ON]`、**34/72 TPC active = 68/144 SM**、`cuts: 2 fuse/OFF, 0 RECONF, 1 DEF, 35 TPC in GPC-disabled rows`；`OPT_GPC_DISABLE=0x0000005f`；
  - 3DMark Time Spy：Graphics score **26,430 → 26,488（+0.2%）**，总分 **25,758 → 25,894**；报告者自评“跑分提升 0.2%，聊胜于无”；
  - GPU-Z 2.72.0 显示 **Shaders 8704 Unified / ROPs 96 / TMUs 272**（与 66→68 SM 一致）；正文说“整个 AD102 核心中只有 1 个可供开核的 TPC，另有 1 个损坏，其余全部被 fuse 掉了”。
- **形态判读（待 ASK USER/报告者确认）**：这不是典型的 AD103 版 2705 矩阵（AD103 满 die 为 7 GPC / 40 TPC / 80 SM；#390 的 2705 就是 33/40 TPC = 66/80 SM），而是与 **AD102 版 4070 Ti SUPER `2689`**（#237 评论 8155594357：72 TPC 满 die、GPC8.TPC0 RECONF、33→34 TPC / 66→68 SM）同形的 **AD102 die 2705** 样本。报告者提供了 ssdiag 截图（含 `total: 33/72 TPC active = 66/144 SM (AD102: 12 GPC x 6 TPC x 2 SM...)` 与 `OPT_GPC_DISABLE=0x5f`）但**没有贴出文本 ssdiag 的 `TPC die: AD102 (PMC_BOOT_0=...)` 行或 loader.log**，因此本档将该形态标为“截图证据、待文本确认”；在确认前不写成已定性的新 SKU 事实。
- **版本/驱动矛盾**：正文写 `rc5`、驱动 `617.14`；GPU-Z 截图（after）显示驱动 `32.0.16.2147`（621.47，2026-11-28）。需报告者说明是驱动升级前后差异还是正文笔误。ssdiag 截图的 `TPC die: AD102` 行未在正文转录。
- **边界**：单卡单次；无 `loader.log`、文本 `ssdiag`、OVR race 原文；未测 CUDA SM/%smid 执行校验、功耗/长稳、S3/S4；只有 GPU-Z 与 3DMark 截图及 ssdiag 终端截图。报告者评论称当前卡功耗 295 W；评论中有人建议解锁功耗墙/换高功耗 BIOS，未见实际执行。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `UPOaktreesup` |
| Issue | [#398](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/398)（open） |
| GPU（正文/GPU-Z） | Palit RTX 4070 Ti SUPER 16GB GameRock，`10DE 2705`，GPU-Z 标 AD103 A1 / 379 mm² / 45900M，VBIOS `95.03.45.00.18`（截图），16 GB GDDR6X 256-bit |
| GPU（ssdiag 截图） | **AD102**，`12 GPC × 6 TPC × 2 SM = 72 TPC / 144 SM` 满 die；`OPT_GPC_DISABLE=0x0000005f` |
| 平台 | 主板/CPU/BIOS 未提供；3DMark 系统信息显示 GPU 2 为 AMD Radeon(TM) Graphics、CPU 行为 `AMD Eng Sample: 100-000000719-52_Y`（完整型号未给出）；GPU-Z 截图见 PCIe 4.0 ×16 |
| OS / 驱动 | 正文写驱动 `617.14`；GPU-Z（after）截图显示 `32.0.16.2147`（NVIDIA 621.47，2026-11-28；3DMark 截图未完整显示 Windows 版本） |
| 工具 | `v2.3.0-rc5`（正文）；ssdiag 版本未注明；具体命令未贴（按结果为 GPC8 OVR 回收） |
| 入口 | 未详述（报告为既有成功流程；无 loader.log） |

## 截图读出的矩阵变化

| 状态 | 矩阵摘要 | 活动 TPC / SM | cuts |
| --- | --- | --- | --- |
| 开前（`ssdiag-before-33-72-tpc.png`） | GPC0–4 整组 `[OFF]`（每行 6 TPC）；GPC5 `[OFF][ON]×5`（5 TPC）；GPC6 `[OFF][OFF][OFF][DEF][OFF][OFF]`（0 TPC）；GPC7 `[OFF][ON]×5`（5 TPC）；**GPC8 `[REC][ON]×5`（5 TPC）**；GPC9–11 各 6 TPC | **33/72 TPC = 66/144 SM** | `2 fuse/OFF, 1 RECONF, 1 DEF, 35 TPC in GPC-disabled rows` |
| 开后（`ssdiag-after-34-72-tpc.png`） | 同上，但 **GPC8 `[ON]×6`（6 TPC）**，`RECONF=0` | **34/72 TPC = 68/144 SM** | `2 fuse/OFF, 0 RECONF, 1 DEF, 35 TPC in GPC-disabled rows` |

- 截图终端上方可见 `TPC_RECFG_G100`、`OVR` 等 Ada 词典；总计行与 `note: Ada GPC10/11 ...` 均按 12 GPC / 6 TPC 的 AD102 几何打印；`OPT_GPC_DISABLE=0x0000005f` 对应 GPC0–4 整组禁用（bit0–4）+ 其余位；`OPT_GPC_DEFECTIVE=0x00000000`。
- 截图内的 `GPC0..GPC11` 共 12 行、每行 6 TPC，与 AD102 12 GPC 几何一致；这也意味着该卡虽标 `2705`，ssdiag 是按 PMC_BOOT_0/die 表按 AD102 几何解析的（具体 `PMC_BOOT_0` 值未出现在截图中）。

## 性能与软件读数

- GPU-Z 2.72.0（after 截图）：Shaders **8704 Unified**（stock 8448 → +256），ROPs/TMUs 96/272；Memory 16384 MB GDDR6X，256-bit，672.3 GB/s；Resizable BAR Enabled；Driver 32.0.16.2147（621.47）。
- 3DMark Time Spy（截图为 3DMark 结果页）：
  - Before（`timespy-before-25758.png`）：Graphics score **26,430**，总分 **25,758**（GPU 1：NVIDIA GeForce RTX 4070 Ti SUPER；GPU 2：AMD Radeon(TM) Graphics；CPU 行显示 `AMD Eng Sample: 100-000000719-52_Y`）；
  - After（`timespy-after-25894.png`）：Graphics score **26,488（+0.2%）**，总分 **25,894**；GPU-Z 显示 8704 Shaders；系统信息同前。
- 报告者正文：开前 8448 CUDA、开后 8704 CUDA；提升 3%；跑分提升 0.2%，“聊胜于无”；感谢开发者；建议推出“一键解锁.exe”（操作性建议，非本次归档范围）。
- 评论：`msn1983aa` 认为下一步是功耗墙（285→300 W），`UPOaktreesup` 回复当前卡 295 W、希望有高功耗 BIOS（如“火神 V2”360 W），但未实际刷写或测试。

## 判读与未决

1. **形态未定性**：ssdiag 截图确为 AD102 72 TPC 满 die 几何，且与 AD102 `2689` 的 GPC8.TPC0 案例（#237 评论 8155594357，33→34 TPC / 66→68 SM）逐项一致；但 `2705` 在 GPU-Z 中仍标 AD103 A1。需报告者提供**文本 ssdiag 的 `PMC_BOOT_0`/`TPC die` 行**、`ssdiag --inventory`（含 VBIOS/SUBSYS）及 `loader.log` 以确认是 AD102 die 的 2705 SKU 还是 ssdiag 的 die 识别/显示问题。
2. **OVR 回收仅限 plain RECONF**：本卡可回收位只有 `GPC8.TPC0`；`GPC0–4` 整组禁用（35 TPC 行）、2 fuse/OFF、1 DEF 均不可由 OVR 回收。这与 `docs/faq.md`/`cmp-fuse-shadow.md` 的边界一致。
3. **性能结论有限**：Time Spy 图形分仅 +0.2%，说明该卡在该测试中的瓶颈不在 +2 SM；无 CUDA SM/%smid 覆盖、无 GEMM/应用 A/B、无功耗/温度/长稳；不可将 +3.03% 算力当作实测收益。
4. **版本/驱动矛盾**：正文 `rc5` + `617.14`，GPU-Z after 截图显示 `621.47`；需报告者说明是否在 before/after 之间升级驱动，或正文笔误。
5. **证据等级**：本档只有 4 张报告者公开截图（2 张 ssdiag 终端、2 张 3DMark 屏幕）；无原始日志、无附件文本；截图全屏图包含桌面背景/图标，未见明显 PII；如报告者后续补文本日志，应追加到本档并更新哈希。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`ssdiag-before-33-72-tpc.png`](ssdiag-before-33-72-tpc.png) | 开前 ssdiag 终端截图（33/72 TPC，GPC8.TPC0 `[REC]`） | 140988 | `81cfcd1a6a5cacbe8b8d8d2edab68585a52b0d30091d00370983509bea4d7afa` |
| [`ssdiag-after-34-72-tpc.png`](ssdiag-after-34-72-tpc.png) | 开后 ssdiag 终端截图（34/72 TPC，GPC8.TPC0 `[ON]`） | 141124 | `46f62a7621e5299f120484cab521eb698ad980a1264c02bbe9b91056677fb273` |
| [`timespy-after-25894.png`](timespy-after-25894.png) | 开后全屏截图：3DMark Time Spy 25,894 / Graphics 26,488 + GPU-Z 8704 Shaders | 8747053 | `f96db10abcb4f9f0b6689104775b8724c4bab8b7113b9ce5fe8cd540d70d74e2` |
| [`timespy-before-25758.png`](timespy-before-25758.png) | 开前 3DMark Time Spy 25,758 / Graphics 26,430 | 1192899 | `28516b3e07a0676005932ae4765d2683996ddf3dd39983589d8e74681e7d7804` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上四文件 SHA-256 清单 | — | — |

原始图片链接（issue 正文）：
`https://github.com/user-attachments/assets/f4f2e54e-27c4-4d7e-81b4-96ccf528fc23`（before ssdiag）、
`https://github.com/user-attachments/assets/1e15d3d6-117a-48cf-b163-c4827d76664b`（after ssdiag）、
`https://github.com/user-attachments/assets/5908e0bb-65c2-4731-9b49-9aa81d026a7c`（after 3DMark）、
`https://github.com/user-attachments/assets/e7e101fb-0aa0-4941-abd2-daea0845b0e1`（before 3DMark）。

## 关联

- AD102 版 4070 Ti SUPER `2689` 的同形案例：[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)（#237 评论 8155594357）
- AD103 版 `2705` OVR：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)、#390
- OVR 原理与边界：`docs/cmp-fuse-shadow.md` §13、`docs/faq.md` `#gain`
