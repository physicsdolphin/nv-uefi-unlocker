# Issue #550 comments

## StormAlexZhang — 2027-01-01T06:22:14Z

<img width="4096" height="3072" alt="IMG_20270101_142647843_HDR" src="https://github.com/user-attachments/assets/22aa5b4b-d9ea-4836-8ad1-d2ee48039669" />
<img width="4096" height="3072" alt="IMG_20270101_142723956_HDR" src="https://github.com/user-attachments/assets/1656f3ca-152d-43f0-9898-e1e6b9b424fc" />

已知此主板支持Resize Bar + Above 4G模式，且已经开启。
但是GPU-Z说未开启
<img width="388" height="539" alt="Snipaste_2027-01-01_14-21-56" src="https://github.com/user-attachments/assets/8b05bdf5-ba3f-444f-b13a-0c02fe97fe71" />


## StormAlexZhang — 2027-01-01T06:47:06Z

已知:
另一种卡死参数
``` 
tpc_unlock = all-off

# ReBAR：auto 会为 8GB 的 2070 Super 自动选择 13/7 (8GB/8GB)
rebar = auto
rebar_realloc = best-effort

# 关键修正：布尔臂单独一行 = 开启
rebar_then_tx

# 开启 reconnect
reconnect = on

output = normal
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```  
日志:[loader.log](https://github.com/user-attachments/files/37071668/loader.log)
***
如果只是:  
```  
tpc_unlock = all-off
# 开启 reconnect
reconnect = on

output = normal
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```  
无任何额外问题，显卡也会解锁。


## physicsdolphin — 2027-01-01T09:25:58Z

@StormAlexZhang  感谢提供两份日志和完整配置信息——两次运行都停在同一个位置，而且 ReBAR 的窗口排布本身**没有失败**。

### 日志说明了什么

你使用的原版 rc7（`679641cc…`，构建于 2026-12-30）**早于** rc7 之后的 SBR 重连修复 `ea484587`（2027-01-01）。

两份日志里 Stage B 和 TX 解锁都已经完成：

- 父端口 `00:01.0` 的 PF 窗口从 `[0x2fe0000000, 0x2ff20fffff]`（288 MiB）扩展到 `[0x2000000000, 0x22020fffff]`；
- BAR1 移到 `0x2000000000`；3 个 sibling BAR 重定位到 `0x2200000000` / `0x2202000000` / `0x2202040000`，全部读回正常；
- XVE 对 `0x88610=0xb80`、`0x88bc0=0xd01` 读回正常；`SS0=0x88888888`、`SS1=0x8`、Quadro `0x03900888`、TPC shadows 已恢复、canary 完好、`tu10x:unlock=true`。

随后两份日志都停在完全相同的位置：

```
CHAIN: reconnect pass over 23 PciIo handles (NVIDIA display skipped)
CHAIN: reconnect skipped on NVIDIA display Handle(0xc2d40118)
```

之后没有 `CHAIN: reconnect pass done`。

### 根因

ReBAR 会执行内置的 SBR 前置步骤，而 rc7 在 Secondary Bus Reset 之后只恢复了**目标函数 `01:00.0`**，没有对同一张 GPU 设备上的 sibling 函数做快照和恢复。

日志可以直接看到 USB-C xHCI `01:00.2`（`10de:1ad8`）的状态：

- SBR 之前：`GPU-SBR: pre-SBR sibling disconnect 0000:01:00.2 class=0x0c0330 pre_cmd=0x0006`（MEM+BME 使能）。
- SBR 之后，Stage B 保存并恢复的是已经被复位成 0 的命令寄存器：
  `REBAR-PLACE: sibling-fn cmd at 0x10 -> 0x0000`
  `REBAR-PLACE: sibling-fn cmd at 0x10 restored 0x0000`（`0x10` 是 BAR 配置偏移；对应函数是 `01:00.2`）。

因此交给后续流程的 xHCI 函数处于 MEM decode 关闭 / SBR 复位后的状态。之后 `CHAIN: reconnect pass` 跳过 NVIDIA 显示函数，对其余设备逐个调用 `ConnectController`；当固件重新绑定 xHCI 驱动到这个被复位的 sibling 时发生挂死，而控制台/GOP 又仍处于暗交棒状态，最终表现就是黑屏。

这和 #508、#517 是相同签名。也是为什么只开 `tpc_unlock` 没问题（不走 ReBAR 就不会 SBR），以及为什么 `reconnect = off` 不能解决——它只跳过 TX 的 native-GOP 重建，`CHAIN: reconnect pass` 仍然会执行。你第二份日志里 `reconnect = on` 的 native GOP 已经正确恢复（1920x1080 校验通过），之后仍然挂在 CHAIN reconnect pass。

### 已有修复

请用 rc7 release 追加的替换镜像复测；该镜像基于 `main@ea484587` 构建，包含 SBR 后 sibling 函数 BAR/ROM/COMMAND 的快照、读回恢复，以及 SBR 后 settle 轮询：

- 文件：`bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`
- SHA-256：`eff9db6520be36e10146361769dfe068a574f40c3e7265955c88cec944571fd1`
- 用它替换 U 盘的 `EFI/BOOT/BOOTX64.EFI`（这是完整替换镜像，不是补丁）。

原配置保持不变即可（这里用 `rebar_realloc = best-effort` 就够；`best-effort-with-reclaim` 是给 #535 那种 sibling 根端口异常大窗口用的，这块主板不需要）。

新日志里应该能看到类似：

```
GPU-SBR: pre-SBR sibling snapshot 0000:01:00.2 ... cmd=0x0006 ...
GPU-SBR: sibling 0000:01:00.2 config restored (readback OK): cmd=0x0006 ...
CHAIN: reconnect pass done
```

复测后请附上新的 `loader.log` 以及进系统后的 ReBAR/BAR1 状态。



## StormAlexZhang — 2027-01-01T10:13:43Z

> [@StormAlexZhang](https://github.com/StormAlexZhang) 感谢提供两份日志和完整配置信息——两次运行都停在同一个位置，而且 ReBAR 的窗口排布本身**没有失败**。
> 
> ### 日志说明了什么
> 你使用的原版 rc7（`679641cc…`，构建于 2026-12-30）**早于** rc7 之后的 SBR 重连修复 `ea484587`（2027-01-01）。
> 
> 两份日志里 Stage B 和 TX 解锁都已经完成：
> 
> * 父端口 `00:01.0` 的 PF 窗口从 `[0x2fe0000000, 0x2ff20fffff]`（288 MiB）扩展到 `[0x2000000000, 0x22020fffff]`；
> * BAR1 移到 `0x2000000000`；3 个 sibling BAR 重定位到 `0x2200000000` / `0x2202000000` / `0x2202040000`，全部读回正常；
> * XVE 对 `0x88610=0xb80`、`0x88bc0=0xd01` 读回正常；`SS0=0x88888888`、`SS1=0x8`、Quadro `0x03900888`、TPC shadows 已恢复、canary 完好、`tu10x:unlock=true`。
> 
> 随后两份日志都停在完全相同的位置：
> 
> ```
> CHAIN: reconnect pass over 23 PciIo handles (NVIDIA display skipped)
> CHAIN: reconnect skipped on NVIDIA display Handle(0xc2d40118)
> ```
> 
> 之后没有 `CHAIN: reconnect pass done`。
> 
> ### 根因
> ReBAR 会执行内置的 SBR 前置步骤，而 rc7 在 Secondary Bus Reset 之后只恢复了**目标函数 `01:00.0`**，没有对同一张 GPU 设备上的 sibling 函数做快照和恢复。
> 
> 日志可以直接看到 USB-C xHCI `01:00.2`（`10de:1ad8`）的状态：
> 
> * SBR 之前：`GPU-SBR: pre-SBR sibling disconnect 0000:01:00.2 class=0x0c0330 pre_cmd=0x0006`（MEM+BME 使能）。
> * SBR 之后，Stage B 保存并恢复的是已经被复位成 0 的命令寄存器：
>   `REBAR-PLACE: sibling-fn cmd at 0x10 -> 0x0000`
>   `REBAR-PLACE: sibling-fn cmd at 0x10 restored 0x0000`（`0x10` 是 BAR 配置偏移；对应函数是 `01:00.2`）。
> 
> 因此交给后续流程的 xHCI 函数处于 MEM decode 关闭 / SBR 复位后的状态。之后 `CHAIN: reconnect pass` 跳过 NVIDIA 显示函数，对其余设备逐个调用 `ConnectController`；当固件重新绑定 xHCI 驱动到这个被复位的 sibling 时发生挂死，而控制台/GOP 又仍处于暗交棒状态，最终表现就是黑屏。
> 
> 这和 [#508](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/508)、[#517](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/517) 是相同签名。也是为什么只开 `tpc_unlock` 没问题（不走 ReBAR 就不会 SBR），以及为什么 `reconnect = off` 不能解决——它只跳过 TX 的 native-GOP 重建，`CHAIN: reconnect pass` 仍然会执行。你第二份日志里 `reconnect = on` 的 native GOP 已经正确恢复（1920x1080 校验通过），之后仍然挂在 CHAIN reconnect pass。
> 
> ### 已有修复
> 请用 rc7 release 追加的替换镜像复测；该镜像基于 `main@ea484587` 构建，包含 SBR 后 sibling 函数 BAR/ROM/COMMAND 的快照、读回恢复，以及 SBR 后 settle 轮询：
> 
> * 文件：`bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`
> * SHA-256：`eff9db6520be36e10146361769dfe068a574f40c3e7265955c88cec944571fd1`
> * 用它替换 U 盘的 `EFI/BOOT/BOOTX64.EFI`（这是完整替换镜像，不是补丁）。
> 
> 原配置保持不变即可（这里用 `rebar_realloc = best-effort` 就够；`best-effort-with-reclaim` 是给 [#535](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/535) 那种 sibling 根端口异常大窗口用的，这块主板不需要）。
> 
> 新日志里应该能看到类似：
> 
> ```
> GPU-SBR: pre-SBR sibling snapshot 0000:01:00.2 ... cmd=0x0006 ...
> GPU-SBR: sibling 0000:01:00.2 config restored (readback OK): cmd=0x0006 ...
> CHAIN: reconnect pass done
> ```
> 
> 复测后请附上新的 `loader.log` 以及进系统后的 ReBAR/BAR1 状态。

好的


## StormAlexZhang — 2027-01-01T10:27:18Z

[loader.log](https://github.com/user-attachments/files/37074933/loader.log)
成功了一半，但是进入系统仍然卡死黑屏。REBAR似乎激活了。


## physicsdolphin — 2027-01-01T20:03:00Z

@StormAlexZhang 看了你最新的 `ea484587` 日志：这次 SBR 后 sibling 恢复已经生效（`01:00.2 cmd=0x0006` 读回 OK），但 **Stage B 仍然把 3 个 sibling BAR（含 `01:00.2` xHCI 的 BAR0/BAR1）从 `0x2ff2000000/0x2ff2040000` 搬到了 `0x2202000000/0x2202040000`**，随后 `CHAIN: reconnect pass` 在对搬迁后的 xHCI 重新 `ConnectController` 时挂住（最后一行仍是 `reconnect skipped on NVIDIA display`，没有 `pass done`）。这和 PR #602 描述的 moved xHCI BAR0 + 固件缓存描述符失效是同一类问题；你用的 2027-01-01 02:32 测试镜像早于该修复。

官方 `v2.3.0-rc8` 已发布（https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc8，用 `nv-uefi-unlocker-v2.3.0-rc8.zip` / `BOOTX64.EFI.2.3.0-rc8`），包含 PR #602 + `959fb26f` 的 downward sibling preservation：需要搬 sibling BAR 时，Stage B 会优先尝试经 GCD 覆盖、ACPI `_CRS` 包含、对齐/占用/碰撞校验的向下扩窗，保持所有 sibling BAR 地址不变（日志 `PRESERVE-SELECT`）。

请用官方 rc8 复测。注意你最新日志里是 `reconnect = off`（native GOP 没有重建，暗交棒），建议这次改回：

```ini
rebar = auto
rebar_route = xve_pair      # 先按原路线验证 sibling preservation
rebar_realloc = best-effort
rebar_then_tx = true
reconnect = on
output = normal
```

预期日志：`REBAR-PLACE: PRESERVE-SELECT: validated downward expansion ...`，且 `01:00.2` 的 BAR 保持原地址（不再出现 `sibling BAR ... -> 0x2202000000`）；随后 `CHAIN: reconnect pass done` → `CHAIN-BOUNDARY: StartImage enter`，Windows 正常启动。若日志显示 `PRESERVE-SELECT: no validated downward expansion; retaining stock plan` 并仍搬迁 sibling，请把完整 `loader.log` 发来；也可另用 `rebar_route = config`（Turing 无 SBR 路线）做一次对照，但请务必先保留默认路线的 rc8 日志。



## StormAlexZhang — 2027-01-02T04:00:14Z

问题解决，感谢大佬的努力。
***
最终报告:
***
### 工具版本 / Tool version

- v2.3.0-rc8， `nv-uefi-unlocker-v2.3.0-rc8.zip`（SHA-256 `sha256:8db401af803b3cb2959b07609f132f9182cb1316f2fdf25b0fcd1a74f23aaf40`）

### GPU 与平台 / GPU and platform

| Item | Value |
|---|---|
| GPU | ASUS GeForce RTX 2070 SUPER 8G，TU104 `10de:1e84`，SUBSYS `1043:8708`，PMC_BOOT_0=`0x164000a1` |
| VBIOS | `90.04.76.00.C4`，UEFI 支持 |
| 显存 | 8192 MB GDDR6（三星） |
| CPU / 主板 | Intel Core i7-8700K / 华硕 ROG STRIX Z370-F GAMING |
| 内存 | 32 GB DDR4-3200 |
| OS / 驱动 | Windows 10 64-bit / `32.0.16.2147`（NVIDIA 621.47 DCH） |
| Secure Boot 关闭/ CSM  关 | 纯 UEFI  |
| ReBAR | 由 loader 的 `rebar` 臂提供 |

### 操作过程 / Procedure

- 使用配置:
	```
	chain_target = \EFI\Microsoft\Boot\bootmgfw.efi

	i_know_what_i_am_doing = 5
	tpc_unlock = all-off
	rebar = auto
	rebar_route = xve_pair
	rebar_realloc = best-effort
	rebar_then_tx = true
	reconnect = on
	output = normal
	```
- 三次启动/状态：
  - **状态 A**：未解锁，ReBAR off。
  - **状态 B**：仅 TPC 解锁，ReBAR off。
  - **状态 C**：TPC 解锁 + ReBAR on（8192 MiB）。

### EFI / rc8 日志关键证据

本次日志在 `POST-BOOT: FACTORY FEAT...` 处被截断，未包含后续 `TX selector` / `TPC-EDIT RESULT` / `CHAIN` 尾部，但前置与中段关键路径如下：

```text
GPU-SBR: pre-SBR sibling snapshot 0000:01:00.2 class=0x0c0330 cmd=0x0006 ...
GPU-SBR: sibling 0000:01:00.2 config restored (readback OK): cmd=0x0006 ...
REBAR-PLACE: PRESERVE-SELECT: validated downward expansion base=0x2c00000000 ...
REBAR-PLACE: moving BAR1 0x2fe0000000 -> 0x2c00000000 for demand 0x200000000, relocating 0 sibling BAR(s)
REBAR-PLACE: BAR1 wrote 0x2c00000000 ... readback 0x0000000c/0x0000002c OK
REBAR-PLACE: sibling-fn cmd at 0x10 restored 0x0006 (readback 0x0006) OK
REBAR-PLACE: witness ... marker 0xa5c35a3c ... verdict Pass
REBAR: mmio 0x88610 wrote 0x00000b80 -> readback 0x00000b80 OK
REBAR: mmio 0x88bc0 wrote 0x00000d01 (BAR1, size_idx 13) -> readback 0x00000d01 OK
SELECTOR RESULT: rebar pair written and readback-verified - combined rebar_then_tx ... (reconnect default ON)
```

### 系统内验证 / In-OS verification

状态 C（解锁 + ReBAR）下：

- GPU-Z 显示 **Shaders 2944**（46 SM），**Resizable BAR = Enabled**。
- 设备管理器无 Code 43、无黄色感叹号。
- 系统日志（约 30 分钟内）未出现 `nvlddmkm`、WHEA 或显示相关错误。

### 性能对比 / Performance comparison

**鲁大师显卡分数**

| 状态 | SM | ReBAR | 显卡分数 | 相对未解锁 |
|---|---|---|---|---|
| 未解锁 | 40 | off | 383,861 | — |
| 仅 TPC 解锁 | 46 | off | 405,555 | **+5.65%** |
| 解锁 + ReBAR | 46 | 8 GiB | 419,377 | **+9.25%**（相对仅解锁 +3.4%） |

**3DMark Time Spy（v1.2）**

| 状态 | SM | ReBAR | Graphics Score | 备注 |
|---|---:|---|---:|---|
| 未解锁 | 40 | off | **10,183** | 单次运行 |
| 仅 TPC 解锁 | 46 | off | **11,282** | 单次运行，相对未解锁约 **+10.79%** |
| 解锁 + ReBAR | 46 | 8 GiB | **11,377** | 单次运行，相对仅解锁约 **+0.84%**（ReBAR 增益约 +0.8%），相对未解锁约 **+11.73%** |

**3DMark Time Spy 压力测试（Stress Test v1.2）**

| 状态 | SM | ReBAR | 帧率稳定度 | 循环次数 | 结果 |
|---|---:|---|---:|---:|---|
| 解锁 + ReBAR | 46 | 8 GiB | **98.8%** | 20 | **通过**（阈值 97%） |

> 压力测试期间 GPU 核心与显存频率曲线平稳，无掉频或驱动重置。基准跑分为单次运行，存在正常跑分波动；ReBAR 对 Time Spy Graphics 的增益较小（约 +0.8%），压力测试确认解锁与 8192 MiB ReBAR 下连续 20 轮稳定通过。

- ReBAR 在鲁大师中带来了约 3.4% 的额外增益；Time Spy graphics 的增益较小（~0.8%），可能受单次运行波动影响。
- 驱动为 LEGACY 模式（`EnableGpuFirmware` 未设置）。

### 限制条件与相关记录 / Limitations and related reports

- ReBAR 与核心解锁同时开启，因此“仅核心解锁”与“仅 ReBAR”的独立增益未完全隔离。
- 3DMark 为单次运行，未做重复统计。
- 未验证：更长时间稳定性、热点/VRM 温度、Tensor 吞吐、S3/S4、反作弊软件兼容性(只测试了三角洲行动可玩)。

***

证据截图/日志:
[loader.log](https://github.com/user-attachments/files/37093156/loader.log)
[RC82070S解锁证据_PNGS.zip](https://github.com/user-attachments/files/37093538/RC82070S._PNGS.zip)

