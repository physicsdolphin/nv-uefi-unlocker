# v2.2.1 —— 紧急修复：Insyde 交接挂死族（`\usbroot` 回退）与 GA107 GSP 复位 EIO

**本版是 v2.2.0（2026-12-01，`cf5f5c2`）之后的补丁版**，只承载两项已在 main 完成的 loader 修复，外加 2.2.0 之后已有的 marker/诊断门控增量；**无固件格式、资产格式或默认写路径变更**。两项修复的代码提交分别是 `164b1f8`（退役 issue-#139 `\usbroot` 子目录回退）与 `c560b5e`（DMACTL scrub 轮询移到 BCR→Falcon 切换之后，issue #329）。

资产：`BOOTX64.EFI.2.2.1`（TX 事务版）、`BOOTX64.EFI.readonly.2.2.1`（只读负控版）、`nv-uefi-unlocker-v2.2.1.zip`（maker 全家桶，**不含 ssdiag**——杀软误报隔离政策）、`ssdiag-x86_64-windows-0.8.24.exe`、`falcgen-x86_64-windows-0.3.1.exe` + `falcgen-x86_64-linux-0.3.1`、Secure Boot 制证脚本两件。校验和以 `SHA256SUMS.2.2.1` 为准。English full text below the Chinese section.

---

## 一、修复 1：退役 `\usbroot` 子目录回退（Insyde 交接挂死族）

**影响机型**：[#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198) / [#239](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/239) / [#242](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/242) / [#327](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/327) / [D#297](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/297) 等 Insyde 固件笔记本；共同症状是事务读回全绿后，在 OS loader 交接阶段黑屏/冻结。

**根因**：2.1.9→2.1.10 窗口引入的 `\usbroot` 子目录回退（`2ba4d37`）在外层仍持有卷独占 `SimpleFileSystem` 时递归重入读取器；内层第一次独占打开返回 `EFI_ACCESS_DENIED`，但这台 Insyde 固件留下了日志看不见的状态，直到 OS loader 自己做文件系统/协议操作时才咬人。#242 的负控（去掉回退的 arm B）与 clean 构建逐行 diff **只差三条 `\usbroot\... fs open failed ACCESS_DENIED`**，单变量定位干净。

**修复**：`164b1f8` 整体退役该回退——它结构上永远不可能成功（外层独占未释放），现场也没有一块盘通过它成功过。盘上仍带 `\usbroot\` 的形态现在由 `main.rs` 的 family-asset 预检点名（"assets are NOT at this stick's volume root … copy the CONTENTS"），随后跳过该卡，**不在错误位置尝试事务、不写任何寄存器**。

**现场状态**：#242 报告者先用退役后的 main 自建包取得 Linux `VERDICT: UNLOCKED`（PLM/SS0/SS1 全对），同一包的 Windows 侧回锁（ssdiag 自报 `RTD3 policy = absent` + canary cleared，符合 **RTD3 运行时 D3** 特征）；随后用**官方 v2.2.1** 复测，Linux 与 Windows 均 `UNLOCKED`（2026-12-08，issue 已闭环）。两次运行并非受控 A/B（显示模式、冷/热/S4 引导、RTD3 键状态、自建 commit 与资产来源均未固定），因此不把自建包的 Windows 回锁归因于 usbroot 修复或 loader 版本；交接挂死本身已由 v2.2.1 修复。**#327（Acer PHN16-72，AD107 `28e0`，Insyde V1.16）已于 2026-12-12 用官方 v2.2.1 在混合与独显直连两种模式下复测成功**：均进 Windows 11、`VERDICT [ada]: UNLOCKED`、canary intact；独显直连轮的大面积花屏消失。其余 Insyde 机（[D#297](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/297)/[#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198)）待回传复测，但机制同一。

**行动**：2.2.0 用户若属于上述机型，换 `BOOTX64.EFI.2.2.1` 即可；**不再建议停留在 v2.1.5**。Windows 回锁按 FAQ 的 RTD3 两条路处理（Nvidia-only 显示模式 + 正确的显示适配器键下 `EnableRuntimePowerManagement=0`）。

## 二、修复 2：GA107 GSP 复位 EIO（DMACTL 轮询顺序）

**影响机型**：[#329](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/329)，Yeston RTX 3050 6GB（GA107，`10de:2584`），Dell OptiPlex 5060 / Q370 裸机；症状是 `Falcon reset begin: base=0x110000` 后 `poll inaccessible: reg=0x11010c last=0xbadf5620` → `TX: transaction failed: EIO`，事务在选择子写入前中止。

**根因**：2.2.0 携带的 DMACTL scrub 轮询（`6c1d36b` 引入、`8eced5c` 修正偏移）位于 **BCR→Falcon 切换之前**。GA107 复位把 BCR 抹回 `0x110`（RISC-V 选中），RISC-V 选中期间 Falcon PRI 寄存器块读回 `0xbadf5620`；`poll_us` 把任何 badf 读判成硬 EIO（`timeout_is_failure=false` 只影响预算耗尽，不影响 badf），于是 `falcon_reset` 在唯一释放锁定的 BCR 切换执行前中止。SEC2 scrubber 路径同样 EIO 但被调用方容忍；GSP/FWSEC 路径致命。

**为什么 2.1.11 及以前没有这个问题**：v2.1.11 的 `falcon_reset` 没有 DMACTL 轮询，顺序是 复位脉冲 → HWCFG2 bit12 scrub 等待 → 读 hwcfg → BCR 切换/park → chip id；#195（v2.1.10）与 #277（v2.1.12-rc4，2026-11-18）都早于 12-01 的轮询提交。GA102 在同一个 v2.2.0 上不炸（#323 全链绿）——复位后 DMACTL 可读；GA107 是复位后上锁的 die。

**理论确认（发布依据）**：

1. 上游 HAL 表把 GA107 映射到 `kflcnSwitchToFalcon_GA102`（`g_kernel_falcon_nvoc.c`），该函数注释原文 **"Switch the core to FALCON. Releases priv lockdown. Should not be called while in reset. See bug 200586493."**（`kernel_falcon_ga102.c:123-127`）。
2. 内核 `kflcnReset_TU102` 的顺序就是 PreResetWait → ResetHw → WaitForResetToFinish → **SwitchToFalcon** → 写 FALCON_RM（`kernel_falcon_tu102.c:174-192`）；GA102 的 scrub 等待只读 HWCFG2（`kernel_falcon_ga102.c:254-269`），DMACTL 轮询是 Turing 专属附加件。
3. v2.1.11 自己的 `falcon_dma_unblock` 就在 `falcon_reset` 之后写并读回 `base+0x10c`；#277 的 GA107 在同一代码上全链成功——**切换后 DMACTL 可读，已经由 2.1.11 在 GA107 上现场证明**。
4. `c560b5e` 只把同一个轮询整体移到 BCR 切换块之后；切换前仍只有 HWCFG2 等待、`hwcfg` 读取与 BCR 读写，这些寄存器在锁定态下均可读（#329 日志已证）。Turing 的 `switch_to_falcon=false` 路径先 park BCR 并 stall 10 ms，覆盖 PR #294 实测的 ~20 µs scrub 窗口；轮询仍在首次 ucode 写入之前。五个复位调用点全部覆盖。

**验证**：`cargo xt` 全绿，sim 库 175 项含新增因果对 **t47**（修复顺序 → 切换解锁 → 轮询读真值 → 全链绿）与 **t48**（旧顺序 → `poll inaccessible reg=0x84010c last=0xbadf5620` → 阶段 EIO）。`cargo efi-tx` 编译绿。**#329 报告者已用官方 v2.2.1 复测成功**：两次 Falcon reset 通过、FWSEC/WPR2 verified、选择子过 PCIe FLR 与 Windows 驱动 init；FP16 14.25→23.61、BF16 13.13→24.52、TF32 6.08→11.80 TFLOPS，数值精度与 stock 一致。Secure Boot + BitLocker 复现走 FAQ **路线 B（MOK + shim，key enrollment）**：固件 `db` 只验微软签名 shim，shim 用 `MokList` 的用户 MOK 验 loader；`PK/KEK/db/dbx` 未变，Secure Boot 保持开启，BitLocker 未挂起。现场记录与复现包摘要见 `docs/evidence/issue329-ga107-dmactl-lock/`。

**行动**：30 系用户（尤其 GA107/RTX 3050 6GB）换 `BOOTX64.EFI.2.2.1`。预期日志：`Falcon reset: BCR before = 0x00000110` → `BCR after switch = 0x00000001` 出现在 DMACTL 轮询之前；不再出现 `0x11010c`/`0x84010c` 的 `0xbadf5620`；事务继续到 `fwsec ok (WPR2 verified)` → booter → 选择子读回。

## 三、2.2.0 → 2.2.1 的其余 loader 增量（均非默认行为变更）

- `\tx-tolerate-spin.txt`（#286）：booter 卡在 starved read-type service doorbell、但 pre-FLR 读回显示 PLM 写已落地时，显式选择跳过紧急 FLR、把解锁和 release 交给 OS；**marker 才启用，默认关**。
- **tx-rebar 整除守卫 + 写前 BAR1 读回（[D#324](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324)）**：`mmio`/`ecam` 两条路由在**任何写之前**读回 BAR1 base（cfg `0x14`/`0x18`），目标 aperture 必须**整除**基址（`base & (size-1) == 0`）；不满足立即 `REBAR: REFUSED` 并打印基址及其最大 2 的幂因子，**广告和控制零写**。[D#324](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324) 的 `0x50000000`（5×256M）在 2G 目标下被硬件截到 0，旧实现只读回控制寄存器，所以 "readback-verified" 通过、交棒才挂；新守卫把识别提前到写前。只在 tx-rebar 臂生效；父桥窗口容量仍未读回——基址对齐通过但窗口不足的机器仍可能失败（`docs/tx-ini.md` 已注明）。
- POST-BOOT WITNESS-TU10X：`0x1480-0x148c` 复位见证读回（诊断）。
- #286 pre-FLR ss readback：booter 失败路径在 emergency FLR 之前补一次选择子读回（诊断）。
- maker/资产工具按 2.2.1 重建；`falcgen 0.3.1` 与 Secure Boot 制证脚本均与 2.2.0 逐字节相同（哈希一致）。
- **falcgen 0.3.2 增补（2026-12-09，#286）**：恢复 `--gate four` 并新增 tu11x 专属 `--gate four-d27`——写型 `0xD27` release 终端（`0x8E18`/`0x8E08` 两笔 fire-and-forget submit → `0xCBD` → `0x1CDD` → `exit`，跳过 D66 表头读与 CCB ACK）；two-d27（PLM+WPR2_HI，`ed6e294a`）与 e33c2c23 写集逐字相同、唯一变量=终端，全读饿死 sim 仍干净 halt（667/1047 步）；replay-green、FIELD-UNPROVEN。
- **falcgen 0.3.3 修正（2026-12-09，#286 第二轮）**：0.3.2 的 `four-d27` 用了 FF40-$r2 入口（`0xF938` 留 fill），TU117 实机 `mbox0=0x47`、`plm=0xffffff8f`、不 halt——`__stack_chk_fail` 自旋（r3=fill），与 TU106 round #4 同签名；`detect_lane` 对 FF40 硬编码 `r3=0x6140` 是 sim 盲区，现改为 `r3=w(0xF938)` 并默认复现。0.3.3 把 four/four-d27 与 tu11x six 重锚到场证 **$r3 入口**（r3@`0xF938`、V1@`0xF940`、A1@`0xF944`）；two-d27 `a09fd699`、four-d27 `65688370`，全读饿死 sim 绿（667/1047 步）。

## 四、资产与校验

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.2.1` | TX 门控事务版 | `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976` |
| `BOOTX64.EFI.readonly.2.2.1` | 只读负控版 | `f3d3c1d188ee1b7364423d88b5eee3331665fe0df9e7c5b24f12059f2b959573` |
| `nv-uefi-unlocker-v2.2.1.zip` | maker 全家桶（8 成员，含 `EFI/BOOT/BOOTX64.EFI`） | `581fb4106a884c38f5a3b5049dab4aef88f32c3c396c35744068806eac19584e` |
| `ssdiag-x86_64-windows-0.8.24.exe` | 系统内读写诊断（当前 main） | `38efa4da231ebbd38c39fd0c4a79857f1b1a3b18f0484a58ec39ddb69ccd32de` |
| `falcgen-x86_64-windows-0.3.1.exe` | payload 生成器（与 2.2.0 相同） | `836fbf492d707e1cbb2e01045f50d6ec814430cd234f431cdc982213dc449634` |
| `falcgen-x86_64-linux-0.3.1` | payload 生成器（与 2.2.0 相同） | `4f97a58b66b8b5a4da03f04221269b779b7be1d16e63a1e48828f11e5f4ea74b` |
| `falcgen-x86_64-windows-0.3.2.exe` | payload 生成器（2026-12-09 增补：four/four-d27） | `c6248a9ef14770e0163cb75c54212063d53313d67504ad50828ddbaa680f6b75` |
| `falcgen-x86_64-linux-0.3.2` | payload 生成器（2026-12-09 增补：four/four-d27） | `ac1c6ae76946e81bc3c1227f6d5318dd405644fe9201f670058fc4d01e2e8c58` |
| `falcgen-x86_64-windows-0.3.3.exe` | payload 生成器（2026-12-09 修正：$r3 入口 + sim 盲区） | `7b923574675d081c6db2d64b653ebdf5bc75e407c70492e85bf50c42034200f1` |
| `falcgen-x86_64-linux-0.3.3` | payload 生成器（2026-12-09 修正：$r3 入口 + sim 盲区） | `4d508e11f117b968ae15875a7fd9bf622bf1fb898ddb559c1d31914680ea896c` |
| `make-secureboot-cert.ps1` | Secure Boot 制证（与 2.2.0 相同） | `33d23673607d7d597c6973823908c19a9f0e2f17965c96268677d7aeffe7b526` |
| `make-secureboot-cert.sh` | Secure Boot 制证（与 2.2.0 相同） | `de59cdcb7d9769850943e80526cea29e359858ada731ce1944ca28b83c474a33` |

`SHA256SUMS.2.2.1` 覆盖上表全部资产（不含其自身）。`nv-uefi-unlocker-v2.2.1.zip` 内的 `SHA256SUMS.txt` 覆盖解压后的 7 个成员；zip 本体用 release 页的 GitHub 资产 digest 校验。

**构建与验证**：源码为 v2.2.1 tag 提交（本说明同提交）；`cargo xt` 全工作区绿（sim 175 项含 t47/t48；assets/txini/romcore 全绿）；`cargo efi`（只读）与 `cargo efi-tx`（TX）均编译绿，banner 自报 `v2.2.1`；TX 二进制字符串审计：`\usbroot{`、`absent at the volume root`、`assets sit in a subfolder` 均 0 命中。发布准备不接触任何 GPU、不运行任何真机事务。

## 五、升级与回滚

- **只换 loader**：把 U 盘 `EFI/BOOT/BOOTX64.EFI` 换成 `BOOTX64.EFI.2.2.1`，或直接用 `nv-uefi-unlocker-v2.2.1.zip` 内嵌的同一文件。2.2.0 的资产集继续可用，无需重制盘。
- **Secure Boot**：启用 SB 的机器需要给新 EFI 重新签名（或走固件的按文件信任路线）；不要混用旧签名文件。
- **回滚**：换回 `BOOTX64.EFI.2.2.0` 即可；本版没有 NVRAM/固件/资产格式改动。
- **验证**：banner 自报 `nv-uefi-unlocker v2.2.1`；`loader.log` 首行可证跑的是哪个二进制。

## 六、已知问题与边界

- **Windows 交棒后回锁（RTD3/电源事件，另一机制）**：EFI 解锁真实生效，进入 Windows 后可能被 runtime D3 或一次平台电源/恢复事件清掉；判据是 ssdiag 的 `POWER: RTD3 policy` 与 canary。按 FAQ 的回锁节处理（Nvidia-only + 正确的显示适配器键下 `EnableRuntimePowerManagement=0`）。#242 的自建包曾出现 Windows 回锁，但官方 v2.2.1 在同机 Linux/Windows 均 `UNLOCKED`；两次运行未控制显示模式、冷/热/S4 引导与 RTD3 键状态，因此单次回锁不应直接归因于 loader 版本。维护者台架（G614JV，AD107，混合模式）也观察到冷重启解锁、休眠恢复不解锁——易失解锁会被恢复路径/电源事件清掉，loader 只在引导路径上重放。
- **EBS-watch 启动色块（非缺陷）**：启动画面出现黄/绿（或蓝）小方块时，先看盘根是否还有 `\tx-ebs-watch.txt`；黄=EBS-NOTIFY、绿=真实 `ExitBootServices` 返回成功。绿色行出现正是 OS loader 已接手并完成 EBS 的见证，不是花屏；删除该 marker（可选一并删 `\ebs-watch.log`）即消失。详见 `docs/evidence/issue327-acer-phn16-28e0/`。
- **S4 休眠**：rebar 态挂死仍倾向为维护者台架特例；纯 SS 解锁休眠不受影响（此处指不挂死；保留性见上一条——G614JV 混合模式休眠恢复不保留解锁）。
- **TU11x（GTX 16 系）**：legacy/GSP 两态 OS 接受度仍待 16 系硅验证；six-witness 判别式不受影响。
- **EBUSY 拒绝路径**保持暗交棒（刻意设计：无 FLR、无 MMIO 写）。
- 若某台 Insyde 机在 2.2.1 上仍交接挂死，说明还有第二机制，请附 `loader.log`；若 GA107 仍出现 `0xbadf5620` EIO，也请附完整日志——读回是唯一判据。

---

## 附：与 v2.2.0 的关系

v2.2.0 的完整 509 提交清单、四族 payload 矩阵、maker/ssdiag/falcgen 说明仍见 [v2.2.0 release notes](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.2.0)。本版只做两处紧急修复的发布载体；未改写 v2.2.0 的历史说明。v2.2.0 仍可供回滚下载。
