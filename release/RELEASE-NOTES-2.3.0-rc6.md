# v2.3.0-rc6（2026-12-29）—— 预发布：GTX 16 / CMP 30HX 正式入主线、Quadro 默认开启、40 系 OVR / ACPI L2 / ReBAR 双路径

**本版是 v2.3.0-rc5 之后的增量预发布（GitHub 标记为 Pre-release）**，**最新稳定版仍是 v2.2.1**。本版正式把 16 系（GTX 16 / CMP 30HX，TU116/TU117）纳入主线标准流程：四门 64 KB 金标 payload + 易失 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR，四扇 PLM 门保持 OPEN；合入 2026-12-25 之后 main 的 slow-GOP 自适应静音、ReBAR 双路径（含 DXE GCD 空闲 MMIO 窗口判据）与 ssdiag 0.9.13；**20/30/40 系 Quadro override 改为默认开启（门控反向）**；**40 系默认 payload 切换为 `FEAT_PLM + XVE_PLM + RECONFIG_PLM` 六写金标，旧 `\tx-ada-feat-only.txt` 标记退役**。本说明同时给出 16 系“此前不能”的本质与 resense 路径、Quadro / 40 系 OVR / ACPI L2 `guard` / ReBAR 双路径的机理、16 系 TPC 解锁矩阵，以及 30 系当前为何仍无法回收 TPC。发布准备零 GPU 写入、零真实硬事务。

## 一、核心更新

- **16 系（TU116/TU117）标准解锁流程（正式包含 GTX 16 / CMP 30HX）**：
  - 金标 payload 更换为下游实机验证的 `v67-tu11x-four-plm.bin`：64,000 B，SHA-256 `56e5addb843e5562db9fa7b6dade7b2badea08b4d03822bccabcd09c26ced9d8`，四写到 `DEBUGCTRL_PLM 0x0210e0` / `FLOORSWEEP_PLM 0x0210dc` / `XVE_B_PLM 0x088ab4` / `XP3G_PLM0 0x08e1b0`（均 `0xffffffff`），不关任何门。
  - 标准宿主阶段：快照 960 个 fuse shadow（`0x021100..0x021ffc`）→ `DEBUGCTRL.SENSE_ZERO` + `FUSE_CTRL=3` 触发 Row-0/1 re-sense → `EN_SW_OVERRIDE=1` → 恢复非屏蔽可读影子 → 清三条 Gen3 禁用影子（`0x021250`/`0x02157c`/`0x021580`）与七个 `OPT_SM_SPEED_SELECT_*`（`0x0217d4..0x0217ec`）→ 读回验证安全影子（`PRIV_SEC_EN=1`、`GSP_DEBUG_DIS=1`、SCP 非调试、`FUSE_WDATA=0`）→ XVE/XP Gen3 策略 + GPU/上游端口 `LnkCtl2.TLS=3` → 读回 `LNKCAP`/`LNKCAP2`。`FUSE_WDATA`/`CMD_WRITE` 永不触碰，无 OTP/NVRAM/VBIOS 写入。
  - 四扇 PLM 门保持 OPEN（keep-open，与 20/30 系一致，无 gate-close 写）；销售路径采用 **stock signature 复原 → clean post-Gen3 FLR** 作为驱动接受机制（与 30 系同构），FLR 后重新应用 XVE/XP 策略/TLS 并验证；若同时启用 `rebar_then_tx`，在 FLR 后重新应用已验证的 ReBAR pair。
  - 16 系 `tpc_unlock` 走 20 系标准 `cmp_fuse_core`/`cmp_fuse_host`，所需门仅 `DEBUGCTRL_PLM + FLOORSWEEP_PLM`（不需要 `FEAT_PLM`）；`all-off`/显式列表/`tpc_lock` 语义与 20 系一致。
  - `make-usbroot.ps1` / `make-usbroot.sh` 与 `-Family all` 已包含 `tu11x`；`-Family 16` 可单独制 16 系盘（含 CMP 30HX `10de:2189`）；`assets` 已重建并验证 `generate-tu11x` 产出上述 `56e5addb…` 金标。
  - 实机首证（issue #382，GTX 1650 `10de:1f82`，TU117，驱动 610.88 Legacy）：loader 事务全绿，`TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16`，clean post-FLR，`POST-GOP` intact，系统内 `ssdiag` 读回 8 TPC / 16 SM；`exit_fw=true` 后 Windows 正常启动（该机默认 `bootmgfw.efi` 链载黑屏挂起为独立待查问题，`exit_fw` + `BootNext` 仅为本机绕行，不是上游强制配置）。
- **40 系（AD10x）默认 payload 切换为 FEAT_PLM + XVE_PLM + RECONFIG_PLM**：
  - `v67-ad102-four-plm.bin` 默认金标改为 `falcgen synth --family ad102 --gate ss` 产出的六写文法 payload：64,000 B，SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`（FNV-1a32 `0x88990799`）。三笔唯一写 `FEAT_PLM 0x823804`、`XVE_PLM 0x88ff4`、`RECONFIG_PLM 0x8200d8` 均写 `0xffffffff`；`--gate six` 以末项 `RECONFIG_PLM` 幂等补足六帧，completion marker `0x67b00001`。`WPRCFG/FBPA/WPR` 保持 stock，不再写入。
  - 单一默认 payload 同时服务 40 系 SS（FEAT_PLM）、OVR race（RECONFIG_PLM）与 XVE/ReBAR（XVE_PLM，含 Linux 4090 48G 省写预算路线）；旧双门实验载荷 `v67-ad102-feat-reconf-open.bin` 与空标记 `\tx-ada-feat-only.txt` 退役，loader 不再识别该标记，旧四写链 `44c36b2d…` 也不再通过 POST-BOOT 校验。旧 U 盘请用新版 `make-usbroot` / `assets` 重新生成。
  - loader POST-BOOT 改为回读要求 `FEAT_PLM=0xffffffff`、`XVE_PLM=0xffffffff`、`RECONFIG_PLM=0xffffffff` 且 `SEC2 mailbox0=0x67b00001`；`WPRCFG/FBPA/WPR` 仅日志打印。`assets generate-ad102` 与 `make-usbroot.ps1/.sh` 的 AD102 pin 同步更新；`falcgen --gate ss` 新金标与 `synth_ad102` 历史四写 golden 均在测试中钉死。
- **40 系 ReBAR 反序与路由护栏（Windows UEFI 一次完成）**：默认载荷在事务内才打开 `XVE_PLM`，所以 loader 对 40 系活动 ReBAR 臂改为**先解锁（payload/FLR）→ 同 claim 内 SBR → 解锁存活读回 → Stage B 放置 + XVE pair → GOP 重连 → POST-GOP 解锁复查 → 交棒**（与 16~30 系相反）；SBR 后若 `FEAT_PLM/SS0/SS1/Quadro/XVE_PLM/RECONFIG_PLM` 任一读回不符，打印 `POST-REBAR: CRITICAL` 并零写跳过 ReBAR。40 系 `rebar_route = cya_cfg` 在零写阶段拒绝（必须用 `xve_pair`）；`rebar = auto` 对 4090 48G（46068 MiB）选 `16/10`=64 GiB/64 GiB，实际放置需 `rebar_realloc = best-effort` 或 `rebar_place_at`，平台窗不足 64 GiB 时 Stage B 零写拒绝保持 32 GiB。详见 §2.5。
- **ssdiag 0.9.13：修正 TU11x 解锁判据**：
  - 16 系路线不写 `FEAT_OVR_SM_SPD`（SS0/SS1），也不开 `FEAT_PLM`；SS0/SS1 在 FLR 后保持出厂值（如 `0x64245144`/`0x5`）是预期，不能再用 FEAT SS 判 16 系。
  - TU11x 判定改为检查 fuse-shadow 读回（`EN_SW_OVERRIDE=1`、三条 Gen3 disable 影子=0、七个 `OPT_SM_SPEED_SELECT_*` 影子=0、`PRIV_SEC_EN=1`、`GSP_DEBUG_DIS=1`、`FUSE_WDATA=0`）+ XVE/XP Gen3 策略/能力（`XP3G_OVR0`/`PRIV_MISC_1`/`LNKCAP`/`LNKCAP2`）+ TPC 矩阵；FEAT SS 与 8 门状态在 TU11x 上只打印为 `[INFO]`；`CANARY` 改为“FEAT SS 非载体，出厂值正常”的文案。
  - 输出明确说明：`OPT_SM_SPEED_SELECT_*` 影子行不会镜像到 SS0/SS1，读回只证明影子状态/写入生效，**实际 SM 速率效果仍需基准实测**。
  - 补齐 Turing shifted fuse dump 的 `OPT_PCIE_BOOT_GEN23_DISABLE 0x02157c` / `OPT_PCIE_BOOT_GEN3_DISABLE 0x021580` 两行。
  - `tools/diag-unlock.py`（Linux 侧）同步同一套 TU11x 判据、输出与 CANARY 文案。
- **Quadro override 默认开启（rc6 门控反向，20/30/40 系）**：
  - 20 系 Turing（非 TU11x）与 30/40 系 Ampere/Ada 默认自动执行硬件 Quadro override，无需再写 `quadro = true` 或放 `\tx-quadro.txt`。Turing 写 `FEAT_OVR_QUADRO 0x409654 = 0x03900888` 并读回 `FECS_FEATURE_READOUT 0x409660`（掩码 `0x33f == 0x300`）；Ampere/Ada 写 `NV_FUSE_FEATURE_OVERRIDE_QUADRO 0x823808 = 0x03900888` 并读回 `FEAT_READOUT_0 0x823814`（同掩码），FLR 后验证 AON 存活；Turing 保持默认 no-FLR 交棒并在交棒前再次读回。
  - 显式关闭：`tx.ini` 写 `quadro = false`，或 U 盘根放 `\tx-no-quadro.txt`。旧 `\tx-quadro.txt` 保留为显式开启别名（与默认相同）；`quadro` 键与任一 marker 同设、或两个 marker 同在 = `INI-REFUSED`（拒绝引导、GPU 零写）。
  - 主开关熔丝非 0 时仍零写跳过（Ampere/Ada `0x8203f0`；Turing 移位 bank `0x213f0`，`0x8203f0` 在 TU10x 被 PLM 挡）。
  - **16 系（GTX 16 / CMP 30HX）不执行 Quadro override**：标准 TU11x 流程仍显式跳过并写日志。金标四门不开 `FEAT_PLM 0x409650`；`FEAT_OVR_QUADRO 0x409654` 是 FEAT 块寄存器而非 `0x21xxx` fuse shadow 行，当前没有已映射的 fuserow 等价物（移位 bank 的 `0x2138c` 是 `SECURE_FEAT_OVR_QUADRO_WR` 写安全别名，不是 override 数据）；且 Turing FEAT 不活过 TU11x 必需的 clean post-Gen3 FLR。`quadro = false` / `\tx-no-quadro.txt` 在 16 系上无额外效果。
- **main 自 rc5 以来的其他合入**：
  - Quadro override（**rc6 起默认开启**，见上条）：Turing `0x409654`、Ampere/Ada `0x823808`，ssdiag 默认转储补齐 Ampere/Ada FEAT tail 并解码原始 override 请求位。
  - `console = on|auto|off`：慢 GOP 自动静音（超时/中位检测，仅关屏显镜像，文件日志保留），修复慢 iGPU GOP 挂起类报告。
  - ReBAR：`cya_cfg` 激活路线（CFG selector 随 advertise 字段推导）、优先 DXE GCD 空闲 MMIO 上限回退 `_CRS`（新窗口判据，详见 §2.5）；`DLLLA` 位 13 与 32-bit LnkCap 修正。
  - ssdiag 0.9.1–0.9.13 合入：OVR race 多 GPC/全 RECONF 选择与 `--all-cards` 批处理、Hopper GH100 只读扫描、Blackwell GB20x die 表/密集槽位/TPC 矩阵修复、若干 Windows Legacy 触发与 driver 未加载时 `diag-unlock.py` 修复；文档与证据归档（issue #370 等）。

## 二、专题机理与边界

### 2.1 16 系：此前“不能”的本质，以及 resense 打开的新路径

- **以前“不能”的不是四写解锁本身**：TU116/TU117 的硬件一直可以像 30 系一样，用四写 payload 打开 `DEBUGCTRL_PLM 0x0210e0`、`FLOORSWEEP_PLM 0x0210dc`、`XVE_B_PLM 0x088ab4`、`XP3G_PLM0 0x08e1b0`（均 `0xffffffff`），且四扇 PLM 门保持 OPEN、没有 gate-close 写。解锁写本身能落地；**卡住的是“交棒”**：与 30 系同构，不做 clean FLR 时残留状态会被 Windows 驱动拒收（Code 43）；而早期 16 系路线依赖的 `FEAT_PLM` 和 `FEAT_OVR_SM_SPD`（SS0/SS1）都在 **不耐受 FLR** 的 FEAT 块里——一 FLR 就回锁/回出厂值。于是形成“四写能开、但不 FLR 进不了系统，FLR 又丢解锁”的表面死结。
- **新路径 = Row-0/1 fuse-shadow re-sense + clean post-Gen3 FLR**：下游 `cmp30hx-unlocker` 实机证明的做法是改走 **fuse-shadow 平面**而不是 FEAT 块：四门保持 OPEN → 宿主快照 960 个 fuse shadow（`0x021100..0x021ffc`）→ `DEBUGCTRL.SENSE_ZERO(bit5)` + `FUSE_CTRL=3` 触发 Row-0/1 重感应，清 `DISABLE_SW_OVERRIDE`（DSOV）锁存 → 写 `EN_SW_OVERRIDE=1` 允许改写影子 → 写 Gen3/TPC/`OPT_SM_SPEED_SELECT_*` 等目标影子 → 读回安全字段（`PRIV_SEC_EN=1`、`GSP_DEBUG_DIS=1`、SCP 非调试、`FUSE_WDATA=0`）→ **stock signature 复原后做 clean post-Gen3 FLR**。fuse-shadow 覆盖是易失 RAM 状态而非 OTP，FLR 不会从熔丝重新感应，因此覆盖在 FLR 后存活；FLR 又清掉 WPR2/FWSEC/Booter 残留，Windows 就以与 30 系相同的接受机制收下卡片。FLR 会清掉非熔丝的 XVE/XP policy/TLS latch 和 function 级 ReBAR advertise/select（不改变 fuse-shadow，也不改变 `flr_phase` 保存/恢复的 BAR 放置），所以 loader 在 FLR 后重新应用 Gen3 策略/TLS；组合路径再重写已验证的 ReBAR pair，但**不重新做 SBR**。所以 16 系标准流程不再写 FEAT SS、不再开 `FEAT_PLM`；`ssdiag` 的判据也改为 fuse-shadow/Gen3 策略/TPC。
- **证据与边界**：issue #382 的 GTX 1650 `10de:1f82`（TU117）完成 `TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16`、clean post-FLR、系统内 8 TPC / 16 SM 读回；`OPT_SM_SPEED_SELECT_*` 影子改写的实际 SM 速率尚未在本仓做基准量化，读回只证明影子/策略生效，不等于频率实测。所有状态易失，每次引导重放。

### 2.2 Quadro hardware-graphics override 是什么、机理

- **是什么**：消费级 GeForce 在 FEAT override 块里把三条图形路径的硬件能力字段钳为 Consumer：`SETUP_SMOOTHLINE`、`SETUP_POLYMODE`、`SETUP_TWOSIDED_LIGHT`，使 OpenGL `GL_LINE_SMOOTH`、`GL_LIGHT_MODEL_TWO_SIDE` 和 CAD 线框走慢路径。这里的“Quadro 解锁”**不是** PCI ID 伪装、也不加载 Quadro 驱动，而是用 `0x03900888` 把这三个字段覆盖为 `QUADRO`，并打开 `TFQ` 与 `SM_TTU` 覆盖位，恢复硬件快路径。
- **寄存器与读回**：20 系 Turing 在 FECS FEATURE 块：`FEAT_OVR_PLM 0x409650`（门）→ 写 `FEAT_OVR_QUADRO 0x409654 = 0x03900888`，读回 `FECS_FEATURE_READOUT 0x409660`（掩码 `0x33f == 0x300`，Turing bit6/7 保持）；主开关活副本在移位 bank `0x213f0`（`0x8203f0` 在 TU10x 被 PLM 挡）。30/40 系 Ampere/Ada 在 FEAT 块：`FEAT_OVR_PLM 0x823804` → 写 `NV_FUSE_FEATURE_OVERRIDE_QUADRO 0x823808 = 0x03900888`，验证 `FEAT_READOUT_0 0x823814`（同掩码），FLR 后复核 AON 存活；总开关 `0x8203f0` 非 0 时零写跳过。Turing FEAT 不耐受 FLR，保持默认 no-FLR 交棒并在交棒前再次读回。
- **rc6 行为**：20 系（非 TU11x）与 30/40 系**默认 ON**；`tx.ini` 的 `quadro = false` 或根目录 `\tx-no-quadro.txt` 关闭；旧 `\tx-quadro.txt` 保留为显式开启别名；键与 marker 同设或双 marker 冲突 → `INI-REFUSED` 零 GPU 写。16 系标准流程跳过：四门不开 `FEAT_PLM 0x409650`，`FEAT_OVR_QUADRO 0x409654` 是 FEAT 块寄存器而非 `0x21xxx` fuse-shadow 行、无已映射等价 fuserow（`0x2138c` 只是 `SECURE_FEAT_OVR_QUADRO_WR` 写安全别名），且 FEAT 不耐受 TU11x 必需的 clean post-Gen3 FLR。
- **实测**：理论上这些被消费级钳制的专业 OpenGL 路径约 **32×** 提升；实测随卡型/负载/驱动/功耗波动很大，总体约 **27–36×**。GA102 RTX 3080 Ti FE（`10de:2208`）读回 `0x823814: 0x233→0x300` 且跨 FLR 存活，OpenGL `GL_LINE_SMOOTH` 27.95×、`GL_LIGHT_MODEL_TWO_SIDE` 25.68×、组合 CAD 30.50×；Turing RTX 2070（TU106 `10de:1f07`）stock `0x409654=0x00100080`、`0x409660=0x000002f3`，写后 readout `0x000003c0`，OpenGL A/B 约 26–27× / 32–36×、CAD 约 32–36×；档案见 `docs/evidence/tu106-1f07/quadro-409654-20261229/`。收益是特定图形路径的硬件加速，不是通用算力提升。

### 2.3 40 系 OVR（RECONF 读出覆盖）解锁与机理

- **硬件公式**：TPC 的有效状态为 `STATUS_OPT_TPC_GPC = OPT_TPC_GPC_DISABLE | (OPT_TPC_GPC_RECONFIG & ~GPC_OVR) | CTRL_OPT_TPC_GPC`。40 系消费卡常见的良率切割是 **plain `[REC]` cut**：`OPT=0`、`RECONF=1`、`CTRL=0`、`OVR=0`、`DEFECTIVE=0`、`DISABLE_CP=0`。在 `RECONFIG_PLM 0x8200d8` 打开后，把 per-GPC 的 `GPC_OVR`（`0x820a40 + 4*g`）写为 `RECONF` 即可在公式中屏蔽该 cut；`[OPT]`、`[DEF]`、`CTRL` 和整 GPC 禁用不能被 OVR 恢复。
- **为什么需要 race**：不能在交棒前直接把 OVR 置 1——已签名 SEC2 AHESASC 在驱动初始化阶段按 stock 拓扑校验，早期直接 `OVR=1` 交棒导致 `SEC2_MBOX0=0x9F`、GSP init `0xFFFF`、Windows Code 43。所以只在驱动启用窗口做三阶段 sandwich（`ssdiag --ovr-race`；Linux `diag-unlock.py --ovr-race`）：① 在 `OVR=0` 的交棒状态先做只读预检/禁用设备，Phase 1 arm `OVR=RECONF` 并读回 `OVR` 与扩展后的 `STATUS`；② 触发 `pnputil /enable-device`（Linux `modprobe`）开始驱动绑定，Phase 2 在 WPR 时序点把 `OVR` 降回 0，让签名 SEC2/AHESASC 看到 stock 拓扑；③ Phase 3 在 WPR1 lock 后 1 ms 恢复 `OVR=RECONF`，让随后 `OBJGRMGR/OBJGR` 加载 FECS/GPCCS 时看到扩展拓扑；最后重新读回 `OVR` 与 `STATUS`。Windows Legacy 默认 `--sync-wpr`：`WPR_ALLOW_WRITE 0x1fa818` 锚点、`T_gsp + 90 ms` drop、WPR1 lock（`0x80`）+1 ms restore；Linux 默认 `T_gsp + 335 ms`、`WPR_ALLOW_READ+WRITE 0x1fa814` 对；`--drop-ms` 可调。
- **资产与命令**：默认 Ada 载荷即 rc6 zip 内 `make-usbroot -Family ad102`（或全族）由 `assets generate-ad102` 本地再生的 `v67-ad102-four-plm.bin`：64,000 B，SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`，六写文法打开 FEAT_PLM + XVE_PLM + RECONFIG_PLM（`0xffffffff`），payload 只开 `RECONFIG_PLM` 而不写 per-GPC `GPC_OVR`，交棒时 OVR=0。旧 `v67-ad102-feat-reconf-open.bin` + `\tx-ada-feat-only.txt` 路线退役；手工再生用 `falcgen synth --family ad102 --gate ss`（等价三写 `--gate six --writes 0x823804=0xffffffff,0x88ff4=0xffffffff,0x8200d8=0xffffffff`，SHA-256 相同）。Windows 管理员运行 `ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select <id>`（可显式 `--gpc N --ovr-mask 0x1`；多卡 `--all-cards` 顺序批处理，逐卡只读预检/复验，首个失败即停）。不带显式选择时自动选所有存在 plain stock RECONF 的活动 GPC；`--ovr-mask` 若覆盖 `OPT`/`DEF`/`CP`/整 GPC 禁用会被拒绝。`RESULT=RACE-OK` 仅证明时序/写入读回，驱动接受与 CUDA SM 数必须另行确认。
- **现场与风险**：AD107 RTX 4050 Laptop `28e1`：10→12 TPC / 20→24 SM（2560→3072 CUDA，+20%，两处 plain cut）；AD103 RTX 4080 `2704`：76→80 SM（两 cut）；AD102 RTX 4090 `2684`：128→130 SM（`GPC1.TPC0`，10 分钟 per-SM checker 130/130 SM 无错）；AD102 4070 Ti Super `2689`：高 GPC8 槽位验证，66→68 SM；AD104 RTX 4070 `2786`（Linux）：46→48 SM；AD103 RTX 5000 Ada Laptop `2730`：76→78 SM（前两次约 3 分钟内崩溃，第三次 67 分钟无驱动错误；未做长期压力/S3/S4）。报告质量不一：多数缺 post-OVR ssdiag dump、性能 A/B 与长稳；4090 报告 driver restart 后 Start/Search 空白，需重启 `SearchHost.exe`/`StartMenuExperienceHost.exe`。OVR 易失、每引导重放；失败/冻结必须完全断电，同会话不重试。Ada `tpc_unlock=all-off` 仍不支持，SS + OVR 是支持路线。

### 2.4 ACPI 混合模式 L2 `guard` 补丁（易失、内存内）

- **问题**：混合模式笔记本的 dGPU 解锁会被 ACPI 的 D3cold/GC6 断轨方法（如 `PowerResource._OFF`、厂商 `PXP_._OFF`/`POFF`/`GC6I`）在 Windows 供电管理时清掉；需要在不写固件/NVRAM 的前提下封住 ambient 断轨路径，同时保留用户显式热切换/弹出（`_EJ*`）。
- **机制（L2 `guard`）**：EFI 阶段在内存中把需要改写的表复制到 `ACPI_RECLAIM`，做**等长** AML 编辑，同长重指向 XSDT 条目并读回，失败逆序回滚；全程易失、每引导重放。公开靶方法体改为 `Return(0)+NoOp`，拦住 ambient / ACPI 核心隐式 D3、`_PRx` 和驱动 GC6 入口；`_PR0.._PR3`、`_ON`、`_STA` 保持原厂字节不动（修复旧 L1.5 清 `_PRx` 导致 PowerResource 引用计数归零、GPU 掉总线 `CM_PROB_PHANTOM`，#331）。对 GPU 强锚 `_EJ*` 显式 eject 闭包，把到达靶路径上的非根方法（靶与共享中间方法）逐字节复制为同 scope 私有 helper `G000...`（原方法体不改，只把内部调用改指 helper），只把显式根调用点的末段 NameSeg 改到私有副本；ambient 调用者仍落到公开 no-op。需要 helper 时复制 XSDT 最后一张有效 SSDT，追加 helper AML，更新长度/校验和并同长改 XSDT 条目（Y9000K 金标：3 公开靶 / 3 helper / 4 内部重定向 / 954 B helper AML）。
- **配置与边界**：`tx.ini` 用 `acpi_patch = all`（或 `d3`/`gc6` 消融）+ `acpi_patch_method = guard`（旧 `arm_seg+pr3` 兼容映射到 guard）；默认 `acpi_patch_method = full_nop` 保持不变，L1 `arm_seg` 仍可用。强 `_ADR` 锚 only；无 XSDT/SSDT、目标本身为 `_EJ*` 根、解析/名称碰撞/超 cap 等 fail-closed 零写。**边界**：只覆盖静态可规划的 AML 方法路径，不覆盖非标 EC/SMI/WMI 直接断轨、`_DSD` reset 路径或共享状态副作用；Y9000K 19 表金标与 host/sim 已覆盖，`ACPI_RECLAIM` 副本 + XSDT 重指向的正向真机/OVMF 注入仍需现场验证（早期 `full_nop` 在 G614JV 有 S4 保留实机证据；guard L2 的实际接受度以回传日志为准），不能当作已对所有机型证明的通用修复。

### 2.5 ReBAR 双激活路径：`xve_pair` 与 `cya_cfg`

- **公共 Stage A / Stage B**：Stage A 是只读平台预检（父桥 64-bit prefetch 窗口、占用、ACPI `_CRS` 求值，`ssdiag PLATFORM-*`），不写寄存器。Stage B 是带事务回滚的 BAR1 重放置：`rebar_realloc = shift-only` 只做 InPlace/Move、零桥写；`best-effort` 依次尝试 InPlace → Move → Expand，必要时改写父桥 prefetch 窗口、重定位同卡 sibling BAR，disable-first 写序、逐项读回、失败回滚。`rebar = auto` 按可用显存选最小覆盖的 2 的幂档（8G→`13/7`、12G→`14/8`、20G→`15/9`；**48 GiB 改装 4090 的 46068 MiB usable FB → `16/10` = 64 GiB/64 GiB**），扩窗仍需显式 `rebar_realloc = best-effort`；`rebar_place_at` 可手工钉 ceiling，并由 `_CRS` 校验。
- **DXE GCD 空闲 MMIO 窗口判据（新增，High confidence 优先 ceiling）**：Stage B 在 `best-effort` / `rebar_place_at` 规划时，通过 PI `EFI_DXE_SERVICES.GetMemorySpaceDescriptor()` **只读**查询池基址所在的未分配 MMIO GCD descriptor（不调用 `AddMemorySpace` / `AllocateMemorySpace` / `SetMemorySpaceAttributes`，不改变固件资源、不产生跨 OS 保留）：有校验通过的 evaluated `_CRS` 池时，取池基址所在 free descriptor 与 `_CRS` 池求交；有 `rebar_place_at` pin 时，取 pin 与 pin 基址所在 free descriptor 求交；无 `_CRS` 时，EFI host pool 基址上的 free MMIO descriptor 可作为 High 候选。结果作为优先 High-confidence ceiling，日志为 `REBAR-PLACE: GCD free MMIO ... (confidence High, source ...)`。**GCD 是优先判据而非硬边界**：若 GCD 目标放不下 demand 或计划窗口，Stage B 回退到已验证的 `_CRS`/legacy ceiling 重新规划/检查（日志 `falling back to validated _CRS/legacy ceiling ...`），只有 GCD 与 CRS/legacy 回退都放不下才零写拒绝；InPlace 不要求 GCD free（现窗口已在解码中）。实测 Z170-A `_CRS` 池 64 GiB、GCD free descriptor `0x2000000000+0xfe0000000`（63.5 GiB）；`_CRS` 上界 192 GiB 而 GCD 只到 191.5 GiB，不能据其末 512 MiB 否定 `_CRS` 已放下的历史配置。GCD free-mmio 仍不是 ACPI 路由证明，最终判据仍是配置读回、BAR0 witness 与 Windows 枚举。
- **两条激活寄存器路径（`rebar_route`）**：
  - `xve_pair`（默认）：XVE 页 pair。`0x88610` advertise 字段 `(old & ~0xf80) | 0x800 | (adv_field << 7)`，`0x88bc0` select `(old & ~0x1f00) | (size_idx << 8)`；写前先查 `0x88bbc` 支持掩码的 `bit(size_idx+4)`，写后逐项读回，失败恢复。PciIo extended config >0x100 在固件上返回 UNSUPPORTED，所以走 MMIO 镜像。
  - `cya_cfg`（旧名保留；本质是 CFG 路线）：读 `CYA 0x88724` 仅记录（1f07 实测主机写 0x30 读回仍 0x08，主机写无效，不写 CYA）；写 `CFG 0x88dcc = (stock & ~0xf) | 0x80000000 | selector`，selector 从右侧 advertise 推导 = advertise（top size_idx = advertise + 6，4-bit 域 1..15；`advertise=0` 不写 CFG），写后读回；再查 `CAP 0x88bbc` 支持掩码；最后写 `CTL 0x88bc0` select `size_idx` 并读回（`select=0` 不写 CTL）；失败按 CTL→CFG 逆序恢复，恢复验证失败停机不链载。1f07（Turing）实测 `13/7`（8 GiB）与 `14/8`（16 GiB）整链成功。`\tx-rebar-ecam.txt` 保留为旧 ECAM-direct pair。**40 系（AD10x）例外**：默认六写载荷只打开 FEAT_PLM+XVE_PLM+RECONFIG_PLM、不写 CYA/CFG，且 Ada 上主机写 CYA/CFG 实测被硬件忽略（gpu-unlock-bar1 八卡证据：只有 SEC2 直写 CYA/CFG 有效）。因此 `rebar_route = cya_cfg` 在 40 系上由 loader 在**任何 claim/SBR/pair 写之前**拒绝（`REBAR: REFUSED before write ... use rebar_route = xve_pair`；若 `rebar_then_tx` 开启仍只执行解锁事务，ReBAR 零写；若 rebar-only 则直接交棒）；40 系必须使用 `xve_pair`（默认）。
- **Linux 4090 48G 大 BAR1 的省写预算路线（issue #370 评论 8174848724 实证 + 理论路线）**：在 4090 48GB（AD102 `2684`）上扩大 BAR1 能力不需要在启动载荷里消耗 CYA `0x88724` / CFG `0x88dcc` 两笔写。EFI 阶段只需打开 `XVE_PLM 0x88ff4 = 0xffffffff`（rc6 默认 Ada 六写金标已包含 FEAT_PLM+XVE_PLM+RECONFIG_PLM 三开，直接使用 `make-usbroot -Family ad102` 生成的默认 `v67-ad102-four-plm.bin` 即可，不必再定制隔离载荷；历史最小写集对照：`falcgen synth --family ad102 --gate six --writes 0x1fa7cc=0xfffff0ff,0x1fa7c4=0xffffffff,0x823804=0xffffffff,0x88ff4=0xffffffff --out v67-ad102-six-xve-plm.bin`，SHA-256 `3943583d59e3d1286088fde6ac8aeb9d7f0f9ca677ea56db90e0e09a3f5a497a`，`fnv1a32=0x6cf85804`）。v2.2.1 loader 实测 `XVE_PLM` 打开并跨 FLR/驱动 init 存活，系统内 `CYA=0x28`、`CFG=0x80000009` 保持 stock。随后在 Linux 驱动 unload（unbind）状态下直接写 XVE pair：`0x88610` advertise-only 由 `0x00001001` 写为 `0x00001d01`（field 10 → top `size_idx=16` = 64 GiB），读回使 BAR0 mirror `0x88bbc` 与 PCI config ReBAR CAP `0xbbc` 同步从 `0x000ffc00` 变为 `0x001ffc00`，`0x88bc0` CTL 保持 `0x00000f01`；恢复 `0x88610=0x00001001` 后 CAP 回退，重载驱动无 Xid/PCIe 错误、`mma.sync` ratio 1.006（UNLOCKED）。相比 aajax / gpu-unlock-bar1 的 SEC2 路线（CYA + CFG + XVE PLM + FEAT PLM），省下 CYA/CFG 两笔写预算。**Linux 路线**：UEFI 阶段只需默认载荷打开 `XVE_PLM` 并完成解锁（不配 `rebar` 或用 `rebar = 0/0` 跳过 UEFI ReBAR 臂）就交棒；Linux 启动后在驱动 unbind 状态写 XVE pair 并在系统内完成 BAR/桥窗资源重排（内核资源树/主机解码池必须提供 64 GiB 对齐窗口）。**边界**：issue #370 的 B760-I 根端口 prefetch 窗口只有 32 GiB（`0x4000000000..0x4801ffffff`），因此该机只证明了 host 可写 `0x88610` 并翻转 64 GiB capability；`0x88bc0` 实际选择 `size_idx=16` 与 64 GiB BAR1 放置需要 >=64 GiB 的主机窗口/重排。rc6 loader 的 `rebar_route = xve_pair` 是对应的 pair 寄存器路径；OS 内 unbind/写 pair/rebind 及资源重排需宿主脚本。
- **组合顺序（`rebar_then_tx`）——16~30 系与 40 系相反**：
  - **16~30 系（TU10x / TU11x / GA10x）**：先执行 ReBAR 臂：detach+claim → **内建 SBR**（此时尚未做任何解锁写，SBR 不会丢掉解锁）→ 可选 Stage B 放置 → XVE/CFG pair 写入并读回 → 释放 claim。随后 TX 事务用新 claim 进入（TX 内部**不再做 SBR**，避免第二次 SBR 把已写 pair 冲掉）→ booter/四门 → stock signature 复原 → fuse-shadow 宿主阶段 → **clean post-Gen3 FLR**。TU11x 在 post-Gen3 FLR 后重放已验证 pair；TU10x 无 FLR，pair 原样存活；GA10x 按既有 TX 尾部行为处理。
  - **40 系（AD10x）**：XVE 页被 `XVE_PLM` 锁住，而默认载荷只在 V67 事务内才打开 `XVE_PLM`；因此 Windows 需要在 UEFI 一次完成 ReBAR（`pci.sys` 不做热重排）时必须**反序**：**解锁事务先完成 payload（FEAT_PLM/XVE_PLM/RECONFIG_PLM）+ selectors/Quadro + post-FLR；随后在同一事务仍持有的 exclusive claim / GOP-off 窗口内执行 SBR → 读回解锁存活（FEAT_PLM/SS0/SS1/FEAT_QUADRO/XVE_PLM/RECONFIG_PLM）→ Stage B 放置（搬 BAR1/扩父桥窗/迁 sibling）→ XVE pair（0x88610 advertise + 0x88bc0 select）写读回 → 再次读回解锁 → TX 尾部 native-GOP 重连 → `POST-GOP` 再检查 FEAT/SS 与 XVE_PLM/RECONFIG_PLM → 清 BME/交棒**。Stage B 内部保持“先放置、后 pair”的安全次序：写新尺寸选择前 BAR1 已对齐并落在父窗内，避免 #335 越窗瞬态硬死；pair 之后不重跑 payload、不再次 SBR。若 `rebar_then_tx = false` / `\tx-rebar-only.txt`，40 系在解锁前无法写 XVE pair，loader 会零写拒绝并直接交棒。
  - **SBR 与 40 系解锁**：AON 岛（FEAT_PLM/SS0/SS1/Quadro）与 PLM 门（XVE_PLM/RECONFIG_PLM）在 FLR/SBR 类复位下保持；SBR 清掉的是 reset-domain（PBUS scratch/canary、XVE 页 pair 数据），所以 pair 必须在 SBR 之后写、canary 在 ReBAR 阶段之后由 TX 尾部重新武装。现有证据：GA102 运行时驱动发起 FLR 与 SBR（`reset_method=bus`）+ GSP 重初始化后 FEAT/SS0/SS1 原样（`docs/evidence/ga102-2204-oc-reset-recovery/`）；VFIO 复位报告 `CANARY: cleared + SS live`（AON 岛存活、FLR/SBR 类而非断电）；Ada 多卡 `POST-FLR: verified (selectors survive AON)`；issue #370 `XVE_PLM` 跨 FLR/驱动 init 存活。**诚实边界**：Ada 上“解锁后 SBR”的直接现场读回尚待归档；loader 已把 SBR 后全部解锁值/门值作为硬门控——任一不符即打印 `POST-REBAR: CRITICAL ... (aon_ok=... gates_ok=...)` 并跳过 Stage B/pair（零 ReBAR 写）返回错误走规范失败 unwind，绝不带半截状态写 pair。
- **组合与边界**：`rebar_then_tx` 在同一 boot 完成 ReBAR + 解锁（40 系为解锁后 ReBAR；16~30 系为 ReBAR 后解锁/FLR 重放）。**S3 不兼容两条路线**：S3 恢复不经过 loader，XVE/CFG 选择回 stock 256 MiB 而 Windows PnP 仍记着大 BAR1，实测 `0x116`/`0x133`；S4 恢复会重跑 loader，可用。所有 ReBAR 状态易失、每引导重放；多级桥链目前仅 host/sim 覆盖；Windows 枚举结果与 BAR 几何才是最终判据。**4090 48G 64 GiB BAR1 配方**：`rebar = auto` + `rebar_realloc = best-effort`（或按实测 host 池写 `rebar_place_at = <base>/64GB`）+ 默认 `rebar_route = xve_pair`（等价显式 `rebar = 16/10`）。`rebar = auto` 本身只选 `16/10`，不会自动获得桥窗写权限；Stage B 以 demand = max(select, advertise-top) = 64 GiB 规划。父桥窗/平台解码池放不下 64 GiB 时（如 issue #370 的 32 GiB 窗）Stage B 在写 pair 前零写拒绝，交棒维持 32 GiB（平台资源不足，不是 GPU 能力缺失）。

### 2.6 30 系（GA10x）为什么目前还不行

- **20 系的 resense 路径在 30 系被 DSOV 封死**：本仓归档的 GA10x 只读样本（GA106/GA102/GA104）中 `SECURE_FUSE_RESENSE_DISABLE (0x821058)` 均读 `1`；该位正是 AD107 上实测阻止 Row-0/1 重感应的同一道门（`CMD_SENSE_CTRL` 成为完整 no-op、`DSOV 0x820084` 保持 1、OPT 影子写被丢）。30 系尚未完成 `CMD_SENSE_CTRL` / heavy-secure 清 0 的实机探针，但现有证据指向同一机制，不能假定把 20 系 Row-0/1 re-sense 直接搬到 30 系。
- **40 系的 RECONF/OVR 路线在 30 系缺少可砍的“RECONF 类阉割”**：OVR 只能取消 `OPT_TPC_GPC_RECONFIG & ~GPC_OVR` 项；归档的 GA10x 消费卡样本里 `RECONF=0`，实际禁用落在 `OPT`/`DEF` 平面（公式由 `OPT_TPC_GPC_DISABLE` 主导），写 `GPC_OVR` 不改变 `STATUS_OPT_TPC_GPC` 的有效值。`ssdiag --ovr-race` 在 GA10x 上因此只是显式探针：必须显式 `--gpc N --ovr-mask M`，默认/全自动选择会被拒绝；预期输出 `GA10X-OVR-PROBE NO-STATUS-EFFECT ... RESULT=PROBE-OK`，仅证明读写/时序，不是回收。
- **当前 GA102 实验臂的状态**：loader 为 GA102 开放了显式 `tpc_unlock`/`tpc_lock`（自动模式与 `gpc_unlock` 仍拒绝），配合六写 `v67-ga102-four-plm.bin` 开 FEAT/RECONFIG/`0x8200d0`/`0x8200e0` 并探测 heavy-secure 清 `0x821058=0` 与直写 `0x820760=0`；若 `0x821058` 仍非 0 返回 `ResenseBlocked`（零 sense、零目标写），若 sense 后 `DSOV 0x820084` 仍非 0 返回 `ResenseNoEffect`，均不伪装成功。该实验链仍需实机读数；在拿到实机证据前，30 系仍不能宣称 TPC/SM 回收可用，SS / Quadro / ReBAR 路径不受影响。

## 三、16 系（TU116/TU117）TPC 解锁矩阵

> 范围：只评估 `tpc_unlock` / `tpc_lock` 可回收的 TPC；满 die 不代表没有 SS 速率锁。TU116 = 3 GPC × 4 TPC = **12 TPC / 24 SM**；TU117 = 2 GPC × 4 TPC = **8 TPC / 16 SM**；1 TPC = 2 SM。`tpc_unlock = all-off` 只清活动 GPC 内 `DEFECTIVE=0 && DISABLE_CP=0` 的健康 `[OFF]`，保留 `[DEF]`，跳过整 GPC 禁用行；`all-off-def` 仅风险诊断。逐卡先读 `STATUS_OPT_TPC_GPC` / `OPT_TPC_GPCx_DISABLE` / `DEFECTIVE` / `DISABLE_CP` / `STATUS_OPT_GPC`。完整规则、设备 ID 与证据见 `docs/turing-tpc-unlock-matrix.md`。

| 类别 | 型号（device ID） | Die | SM（标称 / 满 die） | 缺失 TPC | 结论 |
| --- | --- | --- | --- | --- | --- |
| 移动端工作站 | Quadro T2000 Mobile / Max-Q、Quadro T1200 Laptop、Quadro T550 Laptop、GeForce MX550、GTX 1650 Mobile / Max-Q、GTX 1650 Ti Mobile（TU117 版） | TU117 | 16 / 16 | 0 | 满 die（1024 CUDA = 16 SM），无 TPC 可解 |
| 移动端工作站 | Quadro T1000 Mobile / Max-Q | TU117 | 12 / 16 | 2 TPC（4 SM） | 768 CUDA = 12 SM；2 个 TPC 缺口，按 OFF/DEF 逐卡（注意不是桌面 NVIDIA T1000 的 14 SM） |
| 移动端工作站 | Quadro T600 Mobile / T600 Laptop、Quadro T500 Mobile / NVIDIA T500、GeForce MX450 | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口，若 `DEF=CP=0` 则 `all-off` 可回收（14→16 SM），逐卡读回 |
| 移动端 GTX 16 | GTX 1660 Ti Mobile / Max-Q | TU116 | 24 / 24 | 0 | 满 die，无 TPC 可解 |
| 移动端 GTX 16 | GTX 1660 Laptop | TU116 | 22 / 24 | 1 TPC（2 SM） | 1 TPC 缺口；标准 TU11x 流程可用，先读回 OFF/DEF |
| 移动端 GTX 16 | GTX 1650 Ti Mobile（TU116 版，`2192`） | TU116 | 16 / 24 | 4 TPC（8 SM） | 4 TPC 缺口；标准 TU11x 流程可用，逐卡读回 OFF/DEF |
| GTX 16 桌面 | GTX 1660 Ti（`2182`） | TU116 | 24 / 24 | 0 | 满 die，无 TPC 可解 |
| GTX 16 桌面 | GTX 1660（`2184`）/ GTX 1660 Super（`21c4`） | TU116 | 22 / 24 | 1 TPC（2 SM） | 1 TPC 缺口；1660 Super `21c4` 冷读已见 GPC0 OFF 候选；标准 TU11x 流程可用，逐卡读回 OFF/DEF |
| GTX 16 桌面 | GTX 1650 Super（`2187`） | TU116 | 20 / 24 | 2 TPC（4 SM） | 2 TPC 缺口；2026-12-28 D#358 报告：`GPC0.TPC3` + `GPC2.TPC3` 均为 `[DEF]`（`OPT=DEFECTIVE=DISABLE_CP=0x08`、`CTRL=0`），0 个健康 OFF，`all-off` 无收益；逐卡读回 |
| GTX 16 桌面 | GTX 1650（TU116 版，`2188`） | TU116 | 14 / 24 | 5 TPC（10 SM） | 5 TPC 缺口（896 CUDA）；标准 TU11x 流程可用，逐卡读回 OFF/DEF |
| GTX 16 桌面 | GTX 1650（TU117 版，`1f82`） | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口；**#382 实机 `all-off` 14→16 SM 成功**（clean post-FLR，系统内 8 TPC / 16 SM） |
| GTX 16 桌面 | GTX 1630（`1f83`） | TU117 | 8 / 16 | 4 TPC（8 SM） | 512 CUDA = 8 SM；4 个缺口，低端切割，逐卡读回 |
| 桌面低功耗工作站 | NVIDIA T1000 / T1000 8GB（`1fb0/1ff0`） | TU117 | 14 / 16 | 1 TPC（2 SM） | 896 CUDA = 14 SM；单 TPC 缺口，若 `DEF=CP=0` 可 `all-off` 回收 |
| 桌面低功耗工作站 | NVIDIA T600（`1fb1`） | TU117 | 10 / 16 | 3 TPC（6 SM） | 640 CUDA = 10 SM；3 TPC 缺口，逐卡读回 |
| 桌面低功耗工作站 | NVIDIA T400 / T400 4GB / T400E（`1fb2/1ff2`） | TU117 | 6 / 16 | 5 TPC（10 SM） | 384 CUDA = 6 SM；低端切割，DEF/整 GPC 概率高，逐卡读回，不保证可补满 |
| CMP 矿卡 | CMP 30HX（`2189`） | TU116 | 22 / 24 | 1 TPC（2 SM） | 按 1408 CUDA = 22 SM 折算；标准 TU11x 流程覆盖（含身份门）；Gen3 解锁另属独立项目，实机待回传 |

注：TU11x 的 TPC/Gen3/SS 标准流程以 clean post-Gen3 FLR 作为接受机制（见 §2.1）；表中“可回收”指硬件 OFF/DEF 健康度，最终是否在 Windows 内看到新增 SM 仍以 `ssdiag` 后态和 CUDA/驱动报告为准。

## 四、验证与构建产物

- **主机测试**：`cargo xt --offline` → **643 passed / 0 failed / 1 ignored**（含 Quadro 默认开启/显式关闭回归、40 系新三开门默认链行为测试、4090 48G auto 档位与 40 系路由/顺序护栏）。
- **EFI 构建**：`cargo efi --locked` 与 `cargo efi-tx --locked` 均零 warning；`check_efi.py` 返回 2（read-only，`VERDICT: read-only build`）与 0（TX，`VERDICT: TX build (gated artifact)`）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）。
- **ssdiag 回归**：`cargo test --manifest-path tools/ssdiag/Cargo.toml --locked` → **162 passed / 0 failed**；`cargo build --release --manifest-path tools/ssdiag/Cargo.toml --locked` 成功。
- **Python 回归**：`python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **191 passed**（含新增 TU11x 判据回归）。
- **资产工具**：Windows（`cargo build --release -p assets --locked`）与 Linux（WSL `--target x86_64-unknown-linux-gnu`）均重建；`generate-tu11x` 生成 64,000 B 文件并自校验 SHA-256 `56e5addb…`；`generate-ad102` 生成 64,000 B 新默认金标并自校验 SHA-256 `4964b490…`。
- **制盘脚本**：`bash -n release/make-usbroot.sh` 通过；PowerShell AST 解析 `PS_OK`。

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc6` | TX 门控事务版（1,947,648 B；Quadro 默认开启；40 系三开门金标 + 解锁后反序 ReBAR） | `2fae1de296e2893abf3449875ff8a752cf6bb6e105afe693b906d12f354a67af` |
| `BOOTX64.EFI.readonly.2.3.0-rc6` | 只读负控版（647,680 B） | `2b8fdb0121e7688f901557c2b30157d9dd72f8b3cdb986195faae1ef755fa671` |
| `nv-uefi-unlocker-v2.3.0-rc6.zip` | 全家桶（8 成员；`EFI/BOOT/BOOTX64.EFI` 为上述 TX 版；1,697,199 B） | `d5791793de5dd36eee5cfc8e539c4330c2cea7a3aad8136addcc870b05dabb7c` |
| `ssdiag-x86_64-windows-0.9.13.exe` | 系统内诊断（933,376 B；TU11x 新判据） | `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea` |
| `diag-unlock.py` | Linux 系统内诊断脚本（409,612 B；同步 TU11x 新判据、`python3 diag-unlock.py`） | `ede1fdc72203aeff2c0f8fde02df686f4df6310f6aa11ec44f380b928eed2b27` |
| `SHA256SUMS.2.3.0-rc6` | 上述五项资产的校验和（463 B） | `5501d4fb5bc0d65ac46e14d03b5ab8d6b2460003068d8a526f49ebe9ae3d011f` |

zip 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全部通过。

## 五、使用方式与边界

- **16 系用户**：使用 rc6 zip 中的 `make-usbroot.ps1` / `make-usbroot.sh`，默认 `-Family all` 已包含 `tu11x`（或显式 `-Family 16`）。载荷由 `assets` 本地生成或从钉版驱动资产抽取；`v67-tu11x-four-plm.bin` 的 SHA-256 必须为 `56e5addb…`。Secure Boot 开启时需重新签名 EFI。`tpc_unlock = all-off` 为可选，按逐卡 TPC 矩阵决定收益；`rebar = auto` / `rebar_then_tx` 可用，FLR 后会重新应用已验证的 ReBAR pair。
- **20/30/40 系 Quadro 默认行为**：默认自动写 Quadro override（`0x409654` / `0x823808`），无需 `quadro` 键或 `\tx-quadro.txt`；如不希望启用，在 `tx.ini` 写 `quadro = false` 或放 `\tx-no-quadro.txt`。16 系标准流程不包含 Quadro（见上）。
- **40 系 OVR 用户**：默认 `make-usbroot -Family ad102` 生成的 `v67-ad102-four-plm.bin`（SHA-256 `4964b490…`）已同时打开 FEAT_PLM / XVE_PLM / RECONFIG_PLM，直接引导后运行 `ssdiag --ovr-race --sync-wpr --select <id>` 回收 plain RECONF cut；不再需要 `v67-ad102-feat-reconf-open.bin` 或 `\tx-ada-feat-only.txt`，旧盘请重制。每次引导都要重放，失败后完全断电、同会话不重试。
- **40 系 ReBAR 用户（Windows 一次完成）**：必须使用默认 `rebar_route = xve_pair`（不要写 `cya_cfg`，40 系会在零写阶段拒绝）；活动 ReBAR 臂默认 `rebar_then_tx = on`，loader 自动采用解锁优先的反序（payload + FLR → SBR → 解锁存活读回 → Stage B/新 BAR pair → GOP 重连 → POST-GOP 解锁检查 → 交棒），期间无需手动 marker。**4090 48G 要拿 64 GiB BAR1** 的配方是：
  ```ini
  i_know_what_i_am_doing = 5
  rebar = auto
  rebar_realloc = best-effort
  ```
  `auto` 从 `FB_SIZE_MIB=46068 MiB` 选 `16/10`（64 GiB/64 GiB）；若本机 `_CRS`/EFI 读不到可靠高位池，再用 `ssdiag` 的 `PLATFORM-*` 实测值写 `rebar_place_at = <base>/64GB`。父桥窗/主机解码池不足 64 GiB（例如 issue #370 的 32 GiB 窗口）时 Stage B 零写拒绝、BAR1 保持 32 GiB；不要用 `rebar_force` 绕过。**40 系 Linux 路线**：省略 `rebar`（或 `rebar = 0/0`）让 UEFI 默认载荷只开 `XVE_PLM` 并解锁交棒，Linux 内 unbind 后写 XVE pair 并重排大 BAR 资源。
- **混合模式 ACPI 用户**：在 `tx.ini` 用 `acpi_patch = all` 搭配 `acpi_patch_method = guard`（默认仍为 `full_nop`）；先用 `acpi_patch = scan` 或 `ssdiag` 确认强 `_ADR` 锚和靶命中，再开启补丁。该路径易失、每引导重放，且仍需按机型回传日志验证。
- **ReBAR 路线选择**：16~30 系可选 `rebar_route = xve_pair`（默认）或 `cya_cfg`；**40 系只支持 `xve_pair`**，`cya_cfg` 在零写阶段拒绝（默认载荷不写 CYA/CFG，Ada 主机 CYA/CFG 写被忽略）。扩父桥窗口仍需 `rebar_realloc = best-effort`（`rebar = auto` 只选档，不自动获得桥窗写权限）；S3 恢复不兼容，建议使用 S4 或跳过 ReBAR。Linux 4090 48G 大 BAR1 可走省预算路线：默认 Ada payload 已打开 `XVE_PLM 0x88ff4`（不写 CYA/CFG），UEFI 只解锁交棒、系统内 unbind 后写 XVE pair 并在 Linux 内重排资源（见 §2.5；issue #370 实测已证 64 GiB capability 翻转，该机 32 GiB 窗口故未做实际 64 GiB 放置）。
- **30 系用户**：目前可用的仍是 SS / Quadro / ReBAR；TPC/SM 回收的 GA102 实验臂需实机读数，`--ovr-race` 仅作为显式探针，不要当作解锁功能。
- **系统内验证**：Windows 使用 `ssdiag-x86_64-windows-0.9.13.exe`，Linux 使用 release 附件 `diag-unlock.py`（`python3 diag-unlock.py`，只读需 root）；TU11x 应看到 `[PASS] TU11x fuse-shadow:`、`[PASS] TU11x Gen3 policy:` 与 TPC 矩阵；`VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; ...)`。若 TPC 未启用但 fuse-shadow 状态正常，整体 verdict 仍成立；`VERDICT` 不再要求 FEAT SS0/SS1 或 8 门全开。
- **已知限制**：
  - issue #382 机器上默认 `bootmgfw.efi` 链载在 `CHAIN-BOUNDARY: StartImage enter` 后黑屏挂起，使用 `exit_fw = true` 交回固件可正常进 Windows；`exit_fw` 需要 persistent `BootOrder` 中 Windows Boot Manager 在 loader 前，`BootNext` 自动重放属于本机定制。该链载问题另行排查。
  - `OPT_SM_SPEED_SELECT_*` 影子行改写的实际 SM 速率提升尚未在本仓做基准量化；ssdiag 只验证影子/策略状态，不替代频率/吞吐基准。
  - 所有状态（PLM 门变化、fuse-shadow 覆盖、TPC/Gen3 策略）均为易失，每次引导由 loader 重放；完全断电恢复原状。STOP/异常/未验证 FLR 后同会话绝不重试，需完全断电后正常进 Windows。
  - 回滚：换回上一版 `BOOTX64.EFI`（或 rc5）并删除/恢复 `tx.ini` 中 `tpc_unlock`/`rebar` 项；如需保持旧 rc6 行为可在 `tx.ini` 写 `quadro = false`（或放 `\tx-no-quadro.txt`）；未改 ESP/VBIOS/NVRAM 任何持久配置。
- 本版为 pre-release，面向验证与回传日志，不建议作为唯一稳定依赖。
