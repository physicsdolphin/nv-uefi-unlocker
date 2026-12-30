# Issue #442 — RTX 4090（AD102 `10de:2684`）/ CachyOS Linux initramfs 自动验证：128→130 SM，暖重启与冷启动均 RACE-OK（2026-12-30）

来源：[Issue #442](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/442)（报告者 `TheHubUser4860938`，2026-12-30T08:37:46Z 提交；归档日期 2026-12-30）
无 EFI 日志/原始 journal 附件；本档保存 issue 正文快照和正文附带 CPU-X 截图。

## 结论先行

- **平台**：单张 RTX 4090（AD102 `10de:2684`，显示直连桌面），CachyOS x86-64，内核 `7.4.0-6-cachyos`，NVIDIA open kernel driver `620.85.02`，GSP active；KDE Plasma Wayland。
- **工具路线**：Linux initramfs 的本地 `gpu_unlock` DKMS 原型 `2.0.0ovr1`（实验性 fork；启动时模块自动执行 OVR race，不是本项目 UEFI loader）；`diag-unlock.py 0.9.12`（来自 v2.3.0-rc6 checkout）、NVML、本地 CUDA audit。
- **结果**：修订构建 `15b0221` 在 **暖重启**（attempt 2）和 **断电冷启动**（attempt 3）均 `RACE-OK`，NVML **16,640 cores**、拓扑 **65/72 TPC = 130/144 SM**，两次均直接进入 Plasma Wayland 且无需手动 reload；较早构建 `4b0d81f` 在 preflight 阶段 abort、零 OVR 写入（16,384 cores）。六次只读 observer boot 被报告者排除。
- **仅一个 GPC 变化**：参考态 64/72 TPC = 128 SM；成功态 `GPC0.TPC0` 从 `[REC]` 变 `[ON]`，其余 11 个 GPC 行完全一致，增加 1 TPC / 2 SM。
- **CUDA 验证（暖重启）**：本地 CUDA audit 每 pass 524,288 samples，记录到 **130 个不同 SM ID**，每 SM 3,968–4,096 个正确样本；三 pass 均 `errors=0 moved=0 distinct_SM_IDs=130`；NVML `16640`。冷启动未保留独立 CUDA 执行日志（仅有 NVML 与拓扑扫描）。
- **CPU-X 截图**（正文附带，已归档）：CPU-X 5.4.1 Graphics 页显示 AD102 [GeForce RTX 4090]、**130 SM**、Device ID `0x10DE:0x2684`、驱动 `620.85.02`、VBIOS `95.02.18.80.83`、PCIe Gen4×16、ReBAR Enabled、Vulkan RT Enabled、24,564 MiB、Vulkan 1.4.357 / OpenCL 3.0 CUDA。
- **日志**：保留的 3 次尝试 kernel journal 无 NVIDIA Xid 或 kernel panic；模块日志为 `gpu_unlock: ovr-race RESULT=RACE-OK`，随后 `Initialized nvidia-drm` / `Adding new display...` / `Starting Wayland user session` / `Started KDE Plasma Workspace.`。

## 判读与限制

1. **Linux 路线、非 EFI**：本单验证的是 initramfs 内 `gpu_unlock` DKMS 原型的自动启动与 OVR race，不能当作本项目 UEFI rc6 产物的验证；`RACE-OK` 是模块自报，硬件状态由独立拓扑扫描/NVML/CUDA audit 旁证。
2. **构建差异**：attempt 1 用 `4b0d81f`，attempts 2/3 用 `15b0221`；报告者注明 fork 的 `ovr_watch=2` 默认是在 `e610c3a` 之后才改的，本次测试构建本身已启用硬件写。
3. **未验证**：吞吐/应用 benchmark；挂起/恢复；后续 driver reload；内核更新；长期稳定性；冷启动未保留独立 CUDA 执行日志；无原始 journal 文件（只有节选）。
4. **CPU-X 截图**：仅作拓扑/身份旁证；纯文本读回（diag-unlock / NVML / CUDA）仍是主证据。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| [`issue-442-body.md`](issue-442-body.md) | issue 正文快照（含 journal 节选与三次尝试表） | 4,560 | `40c2ba2e74ce99e93e68dec237b25528dab505c5d87f9768dbc8444d1e364673` |
| [`attached-image.png`](attached-image.png) | 正文附带 CPU-X 5.4.1 截图（469×548） | 49,991 | `c5814eac68f252c1d227e5bb50504f3f80b41687d7bc95722b1b6a33eb8a852d` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

引用链接（仓库内）：[#237 评论 8210253634](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-8210253634)（手动 reload 与 130 SM CUDA 输出）、[#237 评论 8214462737](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-8214462737)（暖重启/冷启动 boot 表）。

## 关联

- 同卡型 Linux/Windows OVR：#237（4090 AD102 OVR 主贴）、#370（4090 48GB）、#367（3×4090 MMA）、#391（AD106 Linux OVR）
- 项目 UEFI 路线对照：本单的 Linux initramfs 路线与 `rc6` UEFI 成功点（#417 等）为两条独立路径
- 维护者回复：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/442#issuecomment-8215984197>
