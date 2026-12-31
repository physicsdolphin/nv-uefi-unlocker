# 无头 / 无人值守复放：OS 管理员自建的一次性 BootNext（不是常驻安装器）

[中文](headless-operations.md) | [English](headless-operations.en.md) · [Credits](credits.md) · [README](../README.en.md)

> 2026-12-31，由 [#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454) 的问答整理。场景：目标机没有键盘、没有显示器、没有人到场（家庭服务器、远端工作站），而解锁是**易失**的——每次冷启动都要重放一次 U 盘事务。本文只回答一件事：**在没有物理在场的前提下重放，边界在哪里、怎么记**。

## 0. 先把「不动 NVRAM」这句话拆干净

项目的硬约束（[AGENTS.md §1.4](../AGENTS.md)）是针对**工具**的，不是针对操作员的：

| 主体 | 本项目立场 |
|---|---|
| loader（BOOTX64.EFI） | 永不写 NVRAM：不建 `Boot####`、不改 `BootOrder`、不装常驻引导项、不碰系统 ESP。默认构建零写（[CONTRIBUTING 硬规则 2](../CONTRIBUTING.en.md)）。 |
| OS 管理员（人 / 人写的脚本） | 可以建自己的引导项、可以用一次性 `BootNext`。这是**操作员自管的配方**，本文把它写清楚，但**不等于官方安装器**。 |
| 固件自己 | 也会写 NVRAM，与工具无关：[#465](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/465) 里固件自动把 U 盘项插到 `BootOrder` 首位（`BootCurrent=0002`），loader 一行 NVRAM 都没写；[#370](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/370) 里 ASUS BIOS 首次解锁引导后自动加了个 `UEFI OS` 项。 |

所以「loader 不写 NVRAM」≠「这台机器的 NVRAM 不会被改」。第一次跑完必须 `efibootmgr -v` 前后对比，把固件侧的副作用**记下来**，而不是假设没有。#454 那台机器本身就是例子——U 盘首次引导之后它的 `BootOrder` 长这样：

```
BootOrder: 0002,0003,0001
Boot0001* nvuu-stick    ← OS 管理员用 efibootmgr -c 建的，留在末尾
Boot0002* Ubuntu        ← 仍然排第一：正常路径没被动过
Boot0003* UEFI: WJCP SH2-16G 2427, Partition 1   ← 同一个 U 盘，固件自己加的
```

同一个卷、两条项：一条是我们建的，一条是固件建的。工具从未写过 NVRAM，可 U 盘还是出现在 `BootOrder` 里——这就是要区分三个主体的原因。

## 1. 三种进入形态，只有一种在纪律内

| 形态 | 事后 NVRAM | 是否需要到场 | 判定 |
|---|---|---|---|
| A. 一次性启动菜单（F12 / BIOS Boot Override） | 不变 | 要 | **默认推荐**，README 路径 |
| B. OS 管理员建一个惰性 `Boot####`（留在 `BootOrder` 末尾）+ 每次用 `BootNext` 一次性进入 | 多一个末尾项；`BootNext` 用完自动消失 | 不要 | **在边界内**：工具仍零写，项由人建、由人删（[#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454)、[#370](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/370)） |
| C. 把该项排到 `BootOrder` 首位 / 每次开机自动重放（含「引导后再 arm 一次 `BootNext`」的 systemd unit） | 常驻引导路径 | 不要 | **偏离项目的无常驻引导项纪律**。可以存在，但必须按 field record 记，不是官方建议（[#422 案例 C](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422)、[staged-tx-workflow §8](staged-tx-workflow.en.md)） |

C 的判别很干脆：**下一次普通重启是否会在无人操作的情况下自动再进 loader**。会 = 已经是常驻路径，B 就名存实亡了。

## 2. 形态 B 的具体配方（#454 实走，全程远程）

```bash
# 0) 只做一次，建一个「惰性」引导项——不要动 BootOrder 顺序
sudo efibootmgr -c -d /dev/sda -p 1 -L nvuu-stick -l '\EFI\BOOT\BOOTX64.EFI'
efibootmgr -v | tee /root/nvuu-boot-before.txt      # 存档：确认系统项仍排在首位，新项在末尾

# 1) 每次要重放时（无人值守）
sudo efibootmgr -n 0001 && sudo reboot              # BootNext 一次性，用完自我消费

# 2) 回到系统后核对
efibootmgr -v                                        # BootNext 已空、BootOrder 与 before 一致
sudo python3 tools/diag-unlock.py                    # 系统内读回，见 FAQ #linux（IO_STRICT_DEVMEM 要 iomem=relaxed 或 --force-diag）
```

#454 那台机器重放后的 `efibootmgr -v` 是：`BootCurrent: 0001`，而 `BootOrder` 首位仍是 `Ubuntu`，列表里已经没有 `BootNext`——一次性项跑过一次、链回系统、自我消费，全程没有动过顺序。

无人值守特有的三个前置条件，缺一个就白跑一趟：

1. **确认闸门必须预先满足**：U 盘上要有 `tx.ini` 的 `i_know_what_i_am_doing = N`（maker 的 `--auto-run N`）。没有它，无人在场时 30 秒倒计时到点 = **零写 ABORT**，系统内读回 `NOT_UNLOCKED`——别误读成「装了没用」。#454 用的是 `--auto-run 10`。
2. **链回目标要钉住**：多 ESP / 跨盘旧项的机器上默认 BootOrder 解析可能落到别的盘的旧 loader（[#204](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/204)）。无人值守时没人能纠正落点，所以用 `chain_target`（maker `--chain-target ubuntu|windows|…`）钉死。
3. **Secure Boot**：关闭，或按 [FAQ Secure Boot](faq.en.md#secureboot) 签名/走 Route B。未签名的项在开启 SB 的固件上不会加载，而你在远端看不到报错。

## 3. 「一个常驻项都不要」的严格变体

要求 NVRAM 里连末尾惰性项都不能留的话，用完就删、下次重建（仍是操作员行为，工具侧不变）：

```bash
sudo efibootmgr -c -d /dev/sda -p 1 -L nvuu-stick -l '\EFI\BOOT\BOOTX64.EFI'   # 建
sudo efibootmgr -n <id> && sudo reboot                                         # 重放
sudo efibootmgr -b <id> -B                                                     # 回系统后删掉
```

代价：**有些固件拒绝新建 `Boot####`**（[#326](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/326)：某 Insyde 可建，bailu974 那台直接拒绝，只能改写既有项）。这类机器上此变体根本走不通；改写既有项（如 `Boot0000`）风险更高，见 FAQ 内部 ESP 一节的警告。

## 4. 无人值守重放前的检查表

- 重启就是停机：这条配方省的是**到场**，不省停机。远端跑训练/推理/视频的机器要先排空任务。
- 留兜底：知道怎么进固件启动菜单、留一个可插的 USB/引导介质。`BootNext` 指向不存在的卷时常见固件回落到 `BootOrder`，但**这是现场核实项，不是保证**。
- 首次跑完复查 `efibootmgr -v`：固件可能自己加项或重排（#465、#370）。
- Windows：改引导项/引导顺序可能触发 **BitLocker 恢复**，先导出恢复密钥（[FAQ Secure Boot → BitLocker](faq.en.md#secureboot)）。
- Linux：**RTD3/D3cold 会把解锁打回出厂**，先核实驱动参数真的生效，而不是看配置文件——`/etc/modprobe.d` 单独存在可能完全不起效（nvidia 从 initramfs 早期加载就要 `update-initramfs -u`，Fedora/RHEL 是 `dracut -f`；[#454 脚注](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454)，完整判据见 [FAQ #linux](faq.en.md#linux)）。核对 `/proc/driver/nvidia/params`、`/sys/bus/pci/devices/<bdf>/power_state=D0`。

## 5. 这份配方没有被证明的事（照实写）

- **软重启（Restart）是否保留解锁：仍未测**。#454 的机器自解锁后没有再重启过；「普通重启会重放成功」≠「重启不重放也保留」（同一措辞见 [staged-tx-workflow §8](staged-tx-workflow.en.md)）。
- #454 未做 D3 压测、未做 TPC 解锁、无 ssdiag（Linux-only 主机）；RTD3=3 + persistence 下 2 小时含空闲会话存活，不构成 D3 结论。
- **便利性不等于收益**：22 GB 改显存卡跑 INT8/w4a8 大模型链时端到端只有 +1.6%（[#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454)、[FAQ #gain](faq.en.md#gain)）。为了 1.6% 无人值守重放是不值当的。
- 固件行为逐机不同：拒绝新建项、自动加项、POST 重置 `BootOrder`（#422 案例 C 的 AMI Aptio V 5.13 `FQ0001`）都真实存在，任何「照抄配方」都要在本机复验。

## 6. 证据与先例

| 出处 | 形态 | 要点 |
|---|---|---|
| [#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454) | B（U 盘 + 末尾惰性项 + `BootNext`） | 无头双 2080 Ti 22G，全程远程，两卡 `unlock=true`、`READOUT_1=0`；归档见 [docs/evidence/issue454-…](evidence/issue454-1e07-1e04-22g-linux-1230/README.md) |
| [#370](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/370) | B（内部 FAT32 分区 + `BootNext`，项不入 `BootOrder`） | 48 GB 改 4090 / Debian 13；同场记录 BIOS 自动加 `UEFI OS` 项到第二位 |
| [#422 案例 C](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422) | C（每次 boot 后 unit 重新 arm） | AMI Aptio V 5.13 每次 POST 重置 `BootOrder`；`BootNext` 可靠生效；自动重放被明确标注为偏离纪律 |
| [#465](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/465) | A | 固件自动把 U 盘项排到 `BootOrder` 首位；loader 未写 NVRAM——固件侧副作用的实证 |
| [#326](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/326) | — | `bcdedit /application BOOTAPP` 加载不了本 loader（subsystem 10 vs 16）；部分固件拒绝新建 `Boot####` |
