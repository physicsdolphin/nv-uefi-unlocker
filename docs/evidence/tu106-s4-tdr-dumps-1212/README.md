# TU106 S4 挂死的 5 份 minidump：同一 TDR 复位失败签名（2026-12-12）

> 原始 `.dmp` 不纳入 git（Windows 二进制/dump 纪律）。本档只保留元数据、
> SHA-256、符号化栈和反编译地址；分析用的副本在 `D:\tmp\s4-dumps\`。

## 结论先行

1. **5 份 dump 全部是同一个签名**：
   `VIDEO_TDR_FAILURE (116)`，`Arg2 = nvlddmkm+0x198be40`，
   `Arg3 = 0xC000009A`（STATUS_INSUFFICIENT_RESOURCES），`Arg4 = 4`。
   TDR context 的 `TimeoutReason`（Arg1+0x10）五份全是 **9 =
   TdrEngineTimeoutPromotedToAdapterReset**：引擎超时被提升为适配器
   复位，随后复位失败。字段含义见
   [Microsoft 0x116 文档](https://learn.microsoft.com/en-us/windows-hardware/drivers/debugger/bug-check-0x116---video-tdr-failure)。
2. 栈全部是 dxgkrnl 的 TDR 复位 worker：
   `TdrBugcheckOnTimeout` ← `ADAPTER_RENDER::Reset` ← `DXGADAPTER::Reset`
   ← `TdrResetFromTimeout`。**minidump 里没有原始挂死线程的栈**。
3. `nvlddmkm+0x198be40` 在 IDA 里不是“挂死的业务函数”，而是一个
   **CFG dispatch thunk**：
   - RVA `0x198be40` → `sub_14198BE40`：`mov rax, qword_1413BBDD0;
     jmp __guard_dispatch_icall`；
   - `qword_1413BBDD0` 由 `sub_1461E5F80` 初始化为
     `sub_141887B90`（RVA `0x1887b90`）；
   - `sub_141887B90` 走 `sub_1418A3890` → `sub_14196EC80`，后者是
     **TDR restart/reinit 路径**（内部有 `TDRTestTimingRecordRestart`），
     在若干失败分支返回 `0xC000009A`。
   - 该 thunk 是 `sub_1461E4E20` 建的 191 项 dispatch 表第 33 项；
     按 WDK DDI 顺序落在 `DxgkDdiResetFromTimeout` /
     `DxgkDdiRestartFromTimeout` 一带（具体槽位名待与 WDK 结构逐项对齐）。
4. 因此这 5 份 dump 证明的是：**GPU 超时后，nvlddmkm 的 TDR 复位/重启
   路径也失败，最终 0x116**；它们**不包含**“为什么会超时”的原始现场。
   `0xC000009A` 是 restart 路径自己的失败码，不等同于系统内存不足。
5. 16:43 的 dump 属于 **rebar-5**（单 ReBAR 休眠 → 单 SS 恢复）：
   dump 写入 `16:43:54`，BugCheck 事件 `16:43:57`，debug session time
   `16:43:13`，System Uptime `0:12:43` → 该 OS 会话从 `16:30:30` 开始，
   正是 16:30 冷启动那一轮。**16:50 的 rebar-6 没有 dump**：它是硬挂死，
   TDR 没有走完/没有触发 bugcheck，和 rebar-5 的终态不同。
   **2026-12-13 rebar-7（WSL/GPU-PV 后）也没有 dump**，同样是硬挂死，
   不在这五份内。
6. 事件里 `Windows 无法从休眠状态恢复，错误状态为 0xC0000001` 出现在
   **崩溃后的下一次启动**（16:43:46），是 crash 把 hiberfile 作废后的
   冷启动结果，不是 rebar-5 恢复 boot 的原始死因。

## 五份 dump 对照

| dump | 写入时间 | debug session time | uptime | 推算会话起点 | 对应实验（按时间/现场） | 恢复操作 |
|---|---|---|---|---|---|---|
| `121226-10859-01.dmp` | 05:36:07 | 05:34:55 | 14:55:22 | 前一日 14:39 | 05:34 轮（早于 rebar-1 归档；无对应 loader log） | 未归档 |
| `121226-10484-01.dmp` | 05:47:52 | 05:47:11 | 0:03:05 | 05:44:06 | rebar-1 05:47：SS+ReBAR 休眠 → `rebar=read + rebar_then_tx + reconnect=on` | read + TX + bright |
| `121226-10421-01.dmp` | 06:00:00 | 05:59:18 | 0:02:29 | 05:56:49 | rebar-2 05:59 轮（与 05:59:45 纯 read 日志同轮；秒级顺序需现场对齐） | read-only / 纯 read |
| `121226-10906-01.dmp` | 06:08:06 | 06:07:37 | 0:03:50 | 06:03:47 | rebar-3 06:07：单 ReBAR 休眠 → 纯 read | 纯 read |
| `121226-10640-01.dmp` | 16:43:54 | 16:43:13 | 0:12:43 | 16:30:30 | rebar-5 16:43：单 ReBAR 休眠 → 单 SS | `rebar=read + rebar_then_tx` |

> 推算会话起点 = debug session time − uptime；只用于对齐，不当作精确
> 时钟。`10859` 的会话起点在前一日，说明它不是本轮新建会话，可能是
> 首轮/更早的挂死。

五份 `_TDR_RECOVERY_CONTEXT` 的 `TimeoutReason`（Arg1+0x10）均为
`9 = TdrEngineTimeoutPromotedToAdapterReset`；`pAdapter`（+0x20）与
`DbgOwnerTag`（本 build 在 +0x70）均指向同一个 nvlddmkm 复位 thunk。
这说明五次的 TDR 类型也一致，不只是 bugcheck 参数一致。

## 共同栈

以 `10640` 为例（其余四份逐帧同形，仅 KASLR 地址不同）：

```text
nt!KeBugCheckEx
dxgkrnl!TdrBugcheckOnTimeout+0x101
dxgkrnl!ADAPTER_RENDER::Reset+0x12d
dxgkrnl!DXGADAPTER::Reset+0x58a
dxgkrnl!TdrResetFromTimeout+0x15
dxgkrnl!TdrResetFromTimeoutWorkItem+0x22
nt!ExpWorkerThread+0x29f
nt!PspSystemThreadStartup+0x5a
nt!KiStartSystemThread+0x34
```

`SYMBOL_NAME: nvlddmkm+198be40` 是 `!analyze -v` 从 bugcheck 参数里
拿到的“responsible driver”地址，不是栈帧；栈里没有 nvlddmkm 帧。

## IDA 映射

`nvlddmkm.sys` 621.01 IDB，imagebase `0x140000000`：

```text
0x198be40  sub_14198BE40   mov rax, qword_1413BBDD0
                           jmp __guard_dispatch_icall
0x13bbdd0  qword_1413BBDD0 -> sub_141887B90   (由 sub_1461E5F80 初始化)
0x1887b90  sub_141887B90   TDR restart 包装层
             -> sub_1418A3890(qword_1413BBA70, a1)
             -> sub_14196EC80   TDR restart/reinit 主体
```

`sub_14196EC80` 里的关键失败分支：

```c
v17 = (*(... + 888))(a1);
if ( (*(... + 184))(v17) ) {
    if ( sub_1418A90F0(a1) ) { ... }
    else { ...; v10 = 0xC000009A; }   // restart/reinit 失败
} else {
    ...; v10 = 0xC000009A;            // 引擎/对象状态不满足
}
```

也就是说，`Arg3=0xC000009A` 更像是 **restart 路径无法重建引擎/资源状态**
的返回值，而不是“系统真的没内存”。具体是哪一条分支，minidump 没有
足够内存/寄存器，需 live dump 或加日志。

## 对机制的约束

- 五份 dump 的终态一致：**TDR 超时 → nvlddmkm restart 失败 → 0x116**。
  这不是“Windows 登录界面普通死锁”，而是显示引擎超时后的恢复失败。
- 五份覆盖了不同恢复操作（read+TX+bright、纯 read、SS-only），终态
  却相同；说明**原始触发可以不同，最后的公共路径是 GPU 复位不可恢复**。
  这与“S4 resume 的 BAR1 形状不一致把显示引擎带进坏状态”一致，但
  minidump 不能单独证明触发点。
- 16:50 rebar-6（单 SS → 单 ReBAR）**无 dump**：说明它没有走到
  TDR 复位失败这条路径，可能是更彻底的硬挂死/中断关闭，或断电前
  TDR 尚未完成。两种终态要分开记录，不能都叫“同一个 hang”。

## 下一步

1. **拿原始挂死线程**：minidump 不够。需要 live kernel dump
   （`LiveKernelReports` / `!analyze -hang` / `!stacks`）或完整
   kernel dump；最好在 TDR 触发前用 NMI/键盘强制转储，抓
   nvlddmkm 正在等待的栈。
2. **TDR 参数取证**：记录 `TdrWatchdog`/`TdrLimitCount` 等注册表
   现状；本次未改。若能把 `Arg4=4` 与 dxgkrnl 的 TDR 类型对齐，
   可确认是引擎超时还是电源转换超时。
3. **对照 16:50 无 dump 轮**：单独记录它是否真的没有 TDR 事件；
   若没有，说明恢复操作不同导致“硬挂死 vs TDR 失败”两种终态。
4. **不要用 TDR 复位当 workaround**：五份 dump 已证明这条恢复路径
   在本机不可用；workaround 必须避免把 GPU 带进超时状态（形状匹配/
   不跨 BAR1 几何），而不是依赖驱动自愈。

## 证据哈希

```text
83fe65776677099ba591b675fdc9ea568d6ac69286e52fee0f9bd72f29791190  121226-10640-01.dmp
908beacb9410c352229133a3efa61df2ad64e03a060af5d35f2defe7f9f412ab  121226-10484-01.dmp
73c350e9195d806166ae292b8d4d4082ad6a0bd40e9b4be8050d4a1b63a4b77d  121226-10421-01.dmp
3534470d572b71160df7d2cce7b19431748aeac76f29b72d1b707c758a0c0f9b  121226-10859-01.dmp
526a28b7dfb0fcc58f2dc017454759a992cc6f926f95fcda7259a9f324c24464  121226-10906-01.dmp
```

## 安全

- dump 只读分析；原始 `.dmp` 不入 git。
- 没有改 GPU/固件/ESP/NVRAM；没有在同一挂死会话重试。

## 后续同签名复现（2026-12-26，S3）

2026-12-26 该台架出现一次 **S3 恢复失败**（进入 S3 成功），dump 与上述五份
逐项同签名（`nvlddmkm+0x198be40` / `0xC000009A` / `Arg4=4` /
`TimeoutReason=9`，驱动 SHA-256 `3F8D3349…A8BA2AB4`）。当轮配置为当前
`tx.ini`（`rebar = auto` 8 GiB + `rebar_realloc = best-effort` +
`acpi_patch = all` + SS 解锁），无 TPC-PROBE；业主判断为 **S3 丢 XVE**
（S3 不跑 loader，XVE 页 ReBAR pair 回厂而 Windows PnP 仍 8 GiB BAR1）。
日志/配置/签名见 [tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)。
