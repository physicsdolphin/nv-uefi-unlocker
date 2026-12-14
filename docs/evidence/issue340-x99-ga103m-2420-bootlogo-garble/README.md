# Issue #340 — X99 + RTX 3080 Ti 魔改卡（GA103M `2420`）：确认后 logo 阶段花屏（固件自绘 artifact，功能无损）

来源：[issue #340](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/340)（2026-12-14 报，报告者即 [#52](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/52) 的同一人、同一张卡）
归档日期：2026-12-14

## 报告内容

- **症状**：armed 确认（Enter/Space）后，bootmgr/固件 logo 阶段花屏（截图：4 个 640×360 小 logo 平铺转圈），随后 Windows 正常进入。**每次 armed 重启都复现；跳过（不确认）不花屏**。
- **版本对照**：同机首次解锁（v2.1.6-diag.1，[#52](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/52#issuecomment-6516286091)）时代**不花屏**——当时还没有 native-GOP 重建（v2.1.10 起为默认行为）。
- **系统侧诊断**：未提供（`_No response_`）。

## 身份

| 项 | 值 |
| --- | --- |
| GPU | RTX 3080 Ti 魔改卡（桌面 PCB，GA103M `10de:2420`；日志 `config baseline (vendor=0x10de dev=0x2420 cmd=0x0007 - MEM=true BME=true)`） |
| 平台 | Intel X99/C610（根口 `8086:2f00`/`2f02`/`2f03`，Haswell-E 族；同 [#52](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/52)） |
| 工具 | nv-uefi-unlocker **v2.2.0**（tx build，built 2026-11-30 23:56:33 +08:00），armed `\i_know_what_i_am_doing.txt` 5s 倒计时 |

## 日志判读（562 行，`loader.txt`，全绿）

```text
[  11047ms] FWSEC: reading PROM at 0x300000 … PROM bytes=1048576 signature=0xaa55
[  11212ms] FWSEC: image staged (59648 bytes, frts patched) ; FWSEC: fuse raw=0x3 version=2
[  11537ms] SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[  12011ms] NATIVE-GOP: recovery begin (default console rebuild)
[  12018ms] NATIVE-GOP: shadowed ROM acquired (148992 bytes)
[  12029ms] NATIVE-GOP: GOP driver started … binding Start=SUCCESS
[  12901ms] NATIVE-GOP: verified GOP child Handle(0x733f5498) (3840x2160)
[  13705ms] NATIVE-GOP: console rebound to the native GOP child ; complete (display path verified)
[  13719ms] POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000
            WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
[  13732ms] FINAL: transaction complete, all DMA released, bridge BME restored
[  13764ms] HANDOFF-OUT: … ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[  14217ms] CHAIN-BOOT: [1] Boot0003 -> '\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI' … chaining its choice
[  14250ms] CHAIN-BOUNDARY: StartImage enter
```

（`HANDOFF-OUT` 里 `tu10x:*` 块读回 BADF 属预期——GA10x 卡读独立 Turing 块；本卡判据是 ga/ada 三布尔。）

## 分类与结论

- **机制**：DETACH 静音控制台 → 事务 → native-GOP 重建把本卡原厂 GOP 驱动重新 `StartImage` 并设成原生分辨率（本机 3840×2160）→ 交棒；老固件在"重建后的新显示状态"下画自己的 logo 时按错误的几何/模式 blit——logo 平铺、花屏，或分辨率与重建前不同。
- **功能判据**：`POST-GOP`/`HANDOFF-OUT` 全绿 + Windows 正常进桌面 = 事务无损；花屏只是固件的自定义绘制，Windows 驱动接管后自愈。
- **同类形态**（固件自定义显示行为，均不影响使用）：
  - #340：X99 + GA103M `2420`，armed 每次必现（4× 640×360 平铺 logo），跳过不现；
  - 维护者自有 Z170：GOP 重连后 4 个 640×360 小 logo 并排转圈花屏进系统；
  - 维护者另一台 X99：重连后分辨率变化。
- **处置**：这类属固件自定义显示行为，功能无关、研究价值有限（边际效益小），列入文档观察，**不作为缺陷追修**。介意者可用 `reconnect = off`（暗交棒）绕开重建；abort/readonly 路径不 DETACH，天然不花屏。

## 附件校验

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.txt` | 56323 | `a905a4ec491e14956556abc77196ab540aa0d60c10456172ddff1a3ef88ede2f` |

原始附件：[loader.txt](https://github.com/user-attachments/files/36303523/loader.txt)；截图（4× 640×360 平铺 logo）见 issue 正文。
