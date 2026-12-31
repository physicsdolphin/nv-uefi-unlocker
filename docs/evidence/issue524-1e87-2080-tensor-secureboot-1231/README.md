# Issue #524 — RTX 2080（TU104 `10de:1e87`）/ ASUS B850-G：Secure Boot ON（自签 db 证书）下 Tensor 解锁，FP16 70.1 TFLOPS，PCIe Gen3 x16 保持（2026-12-31）

来源：[Issue #524](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/524)（报告者 `napfkuchen1`，2026-12-31T17:11:26Z 提交；labels `documentation`/`report`/`TU10X`/`desktop`；归档 2027-01-01，0 条评论）

## 结论先行

- **Secure Boot ON + 自签 db 证书的 v2.2.1 Tensor 解锁成功**：RTX 2080 8 GB（TU104 `10de:1e87`，SUBSYS `1E8710DE`，BDF `01:00.0`，VBIOS `90.04.0b.00.95`）在 Ryzen 7 9800X3D / ASUS ROG STRIX B850-G GAMING WIFI（BIOS 1670）/ Win11 25H2 `26200.5761` / NVIDIA 621.01（GSP mode）/ ReBAR 8192 MiB / **Secure Boot ON**（per-machine self-signed cert，`.cer` 加入 db；无 BitLocker）下，用官方 **v2.2.1** + `make-usbroot.ps1 -Family 20`（tu10x four-PLM all-gates，unarmed，BADGE 资产）完成。
- **EFI 链**：用 `signtool` 给 U 盘 `EFI\BOOT\BOOTX64.EFI` 签名并登记 db；Secure Boot 保持 ON 启动 U 盘、按确认键、链回 Windows；**未捕获 `loader.log`**（正文说明 in-OS 读回不是 EFI 日志替代）。
- **系统内读回（`ssdiag 0.8.24` elevated，pmxdrv 在 SB ON 下成功加载）**：PLM `0x409650` `0xffffff8f→0xffffffff`；SS0 `0x409664` `0x20000000→0x88888888`；SS1 `0x40966c` `0x00000006→0x00000008`；READOUT `0x409668` `0x00400080→0x00000000`；CANARY `0x0/0x0 → 0x0164c0de/0x0165cafe`；`VERDICT UNLOCKED`；PCIe **Gen3 x16**；无 Code 43/TDR。
- **性能**：同 boot PyTorch 2.6.0+cu124，8192² GEMM 50 iters CUDA-event 中位：FP16/FP32 acc **70.1 TFLOPS**（该卡 clamped 上限约 42，84.8 peak / 2）；FP16/FP16 acc 68.9 TFLOPS；BF16 6.1 TFLOPS（Turing SM75 无 BF16 tensor cores，排除）。无锁定态实测基线（约一半为推导）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `napfkuchen1` |
| Issue | [#524](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/524)（2026-12-31T17:11:26Z；labels `documentation`/`report`/`TU10X`/`desktop`；0 评论） |
| GPU | GeForce RTX 2080 8 GB，TU104 `10de:1e87`（SUBSYS `1E8710DE`，BDF `01:00.0`，VBIOS `90.04.0b.00.95`，REV A1） |
| 平台/系统 | Ryzen 7 9800X3D / ASUS ROG STRIX B850-G GAMING WIFI（BIOS 1670，2026-04-23）；Win11 25H2 `26200.5761`；NVIDIA 621.01（`32.0.16.2101`，GSP mode）；ReBAR 8192 MiB；**Secure Boot ON**（per-machine 自签 db 证书，无 BitLocker）；UEFI/CSM off |
| 工具 | 官方 `v2.2.1` + `make-usbroot.ps1 -Family 20`（tu10x four-PLM all-gates，unarmed，BADGE）；`signtool` 签名 BOOTX64.EFI + db 登记；`ssdiag 0.8.24` elevated（pmxdrv 成功加载）；无 `loader.log` 捕获 |
| 结果 | SS/PLM/READOUT 全部切到解锁值、canary intact、`UNLOCKED`、PCIe Gen3 x16、无 Code 43/TDR；FP16/FP32acc 70.1 TFLOPS（clamped 上限约 42），FP16/FP16acc 68.9；BF16 6.1 排除 |

## 判读与限制

1. **Secure Boot ON 可工作路径**：本报告是“自签 db 证书 + signed BOOTX64.EFI”在 SB ON 下成功，且 `pmxdrv` 也能加载；未清空原厂密钥，未启用 BitLocker，具体证书/签名步骤未在正文展开，不能视为所有主板通用配方。
2. **无 `loader.log`**：EFI 阶段只说明启动/交棒成功，寄存器证据全部来自 in-OS `ssdiag`；没有 EFI 日志、没有锁定态实测基线（锁定 FP16 ≈ 一半是推导），没有多轮 A/B。
3. **性能范围**：仅 8192² FP16/BF16 GEMM 单轮（50 iters 中位）；BF16 非 tensor 路径不能作证；无长稳、游戏/应用、功耗/温度、S3/S4。
4. **与 #518 的区别**：#524 用 v2.2.1 且 ReBAR 在 BIOS 预先设置，**没有执行 ReBAR 事务**，因此 PCIe Gen3 x16 保持不能反驳 #518 的 rc7 ReBAR x16→x8 问题；两者条件不同（正文明确说明）。附件 `ssdiag-NACHHER-scrubbed.txt` 在 issue 中未镜像。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-524-body.md`](issue-524-body.md) | Issue #524 正文快照（UTF-8，LF） | 52,296 | `e6f4cf58eb8adb7326944bb3395f4447ddbefd5e6add42fc31082e3406376a43` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/524>
