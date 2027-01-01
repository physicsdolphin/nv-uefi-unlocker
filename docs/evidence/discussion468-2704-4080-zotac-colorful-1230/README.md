# Discussion #468 — Zotac RTX 4080 Trinity OC（AD103 `10de:2704`）+ Colorful VBIOS：76→80 SM / 9,728→10,240 CUDA（2026-12-30）

来源：[Discussion #468](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/468)（报告者 `trocolman-true`，2026-12-30T18:03:45Z 提交，Show and tell 分类；归档 2026-12-31，0 评论）

## 结论先行

- **报告配置**：Zotac RTX 4080 Trinity OC，定制水冷，**跨刷 Colorful VBIOS `95.03.1E.00.4E`**，Colorful VBIOS 最大功耗上限 470 W；Windows 11。
- **报告结果**：使用 `nv-uefi-unlocker` 解锁后，**CUDA 核心 9,728→10,240，SM 76→80，TMU 304→320，ROP 112 不变**。GPU-Z 在 Windows 11 中检测到增加的核心；报告者称重启后解锁按预期丢失（易失）。
- **截图核对**（GPU-Z 2.72.0 左右双联图）：两侧均为 NVIDIA GeForce RTX 4080、GPU `AD103` A1、5 nm、379 mm²、45,900M、BIOS `95.03.1E.00.4E`、Subvendor `Colorful`、Device ID `10DE 2704 - 7377 1301`、驱动 `32.0.16.2147 (NVIDIA 621.47) DCH / Win11 64`（Driver Date 2026-11-28，WHQL）、Resizable BAR Enabled。
  - **左（解锁前）**：ROPs/TMUs `112 / 304`，Shaders `9728 Unified`，Texture Fillrate `802.6 GTexel/s`，Pixel Fillrate `295.7 GPixel/s`。
  - **右（解锁后）**：ROPs/TMUs `112 / 320`，Shaders `10240 Unified`，Texture Fillrate `844.8 GTexel/s`，Pixel Fillrate `295.7 GPixel/s`。
  - 两侧显存保持 `16384 MB GDDR6X`（Micron）、256-bit、`716.8 GB/s`；GPU/Mem/Boost 时钟显示 `2205 / 1400 / 2640 MHz`，PCIe x16 4.0 @ x16 4.0。
- **报告者备注**：该卡使用其他厂商（Colorful）的 VBIOS 仍可解锁；感谢项目工作。

## 判读与限制

1. **这是单卡 GPU-Z 双联图的用户报告**：正文只有 710 字符，加一张左右对比截图；没有 `loader.log`、`ssdiag` 寄存器矩阵、`tx.ini`、loader 版本/载荷哈希、EFI 阶段读回，无法区分本次走的是标准 Ada 解锁还是 OVR race/TPC 回收路径，也无法核对 `FEAT`/SS/Tensor 状态。
2. **增量口径**：76→80 SM（+4 SM / +5.26%）、CUDA 9,728→10,240（+512 / +5.26%）、TMU 304→320（+16 / +5.26%），ROP 不变；与 AD103 满 die 80 SM / 320 TMU 一致，GPU-Z 的 Unified Shader 与 TMU 同步增加支持“额外 SM/TPC 已被驱动枚举”这一观察，但**没有 CUDA 应用验证、数值正确性、长稳、S3/S4 或性能 A/B**。
3. **跨厂商 VBIOS**：报告者观察“Colorful VBIOS + Zotac 卡仍成功”。这只说明同一 AD103 die / 同 `10de:2704` 上的跨厂商 VBIOS 未阻断本次解锁；不等于跨 die/跨代移植，也没有 VBIOS 修改前后的版本对照证据。功耗上限 470 W 来自 Colorful VBIOS，截图未给出实际满载功耗/温度/频率，不能据此判断性能倍率。
4. **“重启后丢失”**：符合项目的易失解锁模型；没有记录是普通重启、冷启动还是断电，也没有同 boot `ssdiag` 复读；不作为持久化证据。
5. **无平台细节**：未提供 CPU/主板/BIOS/Windows build（截图显示 Win11 64）、Secure Boot/HVCI/RTD3、ReBAR 状态（截图显示 Enabled）或确认门/启动介质；单卡单次。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `trocolman-true` |
| 讨论 | [#468](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/468)（Show and tell；0 评论） |
| GPU | Zotac RTX 4080 Trinity OC（报告者自述）；GPU-Z：NVIDIA GeForce RTX 4080，AD103 A1，`10de:2704`，SUBSYS `7377:1301`（Colorful），VBIOS `95.03.1E.00.4E` |
| 修改 | 定制水冷；跨刷 Colorful VBIOS（470 W 上限） |
| 系统/驱动 | Windows 11；NVIDIA 621.47（`32.0.16.2147` DCH）；ReBAR Enabled；GPU-Z 2.72.0 |
| 结果 | 76→80 SM；9,728→10,240 CUDA；304→320 TMU；112 ROP 不变；重启后回锁 |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`discussion-468-body.md`](discussion-468-body.md) | 讨论正文原始快照（GraphQL `body`，保留 CRLF） | 717 | `790d6c8624695e80f086147c5aac036bb1c0652e14f5001313c1610a884eb724` |
| [`gpuz-before-after.jpg`](gpuz-before-after.jpg) | GPU-Z 2.72.0 左右对比图（附件实际为 JPEG；左 9728/304，右 10240/320） | 221,703 | `6430fb708c321d1ae152361ff7a49cbe0874c0f4e68601b44bf316fcd288df61` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始附件链接：[Antes y después](https://github.com/user-attachments/assets/85652363-0b76-4398-8d71-f61b5e7768cb)（服务端返回 JPEG）。

## 关联

- AD103 `2704` 既有实机点：ASUS RTX 4080 双 plain RECONF OVR 回收至 40/40 TPC = 80/80 SM（D#358 评论 20839364 / 20841222）与 Debian Secure Boot 双屏记录（#407）；本讨论新增 **Zotac 卡跨刷 Colorful VBIOS** 的 80 SM GPU-Z 观察点。
- 兼容性矩阵：`docs/compatibility{,.en}.md` 的 AD103 条目。
