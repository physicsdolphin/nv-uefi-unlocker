# 分阶段事务流程：read-only → agitate-only → TX（社区实践，issue #334）

[English](staged-tx-workflow.en.md) · [社区记录 #334](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/334) · [证据档](evidence/2786-b550-334/README.md)

> 本文把 [#334](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/334) 的现场流程整理成可复用教程。核心是三个阶段：**只读采样 → agitate-only 零写负控 → 真实 TX**。第四阶段“内部 FAT32 分区 + 自动重放”是报告者自选的常驻部署形态，**偏离项目“无常驻引导项”的立场**，本文按记录收录、不作官方推荐；风险由使用者自担。
>
> 适用对象：已经跑通官方 U 盘 / 一次性 Boot Override 流程，想系统化验证或部署**同一台机器**的用户。它不是跨机型、跨 BIOS 的保证。

## 0. 适用前提与止损规则

- 官方 v2.2.1 或更新版本；资产逐文件 SHA-256 通过；`BOOTX64.EFI` 与 release 对得上。
- 先在 **U 盘 + 一次性 Boot Override** 上跑通完整流程，再考虑内部分区；不要从内部分区开始。
- 单卡身份钉死：PCI ID、SUBSYS、VBIOS、BDF；多卡机用 `tx-select-bdf.txt` 钉目标卡。
- 固件：UEFI、CSM off；Secure Boot 按项目路线处理；Gigabyte B550 走 **BIOS → Save & Exit → Boot Override**，不要用 F12（#146 的 1024 条描述符池与 BBS popup 路径）。
- 每一轮保存 `loader.log`；失败后**同一会话不重试**，断电后走本地 Windows 恢复。
- 解锁是易失覆盖：每次 boot 由 loader 重放；断电、Fast Startup 恢复、S3/S4 都会丢。

## 1. Stage 0：read-only 采样（零写）

用官方 **read-only EFI**（如 `BOOTX64.EFI.readonly.2.2.1`）从 U 盘 / Boot Override 启动，30 s 无键时按只读默认继续。

检查日志：

- `PREFLIGHT: CSM not detected (pure UEFI boot)`；
- `SAMPLE PMC_BOOT_0`、`FEAT 0x823804`（PLM 冷值，通常 `0xffffff8f`；**GA/Ada 地址**——通用流程按 GA/Ada 假定，20 系/Turing 的真实 FEAT_PLM 是 `0x409650`，不是 `0x823804`）、`FEAT_READOUT_1`、`WPR2_LO/HI`；
- `FEAT sweep` 的 ok / badf / all-ones 计数；
- `CHAIN-MEMMAP` 的总描述符数与最大块；
- `CHAIN-BOOT: firmware's first Windows target` 与 `StartImage`；
- Windows 正常启动。

这一阶段不写 GPU。它的价值是拿到**这台机器的冷态基线与内存图**，并确认 loader 能链回 Windows。

## 2. Stage 1：agitate-only 零写负控

用 TX 构建，`tx.ini` 先只开控制臂：

```ini
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
agitate_only = true
```

手工按 Space 确认（或按团队规范用 armed marker）。这一阶段会真实执行 detach / claim / DMA / GOP 重建等“全手术”，但**契约是零 BAR0 写**。

检查日志：

```text
TX-AGITATE: FINAL: surgery complete, all DMA released, bridge BME restored - ZERO BAR0 writes performed (contract)
SELECTOR RESULT: agitate-only control complete (zero GPU writes by contract)
```

`HANDOFF-OUT` 的 SS0/SS1/PLM/READOUT 应与**本次 boot 的入口值**一致（不要拿跨 boot 的 SS 数值当固定 stock 基线）；Windows 应正常启动。

注意区分两个零写控制：

- **30 s 无键 ABORT**：确认门按设计中止，连手术都不做；
- **agitate-only**：手术全做、零 BAR0 写。后者才是对真实 TX 更有力的前置负控。

这一阶段失败就停，不要进入真实 TX。

## 3. Stage 2：手工真实 TX

从 `tx.ini` 移除 `agitate_only`，保留 `chain_target`；手工 Space 确认。

按顺序检查日志：

```text
TX: fwsec ok (WPR2 verified)
TX: booter fired
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
POST-FLR: verified (selectors survive AON)
CANARY-SET ... readback ok
NATIVE-GOP: complete (display path verified)
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact
HANDOFF-OUT: ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
CHAIN-BOUNDARY: StartImage enter
```

> **20 系/Turing 例外**：上述日志模板按 GA/Ada 写。Turing 默认跳过 FLR，因此通常没有 `POST-FLR` 行（只有显式 `\tx-force-flr.txt` 控制臂才会出现，且该臂不保证解锁存活）；Turing 的真实 FEAT_PLM 在 `0x409650`（见 Stage 0）。

Windows 启动后做一次**同脚本 A/B**（如果已有锁定基线）：FP16/BF16/TF32 应上升，严格 FP32 应基本持平。没有 `ssdiag` 时，这只能算性能证据，不能替代系统内寄存器读回；愿意加载临时驱动的话，`ssdiag` 是更强的判据。

## 4. Stage 3（可选）：内部 FAT32 数据分区

> 这一阶段是 **#334 报告者自选的常驻形态**，不是项目官方推荐。固件是否枚举非 ESP 的 FAT32 分区因厂商而异；失败就回 U 盘。

前置：磁盘只读检查、完整备份、可用的恢复介质；**不要**为这件事缩小 C:、移动 Recovery 或复用容量不足的 Windows ESP。

#334 的做法：

- Windows SSD 盘尾已有 **1,732 MiB 未分配空间**；新建 **512 MiB GPT Basic Data 分区，FAT32**，卷标 `NVUU_TEST`；保留 1,220 MiB 未分配余量；既有 Windows 分区的大小/偏移/类型/标识不变。
- Windows ESP 只有 100 MiB、余约 58 MiB，小于约 **81.1 MiB** 的 TX 运行时布局，所以没有动 ESP。
- 卷根布局（`*.bin` 和 `tx.ini` 必须在**包含 loader 的卷的根目录**，不要塞进 `usbroot/` 或 EFI 同目录）：

```text
volume root/
  EFI/BOOT/BOOTX64.EFI
  booter_load_ad102.bin
  fwimage_ad102.bin
  fwsignature_ad102.bin
  gsp_boot_ad102.bin
  gsp_boot_desc_ad102.bin
  scrubber_ad10x.bin
  v67-ad102-four-plm.bin
  nvuu-stick.json
  tx.ini
```

- 复制后逐文件 SHA-256 回读；参考 U 盘保持不动并物理断开。
- 进固件 Setup，确认出现 `UEFI OS (<你的盘>)`；在 Windows 里用 `bcdedit /enum firmware /v` 核对该项指向新卷和 `\EFI\BOOT\BOOTX64.EFI`。**如果固件不列出这个分区，停止，继续用 U 盘。**
- 从该入口用**一次性 Boot Override** 重跑 Stage 0–2；每轮保存日志，核对 `SELECTOR RESULT`、`HANDOFF-OUT`、`CHAIN-BOUNDARY: StartImage enter`。

## 5. Stage 4（可选）：自动重放

只有 Stage 0–2 从内部分区全部通过、且手工 TX 的 Windows 性能检查通过后，才改成自动：

```ini
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
i_know_what_i_am_doing = 10
```

- **10 s 倒计时内按任意键 = 中止**；不按键 = 自动重放，然后链到固定的 Windows loader。
- 改启动顺序前，先用 `bcdedit /enum firmware /v` 按**目标卷 + EFI 路径**确认每一项的实际 ID；再用 `bcdedit /set {fwbootmgr} displayorder ...` 调整，读回核对。
- 保留 Windows Boot Manager 在第二位；不删除、不改写任何既有项；不要把它改成 `osloader`/`BOOTAPP`。
- 恢复路径：Setup → Save & Exit → Boot Override → Windows Boot Manager，完全绕过解锁器；U 盘与备份保留。
- 测试两种入口：**自动冷启**（Shift + 关机、断电 30 s 后开机）与**正常 Windows Restart**。两次都要看日志里的 `CONFIRM: 10s armed countdown elapsed - PROCEED`、`TX: fwsec ok`、`SELECTOR RESULT`、`POST-FLR`、`HANDOFF-OUT`、`StartImage`，不能只看“Windows 起来了”。

## 6. 验收清单

- EFI：`WPR2 verified`、`booter fired`、`SELECTOR RESULT`、`POST-FLR verified`（20 系/Turing 默认跳过 FLR，无此行；仅 `\tx-force-flr.txt` 控制臂会出现且不保证解锁存活）、`CANARY intact`、`NATIVE-GOP complete`、`POST-GOP` 全值、`HANDOFF-OUT` 三布尔真、`StartImage`。
- 内存图：记录总描述符数与最大块；#146 的 1024 条池是硬线，>950 的 WARNING 要读；Gigabyte B550 继续走 Boot Override，不要把 F12 当等价路径。
- 性能：同脚本、同驱动、同功耗墙；FP32 严格对照应基本持平；跨 boot 基线要如实标注。
- 安全：SB/BitLocker 状态、恢复密钥、备份、U 盘、Windows 直接启动路径都在手边。

## 7. #334 的实测数字（worked example）

| SSD 阶段 | 入口 | 描述符 / 最大块 | 结果 |
|---|---|---:|---|
| 1 read-only | Boot Override | 352 / 2670 MiB | 采样 + Windows 正常 |
| 2 agitate-only | Boot Override | 439 / 2423 MiB | 全手术零 BAR0 写 + Windows 正常 |
| 3 手工 TX | Boot Override | 361 / 2423 MiB | 选择器/canary 交棒完好 + Windows 正常 |
| 4 自动冷启 | 内部分区 + 10 s | 324 / 2712 MiB | 自动 TX + Windows 正常 |
| 5 正常 Restart | 内部分区 + 10 s | 324 / 2712 MiB | 自动 TX + Windows 正常 |

性能（8192² GEMM，PyTorch 2.14.1+cu130，10 预热 + 100 迭代，3 组中位；锁定基线 12-11，解锁值 12-12）：

| 模式 | 锁定 | 手工 SSD TX | 自动冷启 | 自动 vs 锁定 |
|---|---:|---:|---:|---:|
| FP16 TFLOPS | 62.41 | 86.95 | 86.94 | +39.3% |
| BF16 TFLOPS | 62.97 | 90.14 | 90.45 | +43.6% |
| TF32 TFLOPS | 31.10 | 45.75 | 45.58 | +46.6% |
| FP32 strict TFLOPS | 20.39 | 20.56 | 20.52 | +0.6%（对照） |

自动冷启从 loader 启动到 `StartImage` 约 **13.2 s**（含 10 s 倒计时），不是桌面总启动时间。`StartImage` 之后驱动 621.47 正常、problem code 0；未做系统内寄存器读回，性能仍是应用层证据。

## 8. 边界

- 单机、单卡、单 BIOS；内部 FAT32 是否被固件枚举因厂商/型号而异，不是通用保证。
- 常驻 BootOrder + 自动重放是报告者自选形态，**偏离项目“无常驻引导项”纪律**；按记录收录，非官方推荐。
- 未测 S3/S4、正常关机 + Fast Startup resume、长稳、改序后的 Ubuntu 启动、带外恢复。
- 正常 Restart 成功只证明“Restart 会重放”，不证明“重启后不重放也能保留”，也不回答 Fast Startup/S3/S4 的丢锁问题。
- 没有 `ssdiag` / 内核驱动寄存器读回；性能是 A/B，不是 `UNLOCKED` 读回。
- 没有 VBIOS 刷写、没有 Windows ESP 写入、没有 NVIDIA 驱动修改。

## 9. 关联

- [#334](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/334)：原始报告 + 2026-12-12 追补；证据 zip SHA-256 `9d6cc6413571c8d96748a17eac899f73225e86e61ccef59291bfea4c2a419e10`。
- [证据档](evidence/2786-b550-334/README.md)：原始四轮日志与后续追补摘要。
- [#146](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/146) / [handoff-lowmem](handoff-lowmem.md)：1024 条描述符池与引导入口路径。
- [CSM 兼容](csm-compat.md)、[`tx.ini`](tx-ini.md)、[FAQ 安全边界](faq.md#safety)。
