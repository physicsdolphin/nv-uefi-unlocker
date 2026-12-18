# v2.3.0-rc3 —— 预发布：多板 ACPI `_CRS` 求值硬化 + L1.5 `_PR3` 电源契约门（`arm_seg+pr3`）+ 链载目标卷选择（`chain_target_disk`）

**本版是 v2.3.0-rc2 的增量预发布版（pre-release）**，GitHub 侧标记为 Pre-release，**最新稳定版仍是 v2.2.1**。功能集合沿 rc1/rc2（完整说明见 [`RELEASE-NOTES-2.3.0-rc1.md`](RELEASE-NOTES-2.3.0-rc1.md) 与 [`RELEASE-NOTES-2.3.0-rc2.md`](RELEASE-NOTES-2.3.0-rc2.md)）；rc3 在 rc2 基础上加入三组改动：①多板服务器/笔记本 ACPI `_CRS` 扫描与求值硬化（`d827a458`）；②ACPI 精细手术 **L1.5 电源契约门**（`acpi_patch_method = arm_seg+pr3`，`a107a3cf`，默认仍为 `full_nop`，opt-in）；③链载目标卷选择（`chain_target_disk` / `\chain-target-disk.txt`，支持 GPT 分区 GUID 或 `hd(partN,sigGUID)`，issue #347，`04aebffa`）。发布准备全程零 GPU 写入、零真实硬件事务。

**2026-12-18 原地刷新（含 issue #348）**：本 pre-release 的资产已原地刷新：zip 内更新 `make-usbroot.ps1/.sh`（盘/分区 GUID 目标提示、`lsblk -P` 解析修复、显式家族漏掉本机卡时的警告）；`ssdiag` 更新为 `ssdiag-x86_64-windows-0.8.33.exe`（含 0.8.32 的 `DISK:`/`PART:` 盘/分区 GUID 输出，以及 0.8.33 的 Turing `tu10x`/`tu11x` 家族判定与 GTX 16 警告，issue #348）；旧 `ssdiag 0.8.32` 附件与旧 SHA-256 作废，以本页资产表为准。

## 一、多板 ACPI `_CRS` 扫描/求值硬化

- **扫描器**：放大 `MAX_RAW_CONTAINERS` 并合并 opaque interval（`BTreeMap`/有序区间），对大 DSDT 去掉线性扫描/计数瓶颈；容器遍历降级后执行 lenient 全量恢复并合并嵌套 Device（避免 Mutex 等后置声明丢失后续容器）；修复 `^` 前缀在 method-local scope 的解析、root bridge 的 `_STA`/`_SEG` 过滤（跳过缺失/禁用/非目标 segment 的根桥），以及按 `_BBN`/`_ADR` 解析 PCI 配置字段所属 BDF（不再硬编码 `00:00.0`）。
- **AML 求值器**：补齐 `_CRS`/服务器 DSDT 实际使用的方言——非字面量 OperationRegion 边界（`SANV`、`SANB`/`SANL` 等）、`While`/`Break`/`Continue`、`Package`/`VarPackage`、`Buffer` 写入与 `Index`/`DerefOf`/`SizeOf`/`ObjectType`/`CondRefOf`、`ToBuffer`/`ToInteger`/`ToHexString`/`ToDecimalString`/`ToString`/`Mid`/`Concatenate`/`Divide`、method-local `Name` 及零参/多参方法调用；`Notify`/`Stall`/`Sleep`/`Acquire`/`Release` 在只读求值中解析后忽略。仍受 step/loop/package/depth/调用深度上限约束。
- **只读主机访问**：EFI 侧 `EfiCrsHost` 支持按任意 BDF 缓存 256B PCI 配置快照（`PciRootBridgeIo` 优先，`PciIo` 回退），并允许只读 `OperationRegion(SystemMemory)` 读取固件声明的 MMIO 区间（如服务器 ECAM/PCIe 配置窗）；绝不写内存、配置空间或固件。仍保留 shape/RAM/OSYS 信任校验与 static fallback 边界；SystemIO/SMI 字段写等不可求值形状一律失败回退静态模板（如 R710/R720 的运行时 SMI 邮箱），不猜测运行时值。
- **验证**：新增合成 AML 回归与真实服务器/笔记本表形状测试（`increment_decrement...`、Buffer/While/CondRefOf/区域名边界/`_BBN`/`_STA`/`_SEG` 等）；`cargo xt --locked` 全绿。

## 二、L1.5 `_PR3` 电源契约门（`acpi_patch_method = arm_seg+pr3`）

- **配置**：`acpi_patch_method = arm_seg+pr3` 或 `arm_seg+pr3:<SEG>[,<SEG>...]`（亦兼容独立 `arm_seg = ...` 键）；与 `full_nop`、内联与独立列表重复给出等冲突组合均拒绝。仅作用于描述符-free 写档 `all` / `D3` / `GC6`，默认仍为 `full_nop`。
- **手术语义**：在 L1 `arm_seg` 调用边手术之上，对每个选中的 rule-a `PowerResource._OFF` 靶，定位同设备作用域内返回该资源的 `_PR3`；仅当方法体是简单 `Return(Package(1){<NameString>})` 时，用同一事务引擎等长改写为 `Return(Package(0))+NoOp`（`A4 12 02 00` + `A3` 填充，`synth_pr3_gate_edit`）。这样 ACPI 核心进入 D3 时不再因 `_PR3` 隐式调用 `PowerResource._OFF`，同时保留 `_EJ0` 等显式 eject 路径与原厂 `_OFF`/`POFF`/`GC6I` 方法体。
- **fail-closed**：rule-a 靶找不到匹配 `_PR3`、`_PR3` 提及该资源但不是简单单元素 `Return(Package)`（多资源/条件/表达式）、或同一 `_PR3` 命中多个 rule-a 靶时，整个 plan 拒绝零写入；同作用域已返回空包的 `_PR3` 视为已门控，其他作用域的空包不掩盖本靶。`+pr3` 下 rule-a 的 `IMPLICIT ENTRY` 告警由 `PR3 GATE` NOTE 替代，rule-c `GC6I` 的隐式告警仍保留（GC6 契约门不在本档）。
- **验证**：`txini` 语法/冲突/档位测试全绿；Y9000K 19 表金标中 `\_SB_.PC00.PEG1._PR3`（0x7d28..0x7d30）由 `A4 12 06 01 50 58 50 5F` 改为 `A4 12 02 00 A3 A3 A3 A3`，在 13 条 L1 调用边 edit 外新增第 14 条；plain `arm_seg` 不碰 `_PR3`；完整 patch engine 读回校验；`_PR3` 变形/改名双拒绝见 `sim/tests/acpi_scan.rs::real_y9000k_arm_seg_pr3_gate`。**真机效果待现场消融**：本档是实验选项、不是默认档，发布准备未做真机写入。详细说明见 `docs/acpi-patch-fine-grained-surgery.md` §7.1 与 `docs/tx-ini.md`。

## 三、链载目标卷选择（`chain_target_disk` / `\chain-target-disk.txt`，issue #347）

- **解决的问题**：多块盘各有 Windows ESP、且都使用同一路径 `\EFI\Microsoft\Boot\bootmgfw.efi` 时，旧版 `chain_target` 只能按路径逐卷查找第一个命中的卷，默认固件 BootOrder 解析也只取 BootOrder 第一条；无法由配置指定链到哪一块盘。
- **配置语法**：新增 ini 键 `chain_target_disk` 与 legacy marker `\chain-target-disk.txt`；值为 **GPT 分区 GUID**（`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`，可带 `{}`，大小写不敏感）或 loader 日志 `volume_tag` 形态的 `hd(partN,sigGUID)`（`partN` 十进制；同时校验分区号）。UEFI HD 节点签名是 **分区 GUID**（如 ESP 分区 GUID），不是整盘 GUID；比较 GPT format/type 均为 `0x02`，start/size 几何字段不参与匹配。
- **作用域**：选择器把 `chain_target` 路径查找、固件 BootOrder 解析（`firmware_resolved_target`）、候选 loader 扫描与事务前 preload 扫描统一限定在匹配的卷；裸 GUID 忽略分区号，`hd(partN,sigGUID)` 同时要求分区号匹配；匹配不到任何卷时记录日志并回退全卷扫描（与过期 `chain_target` 同语义，避免卡在 shell）。
- **失败处理**：ini 值格式错误 = `INI-REFUSED`（零 GPU 写）；marker 无效值记录 `CHAIN:` 日志并忽略；ini 键与 marker 同时存在 = 配置冲突拒绝引导。未配置选择器时行为与 rc3 前完全一致。
- **验证**：`txini` 新增解析/畸形值/冲突测试，`sim/src/chain_scope.rs` 新增 HD selector 匹配测试（裸 GUID、分区号、非 GPT、无 HD 节点、嵌套 HD），`cargo xt --locked` 全绿。多 ESP 双 Windows 的实机链载选择待现场验证（本轮仅主机测试与构建门）。

## 四、已测试解析固件总表

下表为离线只读提取/解析/求值测试通过的固件样本（固件文件不入库、不分发；“解析通过”不等于真机解锁或 ReBAR 部署验证）。真实硬件字段只在测试编号/样本列注明来源。

| 平台 / 主板 | 固件 / 版本 | 样本规模 | 解析 / 测试结果 |
|---|---|---|---|
| ASUS Z170-A | BIOS 3802 | DSDT + SSDT-01 | `_CRS` 实表金标：求值出 64 GiB @ 128 GiB 非预取高窗（Windows `OSYS` 覆盖） |
| Gigabyte B550I AORUS PRO AX | FHd/FHa（5 个 DSDT 变体） | DSDT | `_CRS` 求值通过，得到 QWordMemory 高窗；rc2 回归通过 |
| Lenovo Y9000K（hybrid） | 19 表 dump | DSDT + 18 SSDT | scan/classify、L1 调用图；L1.5 `arm_seg+pr3` 金标（13 条调用边 + 第 14 条 `_PR3` edit） |
| ASUS ROG Strix G614JV | 19 表 dump | DSDT + 18 SSDT | scan/classify、patch 幂等、显式热切换旁路告警回归 |
| ASUS PRIME Z890-P WIFI / TUF GAMING Z890-PLUS WIFI | BIOS 3410 | 108 表/台（DSDT 694,314 B） | 全表提取+解析；合成 GNVS 回填后 `_CRS` 求值出 128 GiB 非预取高窗 |
| Lenovo RD340 | CLIP readout | 2 表（DSDT + SSDT） | 提取+AML 解析通过；root 运行时 Name 占位以合成值审计 |
| Lenovo RD452X | BIOS A2253266 | 5 表 | 提取+AML 解析通过；AMI FIX 模板以合成值审计 |
| HUANANZHI X99-F8D PLUS | readout | 5 表 | 提取+AML 解析通过；AMI FIX 模板以合成值审计 |
| Supermicro X10DRG-Q / X10DRG-O | BIOS / readout | 9 表 | 提取+AML 解析通过；SpsNvs 共享表合并 + FIX 模板审计 |
| ASUS ROG STRIX TRX40-E / Pro WS TRX50-SAGE / ROG STRIX X399-E | 2601 / 1405 / 1602 | 10 / 44 / 11 表 | 提取+DSDT 解析通过（分别 4 / 4+8 / 4 个 roots） |
| Dell PowerEdge R730 / R740 / R7515 | 2.19.0 / 2.24.0 / R7515 | R730 DSDT，R740 9 表（2 DSDT），R7515 12 表 | 提取+DSDT/AML 解析通过（R740 24 roots、R7515 4 roots） |
| H3C R4700 G3 / Huawei RH1288 V3 / Inspur NE5260M7 / SA5112M5 / Lenovo HR650X | H3C BIOS / V513+V521 / 06.10.00 / 4.1.21 / orig+8.34+9.05 | 5 / 12 / 28 / 5 / 5 表 | 提取+AML 解析通过（24 / 8 / 296 / 24 / 24 roots） |
| Gigabyte H81M-DS2 F7 / H81M-S2H F2、MSI MAG Z390 Tomahawk / MPG Z390 Gaming Pro Carbon | F7 / F2 / 7B18v1D / 7B17v1D | ACPI scan | 全表扫描/解析通过 |
| HUANANZHI X79-6M / X79-8D | 23410 / 23321 | ACPI scan | 全表扫描/解析通过 |
| Dell PowerEdge R720 / R710 | R720 readout / R710 6.6.0 | DSDT / EFI 镜像 | 固件解包+AML 解析通过；`_CRS` 含运行时 SMI/端口字段写，求值回退静态模板（R720 理论高窗 256 GiB、SMI 门控；R710 无高窗） |

## 五、验证与构建产物

- **主机测试**：`cargo xt --locked` → **498 passed / 0 failed / 1 ignored**（含新增 ACPI `_CRS`、scan、L1.5 与链载卷选择测试）。
- **工具与安装器**：`ssdiag` 默认与 `--features throttlestop` 构建测试各 **76 passed**；`--inventory` 本机实测输出 GPT 盘 GUID/分区 GUID 与 PowerShell `Get-Disk`/`Get-Partition` 一致，家族判定按 `0x1F80` 拆分 `tu10x`/`tu11x`（issue #348）；Python unittest **110 tests OK**（含 Linux 盘/分区 GUID 与家族映射测试）；maker 脚本语法与 copy-safety 测试通过（WSL 下验证 `lsblk -P` 目标解析输出 GUID 与本地卡家族覆盖警告）。
- **EFI 门禁**：`cargo efi --locked`（read-only）与 `cargo efi-tx --locked`（TX）均 **0 warning**；`check_efi.py` 分别返回 2（read-only）与 0（TX）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **资产**：

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc3` | TX 门控事务版（1,462,272 B） | `2cd5827ee9c2c30f89b2470f38858fd11a3157f5076c88d51907b7ffdb1961b0` |
| `BOOTX64.EFI.readonly.2.3.0-rc3` | 只读负控版（637,440 B） | `32b80e1ea1e178e46b6ad51bb3f8331af327502465e4ab0a8440e9284aa981d8` |
| `nv-uefi-unlocker-v2.3.0-rc3.zip` | maker 全家桶（8 成员，含 `EFI/BOOT/BOOTX64.EFI` 与更新后的 `make-usbroot.ps1/.sh`；1,582,393 B） | `3eadceb0f75e00348d1435ee77edcd50014d03374d32e85701f6fd265caf6aa4` |
| `ssdiag-x86_64-windows-0.8.33.exe` | 系统内读写诊断（含 `throttlestop` feature；`DISK`/`PART` 输出盘/分区 GUID；Turing `tu10x`/`tu11x` 家族判定与 GTX 16 警告，issue #348） | `12b62fb526d64ef4647ab4d5d2ed5f691a4edec81b86dd183fb05a0c0d29a087` |
| `SHA256SUMS.2.3.0-rc3` | 上述四项的校验和（382 B） | `695ee2834f143a583b3b013f54ea33ccc5bcfbb6c921454d34e71bfd9e2cbb20` |

rc3 除 loader 改动外，本页现另附 `ssdiag-x86_64-windows-0.8.33.exe`（0.8.33，含 `--inventory` 盘/分区 GUID 输出、Turing `0x1F80` 家族拆分与 GTX 16 die-keyed 实验路线/尚无系统驱动接受解锁方式的提示；Linux `diag-unlock.py` 同步到 0.8.33 parity）；zip 内为更新后的 `make-usbroot.ps1/.sh`（含盘/分区 GUID 目标提示、`lsblk -P` 解析修复与显式家族漏掉本机卡时的警告）；其余 rc1 工具资产（`falcgen` 0.3.3、`pe-sbat` 0.1.0、Secure Boot 制证脚本）保持不变，继续从 v2.3.0-rc1 release 页使用。zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全通过。

## 六、使用与边界

- **升级**：只换 U 盘 `EFI/BOOT/BOOTX64.EFI` 为 `BOOTX64.EFI.2.3.0-rc3`，或直接用 `nv-uefi-unlocker-v2.3.0-rc3.zip` 里的同一文件；rc1/rc2 的资产/booter/GSP/载荷配置继续可用。Secure Boot 开启时需重新签名。
- **链载卷选择**：多块盘 ESP 都有同名 `bootmgfw.efi` 时，可用 `chain_target_disk = hd(partN,sigGUID)` 或裸 GPT 分区 GUID 选定链载卷（`tx.ini` 配 `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi` 亦可同时设置；legacy 布局写 `\chain-target-disk.txt`）；`hd(...)` 同时校验分区号，裸 GUID 忽略分区号。ini 值格式错误会 `INI-REFUSED`；不匹配任何卷时记录日志并回退全卷扫描；多 ESP 双 Windows 实机验证仍待现场确认。
- **L1.5 opt-in**：需要时在 `tx.ini` 配 `acpi_patch = D3`（或 `all`/`GC6`）+ `acpi_patch_method = arm_seg+pr3`（可加 `:<SEG>[,<SEG>...]` 调用者列表）；默认 `full_nop` 不变。机器无 `_PR3` 隐式入口会被 fail-closed 拒绝，应改用普通 `arm_seg`。**真机效果尚待消融，不作为已验证默认行为宣传**；rule-c `GC6I` 隐式入口仍不在本档范围。
- **ssdiag 0.8.33 / 安装器 GUID**：`ssdiag --inventory` 的 `DISK:` 行追加 GPT 盘 `GUID=` 或 MBR `MBR-SIG=`，`PART:` 行追加 `partN GUID=`（MBR 仅 `partN`，无分区 GUID）；FAT32 的 GPT 分区 GUID 与 NTFS 同为 16 字节，不因文件系统变短，可直接用于 `chain_target_disk`。`diag-unlock.py --inventory` 与制盘脚本安装目标列表同步显示该身份。
- **GTX 16 家族判定（issue #348）**：`0x1E02..=0x1F80` = `tu10x`，`0x1F81..=0x1FFF` 与 `0x2182..=0x21D1` = `tu11x`（`10de:1f95` 正确报告 `tu11x`）；制盘默认自动识别或用 `-Family 16`/`--family 16` 生成 `*_tu11x.bin` 资产（`all` 不含 `tu11x`），显式家族漏掉本机支持的卡时脚本会警告。GTX 16 属 die-keyed 实验路线，当前尚无系统驱动接受的解锁方式。
- **回滚**：换回 `BOOTX64.EFI.2.3.0-rc2` 即可；`_CRS` 求值/扫描只读，不写固件、不改 NVRAM；Stage B 写操作与 ACPI 写档仍按原事务纪律（verify-all-before-write / read-back / rollback）执行；STOP/异常后同会话绝不重试。
- 本版是 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。
