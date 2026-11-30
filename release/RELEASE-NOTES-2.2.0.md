# v2.2.0 —— 四系 payload 模式矩阵 + 事务失败面双修复 + 40 系台架季转正

**这是 stable release（Latest）**：v2.1.12-rc1 → rc10 十个 pre-release 全量转正 + rc10 之后的台架季增量。资产：`BOOTX64.EFI.2.2.0`（TX 事务版）、`BOOTX64.EFI.readonly.2.2.0`（只读负控版）、`nv-uefi-unlocker-v2.2.0.zip`（maker 全家桶：双平台制盘脚本 + assets 工具 + 嵌套 `EFI/BOOT/BOOTX64.EFI`，**不含 ssdiag**——杀软误报隔离政策，ssdiag 一律单独下载）、`ssdiag-x86_64-windows-0.8.21.exe`、`falcgen-x86_64-windows-0.3.0.exe` + `falcgen-x86_64-linux-0.3.0`。校验和以 `SHA256SUMS.2.2.0` 为准。

## 主线一：falcgen 0.2.0 → 0.3.0 —— payload 模式矩阵（四系 × 三模式）

写链 = 唯一政策输入（十六进制自由 A/V，顺序 = 执行顺序）。每格命令均实跑验证，FIELD 状态逐格标注：

| 系 | 家族 | 传统模式 | recipes 六写 `--gate six` | pivot `--gate pivot` |
|---|---|---|---|---|
| 20 系 | tu102 | **2 写**（b0ec9029 金标） | **6 写，实机未验证成功**（FIELD-FAILED 已挂——实机用 pivot） | **2..=328 写，FIELD-PROVEN**（CMP50 stockflow，TU106 台架解锁） |
| 16 系 | tu11x | **2 写**（c79208ac 金标） | **6 写，replay 全绿 / FIELD-UNPROVEN**（本版新增；台架卡已就位待首秀） | **0：census 四路关闭**（无 mov-sp 载具、无大 imm 单跳、负路全奇步距、正路跨不过非控区） |
| 30 系 | ga102 | **1 写**（2a0aa1f8 金标） | **6 写，FIELD-PROVEN**（GA106 B5：canary 6/6） | **2..=59 写，FIELD-PROVEN**（GA106 B6：depth59 59/59；写 1 结构性固定 PLM flip） |
| 40 系 | ad102 | **恰 4 写**（44c36b2d 金标；AD106 三台硅 + family 粒度） | **6 写，FIELD-PROVEN**（AD107 G614JV 首发三证全中） | **0：五墙终局**（设计四墙 + 硅对齐墙） |

完整命令表与注记见 [docs/falcgen-manual.md §4.5](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/falcgen-manual.md)。辅助仪器：`pivot-10w`（FIELD-PROVEN 预设）、`pivot-cycle`（深度仪）、`restore`（46 写冷值还原）、`bar1`（**2^n 尺寸构造，64G = 八卡实证 cf3566d0**）、`dive`（零写探针，FIELD-FAILED 已挂 deprecated）。

**PR #95 已关闭（superseded）**：BAR1 能力由 `--gate bar1` + 任意 `--writes` + `--gate six` 同包组合覆盖；loader 零改动（U 盘家族槽文件交换即换载荷，six-witness 首秀已实证该路径）。PR 侧的 loader 自动门控随之退役，轨道 = manifest 前置条件 + 台架身份钉死纪律。

## 主线二：loader 事务失败面双修复

- **签名复原补全（宪法 §9.5）**：booter-wait HALT 轮询超时沿 `?` 直传绕过恢复块——两个 fire 分支补 restore-on-propagate，超时 unwind 现在也保证 stock 签名复原后才交棒/停机。
- **失败路径 native-GOP 重建**：失败 unwind（紧急 FLR 之后）此前静默跳过重建块，失败 boot 全盲交棒——现在失败路径补跑同款 `gop_native::recover`（reconnect=off 臂仍最优先；重建内部失败即保持 boot 原样交给 bootmgfw）。这是 CSM 类失败 boot 的唯一安全恢复（generic ConnectController 在 CSM 挂死，#107）；同时是 G614JV"内屏亮度锁 100%"失效类的修复路径（见主线三）。EBUSY 拒绝路径保持暗交棒（刻意：无 FLR、无 MMIO 写、显示引擎从未离开 boot-GOP 态）。
- **诚实边界**：两项修复都在失败路径，与正常成功引导代码路径不相交（成功 boot 行为零变化）；失败路径重建 = v2.1.10 成功路径已证重建代码的复用。失败 boot 的 silicon A/B 待 G614JV 下一轮台架（复现一次 failure boot 即验证 + 顺带回答亮度恢复问题）。

## 主线三：40 系台架季（研究档归档，docs/evidence/ad107-28e0/）

- **六写车道 FIELD-PROVEN（Ada 首例硅证据）**：G614JV（AD107，10de:28e0）六写判别式首发三证全中——SEC2 mbox0=0x67b00001 + pre-FLR WITNESS 0x1480/1484/1488 递增值 + 干净链入 Windows；AD102 资产/文法在 AD107 die 全链绿 = family 粒度可移植（AD102→AD106×3 台 + AD107）。
- **AD102 pivot 五墙终局**：四条设计墙（gcd 扫频 / helper 陈旧性 / mov-sp 假阳性 / 对齐替代缺席）+ **硅级第五墙（对齐墙）**——dive40/dive457 双发首跳同点死，EXCI=0x00acd59c 指纹坐实 falcon pc 取指 4 字节掩蔽；对齐掩蔽是核级微架构行为（非 Ada 特有），四 die 全部 FIELD-PROVEN 链 pc 词无一例外对齐即旁证。深度下界仪器随墙原语级失效。
- **亮度失效两形态归档**：legacy 重连 → link 未训练 → 黑屏 0%（B 站联想案例）；暗交棒 → link 已训练但孤儿 → 亮度锁 100%（G614JV 实测，MUX 直连机代价）；native-GOP 重建 = 唯一全修。faq/csm-compat 的"用 reconnect=off 规避"旧建议已修正。
- die 归属修正：40 系台架 = G614JV 笔记本（i7-13650HX + AD107 0x197000a1 + MUX 直连），此前误记 AD106。

## 主线四：ssdiag 0.8.14 → 0.8.21

- **0.8.17** GB20x fuse-block PLM-gate 判决（写失败分流：熔丝块对主机写门控，非栅格错误）；
- **0.8.18** IFF 操作数语义标注；
- **0.8.19** L2_FBP 前置 walk 使能 LTC_FBP 位（4050L 半 FBP 0xf0 破解）+ OPT_ROP_L2_DEFECTIVE_FBP@0x821220 解码 + ada-trim OPT/RECONF 两层定谳（_CP 镜像 = OPT∩DEFECTIVE 相交，非 OPT 本体）；
- **0.8.20** fuserow FF 文法 10 卡/6 die 逐字节验证 + device-id 打包控制；
- **0.8.21** RIR macro 读默认开（`--fuserows` 车道，`--no-rir` 退出，无 die 门）+ GA100 Kate map 全字段验证；
- 配套 `diag-unlock.py`：全 FUSE DECODE 移植（FF/IFF 文法、11-bit device-id 控制、GA100 Kate 字段），8 份存档捕获逐字节一致。

## 主线五：16 系预告（TU116/TU117）

- **six 6 写**：replay 全绿（TU116 明文逐 gadget 形状核对 + 全轨迹解释器 1519 步 exit 干净），**实机未验证**——16 系台架卡已就位，首秀序列 = ssdiag 身份钉死（顺带判 TU116/TU117 die；TU117 需补明文核对）→ six-witness 判别式（零门写）→ SS 门链。
- **pivot = 0**：census 四路关闭，无需实机探针（[pivot-research.md §8](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/pivot-research.md)）。
- SS 门链的驱动接受度是头号观察点：580.x GSP-RM 在 TU11x 拒 PLM-open 交棒（#246），relock 尾仅 TU102 实证（#103/#240）；six-witness 判别式不受影响。

## rebar（rc8 引入的实验特性，本版延续）

- **代码全开**：无家族门控，`rebar = <target>/<advertise>` 或 `\tx-rebar.txt` 对任何族生效，MMIO（XVE 镜像 0x610/0xBC0）与 ECAM 双路由。
- **实证 = TU106 全链**：SS 解锁 + BAR1 8/32G 同 boot 双收益（VERDICT UNLOCKED + canary intact + 32G live）。
- **寄存器面四族在位**：0x88bbc/0x610 冷读证据覆盖 TU106/GA106/AD106 多机/AD107；GA/AD 的**写侧零轮次**（预判兼容性不差于 Turing——30/40 系有官方 ReBAR，该对是标准 capability 控制面；20 系才是隐藏 override 面）。
- **不走此路的情况**：AD10x 超表值尺寸（4090 64G 类）= CYA/CFG 内部解码，必须 SEC2 载荷（falcgen `--gate bar1`），rebar 对不替代它。
- **已知边界**：rebar 态 + S4 休眠 = 不可用组合（进 Windows 硬挂死，Kernel-Power 41；TU106 表征 n≈2 100%；GA/AD 未表征）；纯 SS 解锁的休眠不受影响。**实验特性，自担风险。**

## rc1 → rc10 累计主线速览（详情见各 rc 注记）

- **rc1/rc2** STAGING-FALLBACK 自动低带宽重试（#74/#156/#191）+ 重试载具修复；
- **rc3** #146 描述符池诊断载具、#99 交棒重锁修复、GOP 顺序默认开、maker 一键安装；
- **rc4** \tx-no-flr 诊断交棒、stop-on-failure 安全附加件、Turing 传统模式四象限定谳、assets/ssdiag 双重建；
- **rc5** 交接盲区观测三件套；
- **rc6** 死槽复活全家桶（PORT-DIAG / SLOT-REVIVE 复活阶梯 / FORCE-SBR / 纪律窗口 GPU-SBR / GetBarAttributes 簿记恢复 / FWSEC-FALLBACK）；
- **rc7** #276 重编号族修复：路径化父口匹配 + 总线路由恢复杠杆；
- **rc8** \tx.ini 聚合配置（marker 全兼容 + 双设拒绝）、19 个死臂退役大扫除、Turing rebar 实验特性、falcgen 0.2.0（FUC4 变体）、zip 布局修正（#142 收尾）；
- **rc9/rc10** D#297 判别轮专用：agitate_stage 手术元素消融阶梯 + 链路期消融开关（no-early-reconnect / no-input-settle / no-chain-dumps）。

## 升级与已知问题

- 从 2.1.x 升级：换 `EFI/BOOT/BOOTX64.EFI` 即可；`\tx.ini` 旧盘 marker 全兼容（rc8 起）；同臂 ini+marker 双设会拒绝引导（INI-REFUSED 列明冲突）。
- rebar 态 + S4 休眠挂死（见上）；TU11x legacy 交棒 open（#246/#280）；GB20x 无 SEC2 载具（结构性关闭）。
- 制盘：`make-usbroot.ps1 -Family all`（20/30/40 全族）或按需 `-Family 30,40`；NVIDIA 固件不随包分发，制盘时从钉 hash 公共包再生。
