# Acer PHN16-72（RTX 4060 Laptop，AD107 `28e0`）/ Insyde V1.16：v2.2.1 修复 StartImage 后挂死；EBS-watch 黄/绿行证明交接成功（issue #327）

来源：[issue #327](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/327)，
2026-12-12，报告者 handson66。原始症状：v2.2.0 / v2.1.11 在混合输出
（Automatic Selection）与独显直连（NVIDIA GPU Only）两种模式下均在
`StartImage enter` 之后卡死，无 Kernel-Power 41；独显直连轮伴左侧约 1/3 花屏。

硬件：Acer Predator Helios Neo 16（PHN16-72），主板 RPL EQE_RTX，BIOS
V1.16（2025-01-15），i9-14900HX，RTX 4060 Laptop `10de:28e0`，
VBIOS `95.07.43.00.64`，驱动 610.62（32.0.16.1062），Windows 11 26H2
26300.9974，Secure Boot 关。

**结论：`\usbroot` 回退退役（`164b1f8`）在 v2.2.1 上修复了这台 Insyde 机器的
StartImage 后挂死。两种显示模式均进系统并 `VERDICT [ada]: UNLOCKED`；独显直连
轮的大面积花屏消失。启动阶段残留的黄/绿两行小色块不是花屏，而是 U 盘上仍留着
`\tx-ebs-watch.txt` 时 EBS observer 的 framebuffer 见证行——绿色行正是
`ExitBootServices` 返回成功的标记，因此这组读数反而证明交接完全成功。**

## 复测

- loader：官方 v2.2.1 `BOOTX64.EFI.2.2.1`，SHA-256
  `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976`；
  沿用现有 2.2.0 资产集，只替换 `EFI/BOOT/BOOTX64.EFI`。
- 混合模式：正常进入 Windows 11，不再卡 Acer logo；ssdiag
  `VERDICT [ada]: UNLOCKED (override values live)`；`HANDOFF-OUT`
  `feat_plm=0xffffffff ss0=0x88888888 ss1=0x8 readout1=0x00000000
  canary=intact(0x0164c0de/0x0165cafe)`。
- 独显直连：同样进入 Windows 11、同样 `UNLOCKED`；左侧约 1/3 花屏已消失。
  启动画面只剩黄、绿两行 EBS-watch 色块，进入桌面后消失。

## EBS-watch 黄/绿块判读

两轮日志都记录：

```text
TX-ROOT-DIR: tx-ebs-watch.txt size=0
TX-ROOT-DIR: ebs-watch.log size=265
EBS-WATCH: framebuffer captured 0x4000000000 2560x1600 ... (rows: blue=BEFORE yellow=NOTIFY green=RETURN)
EBS-WATCH: \tx-ebs-watch.txt present - gBS wrapped (ExitBootServices+GetMemoryMap, header CRC recomputed) patch=ok checkpoints=BEFORE+EBS armed
```

`loader/src/ebswatch.rs` 的 framebuffer 见证行是 16 个 8×8 方块：

| 行 | 颜色 | 写入点 | 含义 |
|---:|---|---|---|
| 1 | 蓝 | BeforeEBS notify | 到达 fanout 第一阶段（boot services 仍活） |
| 2 | 黄 | EBS-group notify | 到达扇出中点（内存图已终止，只剩 raw channel） |
| 3 | 绿 | 真实 `ExitBootServices` 返回 success | **boot services 已终止，OS loader 已接手** |

报告者看到黄、绿两行，说明 Windows boot manager 已进入 EBS fanout 并成功完成
`ExitBootServices`；如果交接在 `StartImage` 后挂死，不会出现绿色行（更不会进
桌面）。蓝色行未见与 Insyde 不发 BeforeEBS 组一致（#239 的 ebs-watch A/B 已
记录“蓝（BEFORE）无”），不是异常；黄/绿两行已覆盖 NOTIFY 与 RETURN 两个关键
阶段。色块随圆圈动画出现、进桌面后消失，是 Windows 重画 framebuffer 的正常
结果，不影响使用；它只说明 `\tx-ebs-watch.txt` 还留在盘根。删掉该 marker
（可选一并删 `\ebs-watch.log`）即可不再显示，loader 无需改动。

这也把原始独显直连轮的大面积花屏与 EBS-watch 色块区分开：前者随 v2.2.1 消失，
后者是主动开启的观测器；两者不是同一现象。

## 原始文件

| 文件 | 说明 | 行数 | SHA-256 |
|---|---|---:|---|
| [`loader-v2.2.1-hybrid.log`](loader-v2.2.1-hybrid.log) | 混合模式 loader.log（附件 `loader.log.txt` 原件） | 610 | `8795cb5205d71165e5b6300226f040e31995e7140545057f67153274c497f17f` |
| [`loader-v2.2.1-dgpu.log`](loader-v2.2.1-dgpu.log) | 独显直连 loader.log（附件 `loader.dgpu.log.txt` 原件） | 656 | `809c143cede64468e9572c11dbca79d99c49a2a3786d27684625081eaa5131a5` |
| [`ssdiag-v2.2.1-hybrid.txt`](ssdiag-v2.2.1-hybrid.txt) | 混合模式 ssdiag（附件原件） | 131 | `c0e1e6ae19a1ec359cfb5800a5ae58413b058a6b90b2039a539c87614ace1aa6` |
| [`ssdiag-v2.2.1-dgpu.txt`](ssdiag-v2.2.1-dgpu.txt) | 独显直连 ssdiag（附件原件） | 131 | `ca00457c3eba9a4f2a7772a83e63d3caec0f2a17c68515bef2984896016c418c` |
| [`comment-success-hybrid.md`](comment-success-hybrid.md) | 混合模式成功评论逐字存档（#issuecomment-7650106857） | 10 | `5eda3218cc925395ac43686f88d4a0b39715c7f4f55a744df7ad3b069f25931b` |
| [`comment-success-dgpu.md`](comment-success-dgpu.md) | 独显直连补测评论逐字存档（#issuecomment-7650345286） | 8 | `7eb43e51230a0d9f1a387075242546fca24a5e24bb49a3ec3621d41e5adddacc` |

附件来源：GitHub user-attachments files/36257918（混合 loader）、36258168（独显
loader）、36257874（混合 ssdiag）、36258231（独显 ssdiag）。日志中的关键行：
混合 `loader-v2.2.1-hybrid.log` L2/L7（banner v2.2.1）、L187（marker）、L477
（selector）、L519（HANDOFF-OUT）、L521-524（EBS-WATCH）、L609-610（chain
boundary）；独显 `loader-v2.2.1-dgpu.log` L2/L7、L199、L495、L565、L567-570、
L655-656。ssdiag 两轮 L51-53（`SS0=0x88888888` / `SS1=0x8` / READOUT=0）、
L130（`VERDICT [ada]: UNLOCKED`）。

证据按 [`docs/evidence/** -text`](../../../.gitattributes) 逐字节归档；`SHA256SUMS.txt`
覆盖本目录除自身外的全部文件。本归档不包含任何 NVIDIA 固件或生成的 payload。
