# 同行生态全景对照（2026-11-02，reference/ 28 仓全量更新日）

> 调查轮：reference/ 27 仓全量 fetch/pull（前快照 2026-10-19 ~ 10-27）+ 新增克隆
> X-WIDE/X-WIDE-gpu-unlock-win（0b66dd9）与 impacifist/Windows-GPU-UNLOCK（fd8bbea），
> 删除重复克隆 nlzy-turing-unlock（与 turing-unlock 同 origin 同 HEAD 417f333）。
> 对照 `docs/totorong-comparison.md` 体裁扩展为全景版；P1~P5 分级见表 §4。
> 事实冲突裁决顺序照任务书 §10：open-gpu-kernel-modules 源码 > 参考仓实现 > 文档 > 记忆。

## §1 reference/ 更新日志（2026-11-02 执行）

有更新的仓（4/23，另有 3 特例）：

| 仓 | 前 → 后 | 新提交 | 要点 |
|---|---|---|---|
| gpu-unlock (Zagitta) | af28cbb(10-24) → 7eb51bc(10-28) | 14 | **Release 2.0**（0532473）+ recipe-driven 重构（09305c4）+ GA106M 2560（5b24f44，PR#160）+ 3070 LHR 2488（e9f9408）+ 3090 报告×4 + unraid 支持（1fc6d62）+ PMCSR D0 helper（ca78f02）+ sparse 修复 |
| KohakUnlock | 533013a(10-27) → a381091(11-01) | 22 | **TU104 2060 1e89 移植**（13a615a）、TU102 2080 Ti 1e04/子系统 12fa（effa3bb）、**免 U 盘 ESP+GUID 钉死载荷分区**四阶段（e0927d4→e309733）、KOH_AUTOCONFIRM_MS 自动确认（573212a）、driver_override 跨内核兼容（c160fe4） |
| nv_unlock_win (mirabarukaso) | f78a0fb(10-27) → a4c8b90(11-01) | 14 | loader 0.2.6→0.2.14 五连发：USB 引导列表（51cd967）、**3050 与未列名 Ampere 强注入拦截 + 支持表**（e4e6688）、**Ada 4080 MMA 验证**（2e7c95e，issue#3）、TITAN RTX/3070 Ti 实测 + 3070 Ti 黑屏记录（ded98be/1ee9dfd）、Hide-GpuUnlockEsp.ps1（55df5b9）、逐行时间戳（be6ef8d） |
| p104-gen2-unlock (skbskhud) | 2a97cb8(10-27) → 0bbfb29(11-01) | 23 | Linux 一键脚本发布后又**四连 revert 转私有仓**（d04fa90..3d10102）、v3 双仓发版（cc9a33a）、x16 状态公告+暂休（0bbfb29）、GPU-Z 闪断注记 |

无更新（仍为快照 HEAD）：170hx-rir-tool 03a612a(10-21)、AD103_win_unlocker 51df9c1(10-23)、
NvStrapsReBar 5ce12bb(2024-11)、ReBarUEFI 9c80fdb(2025-12)、cmp170hx d923a25(08-22)、
cmp50hx-unlock df2fe11(10-10)、cmp90hx-unlock 76940ae(08-22)、faucon e7297b9(09-08)、
ga100-fuse-re 7a10172(10-03)、gpcprobe 7aa144b(10-20)、gpu-unlock-ada d28c485(10-25，实测 origin==本地，无分叉)、
gpu-unlock-bar1 7053907(10-25)、gpuunlock d8f747d(10-27)、rtx30-unlock 5c076dc(10-21)、
rtx30-unlock-windows-toolkit 97edcb5(10-25)、rtx3080-unlock-public a08254d(10-19)、
tu102-22g-uefi-unlock 6ee61bd(10-25)、turing-unlock 417f333(10-26)、turing-unlock-haohervchb a188b24(10-22)。

特例处理：

- **open-gpu-kernel-modules**（shallow）：fetch 后 origin/main 仍在 **615.78.08**（ca2d03e，2026-10-07），
  最新 RELEASE tag 也是 615.78.08——**上游无新驱动版本**，作为环境常量记录（我方资产钉版不受影响）。
- **envytools**：本地 `nvbios/D.c` 存在 **BIT 'd'/DP-INFO 表解码增强**（176+/42-，重命名 unk2→dp_info 等），
  已 `stash push`（"local BIT-d/DP-INFO decode patch (pre pull 2026-11-02)"）保留；上游仍停在 2023（f102b82）。
- **travis-mcdevitt-fork**（分离头 2654419）：其独有提交（MSI TU102 guarded boot 证据，10-29）已捕获；
  fork 的 main 与上游（我方 56e200d）同步，无需动作。

## §2 同行普查（统一字段）

### 2.1 载具同型（Windows/UEFI 与 Linux 交付）

| 仓 | 载具 | 实机 ID（有证据的） | 冷态守卫 | 多卡 | 笔记本 | 文档 | 分发 | 本轮动态 |
|---|---|---|---|---|---|---|---|---|
| **windows-GPU-UNLOCK**（原 impacifist，已转组织，★1465，v0.3.1，fd8bbea） | UEFI app 三引导路（内置 ESP F8 headless 条目/无头 USB/常规 USB），wrapper+child，链回 bootmgfw | GA102：3090FE/3090Ti/3080-12G/3080Ti；GA104：3070Ti/3060-12G 2487/3060Ti 2489·24c9/3070 2484；GA106：2504 | PROM hash/PCI 段钉、冷态预检、BME、Esc 窗、22 项 USB 写门、一次性权限 | 显式不支持 | 否 | EN+KO | 源码-only tag + SOURCE-MANIFEST（924 文件 SHA-256）+ provenance 逐字节重建 + Discord | **不署名我们/chenxluo/TOTORONG**；兼容性收集流水线（issue 模板→离线 collect→逐机 LOCAL profile 生成） |
| **KohakUnlock**（a381091） | Linux kmod/initramfs（TU102）+ Windows EFI USB（AD102，衍生自 TOTORONG 51df9c1） | 2080Ti 1e04 22G×2（+85.3% mmapeak）、4090 2684；1e89 TU104（未验证，实验门）、1e04/12fa（有 @280W 网格 +74%） | 拒绝未知状态、编译期实验门 | **是（唯一 NCCL 双卡实证，64MiB 36.77GB/s）** | 否 | EN | 源码 only | 免 U 盘 ESP+GUID 载荷分区四阶段、KOH_AUTOCONFIRM_MS 自动确认、mmapeak 零输入坍缩方法论修正 |
| **nv_unlock_win**（a4c8b90） | EDK2 三族 EFI（分族三 app：Turing/Ampere/Ada，移植 nlzy/Zagitta/ada 三树） | 4080 2704（+63/66% MMA）、3070 Ti 2482（+78%）、TITAN RTX 1e02（满速，强注入无增益，诚实记录）；4090 数字**主动撤回待复测** | USB 引导列表（连 NVMe/SATA 控制器枚举内部 FAT 卷）、白名单拦截 GA106 2507/2508 与未列名 Ampere | 未见 | 未见（4080 是桌面） | EN+ZH | GitHub 源码+构建脚本 | 0.2.6→0.2.14 五连发：**预载 bootmgfw 交接**（0.2.12）、逐行时间戳+黑屏三重 flush（0.2.14） |
| TOTORONG（51df9c1，无更新） | UEFI app（HF 分发 **EFI+载荷二进制**——与我们资产纪律相反） | 4080 AD103 2704/1795（32G 魔改） | device+ROM hash 钉死、WPR2/state 门、FBPA 非致命 | 否 | 否 | EN+KO | HuggingFace | v0.4.18/RUN19 无新版本 |
| tu102-22g-uefi-unlock（chenxluo，6ee61bd） | UEFI app；**内置 ESP BootNext 一次性**（无常驻）或 USB 救援 | 2080Ti 1e04 22G（B350） | 容量门拒 11G、FWSEC hash 钉 | 否 | 否 | ZH | 源码+get-blobs.sh | 三处链回 bug 修复记录（RAM 载入→ExitBootServices 中止→改 DevicePath 文件载入等） |
| turing-unlock（nlzy，417f333） | **Linux kmod**（Arch/Deb/RPM 打包），cmdline opt-in | 2080Ti 1e07 Dell 22G（575.51.03） | 无冷窗（驱动后绑定） | 设计上支持（targets=） | 否 | EN | 发行版包、钉输入 SHA | pkgrel 2 |
| turing-unlock-haohervchb（a188b24） | EFI app 经**一次性 GRUB**（Linux 宿主） | 2080Ti 1e07/1043:866a 11G（580.178.04，Above-4G off+CSM on） | 严格状态拒绝；失败**驻留 UEFI 禁 OS 继续** | 否 | 否 | EN | 源码 only | 无新提交；矿卡负结果如实报告 |
| travis-mcdevitt-fork（2654419） | 同我们（fork） | **delta 仅 1 个文档提交**：MSI TU102 1e07/1462:371d guarded boot 三试（002 停在自己守卫 bug，003 成功） | guarded-auto 策略：入口 HALT、**不 SEC2 复位**、一次性权限 token、失败不重试不复位 | 同我们 | 同我们 | ZH+EN | fork | **新观察：TU102 FEAT 回锁值 0xffffffef（bits5/6），非 0xffffff8f** |
| rtx3080-unlock-public（a08254d，无更新） | UEFI app USB（ko 文档） | 3080 2206/1462:3890（+79.4/+85.7%，FP32 对照 -0.6%） | 设备/显示路径/PROM 检查 | 否 | 否 | KO | 源码 v0.10 | impacifist 的直接基座 |
| rtx30-unlock（craftingmod，5c076dc，无更新） | UEFI app；**Releases 直接分发编译 EFI zip + firmware-assets.exe 抓取器**（与资产纪律冲突） | 3090Ti 2203/7377:2000 | profile 钉 | 否 | 否 | EN | Releases 二进制 | 无新 |
| rtx30-unlock-windows-toolkit（Siselea，97edcb5） | 配套工具（包裹 craftingmod）：免 U 盘隐藏 ESP 首引导项（**常驻，违宪法**）、status.ps1 系统内校验 | 3060 2487（+58-85%）；**负结果：llama.cpp pp512 仅 +6.7%（Q4_K MMQ 为 FP16-acc 不受影响）** | 复用 wrapper 门 + 自检 | 否 | 否 | EN+ZH-CN | patches only | 单显示器补丁（免假负载）、fast-startup helper |
| X-WIDE-gpu-unlock-win（0b66dd9） | **自签内核驱动 gpuunlock.sys + 三计划任务 + GUI 面板**（testsigning+关 SB） | GA102 3090Ti（BF16 2.07×）；矩阵把 A6000 填进"真机验证"行（唯一基准是 3090Ti） | 关机事件禁卡→开机冷态事务→+5min 救援；脏关机绝不动硬件 | 未实现 | 否 | ZH+EN | 整合包 v3.1.1（站外，含证书+预构建 sys）+B 站 | **GA104/GA106/GA107"做不了"被多方证伪**（见 §2.4） |

### 2.2 工具/机制/研究线

| 仓 | 状态 | 事实 |
|---|---|---|
| gpuunlock（miounet11，d8f747d） | 无更新 | **手工合并 kmod**（Zagitta+ada 两树合一）+ arch/deb/rpm/DKMS + initramfs 集成；gpuunlock.com **7 语言站点** + 5 站友链环；4090 165.6→331.6 TF/s、2705 canary 95.0→189.9 |
| p104-gen2-unlock（0bbfb29） | **暂休** | P104 1b87 PCIe Gen1x4→Gen2x4（0.78→1.55GB/s）；物理 x16 判不可达；开发转 skbskhud/p104-unlock-v3（v3.3，20ms 看门狗宽度回训）；Linux 端四连 revert 后转私有仓 |
| gpcprobe（7aa144b） | 活跃 | 只读 BAR0 探测 kmod + GA100 floorsweep 熔丝解码 + inforom 黑匣子解码；**STATUS 影子==熔丝值的一致性校验法**（零写偏移表验证） |
| ga100-fuse-re（7a10172） | 无更新 | FF 池指令布局破解（chain[5:0]/offset[15:6]/data[31:16]，145 条无损重编码）；RIR 烧写清单勘误（网传 [2,6,7,10,12,13] 是错的，正解 [2,7,9,10,15]）；64→80GiB append 判 INCOMPLETE + NO-GO |
| 170hx-rir-tool（03a612a） | 无更新 | GA100 **线性 RIR 编码**（非 Maxwell 加扰）；**不可逆 OTP 烧写 disable_sw_override 已实证**（0x00950015→Row0/1 bit5）；自述 AI 辅助、要求审计写路径 |
| cmp170hx（d923a25） | 无更新 | 机制百科（10 篇 docs，EN+ZH）仍是 CMP 域权威 |
| cmp90hx-unlock（76940ae） | 无更新 | **XP3G 特权域**（PLM @0x8E1B0）：GA102 上主机写（含 V67 开 FEAT 后）与 SEC2 ROP 写全被拒；**TU102 可经合成签名写打开**（0x8E110/8E11C/8E12C/8E1B0）；XVE 镜像图修正一个 dword（LnkCap 0x88084/LnkCtl 0x88088/LnkCap2 0x880a4/LnkCtl2 0x880a8）；link-policy 寄存器组清单（0x8841C/88610/8C040/8C1C0/8C2C0/8872C）。我方 TU106 XP3G_PLM0=OPEN 与 TU102 逐 die 一致 |
| cmp50hx-unlock（df2fe11） | 无更新 | **334MB IDA 库 gsp_tu10x_610.43.03.elf.i64（恰为我方钉版）**+ 2981 行 CMP50HX.md；证据分级法（"I—IDA"=在开源二进制内核对过函数/指令/xref）；定位 stock RM 策略接线（pcie_apply_link_speed_policy @TU102 0x4CB25B8）；**前 OS 重训练挂死 X99/X299（issue#25）**——前 OS 不碰链路策略的实证理由；固件域签名注记（查 db，MOK 不放行固件启动的 EFI 项） |
| open-gpu-kernel-modules | 无新版本 | 615.78.08（ca2d03e，2026-10-07）仍为最新 RELEASE tag |
| envytools / faucon | 无上游更新 | envytools 本地 stash 保留 BIT 'd'/DP-INFO 解码补丁（176 行，显示链知识非解锁机制）；faucon e7297b9 新增汇编器前端 |
| NvStrapsReBar / ReBarUEFI | 无更新 | 2024-11 / 2025-12 冻结；仍为我方 §#11 BAR1 证据源 |

### 2.3 本轮新发现（GitHub/Reddit/Bilibili 全网扫描，2026-10-20~11-02）

**有实质信号的新实现（9）**：

1. aarvsn/gpu-unlock-windows（10-28，★0）——**WDM 下层过滤驱动**（LowerFilters 挂 nvlddmkm 下），重平台 Zagitta unlock_610.c，**resume 时重放事务**；声称 GA100/CMP40HX/GA10x/AD10x/TU102。零证据，单 commit。
2. xchgeaxeax/ada-unlock-kit（10-29）——Linux DKMS 四发行版安装器+GRUB 自愈；4090D FP8×2.18/FP16·FP32×2.00。
3. mitchross/talos-nvidia-gpu-unlock（10-31）——**Talos Linux/Proxmox** early-initramfs 新平台；3090 BF16+39.5%@250W；诚实注明"仅单卡初始化"。
4. Zihao-Wu06/gpu-unlock-for-windows（10-25，★10）——一键安装器：UEFI app 部署到隐藏 FAT32 分区逐引导重放；仅 40 桌面；4090 TF32 +55%；**一台 4080 黑屏交接失败有记录**；上游引 Zagitta/TOTORONG/brandonjank/gpu-unlock-ada（= JustAResearcher 真 fork，10-24，加实验性 Windows UEFI 端口）。
5. BrightRaider/ada-4090-universal-unlock（10-30，★2）——自称通用一键；4090 自测有对照，**Ampere 数字自认推算**；营销腔+LLM 润色痕迹。
6. NekoMirra/rtx4060-laptop-tensor-unlock（10-26，★17）——**AD107 28a0 4060 Laptop**（机械革命单机）；GEMM 10.8→49.7 TFLOPS；血统 MarvinFS/rtx4090-uefi←ada←Zagitta。
7. Q1y1ng/gpu-unlock-win（10-25）——**GA106M 3060 Laptop**（Legion Y9000P）UEFI 前置端口，进度日志齐全。
8. QingZhu233/tu102-windows-tensor-unlock（10-27）——TU102 2080Ti 22G Windows（C，gnu-efi），驱动 621.01/GSP 620.67.01，**VALIDATION.json 证据**，45.33→89.94 TFLOPS；致谢 nlzy/chenxluo/xrip/impacifist。
9. cgboss/rtx4090-laptop-ad103-unlock（10-28）——**AD103 2757 4090 Laptop**（与我们的 M18R1 同 ID）。

**新平台/打包类**：sw1313/synology-gpu-unlock-ada（群晖 DSM SA6400）、nonkronk+tabilzad 两只 Unraid 插件、Sticzu/nixos-gpu-unlock（flake）、Glat0s/gpu-unlock-windows-generic、tz61/gpu-unlock-ada-580-rtx4090（**驱动 580.178.04 移植**——对上 haohervchb 同版本）、MarvinFS/rtx4090-uefi（★10）与 PantACRO4life（★15）逐机 4090 口、wslgy X570 双 3080 20G 魔改、chungtair 免 U 盘声称、LightEssence "universal in-RAM engine"（未验证）、DaZuiZZZZ P106 Gen2/×16 两只（★7/★6）、skbskhud/p104-unlock-v3（★11）。

**仅报告/数据点**（无工程）：betizzel **首个 TU104 2080 Super 报告**、joogle8888 OCuLink eGPU 3080Ti、Dorlander 3070 Laptop GA104M MUXless、matrixxx1 4090 Laptop G834JYR、742645 3060 Laptop 115W VBIOS 覆写、hyls9527 4050 AD107M writeup、Ckurius 3070Ti Laptop（+50/+48% W-perf）、ThuGie 2080Ti Win11、hdcdn notes（含**辟谣小节**）等 14 个。

**垃圾/洗稿/AI slop 标记**：awujiana/bimbab189 两只 gpu-unlock-ada 脱离式复上传（fork=false 洗出处）、debughui-crypto/lemonaide152 标语复制、MindAllik "FMLA32"（非 NVIDIA 术语）、NoobUnderTreant DLSS5（域外）、SERU247153 "Rocky Linux Docker Windows 卡"（载具不可信）、Mustafa1p、iosis3、macky-droid 未审。

### 2.4 谣言勘误与媒体观察

- **X-WIDE "GA104/GA106/GA107 做不了（2026-11-01 实测不是猜的）"被多方证伪**：上游 Zagitta 稳定列表恰含 3050/3060/3060Ti/3070/3070Ti（100+ 报告）；impacifist 实机 GA104 3070Ti/3060-12G 2487/3060Ti 2489·24c9、GA106 2504；nv_unlock_win 实机 3070 Ti 2482 +78%。其"三源证据"实为同一血统（open-gpu-kernel-modules 610.43.03 的 BooterLoad 表只覆盖 TU116/TU102/GA100/GA102/AD102）——**把"我的抽取来源抽不到"误诊为"芯片族不可能"**，与我们的钉驱动包抽取管线及 V67 系实证矛盾。
- **VideoCardz（11-01）事实误传一处**：把我方 4090 级 FP16 165.6→331.6 TF/s 数据写成了"RTX 2070 FP32 从 165.6 到 331.6"（2070 FP32 峰值 ~7.5 TFLOPS，明显张冠李戴，数据实际源自 gpuunlock.com 的 4090 FP16 表）；另有"Secure Boot 风险因工具修改固件级设置"的口径失真（我方为易失覆盖+每引导重放，不改固件）。
- **B 站生态信任事件**：上传者苦楝籽连发两条撤 retract（BV15Vx36WEDW 10-26、BV1JQsX61EY7 10-28，"内容有误/乌龙抱歉"）；AI小蔡狗 40 系解锁视频 BV1iHxM6nEjE 达 83,926 播放——中文生态热度与信息质量同步上涨。
- **impacifist/windows-GPU-UNLOCK 不署名上游**：README/provenance 全文 grep 仅致谢 Zagitta 与 rough2515-hub，未见 chenxluo/TOTORONG/我方（README.md:260 + release/provenance.json）。

### 2.6 第二轮发现（2026-11-03 补扫，11-01~11-03 窗口）

第一轮漏网 1 + 新现 3：

1. **Cyridd/cmpunlocker**（b7eb5ed，77★，created 08-21——第一轮重大漏网）：CMP 40HX（**TU106 硅**，10de:1f0b）双 OS 解锁。Linux=开源内核补丁 + **自研 CPU-RM 预驱动内核模块**（专有驱动绑定前跑签好 610.43.03 Booter+selector，GSP OFF + **1 MiB 临时 WPR 堆**、WPR 起址移 0x1fe000000——资源极简变体）；Windows=UEFI app + Go 安装器。声称：clpeak WMMA FP16 1.04→66.16 TFLOPS/INT8 2.07→131 TOPS（163,840 输出零错）、**PCIe Gen1→Gen2 x16 重训练在 TU106 上成立**、8 GiB ReBAR 经 TU106 XVE 门+ACPI 桥窗解析、Vulkan MME 节流经 libnvidia-glcore 补丁绕过、GRID 19.6 兼容报告。证据质量高（前后 clpeak 截图 + **主动勘误过一次错误 FP32 声明**）。自带钉版资产管线。
2. **seti9585/RTX4080SUPER-Tensor-Core-Unlocker**（d6bc544，0★，10-31）：4080S AD103 2702 单机 UEFI；独特点=**FLR 后从本卡 Option ROM 自恢复 GOP**（单卡无 iGPU 无需第二卡）；FP16 91.45→167.19 / **FP8 179.85→360.22（翻倍）**；兼容性声明异常克制但零社区验证。
3. **Anrk11/Windows-EFI-gpu_unlock**（1★）：GA106 2503 单机重打包，血统自白 UPSTREAM.json（钉 impacifist @1f8776e + ada @4e7fefc）——第三方 provenance 指针样本。
4. **BrightRaider/ada-4090-universal-unlock** 转向**二进制分发**（v1.2 加 GA102、v1.3 称 Authenticode 签名过 Secure Boot+8 输出拓扑）——若签名 SB 声明为真将是生态首例，但闭源 zip+营销腔，LOW-MEDIUM，观察。

渠道空结果（明确记录）：GitHub created:2026-11-02 索引当日不可查（校准：created:2026-11-01+nvda=82 仓）；B 站 API 反爬；Gitee 无镜像；知乎/Chiphell/巴哈仅讨论已知项目；11-02~03 无新媒体报道（仍是 10 月底波及我方的长尾）；TOTORONG 无新载荷。

### 2.5 我方媒体波收录状态（本轮普查核实）

已收录（普查前）：TechPowerUp 354316（EN）、wccftech（EN）、r/overclocking 1xj5jp3（EN）、搜狐（ZH）。
**本轮实际追加**（README.md + README.en.md，rebase 合流后）：VideoCardz（EN）、WindowsForum 450453（EN）、Notebookcheck（EN；zh 侧原本缺失）、Hacker News Show HN（EN）。**Tom's Hardware 由并行会话先行收录**（合流时去重保留单条）；并行会话同期另补 PixLib（RU）、ShiftDelete 论坛（TR）、网易二条（ZH）、X/xiax0603（ZH），并把 Instagram 条目改标 ZH-HK。
**存在但 URL 未核实，暂不收录**：快科技/mydrivers（ZH，11-01）、新浪财经（ZH，11-01）——核实法要求逐条 URL 落实后再入表。

### 2.7 第三轮发现（2026-11-20 执行：GA100 熔丝工具生态扫描 + 五仓入库）

触发：用户点名 ahnguyen17/ga100-fuse-re 与 kprinssu/ga100-ff-tools；顺藤摸瓜补全整条 GA100 熔丝工具生态。reference/ 本地库不入 git（.gitignore），登记于此。

| 仓库 | 版本 | 内容 | 与我们的关系 |
|---|---|---|---|
| ga100-fuse-re（ahnguyen17） | 7a10172→**74dfb16**（11-12 快进） | **FINDINGS-NOV12**：FF 池解码获 Kate VFI 第三方执行佐证（chain1 bits307-318 = 我方 append 记录 0x420004C1 的 data 字，两条独立推导一条实卡执行一致）；NO-GO 判定被外部烧写证据**取代**（剩余风险是执行性非证据性；append recipe 的 INCOMPLETE 旗仍立——FBP 记录只复活分区 1/4，完整 80G 还要 FBPA/FBIO/ROP_L2/GPC/TPC 各 die 记录）；gpcprobe 只读复审：8GB 卡 80GiB latent（FBP 1,4 门控非死、6,11 死）、10GB 卡 disable==defective 全域（40GiB 终局但 GPC 0,1,5 零 defect 可解）；8GB RIR 仍死（15/16 厂烧+1 毒记录）；10GB RIR 门烧社区已证（170hx-rir-tool，清除 disable_sw_override 后 Gen3+128SM 成为**易失软件覆盖**，每次引导重放）；glitch 工具两开源形态（pico-ga100vfi / rp2040-glitch-tool） | ** Kate VFI 佐证=两独立推导收敛**（我们 11-11 考据过 kate-land 库）；NO-GO→证据已存是重大状态变化，宪法 §1.6 永不烧写立场不变 |
| **ga100-ff-tools**（kprinssu，11-17，新入库） | 04573c9 | capture/plan/simulate/可选 burner 四件套，全公开源（Kate 的 ga100-options/core json + VFI blog）；**52 寄存器常量表全量核对与我们 ssdiag GA100 词典逐词一致**（独立实现零分歧=双向验证）；AGENTS.md 明文禁止 agent 烧写（与我方宪法 §1.6 同构）；**IFF_RECORD 0x820050 解码**（START[8:0]/LAST[24:16]，GA100 域 222..511）；MAGIC_D bit25=Gen4 限制位（chain2 blk47 bit3）；实验性 Gen3 pair（chain2 blk39 data bits1+9，0x0782→0x0580→DISABLE_GEN3_SPEED=0）；Gen4 completion（blk46 bit13+blk47 bits0/4/6，一 die 经验图）；CMP→A100 DEVID 0x20c2→0x20b5（chain2 blk37/38） | 寄存器表=**我方词典的独立第二源**；IFF_RECORD 解码是新增语义（见 reading-notes §6l——消费级 die 行数反推）；MAGIC_D bit25 与 JeusChrit 报的 bit21（app08 写 0x00200000）是**不同位**，均涉 Gen4 |
| **pico-ga100vfi**（dalzyu，11-18，新入库） | e1ebd97 | RP2350 **I2C-only** glitch：PMBus VOUT_COMMAND 三脉冲浅 dipping（MP2888B）对齐 PEX_RST 释放沿，**四线**免 PWMVID 拦截免 0402 拆除；实测 14% Goldilocks/shot、~5.5 shots/s、100/100 PCIe 链路恢复、中位 ~5 shots(<1s)；Goldilocks 判据 DSOV=0+CRC=0x55+PLM 开（单深 dip 会清整块→CRC=0，三脉冲浅波形只打 row0/1 控制 fuses）；adaptive v_dip（Thompson 采样） | 处理 glitch 步；FF append 执行器未公开；我方载具线不涉及（GA100 无 GSP），生态拼图+宪法引文素材 |
| **rp2040-glitch-tool**（JosiahWhite，11-12，新入库） | 09f26ef | 通用 RP2040 分段时序工具箱（I2C/GPIO 脉冲/调度写/PIO-DMA 波形，core1 独立执行，协议 v3）；Jupyter notebook 工作流 | pico-ga100vfi 是 GA100 专用应用层，此仓是通用基底；JosiahWhite=mellojello_（首证 I2C+PEX_RST 路径） |
| **cmp170hx-ffcalc**（sayhellotojungle，11-17，新入库） | 94a16e5 | 中文生态 FF 预计算：scan/mergeff/verify/report/gen/sim/burntool 七命令；16-bit 块自动合并；UUID/fingerprint 绑卡；burntool 断言式执行（program_row 幂等=断点续烧安全）；--a100 整字 MAGIC_BITS_D→0x00200000（chain2 blk46→0x8000/blk47→0x0000，**实验性猜测未实测**） | 与 cmpunlocker 独立的第三实现（同域三实现：ga100-ff-tools/ffcalc/170hx-rir-tool）；中文 README=中文矿卡生态自有工具线的标志 |

**交叉发现（reading-notes §6l）**：ff-tools 的 IFF_RECORD 解码反推消费级 die 熔丝行数——GA106/GA102 的 FUSE_REG_50=0x023f021e → START=542/LAST=575（>GA100 的 511，**≥576 行**），AD107 的 0x033f02ff → START=767/LAST=831（**832 行**）；FUSE_ADDR（GA10x=0x23f、AD107=0x33f）独立佐证=最后行地址。消费级 die 熔丝行数逐 die 不同且大于 GA100 的 512——交叉对照才浮出的新事实。

## §3 差距清单（五维，只列核实过的真实差距）

**① 芯片覆盖**：上游 recipes.c 理论表 87 ID（TU1x 19/GA10x 51/AD10x 17）远大于我方实机 22；但 2.0 重构把 GA106M 2520/2560 与 GA107 2582/25a2 从支持面**丢掉**（PR#160 只进了旧 main.c，refactor 未搬入 recipes.c，#238 用户靠手补一行宏）——逐 ID 表的维护性回归，反衬我方全段放行+映射表的稳健。上游 Turing **零实机报告**（#238）；我方 Turing 是全网唯一有 GSP 模式纪律+取证矩阵+Windows 实机（1f07/1f06 + fork 侧 MSI TU102）的深度线。笔记本：上游新增 27e0/2860/25a2/24dd 等报告，我方对应 ID 仍是 🟡/待复测（2560 复测、2507/25a2、2820）——**追赶点**。
**② 冷窗质量**：各家守卫同构（PROM 钉/冷态预检/BME/脏关机不动硬件）；我方 WPR2/EALREADY/EBUSY + PM preflight + warm 选择性接受仍是独有层；Linux 侧上游有 resume 自动重放（`gpu_unlock.resume`，休眠不覆盖）而我方 Windows 侧=ssdiag --reapply 手动——**Windows 侧自动 resume 重放无人做到**（aarvsn 声称未验证）。
**③ 载具鲁棒性**：**无头/无 GOP 场景同行领先**——impacifist 有无头 USB 路径+F8 测试引导项、KohakUnlock 有 headless-display PR、Siselea 有单显示器免假负载补丁；我方 gop_belongs_to_target END 节点 bug **已修复**（`path_belongs_to`，tx_detach.rs:53-84；见 §4.0）+无 GOP 方案未产品化。多卡：Kohak 唯一 NCCL 双卡实证；我方多卡=顺序解锁+tx-select-bdf（无双卡数值实证）。TB4 低位 staging 仍独我方。
**④ 分发与生态**：**impacifist 社区流程规模领先**（12 天 ★1465、Discord、issue→离线收集→逐机 LOCAL profile 生成→22 项门→USB 的支持性机器、SOURCE-MANIFEST 924 文件清单+provenance 逐字节重建证明）；gpuunlock.com 7 语言站点+友链环；上游 Linux 打包生态广（arch/deb/rpm/unraid 插件+CI，周边有 NixOS/群晖/Talos/Unraid 移植）；我方在**中文深度、12 语言媒体收录、逐 issue 取证文档**领先，但无 Discord/无 profile 生成管线。上游 FAQ 把 Windows 用户指给 impacifist 并警告"四处流传的安装器"——第三方整合包正在分走 Windows 用户。
**⑤ 验证纪律**：impacifist 的受控锁定基线+维护者/贡献者测试区分+逐字节重建证明值得学；Kohak 抓出上游 mmapeak 零输入坍缩——基准方法论审计有价值；X-WIDE（A6000 填充+GA106 错判）、BrightRaider（Ampere 数字自认推算）是纪律反例；媒体误传（VideoCardz 把 4090 FP16 写成 2070 FP32）说明对外口径要盯。

## §4 可采纳项分级表

> P1=立即采纳；P2=应采纳；P3=实验/观察；P4=仅记录不采纳；P5=明确不采纳（反例/违宪法）。代码级采纳一律另行立项，本轮只做登记与文档级落地。

| # | 来源 | 事实/长处 | 我方现状 | 采纳形态 | 成本 | 优先级 |
|---|---|---|---|---|---|---|
| 1 | impacifist | SOURCE-MANIFEST.json（924 文件 SHA-256）+ provenance.json（成功 EFI 逐字节重建证明）+受控锁定基线模板 | release 有 SHA256SUMS 但无 manifest/重建证明 | 发布工艺增补 manifest+provenance（另立项） | 中 | **P1** |
| 2 | 上游 #28（3615074213） | 独立复现我方 #88/#61：X99 AMI CSM-on→Code 12、CSM-off 正常；板级天花板 1024 vs 846 FLOP/SM/clk | Code 12 定律已定（#35/#61） | 归档旁证进 community-reports/docs（本轮文档级落地） | 零 | **P1** |
| 3 | travis 2654419 | MSI TU102：FEAT 回锁值 **0xffffffef**（bits5/6，非 0xffffff8f）；guarded-auto 策略（不 SEC2 复位、一次性 token、失败驻留不重试） | cold-values/open-questions 未记录该回锁值方差 | 补录 cold-values.md + open-questions（本轮） | 零 | **P1** |
| 4 | cmp90hx-unlock 76940ae | XP3G 特权域 @0x8E1B0 全图：GA102 全拒（含 SEC2 ROP）/TU102 可开（合成签名写）；XVE 镜像修正图；link-policy 寄存器组清单 | TU106 XP3G_PLM0=OPEN 已观察但无可写性验证；XVE 偏移无记录 | M1 采样扩展（只读，无门控）+cold-values 补录（另立项采样） | 低 | **P1** |
| 5 | 本轮媒体核实 | VideoCardz/WindowsForum/Tom's Hardware/Notebookcheck/HN 五条 EN 条目 URL 已核实 | README 缺这五条 | **本轮追加** README 列表 | 零 | **P1** |
| 6 | nv_unlock_win 0.2.14 | 黑屏场景逐行时间戳+**三重 flush**（注入前/注入返回/StartImage 前） | flush 旋钮存在（#97）但无边界强制 | 登记为实现任务（关键边界强制 flush，另立项） | 低 | **P1** |
| 7 | nv_unlock_win 0.2.12 + TOTORONG | 预载 bootmgfw（事务前 LoadImage）→…→StartImage，实证可行 | totorong 对照标"可选优化"未做 | chainload 预载立项（消除事务后分配失败面） | 中 | **P2** |
| 8 | impacifist+Kohak+Siselea | 无头 USB/F8 测试项/headless-display PR/单显示器免假负载补丁 | gop_belongs_to_target END 节点 bug 已修（tx_detach.rs:53-84）、无 GOP 方案未产品化 | 无头/单显路径立项（END 节点比对已完成） | 中高 | **P2** |
| 9 | cmp50hx-unlock df2fe11 | GSP-RM TU10x **610.43.03** IDA 库（恰同钉版）+"I—IDA"证据分级法 | RE 工具链无 GSP-RM 库 | 本地引入（334MB LFS 不入库）+分级法写进 RE 惯例 | 低 | **P2** |
| 10 | 上游 kmod resume 语义 | resume 自动重放（+1s）、D3cold 旋钮 NVreg_DynamicPowerManagement=0x00、休眠不覆盖 | RTD3 擦解锁已定（issue#9），Windows 有 --reapply | docs 交叉引用 Linux 经验（本轮一句话落地） | 零 | **P2** |
| 11 | KohakUnloak 方法论 | 上游 mmapeak 编译期零输入坍缩——基准工具可能虚高 | README 口径用系统级实测（张量~2.6×） | 基准纪律补一句教训（本轮） | 零 | **P2** |
| 12 | KohakUnlock | 唯一 NCCL 双卡实证（2×2080Ti 22G，64MiB 36.77GB/s） | 多卡顺序解锁无双卡数值实证 | 列为未来实验候选（需双卡机器） | 高 | **P3→P4（11-02 复核降级）**：多卡共存字段证据已在案（2803/2805"双卡环境"，#51/#33/#56），缺口仅 NCCL 数值=Linux 算力 niche，非本载具 lane，不为它购置双图灵 |
| 13 | aarvsn | WDM 下层过滤驱动+resume 重放声称（零证据，★0） | — | 观察其是否出证据 | 零 | **P3（保留观察）**：唯一在试 Windows resume 自动重放的形态；我方系统内对应物=ssdiag --reapply（已存在，勿建常驻项） |
| 14 | 上游 2.0 回归 | recipes 丢 GA106M/GA107 条目，用户靠手补 | 全段放行天然免疫 | 观察上游修复；作为全段放行论据记录（本轮已写） | 零 | **P3（存续+升格）**：11-02 核查 upstream 7eb51bc 后 5 天零新提交——回归未修，3050/3060M 用户在 upstream 2.0 上会撞墙，我方全段放行=替代路径（竞争面事实） |
| 15 | 上游 #238 笔记本新增 | 27e0 首报/2860 D3cold/25a2/2560 SB-on 成功 | 我方对应 ID 🟡 待复测 | 排进复测队列（2560 优先） | 中（需实机） | **P3（文档层已吸收）**：11-02 矩阵已补 2860 🟢、27e0/27a0 显式三源复核；残值=纯硬件复测队列（2560 有 SB-on 配方：Dell G15 5520/Bazzite/580.178.04；25a2；2820 魔改） |
| 16 | X-WIDE 载具 | 三计划任务+脏关机守卫"屏幕一定回来"的恢复措辞；rescue 分层 | — | 记录措辞与任务编队形态 | 零 | **P4→P5（11-02 复核降级）**：rescue 分层=载具固有（我方失败态=安全冷态+链回继续，无此需求）；恢复措辞 README 三场景手册已覆盖；形态与宪法冲突维持不采纳（并入 #21） |
| 17 | chenxluo | 内置 ESP **BootNext 一次性**安装（无常驻项）；三处链回 bug 修复记录 | 交付物=USB（#73 裁决不动） | 仅记录生态形态；链回 bug 教训归档 | 零 | **P4→关闭（11-02 复核）**：三 bug 逐条对照已吸收——RAM 载入→我方本就 DevicePath 文件载入；GPT 缺 HD 节点→我方 splice 拒绝非预期布局+双信号指纹；BAR0 双基→n/a。BootNext 形态已存档 §2.1 |
| 18 | 170hx-rir-tool/ga100-fuse-re | **不可逆 OTP 烧写已在生态内实证**；FF 池/RIR 布局破解；RIR 烧写清单勘误 | 宪法 §1.6 永不烧写 | 宪法引文补一句生态现实（本轮） | 零 | **P4** |
| 24 | Cyridd/cmpunlocker（11-03 补扫） | 40HX=TU106 硅上的 FEAT/selector/Gen2 重训练/8G ReBAR 全套实测；CPU-RM 预驱动模块的 **1 MiB 临时 WPR** 资源极简变体；主动勘误文化 | 我方 TU106 #10（consumer 钳制态）、#11（BAR1）、P1-4（XP3G/Gen2 前门）各缺同 die 对照数据 | M1 采样后与其 40HX 公开值做同 die 交叉对照；1 MiB temp-WPR 记入 staging 设计备选 | 零（对照）/低（备选） | **P3** |
| 25 | seti9585（11-03 补扫） | **FLR 后从本卡 Option ROM 自恢复 GOP**——单卡无 iGPU 机的显示恢复路径；FP8 翻倍数据点 | P2-8 无头/单显线目前只覆盖"跳过断连"与固件重绑两条路 | P2-8 立项时评估"自 ROM 恢复 GOP"为第三条路（单卡机 reconnect 失败的兜底） | 低（评估） | **P3** |
| 19 | X-WIDE "GA104/106/107 做不了" | 被上游+impacifist+nv_unlock_win 多方证伪（§2.4） | — | 反例存档，答复社区引用时注明 | 零 | **P5** |
| 20 | X-WIDE A6000 行 | 专业卡无钳制（上游原话 "runs at full rate"），预期增益≈0，无 A6000 实测证据 | 我方矩阵只收有解锁收益的卡 | 反例存档 | 零 | **P5** |
| 21 | X-WIDE 载具前提 | testsigning+关 SB+预构建 sys 分发（pmxdrv/#40 定谳同构） | 宪法 §9 冲突 | 明确不采纳 | 零 | **P5** |
| 22 | TOTORONG/craftingmod 分发形态 | 直接分发 EFI/payload 二进制 | 宪法 §1.6 资产纪律 | 明确不采纳 | 零 | **P5** |

### 4.1 P1 明细（立项登记）

**P1-1 发布工艺增补（源：impacifist）**——补齐"逐字节可重建"证据链。
- 落点：`release/make-usbroot.ps1`（产物清单现成 SHA256SUMS 之上升级）+ 新增 provenance 生成步骤；仓库根目录 `check_efi.py`（banner 校验已有，[[github-publish-prep]]）接入 provenance 比对。
- 形态：①SOURCE-MANIFEST：usbroot 全文件 SHA-256 + 生成命令 + 钉版输入清单（maker 管线钉 hash 已有，补记录格式）；②provenance：成功实机 EFI 的 SHA-256 + 换机重建 byte-identical 声明 + 输入版本矩阵。
- 验收：另一台机器跑 make-usbroot → SHA256SUMS 与 provenance 逐条一致；check_efi 通过。
- 成本：脚本级 1 天；依赖无。

**P1-2 上游 #28 旁证归档（源：Zagitta issue #28，3615074213）**——Code 12 定律的独立复现。
- 落点：`docs/community-reports.md`「补充实测数据」节新增一行：X99 Jingsha AMI 5.11 CSM-on→事务全绿但 Windows Code 12/0xC0000018，CSM-off→正常；板级天花板 0x151E 板 ~1024 vs 0x300 板 ~846 FLOP/SM/clk。
- 证据：`https://api.github.com/repos/Zagitta/gpu-unlock/issues/28/comments`（2026-10-31）。
- 验收：表行 + 链接在位；与 #61 定律行互链。成本：半小时。

**P1-3 FEAT 回锁值方差补录（源：travis fork 2654419）**
- 落点：`docs/cold-values.md` 新行（TU102 1e07/子系统 1462:371d，MSI；回锁值 **0xffffffef**，观察条件=guarded-auto build 004、driver 610.88/GSP 610.57.01；对照我方默认假设 0xffffff8f）；`docs/open-questions.md` 增条目：PLM 回锁值随板/驱动版本的 bits5/6 语义。
- 纪律：归因附 hash（2654419）；002/003 两次 STOP 归因为 fork 本地守卫 bug（其报告已自证）。
- 成本：文档半小时；依赖无。

**P1-4 XP3G 域 M1 扩采样（源：cmp90hx-unlock 76940ae）**——零写，纯读回，M1 级不触门控。
- 落点：`loader/src/sample.rs` 寄存器并集追加：PLM 0x8E1B0、合成写口观察位 0x8E110/8E11C/8E12C、XVE 镜像 LnkCap 0x88084/LnkCtl 0x88088/LnkCap2 0x880a4/LnkCtl2 0x880a8、link-policy 组 0x8841C/0x88610/0x8C040/0x8C1C0/0x8C2C0/0x8872C；`tools/ssdiag/main.rs`（v0.6.x 字段轮惯例，AD10x 64G-BAR1 行同位）同步加字段。
- 判读设计：TU106 XP3G_PLM0 已知 OPEN（cmp-features 轮实测）——若 OPEN 且 link-policy 值非全 badf5040=链路策略域可及（Gen2 前门候选）；若 OPEN 但寄存器全死=只读残余（GA102 形态，PLM 打开≠域内可写）。
- 验收：TU106 一轮采样落盘 `docs/evidence/tu106-1f07/`；badf 三桶分类沿用；与 TU102/GA102 文献值并排归档。
- 成本：半天+一轮真机；依赖无。

**P1-5 媒体条目**——已落地（含 864b887 去重收尾），无余项。

**P1-6 事务边界强制 flush（源：nv_unlock_win 0.2.14）**
- 落点：`loader/src/logging.rs`（flush 频率 71-74 行）+ `loader/src/tx.rs` 边界点。
- 形态：边界点常量化（建议 ≤6：claim 完成 / FWSEC 点火返回 / booter START 前 / selectors 写后 / FLR 前 / StartImage 前），边界处无条件 flush + 既有时间戳。
- **风险（必须消融）**：#38 轮已证逐行 flush=变慢主因、13 次停顿全锁 1.23-1.27s=USB BOT 固定超时——边界 flush 点若落在 BOT 敏感窗会复现停顿。设计约束：边界数少、消融轮对比总耗时与停顿计数，超 1 次新增停顿即回退。
- 验收：QEMU 负控（FLR 后模拟掉电，日志最后条=FLR 前边界）；真机回归 22.1s 基线不劣化 >0.5s。
- 成本：中（实现半天+消融一轮）。

### 4.0 执行状态回写（2026-11-02，landscape-p1p2 分支）

| 项 | 状态 | 证据 |
|---|---|---|
| P1-2 | ✅ 已落 main（8dbe2ce） | community-reports 新增 X99 CSM 旁证小节 |
| P1-3 | ✅ 已落 main（8dbe2ce） | cold-values TU102 回锁对照小节 + open-questions #12 |
| P2-10/P2-11 | ✅ 已落 main（8dbe2ce） | warm-resume-entry Linux 对照节 + faq 基准工具注记 |
| P1-4 | ✅ 代码落地（df27304） | sample.rs XP3G/XVE/link-policy 14 行（ssdiag 第三轮已含同并集，无需改）；真机采样轮待跑 |
| P1-1 | ✅ 代码落地（c443722） | release/make-provenance.ps1，usbroot 实跑 18 文件、双跑 hash 幂等 |
| P1-6 | ✅ 代码落地（f06a953） | FLUSH_MARKERS +claim:/FLR/BOOTER:/FWSEC:（≤+50 行 flush，消融红线入注释）；sim 14 绿 |
| P2-7 | ✅ 代码落地（5655f12） | 预载+PE 结构探针+回退路径+\tx-no-preload.txt；双特性零 warning；**QEMU 引导回归+真机轮待跑** |
| P2-8 前置 | ✅ **发现已修复** | path_belongs_to 节点对齐版已在主线（tx_detach.rs:53-84），28B→36B AcpiAdr 形状用例在 sim/src/devpath.rs（sim --lib 74 测试全绿）——记忆中"待修"已过时 |
| P2-9 | ✅ 已引入本地 | gsp_tu10x_610.43.03.elf.i64 318MiB 落盘 nv-uefi-re 参考目录（LFS，不入库） |
| P2-23 | ✅ 代码落地（1dd4a70） | tools/collect_compat.py，合成 TU106 日志验证通过 |
| 待真机/QEMU | ⏳ 登记在案 | P1-4 采样轮、P1-6 消融、P2-7 QEMU 引导+真机回归（一轮 TU106 可覆盖前三者） |

### 4.2 P2 明细（立项登记）

**P2-7 预载 bootmgfw 链回（源：TOTORONG 工艺 + nv_unlock_win 0.2.12 实证）**
- 落点：`loader/src/chainload.rs`（自卷设备路径前缀指纹已在位，[[chainload-self-volume-fingerprint]]）。
- 形态：入口即 LoadImage(bootmgfw) → 事务 → GOP 重连 → StartImage(预载映像)；预载失败回退现有后载路径（保持双路径）。
- **风险**：预载映像页在事务/FLR 期间处于 GPU DMA 可达窗——需验证页完整性（StartImage 前读回校验或 AllocateReservedPages 隔离），否则引入新的交棒崩溃面。
- 验收：QEMU 全链绿；真机一轮以 Code 12 定律三态判据（reconnect 成功/bootmgfw 重建成功/双败）回归；预载页校验通过。
- 成本：中；依赖无（可与 P1-6 同轮实机）。

**P2-8 无头/单显路径（源：impacifist F8 headless + Kohak PR#7 + Siselea 单显补丁）**
- 落点：`loader/src/gop.rs`——gop_belongs_to_target END 节点比对 bug **已修**（`path_belongs_to` 节点对齐版，tx_detach.rs:53-84；[[pr13-gop-reconnect-review]]：父 28B vs 子 36B AcpiAdr，多卡对称误判=0x91 风险），可直接谈无头形态。
- 形态：①无 GOP 机器：现成 `\tx-gop-disconnect.txt` 开关路径产品化（跳过断连+日志注记）；②单显示器免假负载：读 Siselea patches 具体做法后再定（其 v20 quiet-profile 单显补丁思路）；③兼容上报流水线（impacifist 式：issue 模板→离线收集→逐机 profile）——**新增登记 P2-23**，落点 `tools/`（Python 侧，复用 ssdiag 采集）。
- 验收：QEMU 无 GOP 负控（OVMF 去 VGA 配置）；真机一台无头机器全链；多卡对称场景不复判错（END 节点修复已回归）。
- 成本：中高；依赖 P1 采样轮无耦合。

**P2-9 GSP-RM IDA 基座引入（源：cmp50hx-unlock df2fe11）**
- 落点：RE 工作目录（`D:\git-repo\nv-uefi-re\`，[[fuc-disasm-toolchain]]）git-lfs 拉取 `decompil/gsp_tu10x_610.43.03.elf.i64`（334MB，**不入库**）；分级法（"I—IDA"=开源二进制内核对过函数/指令/xref）写进 RE 文档惯例（reading-notes 或新 docs/re-discipline.md）。
- 价值：RM 策略接线已定位（pcie_apply_link_speed_policy @TU102 0x4CB25B8）——TU106 RM 行为问题（GSP 模式交棒、RTD3、Code 12 交棒归属链）有了可核对的静态基座。
- 验收：库可开；一条已知结论（如 scrub 等待语义）在库里复核通过。
- 成本：低（下载+文档半天）。

**P2-10 resume/休眠语义文档化（源：上游 kmod）**——已落（§7.3 收录一句话），余项：`docs/warm-resume-entry.md` 与 faq RTD3 节互链上游 `gpu_unlock.resume` 默认开/休眠不覆盖/NVreg_DynamicPowerManagement=0x00 对照表。成本：零。

**P2-11 基准纪律对照（源：KohakUnlock 抓出上游 mmapeak 零输入坍缩）**——已落（§7.3 规律 1），余项：README 吞吐口径节加一行"基准工具须验证输入非零/非编译期折叠"注记。成本：零。

**P2-23 兼容性收集流水线（源：impacifist issue→离线收集→逐机 profile）**——新增登记。
- 落点：`tools/` 新增收集脚本（Python，复用 ssdiag 0.6.x 采集输出为规范 profile），GitHub issue 模板配套。
- 边界：只收**报告格式**，不改交付物形态（#73 裁决 §1.4 对项目交付物绝对——不是 installer，是证据收集）。
- 验收：一条真实 issue 走通模板→脚本→profile 全流程。
- 成本：中；依赖无。

## §5 覆盖矩阵裁决：「是否已是全网最大的覆盖矩阵兼容生态」

**口径 A——单项目实机验证 device ID 数（带可归档证据）**：我方 **22 个 ✅**（Ada 12：2684/2689/2704/2705/2709/2757/2783/2803/2805/28a0/28a1/28e0；GA10x 8：2206/2216/2420/2489/249d/2504/2520/2484-仅EFI；Turing 2：1f07/1f06），外加我方血统 fork 的 MSI TU102 1e07 guarded 实机（2654419）。同行单仓最高为 **impacifist ≈9 个**（GA102×4/GA104×4/GA106×1，维护者+贡献者分级证据）、KohakUnlock 4 个（含双卡）、nv_unlock_win 3 个（含负结果）、TOTORONG 1 个。→ **该口径下我方居首，且是唯一三族（Turing/Ampere/Ada）单工具全覆盖并各自有实机锚点的项目**。

**口径 B——社区报告总量**：上游 Zagitta "100+ 用户报告"（Ampere stable，50+ 条 #238 讨论、驱动跨 550–615、含 SB-on 成功与 8×4090/多卡 Proxmox），报告条数领先但 Turing 零、证据为论坛自述级；我方 README 收录 38 条媒体/12 语言+community-reports 24 行实证表。→ **报告总量口径上游更大，但证据密度与 Turing 深度我方独占**。

**口径 C——理论支持面**：上游 recipes 87 ID（逐 ID 表，Release 2.0 重构时丢过 GA106M/GA107 条目）vs 我方全段路由（0x1e02..0x1fff|0x2182..0x21d1 / 0x2200..=0x223f|0x2400..=0x25ff / 0x2600..0x28ff；**0x2240..0x22ff 音频/Tegra/H100-NVSwitch 尾段已于 2026-11-02 按 pci.ids 剜出**（cc32265，纵深防御——class-03/function-0 枚举过滤器本就跳过它们），ES/原型 SKU 显式列出（a4f7a06），无零售名 Turing bare-die/内部板命名补齐（e890f18））——**理论路由宽度我方更大（全段+纵深防御 vs 逐 ID），实机验证深度我方更大（22 vs 上游 Turing 零/GA10x~AD10x 约 20 个有报告的 ID）**。

**结论**：「全网最大覆盖矩阵兼容生态」在**口径 A（实机证据矩阵）+ Turing 深度 + 三族单工具**意义上**成立**；不成立的维度要如实说：**社区运营规模**（impacifist ★1465/Discord/逐机 profile 管线）与 **Linux 打包生态宽度**（上游发行版全家桶+周边 NixOS/群晖/Talos）被同行超越；我方的不可替代层=取证纪律（evidence-as-commits、0x91 矩阵、WPR2/守卫语义、ssdiag 系统内读回、TB4 低位 staging）、中文生态深度、以及 Turing-GSP 这条全网唯一有人走通的 Windows Turing 线。风险项：impacifist 不署名上游血统（含我方）且正在收编 Windows 用户心智，上游 FAQ 又把 Windows 用户导流给它——Windows 端话语权竞争加剧。

## §6 本轮已落地（文档级）

1. README 媒体列表中英双语追加（rebase 合流去重）：VideoCardz/WindowsForum/Notebookcheck/Hacker News 由本轮核实追加；Tom's Hardware/PixLib/ShiftDelete 论坛/网易×2/X-xiax0603 由并行会话收录（见 §2.5）。
2. 论文引用修正：docs/credits.md 与 docs/cmp-gen2-sm-unlock-assessment.md 的 Pry canary 论文条目补全题名/日期/双 DOI（概念 20916111 / 含 debug booter 版本记录 20916112）+ ResearchGate 链接（见 §7.1 注）。
3. 本报告归档；reference/ 更新与特例处理见 §1（envytools 本地补丁入 stash、重复克隆已删）。
4. P1 中 #1/#3/#4/#6/#8 的代码/采样级落地均**另行立项**，本轮不动 loader/sim/assets。

## §7 全景时间线（公开参照版）

> 用途：给后来者一张"NVIDIA 寄存器算力解锁"生态的演进图。日期一律以可归档证据（Zenodo DOI / 仓库首提交 hash / tag / 带日期报道）为准；口说日期不录。

### 7.1 主线四阶段

| 阶段 | 时间 | 事件 | 证据 |
|---|---|---|---|
| ① 机制论文 | **2026-06-26** | Jon Pry《A Canary in the Crypto Mine: Defeating Stack Protection in a GPU Secure Coprocessor》上 Zenodo：出厂 GSP debug booter 弱加密 + 栈保护击破，普通 root 主机完成 **FLR 存活的持久解锁**——V67 canary 理论源头（概念 DOI 10.5281/zenodo.20916111，含 debug booter 版本记录 20916112） | [Zenodo DOI](https://doi.org/10.5281/zenodo.20916111) · [ResearchGate 408132536](https://www.researchgate.net/publication/408132536_A_Canary_in_the_Crypto_Mine_Defeating_Stack_Protection_in_a_GPU_Secure_Coprocessor) |
| ② 数据中心/矿卡算力解锁 | 2026-07-31 | CMP 170HX（GA100=A100 同硅）公开解锁线成型：Falcon BootROM `.fwsignature_ga100` 先载后验 → ROP → HS 写 PLM → 64GB HBM2e/满算力（cmpunlocker，Consensus-Protocol）；「Liberating the A100 beast」口径出圈 | cmp170hx 技术文档 README 07-31 版（本地 HEAD d923a25 08-22 加中文化 PR#1） |
| ③ 机制深化与矿卡外溢 | 2026-08 ~ 10 | 08-18/08-21 hyper.ai、irz.fr 报道；08-22 cmp90hx-unlock（GA102 V67 链 + **XP3G PLM 发现**）与 cmp170hx 文档站同期；09-12 LTT Labs 170HX 文；09-18 gpcprobe；10-02 ga100-fuse-re（FF 池/RIR 布局）；10-10 cmp50hx-unlock IDA 库线 + 170hx-rir-tool（**不可逆 OTP 烧写实证**）；10-17 p104-gen2-unlock 公开（P104 Gen1x4→Gen2x4）→ 10-28 v3 双仓 + DaZuiZZZZ P106 Gen2/×16 两仓——**矿卡 PCIe 解锁线** | 各仓首提交 hash（见 §1/§2.2） |
| ④ 消费级解锁高潮 | 2026-10-19 ~ 11-02 | USB/UEFI 预驱动载具爆发：两周内 ≥25 个公开实现/移植/打包仓 + 我方一线五版本 + 上游 Release 2.0 + 主流媒体四语种报道波；逐仓节点见 §7.2 | 各仓 tag/首提交 |

注：坊间有「4 月论文」之说，公开检索（arXiv/Zenodo/ResearchGate）**落实到的最早机制论文即上述 06-26 Zenodo**；若另有所指（如中文社区私有渠道），拿到出处即可续表，宁可空一格也不写无证据日期。

### 7.2 消费级高潮逐仓节点线（高竞争力 repo）

| 仓 | 节点线（均 2026 年） |
|---|---|
| **windows-GPU-UNLOCK**（impacifist，★1465） | 10-19 基座 rough2515 v0.10（3080 2206 首报）→ 10-20 **v0.1.0 首发**（9c54159）→ 10-23 v0.2.0（英文化+兼容上报流程）→ 10-24 v0.3.0/v0.3.1 → 11-01 fd8bbea（PR#139 MSI 3080Ti）+ 转组织运营。12 天 118 commits/139 PRs |
| **gpu-unlock**（Zagitta，Linux kmod 权威） | 本地浅克隆自 10-24（af28cbb，更早史不在本地）→ 10-26 GA106M 2560（PR#160）+ 3070 LHR 2488（PR#140）+ 3090 报告×4 + recipe 重构（09305c4）→ 10-27 **Release 2.0**（0532473）+ unraid 插件 + #238 成功报告帖 → 10-28 sparse/PMCSR-D0 修复。100+ 用户报告，Turing 零 |
| **KohakUnlock** | 10-25 首发（guarded TU102 研究端口 bc0c727）+ TU104 2060 1e89 移植（13a615a）→ 10-27 headless-display PR#7（533013a）+ 免 U 盘 ESP/GUID 载荷分区四阶段 + auto-attempt → 10-29 TU102 2080Ti 1e04/子系统 12fa（effa3bb，@280W 网格 +74%）→ 11-01 双 PR 合并（1e89/driver_override）。唯一 NCCL 双卡实证 |
| **nv_unlock_win** | 10-27 0.2.4（f78a0fb）→ 10-28 0.2.6 USB 引导列表 + 0.2.7 隐藏 ESP 脚本 → 10-29 **0.2.12 Ada 4080 MMA 验证**（2e7c95e，+63/66%）+ 0.2.13 白名单拦截 3050/未列名 Ampere → 10-30 0.2.14 逐行时间戳+三重 flush → 11-01 TITAN/3070Ti 口径修订 |
| **TOTORONG**（AD103_win_unlocker，HF） | 10-23 v0.4.18/RUN19（3ac2fee 首提交同日）——AD103 Windows EFI 先例 + **唯一二进制分发先例**；此后无更新（单卡实验收束） |
| **gpu-unlock-ada**（JustAResearcher） | 10-24 4e7fefc（AD102 四写链+验证纪律；PR#6 已合）→ 10-25 笔记本功耗基准修（d28c485）；其 brandonjank fork（10-24）开 Windows UEFI 实验支线 |
| **X-WIDE-gpu-unlock-win** | 10-31 一小时 7 commits 冲出（自签内核驱动 gpuunlock.sys + 三计划任务 + 面板 v3）→ 11-01 整合包 v3.1.1 + 「GA104/106/107 做不了」矩阵（**被上游/impacifist/nv_unlock_win 多方证伪**，见 §2.4） |
| **我方 nv-uefi-unlocker** | 10-26 首提交（1767113，M0-M4 全量落地）→ 10-28 **v2.1.0–v2.1.4 五连**（GA10x 全段放开+A6000/3050A 类内显卡修正）→ 10-29 v2.1.5（GA106 2504/2520 首批全链，#70/#71）→ 10-30 **v2.1.6 stable**（Code 12 定律收官+非递归重连，PR#66）+ TechPowerUp 报道 → 10-31 v2.1.8（GSP-HALT 门默认+FWSEC 低位 staging 默认，#14/#16 定案）→ 11-01 v2.1.9-rc1（WprMeta 转储+VRAM staging 载具，#89）+ VideoCardz/Tom's 报道 → 11-02 本轮普查（3747e3f）。**7 天 9 个版本 tag、22 实机 ID、12 语言报道** |

### 7.3 读写这张图的三条规律

1. **理论先行，产品滞后 3 个月**：06-26 论文 → 07-31 矿卡闭环 → 10 月消费级爆发；机制（canary/ROP/PLM）全程未变，变的只是载具（kmod→GRUB→UEFI USB→内核驱动）与工程化（守卫/白名单/日志/兼容上报）。
2. **算力解锁与 PCIe/容量解锁是两棵树**：同源于 Pry 论文，但速率钳（消费级 tensor）、容量钳（170HX 显存）、链路钳（矿卡 Gen2）由不同 PLM/熔丝域把守（cmp90hx XP3G、ga100-fuse-re 分别证实 Gen3 与容量是另一堵墙）；跨树移植不成立（本报告 §2.2 XP3G 行）。
3. **分发模式在分岔**：源码+钉输入自建（我方/上游/Kohak）、二进制直发（TOTORONG/craftingmod/X-WIDE 整合包）、社区流水线（impacifist LOCAL profile）——三者合规与安全姿态差异极大，上游 FAQ 已公开警告来路不明的 Windows 安装包。

## §8 2026-11-30 增补：QuixiAI/nvdriver（AI 代理工程）

- 新增克隆 `reference/nvdriver`（521 MB，HEAD `ca94124`，40 commits，2026-11-23→11-29）；详 [nvdriver-survey-2026-11-30](nvdriver-survey-2026-11-30.md)。
- 定位：Linux 侧 `nvidia_rs.ko` 替换驱动（post-boot；唯一真机证据为 8×V100-SXM2-32GB），不做 pre-driver FWSEC/booter/PLM 事务，与我们的攻击面正交。
- 可用：580.178.04 软件门 REA（P2P 50 项表/品牌位/arch cutoff/vGPU 白名单）、ACR/SEC2 first-open 逆向笔记、真实 V100 BAR0 转录。
- 不可用：Ada SS0/SS1/PLM 地址（`0x419a00/0x419a04/0x118040`）与 AD107M 实采（`0x82381c/0x823820/0x823804`）不符；CMP“全解锁”在代码里仅为 PCI ID 准入；无顶层 LICENSE 且含抽取的 NVIDIA ucode 片段——**零代码/固件引入**，只作二线线索。
