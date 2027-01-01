# Issue #509 — ASUS RTX 3060 Ti GDDR6X（GA104 `10de:24c9`）：v2.2.1 Secure Boot ON 解锁，Tensor FP16 +72.7% / BF16 +71.1% / TF32 +76.4%（2026-12-31）

来源：[Issue #509](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/509)（报告者 `regitfez`，2026-12-31T13:07:05Z 提交；labels `documentation`/`report`/`ampere`/`desktop`；归档 2027-01-01，2 条无关求助评论）

## 结论先行

- **v2.2.1 解锁成功 + Tensor 性能 A/B**：ASUS DUAL-RTX3060TI-O8GD6X（GA104 `10DE:24C9`，SUBSYS `1043:88AE`，8 GB GDDR6X）在 MSI MAG B550M Bazooka + Ryzen 5 5600X + 32GB DDR4-3200、Win11 26H2 `26300.10251` + NVIDIA 621.47、Secure Boot ON（通过 BIOS Key Management 登记 EFI 镜像）下，用官方 **v2.2.1** + `make-usbroot.ps1 -Family 30` 生成 GA102-family 资产，UEFI U 盘 MSI F11 一次性启动、手动确认成功。
- **EFI 证据**：`FWSEC: WPR2 verified`、`Booter: payload execution verified`、`SS0=0x88888888`、`SS1=0x8`、`FEAT_PLM=0xffffffff`、`FEAT_READOUT_1=0`、FLR 完成且 selectors 存活、POST-GOP 解锁完整、`FINAL: transaction complete, all DMA released, bridge BME restored`；进 Windows 后驱动 621.47 正常、无 Code 12/43。
- **性能**（PyTorch 2.14.1+cu126 / CUDA 12.6，`tensor_baseline.py`，8192×8192，原厂时钟/100% 功耗墙，无超频/降压；解锁前后同 boot 运行）：前态单次 FP16(FP32 acc) 37.42 / BF16 37.09 / TF32 18.45 / FP32 12.87 TFLOPS；解锁后 3 次均值 **64.62 / 63.50 / 32.55 / 12.91 TFLOPS** → **+72.7% / +71.1% / +76.4% / +0.3%**（原始 output、`loader.log`、`nvidia-smi.txt` 在 issue 附件中，未镜像）。
- **限制**：**没有做系统内 `ssdiag` 寄存器读回**（唯一读回证据是 EFI 日志）；前态仅 1 次、解锁 3 次；单卡单平台；无长稳/S3/S4/游戏/其他模型；v2.2.1 为旧版本；Secure Boot 的具体签名/密钥登记细节未展开。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `regitfez` / `regi7iger` |
| Issue | [#509](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/509)（2026-12-31T13:07:05Z；labels `documentation`/`report`/`ampere`/`desktop`；2 条无关评论） |
| GPU | ASUS DUAL-RTX3060TI-O8GD6X，GA104 `10DE:24C9`（SUBSYS `1043:88AE`，8 GB GDDR6X） |
| 平台/系统 | AMD Ryzen 5 5600X / MSI MAG B550M Bazooka（MS-7C95）/ 32GB DDR4-3200；Win11 26H2 `26300.10251`；NVIDIA 621.47 (`32.0.16.2147`)；Secure Boot ON（BIOS Key Management 登记 EFI）、UEFI U 盘 F11 一次性启动、手动确认 |
| 工具 | 官方 `v2.2.1` + `make-usbroot.ps1 -Family 30`（GA102-family 资产）；未改 VBIOS/超频/降压；`loader.log`、`tensorpy.txt`、`nvidia-smi.txt` 附件 |
| 结果 | EFI 全链绿（WPR2 verified、SS0/SS1、FLR 后存活、POST-GOP、FINAL）；FP16 37.42→64.62（+72.7%）、BF16 37.09→63.50（+71.1%）、TF32 18.45→32.55（+76.4%）、FP32 12.87→12.91（+0.3%）；无 in-OS ssdiag |

## 判读与限制

1. **缺少 in-OS 寄存器读回**：只有 EFI 日志和 Python 基准；按“读回是唯一判据”应补 `ssdiag`（0.9.14）在内核侧的 `VERDICT`/SS/PLM/canary 读回，尤其是 Secure Boot ON 下 pmxdrv 是否可加载。
2. **性能 A/B 方法有限**：8192² GEMM、前态 1 次 vs 后态 3 次同 boot、时钟未锁、只给均值；FP32 对照 +0.3% 方向合理，但缺功耗/温度/时钟和统计离散度，不能当严格定量倍数。
3. **Secure Boot**：报告者只说明“BIOS Key Management 登记 EFI 镜像”，未给出签名工具、证书是否自签、是否改 db；归档记录为“可工作路径”，不复刻其密钥步骤。
4. **单卡单次**：无长稳、S3/S4、游戏/应用验证；`24C9` GDDR6X 变体的这次结果不外推到其他 `2489`/`2486` 等 GA104 SKU。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-509-body.md`](issue-509-body.md) | Issue #509 正文快照（UTF-8，LF） | 3,521 | `beffe87b1755534628fd21a32f8d14e141666adbe5ec778d9928c6cf406ccde1` |
| [`issue-509-comments.md`](issue-509-comments.md) | Issue #509 评论快照（2 条，UTF-8，LF） | 674 | `6fdc638640a91b6c0fffd213b78b4a33a7e81ae384439e01564df9f03d3ec808` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/509>
