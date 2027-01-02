# v2.3.0-rc8（2027-01-02）—— 预发布：ReBAR auto 多路线回退 + GA102 42 写 AON 金标 + Pascal 只读全量扫描

**本版是 v2.3.0-rc7 之后的增量预发布（GitHub 标记为 Pre-release），最新稳定版仍是 v2.2.1。** 本版把 ReBAR 激活与 Stage B 放置重构为可自动回退的多路线流程：新增 Turing `config` config-space 路线（PciIo 扩展配置优先、严格校验的 ECAM 回退、不 SBR）、`rebar_route = auto`（按家族候选表自动选路与同复位域回退）、`rebar_realloc = auto`（只读 `best-effort` 规划无解时升级到 sibling reclaim），并合入 PR #602 的向下扩窗/保留 sibling BAR 地址修复及其 auto/reclaim 适配。30 系新增可选 **42 写 all-AON 金标**（含 PR #479 写尾修复重钉，**2027-01-02 实机验证通过**）；新增易失 `devid_swap`、Ampere/Ada 可选 `ecc` / `msix` / `rebar_cap` / `sriov` 臂；`ssdiag` 升至 **0.9.16**（Pascal GP10x 只读全量扫描 + 704 条 `NV_FUSE` catalog + Pascal core TPC matrix），`falcgen` 升至 **0.3.4**，`diag-unlock.py` 同步 Linux OVR 生命周期与 Pascal 只读扫描。文档完成 archive/development/research 重组并加入链接检查 CI。

**最新版 EFI 实机复测（2027-01-02，TU106 RTX 2070 `10de:1f07`）**：`tx.ini` 配置 `rebar = auto` + `rebar_route = auto` + `rebar_realloc = auto` + `acpi_widen = auto`；日志确认 `REBAR-ROUTE-AUTO` 按 `[Config, XvePair, CyaCfg]` 解析、PciIo 扩展配置 `0x100` 不可用后经校验 ECAM 回退、只读探测通过并选择 `Config`（无 SBR）；ACPI Stage C 扩窗、Stage B 8 GiB BAR1 放置（`0x1200000000`）、`PRESERVE-SELECT` 无向下空间时保留 stock plan、config-space override 与 TX 解锁读回、最终链载均通过；休眠恢复成功。

**致谢**：感谢 **[@docdude](https://github.com/docdude)**（PR #602：Gigabyte B450 AORUS M + RTX 2080 的 xHCI BAR 迁移挂起诊断与实测修复，附多平台验证）、**[@arinawang11](https://github.com/arinawang11)**（#591 ACPI 跨表 namespace 修复与文档/证据整理）、**[@Tamat21](https://github.com/Tamat21)** 及所有提交实机日志、只读转储与失败边界的社区报告者。

## 一、核心更新

- **ReBAR 路线与 Stage B 重构**：
  - **Turing `rebar_route = config`**：经 PCIe config space 写 `0x610` / `0xbbc` / `0xbc0`（PciIo 扩展配置优先，不可用或失败时回退到严格校验的 ECAM）；不碰 BAR0 XVE 页、不 SBR、不需要 payload；写后逐项读回，失败按逆序恢复并验证，恢复验证失败停机不链载；`#495` 增加 oversized BAR1 远端页表 identity+writable 校验（无越 VRAM 的 MMIO 写）。已在 TU106 实机验证并覆盖 S4 恢复场景。
  - **`rebar_route = auto`（INI-only，默认仍为 `xve_pair`）**：按资产家族过滤候选并解析为具体路线（下列箭头表示**候选顺序**，不是运行期无条件回退链）：
    - Turing `tu10x`/`tu11x`：`config -> xve_pair -> cya_cfg`
    - Ampere `ga102`：`xve_pair -> cya_cfg`；带 `rebar_cap` 时仅 `xve_pair`
    - Ada `ad102` / 未知家族：仅 `xve_pair`
    - 旧 `ecam` 与 `sec2_cfg` 永不自动选择
    - `config` 仅在 claim/SBR 前做零写只读探测（`ConfigAccess::open` + 读取 `0x14/0x18/0x610/0xbbc/0xbc0`，拒绝全 1/空 mask）；探测失败零写跳到下一候选（例如 Turing 探测失败会零写选 `xve_pair` 并携带 `cya_cfg` 回退）；一旦探测通过并选中 `config`，复位策略固定为不 SBR，运行期失败按既有恢复/回滚/交棒路径结束，**不会**在同一 boot 再跨复位域切到 `xve_pair`/`cya_cfg`。
    - 同复位域回退 `xve_pair -> cya_cfg` 只在上一条路线失败且 baseline 已读回验证恢复后、同一 claim/SBR 与同一 Stage B 已保存事务内执行；最多各一次；恢复验证失败直接停机。`rebar_force` 不做路线回退；Stage B 几何拒绝不换路线。
  - **`rebar_realloc = auto`（INI-only）**：先跑完整只读 `best-effort` 规划（InPlace → Move → Expand，含 GCD free MMIO → validated `_CRS`/legacy ceiling 回退）；仅当无合法放置（尚未写任何寄存器）时，在同一只读规划阶段升级到 `best-effort-with-reclaim`（非目标链 sibling root-port prefetch 窗最小缩窗后重规划）。`shift-only` 仍是 legacy/manual 档，不进入 auto；无 `rebar_realloc` 键仍不启用 Stage B。
  - **`best-effort-with-reclaim`**：在完整 `best-effort` 梯无解时，对目标链之外的 sibling root port PF 窗按下游可见资源做最小 1 MiB 对齐缩窗（无资源则关窗），缩窗与目标链扩窗/兄弟 BAR 迁移在同一 Stage B 事务保存、读回、回滚；不碰 iGPU 或其他 endpoint BAR。
  - **PR #602：downward sibling preservation**：普通 GCD 扩窗需要迁移 sibling BAR 时，优先尝试经 GCD 覆盖、ACPI `_CRS` 包含、对齐/占用/碰撞校验的向下扩窗，保持所有 sibling BAR 地址不变，修复 B450 AORUS M + RTX 2080 上 xHCI BAR0 迁移后固件缓存描述符失效导致的 UEFI reconnect 挂起。后续 `959fb26f` 将该策略接到所有扩张模式（含 `auto`/`reclaim`，但 reclaim 已选缩窗方案时保留 reclaim 所有权）；本机 TU106 低 BAR1 基址场景下按预期输出 `PRESERVE-SELECT: no validated downward expansion; retaining stock plan`。
  - **相关修复**：`#446` sibling BAR 可在目标 aperture 之前重定位；`#445` 增加 post-SBR grace poll、状态快照、bus 恢复与 Link Retrain、DLLLA bit13 pre-SBR 解码；Stage C `acpi_widen = auto` 自动选窗、VRAM witness、SBR reconnect 修复；`#495` 页表映射 `acpi_widen_map = direct` 作为显式 opt-in（默认 `off` 保持 fail-closed）。
### ReBAR 多路线对比

| 路线 | 访问面 / transport | 实际写入寄存器 | 前置复位 / 门控 | 本质与边界 |
|---|---|---|---|---|
| `xve_pair`（默认） | GPU BAR0 XVE MMIO 页（`0x88000` 起） | `0x88610` advertise override / `0x88bbc` mask 读 / `0x88bc0` select 写 | **需 SBR**（XVE 页 reset-gated）；Ampere/Ada 需 payload 开 `XVE_PLM`，Ada 延后到解锁事务尾 | 标准 XVE pair；不写 CYA/CFG；兼容旧盘 |
| `config` | PCIe 扩展配置空间（PciIo extended config 优先，不可用/失败回退严格校验 ECAM） | `0x610` advertise override / `0xbbc` mask 读 / `0xbc0` select 写 | **不 SBR**、不碰 BAR0 XVE、无需 payload/PLM；当前仅 Turing | 绕过 reset-gated XVE 页，适合不能发 SBR 的平台（#558 类）；Stage B 仍负责放置 BAR1；每步读回、失败逆序恢复 |
| `cya_cfg` | GPU BAR0 XVE MMIO 页 | CYA `0x88724` 只读记录；写 CFG `0x88dcc`（enable+selector）；读 CAP `0x88bbc`；写 CTL `0x88bc0` select | **需 SBR**；Ada/40 系零写拒绝（默认 payload 不开 CYA/CFG，且 Ada 主机写被忽略） | 不写 advertise override，以 CFG selector 扩 offered CAP mask；CYA 是只读诱饵寄存器 |
| `auto`（INI-only，非默认） | 解析为上述具体路线 | 由解析结果决定，自身无额外写 | 家族过滤：Turing `config -> xve_pair -> cya_cfg`；Ampere `xve_pair -> cya_cfg`（`rebar_cap` 时仅 `xve_pair`）；Ada/未知仅 `xve_pair` | 箭头是 claim 前**候选顺序**；`config` 只读探测失败零写跳过，选中后固定不 SBR、运行期不再跨复位域回退；仅 `xve_pair -> cya_cfg` 为同复位域运行期回退 |
| `ecam` / `sec2_cfg` | — | — | — | `ecam` 旧 ECAM-direct pair（保留内置 SBR，仅显式/旧 marker 兼容）；`sec2_cfg` 当前占位零写拒绝；两者永不自动选择 |

- **不支持 A4G 平台的实验性 ReBAR（Stage C `acpi_widen`，tx-only 确认门）**：对 BIOS 关闭 Above 4G Decoding / 根桥 `_CRS` 无 >4 GiB 窗口的平台，`acpi_widen = auto`（缺省 auto；仅 tx 构建、确认门；无 active ReBAR arm 或已有 >4G 窗时零写跳过）在内存中重写 ACPI：DSDT `_CRS` 改名 `WCRS` + 安装 SSDT `_CRS` QWordMemory 窗口，并按 active ReBAR 卡的实际孔径需求（usable FB → rung 或显式 pair）+ 兄弟 BAR 搬移余量打包（支持同一 root bus 多 NVIDIA GPU，基址按最大孔径对齐；手动 `<base>/<len>` 或 `0/0` 关闭）。前置校验 CPU 地址转发（Intel TOUUD / AMD TOP_MEM2+data-fabric）、CR3 四级页表 identity+writable、MTRR/DXE MMIO 属性、占用/物理位数与 NVIDIA identity/PROM；默认 `acpi_widen_map = off` 对页表缺失 fail-closed，`acpi_widen_map = direct`（#495，实验 opt-in）在标准 `SetMemoryAttributes` 后仍缺失时安装 4 级 identity+writable PTE（保留大页 U/S/NX/PAT、BSP CR3 reload + 全 AP TLB shootdown、全窗校验与失败回滚；LA57/SME/SEV/TDX 拒绝，未实机验证）。全部修改读回验证、失败逆序回滚/验证失败停机，纯易失不写固件/NVRAM；同 boot 需 `rebar_realloc = best-effort/auto` 或 `rebar_place_at` 让 Stage B 消费新 `_CRS`。已在 Z170-A + TU106（A4G-off）完成手动 `128GB/64GB` 与 `acpi_widen = auto` 单 GPU 实机闭环（含 Stage B/witness、解锁、S4 恢复）；多 GPU 打包、AMD 路由与 `direct` 页表未实机验证。
- **GA102 可选 42 写 all-AON 金标（2027-01-02 实机验证通过）**：
  - `falcgen synth --family ga102 --gate aon-all` / `assets generate-ga102 --golden aon-all` / maker `-Ga102Payload aon-all` / `--ga102-payload aon-all` 输出 64,000 B 金标：SHA-256 `136f4a1dc2e52aa314c1ddc99865258c540fae9fdc9faaf281dd2525b14e61ae`，FNV-1a32 `0xeac06958`，共 42 写（10 核心写 + 32 AON 完整/研究门 + witness `0x1480=0xc0de7778`）。
  - 只打开 AON 存活的 FEAT/XVE/XP3G/PTRIM/P2P/PMGR PLM 门并预写 SS0/SS1/Quadro/witness；**不写** SR-IOV/ReBAR/ECC/row-remap 的值，所有功能仍由 `tx.ini` 显式开启并读回。默认 GA102 1 写金标 `2a0aa1f8…` 不变；42 写链已在 RTX 3070 Ti GA102（`10de:2207`，Windows 11 24H2 + Secure Boot ON Route A）上完成实机验证（[#660](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/660)）：42 写全部执行（witness `0x1480=0xc0de7778` 落地、SEC2 干净 HALT），系统内读回 40/42 精确达到 `0xffffffff`/目标，另 2 项为读回备注（silicon notes，非失败）：`0x823b00=0x00004bff` 保留固定 `SOURCE_ENABLE` 高掩码 `0x4b`；`0x8e1dc=0xffffff8f` 保持 closed，`ecc=sram`/`msix=true` 与核心解锁/链载全绿；可按需选用，功能臂仍需 `tx.ini` 显式开启并读回。
  - **PR #479 写尾修订**：末尾 writer 动态释放 SE mutex 3（`0x8e18`）并经 `0x81EE` 干净退出；42 写入链与所有 gate/value 语义不变，仅 payload cleanup 尾部变化，因此 SHA/FNV 重钉；`assets` 内镜像合成器同步更新。
  - **#660 实机验证详情（2027-01-02，ASUS RTX 3070 Ti GA102 `10de:2207`，Windows 11 24H2 + Secure Boot ON Route A）**：42 写全部执行（`WITNESS 0x1480=0xc0de7778`、SEC2 `CPUCTL=0x00000010` 干净 HALT）；系统内 42 写 AON PLM 审计 **40/42 精确达到目标**，另 2 项读回备注（silicon notes，非失败）：`0x823b00=0x00004bff`（PL0..3 write bits `[7:4]` 开为 `0xf`，固定 `SOURCE_ENABLE` 高掩码 `0x4b` 保留）与 `0x8e1dc=0xffffff8f`（XP3G_PHY 保持 closed，其余 15/16 门为 `0xffffffff`；原因未分析）。新功能状态：**`ecc = sram` PASS** —— EFI `POST-FLR`/`POST-GOP` 通过，Windows 读回 `ECC0=0x00989999`/`ECC1=0x00fffeff`/`ECC2=0x0000000f`/`READOUT_0=0xed8ef300`（dram_b16=0）/`READOUT_2=0x0000000e`/`LMR=0x00000208`/`FBPA_CS=0x00000800`/`FBHUB=0x001effff`，**待机 `P8, 29.31 W, 210/405 MHz, 8192 MiB, Idle=Active`，0 MiB VRAM 损失、无 P0 待机锁频/功耗**；**`msix = true` PASS** —— Windows 内 `CAP_MSIX=0x80050011`（bit31 Enable 由 `nvlddmkm` 置位，6 向量）、`CAP_VNDR=0x0114c809`、`PRIV_MISC_1=0x00b60500`（b29=0）。未测：`ecc=full`、`rebar_cap`、`sriov`、S3/S4、长稳、OpenGL Quadro A/B；详见 [docs/evidence/issue660-2207-3070ti-aon42-0102/README.md](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/evidence/issue660-2207-3070ti-aon42-0102/README.md)。
- **`devid_swap`（易失 PCI Device ID 交换，默认 OFF）**：`auto` 仅对 CMP 40HX `1f0b`（8 GiB，按 ≥36 活跃 SM 映射 `1f07/1f47` 或 `1f06/1f46`）、30HX `2189`（6 GiB，24 SM → `2182/21c2`；22 SM → `21c4/2204`）、50HX `1e09`（10 GiB，≥68 SM → `1e07/1e47`，stock 56 SM 拒绝）开放，其他卡必须显式目标；写 fuse shadow `OPT_PCIE_DEVIDA`/`B` 与 `OPT_DEVID_SW_OVR_DIS=0` 并读回 `NV_XVE_ID`/config `0x00`；不写 PLM 门、不烧 OTP、不改 VBIOS，失败恢复三影子；30HX/50HX 映射仍需首次实机读回验证。
- **Ampere/Ada 可选能力臂（INI-only，默认 OFF，需 42 写 GA102 AON 金标）**：
  - `ecc = sram|full|off|stock`：POST-FLR、DevInit 前窗口写 `FEAT_OVR_ECC/ECC_1/ECC_2`；`sram` 写 17 个 P8 安全 SRAM ECC 位（排除 GA102/GA104M 实测 P0 锁频位 pair4 `R0[b25]`），`full` 加 DRAM ECC 位（12 GiB→11.25 GiB / 8 GiB→7.5 GiB）；主开关 `OPT_FEATURE_FUSES_OVERRIDE_DISABLE != 0` 时零写跳过；写后逐位读回/失败恢复。Turing 无 `0x8238xx` 簇直接忽略；Ada 暂缓。
  - `rebar_cap`：POST-FLR 经 `XVE_CFG_DCC 0x088dcc` 扩 `REBAR_CAP 0x088bbc` 顶档（GA102 实测 16 GiB→256 GiB），不匹配读回恢复；与 active ReBAR pair 同时使用时自动延后到事务尾（要求 `xve_pair` + `rebar_then_tx`）。
  - `sriov`：POST-FLR 清 `XVE_71C` bit0、改 `REBAR_HDR`、按需写 `XVE_CE4` VF 数，验证 `SRIOV_HDR`/`SRIOV_VFS` 读回；GA102 实测活 VF，stock Open-RM RMSetSriovMode 在 GA102 有 NULL-deref（vGPU 需社区/闭源栈）。
  - `msix = true`：opt-in POST-FLR PCIe MSI-X unhide 臂。
- **Turing / TPC / 平台修复**：
  - `#554`：TPC-EDIT 隔离失败降级为 skipped stage（配置/几何拒绝，或运行期失败但核心回滚已读回验证；未验证 shadow restore、sense 失败、ring 命令、post-FLR 整 GPC/Pass 2 失败仍 fail-closed 中止）。
  - `#536`：整 GPC 解锁后 all-DEF PES 处理；`#482` 消费级 GA10x 五 die（GA102/103/104/106/107）显式 `tpc_unlock`/`tpc_lock` re-sense 布局；CMP Gen3 fuse-shadow 门扩到 30HX/50HX（`#487`/`#490` 等场证归档）。
  - `23e21e21`：隐藏/无 PciIo 目标增加 raw `PciRootBridgeIo` 配置/BAR 回退路径。
  - GOP：`#408` shim >= 16 Secure Boot 支持、多显示目标卡 GOP 探测与有界 settle；`#425` 零句柄重试并入。
  - ACPI：`#507`/`#591` 跨表 rule-c GC6I caller namespace 修复；`#464` DerefOf SuperName/raw container 与 OpRegion 算术 TermArgs；`#477` lenient rescan；`#521` GPU-marked fallback past bare `_ADR=bus<<16`；Rust/Python 回归对齐。
- **工具与文档**：
  - **`ssdiag` 0.9.16**：新增 Pascal/10 系（GP100/102/104/106/107/108，`0x130..0x13f`）只读全量扫描：关键 PTOP/ENUM/FECS/PGC6/PLM/GPCCS、拓扑/OPT 状态、704 条 `NV_FUSE` catalog（`0x21000..0x21f54`，不读 write-only `FUSEWDATA 0x2100c`，redact `OPT_PRIV_SFK_*`/`PDI_*`，poison bucket `0xbadf5108`/`0xbadf510c`）以及 Pascal core TPC matrix；Pascal `--fuserows`/`--reapply` 零写拒绝。合入 `#472` ECAM MEM-decode 诊断/救援、`#522` FPB 向量快照恢复、`#492` 上游 ECAM 非 PCI devnode 截断、`#484` OVR pnputil 输出捕获/PnP 轮询、TPC mask 可读性 gate、S3/plain re-init 告警与 `--redact-local`。
  - **`diag-unlock.py`**：Linux OVR 完整事务化（`--ovr-race` Windows parity、`--ovr-auto`、`--all-cards`）、生命周期安全与验证硬化、32 位小端 ctypes MMIO 修复、Pascal 只读全量扫描/TPC matrix 与 ssdiag 对齐。
  - **`falcgen` 0.3.4**：纳入 PR #479 写尾修复与 GA102 AON 金标重钉（`synth_six_ga102` / `synth_ga102_pivot` 动态释放 SE mutex 3、`0x81EE` 干净退出）；0.3.3 金标与入口语义保留。
  - **文档**：`docs/` 重组为 `archive/`、`development/`、`research/` + 索引；新增 `tools/check_docs_links.py` 与 CI 链接检查基线、`tools/gen_wiki_gpu_lookup.py`；新增 `docs/rebar-routes.md`、Pascal GP104 研究文档/熔丝全表、OVR `tx.ini` 指南、英文/俄文/土耳其文索引与大量证据归档；`tflops-ceiling.html` 增加开核能力表和 core-unlock 开关。

## 二、安全边界与已知限制

- **GA102 42 写 AON 金标已实机验证；`ecc`/`msix`/`rebar_cap`/`sriov` 仍属选开实验能力**：42 写链已在 RTX 3070 Ti GA102 `10de:2207`（#660）验证通过（40/42 精确读回 + 2 项硅片 notes：`0x823b00=0x00004bff`、`0x8e1dc=0xffffff8f`）；它只开 PLM 门并预写 SS/Quadro/witness，不写功能值；`ecc` 仅 GA102/GA104M 实测（其他 GA10x die 未逐卡验证，Ada 暂缓）；`rebar_cap`/`sriov` 的 GA10x 16G→256G/活 VF 为单卡实测，32G boot 未测，stock Open-RM 的 vGPU 路径有 NULL-deref；所有臂默认 OFF，必须显式 `tx.ini` 开启并读回。
- **`rebar_route = auto` 的跨家族回退尚未逐项实机触发**：`config` 路线本身已在 TU106 实机验证（含 S4）；auto 家族解析、config pre-claim 探测失败零写跳过、`xve_pair -> cya_cfg` 同复位域回退经 `txini` 单测与 diag/tx 双构建检查，最迟需逐卡日志复核。默认仍为 `xve_pair`（保留 SBR 兼容旧盘）；`config` 选定后不再跨复位域切回 SBR 路线。
- **`rebar_realloc = auto` / `best-effort-with-reclaim`**：reclaim 只在只读规划阶段升级；一旦进入 Stage B 写舞步，失败走整单读回验证回滚/停机，不在同 boot 重试另一档；多级桥链与 reclaim 真机覆盖仍有限，使用前确认平台 `_CRS`/GCD/桥拓扑与 `rebar_place_at` 是否适用。
- **A4G-off Stage C 实验性支持**：单 GPU Intel 路径在 Z170-A + TU106 上验证了手动 `128GB/64GB`、`acpi_widen = auto` 与 S4 恢复；AMD 路由、多 GPU 打包、移动端/多 PCI bus、`acpi_widen_map = direct` 页表安装均未实机验证，ACPI 补丁仅内存易失、不能替代固件修复。
- **PR #602 sibling preservation**：B450 AORUS M/RTX 2080 与 Z390/RTX 2070 SUPER 已验证；auto/reclaim 适配为合并后追加修复，需逐平台日志确认。BAR1 已在 4 GiB 以下或向下空间不满足 GCD/CRS/占用校验时按日志保留 stock relocation 计划。
- **Pascal 只读扫描不是解锁工具**：`ssdiag`/`diag-unlock.py` 仅只读采集 GP10x 拓扑/熔丝；GP104 研究记录（`docs/pascal-gp104-status.md`）显示 GTX 1070 GPC2 GPCCS IMEM 硬件损坏、SM 未解锁、L2 无扩容空间、指令发射率无 Turing/Ampere 式锁；不要把 `OPT_*_DEFECTIVE=0` 当作健康证明，不得据此自动强开整 GPC。
- **通用约束**：所有解锁/ReBAR/ECC/PLM/ACPI/fuse-shadow 状态均易失，每次引导重放；S3 恢复绕过 UEFI loader（ReBAR/解锁易失，建议 `rebar = 0/0` 或改用 S4）；STOP/异常/未验证恢复后同会话绝不重试，必须完全断电后正常引导；无 ESP/VBIOS/NVRAM 持久写入，换回上一版 `BOOTX64.EFI` 并移除新增 `tx.ini` 项即可回滚；本版为 pre-release，不建议作为唯一稳定依赖。

## 三、验证与构建产物

- **主机测试**：`cargo xt --offline --locked` → **805 passed / 0 failed / 1 ignored**（含 devid、rebar route/placement/reclaim、ACPI、GOP、Turing TPC/Pass 2 等）。
- **独立工具**：`falcgen` 50 passed / 34 ignored；`ssdiag` 189 passed（含 `--features throttlestop` 同样 189）；`pe-sbat` 22 passed；全部 `--locked`。
- **Python**：`python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **335 tests OK**。
- **文档**：`python tools/check_docs_links.py` → 576 markdown，0 新坏链，2 已知基线。
- **EFI 构建门**：`cargo efi` → read-only exit 2；`--features diag` → exit 3；`cargo efi-tx` → exit 0（均 `check_efi.py` 通过）；QEMU/OVMF 无 GPU 负控 **PASS**（read-only banner / enumerate / no-GPU negative / final line）；`bash -n release/make-usbroot.sh` 与 PowerShell AST parser 通过；maker copy-safety bash/PowerShell 测试通过。
- **发布准备**：自动化校验全程零 GPU 写入；硬件事实来自已归档的外部报告与本机最新 EFI 实测日志。

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc8` | TX gated transaction build（2,215,424 B；auto ReBAR route/realloc、PR #602 sibling preserve、GA102 42-write 支持、devid_swap、Turing TPC） | `cac3d08f2389c835d1129c3dbf61b3acbfccf23f5ec08973bc87dd77bf32ceac` |
| `BOOTX64.EFI.readonly.2.3.0-rc8` | Read-only negative-control build（728,064 B） | `e28644546d828f1771cfc2961d76a4f9ca710b4a162b417a1f91474551ba27c7` |
| `nv-uefi-unlocker-v2.3.0-rc8.zip` | Bundle（8 members；`EFI/BOOT/BOOTX64.EFI` 为 TX build；1,916,962 B） | `8db401af803b3cb2959b07609f132f9182cb1316f2fdf25b0fcd1a74f23aaf40` |
| `ssdiag-x86_64-windows-0.9.16.exe` | 系统内诊断（1,063,424 B；Pascal 只读全量扫描/TPC matrix、ECAM/FPB 修复） | `c1f7446339df1240cf57c5010715fffb1608b65be4996b5d1b447a79d5c2cb0e` |
| `diag-unlock.py` | Linux 系统内诊断脚本（584,538 B；Linux OVR 全事务与 Pascal 只读扫描） | `8b9d915feaf8f6cf4a2424806b76ca5e1a9712b5c1ee6ea3c481f0d28fce504c` |
| `falcgen-x86_64-windows-0.3.4.exe` | falcgen Windows 发布二进制（611,840 B；PR #479 写尾/金标重钉） | `b8148a9fc7592d1a9a0024e64f847f998c13a97137fe04428eab545d9dc2ef63` |
| `falcgen-x86_64-linux-0.3.4` | falcgen Linux 发布二进制（836,536 B） | `f030f2b415a353589bb9f4b68931c53ec347cd968410737800de0058097348e0` |
| `v67-ga102-aon42.bin` | GA102 可选 42 写 all-AON 金标（64,000 B；FNV-1a32 `0xeac06958`；2027-01-02 实机验证通过（#660）；可备份后覆盖 U 盘根目录 `v67-ga102-four-plm.bin`，或用 maker `-Ga102Payload aon-all` 生成） | `136f4a1dc2e52aa314c1ddc99865258c540fae9fdc9faaf281dd2525b14e61ae` |
| `SHA256SUMS.2.3.0-rc8` | 上述资产的校验和（741 B） | `ea880c74a6ee4b480cf534832666665deed77af5629d673a419c415aa9077001` |

zip 的八个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余七个成员，解压后 `sha256sum -c SHA256SUMS.txt` 通过。zip 内 `assets-x86_64-windows.exe`（676,352 B，`1ea09430…`）与 `assets-x86_64-linux`（1,097,608 B，`679788aa…`）均按 rc8 源重建；README 版本徽章已更新为 rc8。

## 四、使用方式与边界

- **推荐默认**：ReBAR 默认仍 `rebar_route = xve_pair`（需 SBR）；想自动选路可显式配置 `rebar_route = auto`，想自动放置可显式配置 `rebar_realloc = auto`；`rebar_force` 仅保持诊断语义、不做回退。Turing config-space 路线可显式 `rebar_route = config`（不 SBR、不碰 BAR0 XVE，适合 SBR 敏感平台）。
- **30 系 AON 用户**：需要 `ecc`/`rebar_cap`/`sriov` 等实验臂时，制盘选择 `-Ga102Payload aon-all` / `--ga102-payload aon-all`（SHA-256 `136f4a1d…`，2027-01-02 实机验证通过），或直接取 release 附件 `v67-ga102-aon42.bin`（预生成 64,000 B 金标，备份后覆盖 U 盘根目录 `v67-ga102-four-plm.bin`），并在 `tx.ini` 显式开启对应臂；先做读回确认，不要把它当成默认保守金标。默认 1 写金标 `2a0aa1f8…` 保持不变。
- **系统内验证**：Windows 使用 release 附件 `ssdiag-x86_64-windows-0.9.16.exe`，Linux 使用 `diag-unlock.py`（`python3 diag-unlock.py`，只读需 root）。ReBAR 成功后应看到 `REBAR-ROUTE-AUTO: selected ...`、实际路线 `REBAR-CONFIG: ... verified` 或 XVE pair 读回、`PRESERVE-SELECT` 日志以及 Windows 资源管理器/CUDA 侧容量变化；休眠/S4 恢复需重放 loader 后再验证。
- **不支持 A4G / 老平台用户**：使用 TX gated 构建并保留确认门；可试用 `acpi_widen = auto`（或按本机实测池写 `<base>/<len>`），配合 `rebar_realloc = best-effort` 或 `auto` 让 Stage B 消费扩出的窗口；若日志显示页表未映射，先查 `page_tables_identity_writable`，再考虑实验性的 `acpi_widen_map = direct`。AMD 路线、多 GPU 打包与 `direct` 页表未实机验证；出现 Code 12/43 或 hard hang 时按回滚说明恢复。
- **回滚**：换回 rc7/上一版 `BOOTX64.EFI`，从 `tx.ini` 移除新增的 `rebar_route`/`rebar_realloc`/`devid_swap`/`ecc`/`msix`/`rebar_cap`/`sriov`/`acpi_widen_map` 项；未修改 ESP/VBIOS/NVRAM。出现 STOP/异常/恢复验证失败时完全断电，不重试同一会话。
