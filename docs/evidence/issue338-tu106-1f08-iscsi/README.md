# Issue #338 — RTX 2060 6 GB（TU106 `1f08`）iSCSI 网络无盘引导

来源：[issue #338](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/338)（2026-12-12 报；2026-12-17 报告者补充部署细节与本地盘复验）
原始证据：[Gist 472bbe118370adaf1c2494e77ef846b6](https://gist.github.com/YangZhengCQ/472bbe118370adaf1c2494e77ef846b6)
归档日期：2026-12-13

## 为什么单独立档

- **`1f08` 首个 EFI 全链 + 系统内读回双绿**。TU106 矩阵此前 ✅ 只有 `1f07`/`1f06`/`1f03`/`1f14`；此前仓内同 ID 记录是 B550M AORUS ELITE 上的 v2.1.11 交棒失败（事务与 POST-GOP 选择器均过，Windows 报 `0xc000009a`，见 `docs/evidence/issue146-b550-lowmem/reopen-2026-11/ivan/handoff-diagnostic.md`）。该旧案属 [issue #146](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/146) 的 winload 1024 条描述符池/引导入口路径族，**issue 已于 2026-11-19 关闭为 resolved**（[closure](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/146#issuecomment-7019453117)）；但该 `1f08` 本机在 rc3 之后没有回帖确认（报告者仅于 11-11 报障，[comment](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/146#issuecomment-6798536260)），故按“机制已解决、单机未复测”记录。
- **本项目记录中的首个 iSCSI 网络无盘引导成功案例**。loader 从 PXE/iSCSI 的 FAT32 镜像启动，事务完成后链回内建 SATA SSD 上的 Windows Boot Manager；OS 本身是本地盘，只有 loader/资产来自网络。
- 官方 v2.2.1 TX 构建 + ssdiag 0.8.24；loader.log、两轮 ssdiag、两轮基准齐全。

## 平台与进入方式

| 项 | 值 |
| --- | --- |
| 机器 | Acer Nitro N50-600（DCH），Intel B360，Core i5-9400，16 GB DDR4-2133 |
| BIOS | R01-D1（2020-04-08）；CSM off、Secure Boot off |
| OS | Windows 11 IoT Enterprise LTSC 2024，26100.1742 |
| 驱动 | NVIDIA Studio 617.42；GSP 模式（`EnableGpuFirmware=1`），GSP 固件 615.78.05 |
| GPU | RTX 2060 6 GB，TU106 `10de:1f08` Rev. A，SUBSYS `20007377`，VBIOS `90.06.3f.00.2a`，`PMC_BOOT_0=0x166000a1` |
| 进入 | `make-usbroot.sh --family tu10x --utils-source arch --proven-blob <local blob>` 制 FAT32 iSCSI 磁盘镜像；BIOS F12 → IPv4 PXE → iPXE iSCSI；loader 手工按 Space 确认（无 armed marker）；链回内建 SATA SSD |
| 固件引导项 | loader 自身 `Boot0003`（`UEFI: PXE IPv4 Realtek PCIe GBE Family Controller`）；chain target `Boot0000`（internal SATA Windows Boot Manager） |

## EFI 读回（loader.log，542 行）

- 入口：`CONFIRM: no armed marker - Space/Enter/30s confirm semantics` → `Space pressed, proceeding`。
- 冷态：`SAMPLE WPR2_LO 0x1fa824 = 0x1ffffe00`、`WPR2_HI=0`；`TU10x FEAT_PLM 0x409650 = 0xffffff8f`、`SS0=0x42000040`、`SS1=0x5`、`READOUT=0x00400080`。
- booter：`BOOTER-DIRECT: fire meta dev=0x10001f000`、`mailbox0=0x0`、`POST-BOOT: FEAT_PLM=0xffffffff`；shape B（载荷未写选择器）→ loader 写 `SS0=0x88888888`、`SS1=0x8`。
- 收尾：`TX: stock signature restored`；`TX-tu10x: FLR skipped (Turing FEAT PLM does not survive FLR...)`；`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`。
- 显示：`NATIVE-GOP: verified GOP child (1366x768)`、`complete (display path verified)`、`GOP-ORDER` 仅一个目标句柄。
- 交棒：`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`；`HANDOFF-OUT ... tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true`；`FINAL: transaction complete, all DMA released, bridge BME restored`。
- 链载：`CHAIN-BOOT: firmware resolve: 3 entries, self=Boot0003` → `[0] Boot0000 ... bootmgfw.efi`；`CHAIN-BOUNDARY: StartImage enter`。

## 系统内读回（ssdiag 0.8.24）

- 解锁态（同一次 iSCSI 引导）：`VERDICT [turing]: UNLOCKED (override values live)`；`PLM 0x409650=0xffffffff (OPEN)`、`SS0=0x88888888`、`SS1=0x8`、`READOUT=0x00000000 [full speed]`；`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`。
- 锁态基线（另一次引导）：`VERDICT [turing]: NOT_UNLOCKED`；canary `0x00000000/0x00000000 -> cleared`、SS 为 stock 形态。
- 平台行：`core isolation (HVCI) = ON`、`vulnerable-driver blocklist = ON`、`Secure Boot = OFF`（只照录，不作为解锁归因）。

## 性能（torch 2.14.1+cu126，4096²，3 预热 + 400 次，中位同步墙钟）

| 精度 | locked ms → unlocked ms | locked TFLOPS → unlocked | 变化 | SM MHz | 功耗 W |
| --- | ---: | ---: | ---: | ---: | ---: |
| FP16 | 5.19 → 3.45 | 26.47 → 39.79 | **+50.3%** | 1890 → 1605 | 158 → 143 |
| BF16 | 37.78 → 38.09 | 3.64 → 3.61 | −0.8% | 1830 → 1815 | 159 → 159 |
| TF32 | 21.75 → 21.86 | 6.32 → 6.29 | −0.5% | 1740 → 1725 | 159 → 159 |
| FP32 | 21.76 → 22.04 | 6.32 → 6.24 | −1.3% | 1740 → 1725 | 158 → 158 |

所有数值检查通过。

**读法**

- FP16 按钟归一：`(39.79/1605)/(26.47/1890) ≈ 1.77×`。方向与解除 FP16×FP32-累加半速钳一致；同工作量在更低时钟完成，采样功耗反降，属"拆限速器 ≠ 超频"指纹。单次采样下不能把 1.77× 直接等同于完整 2×。
- BF16/TF32 平不是解锁失败：Turing（sm_75）张量核只有 FP16/INT8/INT4 原生路径，BF16/TF32 张量运算要到 sm_80/Ampere；PyTorch 在 TU106 上走 FP32 CUDA 核/软件路径，故不受 FEAT SS 钳制。FP32 对照平（6.32→6.24，时钟不变）同时排除时钟/热伪影。
- 报告者自注：单次前后对、跨引导基线，**不建立同钟增益**；S3/S4、跨引导持久性、应用层收益未测。

## iSCSI 形态的边界

- loader 与资产从 iSCSI FAT32 镜像加载；事务段不依赖启动盘 I/O（GPU 侧为 BAR0 MMIO + PCI config/DMA），网络盘延迟只影响加载/日志时延，不参与事务。
- `loader.log` 写在启动卷上：要保留日志，iSCSI 镜像必须可写；共享同一可写镜像会造成日志/状态串写，建议按主机独占。
- 本次 Windows 在内建 SATA SSD 上，`Boot0003` → `Boot0000` 的链载跨了 iSCSI/本地两种介质；若固件 BootOrder 有歧义，用 `chain-target.txt` 钉死本地 ESP。
- 没有 armed marker，靠手工 Space 确认；无人值守形态需自行评估 marker 风险。

## iSCSI 部署细节与本地复验（2026-12-17 补充）

报告者在 issue 最新回复（[补充评论](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/338#issuecomment-7798825499)）中给出完整部署参数，并在同一台机器上用本地 FAT32 分区复验：

- **目标服务器**：Ubuntu 26.04，Linux SCSI Target Framework（`tgt` / `tgtd`）。
- **磁盘镜像**：128 MiB file-backed，MBR 分区表，单一个可引导 FAT32 分区，卷标 `NVUNLOCK`。
- **LUN 共享**：LUN 1 可写，本次仅供该 Acer 使用；target 允许全部 initiator（`initiator-address ALL`），单机独占靠约定而非访问控制——多机部署应改为按主机独占镜像或配置 initiator ACL。
- **引导方式**：UEFI iPXE，`sanboot --no-describe`。
- loader 成功把 `loader.log` 写入该 FAT32 镜像；Windows 全程留在内建 SATA SSD。
- **本地盘复验**：同一台机器另用本地 128 MiB FAT32 分区复跑，解锁成功，FP16 吞吐 `26.54→39.64 TFLOPS`（**+49.4%**，相同测量条件）；与 iSCSI 轮 `26.47→39.79 TFLOPS`（+50.3%）同量级，说明启动介质（网络盘 / 本地 FAT32）不影响解锁状态与张量增益。

## Gist 文件校验

原始文件未镜像入仓；下表便于重新抓取后逐字节核对。

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.log` | 56523 | `77bb10e28336501311fd9480a1dc5f92dfba9bd51bf5e168f77a6204262f8156` |
| `ssdiag-locked.txt` | 45202 | `17bba78bd03516da3263b2cbbdb28b25a65607e8f5dfa9164fef9499a10ebdd6` |
| `ssdiag-unlocked.txt` | 45816 | `de171d99f127a0ef1eee0cf04015cef9cb4a4d5ef7b25801d3267bd4369bf8b2` |
| `bench-locked.txt` | 583 | `a371d52fbc59f4bf9ff63b2c2ca19dd8136066ee4c011c3ca93ea1659275fbc1` |
| `bench-unlocked.txt` | 587 | `071d2d94e71d9faa4d25e03802e75d6016dbe6280c30ffd0f59345159ff32ee1` |
