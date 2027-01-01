# v2.3.0-rc8（2027-01-02）—— 预发布：ReBAR auto 多路线回退 + GA102 42 写 AON 金标 + Pascal 只读全量扫描

**本版是 v2.3.0-rc7 之后的增量预发布（GitHub 标记为 Pre-release），最新稳定版仍是 v2.2.1。** 本版把 ReBAR 激活与 Stage B 放置重构为可自动回退的多路线流程：新增 Turing `config` config-space 路线（PciIo 扩展配置优先、严格校验的 ECAM 回退、不 SBR）、`rebar_route = auto`（按家族候选表自动选路与同复位域回退）、`rebar_realloc = auto`（只读 `best-effort` 规划无解时升级到 sibling reclaim），并合入 PR #602 的向下扩窗/保留 sibling BAR 地址修复及其 auto/reclaim 适配。30 系新增可选 **42 写 all-AON 金标**（含 PR #479 写尾修复重钉，硅上 **UNPROVEN**）；新增易失 `devid_swap`、Ampere/Ada 可选 `ecc` / `msix` / `rebar_cap` / `sriov` 臂；`ssdiag` 升至 **0.9.16**（Pascal GP10x 只读全量扫描 + 704 条 `NV_FUSE` catalog + Pascal core TPC matrix），`falcgen` 升至 **0.3.4**，`diag-unlock.py` 同步 Linux OVR 生命周期与 Pascal 只读扫描。文档完成 archive/development/research 重组并加入链接检查 CI。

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
- **GA102 可选 42 写 all-AON 金标（实验，UNPROVEN on silicon）**：
  - `falcgen synth --family ga102 --gate aon-all` / `assets generate-ga102 --golden aon-all` / maker `-Ga102Payload aon-all` / `--ga102-payload aon-all` 输出 64,000 B 金标：SHA-256 `136f4a1dc2e52aa314c1ddc99865258c540fae9fdc9faaf281dd2525b14e61ae`，FNV-1a32 `0xeac06958`，共 42 写（10 核心写 + 32 AON 完整/研究门 + witness `0x1480=0xc0de7778`）。
  - 只打开 AON 存活的 FEAT/XVE/XP3G/PTRIM/P2P/PMGR PLM 门并预写 SS0/SS1/Quadro/witness；**不写** SR-IOV/ReBAR/ECC/row-remap 的值，所有功能仍由 `tx.ini` 显式开启并读回。默认 GA102 1 写金标 `2a0aa1f8…` 不变；42 写链尚未在硅上验证，先按读回确认再考虑提升为默认。
  - **PR #479 写尾修订**：末尾 writer 动态释放 SE mutex 3（`0x8e18`）并经 `0x81EE` 干净退出；42 写入链与所有 gate/value 语义不变，仅 payload cleanup 尾部变化，因此 SHA/FNV 重钉；`assets` 内镜像合成器同步更新。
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

- **GA102 42 写 AON 金标与 `ecc`/`msix`/`rebar_cap`/`sriov` 仍属实验能力**：42 写链在硅上 UNPROVEN；只开 PLM 门并预写 SS/Quadro/witness，不写功能值；`ecc` 仅 GA102/GA104M 实测（其他 GA10x die 未逐卡验证，Ada 暂缓）；`rebar_cap`/`sriov` 的 GA10x 16G→256G/活 VF 为单卡实测，32G boot 未测，stock Open-RM 的 vGPU 路径有 NULL-deref；所有臂默认 OFF，必须显式 `tx.ini` 开启并读回。
- **`rebar_route = auto` 的跨家族回退尚未逐项实机触发**：`config` 路线本身已在 TU106 实机验证（含 S4）；auto 家族解析、config pre-claim 探测失败零写跳过、`xve_pair -> cya_cfg` 同复位域回退经 `txini` 单测与 diag/tx 双构建检查，最迟需逐卡日志复核。默认仍为 `xve_pair`（保留 SBR 兼容旧盘）；`config` 选定后不再跨复位域切回 SBR 路线。
- **`rebar_realloc = auto` / `best-effort-with-reclaim`**：reclaim 只在只读规划阶段升级；一旦进入 Stage B 写舞步，失败走整单读回验证回滚/停机，不在同 boot 重试另一档；多级桥链与 reclaim 真机覆盖仍有限，使用前确认平台 `_CRS`/GCD/桥拓扑与 `rebar_place_at` 是否适用。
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
| `SHA256SUMS.2.3.0-rc8` | 上述资产的校验和（655 B） | `71c5b515be098b444e2485595f29fc37311e149b46bc6577e84106f482f2d35f` |

zip 的八个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余七个成员，解压后 `sha256sum -c SHA256SUMS.txt` 通过。zip 内 `assets-x86_64-windows.exe`（676,352 B，`1ea09430…`）与 `assets-x86_64-linux`（1,097,608 B，`679788aa…`）均按 rc8 源重建；README 版本徽章已更新为 rc8。

## 四、使用方式与边界

- **推荐默认**：ReBAR 默认仍 `rebar_route = xve_pair`（需 SBR）；想自动选路可显式配置 `rebar_route = auto`，想自动放置可显式配置 `rebar_realloc = auto`；`rebar_force` 仅保持诊断语义、不做回退。Turing config-space 路线可显式 `rebar_route = config`（不 SBR、不碰 BAR0 XVE，适合 SBR 敏感平台）。
- **30 系 AON 用户**：需要 `ecc`/`rebar_cap`/`sriov` 等实验臂时，制盘选择 `-Ga102Payload aon-all` / `--ga102-payload aon-all`（SHA-256 `136f4a1d…`，UNPROVEN），并在 `tx.ini` 显式开启对应臂；先做读回确认，不要把它当成默认保守金标。默认 1 写金标 `2a0aa1f8…` 保持不变。
- **系统内验证**：Windows 使用 release 附件 `ssdiag-x86_64-windows-0.9.16.exe`，Linux 使用 `diag-unlock.py`（`python3 diag-unlock.py`，只读需 root）。ReBAR 成功后应看到 `REBAR-ROUTE-AUTO: selected ...`、实际路线 `REBAR-CONFIG: ... verified` 或 XVE pair 读回、`PRESERVE-SELECT` 日志以及 Windows 资源管理器/CUDA 侧容量变化；休眠/S4 恢复需重放 loader 后再验证。
- **回滚**：换回 rc7/上一版 `BOOTX64.EFI`，从 `tx.ini` 移除新增的 `rebar_route`/`rebar_realloc`/`devid_swap`/`ecc`/`msix`/`rebar_cap`/`sriov`/`acpi_widen_map` 项；未修改 ESP/VBIOS/NVRAM。出现 STOP/异常/恢复验证失败时完全断电，不重试同一会话。

---

# v2.3.0-rc8 (2027-01-02) — pre-release: ReBAR auto multi-route fallback + GA102 42-write AON golden + Pascal read-only full scan

**This is an incremental pre-release on top of v2.3.0-rc7 (GitHub marks it Pre-release); the latest stable release remains v2.2.1.** This release rebuilds ReBAR activation and Stage B placement into an automatic multi-route flow: a new Turing `config` config-space route (PciIo extended config first, strictly validated ECAM fallback, no SBR), `rebar_route = auto` (family-filtered candidate ladder with same-reset-domain fallback), and `rebar_realloc = auto` (read-only `best-effort` planning escalated to sibling reclaim only when no legal placement exists). It also merges PR #602's validated downward expansion / sibling-BAR preservation fix and its auto/reclaim adaptation. For 30-series there is an optional **42-write all-AON golden** (including PR #479's write-tail cleanup and repinned SHA/FNV; **UNPROVEN on silicon**); new optional volatile `devid_swap` and Ampere/Ada `ecc` / `msix` / `rebar_cap` / `sriov` arms; `ssdiag` is **0.9.16** (Pascal GP10x read-only full scan + 704-entry `NV_FUSE` catalog + Pascal core TPC matrix), `falcgen` is **0.3.4**, and `diag-unlock.py` matches the Linux OVR lifecycle and Pascal read-only scan. Documentation is reorganized into `archive/` / `development/` / `research/` with a link-check CI.

**Latest-EFI hardware retest (2027-01-02, TU106 RTX 2070 `10de:1f07`)**: with `rebar = auto` + `rebar_route = auto` + `rebar_realloc = auto` + `acpi_widen = auto` in `tx.ini`, the log confirms `REBAR-ROUTE-AUTO` parsed `[Config, XvePair, CyaCfg]`, fell back from unavailable PciIo extended config `0x100` to validated ECAM, passed the read-only probe and selected `Config` (no SBR); ACPI Stage C widening, Stage B 8 GiB BAR1 placement (`0x1200000000`), `PRESERVE-SELECT` stock-plan fallback when downward space was unavailable, config-space override and TX unlock readbacks, and final chainload all succeeded; hibernate resume succeeded.

**Credits**: thanks to **[@docdude](https://github.com/docdude)** (PR #602: diagnosis and hardware-validated fix for the Gigabyte B450 AORUS M + RTX 2080 xHCI BAR-relocation hang, with multi-platform validation), **[@arinawang11](https://github.com/arinawang11)** (#591 ACPI cross-table namespace fix and docs/evidence organization), **[@Tamat21](https://github.com/Tamat21)** and all community reporters who submitted field logs, read-only dumps and failure boundaries.

## 1. What changed

- **ReBAR route and Stage B overhaul**:
  - **Turing `rebar_route = config`**: writes PCIe config space `0x610` / `0xbbc` / `0xbc0` via PciIo extended config first, falling back to strictly validated ECAM when unavailable/failing; never touches the BAR0 XVE page, does not SBR, needs no payload; every write is read back, failures unwind and verify config restore, and unverified restore halts without chainloading. `#495` adds an oversized-BAR1 far-boundary page-table identity+writable check (no MMIO writes beyond VRAM). Hardware-validated on TU106, including S4 resume.
  - **`rebar_route = auto` (INI-only; default remains `xve_pair`)** resolves per asset family to concrete routes (the arrows below are the **candidate order**, not an unconditional runtime fallback chain):
    - Turing `tu10x`/`tu11x`: `config -> xve_pair -> cya_cfg`
    - Ampere `ga102`: `xve_pair -> cya_cfg`; with `rebar_cap` armed only `xve_pair`
    - Ada `ad102` / unknown family: `xve_pair` only
    - legacy `ecam` and `sec2_cfg` are never auto-selected
    - `config` runs a zero-write read-only probe before claim/SBR (`ConfigAccess::open` + reads `0x14/0x18/0x610/0xbbc/0xbc0`, rejecting all-ones/empty mask); probe failure skips with zero writes to the next candidate (e.g. on Turing, a failed probe selects `xve_pair` with `cya_cfg` as the same-reset fallback); once the probe passes and `config` is selected, its no-SBR reset policy is fixed and later runtime failures follow the existing restore/rollback/handoff path and **never** switch to `xve_pair`/`cya_cfg` in the same boot.
    - same-reset fallback `xve_pair -> cya_cfg` runs only after the previous route failed with readback-verified baseline restore, inside the same claim/SBR and saved Stage B transaction; at most one attempt each; restore-verify failure halts. `rebar_force` does not fall back; Stage B geometry refusal does not change route.
  - **`rebar_realloc = auto` (INI-only)**: runs the full read-only `best-effort` ladder first (InPlace -> Move -> Expand, including GCD free MMIO -> validated `_CRS`/legacy ceiling fallback); only when no legal placement exists (zero writes so far) does it escalate in the same read-only planning phase to `best-effort-with-reclaim` (shrink non-chain sibling root-port prefetch windows and re-plan). `shift-only` remains legacy/manual and is never selected by auto; an absent `rebar_realloc` key still disables Stage B.
  - **`best-effort-with-reclaim`**: when the full `best-effort` ladder cannot place, shrinks non-chain sibling root-port PF windows to the minimal 1 MiB-aligned envelope covering visible downstream resources (or disables an unused window), with the shrink and target-chain expansion/sibling-BAR relocations saved, read back and rolled back in the same Stage B transaction; iGPU and other endpoint BARs are untouched.
  - **PR #602: downward sibling preservation**: when ordinary GCD-backed expansion would relocate sibling BARs, first try a validated downward expansion preserving all sibling BAR addresses (GCD coverage, ACPI `_CRS` containment, alignment, occupancy/collision checks), fixing the B450 AORUS M + RTX 2080 UEFI reconnect hang caused by a moved xHCI BAR0 with stale firmware-cached descriptors. Follow-up `959fb26f` applies the policy to all expansion-armed modes (including `auto`/`reclaim`, while a selected reclaim shrink plan keeps ownership); on this TU106 bench with low BAR1 base the exact expected message is `PRESERVE-SELECT: no validated downward expansion; retaining stock plan`.
  - **Related fixes**: `#446` allows sibling BAR relocation before the target aperture; `#445` adds post-SBR grace poll, snapshots, bus restore, Link Retrain and DLLLA bit13 pre-SBR decoding; Stage C `acpi_widen = auto` window selection, VRAM witness and SBR reconnect fixes; `#495` page-table mapping `acpi_widen_map = direct` as explicit opt-in (default `off` stays fail-closed).
- **GA102 optional 42-write all-AON golden (experimental, UNPROVEN on silicon)**:
  - `falcgen synth --family ga102 --gate aon-all` / `assets generate-ga102 --golden aon-all` / maker `-Ga102Payload aon-all` / `--ga102-payload aon-all` yields a 64,000 B golden: SHA-256 `136f4a1dc2e52aa314c1ddc99865258c540fae9fdc9faaf281dd2525b14e61ae`, FNV-1a32 `0xeac06958`, 42 writes (10 core writes + 32 AON completeness/research gates + witness `0x1480=0xc0de7778`).
  - It only opens AON-surviving FEAT/XVE/XP3G/PTRIM/P2P/PMGR PLM gates and pre-writes SS0/SS1/Quadro/witness; it **does not write** SR-IOV/ReBAR/ECC/row-remap values — every capability stays an explicit `tx.ini` arm with readback. The default GA102 1-write golden `2a0aa1f8…` is unchanged; the 42-write chain is not yet validated on silicon — confirm by readback before considering it for default.
  - **PR #479 write-tail revision**: the last writer now dynamically releases SE mutex 3 (`0x8e18`) and exits cleanly through `0x81EE`; the 42-write chain and all gate/value semantics are unchanged, only the cleanup tail changed, so SHA/FNV were repinned; the `assets` synthesizer copy was updated identically.
- **`devid_swap` (volatile PCI Device ID swap, default OFF)**: `auto` is limited to CMP 40HX `1f0b` (8 GiB; >=36 active SM -> `1f07/1f47`, else `1f06/1f46`), 30HX `2189` (6 GiB; 24 SM -> `2182/21c2`, 22 SM -> `21c4/2204`), 50HX `1e09` (10 GiB; >=68 SM -> `1e07/1e47`, stock 56 SM refuses); other cards require explicit targets. Writes fuse shadows `OPT_PCIE_DEVIDA`/`B` and `OPT_DEVID_SW_OVR_DIS=0`, reads back `NV_XVE_ID`/config `0x00`; writes no PLM gates, burns no OTP, modifies no VBIOS, restores the three shadows on failure; 30HX/50HX mappings still await first field readback.
- **Optional Ampere/Ada capability arms (INI-only, default OFF, require the 42-write GA102 AON golden)**:
  - `ecc = sram|full|off|stock`: POST-FLR pre-DevInit window writes `FEAT_OVR_ECC/ECC_1/ECC_2`; `sram` sets 17 P8-safe SRAM ECC bits (excluding the GA102/GA104M-measured P0 lock bit pair4 `R0[b25]`), `full` adds DRAM ECC (12 GiB->11.25 GiB / 8 GiB->7.5 GiB); skips with zero writes when `OPT_FEATURE_FUSES_OVERRIDE_DISABLE != 0`; bitwise readback and restore on mismatch. Turing has no `0x8238xx` cluster and ignores it; Ada deferred.
  - `rebar_cap`: POST-FLR `XVE_CFG_DCC 0x088dcc` expands the `REBAR_CAP 0x088bbc` top tier (GA102 measured 16 GiB->256 GiB), restores on readback mismatch; when combined with an active ReBAR pair it defers to the transaction tail (requires `xve_pair` + `rebar_then_tx`).
  - `sriov`: POST-FLR clears `XVE_71C` bit0, rewrites `REBAR_HDR`, optionally writes the `XVE_CE4` VF count, verifies `SRIOV_HDR`/`SRIOV_VFS`; GA102 measured a live VF; stock Open-RM RMSetSriovMode NULL-derefs on GA102 (vGPU needs a community/closed-source stack).
  - `msix = true`: opt-in POST-FLR PCIe MSI-X unhide arm.
- **Turing / TPC / platform fixes**:
  - `#554`: isolated TPC-EDIT failures degrade to a skipped stage (config/geometry refusals, or runtime failures whose core rollback was readback-verified; unverified shadow restore, sense failures, ring commands, post-FLR whole-GPC/Pass 2 failures remain fatal fail-closed aborts).
  - `#536`: all-DEF PES after whole-GPC unlock; `#482`: consumer GA10x five-die (GA102/103/104/106/107) explicit `tpc_unlock`/`tpc_lock` re-sense layouts; CMP Gen3 fuse-shadow gate opened to 30HX/50HX (`#487`/`#490` field reports archived).
  - `23e21e21`: raw `PciRootBridgeIo` config/BAR fallback for hidden/no-PciIo targets.
  - GOP: `#408` shim >= 16 Secure Boot support, multi-display target GOP probing and bounded settle; `#425` zero-handle retry preserved.
  - ACPI: `#507`/`#591` cross-table rule-c GC6I caller namespace fix; `#464` DerefOf SuperName/raw container and OpRegion arithmetic TermArgs; `#477` lenient rescan; `#521` GPU-marked fallback past bare `_ADR=bus<<16`; Rust/Python regressions aligned.
- **Tools and docs**:
  - **`ssdiag` 0.9.16**: adds Pascal/10-series (GP100/102/104/106/107/108, `0x130..0x13f`) read-only full scan: key PTOP/ENUM/FECS/PGC6/PLM/GPCCS, topology/OPT status, 704-entry `NV_FUSE` catalog (`0x21000..0x21f54`; write-only `FUSEWDATA 0x2100c` is not read; `OPT_PRIV_SFK_*`/`PDI_*` are redacted; `0xbadf5108`/`0xbadf510c` poison buckets) and Pascal core TPC matrix; Pascal `--fuserows`/`--reapply` refuse with zero writes. Includes `#472` ECAM MEM-decode diagnostics/rescue, `#522` FPB vector snapshot/restore, `#492` upstream ECAM non-PCI devnode stop, `#484` OVR pnputil output capture/PnP polling, TPC-mask readability gating, S3/plain re-init warnings and `--redact-local`.
  - **`diag-unlock.py`**: full Linux OVR transaction parity (`--ovr-race` Windows parity, `--ovr-auto`, `--all-cards`), lifecycle safety/verification hardening, 32-bit little-endian ctypes MMIO fix, Pascal read-only scan/TPC matrix aligned with ssdiag.
  - **`falcgen` 0.3.4**: PR #479 write-tail cleanup and GA102 AON golden repin (`synth_six_ga102` / `synth_ga102_pivot` dynamic SE mutex 3 release and clean `0x81EE` exit); 0.3.3 goldens and entry semantics preserved.
  - **Docs**: `docs/` reorganized into `archive/`, `development/`, `research/` with indexes; added `tools/check_docs_links.py` and CI link-check baseline, `tools/gen_wiki_gpu_lookup.py`; added `docs/rebar-routes.md`, Pascal GP104 research docs/fuse catalog, OVR `tx.ini` guides, English/Russian/Turkish indexes and extensive evidence archives; `tflops-ceiling.html` gained an unlock capability table and core-unlock toggle.

## 2. Safety boundaries and known limitations

- **GA102 42-write AON golden and `ecc`/`msix`/`rebar_cap`/`sriov` are experimental**: the 42-write chain is UNPROVEN on silicon; it only opens PLM gates and pre-writes SS/Quadro/witness, never functional values; `ecc` is measured only on GA102/GA104M (other GA10x dies unverified per card; Ada deferred); `rebar_cap`/`sriov` are single-card GA10x measurements (32G boot untested; stock Open-RM vGPU path NULL-derefs); all arms default OFF and require explicit `tx.ini` plus readback.
- **Cross-family `rebar_route = auto` fallback is not yet individually field-triggered**: the `config` route itself is hardware-validated on TU106 (including S4); auto family resolution, zero-write config-probe skip and same-reset `xve_pair -> cya_cfg` fallback are covered by `txini` unit tests and diag/tx builds; verify per-card in logs. Default remains `xve_pair` (SBR preserved for old sticks); after `config` is selected, no same-boot switch to an SBR route occurs.
- **`rebar_realloc = auto` / `best-effort-with-reclaim`**: reclaim escalation happens only before any write; once Stage B writes start, failures use whole-transaction readback-verified rollback/halt and never retry another tier in the same boot. Multi-hop bridge chains and reclaim have limited hardware coverage; verify `_CRS`/GCD/bridge topology and `rebar_place_at` applicability first.
- **PR #602 sibling preservation**: validated on B450 AORUS M/RTX 2080 and Z390/RTX 2070 SUPER; the auto/reclaim adaptation is a post-merge fix and needs per-platform log confirmation. When BAR1 is already below 4 GiB or downward space fails GCD/CRS/occupancy checks, the log keeps the stock relocation plan.
- **Pascal read-only scan is not an unlock tool**: `ssdiag`/`diag-unlock.py` only collect GP10x topology/fuses; the GP104 research record (`docs/pascal-gp104-status.md`) shows the GTX 1070 GPC2 GPCCS IMEM hardware fault, no SM unlock, no L2 expansion and no Turing/Ampere-style issue-rate lock; never treat `OPT_*_DEFECTIVE=0` as a health proof or auto-force whole-GPC unlock from it.
- **General constraints**: all unlock/ReBAR/ECC/PLM/ACPI/fuse-shadow state is volatile and replayed each boot; S3 resume bypasses the UEFI loader (ReBAR/unlock are volatile — use `rebar = 0/0` or S4); after STOP/exception/unverified restore, never retry in the same session — fully power off and boot normally; no persistent ESP/VBIOS/NVRAM writes; restore the previous `BOOTX64.EFI` and remove new `tx.ini` keys to roll back; this is a pre-release, not recommended as the sole stable dependency.

## 3. Verification and build artifacts

- **Host tests**: `cargo xt --offline --locked` -> **805 passed / 0 failed / 1 ignored** (devid, ReBAR route/placement/reclaim, ACPI, GOP, Turing TPC/Pass 2, etc.).
- **Detached tools**: `falcgen` 50 passed / 34 ignored; `ssdiag` 189 passed (also 189 with `--features throttlestop`); `pe-sbat` 22 passed; all with `--locked`.
- **Python**: `python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` -> **335 tests OK**.
- **Docs**: `python tools/check_docs_links.py` -> 576 markdown files, 0 new broken local links/anchors, 2 known pre-existing.
- **EFI build gates**: `cargo efi` -> read-only exit 2; `--features diag` -> exit 3; `cargo efi-tx` -> exit 0 (all `check_efi.py` checks pass); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line); `bash -n release/make-usbroot.sh` and PowerShell AST parser pass; maker copy-safety bash/PowerShell tests pass.
- **Release preparation**: automated verification performed zero GPU writes; hardware facts come from archived external reports and the local latest-EFI test log.

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc8` | TX gated transaction build (2,215,424 B; auto ReBAR route/realloc, PR #602 sibling preservation, GA102 42-write support, devid_swap, Turing TPC) | `cac3d08f2389c835d1129c3dbf61b3acbfccf23f5ec08973bc87dd77bf32ceac` |
| `BOOTX64.EFI.readonly.2.3.0-rc8` | Read-only negative-control build (728,064 B) | `e28644546d828f1771cfc2961d76a4f9ca710b4a162b417a1f91474551ba27c7` |
| `nv-uefi-unlocker-v2.3.0-rc8.zip` | Bundle (8 members; `EFI/BOOT/BOOTX64.EFI` is the TX build; 1,916,962 B) | `8db401af803b3cb2959b07609f132f9182cb1316f2fdf25b0fcd1a74f23aaf40` |
| `ssdiag-x86_64-windows-0.9.16.exe` | In-OS diagnostic (1,063,424 B; Pascal read-only full scan/TPC matrix, ECAM/FPB fixes) | `c1f7446339df1240cf57c5010715fffb1608b65be4996b5d1b447a79d5c2cb0e` |
| `diag-unlock.py` | Linux in-OS diagnostic script (584,538 B; full Linux OVR transaction and Pascal read-only scan) | `8b9d915feaf8f6cf4a2424806b76ca5e1a9712b5c1ee6ea3c481f0d28fce504c` |
| `falcgen-x86_64-windows-0.3.4.exe` | falcgen Windows release binary (611,840 B; PR #479 tail/golden repin) | `b8148a9fc7592d1a9a0024e64f847f998c13a97137fe04428eab545d9dc2ef63` |
| `falcgen-x86_64-linux-0.3.4` | falcgen Linux release binary (836,536 B) | `f030f2b415a353589bb9f4b68931c53ec347cd968410737800de0058097348e0` |
| `SHA256SUMS.2.3.0-rc8` | Checksums for the assets above (655 B) | `71c5b515be098b444e2485595f29fc37311e149b46bc6577e84106f482f2d35f` |

The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and `sha256sum -c SHA256SUMS.txt` passes after extraction. The zip's `assets-x86_64-windows.exe` (676,352 B, `1ea09430…`) and `assets-x86_64-linux` (1,097,608 B, `679788aa…`) were rebuilt from rc8 sources; the README version badge is updated to rc8.

## 4. Usage and boundaries

- **Recommended defaults**: ReBAR still defaults to `rebar_route = xve_pair` (requires SBR); explicitly set `rebar_route = auto` for automatic route selection and `rebar_realloc = auto` for automatic placement; `rebar_force` keeps diagnostic semantics and never falls back. Turing config-space route can be selected explicitly with `rebar_route = config` (no SBR, no BAR0 XVE — useful on SBR-sensitive platforms).
- **30-series AON users**: to use `ecc`/`rebar_cap`/`sriov` etc., build the stick with `-Ga102Payload aon-all` / `--ga102-payload aon-all` (SHA-256 `136f4a1d…`, UNPROVEN) and enable the relevant arms explicitly in `tx.ini`; verify by readback and do not treat it as the default conservative golden. The default 1-write golden `2a0aa1f8…` is unchanged.
- **In-OS verification**: on Windows use release asset `ssdiag-x86_64-windows-0.9.16.exe`; on Linux use `diag-unlock.py` (`python3 diag-unlock.py`; root required for read-only BAR0 access). After ReBAR success expect `REBAR-ROUTE-AUTO: selected ...`, concrete `REBAR-CONFIG: ... verified` or XVE pair readbacks, `PRESERVE-SELECT` lines, and a matching BAR1 capacity change in Windows/CUDA; after hibernate/S4 resume, replay the loader and verify again.
- **Rollback**: restore rc7 or the previous `BOOTX64.EFI`, remove new `rebar_route`/`rebar_realloc`/`devid_swap`/`ecc`/`msix`/`rebar_cap`/`sriov`/`acpi_widen_map` keys from `tx.ini`; no ESP/VBIOS/NVRAM changes were made. On STOP/exception/unverified restore, fully power off and do not retry in the same session.
