# THERM 块寄存器记载（`0x0002xxxx`）与证据分级

> 2026-12-31。本文记录一次核对：外部 Ampere 回复称 `0x00020324..0x000203b4` 是
> “硬件热关断、温度传感器校准、温控降频和 Power Brake”，并称 PG199 本身没有 NVML
> 功耗墙。核对主仓、`docs/evidence` 与 `reference/`（`open-gpu-kernel-modules`、
> `envytools`、`cmp170hx`、`nvdriver`）后：**没有完整的逐寄存器记载支持该整段归类**；
> 可核实到的具体名字主要是 `NV_THERM_VID0_PWM_*`（VID PWM 电压控制）与温度读取寄存器。
> 未核实部分列在 §3，不得当成已证事实引用。

## 1. 有来源/实测的寄存器

| BAR0 偏移 | 名称 | 语义与证据 |
|---:|---|---|
| `0x000200bc` | `NV_THERM_I2CS_SCRATCH` | Hopper/Blackwell 公开头文件里的 THERM 寄存器（`RW-4R`）。公开 `open-gpu-kernel-modules` 只在 Hopper/Blackwell 下带 `dev_therm.h`，Ampere 没有公开同名完整 THERM 头；证据：`reference/open-gpu-kernel-modules/src/common/inc/swref/published/hopper/gh100/dev_therm.h:26` |
| `0x000200f8` | `NV_THERM_TEMP1_SENSOR_TSENSE_0` | 单传感器温度读取；`sensor_idx != 0` 返回 `0x56`（NOT_SUPPORTED），`(raw >> 29) & 3 == 0` 返回 `0x40`（INVALID_STATE）。证据：`reference/nvdriver/src/nvidia/src/gpu/thermal_power.rs:13-15,57-68`（对 580.178.04 `_nv059301rm` 的注释） |
| `0x00020324` | `NV_THERM_VID0_PWM_PRIV_LEVEL_MASK` | **VID0 PWM 的门（PLM），不是热关断寄存器本身。** GV100 实测读回 `0x0000008f`：读 L0–L3，写仅 bit7=Level 3（HS-only）；因此 CPU L0 与 PMU SEQ L2 对 `0x20340/0x20344` 的写都被挡住。证据：`reference/nvdriver/reports/perf-optimization-log.md:180-182`。注意这是 **GV100 证据**，Ampere 未单独复测 |
| `0x00020340` | `NV_THERM_VID0_PWM_0` | VID0 PWM **period**，位域 `[11:0]`；GV100 stock 周期 `0xa0`。证据：`reference/nvdriver/src/nvidia/src/gpu/gv100_p0_boost.rs:18-25`、`src/nvidia/kernel/pmu_bringup.rs:3364,3376`、`reports/perf-optimization-log.md:41` |
| `0x00020344` | `NV_THERM_VID0_PWM_1` | VID0 PWM **duty**，位域 `[11:0]`，bit31 = trigger；GV100 上由 PMU 写来调压。证据同上；另见 `reference/nvdriver/reports/perf-optimization-log.md:181-182` |
| `0x00020400` | `NV_THERM_TEMPENC_TEMP_FIXED_POINT` | on-die 温度编码，bits `[8:0]` = °C（GV100 注释）；另 `NV_THERM_I2CS_SENSOR_00` 亦指 `0x20400`。证据：`reference/nvdriver/src/nvidia/src/gpu/gv100_p0_boost.rs:24`、`src/nvidia/src/rmapi/gpu.rs:2460` |
| `0x00020460 + i*4` | `NV_THERM_TEMP1_SENSOR_TSENSE(i)` | 多传感器温度读取。解码（580.178.04 `_nv059300rm`/`_nv059302rm`/`_nv059303rm`）：bits `[16:3]` 为 signed 14-bit fixed-point（9.5°C）；Turing/Ampere 要求 bit30 置位，Ada/Hopper/Blackwell 要求 `bits[30:29] != 0`。证据：`reference/nvdriver/src/nvidia/src/gpu/thermal_power.rs:9-47`、`src/nvidia/kernel/rmapi_engine.rs:1923-1927` |

> 以上 `nvdriver` 是第三方逆向 580.178.04 的参考仓（`QuixiAI/nvdriver`），不是 NVIDIA
> 官方头文件；其中 `NV_THERM_VID0_PWM_*` 的硬件实测在 GV100（Tesla V100）上完成，
> 只能作为 Turing/Ampere 同偏移的线索，不能替代逐卡读回。

## 2. GA102 THERM 块 FLR 存活普查（只到范围粒度）

- `docs/evidence/issue169-2484-zotac-ga104-probes-1230/comment-8199533223.md:53`：
  `THERM: 0/22 survived (0x20324..8c0, incl. 8× 0xffffff88 L3-R/W PLMs)`。
- `docs/evidence/issue169-2484-zotac-ga104-probes-1230/comment-8204458122.md:73`：
  `THERM (0x20324..8c0, incl. 8 RBLK) | 22 | 0 | 0/8 RBLK survived`。

这组证据只说明 GA102 的 THERM 域有一批 PLM（普查窗口 `0x20324..0x8c0`），并且
22 个被打开的 PLM 在 FLR + Linux 驱动加载后全部回锁（8 个 `0xffffff88` 读阻断型
PLM 也是 0/8 存活）；**没有逐个寄存器的功能命名**。

## 3. 尚未证实 / 不得当定论的线索

1. **“`0x20324..0x203b4` = 硬件热关断、温度传感器校准、温控降频和 Power Brake”**
   - 本次核对的仓库、证据和参考源码中，**没有**这份逐寄存器映射表。
   - 能对上的具体寄存器是 `0x20324`（VID0 PWM PLM）与 `0x20340/0x20344`（VID0 PWM
     period/duty）——属于**电压/VRM PWM 控制**，不是热关断或温度校准。
   - `0x20328..0x2033c`、`0x20348..0x203ac`、`0x203b4` 在已核对资料中缺少公开
     Ampere 头文件或硅上读回命名；若后续从私有寄存器头/实测得到名字，再逐条补入
     §1，不能把这条外部说法直接提升为事实。

2. **不要把 `0x203b0` 误当 BAR0 热寄存器**
   - `reference/nvdriver/src/nvidia/src/gpu/pmu_pmgr.rs:10,36` 中的
     `SS_OFF_PWR_DEVICE_SET = 0x0002_03b0` 是 PMU **super-surface 偏移**
     （`PWR_DEVICE` classId `0x28` 的命令数据），不是 BAR0 MMIO 的 THERM 寄存器。
     地址数字恰好重叠，切勿混用。

3. **`HW Thermal Slowdown` / `HW Power Brake Slowdown`**
   - 在 `reference/cmp170hx/docs/hardware/thermals.md:73` 只作为 `nvidia-smi`/NVML
     的 throttle event reason 名称出现；本地没有把它们映射到 `0x203xx` 地址的记录。
   - 该文档同一节摘录的 170HX 驱动报告限制为：GPU Shutdown `98 C`、Slowdown `95 C`、
     Max Operating `85 C`（`reference/cmp170hx/docs/hardware/thermals.md:65-67`）——
     这是驱动面向的限制值，不是寄存器定义。
   - 若要建立事件原因到寄存器的对应，需要 Ampere 的 THERM 寄存器头或带位域解释的
     实测读回（例如拉高温度/构造 throttle 条件并逐地址对比），不能靠地址猜测。

4. **`0x20340/0x20344` 的未测风险**
   - `reference/cmp170hx/docs/hardware/power-delivery.md:159-183` 将两者记为 VRM
     duty-cycle 寄存器并明确：从未在解锁器或其 12 个分支快照中出现、从未实测；
     运行期重放 devinit 时写错值可能把 VRM 推过 `1.3 V`（同文件 `:253`）。
   - 解锁器不写这三个地址；在无 Ampere 写后读回和电压/功耗安全验证前，不应加入
     任何 payload 或 `ssdiag` 写路径。

5. **PG199**
   - 本仓无 PG199 记录。`reference/cmp170hx/docs/hardware/board-and-variants.md:132-142`
     只记：PG199 是 NVIDIA DRIVE A100（A100D）**SXM2** 模块，PCI `10DE:20BB`，不是
     170HX 板卡；“No PG199 unlock exists”。
   - “PG199 本身没有 NVML 功耗墙”这一表述在已核对资料中**没有出处**，暂列为待核实。

## 4. 核对范围

- 主仓：`docs/`、`docs/evidence/`、`tools/`、`loader/`（搜索 `0x20324..0x203b4`、
  `THERM`、`Power Brake`、`HW_SLOWDOWN`、`PG199`）。
- 参考仓：`reference/open-gpu-kernel-modules`、`reference/envytools`、
  `reference/cmp170hx`、`reference/nvdriver`（忽略 `generated/` 与二进制 bindata）。
- 结论：§1 是当前可引用的已证/有源码注释条目；§3 是待核实线索，不构成事实。
