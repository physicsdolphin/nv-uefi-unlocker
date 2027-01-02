# Pascal 易失 TPC/NVENC 开核（PR #653/#665/#630/#674 zero-sense 整合）——工具与操作手册（2027-01-02）

> 对象（**全量 Pascal die 放行，2027-01-02 起取消 PCI device-ID allowlist**）：
> 所有 `10de` device ID、只要 `PMC_BOOT_0` die 命中已知 Pascal die（GP100/GP102/GP104/GP106/GP107/GP108）即放行：全部 GeForce 10 系（含桌面/移动/MX150、P104-100 `1b87`、P106 矿卡）、Quadro P/Tesla P/P100；不再按 device ID 白名单拒绝，GP108 也不再仅限拓扑/只读。
>
> 证据参考卡（非门控）：
> - GTX 1060 3GB：GP106 `10de:1c02`，die 0x136 —— [PR #653](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/653)（9→10 SM，Linux + Windows）
> - GTX 1080 Ti：GP102 `10de:1b06`，die 0x132 —— [PR #665](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/665) / #578（28→30 SM；Windows 11，无重启，560.94 驱动未修改）
> - GTX 1070：GP104 `10de:1b81`，die 0x134 —— [PR #630](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/630) 评论区（后来 GTX 1070 整 GPC 15→20 SM）
> - Quadro P4000：GP104 `10de:1bb1`，die 0x134 —— [PR #674](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/674)（14→20 SM + 1→2 NVENC；两遍 Host `XVE SW_RESET`，释放 6 TPC 需 `--pascal-force-multi-tpc`）
> - P100：GP100 `10de:15f0/15f7/15f8/15f9/15fa`，die 0x130 —— 本地只读证据 [gp100-15fa-ph402-32g](evidence/gp100-15fa-ph402-32g/README.md)；6 GPC × 5 TPC × 2 SM/TPC = 30 TPC/60 SM，64 CUDA cores/SM；P100 上 zero-sense 物理验证仍待做，需 `--pascal-force-multi-tpc`
> - **GP108**（die 0x138，1 GPC × 3 TPC，3-bit 槽位）：MX150 等移动卡走同一全量放行策略；物理 zero-sense 验证待持卡方记录。
>
> 状态：实现为本仓首次入库（PR 的脚本未随 PR 提交）；**本仓作者未在真机上执行过全量 SKU**——真机验证按 evidence-as-commits 由持卡方执行。
> 安全宪法不变：读回是唯一判据；同会话失败不重试；固件字节不入 git；FUSECTRL 白名单双层强制；零常驻配置。
> 身份门：要求可解析的 `10de` device ID 与已知 Pascal die（GP100/GP102/GP104/GP106/GP107/GP108）几何；所有 Pascal die ID 全放行，非 Pascal die 或无法解析的 device ID 拒绝；不再有 device-ID allowlist。

## 1. 解锁序列（PR #653 run 2 / PR #665 实证，volatile）

DEVINIT 脚本内、原厂脚本之前执行：

| 步 | 写 | 值 | 说明 |
|---|---|---|---|
| 1 | `FUSECTRL` `0x21000` | `0x04000000` | PD_CTRL（bit26）=熔丝宏掉电，CMD=IDLE |
| 2 | `FUSECTRL` `0x21000` | `0x04000003` | PD_CTRL + CMD=SENSE_CTRL(3)，5 ms |
| 3 | `FUSECTRL` `0x21000` | `0x00000000` | 上电，5 ms → Row 0/1 重感应，派生 OPT 影子读 0 |
| 4 | `EN_SW_OVERRIDE` `0x21040` | `1` | 只置它无效（run 1 实测被忽略；PR #665 的 `OPT_FT_REV=0xa0` 老卡同样被忽略） |
| 5 | `OPT_TPC_DISABLE` `0x21354` | `0` | 释放被熔丝关闭的 TPC |
| 5b | `OPT_NVENC_DISABLE` `0x21414` | stock 非缺陷禁用位清零（PR #674 P4000 `0x2→0`） | 仅当 stock 有可释放 NVENC 位时写；`OPT_NVENC_DEFECTIVE` 标记的位保持关闭。replay/full 自动走两遍：pass1 只做 zero-sense + `EN_SW` + NVENC + 八影子（109 B；GP100 100 B）→ 读回 → Host `XVE SW_RESET` 保留 EN_SW/OPT/影子 → pass2 不带 zero-sense 写最终 GPC/TPC/PES/CP/NVENC（60 B）；单遍路径仍用 `0x58` 合并四影子（118 B） |
| 6 | 八只 Row 0/1 影子 | stock 快照值 | `0x211f8 0x21218 0x21324 0x21434 0x2163c 0x21640 0x21644 0x21648` |
| 7 | 原厂 devinit | — | stock 脚本按新状态重枚举 |

**FUSECTRL CMD_WRITE(2) 永久烧熔丝，与 SENSE_CTRL(3) 只差一位。** 任何路径只允许写 `0x04000000` / `0x04000003` / `0x00000000` 三个值；`FUSEWDATA(0x2100c)` / `FUSEADDR(0x21004)` / `FUSETIME_*` 永不写。本实现多层强制：payload 汇编器只产生上述字节 → `fuse_gate` 复解码成品镜像（非三值即拒，RMW/间接写也拒）→ 重放前对最终镜像再次运行 `fuse_gate`（离线 VM 测试保留落笔前写钩子）。

**全量 Pascal die 放行（2027-01-02 起）**：`--pascal-unlock` 与 `--pascal-reset-default` 不再按 PCI device-ID 白名单拒绝；所有 `10de` ID 只要 `PMC_BOOT_0` die 命中 GP100 (0x130) / GP102 (0x132) / GP104 (0x134) / GP106 (0x136) / GP107 (0x137) / GP108 (0x138) 即放行，包括全部 10 系、MX150/GP108 移动卡、P104-100 (1b87)、P106 矿卡与 P100；仅拒绝不可解析的 `10de` ID 或非 Pascal die。PR #674 在 Quadro P4000（1bb1，GP104）实证了同一 zero-sense 序列 + `OPT_NVENC_DISABLE` 清零 + 两遍 `XVE SW_RESET`（14→20 SM、1→2 NVENC）；P4000 释放 6 TPC 时必须显式 `--pascal-force-multi-tpc`。1b87（P104-100）#704 外部报告（自报 15→20 SM、触发 `OPT_TPC_DISABLE`/`OPT_PES_DISABLE` 清零）现在也在政策上放行，但本仓未做该 SKU 的 ROM/载荷实测；GP108/MX150 与 P100 同理，需持卡方按读回判据做物理验证并归档。

**GP104 整 GPC/PES/CP 释放（PR #630/#674）**：当某 GPC 的 `OPT_GPC_DISABLE` 位为 1、该 GPC 的 `OPT_TPC_DISABLE` 槽位全满（5 个 TPC 全切）、且 `OPT_PES_DISABLE` 2/3-bit 槽位全满时，规划器在 stock 状态/`_CP` 镜像/STATUS 完全自洽且 `OPT_GPC_DEFECTIVE`/`OPT_PES_DEFECTIVE`/`OPT_TPC_DEFECTIVE` 不重叠的前提下同时清 `OPT_GPC_DISABLE` + `OPT_GPC_DISABLE_CP`、TPC 位 + `OPT_TPC_DISABLE_CP`、PES 位 + `OPT_PES_DISABLE_CP`。GP104 与 GP100 都允许 `_CP` 镜像为主掩码的**子集**、但拒绝超集：GP100 的本地证据（15fa）显示 `OPT_TPC_DISABLE_CP=0x04000018` ⊂ `OPT_TPC_DISABLE=0x04008438`；PR #674 P4000（1bb1）则实测 GP104 的 `OPT_GPC_DISABLE_CP`/`OPT_TPC_DISABLE_CP`/`OPT_PES_DISABLE_CP` 全为 0。两者都逐 GPC 核对 `STATUS_OPT_GPC/TPC/PES` 与禁用掩码一致；超集/状态不一致一律拒绝。GP100 GPU0 是 TPC-only 释放（`OPT_GPC_DISABLE=0`，`OPT_PES_DISABLE=0x2` 保留），工具仍走 surface payload 以在 zero-sense 后恢复 GPC/PES 影子并清 `_CP` 对应位；GP100 GPU1 为 GPC2 整 GPC 释放 + GPC0.TPC0。部分 `--pascal-release-mask` 诊断保持 TPC-only 语义（GP104 仍用旧 123 B payload；GP100 因 surface 影子需恢复仍用 surface payload）。

**GP100 只读影子 0x211f8 策略**：`OPT_JTAGKEY_ACC_DIS`（`0x211f8`）为 R--4R 只读融合位（fuse catalog：no shadow write），15fa 两张 P100 在 L0 均读 `0xbadf5040 [PRIV_VIOLATION]`。工具安全策略：仅当该寄存器返回**精确** `0xbadf5040` 时接受为文档化的读保护约束——payload 省略该一只影子写、读回跳过该槽并打印说明；其他任何 poison 均拒绝。若它可读，则仍不写（只读）但读回要求保持原值。GP100 payload 因此比 GP104 短 9 B（surface：133 B，带 NVENC 142 B；GP104：142 B / 151 B），仍按指令边界分块并在空闲 0x71 不足时 fail-closed。GP100 的 `OPT_*_DISABLE` 复位/重放是否同样受 two-pass 影响仍属未验证项。

**逐卡实测（PR #665，GTX 1080 Ti）**：stock `OPT_TPC_DISABLE=0x21`（GPC0/1 各切 TPC0），`STATUS_OPT_TPC_GPC0..5 = 1 1 0 0 0 0`，八影子 `1 1 4 1 1 1 1 1`；解锁后 `STATUS_OPT_TPC_GPC0..5 = 0 0 0 0 0 0`、`EN_SW_OVERRIDE=1`、`FUSECTRL=0xc0040000`（读回只关心 CMD 位=0），30/30 SM、3840 shaders/240 TMU（ROP 仍 88）。Time Spy 显卡分 10294 → 10598（默认频率 +3.0%），FP32/FP64 计算 +7.1%，满载 858,240 块零错误；30 SM 超频上限约 1987–2000 MHz（28 SM 时 2088 MHz），说明多出的 TPC 可能略低体质。复位或重启即回厂；未写 OTP/flash。

复位 / 断电即回厂：`EN_SW_OVERRIDE=0`、`OPT_TPC_DISABLE` 恢复 stock、SM 数回落。

## 2. 两条交付车道

| 车道 | 原理 | 是否需要 trailer oracle | 何时用 |
|---|---|---|---|
| **replay**（默认，主路径） | 按 nouveau `gm200_devinit_post` 把可执行 VBIOS 里的 PMU DEVINIT app（BIT 'p' type 0x04）+ BIT 'I' tables/boot scripts（BIP3 字节码）上传到 PMU `0x10a000` 寄存器块并触发 PMU 执行（PR run2 "own startup" + run3 双实证；PR #665 Windows 路径） | **是（自动）**：probe（补丁+stock trailer → 0x7000）→ 读 PMU DMEM `BRSS+0x24/+0x44` 捕获 H0/H1 → final trailer → 第二次 SBR → final upload（0x40007007）；两次复位，无需重启 | 默认 |
| **image**（辅路径） | 补丁镜像经 OS 驱动面（Linux `/proc/driver/nvidia/registry` `vbios=`；Windows 显示驱动类键 `vbios` REG_BINARY 或 `romOverride00..FF` 片段链）被驱动消费，固件自己跑脚本 | **是**（calib→probe→final H0/H1，每阶段需重启/模块重载）；Windows 镜像车道为单遍，P4000 NVENC 两遍不适用 | 复刻 PR run1/2 主路径；或需要驱动自己加载镜像时 |

**Windows `romOverrideXX` 车道（`--pascal-delivery romoverride`，EXPERIMENTAL）**：对 stock ROM 与补丁/最终镜像做字节 diff，拆成 nvoc 格式片段（每条 10+N B：BE 4B 版本门 A、u8 版本门 B、LE 4B offset、u8 len、N≤246 B data；版本门写全零通配）。写入前读取 `romOverride00..FF` 整链（遇到缺失后更高位仍存在即 gap，fail-closed）、备份既有链到临时文件、按 offset 合并（保留无关用户片段、拒绝重叠）、写后整链读回逐字节校验；失败回滚旧链。`--pascal-unlock-clear` 除清理 `vbios`/`romOverride00..FF` 与旧三位名 `000..999` 外，会恢复备份的既有链。P4000 的 151 B 单遍 payload 放不进 100+31 B padding，需走 replay 两遍；`romOverride` 车道只用于能单遍放下 payload 的卡/释放组合。

**关键更正（PR #653 run2/run3 + PR #665 复核）**：所谓 "replay" 不是宿主 CPU 直接照着 BIP3 指令写 GPU 寄存器——宿主 L0 写 `EN_SW_OVERRIDE 0x21040` / `OPT_*` 被 PLM `0xcf` 拒绝（docs/pascal-gp104-boot-chain.md §4.2 实测）。真正路径是 **PMU upload and run**：宿主只写 `0x10a180/0x10a184/0x10a188`（IMEM）、`0x10a1c0/0x10a1c4`（DMEM）、`0x10a104/0x10a10c/0x10a100`（执行）、`0x10a040`（mailbox）以及 PMU Falcon reset 寄存器；PR #653 GP106 共 9397 个寄存器写步，PR #665 GP102 共 9290 步，全部在 PMU block，PMU 上的 DEVINIT 应用以 HS 权限解释执行 BIP3 脚本。**注意：PMU 在执行 boot scripts 之前校验 48 B trailer；修改脚本后 stock trailer 失效，必须先做 probe 触发 0x7000 拒绝并从 PMU DMEM 捕获 firmware 算出的 H0/H1，写回 trailer 后第二次冷复位再上传 final 镜像**（PR #653 run1/run2 & PR #665 实证）。宿主侧 BIP3 解码器/VM 现在只作为离线补丁校验、控制流分析与测试工具，**不再作为真机 replay 执行器**。

### 2.1 Linux：`diag-unlock.py`

```bash
# dry-run：身份/die 门 + stock 快照 + 补丁计划 + 解码直方图（零写零复位）
sudo python3 tools/diag-unlock.py --pascal-unlock --dry-run
# replay 车道（默认）：quiesce → rmmod → 解绑 HDMI audio → 总线复位 → PMU probe/capture/final（第二次复位）→ 读回 → modprobe → CUDA SM 终验
sudo python3 tools/diag-unlock.py --pascal-unlock
# image 车道（需 proprietary nvidia.ko；开核模块 stub 掉该面）
sudo python3 tools/diag-unlock.py --pascal-unlock --delivery vbios
# 只释放指定 TPC（人类可读；GPC0,TPC1 / GPC0.TPC1，多项用逗号/分号/空白或重复旗标）
sudo python3 tools/diag-unlock.py --pascal-unlock --release-tpc GPC0,TPC1
sudo python3 tools/diag-unlock.py --pascal-unlock --release-tpc GPC0.TPC1 GPC5.TPC0 --force-multi-tpc
# 旧原始位掩码 / 自定义 falcgen bip3-gen payload（单遍，仍需匹配 release 计划/读回）
sudo python3 tools/diag-unlock.py --pascal-unlock --release-mask 0x2000000
sudo python3 tools/diag-unlock.py --pascal-unlock --payload-file payload.bin --force-multi-tpc
# 可选：--rom <dump>（不现读 PROM，且与 live PROM 逐字节 pin）、--devinit-entry、
#       --trailer-offset、--ram-group-count/--ram-group（含 0x8f 时）、
#       --force-multi-tpc（GP102 0x21 释放 2 只 TPC、GP100/P100 全量释放必须显式给出）
# 只读：PMU DMEM 端口 dump（oracle 槽位校准）
sudo python3 tools/diag-unlock.py --pmu-dmem-dump 0x400-0x600
```

replay 车道流程：身份门（可解析的 10de device ID 且 PMC_BOOT_0 die 命中已知 Pascal die；单卡）→ stock 快照/计划门（`EN_SW` 必须 0、`OPT_TPC_DISABLE≠0`、释放位不得与 `OPT_TPC_DEFECTIVE` 重叠、≤1 TPC 除非 `--force-multi-tpc`、读回 poison 检查）→ PROM 现读或 `--rom`（≤256 KiB，与 live PROM 逐字节比对；live 读失败即拒绝，fail-closed）→ 离线解析 BIT 'M' RAM group 数（`--ram-group-count` 可覆盖）→ 补丁构建（FUSECTRL 门 + 全脚本 walk + 入口首个 CALL 重定向，payload 先于 stock devinit；NVENC 释放时构建 pass1/pass2 两个镜像）→ PMU upload 计划校验（BIT 'I' tables/scripts 偏移、BIT 'p' app 0x04/PRE_OS、补丁/trailer 区间必须落在上传的 boot-scripts blob 内）→ trailer 定位/校验 → `_ovr_quiesce`/`_ovr_unload_modules` → 解绑同槽 NVIDIA HDMI audio（PR #653）→ `_ovr_bus_reset`+`_ovr_fix_pci_cmd` → `PTOP_SCRATCH1` 冷断言（bit1 必须已清——不复位 PMU 会跳脚本）→ 每个镜像冷 probe upload（补丁+stock trailer，预期 0x7000 拒绝）→ 读 PMU DMEM `BRSS+0x24/+0x44` 捕获 H0/H1 并校验 → 写 final trailer + 复验 → 总线复位 → final pass1 upload/run（预期 0x40007007，含 PMU Falcon reset 与 PRE_OS）→ 两遍时：stage1 读回（EN_SW/NVENC/shadows；TPC/GPC/PES 仍 stock）→ Host `XVE SW_RESET` 保留态并验证冷 scratch → pass2 upload/run（不再 SBR）→ 逐 GPC 完整读回判据 → 模块/服务恢复 → `_pascal_verify_sm`（寄存器 + CUDA/NVML SM/核心数 + Xid）。PMU 已执行后失败则保持模块卸载并保留状态文件，要求完整断电/重启后再加载驱动。

### 2.2 Windows：`ssdiag`

```powershell
# dry-run（读计划/直方图，不写不复位）
# --select 支持完整 DeviceID 子串，也支持两位 PCI bus（如 --select 09 / --select 5A）、
# bus:09 或 BDF（09:00.0）；两位十六进制只按 bus 精确匹配，不回退到 DeviceID 子串。
# 用 --dry-run 或 --inventory 核对目标卡的 BDF。
ssdiag.exe --pascal-unlock --dry-run
# replay 车道（PR run2/run3 + PR #665 实证路径）：HDMI 音频伴随处理 → 禁用显卡 → 上游桥 SBR → 恢复 4 KiB PCI 配置 →
# PMU DEVINIT probe（预期 0x7000）→ 读 PMU DMEM 捕获 H0/H1 → final trailer → 第二次 SBR → final upload（预期 0x40007007）→ 读回 → 重新启用
ssdiag.exe --pascal-unlock
# GP102 0x21 释放两只 TPC：显式接受多 TPC 风险
ssdiag.exe --pascal-unlock --pascal-force-multi-tpc
# 只释放指定 TPC（人类可读，推荐）：GPC0,TPC1 / GPC0.TPC1 均可，多项用逗号、分号或重复旗标
ssdiag.exe --pascal-unlock --select 09 --pascal-release-tpc GPC0,TPC1
ssdiag.exe --pascal-unlock --select 09 --pascal-release-tpc "GPC0.TPC1,GPC5.TPC0" --pascal-force-multi-tpc
# 旧原始位掩码仍保留（诊断/脚本）：只释放 GPC5.TPC0 等价于 --pascal-release-tpc GPC5,TPC0
ssdiag.exe --pascal-unlock --select 09 --pascal-release-mask 0x2000000
# 自定义原始 BIP3 payload（falcgen bip3-gen --out 产物，无尾 DONE；单遍；仍需匹配 release 计划/读回）
falcgen bip3-gen --writes 0x21354=0 --zero-sense --en-sw --shadows 1,1,4,1,1,1,1,1 --rom stock.rom --out payload.bin
ssdiag.exe --pascal-unlock --select 09 --pascal-payload-file payload.bin --pascal-force-multi-tpc
# GP100/P100（实验性，pending physical zero-sense validation）：全量释放 >1 TPC，必须显式给出
ssdiag.exe --pascal-unlock --pascal-force-multi-tpc
# registry 车道（nvoc 范式，EXPERIMENTAL；arm 写 probe 镜像，auto-apply 用工具自己的 PMU probe 捕获 oracle → final → 驱动加载 → 读回）
ssdiag.exe --pascal-unlock --pascal-delivery registry --pascal-phase arm        # 写 probe 镜像（默认）
ssdiag.exe --pascal-unlock --pascal-delivery registry --pascal-phase auto-apply # 禁用+SBR → PMU probe(0x7000)捕获 → 写 final → 禁用+SBR+启用驱动 → 读回
# romOverride 片段车道（EXPERIMENTAL，单遍；stock→镜像 diff 拆 romOverride00..FF）
ssdiag.exe --pascal-unlock --pascal-delivery romoverride --pascal-phase arm        # 写 probe 片段链（默认）
ssdiag.exe --pascal-unlock --pascal-delivery romoverride --pascal-phase auto-apply # 禁用+SBR → PMU probe(0x7000)捕获 → 写 final 片段 → 禁用+SBR+启用驱动 → 读回
ssdiag.exe --pascal-unlock-clear --select "<unique DeviceID substring>"      # 清除 vbios/romOverride* 并恢复备份链（必须恰好命中一张卡）
ssdiag.exe --pascal-reset-default --select "<unique DeviceID substring>"    # 系统内恢复默认：清覆盖 → 禁用设备 → SBR 冷复位 → 恢复 PCI 配置 → 启用 → 读回 stock 拓扑
```

Windows replay 车道顺序（`pascal_unlock::run_replay`）：4 KiB endpoint config 快照 → FPB 快照 → **PR #665 运维护栏前置**：禁用同 bus/device 的 NVIDIA HDMI 音频伴随功能；若音频仍被占用，暂停 `Audiosrv` 数秒后重试（退出路径 RAII 恢复音频设备与 Windows Audio）→ `pnputil /disable-device`（必须轮询到 problem code 22 / `CM_PROB_DISABLED`，否则拒绝复位；每次 SBR 前复查）→ 若 BAR0 失活走 `ecam_rescue_card`（issue #472 救援）→ 在最近上游桥检查 PCIe Slot Capabilities：Hot-Plug Surprise/Capable 置位则拒绝 → **SBR #1** → `restore_endpoint_config` 先写 BARs/ROM/中断再开 CMD(MEM+BME) 并读回验证 → `PTOP_SCRATCH1` 冷断言 → stock DEVINIT 对照（原厂脚本+原 trailer，预期 0x40007007）→ 对每个 replay 镜像（单遍 1 个；NVENC 两遍 2 个）冷 SBR → `pmu_devinit_probe`（PMU Falcon reset；上传 app 0x04 + tables + scripts；预期 mailbox 0x7000 拒绝）→ 读 PMU DMEM `BRSS+0x24/+0x44` 捕获 H0/H1，校验非填充/非 stock → 写 final trailer（槽 0/1/2）+ 校验和 + 全脚本 walk/fuse gate/PMU plan 复验 → **冷 SBR** + 冷断言 → `pmu_devinit_execute` pass1（PMU Falcon reset；final app/tables/scripts；`0x10a040=0x5000`、`pmu_exec`、等 mailbox bit 0x2000，预期 0x40007007；随后再次 Falcon reset + 可选 PRE_OS app 0x01）→ 两遍时：stage1 读回 → 上游 `bifDoFullChipReset_GP10X` 等价 Host `XVE SW_RESET`（PMC_ENABLE 引擎位清、`XP_PL_CYA_1` bit4、PCI config `0x718` bit0 脉冲 4 ms 后释放、清 hold；绝不动 `0x700` bit0）→ 验证冷 scratch/EN_SW/OPT/影子保留 → pass2 `pmu_devinit_execute`（不再 SBR）→ 逐 GPC 完整读回判据 → 重新启用并查 PnP problem==0。**首次 PMU 上传之后任何失败都保持 GPU disabled（problem code 22）并打印 `pnputil /enable-device` 恢复命令；完整断电/重启后再恢复。**

PR #665 现场教训（工具已内置硬门）：**驱动还挂着时绝不复位**——Windows Audio 占用 HDMI 音频功能时，Win 曾拒绝禁用显卡；旧脚本照常复位导致 `nvlddmkm` 153 错误和远程桌面断线。当前工具把"GPU 报告 problem code 22"作为 SBR 前置条件并处理音频伴随功能。另：超频挂死后禁用显卡可能耗时 ~2.5 分钟；复位+解锁可成功但控制台会话可能丢失、显示器黑屏直到重启（见 §6 恢复）。AMD X570 根端口无热插拔支持时 SBR 可用；热插拔槽直接拒绝。

## 3. 读回判据（两工具同清单）

- `EN_SW_OVERRIDE == 1`
- `OPT_TPC_DISABLE == 0`（部分诊断时为 `stock & ~release_mask`）
- 每个 GPC g：`STATUS_OPT_TPC_GPCg == stock_status & ~released_g & width_mask`
- 每个 GPC g：`GPCg_FS` 低字节 = stock 低字节 + 该 GPC 释放 TPC 数（不硬编码 0x40005；GP102 0x21 只有 GPC0/GPC1 各 +1，其余 GPC 不变）；整 GPC 释放的期望值为 `(stock GPC_FS 高位) | 该 GPC TPC 满宽`（GP104 step4d 全部 `0x40005`）；GP100/GP104 上因熔丝关闭/断电而不可读的 GPC_FS 槽位在 stock `OPT_GPC_DISABLE != 0` 且至少有一个可读 GPC_FS 时允许为 `None`（不校验该槽；例如 GP104 GPC3 `0xbadf2023`、GP100 GPU1 GPC5 `0xbadf2025`）
- 八只 Row 0/1 影子 == stock 快照；**GP100 例外**：`0x211f8 OPT_JTAGKEY_ACC_DIS` 为 R--4R 只读，payload 不写、读回在 stock 为精确 `0xbadf5040` 时跳过并打印 SKIPPED（若可读则仍要求保持 stock 值）
- GP104/GP100 surface（存在 `gpc_surface` 时）：
  - `OPT_GPC_DISABLE` / `OPT_GPC_DISABLE_CP` == stock & ~released_gpcs
  - `OPT_TPC_DISABLE_CP` == stock & ~released_tpcs
  - `OPT_PES_DISABLE` / `OPT_PES_DISABLE_CP` == stock & ~released_pes
  - `STATUS_OPT_GPC` == stock & ~released_gpcs；每个 GPC 的 `STATUS_OPT_PES_GPCg` == stock & ~released_pes_g & pes_mask
- `OPT_NVENC_DISABLE`/`STATUS_OPT_NVENC`（stock 快照可读且计划释放时校验；poison 时跳过）
- `FUSECTRL` CMD 位 == 0（回 idle；`0xBADFxxxx` poison 判失败）
- `PTOP_SCRATCH1.DEVINIT_COMPLETED (bit1) == 1`

之后工具侧终验：Linux CUDA/NVML SM 数与核心数（`_pascal_verify_sm`）按 die 几何换算——GP100/P100：**2 SM/TPC、64 CUDA cores/SM**（30 TPC/60 SM/3840 cores 满 die；GPU0/GPU1 stock 24 TPC/48 SM/3072 cores）；GeForce GP10x：1 SM/TPC、128 cores/SM。Windows PnP problem code + 提示 GPU-Z/CUDA 人工复核（unlock 运行时会打印 expected TPC/SM/cores）。**满载逐 SM 校验（每块比对）是持卡人责任**——`OPT_*_DEFECTIVE=0` 不是健康证明（GP104 G2 IMEM 反例；PR #665 的卡 `DEFECTIVE`/`_CP` 全 0，仍做了 858,240 块满载校验）。

**只读扫描的 GP100 FBP 扩展（PR #655）**：GP100 有 8 个 FBP（`PTOP_SCAL_FBPS=8`），`STATUS_OPT_ROP_L2_FBP` 必须读 8 槽（FBP6/7 在 `0x21d88/0x21d8c`，旧代码硬编码 6 槽）。现在两工具从可读 `PTOP_SCAL_FBPS`（`0x22438`，值在 `(6,16]`）取槽数；不可读时 die 0x130 回退 8，其余回退 6。

## 4. BIP3 引擎（falcgen 权威实现，ssdiag `#[path]` 复用；Python 独立镜像）

- **BIP3 = Pascal VBIOS BIT 'I' boot-scripts 字节码**（devinit 指令流；不是 CPU 代码/不是 nvflash 格式）。BIT 'I' token 给出 script/condition 表以及 DevinitTables、BootScripts 两段 ROM 偏移/长度；PMU 上的 DEVINIT 应用（BIT 'p' ucode type 0x04）按这些表解释执行 boot scripts。常见操作码：0x7a 直接写、0x6e/0x47/0x48/0x97 RMW 掩码、0x58/0x8f/0x91 多写、0x5a ROM 间接值、0x5f copy/shift、0x65 reset、0x73 strap 条件、0x5b/0x5c call/jump、0x33/0x36 repeat、0x74/0x57 延时、0x71 done；IO/PLL/I2C/AUX/XLAT/macro 等由 PMU 原生执行。
- 解码表：envytools nvbios `print.c`/`nvbios.c` 双表 + nouveau `nvkm/subdev/bios/init.c`（操作码大小/语义权威；0x32..0xaa 全量收录，含 Volta 期操作码）+ GV100 经验实证（0x7a/0x6e 同编码）+ GP104/GP106 入口 stub 算术。0x3a 按条件位长、0x87 按 RAM group 数、0xaa 4B reserved noop 等可变长度均按 nouveau 核对。
- 执行语义（离线 VM/分析，nouveau `init.c` 同构）：3 位 exec 标志、条件门控写不跳块（0x5b/0x5c 在 init_exec=0 时落穿不执行）、`0x71` 结束当前帧、`0x72` 复位执行位、`0x33/0x36` 重复（顶层孤立 0x36 no-op；深度上限 64）、0x65 RESET 强制置执行位并在 0x184c/0x1850 RMW 恢复、0x91 同址多写、0x97 32 位回绕、0x5f dmask/shift mod 32。真机 replay **不**用宿主 VM（PLM 会挡宿主 L0 写 EN_SW/OPT）；VM 仅用于离线测试/分析。
- 构建器 walk：覆盖重叠拒绝；0x58/0x8f/0x91 多写展开到每个目标地址；0x5a 从 ROM 解析值；0x65 记录 data1/data2 与 0x184c/0x1850 RMW；JUMP 同时走 fallthrough 分支；0x6b 间接 SUB 拒绝；**表操作码写入展开**：0x32 IO_RESTRICT_PROG 记录全部候选值写、0x6F MACRO 查 BIT 'I'+0x04 宏表记录实际 addr/data、0x96 XLAT 记录 daddr RMW 写；**unknown script**（BIT 'I'+0x0e）一并 walk；地址按 nouveau `init_nvreg` 清低 2 位并拒绝可落入 NV_FUSE 的 flag-mangled 地址；主脚本 + 全部 script-table 项合并校验；RAM group 数默认从 BIT 'M' 推导（nouveau `nvbios_ramcfg_count`），`--ram-group-count` 可覆盖。
- 上传安全：`pmu_upload_plan` 解析 BIT 'I' tables/boot scripts 与 BIT 'p' app（实现 nouveau `nvbios_addr` 的 image0/0xE0 expansion 指针调整）；校验补丁 entry/payload spans 与 trailer 全部落在将被上传的 boot-scripts blob 内且互不重叠；上传序列按 nouveau `gm200_devinit_post`（PMU Falcon reset：`0x10a048` mask 清、`0x10a014=0xffffffff`、**GP102+ PMU PRI/Falcon reset `0x10a3c0` 1→10 reads→0→10 reads（保持 PMC_ENABLE.PMU 时钟开启，_nv052252rm / Host XVE SW_RESET）**、`PMC_ENABLE.PMU` 清低/置高均轮询到位、延迟 1 ms、`0x10a040` 写回、`0x10a10c & 6 == 0` 连续 3 次空闲 scrub 等待、`0x10a084=PMC_BOOT_0`；随后 0x10a180.. IMEM、0x10a1c0.. DMEM，**数据上传后先读回 app args 字与 ROM 期望值比对**，不符立即中止并打印 PMU SCTL/CPUCTL/PMC/PLM 状态，再上传 tables/scripts、`0x10a104/0x10a10c/0x10a100 exec`、`0x10a040 mailbox 0x5000`，等待 bit 0x2000；PRE_OS 前再 reset）。`0xdead5ec2`（DEAD5EC*）是 Falcon reset scrub 填充值：出现在已上传的 DMEM 地址即说明写入未落地（reset/scrub 晚到、HS/lockdown 或时钟未开）。FUSECTRL 白名单在构建期 + 上传前复验强制（静态解码 + 表操作码展开）；FUSEWDATA/FUSEADDR/FUSETIME 永不写；PROM 读回 poison 只认 `0xBADFxxxx`（合法 VBIOS 可含未用 `0xFFFFFFFF` 字，GP102 `86.02.39.00.01` 有 5685 个，首现 `0x4ab4`）。
- 构建器：定位 BIT 'I'（`devinit_structs`，不硬编码 `0x85b9`）→ 控制流 walk → 沿入口 JUMP 链找**第一条 CALL**并重定向到 payload（保证 zero-sense 在 stock devinit 之前执行）；空闲 0x71 padding（未被解码覆盖且非 call/jump 目标）放入 payload → 每段 seam 用 `0x5B CALL` + `0x71 DONE`（末段 CALL 被顶替的入口 CALL 目标，其 DONE 回到 seam 的 DONE 再回到 entry+3 继续原 stub；实机证明 `0x5C JUMP` seam 会让 PMU DEVINIT VM 卡在 app PC 0x36e6）→ 镜像链逐镜像加性校验和修复（nvoc 规则）→ 复解码 + 熔丝门复验；分块只切在指令边界，空闲 0x71 总量不足时 fail-closed 并列出所有可证明空闲的 run（**绝不静默省略写**）。
  - **payload 容量与尺寸**：普通 TPC payload 123 B（无 NVENC）/118 B（NVENC，`0x58` 合并 `0x2163c..0x21648` 四连续影子）。
  - **surface payload（GP104/GP100，单遍）**：三组 `0x58` 连续对（`0x21350/54`、`0x2122c/30`、`0x21690/94`）+ 四/三只影子 ZM + 末四只影子 `0x58`。GP104：142 B（无 NVENC）/151 B（带 NVENC）；GP100：因省略只读 `0x211f8` 写，133 B/142 B；GP100 GPU0/GPU1 的 TPC-only 释放也走 surface payload。空闲 0x71 不足时 fail-closed。
  - **两遍 payload（PR #674，replay/full 且释放 NVENC 时自动）**：pass1 = zero-sense + `EN_SW` + `OPT_NVENC_DISABLE` 目标 + 八只影子（GP104 109 B，GP100 100 B，去掉只读 0x211f8）；pass2 不带 zero-sense、不写影子 = `EN_SW` + 三组 GPC/TPC/PES + CP 对 + NVENC（60 B；非 surface 27 B）。P4000 实测空闲槽 100+31 B（扣除 CALL+DONE seam 后可用 123 B）：单遍 151 B 必然 fail-closed，两遍 pass1 按指令边界跨槽放置（87+22 B）、pass2 单槽放下。
- **NVENC 两遍（PR #674，replay/full 已自动）**：单遍清 `OPT_NVENC_DISABLE` 只填 `PTOP_DEVICE_INFO`，NVENC1 仍可能 `0xbadf1301`；需要两遍：pass1 → stage1 读回 → Host `XVE SW_RESET`（上游 `bifDoFullChipReset_GP10X` 等价：清 `PMC_ENABLE` 引擎位 `0x402cd1d0`、置 `XP_PL_CYA_1 0x8c300` bit4 `BLOCK_HOST2XP_HOLD_LTSSM`、脉冲 PCI config `0x718` bit0 4 ms 后按定义掩码 `0x0ffffff7` 释放、清 hold bit4；保留 `EN_SW`/`OPT`/Row0/1 影子）→ pass2（不 SBR、不再 zero-sense）。两个镜像在任何 final 上传前各自冷 probe 捕获 H0/H1。**绝不写 XVE GPU_RESET（cfg `0x700` bit0，PR #630 实测挂死主机）**。registry/romoverride/vbios 镜像车道保持单遍，会打印 NOTE；NVENC1 可用性仍应以编码工作负载或 NVENC1 BAR0 读回证明，不能只凭 `STATUS_OPT_NVENC=0`。
- 工具自带 `falcgen bip3-dis` / `bip3-walk`：可离线对任何 256 KiB VBIOS dump 做反汇编/控制流直方图/熔丝门裁决；真机 dry-run 会打印 PMU upload 计划与预计写步数（PR #665 报告 9290 步、GP106 9397 步；**本工具计数仅为写步数估算，不含 falcon reset/读/poll，不可与 PR 数字一一等同**）。
- **NVENC 写（PR #674）**：stock/plan/readback 增加 `OPT_NVENC_DISABLE` (`0x21414`)、`OPT_NVENC_DEFECTIVE` (`0x215dc`)、`STATUS_OPT_NVENC` (`0x21d68`)。默认在 stock 有非缺陷禁用位时自动清 `OPT_NVENC_DISABLE` 并读回；快照 poison 时跳过 NVENC、不阻塞 TPC。replay/full 自动执行上述两遍 + SW_RESET（stage1 读回单独验证 EN_SW/NVENC/shadows 且 OPT_TPC/GPC/PES 仍 stock，SW_RESET 后再验证保留态），最后完整读回；镜像车道（vbios/registry/romoverride）保持单遍并打印 NOTE。**绝不写 XVE GPU_RESET（cfg `0x700` bit0）**。

## 5. 真机首次运行清单（未验证项一目了然）

1. 先跑 `--pascal-unlock --dry-run`（无 GPU 写/复位；但 Windows 传输 helper 若未运行可能被部署/启动）：确认打印的 `entry`/`entry-call`/`scripts`/`oracle` 区间与 `pmu` 上传计划合理；`falcgen bip3-walk <rom>` 可额外离线查看操作码直方图与表操作码展开（`MACRO`/`XLAT`/`IO_RESTRICT_PROG` 若指向 fuse 块会在构建期拒绝）。
2. 确认 BIT 'I' 主脚本入口是 CALL/JUMP 链，入口第一条 CALL 会被重定向（`entry-call` 字段；不再要求 no-op CALL）。PR #665（GTX 1080 Ti VBIOS `86.02.39.40.92`）实测：DEVINIT container `0x840b..0xcc55`（18506 B），entry stub `0x8433`，48 B trailer `0xcc25`，空闲 0x71 区 `0xc5e7..0xc64b` 与 `0x85ed..0x860b`。dry-run 的 `patch` 行应打印 entry `0x8433`、`entry-call=0x8433`（若入口是 JUMP 链则打印链尾 CALL 偏移），`pmu` 行应显示 scripts `18506 B @0x840b`，`oracle` 行应显示 trailer `0xcc25`。写步数仅供参考（口径见 §4）。
3. trailer 位置（replay 自动 / image 车道）：`--trailer-offset` 默认启发式（全脚本最大覆盖后跳过 0x71 padding 的 48 B 稠密块），必须位于上传的 boot-scripts blob 内且不与补丁区间重叠；PR #653 GP106 实测 `0xd27d`，PR #665 GP102 实测 `0xcc25`。replay 会自动 probe→捕获→写 final trailer，无需手工提供 H0/H1。
4. PMU DMEM oracle 槽位：**不硬编码**，按 `BRSS` 标记相对布局定位 `H0 = BRSS+0x24`、`H1 = BRSS+0x44`（各 16 B）。PR #665 GP102 卡标记 `0x48c` → 检查值 `0x4b0`/`0x4d0`；更早 GP104 ROM 标记 `0x4bc` → `0x4e0`/`0x500`；活的 `--pmu-dmem-dump 0x400-0x600` 可对拍端口编码。捕获值必须通过填充/poison/stock 三个槽位/`H0==H1` 校验。replay 的 probe 必须返回预期拒绝 `0x7000`，若返回其他值工具会拒绝继续并保持 GPU disabled（不进入 final）。
5. `RAM_RESTRICT_ZM_REG_GROUP`（0x8f）：离线补丁解码的 group count 默认从 BIT 'M' 推导（nouveau `nvbios_ramcfg_count`）；dry-run 会打印使用的 count，可用 `--ram-group-count` 显式覆盖。PMU 原生执行脚本，`--ram-group`（index）仅为兼容保留、真机不再由宿主选择组。
6. `--pascal-force-multi-tpc`（`ssdiag`） / `--force-multi-tpc`（Python）：GP102 0x21 释放 2 只 TPC，GP104 P4000 释放 6 只，GP100/P100 全量释放 6 TPC（12 SM），都必须显式给出；只在显式接受"可能缺陷 bin"风险时才用。**不要**为了跑通而随意加。只想释放单只 TPC 时用 `--pascal-release-tpc GPC0,TPC1`（Python 为 `--release-tpc`）选定一只，不需要 force 旗标。
6b. **GP100/P100 与 GP108/MX150 待物理验证**：本地只有 P100 只读证据（15fa 两卡：48/60 SM 与 60/60 SM 的 OPT/STATUS/FS 形态）；P100 上 zero-sense 物理执行、two-pass/复位行为、`0x211f8` 只读影子约束和 GPC/PES 完整释放均**待真机验证**。GP108 已按全量 Pascal die 策略放行（包括 MX150 等），但没有专项物理 zero-sense 记录；不要在没有专项实验记录的情况下把规划成功当作解锁成功。
7. Windows 首次运行：确认没有热插拔槽（上游桥 Slot Capabilities；PR #665 X570 根端口 `slot features 0x42580/0x1400000` 低 7 位为 0）；关掉可能占用 HDMI 音频的应用（工具会尝试禁用伴随音频并在必要时暂停 Windows Audio，失败仍以 GPU problem code 22 为硬门）；不要在有驱动挂死/黑屏挂起时强行继续。PR #665 记录 PMU mailbox：脚本被接受 `0x10a040=0x40007007`，被拒绝（trailer/脚本校验失败）`0x7000`——但**读回仍是唯一判据**。
8. Windows registry / `romoverride` 车道为 **EXPERIMENTAL**：nvoc 考古仅在 nvlddmkm 528→621 字符串面确认 `vbios` 键存在，未在 Pascal 驱动上实证；`romOverride` 片段链按 nvoc 格式实现并 fail-closed 校验，但同样未在 Pascal 驱动上实证。两条车道都只支持单遍镜像（P4000 的 NVENC 两遍请用 replay）；用完必须 `--pascal-unlock-clear`（会恢复 probe 前备份的 `vbios`/片段链）。

## 6. 恢复 / 回滚手册

| 场景 | 恢复 |
|---|---|
| 解锁后想回厂 | `ssdiag --pascal-reset-default --select "<unique>"` 在系统内清持久覆盖 + 禁用设备 + SBR 冷复位 + 恢复 PCI 配置 + 启用设备并读回 stock 拓扑（不需要重启；volatile，不写 OTP/flash）；或直接重启/断电 |
| replay 中途 STOP/异常 | 完全断电后正常 Windows 引导；总线复位也可；**同会话不重试** |
| Linux 崩溃状态文件 `/tmp/nvuu-pascal-unlock-state.json` | 按文件 units/containers 手动 `systemctl start` / `docker start`，删除状态文件 |
| Windows registry / romoverride 车道后卡 code 43 | `ssdiag --pascal-unlock-clear --select "<unique>"`（不需要 BAR0/驱动可用；清除 `vbios`、`romOverride00..FF` 与旧三位名并恢复备份的既有值/链；多卡系统必须精确 `--select`）；或 `ssdiag --pascal-reset-default --select "<unique>"` 清覆盖并 SBR 复位；或设备管理器卸载设备/重启 |
| Windows 首次 PMU 上传前失败 | `ReenableGuard`/`AudioGuard` 自动恢复设备与音频（音频设备与 Audiosrv） |
| Windows 首次 PMU 上传后失败/读回不符 | 工具先保持 GPU disabled（problem code 22），**自动再发一次 SBR**（`sbr[recovery]`，验证 `PTOP_SCRATCH1=0`、`EN_SW_OVERRIDE=0`）让 GPU/PMU 回到冷态，随后自动 `pnputil /enable-device`；若仍非 problem=0（例如 code 43），自动 `pnputil /remove-device "<GPU instance>"` + `pnputil /scan-devices` 并轮询 20 s。SBR 失败或仍未恢复时保持 disabled 并提示完整断电/重启；HDMI 音频由 `AudioGuard` 恢复；**任何失败都不同会话重试** |
| Windows 超频挂死后禁用很慢/控制台丢失/黑屏（PR #665 现场） | 等待禁用完成或强制重启；重启后正常引导原厂驱动，回到 stock SM；不要在挂死状态同会话重试 |
| 任何"看起来成功" | 读回清单 + CUDA/GPU-Z SM 数 + 满载逐块校验 |

## 7. 文件地图

| 路径 | 内容 |
|---|---|
| `tools/falcgen/src/bip3.rs` | BIP3 解码/控制流 walk/熔丝门/payload 字节（权威 Rust 实现；Volta 期操作码全量收录） |
| `tools/falcgen/src/main.rs` | `bip3-dis` / `bip3-walk` 子命令 |
| `tools/ssdiag/pascal_unlock.rs` | `#[path]` 复用 bip3.rs + 离线 BIP3 VM/补丁器 + PMU upload/run（gm200_devinit_post）+ 逐 die 几何（GP100/GP102/GP104/GP106/GP107/GP108）+ GP104/GP100 surface/两遍 NVENC XVE SW_RESET 规划/读回 + Windows 事务/replay/registry/romoverride 车道/clear（大写两位 hex + 旧三位 + 备份恢复）+ PR #665 音频/热插拔护栏 + 只读 PMU DMEM/IMEM dump 诊断（`--pascal-pmu-dmem-dump` / `--pascal-pmu-imem-dump`，code 43 可用；IMEM 读非安全/安全两 bank） |
| `tools/ssdiag/main.rs` | `--pascal-unlock*` 旗标/冲突门/分发/帮助；Pascal 只读扫描（PR #655 GP100 FBP0..7 动态长度） |
| `tools/diag-unlock.py` | Python 独立镜像（BIP3 段 + `_run_pascal_unlock` 双车道 + `--pmu-dmem-dump`）；GP107/GP108 3-bit 槽位；GP100/GP102/GP104/GP106 surface 规划与 SM 换算（2 SM/TPC、64 cores/SM）；全量 Pascal die 放行（无 device-ID allowlist）；PR #655 FBP 槽数与 `--bdf` 严格匹配 |
| `tools/tests/test_diag_unlock_pascal_unlock.py` | 离线测试（合成 ROM、共享金标向量 [1,1,4,1,1,1,1,1]→123 B、GP100/GP102/GP104/GP106/GP108 几何与 surface/容量/故障注入、GP100 poison 影子策略、RD 读回） |
| `tools/tests/test_diag_unlock_pascal.py` | 只读扫描测试（GP100 8-FBP 槽位、GP107/GP108 槽位、`--bdf` 过滤） |
| [`docs/evidence/pascal-gp106-gp107-0102/`](evidence/pascal-gp106-gp107-0102/README.md) | PR #653 原始证据（已合并） |
| [`docs/evidence/gp102-1b06-ssdiag-0102/`](evidence/gp102-1b06-ssdiag-0102/README.md) | GP102 1080 Ti 只读扫描基线（`OPT_TPC_DISABLE=0x21`、30/30 拓扑） |
| [`docs/evidence/gp104-1b81/`](evidence/gp104-1b81/README.md) | GP104 GTX 1070 证据归档（VDE 载荷、G2 IMEM 缺陷、复位层级） |
| [`docs/evidence/gp104-1bb1-p4000/`](evidence/gp104-1bb1-p4000/README.md) | Quadro P4000 证据（PR #674：14→20 SM + 1→2 NVENC，两遍 Host `XVE SW_RESET`；参考卡，全量策略下无需白名单） |
| [`docs/evidence/gp100-15fa-ph402-32g/`](evidence/gp100-15fa-ph402-32g/README.md) | P100 GP100 15fa 只读证据（6 GPC × 5 TPC × 2 SM/TPC、CP 子集镜像、0x211f8 L0 PRIV_VIOLATION；zero-sense 物理验证待做） |
| `docs/evidence/gp102-1b06-30sm-0102/` | PR #665 原始证据（合并后可见） |
| [`docs/evidence/gp102-1b06-30sm-ssdiag-0102/`](evidence/gp102-1b06-30sm-ssdiag-0102/README.md) | ssdiag `--pascal-unlock` 实机 30/30 TPC + GPU-Z 截图（8 卡 10 系服务器验证，Gigabyte GTX 1080 Ti `1458:376b` / VBIOS `86.02.39.40.59`） |

## 8. Maxwell（GM10x/GM20x）现状（2027-01-02 调研）

- **结构同源**：GM200/GM204/GM206 走 `gm200_devinit_post` PMU DEVINIT 路径（与 Pascal 同构）；GM107/GM108 走宿主侧 `nvbios_post`→`nvbios_init`，结构性不同，不在当前解锁轨道。
- **GM200 ROM 形状**（调研实测）：BIT 'I' v1（len 0x1c、20 B 入口 stub）、同一 `0x21000` PTOP_SCRATCH1 RMW 字节序列、48 B trailer，操作码词汇与 Pascal 一致。
- **未知项**：Maxwell 熔丝寄存器映射（`EN_SW_OVERRIDE`/`FUSECTRL`/`OPT_TPC_DISABLE`）**未确认**（envytools 无 `dev_fuse.h` Maxwell 条目），因此**不做任何 Maxwell 解锁事务**；核心解锁必须按 die 重新抽取+审计（跨族移植 ≠ 改常量）。
- **已落地**：两工具的 `--fuse-window` 已扩到 `maxwell`/`maxwell2`（die `0x110..0x12F`）：只读 **RAW** 扫描共享 0x21000 option-bank 一页 `0x21000..0x21ffc`（跳过只写 `0x2100c` FUSEWDATA）。无 Maxwell 名称目录——Pascal 目录名称**不适用**，只打印 scout 锚点（0x21000 FUSECTRL / 0x21040 EN_SW_OVERRIDE / 0x21354 OPT_TPC_DISABLE / 0x21c1c STATUS_OPT_GPC / 0x21c38+4i STATUS_OPT_TPC_GPC，仅是 Pascal 语义，须读回验证）。`--reapply`/`--fuserows` 拒绝；`--fuse-json` 写 `die=maxwell|maxwell2` 的 partial 对象。
- **几何备忘**（将来立项）：GM200 6×4、GM204 4×4、GM206 2×4、GM107 1×5、GM108 1×3。

## 9. Kepler（GK10x）现状（2027-01-02 调研，只读，不支持）

结论：**结构与 GM107/GM108 同类且更差，不进入事务支持**；当前工具不识别（`family_of` 从 die 0x110 起，Kepler die 0x0e4/0x0e6/0x0e7/0x0f0/0x0f1/0x108/0x106/0x0ea 落到 unknown die 只诊断；OGK 565/580/615 的 `nv_arch.h` 已从 Maxwell 0x110 起步，无 Kepler HAL/`dev_fuse.h`）。

- **devinit 在宿主侧**：nouveau `gf100_devinit_new` → `nv04_devinit_post` → `nvbios_post` → `nvbios_init`；BIT 'I' 实测为 **v1、length=0x12（18 B）**，没有 GM200+/Pascal 的 `+0x14..+0x1a` devinit tables/boot scripts 指针，进不了 `gm200_devinit_post`（该路径要求 len≥0x1c）。
- **无 PMU DMEM oracle 依据**：48B H0/H1 trailer 是 Pascal PMU DEVINIT 容器的一部分；Kepler 脚本尾部虽常见 48B 密集块，但其语义/是否被宿主编译器校验**未知**，不能照搬 calib→probe→final。Kepler 最后驱动分支 470.x/472.x 是否消费 `vbios=` 亦未验证。
- **BIP3 工具链缺口**：Kepler 期操作码 `0x55 INIT_POLL`（3 B，envytools printscript 缺）、`0xab/0xac`（open-gpu-doc core82）当前解码表未收录；主脚本含 `IO/CR/I2C/XLAT/MACRO` 等 decode-only 操作码（样本约 2.4–3.8%），`0x8f RAM_RESTRICT_ZM_REG_GROUP` 常见且需 `--ram-group-count 8`。默认 replay 会按设计零写中止。
- **熔丝映射零证据**：Kepler `0x21000` 在 nouveau 是 FUSE 读使能语义（`PUNITS 0x22400 bit11` + `0x21000 bit0` + 读 `0x21100+addr`），与 Pascal `FUSECTRL` 不同；`EN_SW_OVERRIDE`/`OPT_TPC_DISABLE`/Row0/1 影子/zero-sense 无任何公开来源。3 份样本 ROM 均未写 `0x21000..0x21fff`；PUNITS 仅有 `HW/SW_TPC_DISABLE_MASK`（`0x22508/0x22588`），无易失清除证据。盲写熔丝控制有永久 OTP 风险，禁止。
- **几何备忘**：GK104 4×2、GK106 3×2、GK107 1×2、GK110 5×3、GK208 1×2、GK20A 1×1（每 TPC 1 SMX = 192 CUDA core）。
- **可选低成本后续**（未做）：仅加 `family_of` 识别（`0x0E0..0x10F` → `FEAT_NONE`）与只读 RAW `--fuse-window` 页扫描（不套 Pascal 名称、不提供 `--reapply`/`--fuserows`/`--pascal-unlock`）；真做前需桌面 GK104/GK110 ROM + 470 驱动只读采样。

## 互链与来源

- [pascal-gp104-methods.md](pascal-gp104-methods.md)（VBIOS/VDE 载荷、oracle、复位层级、禁止清单）· [pascal-gp104-status.md](pascal-gp104-status.md) · [gate-inventory.md](gate-inventory.md)
- PR #653（GP106 9→10 SM run1/2/3 日志、GPU-Z 截图、P600/GTX1080 熔丝扫描）
- PR #665（GP102 28→30 SM，Windows 11，BRSS 相对 oracle 槽位 `0x4b0/0x4d0`，HDMI 音频/Audiosrv/热插拔现场教训）· #578 · #630
- 上游：[envytools](https://github.com/envytools/envytools) nvbios（init 表操作码）、Linux nouveau `nvkm/subdev/bios/init.c`（执行语义）、nvoc `vbios` crate 与 `vbios_override.rs`（Windows 注册表车道与校验和规则）

## 修订记录

- 2027-01-02（全量 Pascal die 放行）：取消 PCI device-ID allowlist；所有 `10de` ID 只要 `PMC_BOOT_0` die 命中 GP100/GP102/GP104/GP106/GP107/GP108 均放行（全部 10 系、MX150/GP108、P104-100 1b87、P106 矿卡、P100 等）；`ssdiag`（unlock + reset-default）与 `diag-unlock.py` 同步，非 Pascal die/不可解析 ID 仍拒绝。
- 2027-01-02 初版：PR #653 整合（falcgen bip3 + ssdiag + diag-unlock 双车道 + 测试）。
- 2027-01-02：`--fuse-window` 扩到 Maxwell/maxwell2（只读 RAW 0x21000 页扫描，无名称目录；核心解锁未做）。
- 2027-01-02：结合 PR #665 泛化到证据 allowlist（GP106 1c02 / GP102 1b06 / GP104 1b81）与逐 die 几何（GP102 6×5、GP104 4×5、GP106 2×5、GP107 3-bit 槽）；oracle 改为 BRSS 相对偏移；Windows 增加 problem code 22 硬门、HDMI 音频伴随禁用/Audiosrv 暂停、热插拔槽拒绝；BIP3 引擎按 nouveau 语义全面补齐并加回归测试；补 Kepler 调研小节。
- 2027-01-02：按 PR #665 更新方法表更正 replay 载具——从"宿主 BIP3 VM 直接写 BAR0"改为 nouveau `gm200_devinit_post` 的 **PMU upload/run**（BIT 'p' app 0x04 + BIT 'I' tables/boot scripts → PMU 0x10a000 块；宿主 L0 写 EN_SW/OPT 被 PLM 挡）。新增 BIT 'M' ramcfg 自动组数、image0/0xE0 指针调整、PMU upload plan 预校验与 1080 Ti 实测参照值（container 0x840b..0xcc55 / entry 0x8433 / trailer 0xcc25 / mailbox 0x40007007 vs 0x7000）。
- 2027-01-02（复审修复）：replay 接入自动 trailer oracle（probe 0x7000 → PMU DMEM H0/H1 → final trailer → 第二次 SBR → final upload 0x40007007）；补 PMU Falcon reset（DEVINIT/PRE_OS 前）；payload 改为重定向入口第一条 CALL 以保证先于 stock devinit（JUMP 接缝不增栈深）；熔丝门补表操作码展开（0x32/0x6F/0x96）、unknown script、`init_nvreg` 低 2 位与 flag-mangled 地址；`--pascal-rom` live 比对 fail-closed；Windows 音频处理移到 GPU disable 之前、首次 PMU 上传后失败保持 disabled；Linux 复位前解绑 HDMI audio、修复部分卸载/状态文件字段；修正写步数口径与文档。
- 2027-01-02（1080 Ti 实机 BRSS 取证）：实机 DMEM dump 显示 GP102 `86.02.39.00.01` 的 oracle 标记位于 `0x48c`，但字节序为 `53 53 52 42`（"SSRB"，即 dword `0x42525353` 的小端字节序），而非之前假定的 ASCII `BRSS`；`H0=0x4b0`、`H1=0x4d0` 与 PR #665 一致，常量 DMEM digest 在 `0x490`。`pmu_dmem_find_marker` 现同时接受 `BRSS` 与 `SSRB` 两种字节序。该次实机同时验证 recovery SBR 让 GPU `problem=0` 干净恢复（无需卸载/重扫）。
- 2027-01-02（失败恢复自动化）：PMU 上传后失败路径在保持 disabled 时自动追加 `sbr[recovery]`（桥控制 bit6 脉冲 2 ms + 500 ms + 恢复 4 KiB config + 冷断言），清除 PMU/GSP/GPU 易失运行态后再自动 `enable-device`；problem 不为 0 时自动 `pnputil /remove-device` + `/scan-devices` 轮询重绑（仅接受 `PCI\VEN_10DE&DEV_...` 实例）。实测：probe 已执行（`CPUCTL=0x10`）时，PMP 重扫不一定会复位硬件，需要该额外 SBR。
- 2027-01-02（1080 Ti 实机 probe 通过后校正）：PMU DMEM 0x400..0x800 扫 `BRSS` 时窗口内**混有有效 `0xffffffff` 表项**（tables 上传到 DMEM 0x4e0，table+0x138→DMEM 0x618）和未用 `DEAD5EC*` scrub 槽；旧 `pmu_dmem_read` 遇任意 poison/scrub 字就整窗报错，导致 probe 已成功（mailbox 0x7000）却报 `BRSS marker not found`。现按原样收集窗口内每个 dword，由 marker 搜索与 digest 校验判断；digest 校验额外拒绝全 scrub 填充。Windows `pnputil` 输出解码（GBK）同时确认修复。
- 2027-01-02（romoverride driver-probe 不可行 → 工具 PMU probe）：1080 Ti 上 SBR + PnP 启用后驱动确实报 code 43，但 auto-apply 随后读 PMU DMEM 找不到 `BRSS`。新增只读诊断 `--pascal-pmu-dmem-dump` / `--pascal-pmu-imem-dump` 实测：DMEM 全为 `0xDEAD5EC2` scrub 填充，IMEM 非安全/安全两 bank 全为 `0xF0A00040` 填充（指针读与 `READ_AUTOINCR` 一致），`IMEMC=0x81000000`（bit31 secret scrubber active，bit24 AINCW），`SCTL=0x3002`/`CPUCTL=0x20` 回到冷态——Windows 失败启动清理复位了 PMU，oracle 不残留。registry/romoverride 的 `auto-apply` 因此改为：禁用 + SBR → **工具自己的 PMU probe**（预期 0x7000）→ 捕获 H0/H1 → 写 final → 禁用 + SBR + 启用驱动加载 final → 读回验证；最终镜像仍由 Windows 驱动经 registry/romOverride 加载执行。auto-apply 启动时的 stock snapshot 仍要求驱动健康（PGRAPH 上电后 GPC_FS 才可读）：若旧流程已把 armed override 弄成 code 43，先执行 `--pascal-reset-default --select <bus>` 恢复 stock 驱动，再 `--pascal-phase arm`，再 auto-apply。preflight/reset-default 的 problem=0 等待同时要求 `status & DN_STARTED(0x8)`，避免驱动尚未启动时把瞬时 problem=0 当成健康而读到 GPC_FS poison。
- 2027-01-02（1080 Ti 实机校正）：BIP3 补 Pascal PMU 专有操作码 `0xAF`（表写，行×寄存器展开）、`0xAC`（13 B 只读内联条件）、`0x9E`（1 B no-write）；熔丝门改为 stock baseline 白名单（stock GP102 合法写 35+ 个 NV_FUSE OPT 影子，仅允许逐字节不变的 stock `(addr,val,rmw)`，新增/改动写仍严格门控）；PROM 读回只拒绝 `0xBADFxxxx`，允许未用 flash 的 `0xFFFFFFFF`（修 `PROM read poison at 0x00304ab4`）；PMU Falcon reset 补 GP102+ `0x10a3c0` PRI hold/release、PMC 低/高电平轮询、连续空闲 scrub 采样，并在 app data 上传后读回 args 字校验落地（`0xdead5ec2` = Falcon reset scrub 填充，提示 reset/scrub 晚到或 HS/lockdown；错误串附 SCTL/CPUCTL/PMC/PLM 快照）；Windows `pnputil` 输出按 OEM/ANSI 代码页解码（修中文系统 GBK mojibake，含重定向日志）。
- 2027-01-02（1080 Ti final DEVINIT 超时诊断）：实机 final script 轮询 2 s 只见 `0x40005007`（缺 bit `0x2000`），按 PR #665「每次运行约 2–3 s」把等待扩到 10 s；失败路径新增 `CPUCTL/EXEC_CTL/SCTL/EXCI/RSTAT0/RSTAT3` 与解锁寄存器（`EN_SW_OVERRIDE`/`OPT_TPC_DISABLE`/`FUSECTRL`/`PTOP_SCRATCH1`/`STATUS_OPT_TPC`/`GPC_FS`）读回，用于区分脚本仍在跑、HALT/故障与写已发生但状态位未置。
- 2027-01-02（1080 Ti 10 s 超时诊断）：加长到 10 s 后仍停在 mailbox `0x40005007`（bit `0x2000` 未置）、`CPUCTL=0`（PMU 仍在跑），但读回 `EN_SW_OVERRIDE=1`/`OPT_TPC_DISABLE=0`/`STATUS_OPT_TPC=0`/`PTOP_SCRATCH1=2`/`FUSECTRL=0xc0040000` 与 PR #665 成功态一致——解锁写已落地，卡在脚本收尾/报告路径。新增：(1) payload 分块只允许落在指令边界（旧算法按 padding 容量硬切可能切断 9 B ZM_REG，Python 同步）；(2) replay 前先跑**原厂 stock 脚本对照**（预期 mailbox `0x40007007`，失败则直接判定 PMU reset/upload 路径问题，不进入补丁/解锁）；(3) 失败时额外打印 `PMC_ENABLE`/`STATUS 0x4c`/`CAPS2`/八影子读回及 `gm200_flcn_tracepc` 分支历史 PC。
- 2027-01-02（Gigabyte 1080 Ti 卡挂起点定位）：stock-control 通过（mailbox `0x40007007`、`CPUCTL=0x10`）→ PMU reset/upload 路径无问题；final 解锁写全部读回（`EN_SW=1`/`OPT_TPC=0`/`STATUS_OPT_TPC=0`/`FUSECTRL=0xc0040000`/`PTOP_SCRATCH1=2`），但 PMU 仍在跑（`CPUCTL=0`、`PMC_ENABLE=0x40003020` 处于 devinit 中途），分支历史在 app PC `0x36e6` 自旋。该卡 stock `OPT_TPC_DISABLE=0x2000001`（GPC0.TPC0 + GPC5.TPC0 被熔断，和 PR #665 卡 GPC0/GPC1 不同）；新增 `--pascal-release-mask HEX` 可只释放子集 TPC（如 `0x1` 只放 GPC0.TPC0、`0x2000000` 只放 GPC5.TPC0）以判别是否有禁用 TPC 实际不可用/导致 devinit 轮询卡死；stock-check 成功时也会打印完整对照态（含八影子）。
- 2027-01-02（恢复尾部 PnP 循环 + 诊断 payload 模式）：`leave_disabled` 在 recovery SBR → enable/remove-rescan 成功后追加一轮 `disable-device`→`enable-device` 循环（避免下一次运行 stock snapshot 读到未就绪的 `GPC0_FS=0xbadf3xxx`）；新增 `--pascal-payload-mode full|noop|fuse|ensw|shadows`（同 123 B / 同 chunk 布局，noop 为 41×1us TIME），用于隔离注入流程与具体寄存器写；`--pascal-release-mask 0` 已实测仍卡在 `0x40005007`/app PC `0x36e6`，确认故障与 TPC 释放无关。
- 2027-01-02（noop 隔离 + seam 改 CALL）：`--pascal-release-mask 0 --pascal-payload-mode noop` 读回全部 stock（EN_SW=0/OPT=0x2000001/影子全 1）仍未到 mailbox `0x2000`，同卡同 app PC `0x36e6` 自旋 → 确认故障在补丁注入链本身，与被写寄存器无关。把 payload chunk seam 从 `0x5C JUMP` 改为 `0x5B CALL`（CALL next + 尾随 `0x71 DONE` 逐帧返回；与 PR #653 的“各段 CALL next; STOP 串接”一致），入口仍重定向首个 CALL 到 chunk1。Rust `patch_image` 与 Python `pascal_patch_image` 同步；新增恢复尾部 disable-enable 循环已在实机日志确认执行并回到 problem=0。
- 2027-01-02（CALL seam 实证通过 + GPC_FS 延迟校验）：实机 `--pascal-release-mask 0` 在 CALL seam 下首次 `DEVINIT final upload/run OK: mailbox=0x40007007 preos=ran`，EN_SW/OPT/STATUS/八影子/scratch/FUSECTRL 全部读回通过；唯一 mismatch 是 `GPC_FS=0xbadf1200`，原因是 DEVINIT 成功后 `PMC_ENABLE=0x40002121`（PGRAPH bit12 关）GPC 窗口被门控，旧检查在 PGRAPH 未上电时读 GPC_FS 产生假阴性。现 `readback_verify` 仅在 `PMC_ENABLE bit12=1` 时校验 GPC_FS，并在重新启用设备/驱动加载后轮询 PGRAPH 上电再补验 GPC_FS（不可读则 warning）。CALL seam 同时让后三个影子写入生效，证实此前 `0x5C JUMP` 在真实 PMU DEVINIT VM 上导致链路中断。
- 2027-01-02（preflight 自愈）：`stock_snapshot` 在任何设备写之前若因 `GPC0_FS unreadable`（或其它 `GPC*_FS unreadable`）失败，自动执行一次 `pnputil /disable-device` → `/enable-device` 循环、等待 `problem=0` 与 BAR0 存活（必要时重新 `walk_candidates` 取 BAR0），确认 `PMC_BOOT_0` die 不变后重试一次 stock snapshot；仅此一次 preflight 重试，随后失败仍零写拒绝。
- 2027-01-02（第二张 1080 Ti 的 PGRAPH 门控兜底）：另一台未接显示器的 1080 Ti 在自动 disable-enable 循环后 `GPC0_FS` 仍读 BADF（驱动尚未/未将 PGRAPH 上电；全局寄存器可读说明不是 BAR0 映射丢失）。preflight 现在在循环后最多轮询 10 秒（200 ms 间隔、只读 stock snapshot）；超时后若 `PMC_ENABLE.PGRAPH=0` 且为非 surface die（GP102/GP106/GP107/GP108），按 `OPT_TPC_DISABLE` + die 几何推导期望 `GPC_FS` 低字节（`width - popcount(remaining disabled)`）并继续，驱动重新上电后仍照常校验真实 `GPC_FS`，不可读则保留 warning（需 GPU-Z/CUDA 复核）；错误串同时打印原始 poison 值与 `PMC_ENABLE`/PGRAPH 状态。Python `diag-unlock.py` planner 同步推导逻辑。
- 2027-01-02（PR #674 NVENC 写接入 + 实机成功收尾）：payload/stock/plan/readback/verify 增加 `OPT_NVENC_DISABLE`（stock 非缺陷禁用位自动清零，defect 位保留，poison 时跳过不阻塞 TPC）；带 NVENC 写的 payload 用 `0x58` 合并最后四只连续影子为 118 B；同步 Python `diag-unlock.py`、falcgen `bip3` 白名单与双实现测试。
- 2027-01-02（Pascal 吸收轮：#630/#674/#655 + GP108/GP100）：GP104 surface 规划/读回（GPC/TPC/PES + `_CP` + STAT/FS）；0x58 成对写入把 GP104 surface payload 压到 142 B/151 B，GP100 因省略只读 0x211f8 写为 133 B/142 B；payload 分块仅切指令边界，空闲 0x71 不足 fail-closed 并列出可用 run；`--pascal-unlock-clear` 对齐 nvoc `romOverride00..FF` 大写 hex + 旧三位 000..999 清理；GP108 拓扑支持但不入 allowlist；GP100/P100 实验性 allowlist（5 个 PCI ID）、6 GPC × 5 TPC × 2 SM/TPC/64 cores、CP 镜像子集策略、逐 GPC STATUS 一致性、整 GPC/PES 释放与 0x211f8 精确 poison 策略；Python `--bdf` 过滤修复与 GP100 8-FBP 槽位（PR #655）两工具同步。
- 2027-01-02（`--pascal-reset-default` 实机验证）：8 卡 1080 Ti 服务器上对单卡执行 `ssdiag --pascal-reset-default --select 09` 通过——`config id=0x1b0610de cmd=0x0147` → PnP 禁用 problem=22 → 上游 `07:10.0` SBR（post-SBR `cmd=0x0000`）→ 恢复 PCI 配置并重新启用 problem=0 → 读回 `EN_SW_OVERRIDE=0x0`、`OPT_TPC_DISABLE=0x2000001`、`GPC_FS` 合计 28 → stock 28 TPC / 28 SM；GPU-Z 显示 3584 shaders（对照解锁态 3840）。证据：[`docs/evidence/gp102-1b06-reset-default-0102/`](evidence/gp102-1b06-reset-default-0102/README.md)。同时在同服务器确认两位十六进制 `--select 09` 可精确定位单卡。
- 2027-01-02（Gigabyte 1080 Ti 首次完整成功）：`ssdiag --pascal-unlock --select "6&f0ce26e&0&00800018" --pascal-force-multi-tpc` 实机通过——stock `OPT_TPC_DISABLE=0x2000001`（GPC0.TPC0 + GPC5.TPC0，VBIOS 86.02.39.40.59，SUBSYS 1458:376b，GPU-Z 30/30 SM / 3840 shaders / 240 TMUs / 88 ROP）；`stock-check` 0x40007007 → probe 0x7000 → H0/H1 capture → final `mailbox=0x40007007 CPUCTL=0 preos=ran` → PMU-stage readback OK → re-enable 后补验 `GPC_FS=[0x40005 x6]` → `pnp: enabled problem=0`。根因与修复链：chunk seam 必须用 `0x5B CALL`（CALL next + DONE 逐层返回；`0x5C JUMP` 在该 PMU DEVINIT VM 上会卡在 app PC 0x36e6）；`GPC_FS` 只能在 `PMC_ENABLE.PGRAPH=1` 时校验（DEVINIT 后 PGRAPH 关闭，提前读是 BADF 假阴性）；`stock_snapshot` 遇 `GPC*_FS unreadable` 先自动 disable→enable 一次重试；恢复尾部多一轮 disable→enable 防下一次 stock snapshot 未就绪。后续验证：GPU-Z/CUDA 满载与复位回厂。
- 2027-01-02（1080 Ti `romoverride` 车道首次完成）：同卡（`--select 09`，SUBSYS 1458:376b，PROM sha256 `faee1980…9cee6c47`）在 `--pascal-reset-default` → `--pascal-phase arm --pascal-force-multi-tpc` → `--pascal-phase auto-apply --pascal-force-multi-tpc` 下完成：工具自己的 PMU probe 得到 `mailbox=0x7000 CPUCTL=0x10`，`BRSS @0x48c`（`shift=0 aincr=0`），捕获 `H0=d5b97349…3c01b9e` / `H1=3ca6f108…1b16a1`，写入 5 个 final `romOverride` 片段（checksums repaired=1，整链读回通过），SBR+启用驱动后 `romoverride auto-apply DONE: final image loaded and read-back verified`。具体流程见 [`docs/evidence/gp102-1b06-romoverride-auto-0102/`](evidence/gp102-1b06-romoverride-auto-0102/README.md)；原始 transcript 未附 GPU-Z/CUDA 外部复核，final 覆盖仍待 `--pascal-unlock-clear` 清理。
- 2027-01-02（CLI 易用性 + 自定义 payload 入口，ssdiag + Python 同步）：新增 `--pascal-release-tpc LIST`（`GPC0,TPC1` / `GPC0.TPC1`，多项可用逗号/分号/空白或重复旗标，别名 `--pascal-release-tpcs`；按 die 几何转位掩码，越界/未禁用/缺陷 TPC 在任何设备写前拒绝，与 `--pascal-release-mask` 互斥）；新增 `--pascal-payload-file PATH`（读取 `falcgen bip3-gen --out` 的原始 write/RMW/delay 指令流，≤65535 B、无尾 DONE；仍走空闲 `0x71` 放置、CALL/DONE seam、熔丝门、release 计划和读回判据；单遍，与 `--pascal-payload-mode` 互斥）。Python `diag-unlock.py` 同步 `--release-tpc`/`--release-mask`/`--payload-file`（`--pascal-*` 别名同样接受），离线测试 73 项通过；ssdiag 离线测试 262 通过。
- 2027-01-02（#703 GP104 floorswept/瞬态 BADF + dry-run 只读）：problem #703 报告自编译版在 GTX 1070（1b81）preflight 把 GPC3 `0xbadf2023[FLOORSWEPT]` 当作错误并触发自动 PnP disable-enable，重启后瞬态 GPC0 `0xbadf1300` 又失败，且 dry-run 也执行了 PnP 循环。现在 stock 快照仅对 fuse-disabled GPC 的 `0xbadf20xx` FLOORSWEPT 死 aperture 接受 `None`（读回跳过该槽，`OPT_GPC_DISABLE != 0` 且至少一个 GPC_FS 可读），活动 GPC 的非 floorswept BADF 仍拒绝并交给 preflight 轮询；disable-enable 后的 10 秒只读等待改为从重新启用后开始计时，覆盖 `0xbadf1300` 瞬态恢复；`--dry-run` 不再做 PnP disable-enable（只读轮询/派生期望）。同步更新 Python/GP100 相关测试与文档。#704 P104-100（1b87）外部报告记录为参考，未加入 allowlist（需本仓 ROM/载荷审计）。
- 2027-01-02（吸收 OVR-race BAR0 维护机制，全部 Pascal 车道）：所有 Pascal BAR0 读写改走 OVR-race 的 ECAM `Bar0Tracker`（200 µs 轮询 endpoint BAR0/CMD；Windows 重新启用或 SBR 后移动 BAR0 时先映射新基址并校验 `PMC_BOOT_0` 再切换并打印 `ECAM-BAR0: BAR0 relocated`；未验证期间 stale、读全 1、写跳过并告警，读回 fail-closed）。启动时若卡已 PnP 禁用且 BAR0 读全 1/全 0，先自动 ECAM rescue（`maybe_auto_rescue_dead_bar0`）；preflight 自动 disable-enable 前先捕获父桥 FPB 快照，禁用后 BAR0 死亡走带 FPB 恢复的 `ecam_rescue_card`；replay late GPC_FS、reset-default、registry/romoverride final 读回均轮询追踪窗口等待 BAR0 存活/relocation 完成；BAR0 死亡失败路径打印 endpoint+上游桥 `ECAM[...]` 诊断。离线测试 263 项通过。

## 10. 外部独立来源与流程改进调研（2027-01-02）

- **社区 Pascal TPC 证据 PR（#653/#630/#665/#674）均为 docs/evidence-only，不含可执行补丁/工具代码**；正文明确脚本未入库，方法均引用 @84634E1A607A 的 Row0/1 zero-sense 序列与 #588/#630 的 VDE DEVINIT / `vbios=` 途径。没有可整段导入的独立解锁实现，但有可吸收的独立硬件观察：
  - **#674（P4000 1bb1）**：两遍 Host `XVE SW_RESET` 才能唤醒 NVENC1（单遍只填 `PTOP_DEVICE_INFO[24..26]`，NVENC1 仍 `0xbadf1301`）；20 SM 组合还需清 `OPT_GPC_DISABLE`/`OPT_PES_DISABLE` 及 `_CP` 镜像。已完整吸收：1bb1 allowlist；GP104/GP100 的 CP 镜像子集策略（P4000 全 0）；两遍 replay 自动化（pass1 109/100 B、pass2 60/27 B、stage1 读回、Host `XVE SW_RESET` 0x718 bit0 保留态验证、pass2 无 SBR、完整读回）适配 P4000 100+31 B padding；镜像车道保持单遍并有明确告警。
  - **#630（Muskwak，GTX 1070 1b81）**：零售 1070 15→20 SM 同样需清 GPC/TPC/PES + `_CP` 镜像；Windows 582.66 可用 `romOverride00..04` 主机 RAM 覆盖并只重启 PnP 设备。其独立仓库 `Muskwak/tesla-p40-windows-overclocker`（MIT，2027-01-02 查）独立记录了 `romOverrideXX` 格式：`10+N B`（≤256 B；BE version 4B + OEM 1B + LE offset 4B + N 1B + N 字节），从 `romOverride00` 起大写十六进制顺序读取、遇首个缺失停止；可用 `NvAPI_GPU_GetVbiosImage` 读回补丁后镜像。本仓 nvoc 的 `D:\git-repo\nvoc\core\src\vbios_override.rs` 是格式权威；ssdiag 现已新增 `--pascal-delivery romoverride` 车道（stock→镜像 diff、片段链读写的 gap/格式 fail-closed、按 offset 合并、备份/恢复、整链读回校验），与 nvoc 语义对齐；NVAPI 读回校验仍可在 nvoc 侧完成。
  - **#578 shieryou（GP102 独立审计）**：指出 linux-firmware `nvidia/gp102/sec2/image.bin` 实为 **fuc6**（`HWCFG1=0xca0e1136`；fuc6 8800 级解码中仅 28 条 `???`≈0.32%，代码区 `0x0..0x5600`），而非 `docs/fuc4-gp102-sec2-audit.md` 的 fuc4（fuc4 表缺 ~11.5% opcode，`0x1597` 的 TLV 判定可能因错位失效）；该结论需按 fuc6 独立复核后更新 SEC2 文档。另实证 Host L0 zero-sense + `XVE SW_RESET` + VDE Quadro override 可同开 30 SM + Quadro，并给出 28→30 SM 同卡 A/B（FP32/FP64 约 +6–7%）。
  - **#661（P104-100 1b87）**：两张 GP104 同为 15/20 SM 但 TPC/PES cut/DEF 掩码不同；GPC0 整组 GPCCS 字段读 `0xbadf1300` 的原因仍待解（只读数据，不构成解锁实证）。
  - **#665（KenSoft，GTX 1080 Ti）**：`OPT_FT_REV=0xa0` 老卡也需 zero-sense；HDMI audio 占用/驱动挂死恢复经验已吸收到 Windows 事务护栏。
- **其他独立项目**：`skbskhud/p104-gen2-unlock`（本地 `reference/p104-gen2-unlock`）是 P104 矿卡 PCIe Gen2 解锁，与 TPC 解锁无共用实现；`arinawang11` 的 #664/#666/#655/#649 为独立只读/分类代码（#664 待合入）。
- **吸收优先级**：① ~~Windows `romOverrideXX` 车道与 NVAPI 读回校验~~（nvoc 为格式权威；ssdiag 已实现 `romoverride` 交付车道 + clear 备份恢复）；② ~~GP104 `OPT_GPC/PES/CP` 清除以支持 15/20→20 SM~~（已实现，含 GP104/GP100 CP 子集/状态一致/缺陷拒绝与容量 fail-closed；GP100 仍待物理验证）；③ ~~两遍 `XVE SW_RESET` 唤醒 NVENC1~~（replay/full 已自动：双镜像冷 probe、stage1 读回、SW_RESET 保留态验证、pass2 无 SBR；镜像车道保持单遍告警）；④ 按 fuc6 复审 `gp102/sec2` 文档。
- **#655（arinawang11）**：GP100 `PTOP_SCAL_NUM_FBPS=8` → `STATUS_OPT_ROP_L2_FBP` 需读 FBP6/7（`0x21d88/0x21d8c`；两工具均改为按可读 `PTOP_SCAL_FBPS` in (6,16] 取槽数，回退 GP100=8/其余=6）；Python `--bdf` 过滤不再用 `split(":")[-1]` 误匹配所有 `:00.0`，改为规范化全 BDF/冒号边界后缀匹配并拒绝无冒号的裸 busfn。
- 2027-01-02（PR #674 完整整合 + Windows `romOverride` 车道）：1bb1 allowlist（需 `--pascal-force-multi-tpc`）；GP104 CP 镜像子集策略（P4000 全 0）与 GP100 一致；两遍 replay 自动化（pass1 109/100 B + pass2 60/27 B，适配 P4000 100+31 B 槽；双镜像冷 probe/final oracle；stage1 读回；上游 `bifDoFullChipReset_GP10X` 等价 `XVE SW_RESET` 保留态验证；pass2 无 SBR）；ssdiag 新增 `--pascal-delivery romoverride` 片段车道（diff 拆分、10+N 片段格式、gap/格式 fail-closed、合并/备份/整链读回、clear 恢复备份链；单遍，P4000 NVENC 两遍请用 replay）；Python/Rust/falcgen 离线测试与文档同步。
