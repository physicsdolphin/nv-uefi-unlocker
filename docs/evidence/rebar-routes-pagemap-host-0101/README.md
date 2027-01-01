# ReBAR 分层重构 + #495 页表映射臂：host/sim 验证记录（2027-01-01）

**范围声明：本记录只包含 host/sim 与编译门禁结果，没有任何真机写操作。**
`rebar_route = config`、`acpi_widen_map = direct`、Ampere `rebar_cap` + pair
后置顺序、Ada `sec2_cfg` 都仍需按 AGENTS.md 的门控流程单独实机确认。

## 验证命令与结果

- `cargo xt`（workspace host 测试，排除 loader）：**通过**
  - 新增 `sim/tests/config_access.rs` 7 项：ACPI checksum / XSDT & MCFG 长度形态 /
    MCFG 解析与选择 / 非法条目 / ECAM device-base 边界 / 公共 dword 对照 / 扩展配置
    `0x100` 非全 0 非全 1。
  - 新增 `sim/tests/acpi_widen_map.rs` 9 项：空表 2 MiB 内叶映射与回滚、缺 PML4/PDPT
    自动分配、未对齐边界 4 KiB 叶、只读 2 MiB 大页拆分并保留 U/S、NX、PAT（bit12 ->
    bit7）、只读 1 GiB 大页拆分、已映射可写 no-op、非恒等冲突 fail-closed 且部分改动
    回滚、非法/越界范围拒绝、全窗校验捕获只读/未映射/非恒等叶。
  - `reswin` 101 项（含只读恒等叶仅在 `require_writable=false` 时接受）、`txini` 51 项
    （新增 `rebar_route = config|sec2_cfg`、`acpi_widen_map`、Ada predicate 收紧、
    `requires_sbr` 路由元数据）。
- `cargo efi`：通过；`check_efi.py target/x86_64-unknown-uefi/release/loader.efi`
  判 `read-only build`（退出码 2 为该脚本对只读产物的既定结果）。
- `python tools/qemu_smoke.py --timeout 90`（只读产物）：**PASS**
  - read-only banner / enumerate phase / no-GPU negative control / final line。
- `cargo check --release -p loader --target x86_64-unknown-uefi --features diag`：
  通过（无新增 error；既有 dead-code warnings 仍在）。
- `cargo efi-tx`：通过；`check_efi.py` 判 `TX build (gated artifact)`。

## 代码落点

- 共享 config 访问：`loader/src/config_access_core.rs`、`loader/src/config_access.rs`
  - PciIo 扩展配置（`0x100` 非 0/非全 1）优先，失败回退严格 ECAM：RSDP/XSDT/MCFG
    签名、长度、checksum、segment/bus 范围、目标页 identity+writable、7 个公共
    config dword 与 PciIo 交叉相等、`0x100` 合理性。
- Turing 无 SBR config 路线：`loader/src/tx.rs::run_rebar_config`
  - 写 `0x610`（FB override）→ 读 `0xbbc` mask guard → 写 `0xbc0` select → 读回；
    任一失败沿 `restore_rebar_config_or_halt` 逆序恢复并读回验证，恢复失败停机。
  - 写后再次核对 mask 包含目标档，base marker 复验（失败恢复 config）；oversized
    BAR1 远端只做页表 identity+writable 检查，**不写超出 VRAM 的远端 MMIO**（#558
    22 GB 卡 32 GiB BAR1 场景）。
  - `main.rs` 按 `RebarRoute::requires_sbr()` 调度：`config` 跳过 SBR，旧
    `xve_pair`/`cya_cfg`/legacy `ecam` 保留 SBR；`rebar_route = config` 仅 Turing
    家族，其他家族零写拒绝；`sec2_cfg` 在本构建零写拒绝。
- Stage B 路线解耦：`loader/src/rebar_place.rs`
  - `run_arm(..., probe_bar0, pair)`；config 路线跳过 BAR0[0] 探针，改用 config
    VID/DID 身份校验，其余 containment/MEM decode/BAR1 base/VRAM marker 门控不变。
- 代际 activation：
  - Ampere：`rebar_cap` 失败恢复读回验证 + 恢复失败停机；active pair 且
    `rebar_cap` 存在时在 `main.rs` 延后到 TX 尾，顺序为 FLR → POST-FLR
    `REBAR_CAP` 扩档 → Stage B → XVE pair（要求 `rebar_route = xve_pair` +
    `rebar_then_tx`；否则零写拒绝）。
  - Ada：`supported_by_ada_default_payload` 只允许 `XvePair`；post-unlock stage 增加
    route 守卫；post-pair unlock/PLM 复查改为 fail-closed（返回 `TxError::EIO`
    触发 canonical unwind）。`sec2_cfg` 仅保留显式路线名与零写拒绝占位，**尚未接入
    falcgen `--gate bar1` payload 执行**。
- #495 页表映射臂：
  - `txini` 新增 `acpi_widen_map = off|direct`（默认 off）；`loader/src/config.rs`
    读取。
  - `loader/src/pagetable_core.rs`：4 级 identity+writable 映射规划/修改（2 MiB
    内叶 + 4 KiB 边叶；拆分 1 GiB/2 MiB 大页保留权限/缓存/NX/PAT；非恒等冲突拒绝；
    journal 记录 old/new 与分配页；逆序回滚并逐项读回验证；全窗叶验证）。
  - `loader/src/pagetable.rs`：boot-services 页分配并零化 + identity 可写校验；
    CR0.PG/PAE、CR4.LA57、SME/SEV/TDX（CPUID 0x8000001F / 0x21）、低地址 canonical
    检查；先试 `EFI_CPU_ARCH_PROTOCOL.SetMemoryAttributes` 并全窗重 walk；直接安装后
    BSP CR3 reload + `EFI_MP_SERVICES_PROTOCOL.StartupAllAPs` 全 AP TLB shootdown；
    全窗逐叶校验；失败回滚 PTE、再次 TLB 同步、验证后释放页；TLB/回滚无法确认时
    `Fatal` 由 Stage C 停机。
  - `loader/src/acpi_widen.rs`：`direct` 仅在 route/占用/MTRR/SSDT staging 等预检
    通过后进入映射事务；direct env preflight 在标准接口尝试之前执行；映射事务纳入
    Stage C `Rollback`，失败逆序恢复（DSDT/SSDT/MTRR/mapping）；映射页在成功交棒前
    保留。
- 文档：`docs/tx-ini*.md`、`docs/platform-window-preflight.md`、
  `docs/gate-inventory.md` 已补新键、路由矩阵、Stage C (2) 层状态与未实机边界。

## 已知边界（如实记录）

- `rebar_route = config` 在本记录写作时尚未实机验证；**2027-01-02 后续更新**：
  Z170-A + TU106 `10de:1f07` 已实测通过（ECAM 回退、无 SBR、写读回 + base marker 复验 +
  S4 休眠恢复），见 [tu106-config-route-s4-0102](../tu106-config-route-s4-0102/README.md)；
  Turing 默认仍为 `xve_pair`。
- `acpi_widen_map = direct` 的 host/sim 全绿不等于硅片验证：AP TLB shootdown、
  CPU Arch SetMemoryAttributes 行为、Stage C 消费链均未上台架。
- 直接映射的环境检测按“支持 SME/SEV/TDX 即拒绝不确定情形”fail-closed；AMD 路线
  可能因此更保守。
- Ada SEC2 CYA/CFG 后端仍只是显式路线占位与零写拒绝，未接入 falcgen payload。
- 未执行任何真机 ReBAR/页表写操作；下一步仍需按门控逐项确认后上台架。
