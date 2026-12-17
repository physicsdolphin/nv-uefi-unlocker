# Issue #346 — 双 RTX 3080 10GB（GA102 `2206` + `2216`）同机同 boot EFI 双卡解锁

来源：[issue #346](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/346)（2026-12-17 报）
归档日期：2026-12-17

## 结论先行

- 首个同时包含 `2206` 与 `2216` 两张 GA102 的同机记录：两卡在**同一次 EFI 引导**中都被选中并完成解锁（2 attempted / 0 skipped），随后同一个 Windows 启动同时看到两张卡。
- 证据层级：**EFI 双卡读回 + 系统侧 PyTorch 吞吐一致性**；报告者未做系统内寄存器读回/ssdiag，也未提供锁定态基线、时钟/功耗采样或原始 `loader.log` 附件。

## 平台与身份

| 项 | 值 |
| --- | --- |
| GPU 0 | Desktop GeForce RTX 3080 10GB，GA102 `10de:2206`，BDF `0a:00.0` |
| GPU 1 | Desktop GeForce RTX 3080 10GB，GA102 `10de:2216`，BDF `0b:00.0` |
| 主板 / OS | ASUS ROG Crosshair VIII Hero (Wi-Fi)（X570）；Windows 11 Pro；UEFI，Secure Boot off |
| 驱动 | NVIDIA 616.92 |
| 工具 | 官方 **v2.2.1**（release ZIP 原样未改）；`make-usbroot.ps1 -Family localhost -Out <staging> -Work <inputs> -NoInstallPrompt` |
| 进入方式 | 两卡均映射为 `ga102`；9 个资产文件复制到 FAT32 U 盘并逐文件 SHA-256 校验；默认多卡选择、V67 unlock 模式、无 marker；loader 成功链回 Windows Boot Manager |

## EFI 读回（报告者摘录）

```text
[  21269ms] GPU 0 HANDOFF-OUT
[  32235ms] GPU 1 HANDOFF-OUT
ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff
ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
```

- 报告者注明两卡 HANDOFF-OUT 值相同；2 attempted、0 skipped。
- 两卡均 `ss0/ss1` 解锁、`feat_plm=0xffffffff`、`readout1=0`、三布尔真；报告摘要同时称 canary intact。
- 未附完整 `loader.log`，上述为摘要字段。

## 系统内验证与性能

Windows 同 boot 检测到两张 GPU；每卡分别完成 FP16/BF16 矩阵乘，吞吐与解锁态一致。**无系统内寄存器读回、无 ssdiag**。

PyTorch 2.6.0+cu126，8192×8192 随机矩阵，`torch.mm(a, a, out=b)`；每卡单独测试，先 BF16 后 FP16；每个精度 12 次预热 + 12 次 CUDA event 计时；关闭 FP16 reduced-precision reduction：

| GPU | FP16 TFLOPS | BF16 TFLOPS |
| --- | ---: | ---: |
| GPU 0（`2206`） | 115.00 | 116.52 |
| GPU 1（`2216`） | 110.65 | 111.69 |

## 限制

- 无锁定态基线，不能据此计算加速比；报告者亦未声称倍率。
- 未记录时钟与功耗。
- S3/S4、重启持久性、长期稳定性未测。
- 无完整 `loader.log` 或 ssdiag 附件；固件侧证据仅报告者正文摘录的四行字段。

## 记录意义

- 补齐 `2206` + `2216` 异构双 GA102 同机场景：两卡均走 `ga102` 家族且在同一次引导内全过，验证了默认多卡路径对不同 device ID 的 GA102 卡同时选择与执行。
- 8192³ FP16/BF16 ~111–117 TFLOPS 与既录解锁态 GA102 数值同带（#323 101–103、#341 106–112、D#227 111–114），作为系统侧一致性旁证；缺少锁定基线与 ssdiag，不替代寄存器读回判据。
