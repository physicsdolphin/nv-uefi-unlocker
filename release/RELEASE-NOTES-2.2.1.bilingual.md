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

## 四、资产与校验

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.2.1` | TX 门控事务版 | `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976` |
| `BOOTX64.EFI.readonly.2.2.1` | 只读负控版 | `f3d3c1d188ee1b7364423d88b5eee3331665fe0df9e7c5b24f12059f2b959573` |
| `nv-uefi-unlocker-v2.2.1.zip` | maker 全家桶（8 成员，含 `EFI/BOOT/BOOTX64.EFI`） | `581fb4106a884c38f5a3b5049dab4aef88f32c3c396c35744068806eac19584e` |
| `ssdiag-x86_64-windows-0.8.24.exe` | 系统内读写诊断（当前 main） | `38efa4da231ebbd38c39fd0c4a79857f1b1a3b18f0484a58ec39ddb69ccd32de` |
| `falcgen-x86_64-windows-0.3.1.exe` | payload 生成器（与 2.2.0 相同） | `836fbf492d707e1cbb2e01045f50d6ec814430cd234f431cdc982213dc449634` |
| `falcgen-x86_64-linux-0.3.1` | payload 生成器（与 2.2.0 相同） | `4f97a58b66b8b5a4da03f04221269b779b7be1d16e63a1e48828f11e5f4ea74b` |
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


---

# v2.2.1 — Emergency patch: Insyde handoff-hang family (`\usbroot` retry) and GA107 GSP reset EIO

**This is a patch release on top of v2.2.0 (2026-12-01, `cf5f5c2`).** It carries only the two loader fixes already completed on main, plus the marker-gated/diagnostic increments that landed after 2.2.0; there is **no firmware-format, asset-format, or default write-path change**. The two fix commits are `164b1f8` (retire the issue-#139 `\usbroot` subfolder retry) and `c560b5e` (move the DMACTL scrub poll after the BCR→Falcon switch, issue #329).

Assets: `BOOTX64.EFI.2.2.1` (TX transaction build), `BOOTX64.EFI.readonly.2.2.1` (read-only negative control), `nv-uefi-unlocker-v2.2.1.zip` (maker kit, **ssdiag not included** — antivirus false-positive isolation policy), `ssdiag-x86_64-windows-0.8.24.exe`, `falcgen-x86_64-windows-0.3.1.exe` + `falcgen-x86_64-linux-0.3.1`, and the two Secure Boot certificate scripts. Verify with `SHA256SUMS.2.2.1`.

---

## 1. Fix 1: retire the `\usbroot` subfolder retry (Insyde handoff-hang family)

**Affected machines**: Insyde-firmware laptops in [#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198) / [#239](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/239) / [#242](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/242) / [#327](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/327) / [D#297](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/297). The common symptom is a fully green transaction followed by a black screen/freeze at the OS-loader handoff.

**Root cause**: the `\usbroot` subfolder retry introduced in the 2.1.9→2.1.10 window (`2ba4d37`) re-entered the reader while the outer exclusive `SimpleFileSystem` open was still held; the inner open returned `EFI_ACCESS_DENIED`. That Insyde firmware then left a state invisible in the log, which only bit when the OS loader performed its own filesystem/protocol operations. The #242 negative control (arm B, retry removed) differs from the clean build by exactly **three `\usbroot\... fs open failed ACCESS_DENIED` lines** — a clean single-variable localization.

**Fix**: `164b1f8` retires the retry entirely. It could never succeed structurally (the outer exclusive open was still held), and no stick in the field ever succeeded through it. A stick that still carries the folder one level down is now named by the family-asset precheck in `main.rs` ("assets are NOT at this stick's volume root … copy the CONTENTS"); the card is then skipped, **no transaction is attempted at the wrong location and no register is written**.

**Field status**: the #242 reporter's self-built main (retry retired) first reached Linux `VERDICT: UNLOCKED` (PLM/SS0/SS1 all correct), while the same build's Windows side relocked; ssdiag reported `RTD3 policy = absent` + canary cleared, matching **RTD3 runtime D3**. He then retested the **official v2.2.1**: both Linux and Windows read `UNLOCKED` (2026-12-08; issue closed). The two runs were not a controlled A/B — display mode, cold/warm/S4 boot, RTD3 key state, and the self-build commit/asset provenance were all uncontrolled — so we do not attribute the self-build's Windows relock to the usbroot fix or to the loader version. The handoff hang itself is fixed by v2.2.1. **#327 (Acer PHN16-72, AD107 `28e0`, Insyde V1.16) was retested on the official v2.2.1 in both hybrid and dGPU-direct modes on 2026-12-12 and passed**: both boot Windows 11 with `VERDICT [ada]: UNLOCKED` and canary intact; the large left-third corruption in the dGPU-direct round is gone. The other Insyde machines ([D#297](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/297)/[#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198)) have not yet returned retests, but the mechanism is the same.

**Action**: users on 2.2.0 with these machines only need to replace `BOOTX64.EFI` with `BOOTX64.EFI.2.2.1`; **staying on v2.1.5 is no longer the recommendation**. For the Windows relock, follow the FAQ's RTD3 routes (Nvidia-only display mode + `EnableRuntimePowerManagement=0` under the correct display-adapter key).

## 2. Fix 2: GA107 GSP reset EIO (DMACTL poll ordering)

**Affected machine**: [#329](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/329), Yeston RTX 3050 6GB (GA107, `10de:2584`), Dell OptiPlex 5060 / Q370 bare metal. The symptom is `Falcon reset begin: base=0x110000` followed by `poll inaccessible: reg=0x11010c last=0xbadf5620` → `TX: transaction failed: EIO`, aborting before any selector write.

**Root cause**: the DMACTL scrub poll shipped in 2.2.0 (`6c1d36b`, offset corrected by `8eced5c`) ran **before** the BCR→Falcon switch. On GA107 the engine reset leaves BCR at `0x110` (RISC-V selected); while RISC-V is selected the Falcon PRI block reads `0xbadf5620`; `poll_us` treats any badf read as a hard EIO (`timeout_is_failure=false` only covers budget exhaustion), so `falcon_reset` aborted before the one operation that releases the lockdown. The SEC2 scrubber path hit the same EIO but its caller tolerates it; the GSP/FWSEC path is fatal.

**Why 2.1.11 and earlier were fine**: v2.1.11's `falcon_reset` had no DMACTL poll — reset pulse → HWCFG2 bit12 scrub wait → read hwcfg → BCR switch/park → chip id. #195 (v2.1.10) and #277 (v2.1.12-rc4, 2026-11-18) both predate the 12-01 poll commit. GA102 does not trip on the same v2.2.0 (#323 is fully green) because its DMACTL is readable post-reset; GA107 is the die that locks.

**Theoretical confirmation (basis for this release)**:

1. The upstream HAL table maps GA107 to `kflcnSwitchToFalcon_GA102` (`g_kernel_falcon_nvoc.c`), whose comment reads **"Switch the core to FALCON. Releases priv lockdown. Should not be called while in reset. See bug 200586493."** (`kernel_falcon_ga102.c:123-127`).
2. The kernel's `kflcnReset_TU102` order is PreResetWait → ResetHw → WaitForResetToFinish → **SwitchToFalcon** → write FALCON_RM (`kernel_falcon_tu102.c:174-192`); the GA102 scrub wait reads HWCFG2 only (`kernel_falcon_ga102.c:254-269`) — the DMACTL poll is a Turing-only add-on.
3. v2.1.11's own `falcon_dma_unblock` already wrote and read back `base+0x10c` right after `falcon_reset`; #277's GA107 completed the full chain on that code — **post-switch DMACTL readability on GA107 was already field-proven by 2.1.11 itself**.
4. `c560b5e` moves only that poll after the BCR switch block. Before the switch there are still only the HWCFG2 wait, the `hwcfg` read and the BCR reads/writes — all readable under the lock (the #329 log shows this). The Turing `switch_to_falcon=false` path parks BCR and stalls 10 ms, covering the ~20 µs scrub window measured in PR #294; the poll stays before the first ucode write. All five reset call sites are covered.

**Verification**: `cargo xt` is green; the sim library has 175 tests including the new causal pair **t47** (fixed order → switch releases the lock → poll reads a real value → full-chain green) and **t48** (old order → `poll inaccessible reg=0x84010c last=0xbadf5620` → phase EIO). `cargo efi-tx` builds. **The #329 reporter has since confirmed the official v2.2.1 on the same machine**: both Falcon resets passed, FWSEC/WPR2 verified, the selectors survived the PCIe FLR and Windows driver init; FP16 14.25→23.61, BF16 13.13→24.52, TF32 6.08→11.80 TFLOPS, numerics identical to stock. The Secure Boot + BitLocker reproduction uses FAQ **Route B (MOK + shim, key enrollment)**: the firmware `db` verifies the Microsoft-signed shim only, the shim verifies the loader with the user's MOK in `MokList`; `PK/KEK/db/dbx` untouched, Secure Boot stays on, BitLocker stays on. Field record and reproduction-package summary: `docs/evidence/issue329-ga107-dmactl-lock/`.

**Action**: 30-series users (especially GA107/RTX 3050 6GB) should replace `BOOTX64.EFI` with `BOOTX64.EFI.2.2.1`. Expected log: `Falcon reset: BCR before = 0x00000110` → `BCR after switch = 0x00000001` **before** any DMACTL polling; no `0xbadf5620` at `0x11010c`/`0x84010c`; the transaction proceeds to `fwsec ok (WPR2 verified)` → booter → selector readback.

## 3. Other loader increments from 2.2.0 to 2.2.1 (no default-behavior change)

- `\tx-tolerate-spin.txt` (#286): when the booter wedges on a starved read-type service doorbell but the pre-FLR readback shows the PLM write landed, explicitly skip the emergency FLR and hand the unlock + release to the OS; **marker-only, default off**.
- **tx-rebar divisibility guard + pre-write BAR1 readback ([D#324](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324))**: both the `mmio` and `ecam` routes read BAR1 base (cfg `0x14`/`0x18`) **before any write**, and the target aperture must **divide** the base (`base & (size-1) == 0`); otherwise they emit `REBAR: REFUSED`, log the base plus its largest power-of-two factor, and leave **advertisement and control completely untouched**. [D#324](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324)'s `0x50000000` (5×256M) was floored to 0 by a 2G target while the old implementation only read the control register, so "readback-verified" passed and the handoff hung; the guard moves the identification before the write. Active only in the tx-rebar arm; the parent-bridge window capacity is still not read — a base-aligned but window-starved machine can still fail (noted in `docs/tx-ini.md`).
- POST-BOOT WITNESS-TU10X: `0x1480-0x148c` reset-witness readback (diagnostic).
- #286 pre-FLR ss readback: one extra selector readback before the emergency FLR on the booter failure path (diagnostic).
- Maker/asset tools rebuilt at 2.2.1; `falcgen 0.3.1` and the Secure Boot certificate scripts are byte-identical to 2.2.0 (same hashes).

## 4. Assets and verification

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.2.1` | TX gated transaction build | `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976` |
| `BOOTX64.EFI.readonly.2.2.1` | Read-only negative control | `f3d3c1d188ee1b7364423d88b5eee3331665fe0df9e7c5b24f12059f2b959573` |
| `nv-uefi-unlocker-v2.2.1.zip` | Maker kit (8 members, incl. `EFI/BOOT/BOOTX64.EFI`) | `581fb4106a884c38f5a3b5049dab4aef88f32c3c396c35744068806eac19584e` |
| `ssdiag-x86_64-windows-0.8.24.exe` | In-OS read/write diagnostics (current main) | `38efa4da231ebbd38c39fd0c4a79857f1b1a3b18f0484a58ec39ddb69ccd32de` |
| `falcgen-x86_64-windows-0.3.1.exe` | Payload generator (same as 2.2.0) | `836fbf492d707e1cbb2e01045f50d6ec814430cd234f431cdc982213dc449634` |
| `falcgen-x86_64-linux-0.3.1` | Payload generator (same as 2.2.0) | `4f97a58b66b8b5a4da03f04221269b779b7be1d16e63a1e48828f11e5f4ea74b` |
| `make-secureboot-cert.ps1` | Secure Boot certificate kit (same as 2.2.0) | `33d23673607d7d597c6973823908c19a9f0e2f17965c96268677d7aeffe7b526` |
| `make-secureboot-cert.sh` | Secure Boot certificate kit (same as 2.2.0) | `de59cdcb7d9769850943e80526cea29e359858ada731ce1944ca28b83c474a33` |

`SHA256SUMS.2.2.1` covers every asset above (not itself). `SHA256SUMS.txt` inside `nv-uefi-unlocker-v2.2.1.zip` covers the seven extracted members; the zip itself is verified by the GitHub release asset digest.

**Build and verification**: source is the v2.2.1 tag commit (same commit as these notes); `cargo xt` is green across the workspace (sim 175 tests incl. t47/t48; assets/txini/romcore green); `cargo efi` (read-only) and `cargo efi-tx` (TX) both build with the banner self-reporting `v2.2.1`; TX binary string audit: `\usbroot{`, `absent at the volume root`, and `assets sit in a subfolder` all have zero hits. Release preparation touched no GPU and ran no real-hardware transaction.

## 5. Upgrade and rollback

- **Loader only**: replace the stick's `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.2.1`, or use the identical file nested in `nv-uefi-unlocker-v2.2.1.zip`. The 2.2.0 asset set remains compatible; no need to rebuild the stick.
- **Secure Boot**: machines with SB enabled must re-sign the new EFI (or use the firmware's per-file trust route); do not mix in the old signed file.
- **Rollback**: replace it with `BOOTX64.EFI.2.2.0`; this release has no NVRAM/firmware/asset-format changes.
- **Verify**: the banner self-reports `nv-uefi-unlocker v2.2.1`; the first `loader.log` line proves which binary ran.

## 6. Known issues and boundaries

- **Windows relock after handoff (RTD3 / power event, a different mechanism)**: the EFI unlock is real, but Windows runtime D3 or a platform power/resume event can clear it; use the ssdiag `POWER: RTD3 policy` and canary lines as the discriminator. Follow the FAQ's relock section (Nvidia-only + `EnableRuntimePowerManagement=0` under the correct display-adapter key). #242's self-built package showed a Windows relock, but the official v2.2.1 read `UNLOCKED` on both Linux and Windows on the same machine; the runs did not control display mode, cold/warm/S4 boot, or RTD3 key state, so a single relock should not be attributed to the loader version. The maintainer bench (G614JV, AD107, hybrid mode) also sees cold reboot unlock but hibernate-resume no unlock — the volatile unlock is cleared by the resume/power path, and the loader only replays it on the boot path.
- **EBS-watch boot rows (not a defect)**: if small yellow/green (or blue) blocks appear during the Windows boot animation, check whether `\tx-ebs-watch.txt` is still on the stick root; yellow=EBS-NOTIFY, green=real `ExitBootServices` returned success. The green row is positive proof that the OS loader took over and completed EBS, not screen corruption; delete the marker (and optionally `\ebs-watch.log`) to remove it. See `docs/evidence/issue327-acer-phn16-28e0/`.
- **S4 hibernate**: the rebar-state hang still looks bench-specific; pure-SS unlock hibernate is unaffected (meaning no hang; for retention see the previous bullet — G614JV hybrid mode does not retain the unlock across hibernate resume).
- **TU11x (GTX 16 series)**: legacy/GSP OS acceptance still awaits 16-series silicon; the six-witness discriminator is unaffected.
- **EBUSY refusal path** keeps the dark handoff (deliberate: no FLR, no MMIO writes).
- If an Insyde machine still hangs on 2.2.1, that means a second mechanism — attach `loader.log`. If a GA107 still reports `0xbadf5620` EIO, attach the full log; readback is the only verdict.

---

## Relation to v2.2.0

The full 509-commit v2.2.0 changelog, four-family payload matrix, and maker/ssdiag/falcgen notes remain at the [v2.2.0 release notes](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.2.0). This release is only the delivery vehicle for the two emergency fixes; v2.2.0's historical notes are not rewritten, and v2.2.0 remains available for rollback.
