# Tesla T10（TU102）启用 DEFECT TPC：首个 CUDA kernel 即 `CUDA_ERROR_ILLEGAL_ADDRESS`（2026-12-25）

> 风险臂实测：在 TPC fuse-shadow 阶段启用被工厂判为缺陷的 TPC（`DEF` =
> `OPT_TPC_GPCn_DEFECTIVE | OPT_TPC_GPCn_DISABLE_CP` 置位）后，
> `cli-stressor-rs` 连第一个 kernel 都没跑完就因非法访存失败，Windows 侧留下
> `nvlddmkm` Event ID 153 / `GPUID: 100` 记录。本轮是 `all-off` 保护 DEF
> 策略的反面验证：DEF 位对应真实硅缺陷，不能作为可用性能收益。

## 结论先行

- 设备：**Tesla T10**（工具输出：`Compute Capability: SM7.5`，`Video Memory:
  16.0 GB`，CUDA index 0）。ssdiag 只读探针确认 die：
  **TU102（`PMC_BOOT_0=0x162000a1`，`die=0x162`；6 GPC × 6 TPC × 2 SM =
  36 TPC / 72 SM 满 die）**，`GR_TOP0_409604 = 0x08040005`。原厂活动拓扑为
  **28 TPC / 56 SM**，3 个 `DEF` 位置 = `GPC0.TPC0`、`GPC1.TPC4`、
  `GPC5.TPC1`，另有 5 个 TPC 位于整行 GPC-disabled 的 GPC0。
- 操作：按操作者报告，本轮为**开 DEFECT TPC 的风险臂**（清 `DEF` 位）。截图
  矩阵显示启用后活动拓扑 **28→30 TPC（56→60 SM）**，新增活动位正是原厂
  `DEF` 的 **GPC1.TPC4 与 GPC5.TPC1**；GPC0 整行仍 GPC-disabled（其中
  `GPC0.TPC0` 仍标 `[DEF]`）。具体配置是 `all-off-def`/`all-off+def` 还是
  显式位置未随摘录提供，见“缺失项”。
- 现象：`cli-stressor-rs` 的 INT ALU kernel build、verify engine build、
  GPU buffer 生成连续报 `CUDA_ERROR_ILLEGAL_ADDRESS`，正式压测
  `iters=0`、`wall=1.9s` 即以同一错误终止。
- Windows 事件：`nvlddmkm` **Event ID 153**，设备对象
  `\Device\UVMLiteController0x1`，`Error occurred on GPUID: 100`。
- 判读：与“DEF = 工厂测试判死的硅缺陷”完全一致；首个 kernel 即触发且之后
  所有调用连锁失败，是 CUDA context 进入 sticky error 的典型表现，不是压测器
  自身的问题。`all-off` 继续保护 `DEF` 是正确边界。

## 证据文件

| 文件 | 内容 | SHA-256 |
|---|---|---|
| [`stressor-int8-gemm-def-tpc.txt`](stressor-int8-gemm-def-tpc.txt) | 用户粘贴的 `cli-stressor-rs.exe` 完整控制台输出（含两次调用，第一次在 DLL 行后截断，第二次完整），50 行 / 3813 B | `9528c828f64ee5bb8e2522041b4849d7d766f1a2b1c7e782c61ac49f25e3e35e` |
| [`nvlddmkm-event153.txt`](nvlddmkm-event153.txt) | Windows 事件查看器 `nvlddmkm` Event ID 153 原文，10 行 / 554 B | `c0edf6267488ae1d13301361b8dee7575a2f3fd051ee40814205f8be53364f52` |
| [`ssdiag-tpc-stock-28tpc.png`](ssdiag-tpc-stock-28tpc.png) | 同卡原厂/锁定态 ssdiag 一次性 pipeline check 全屏截图：TU102 身份、28/36 TPC（56/72 SM）、3 个 DEF 位置、PLM 全关、`EN_SW_OVERRIDE=0`，1280×712 | `d997dd56343adb4f5a4c117929c2fd5c0817904012688ef44629724d2ca940b9` |
| [`ssdiag-tpc-matrix-def-enabled.png`](ssdiag-tpc-matrix-def-enabled.png) | 启用 DEF TPC 后的矩阵尾部截图：30/36 TPC（60/72 SM），GPC1..5 全 ON，GPC0 整行 disabled（`GPC0.TPC1..5` 仍 `[OFF]`、`GPC0.TPC0` 仍 `[DEF]`），1141×363 | `c38f5a3423e955dc0fb0819903e40e97455e0852b2490f0bc7a0365f1a4c99ba` |

## 复现命令（原样）

```powershell
./cli-stressor-rs.exe --precisions int8 --kernel-types gemm --warmup-iters 0 --burst-iters 5000 --matrix-sizes 4096 --minor-mixture-rate 0 --gpu-generate --cuda-lib-version 13.0 --cuda-lib-mirror tuna
```

关键输出：

```text
[CUDA] versions: driver-api=13000 cublasLt=130002 cublas-cudart=13000 nvrtc=13.0
Warning: INT ALU kernel build failed (INT stress path disabled): backend error: DriverError(CUDA_ERROR_ILLEGAL_ADDRESS, "an illegal memory access was encountered")
Warning: verify engine build failed (ride-on-load detectors disabled): backend error: DriverError(CUDA_ERROR_ILLEGAL_ADDRESS, "an illegal memory access was encountered")
GPU buffer generation unavailable (backend error: DriverError(CUDA_ERROR_ILLEGAL_ADDRESS, "an illegal memory access was encountered")); falling back to host generation
...
INT8         FAIL | iters=       0 | wall=    1.9s | compute=   0.0s | eff=   0% |     0.00 TFLOPS | val_fail=  0 | max_abs=0.000e0 | max_rel=0.000e0
                  first_error: runtime error: backend error: DriverError(CUDA_ERROR_ILLEGAL_ADDRESS, "an illegal memory access was encountered")
                  at: 1.9s
```

## 截图证据读法

### 原厂/锁定态（`ssdiag-tpc-stock-28tpc.png`）

- `TPC die: TU102 (PMC_BOOT_0=0x162000a1 die=0x162; 6 GPC x 6 TPC x 2 SM =
  36 TPC / 72 SM full die)`；`EN_SW_OVERRIDE=0x00000000`，8 扇 PLM 门
  7 CLOSED + 1 UNREADABLE（`XP3G_PLM0=0xbadf1100` 为 OS 读回毒值），
  `FEAT_PLM=0xffffff8f`、`SS0=0x00000000`、`SS1=0x00000006`，属未解锁态。
- 逐 GPC 影子：`GPC0` STATUS/OPT=`0x3f`、DEFECTIVE/DISABLE_CP=`0x01`；
  `GPC1` STATUS/OPT=`0x10`、DEFECTIVE/DISABLE_CP=`0x10`；`GPC5`
  STATUS/OPT=`0x02`、DEFECTIVE/DISABLE_CP=`0x02`；GPC2/3/4 全 0。
- 矩阵：`GPC0` 整行 `[DEF][OFF][OFF][OFF][OFF][OFF]`（0 TPC/0 SM，
  GPC disabled）；`GPC1` TPC4=`[DEF]`（5 TPC/10 SM）；`GPC5` TPC1=`[DEF]`
  （5 TPC/10 SM）；其余 GPC 全 `[ON]`。合计 **28/36 TPC = 56/72 SM**；
  `cuts: 0 active-disable OFF, 3 protected defect DEF, 5 TPC in
  GPC-disabled rows`。

### DEF TPC 启用态（`ssdiag-tpc-matrix-def-enabled.png`）

- 矩阵尾部（上缘从 `STAT_GPC=0x00000001` 起）：`GPC0` 仍为
  `[DEF][OFF][OFF][OFF][OFF][OFF]`（0 TPC/0 SM，GPC disabled）；GPC1..5
  全部 6 个 TPC 均 `[ON]`（各 6 TPC/12 SM）。
- 合计 **30/36 TPC = 60/72 SM**；`cuts: 0 active-disable OFF, 1 protected
  defect DEF, 5 TPC in GPC-disabled rows`。相比原厂多出的 2 个 TPC（+4 SM）
  即原厂 DEF 的 **GPC1.TPC4** 与 **GPC5.TPC1**；这两个位置正好对应上述
  `DEFECTIVE=0x10` / `DISABLE_CP=0x10` 与 `0x02` / `0x02`。

## 判读与边界

1. **DEF 位是工厂测试结论，不是 SKU 分档。** `DISABLE_CP` 的 CP 指 wafer-level
   chip probe；`DEFECTIVE`/`DISABLE_CP` 由晶圆探针的结构测试（scan/ATPG、MBIST
   与不可修 SRAM）及封装后测试积累的缺陷图写入熔丝。`all-off` 的
   `safe = opt_dis & (defective | disable_cp)` 只清健康但被 SKU/OPT/CTRL 屏蔽的
   `OFF` 位；本轮显式打开 `DEF` 位等于绕过工厂判死结果。
2. **报错链是同一现场。** 坏 TPC 参与调度后，首个落到其 SM 上的 kernel 触发
   MMU/非法地址；CUDA context 的 sticky error 使后续 NVRTC kernel build、
   verify engine build、GPU buffer generation 全部报同一
   `CUDA_ERROR_ILLEGAL_ADDRESS`，并非四个独立故障。
3. **Windows 事件是驱动侧故障记录。** `nvlddmkm` Event 153 的 `GPUID: 100`
   是驱动内部 GPU 实例标识，并非 PCI ID；它与 Linux 侧 Xid 同属 GPU fault
   记录，和上面的 CUDA 非法地址是同一事件的两种观测面。
4. **易失与恢复。** TPC fuse-shadow 改动只在本次上电周期有效；完整关机/断电
   后恢复原厂 TPC 拓扑。按 [cmp-fuse-shadow.md §10–§11](../../cmp-fuse-shadow.md)
   的纪律：修改状态下不要休眠/休眠恢复（已有 TDR/蓝屏先例），Event 153 后不在
   同一会话反复重试，实验结束直接冷启动恢复原厂状态。
5. **未能定位到单个 TPC。** 本轮同时启用了两个 DEF 位置（GPC1.TPC4、
   GPC5.TPC1），未做单 TPC 隔离，不能区分是哪一个单独导致或二者共同导致；
   但二者均为工厂 DEF 位，且原厂矩阵中不可用。GPC0.TPC0 同为 DEF，但因
   GPC0 整行 GPC-disabled 未被本轮启用。

## 缺失项（如需补全）

本轮归档有用户粘贴的控制台输出、事件原文与两张 ssdiag 截图，以下现场工件仍未提供：

- `loader.log`、`tx.ini`（确认选用的 DEF 模式：`all-off-def`、显式位置或
  当时的 `gpc_unlock = GPCx+def`；该旧语法现已拆分废弃，DEF TPC 由
  `tpc_unlock = all-off-def`/显式位置承担）与本次引导的 U 盘配置；
- 卡身份：具体 PCI ID（Tesla T10 兼容表为 `10de:1e35` 或 `1e37`）、BDF、
  VBIOS 版本、子系统 ID（`PMC_BOOT_0` 与 die 已由截图确认）；
- 驱动完整版本（输出仅 `driver-api=13000`，未给 `nvidia-smi` 的
  32.0.x.x / 分支号）；系统与主机信息；
- 原厂态与启用态的 `loader.log` 时间/顺序对应关系（两张截图本身的拍摄时序
  未在图中记录；启用态由 28→30 TPC 的矩阵差值确认）。

补充这些工件后可把本记录升级为完整全链证据；但即使补全，结论（DEF 位对应
真实缺陷、不能稳定启用）不会改变。
