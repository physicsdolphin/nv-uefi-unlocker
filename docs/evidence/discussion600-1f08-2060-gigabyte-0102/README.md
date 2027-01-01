# Discussion #600 — Gigabyte RTX 2060 6GB（TU106-A1 `10de:1f08`）：全开 2304 CUDA / 36 SM（2027-01-02）

来源：[Discussion #600](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/600)（报告者 `rochabrunocamargo-gif`，2027-01-01T18:44:29Z 提交，2027-01-02 02:44 +08；Show and tell；0 条评论；归档时补 labels `documentation`, `report`, `desktop`, `TU10X`）。正文附 GPU-Z 2.72.0 截图一张。

## 结论先行

- **卡与平台**：Gigabyte GeForce RTX 2060 6GB，TU106-A1，`10DE:1F08`，SUBSYS `1458:402B`，VBIOS `90.06.69.00.3F`，GDDR6 Hynix；CPU AMD Ryzen 5 4600G；主板 B450M-DA（BIOS `5.17`），16 GB DDR4-3200；Windows 11 26H2 + NVIDIA 621.47。
- **结果**：stock 1920 CUDA → 解锁 **2304 CUDA**；SM 30 → 36（+20%），达到 TU106 满血 shader 数；报告称 GPU 正常工作并报告全部 2304 CUDA 核心；长期稳定性与性能测试尚未进行（"pending"）。
- **GPU-Z 2.72.0 截图**：`NVIDIA GeForce RTX 2060`，GPU `TU106` Rev `A1`，VBIOS `90.06.69.00.3F`，Subvendor `Gigabyte`，Device ID `10DE 1F08 - 1458 402B`，**Shaders 2304 Unified**，ROPs/TMUs `48 / 144`，Memory `6009 MB GDDR6 Hynix` 192-bit，Driver `32.0.16.2147 (NVIDIA 621.47) / Win11 64`，Resizable BAR Disabled。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `discussion-600-body.md` | — | 讨论正文全文（英文，含内嵌截图链接） |
| `gpuz-rtx2060-2304.png` | 38,563 | GPU-Z 2.72.0 截图（2304 Unified / 48×144 / 621.47） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始截图：[98af8520…6b95](https://github.com/user-attachments/assets/98af8520-056e-4bcf-b79c-3f8d16206b95)。

## 限制条件

- **仅 GPU-Z 截图**：无 `loader.log`、`ssdiag` 读回、`tx.ini`/marker、EFI 版本或 payload hash 记录；无法独立确认解锁链路、Tensor/Quadro 状态、canary 或持久性。
- 报告者明确长期稳定性与性能测试仍待完成；无 A/B 性能数据。
- `1f08` 已有多次完整记录（#338/#349/#516 等），该讨论只是另一独立样本，不改变设备状态。

## 关联

- 同 ID `1f08`：#338（首例 Acer Nitro N50-600/B360，完整 EFI + 同 boot ssdiag UNLOCKED）、#349（EVGA + rc3 ReBAR 8192 MiB）、#516（rc6 5 min GEMM 411 次逐位 0 错）、#523（仅 Quadro/SS 未配 tpc_unlock，30 SM 不变）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU106 节；社区报告：`docs/community-reports{,.en}.md`。
