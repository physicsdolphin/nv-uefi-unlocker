# Issue #558 — 双机 RTX 2080 Ti（`1e07` 11GB / `1e04` 22GB）v2.3.0-rc6 Secure Boot ON：72 SM 开核 + 70 SM/32 GiB BAR1 链载（2027-01-01）

来源：[Issue #558](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/558)（报告者 `iCassius`，2027-01-01T10:53:27Z 提交；labels 空；归档 2027-01-01，0 条评论，0 个附件）

## 结论先行

- **双机成功报告（正文摘要；无 `loader.log`/`ssdiag` 原始附件）**：两台不同平台均在 **Secure Boot 全程开启** 下用 **v2.3.0-rc6** 完成 RTX 2080 Ti 的 Tensor 速率解锁 + `tpc_unlock = all-off` 开核；两台均报告 `HANDOFF-OUT tu10x:unlock=true`、`canary=intact`、SS0/SS1/READOUT 全绿，且系统内 CUDA SM 调度覆盖满额（5 轮 `unwritten = 0`）。
- **机位 1（Windows 11 / MSI Z690 / RTX 2080 Ti 11GB `1e07`）**：i9-12900K + MSI MPG Z690 EDGE TI WIFI DDR4（BIOS `A.O0`），RTX 2080 Ti 11GB（`10de:1e07`，SUBSYS `37151462`，VBIOS `90.02.42.00.14`，330 W），Win11 26H2 `26300.10253` + 驱动 `610.88` **Legacy**（`GSP Firmware: N/A`）；Secure Boot Route A（RSA3072 自签证书追加进 MSI BIOS `db`，原厂密钥未动）；磁盘末尾独立 200 MB FAT32 分区 + `tx.ini`（`tpc_unlock = all-off` + `chain_target_disk` + `i_know_what_i_am_doing = 3`）持久化，关闭自动 S3。`TPC-EDIT`：`GPC0.TPC0`、`GPC1.TPC0` 两个健康 `[OFF]`（`DEF=0`），`STATUS before=[0x1,0x1,0,0,0,0,0] after=[0,0,0,0,0,0,0]`，**34→36 TPC / 68→72 SM**；系统内 CUDA **72 SM / 4608 CUDA cores**，5 轮 SM 调度覆盖 **72/72**（`unwritten = 0`）全 PASS。**ReBAR 负面记录**：`rebar = auto` + `rebar_realloc = best-effort` + `rebar_then_tx = true` 跑完后黑屏且风扇拉满（需 Reset）；去掉 ReBAR 臂后 100% 稳定。
- **机位 2（Ubuntu 26.04 / MSI X299 / RTX 2080 Ti 22GB 改卡 `1e04`）**：MSI X299 SLI PLUS（`MS-7A93`，BIOS `1.I0`），RTX 2080 Ti 22GB 改装卡（`10de:1e04`，BDF `17:00.0`，VBIOS `90.02.30.40.50`，280 W），Ubuntu 26.04.1 LTS + 内核 `7.0.0-56-generic` + `nvidia-driver-595-open 595.112.13`（GSP，RTD3 关闭 `NVreg_DynamicPowerManagement=0x00`）；Secure Boot Route B（本机 MOK + `.sbat` + `sbsign` + Ubuntu 微软签名 `shimx64.efi`，PK/KEK/db 未动）。原厂 `GPC0.TPC0` 健康 `[OFF]`、`GPC4.TPC4` 带 `DEFECTIVE/DISABLE_CP`，`STATUS before=[0x1,0,0,0,0x10,0,0]`；`all-off` 精准打开 `GPC0.TPC0` 并跳过 `GPC4.TPC4`：**34→35 TPC / 68→70 SM（4480 CUDA cores）**，5 轮覆盖 **70/70**（`unwritten = 0`）全 PASS。
- **机位 2 的 ReBAR 挂点与绕行**：原生 `rebar = read` 全绿（Config 与 XVE MMIO 侧 `0x88610/0x88bbc/0x88bc0` 存活，`LOCAL_MEMORY_RANGE` 读出 `22528 MiB`）；原生 `rebar = auto` 在 **`GPU-SBR`** 对根口 `0000:16:00.0` 发 Secondary Bus Reset 时硬死锁（日志止于 pre-SBR port state），与 MSI Z690 表现一致。随后采用**零 SBR 两段链载**：`nv-uefi-unlocker v2.3.0-rc6`（`tpc_unlock = all-off`、`i_know_what_i_am_doing = 3`、`chain_target = \EFI\rebar\BOOTX64.EFI`）→ 同一 MOK 签名的 `Wallsy19/scorpions-rebar v1.9.6`（走 PCIe Config `0x610`/`0xbc0` 零 SBR 开 32 GiB BAR1，参见 scorpions-rebar#50）→ Ubuntu `shimx64.efi`（内核参数 `pci=realloc` 解决 X299 多根桥右边界 `0x387fffffffff` 导致的 BAR3 越界）。
- **机位 2 三合一实测（同口径 4096³ cuBLAS GEMM，FP32 累加，16,777,216 元素全量校验 0 错误）**：解锁前基线（68 SM / 256 MiB BAR1）→ 解锁 + 链载后（70 SM / 32 GiB BAR1）：FP16 (FP32 acc) `55.71–57.45 → 94.91–96.25 TFLOPS`（**+65%～+70%**）；FP32 `14.19 → 15.07–15.43 TFLOPS`（**+6.2%～+8.7%**）；Active SM/CUDA `68/4352 → 70/4480`；BAR1 `256 MiB → 32768 MiB`（**128×**，报告称 21 GB 模型可全量映射进 BAR1）。
- **限制**：0 评论、0 附件，所有日志/`tx.ini`/ssdiag/基准原始文件均未归档，仅有正文摘要；无 ROM/PROM hash、无 `PMC_BOOT_0`；两台均未提供锁定态 `ssdiag` 或寄存器 dump；机位 1 无 Tensor GEMM A/B；机位 2 为 22 GB 硬件改装卡且 BAR1 长度超过 VRAM 容量，不能直接外推到原厂 11 GB 卡；基准未记录时钟/功耗/温度、未说明是否同 boot，无长稳/S3/S4/游戏；机位 2 依赖第三方 `scorpions-rebar v1.9.6` 与 `pci=realloc`，不是本仓默认流程；机位 1 的持久分区/`chain_target_disk` 形态也不是默认 U 盘一次性流程。

## 平台与身份

| 项 | 机位 1（Windows / Z690） | 机位 2（Ubuntu / X299） |
| --- | --- | --- |
| GPU | NVIDIA GeForce RTX 2080 Ti 11GB，TU102 `10de:1e07`，SUBSYS `37151462`，VBIOS `90.02.42.00.14`，330 W | NVIDIA GeForce RTX 2080 Ti 22GB 改装卡，TU102 `10de:1e04`，BDF `17:00.0`，VBIOS `90.02.30.40.50`，280 W |
| 平台 | i9-12900K / MSI MPG Z690 EDGE TI WIFI DDR4（BIOS `A.O0`） | MSI X299 SLI PLUS（`MS-7A93`，BIOS `1.I0`），纯 UEFI |
| 系统/驱动 | Windows 11 26H2 `26300.10253`，驱动 `610.88` Legacy（`GSP Firmware: N/A`，small-WPR 一次接受，无 TDR/Code 43） | Ubuntu 26.04.1 LTS，内核 `7.0.0-56-generic`，`nvidia-driver-595-open 595.112.13`（GSP），`NVreg_DynamicPowerManagement=0x00` |
| Secure Boot | ON，Route A：`make-secureboot-cert.ps1 -Route A`（RSA3072，追加进 MSI BIOS `db`，原厂密钥未动） | ON，Route B：`make-secureboot-cert.sh --route B` 本机 MOK + `.sbat` + `sbsign` + Ubuntu `shimx64.efi`（PK/KEK/db 未动） |
| 工具 | `v2.3.0-rc6`，正文未给文件哈希/完整 `tx.ini` | `v2.3.0-rc6`，正文未给文件哈希/完整 `tx.ini`；ReBAR 段链 `scorpions-rebar v1.9.6` |
| 持久化/启动 | Disk 0 末尾独立 200 MB FAT32 分区（不碰系统 ESP）+ `tx.ini`（`tpc_unlock = all-off`、`chain_target_disk`、`i_know_what_i_am_doing = 3`）；关闭自动 S3 | U 盘 `/dev/sda1`（`NVUU-USB`）链载：`chain_target = \EFI\rebar\BOOTX64.EFI`，同一 MOK 签名 `scorpions-rebar v1.9.6` → Ubuntu shim；内核参数 `pci=realloc` |
| 结果 | EFI 全绿；**34→36 TPC / 68→72 SM**；CUDA 72 SM / 4608 CUDA，5 轮覆盖 72/72 | EFI 全绿；**34→35 TPC / 68→70 SM**；CUDA 4480，5 轮覆盖 70/70；ReBAR 32 GiB；FP16 +65–70% / FP32 +6.2–8.7% |

## 读回与判读

1. **机位 1 开核**：正文摘录 `TPC-EDIT: STATUS before=[0x1,0x1,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] active_tpcs=34->36 active_sms=68->72`；报告说明 `GPC0.TPC0` 与 `GPC1.TPC0` 均为健康 `[OFF]`、`DEF=0`，无 DEF 屏蔽。`HANDOFF-OUT: tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true | canary=intact`。系统内 CUDA 报 72 SM / 4608 CUDA cores，5 轮 SM 调度覆盖 72/72、`unwritten = 0`。
2. **机位 1 的 ReBAR 失败**：在 MSI Z690 上启用 `rebar = auto` + `rebar_realloc = best-effort` + `rebar_then_tx = true` 后跑完黑屏、风扇拉满，需要 Reset 恢复；移除 `rebar` 臂后稳定。正文未附当轮 `loader.log`，无法从证据判断是 SBR 脉冲挂死还是后续链载/重连挂死，仅有与机位 2 相同的 MSI 平台 SBR 现象作为旁证。
3. **机位 2 开核**：原厂 `STATUS before=[0x1,0x0,0x0,0x0,0x10,0x0,0x0]`，即 `GPC0.TPC0` 健康 `[OFF]`、`GPC4.TPC4` 带 `DEFECTIVE/DISABLE_CP`；`tpc_unlock = all-off` 打开前者、安全跳过后者，`active TPC 34 -> 35, SM 68 -> 70`，4480 CUDA cores，5 轮调度覆盖 70/70、`unwritten = 0`；`HANDOFF-OUT` 同样为 `plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true | canary=intact`。
4. **机位 2 的 ReBAR 探针与挂点**：原生 `rebar = read` 全绿：Config 与 XVE MMIO 侧 `0x88610/0x88bbc/0x88bc0` 全部存活，`LOCAL_MEMORY_RANGE` 准确读出 `22528 MiB`。原生 `rebar = auto` 的 `loader.log` 精确停在 `GPU-SBR`（对根口 `0000:16:00.0`，`sec=0x17 sub=0x17`）发 SBR 硬死锁，最后日志为：
   ```text
   GPU-SBR: parent port 0000:16:00.0 (sec=0x17 sub=0x17)
   GPU-SBR: pre-SBR port state - pmcsr=Some(8) lnkctl=Some(64) lnksta=Some(61697) (D0 ldis=false LA=true spd=x1 w=x16)
   ```
   报告称与 MSI Z690 表现一致。
5. **机位 2 的零 SBR 链载**：用 `scorpions-rebar v1.9.6` 走 PCIe Config `0x610`/`0xbc0` 而非我们的 SBR + BAR0 XVE MMIO 路线，在 X299 上成功开出 32 GiB BAR1；`pci=realloc` 解决 X299 多根桥右边界 `0x387fffffffff` 导致的 BAR3 越界。报告称“实测 100% 稳定、全程零接管”，但未附链载轮 `loader.log`/`scorpions` 日志/内核完整输出。
6. **性能表**：报告给出同口径 4096³ cuBLAS GEMM（FP32 累加，16,777,216 元素全量校验 0 错误）：

   | 指标 | 解锁前基线（68 SM / 256 MiB BAR1） | 解锁 + 链载后（70 SM / 32 GiB BAR1） | 提升 |
   | --- | ---: | ---: | ---: |
   | FP16 (FP32 acc) | 55.71–57.45 TFLOPS | 94.91–96.25 TFLOPS | +65%～+70% |
   | FP32 | 14.19 TFLOPS | 15.07–15.43 TFLOPS | +6.2%～+8.7% |
   | Active SM / CUDA | 68 SM / 4352 | 70 SM / 4480 | +2 SM |
   | BAR1 Memory Usage | 256 MiB | 32768 MiB | 128× |

   注意：FP16 增益同时包含 Tensor 速率解锁（主因）与 +2 SM；FP32 的 +6.2–8.7% 更接近 +2/68 = +2.9% 核心数增量与测量波动的混合，不应单独归因。基线/解锁态是否同 boot、时钟/功耗/温度均未记录，故仅作单机单轮参考。

## 机制注记（维护者）

- 本报告的 MSI X299/Z690 `GPU-SBR` 硬死锁与 #550/#508/#517 的 **SBR 后 `CHAIN: reconnect pass` sibling 未恢复** 不是同一故障点：#550 等是 SBR 已完成、后续重连 xHCI sibling 时挂死（`ea484587` 修复的是 SBR 后的 sibling 配置快照/恢复）；本报告两机的日志止于 `GPU-SBR: pre-SBR port state`，即 SBR 复位脉冲本身或紧邻的固件交互已经挂住，`main` 当前的 sibling 恢复不能消除这一前置挂点。
- 机位 2 的对照说明“PCIe Config 空间写入 `0x610`/`0xbc0`、不触发 SBR”在 MSI X299 上可行；本仓现有 ReBAR 路径（`xve_pair` BAR0 MMIO、`ecam` config、`cya_cfg`）目前仍全部以内置 SBR 为前置步骤（历史提交 `e1433151` 的教训是 BAR0 XVE MMIO 路线无 SBR 时第一次寄存器访问挂死；该结论不必然覆盖 config 空间路线）。若要原生支持这类主板，需要独立设计并实机验证一条**不含 SBR 的 config/ECAM-ReBAR 路线**，同时保留 claim/GOP/映射/读回/回滚安全门控；本归档不将该路线计为已支持能力。
- 机位 2 使用 22 GB 改卡、32 GiB BAR1 大于实际 VRAM 22528 MiB，且依赖第三方 `scorpions-rebar` 与内核 `pci=realloc`；这些均为报告者自选组合，不构成本仓对 MSI X299/Z690 原生 ReBAR 的支持证明。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-558-body.md`](issue-558-body.md) | Issue #558 正文快照（UTF-8，LF，去 BOM） | 5,473 | `c870b40450d943ffc687fa1b3c60d2fa6729064cd1b6b5689efc745510809a36` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/558>
