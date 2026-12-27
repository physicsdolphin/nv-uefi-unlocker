# D#211 追评 — Colorful RTX 3080 20GB（GA102 `2206`，SUBSYS `7377:1202`，3×8pin，VBIOS `94.02.27.00.2B`）：解锁 + Secure Boot + BAR1 32768 MB；原生 400 W 上限

来源：[Discussion #211 评论 20686274](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/211#discussioncomment-20686274)（2026-12-24，报告者 `tian631171359`）
归档日期：2026-12-28

## 报告者原文（2026-12-24）

> 感谢你提供的想法,实际上应该可以做到双ID的版本,我用了你的工具解锁了这个,目前它表现非常良好,甚至可以开启最新的BAR V2.这个版本在3组8pin电源下可以跑到400W,是不需要拉功耗墙的~我也不清楚为什么.但是工作良好,感谢开源.最重要的是确实可以使用安全启动模式,这完全使得一些反作弊游戏变得可以正常游玩.太棒了.

附 3 张 TechPowerUp GPU-Z 2.66.0 截图（已归档，见下）。

## 前置脉络

- 2026-12-16 [评论 20448611](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/211#discussioncomment-20448611)：`tian631171359` 贴出 TechPowerUp VBIOS [282545](https://www.techpowerup.com/vgabios/282545/282545)（Colorful RTX 3080 20GB，版本 `94.02.27.00.2B`，Device ID `10DE 2206`，SUBSYS `7377 1202`；页面标注 Target 370.0 W / Limit 400.0 W / Adj. Range -73% +8%），询问能否适配；并称自己用 AI 改过一次但不确定是否生效。
- 2026-12-17 [评论 20477643](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/211#discussioncomment-20477643)：维护者按此前信息分析 146D（`94.02.27.00.14`，双 8pin 320W）与 2B（`94.02.27.00.2B`，370W）的功率通道拓扑，提醒双 8pin 卡刷 3×8pin BIOS 不一定获益。
- 2026-12-17 [评论 20477960](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/211#discussioncomment-20477960)：维护者给出结论建议——不跨刷，改用 NVOC 的 `romOverride` 热 patch 放宽 TGP / NVVDD OCP，并引用 D#324 的 2080 Ti 成功案例。
- 2026-12-24 目标评论：报告者反馈已用本工具解锁成功，并称 3×8pin 版本可跑 400 W、无需拉功耗墙，Secure Boot 可用、反作弊游戏可正常游玩。

## 截图读回（2026-12-24 目标评论附件）

### 1. GPU-Z 主页面（`gpu-z-main.png`）

| 项 | 值 |
| --- | --- |
| Name | NVIDIA GeForce RTX 3080 |
| GPU | GA102，Revision A1，8 nm，628 mm²，28000M transistors，Release Sep 1, 2020 |
| BIOS Version | **94.02.27.00.2B**（UEFI 勾选） |
| Subvendor | **Colorful** |
| Device ID | **10DE 2206 - 7377 1202**（即 PCI `10de:2206`，SUBSYS `1202:7377`） |
| ROPs / TMUs | 96 / 272 |
| Bus Interface | PCIe x16 4.0 @ x16 1.1（截图时 idle 速率） |
| Shaders | 8704 Unified |
| Memory | 20480 MB GDDR6X (Micron)，320-bit，760.3 GB/s |
| Driver | 32.0.16.2147（NVIDIA 621.47），Win11 64，dated Nov 28 2026，WHQL |
| Clocks（截图时 idle） | GPU 1440 MHz，Memory 1188 MHz，Boost 1800 MHz（Default 同值） |
| Resizable BAR | **Enabled** |
| Features | OpenCL/CUDA/DirectCompute/DirectML、Vulkan/Ray Tracing/PhysX/OpenGL 4.6 勾选 |

### 2. GPU-Z Advanced → NVIDIA BIOS（`gpu-z-advanced-nvidia-bios.png`）

- Version `94.02.27.00.2B`，Build Date `2020-10-19`，Message `PG132 SKU 20 VGA BIOS`，Board Id `GPU Board`
- **Power Limit**：Minimum **100.0 W**，Default **370.0 W**，Maximum **400.0 W**，Adjustment Range **-73% to +8%**
- Memory Support：GDDR6X Micron 8 Gbit x16（Entry 1/2）、16 Gbit x16（Entry 3/4）

### 3. GPU-Z Advanced → PCIe Resizable BAR（`gpu-z-advanced-resizable-bar.png`）

- Resizable BAR：**Enabled**
- GPU Hardware Support Yes / Above 4G Decode enabled in BIOS Yes / Resizable BAR enabled in BIOS Yes / CSM disabled Yes / Boot from GPT Yes / 64-Bit OS Yes / Windows UEFI Mode Yes / Graphics Driver Support Yes
- BAR Sizes：BAR0 **16 MB**、BAR1 **32768 MB**、BAR2 **32 MB**

## 判读

1. **这是 Colorful 3×8pin 板型 + `7377:1202` 子系统 + 2B VBIOS 的同板型匹配**：目标评论截图显示 Subvendor Colorful、SUBSYS `7377 1202`、VBIOS `94.02.27.00.2B`，且 GPU-Z 主页面/BIOS 页均指向 20GB GA102 卡。此前 12-17 对“双 8pin 卡刷 3×8pin Vulcan BIOS”的担忧适用于 146D/双 8pin 的拓扑；本卡的子系统 ID 本身就是 1202（2B 原生 ID），属于同厂/同板型匹配，而不是把 3×8pin BIOS 强刷到双 8pin 卡。报告者所说“双 ID 版本”若指兼顾 146D/1202 子系统 ID，本卡无需跨 ID；146D 双 8pin 卡仍建议保持原厂 VBIOS + NVOC `romOverride`。
2. **“400 W 不需要拉功耗墙”的解释**：GPU-Z BIOS 页明确显示该 VBIOS 的 Power Limit：**Default 370.0 W / Maximum 400.0 W（Adjustment Range +8%，370×1.08≈399.6 W）**。因此 400 W 是 2B VBIOS 自带的 max 上限，不是超 VBIOS 表值；3×8pin 供电（3×150 W + PCIe slot）也足够支撑。若实际负载下确能到 400 W，说明活跃限制已在上限（可能由驱动/厂商软件默认、BIOS 默认或滑条拉到 +8%）；若默认仍是 370 W 而只跑约 370 W，则 `nvidia-smi -pl 400` / Afterburner +8% 即可把 active limit 拉到 max。截图是静态 BIOS 表（idle 1440 MHz、无传感器页），没有实载功耗读数/负载截图，因此“能跑到 400 W”目前是报告者口述；建议用 `nvidia-smi --query-gpu=power.limit,power.default_limit,power.max,power.draw --format=csv` 与负载下的 throttle reason（`sw_power_cap` 等）确认稳态。
3. **Secure Boot + 反作弊可玩**：若确认是在 Windows Secure Boot ON 下通过本工具链交棒，并且反作弊游戏正常启动，这是路线 A（自签证书入 db + 签名 `BOOTX64.EFI`）/ shim+MOK 之外的重要应用层价值数据点；但当前附件只有 GPU-Z（不能证明 Secure Boot 状态或解锁寄存器），也未给出 loader 版本、进入方式（U 盘/内置分区/一次性启动项）与 Secure Boot 证书路线，因此暂记为**报告者口述的应用层反馈（待补细节）**，不计为新的已验证 SB 双重证据点。
4. **与 NVOC 的关系**：本条未声称使用 NVOC `romOverride`；从 GPU-Z 的 Power Limit 表看，原生 2B VBIOS 已把 max 放在 400 W。若后续要超过 400 W、调 NVVDD OCP、温度墙或做更细的功耗策略行控制，仍应走 D#324 的 NVOC 热 patch 路线，并注意 VRM/供电/散热边界。
5. **未提供**：`loader.log`、`ssdiag`、工具版本/构建、`tx.ini`、Secure Boot 状态截图（`Confirm-SecureBootUEFI`）、反作弊游戏名称/验证结果、锁定/解锁性能 A/B、实载功耗/温度/时钟遥测。当前证据等级：**GPU-Z 截图为直接证据（BIOS/ReBAR/硬件身份/子系统 ID）+ 报告者口述解锁/400 W/安全启动**，不是完整 EFI+系统内读回双证。

## 归档附件

| 文件 | 字节 | 尺寸 | SHA-256 | 原附件 |
| --- | ---: | --- | --- | --- |
| `gpu-z-main.png` | 66493 | 388×539 | `956792ef617e1e469c0a91d6a3bd78ad658a00fd0623d000523471e97bc223d0` | `github.com/user-attachments/assets/88dad25c-1f5b-44b8-80a7-5f2bfc31d604` |
| `gpu-z-advanced-nvidia-bios.png` | 31454 | 388×586 | `d6d5c508258bd302e79f69f356bded90539fad146dfbb8a35be5af00938f32b6` | `.../984d2b56-ff40-43e4-99bd-49d7f2c66fd4` |
| `gpu-z-advanced-resizable-bar.png` | 31610 | 388×639 | `d9a7d03951cc8a541584b8bc2b47b692939080b8f2539bdc7a4b9a88476bce79` | `.../d0631a54-398a-40fb-86a7-47970087671c` |

## 关联

- 原帖：[Discussion #211](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/211)（MSI Z690 + ReBAR 32 GiB 活窗 + 1.75× A/B）
- NVOC 热 patch 成功案例：[D#324 追评](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324#discussioncomment-20179419)（RTX 2080 Ti 22GB，TGP 375 W / NVVDD OCP 330 A）
- 社区记录 / 兼容矩阵：`docs/community-reports{,.en}.md` D#211 行追评、`docs/compatibility{,.en}.md` GA102 `2206` 节。
