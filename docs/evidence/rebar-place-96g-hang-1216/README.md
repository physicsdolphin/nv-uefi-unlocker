# Stage B 钉池反例：Z170-A `rebar_place_at = 96GB/64GB` 在 GOP console 绑定时硬挂死（2026-12-16）

测试目标：验证新人类可读尺寸输入 `rebar_place_at = 96GB/64GB`（以及
非 2^n base 96 GiB 是否能工作）。结论：**解析/规划/配置读回全部通过，
但 96 GiB 落在该机 host 高 MMIO 解码池起点 128 GiB 之下，首次真实
访问 BAR1/framebuffer 时硬挂死**。这是一次“钉错池”的反例，不是
Stage B 写入路径回归。

## 配置与二进制

- 机器：Z170-A + RTX 2070（TU106 `10de:1f07`，`01:00.0`；4×16 GiB RAM）。
- 二进制：v2.2.4-place.6（built 2026-12-16 17:06:40），sha256
  `ad396b0341d6f787aab6ba0420e4a7fb896c870d0364de7e953cd7d40d707fd8`。
- `H:\tx.ini`（`tx.ini.96g`，与成功明交棒盘仅 `rebar_place_at` 一行不同）：

```ini
i_know_what_i_am_doing = 0
output = normal
wpr = small
rebar = 15/9
rebar_place_at = 96GB/64GB
rebar_then_tx
rebar_gop
reconnect = on
preserve_log
flush_lines = 1
acpi_patch = scan
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```

## 日志事实

两次上电尝试（`serial-place6-96g-hang.log`、`serial-place6-96g-hang-attempt1.log`）
都在同一行后停住：

```
[6213ms] NATIVE-GOP: verified GOP child Handle(0x36cca818) (3840x2160) after 0 probe(s)
```

下一句 `NATIVE-GOP: console rebound to the native GOP child` 从未出现。
对照成功轮 `../rebar-place-bench-1216/serial-place5-bright-32g.log`：
同一行之后约 538 ms 出现 `console rebound` → `complete (display path verified)`
→ `rebar_then_tx` → 解锁事务 → 链载 bootmgfw。

之前的所有 Stage B/XVE 步骤均“全绿”：

- 解析：`96GB/64GB` → ceiling `Window { start: 103079215104,
  end: 171798691839 }` = `[0x1800000000, 0x27FFFFFFFF]`（96 GiB–160 GiB）。
- 规划：32 GiB 孔径（`0x800000000`）放在 ceiling 内最低 32 GiB 对齐空洞
  `0x1800000000`（96 GiB = 3 × 32 GiB，对齐合法；base 非 2^n 也被接受）。
- 扩窗：父口 PF 窗口 `[0x1800000000, 0x20020fffff]`
  = 96 GiB – 128 GiB+32 MiB−1；兄弟 BAR 重定位
  `0xd0000000→0x2000000000`、`0xd2000000→0x2002000000`、
  `0xd2040000→0x2002040000`。
- 写读回：bridge window / 3 sibling BAR / BAR1 / GPU cmd / bridge cmd
  逐项读回 OK；`BAR0[0]` PMC_BOOT_0 见证 `MMIO alive`；
  `placed base=0x1800000000 ... contained=true`。
- XVE pair：`0x88610` advertise 读回 `0x00000c80` OK，`0x88bc0` select
  size_idx 15 读回 `0x00000f01` OK，`SELECTOR RESULT ... written and
  readback-verified`。
- `rebar_gop`：ROM 解压 / LoadImage / StartImage / DriverBinding
  Supported+Start / `verified GOP child (3840x2160)` 全部成功。

现场现象：GOP 重建瞬间硬挂死，屏幕有背光，Ctrl+Alt+Del 无效；完全断电
恢复。

## 根因

1. **Z170-A 的 host 高 MMIO 解码池是 `[0x2000000000, 0x3000000000)`**
   （128 GiB 起 64 GiB），这是此前 `128GB/64GB` 台架实锤使用的
   `ssdiag --platform-window` / 资源树 Large Memory Range 实测池。
   loader 内存图显示 RAM 顶在 `0x1080000000`（约 66 GiB）；66–128 GiB
   之间没有主机解码。
2. `96GB/64GB` 把 pin 范围起点放在 96 GiB，位于 128 GiB 解码池起点之下。
   `plan_placement` 在 ceiling 内取最低的 32 GiB 对齐空洞，于是 BAR1
   32 GiB 孔径落在 `[0x1800000000, 0x1FFFFFFFF]`（96–128 GiB），整整
   32 GiB 全部在主机未解码区；只有窗口尾部的兄弟 BAR（128 GiB 起）
   落在已解码区。窗口跨在解码边界上，但 32 GiB 活动孔径本体在洞外。
3. **为何之前步骤没抓住**：
   - 配置空间读回只证明寄存器写入落地，不证明 CPU root complex 会转发
     该地址的 MMIO；
   - `witness()` 只读 BAR0 (`0xde000000`)，证明 GPU 仍活在原低地址，
     不证明新 BAR1 可被 CPU 访问；
   - `rebar_place_at` 是操作者断言；当前 loader 的 EFI 探测面只看
     root-bridge 描述符的当前分配（288M + 256M）与静态 `_CRS` 模板，看不到
     主机高窗容量，规划器按信任执行。**注意不是 EFI 原理上无法知道**：
     反汇编本机 ACPI dump 可见 `PCI0._CRS` Method 把 QWordMemory `_Y1E`
     的 M2MN/M2MX/M2LN 写成 `M64B/M64L`（来自 SSDT-01 `SANV` OpRegion
     的 SystemMemory 字段，byte offset 0xd7/0xdf → `0x3E43C42F`/
     `0x3E43C437`）；Windows 的 Large Memory Range 正是来自这个描述符。
     只是当前 `reswin::crs` 不执行 AML Method，所以没有取到它；
   - `rebar_gop` 的 StartImage/`verify_gop_child` 只启动驱动/读 GOP 模式
     信息，尚未触碰 framebuffer；真正的首次 BAR1/framebuffer 访问发生在
     `boot::connect_controller(child, ...)` 绑 console 栈（GraphicsConsole
     等）时，因此硬挂点精确落在 `verified GOP child` 与 `console rebound`
     之间。
4. **对照成功轮**：place.5 成功轮 `rebar_place_at = 0x2000000000/0x1000000000`
   （128–192 GiB）在相同代码路径、相同 `rebar_gop` 下完成 `console rebound`
   并进 Windows。place.6 相对 place.5 对本配置的行为路径相同（仅 txini
   尺寸输入、rebar_fit 移除、rebar_force 语义），非回归。

## 对“不知道的机器怎么设置”的结论

- `rebar_place_at` 是**操作者断言的 host 解码池**，不是任意地址/容量猜测；
  它的 base/len 必须完整落在该机真实主机解码的高 MMIO 窗口内，且建议
  `base` 从该窗口起点开始（或从窗口内已解码且对齐的起点开始），不要
  把解码池外的低地址包进 ceiling——planner 会优先选 ceiling 内最低对齐洞。
- 解析器接受非 2^n base/len 只表示“格式/对齐层面允许”，**不代表任意
  地址可用**；96 GiB 虽然 32 GiB 对齐，仍然因主机不解码而挂死。
- 未知机器的安全阶梯：
  1. 不动 ReBAR 或只用 `rebar_place`（move 档、零桥写，限制在固件
     已分配的父口窗口内，天然在已解码区）；
  2. 需要扩窗时先用 `rebar_expand`（自动源只取 EFI root-bridge 描述符/
     High 置信 `_CRS`，保守且读不到就拒绝）；
  3. 确需 pin 时，只在**该机 Windows 内**实测：设备管理器 → PCI Express
     根复合体 → 资源 → Large Memory Range 的起点/长度，加
     `ssdiag --platform-window` 核对父桥窗口/占用/fit；写该机自己的
     base/len（Z170-A 的正确值是 `128GB/64GB` 或
     `0x2000000000/0x1000000000`）。
  4. 若没有 >4G Large Memory Range 或根口无 64-bit PF 窗口：不要 pin，
     Stage B 无法凭空造出主机解码；改用 BIOS/固件路线或关闭 ReBAR 臂。

## 文件

- `serial-place6-96g-hang.log` — 第 2 次上电（当前 `loader.log`，44551 B）
- `serial-place6-96g-hang-attempt1.log` — 第 1 次上电（preserve-log 保留，44509 B）
- `tx.ini.96g` — 失败配置快照（229 B）
- `raw/owner-report-20261216-96g.txt` — owner 现场报告原话
- 成功对照：`../rebar-place-bench-1216/serial-place5-bright-32g.log`

## 后续更新（2026-12-16，v2.2.4-place.7）

本档记录的是 place.6 当时的事实：当时 loader 只做静态 `_CRS` 模板解析
（`PLATFORM-ACPI: Medium/None`）。之后已新增只读 AML 求值器
`loader/src/acpi_crs_core.rs`：复用旁边 ACPI 扫描器，在 EFI 阶段对根桥
`_CRS` Method 求值（以 Windows `OSYS=0x07DF` 覆盖读取、不写 NVS），可解析
SSDT-01 SANV 的 `M64B/M64L` 并产出 `[0x2000000000, 0x3000000000)` 的 High
置信高窗池，交由 `rebar_expand` 自动 ceiling / 预检使用；见
[`../../platform-window-preflight.md`](../../platform-window-preflight.md) §9 C1。
本反例的教训不变：`rebar_place_at` 若手工钉池，base/len 必须完整落在实测
主机解码池内。
