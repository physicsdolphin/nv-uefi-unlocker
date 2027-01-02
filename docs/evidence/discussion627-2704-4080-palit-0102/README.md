# Discussion #627 — Palit RTX 4080（AD103 `10de:2704`）：ssdiag 0.9.14-fix492-522 可运行，`0.9.14` 原版失败（2027-01-01）

来源：[Discussion #627](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/627)（General；报告者 `BrokenHaiku`，2027-01-01T21:58:00Z 提交；0 条评论；原 labels `report`, `ada`, `desktop`，归档时补 `documentation`；正文英文；无附件；归档 2027-01-02）。

## 结论先行

- **报告内容（全文很短）**：`ssdiag-x86_64-windows-0.9.14 failed, the ssdiag-x86_64-windows-0.9.14-fix492-522.exe worked, with a 100% unlock.`；卡为 **Palit NVIDIA GeForce RTX 4080**；使用 self-signed UEFI CERT boot USB-stick，内含 `ssdiag-x86_64-windows-0.9.14-fix492-522.exe` 与 `nv-uefi-unlocker-v2.3.0-rc7`。
- **可记录结论**：这是一条关于 **fix492-522 ssdiag 构建在 Palit RTX 4080 + rc7 引导环境下可运行**的现场确认（原版 0.9.14 在其环境失败，fix 版工作），与 fix 构建的发布目标一致；但“100% unlock”只有一句自述，没有截图、`ssdiag` 输出、`loader.log`、PCI ID/SUBSYS/VBIOS、loader 资产版本或性能数据，无法独立验证解锁域、canary、SM 数量或“100%”指代范围。
- **归档定位**：低证据级纯分享；只作为 fix492-522 的社区确认点保留，不升级为完整 RTX 4080 解锁实证（`2704` 已有更完整的 GPU-Z/ssdiag 样本，如 D#468 等）。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `discussion-627-body.md` | 讨论正文快照（两段纯文本） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 无任何附件/原始输出；无显卡 ID/VBIOS/平台/驱动/Secure Boot 详情；无解锁前后读数。
- “100% unlock”不可核验（是 Tensor/Quadro/SS 全开、还是仅 fix 版工具正常跑完，均未说明）；无性能、长稳、PROM hash。
- 自签 UEFI CERT 启动盘属社区形态，不作官方签名支持承诺。

## 关联

- RTX 4080 `2704` 更完整记录：D#468（GPU-Z 双联图，76→80 SM）、#566（32 GB 魔改 + OVR 76→80 SM + Linux 时序）、#551（Linux 80/80 SM）、#545（应用层 LLM 无可测收益）。
- 文档：`docs/compatibility{,.en}.md` AD103 节、`docs/community-reports{,.en}.md`。
