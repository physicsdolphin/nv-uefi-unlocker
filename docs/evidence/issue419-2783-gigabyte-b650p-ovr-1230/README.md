# Issue #419 — RTX 4070 SUPER（AD104 `2783`，Gigabyte `413A1458`）：rc5 双门改名 payload + `ssdiag 0.9.12 --ovr-race` 56→58 SM；GEMM 持平；#374 `tpc_unlock` 提示

来源：[Issue #419](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/419)（报告者 `jeunetoujour`，2026-12-29T19:44:52Z 提交；归档日期 2026-12-30）

## 结论先行

- 报告者在 **Gigabyte RTX 4070 SUPER 12 GB（AD104 `10de:2783`，SUBSYS `413A1458`，VBIOS `95.04.69.40.0a`，原厂 VBIOS 先做备份）** + MSI PRO B650-P WIFI（BIOS 1.M4，2026-12-01）/ Ryzen 7 7700X / 64 GB DDR5-6000 / Windows 11 26H2 `26300.10251` / 驱动 621.47 / HVCI on、Secure Boot off 上完成：
  - 盘布局：**v2.3.0-rc5** `BOOTX64.EFI`（SHA-256 `67fb9bec…f670`）+ `v67-ad102-feat-reconf-open.bin` 改名为 `v67-ad102-four-plm.bin`（SHA-256 `70ccc1ce…1560`，64,000 B）+ 空 `tx-ada-feat-only.txt` + `tx.ini` 含 `i_know_what_i_am_doing = 10`；`ssdiag 0.9.12`；
  - loader 日志：`TX: payload fnv1a32=0x21859b7e != pinned image 0xeee86a93 (ad102) - PROVENANCE MISMATCH`（报告者注明改名/自定义 payload 的预期项）、`POST-BOOT: FEAT-ONLY arm present`、`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、canary set/readback ok、干净交棒 Windows；
  - Windows `ssdiag-x86_64-windows-0.9.12.exe --ovr-race --sync-wpr --select 2783`：牌面 GPC0 `OPT_DIS=1`/STATUS=1（fuse/OPT）、GPC1 `RECONF=1`/STATUS=1（plain `[REC]`）；plan GPC1 mask=0x1；Phase 1 OVR=1/STATUS=0；T_gsp `+778.099 ms`；drop `T_gsp+90.002 ms` → OVR=0/STATUS=1；WPR1 lock `+892.099 ms`（**drop→lock margin 24.000 ms**）；restore `lock+1.002 ms` → OVR=1/STATUS=0；final `OVR=0x1 STATUS=0x0 PMC_BOOT_0=0x194000a1 OK`；PnP `status=0x0180200a problem=0`；`RESULT=RACE-OK`；
  - 结果：**CUDA 56→58 SM（7168→7424 cores）**，Device Manager Status OK / `CM_PROB_NONE` 无 Code 43；31 GB 级 MoE 模型冷加载后正常服务；cuBLAS FP16 8192² 持续 probe **128.3 TFLOPS（race 后） vs 129.7 TFLOPS（同卡同解锁功耗态早前）— 持平/略降**；无 FP16 数值校验/长稳，报告者称“+2 SM 在功耗受限 GEMM 上无可见收益，赢在容量/延迟型负载”。
  - 报告者提醒：**`tpc_unlock` 在 AD104 上不能用**（#374 的 `die_id=0x000`、`ETpcEdit` + emergency FLR）；正确路线是 FEAT/RECONFIG 开门的 EFI 侧 + Windows 侧 `--ovr-race --sync-wpr --select 2783`。
- **注意版本路径**：本报告用的是 **rc5 双门 payload（改名）** + `tx-ada-feat-only.txt`；当前 **rc6 默认六写**载荷（`v67-ad102-four-plm.bin`，SHA-256 `4964b490…`，`fnv1a32=0x88990799`）直接打开 FEAT+XVE+RECONFIG，`tx-ada-feat-only.txt` 已退休（见 `loader/src/tx_booter.rs` 注释），改名触发的 `PROVENANCE MISMATCH` 在 rc6 默认路径不会出现。报告者使用 rc5 路径仍完成闭环，作为历史路径记录。
- **证据边界**：无任何原始附件；`loader.log`、race 输出、ssdiag dump 称在报告者处“available on request”，未上传；本档只归档 issue 正文内联数据；无受控性能 A/B、无长稳/S3/S4。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `jeunetoujour` |
| Issue | [#419](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/419)（2026-12-29，open；标签 `documentation/report/ada/desktop`） |
| GPU | Gigabyte RTX 4070 SUPER 12 GB，AD104 `10de:2783`，SUBSYS `413A1458`，REV A1，VBIOS `95.04.69.40.0a`（`PMC_BOOT_0=0x194000a1`），原厂未改造 |
| CPU / 主板 / BIOS | Ryzen 7 7700X / MSI PRO B650-P WIFI（MS-7D78）/ BIOS 1.M4（AMI，2026-12-01）/ 64 GB DDR5-6000 |
| OS / 驱动 / 安全 | Windows 11 26H2 `26300.10251`；NVIDIA 621.47；HVCI on（`SecurityServicesRunning=[2]`）；Secure Boot 仅为本次 U 盘启动在 BIOS 按次关闭；单卡直连显示 |
| 工具 / 配置 | **v2.3.0-rc5** `BOOTX64.EFI`（SHA-256 `67fb9bec…f670`）+ `v67-ad102-feat-reconf-open.bin` 改名 `v67-ad102-four-plm.bin`（SHA-256 `70ccc1ce…1560`，64,000 B）+ 空 `tx-ada-feat-only.txt`；`tx.ini`：`i_know_what_i_am_doing = 10`；`ssdiag 0.9.12` |

## 证据（issue 内联）

### 卡基线（只读 ssdiag，正文）

- GPC 扫描（race 运行输出）：

```text
GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS
GPC 0  0x00000001 0x00000000 0x00000000 0x00000000 0x00000001
GPC 1  0x00000000 0x00000001 0x00000000 0x00000000 0x00000001
GPC 2-4 all zeros; GPC5-11 STATUS=0x3f (out-of-die registers on this SKU)
plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0
```

即 `GPC0.TPC0` fuse/OPT（不可回收），`GPC1.TPC0` plain `[REC]`（目标），0 DEF。

### loader 日志（正文摘录）

```text
TX: payload fnv1a32=0x21859b7e != pinned image 0xeee86a93 (ad102) - PROVENANCE MISMATCH
POST-BOOT: FEAT-ONLY arm present
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
```

（canary set/readback ok，干净 handoff 到 Windows；完整 `loader.log` 未附。）

### race（正文全文摘录）

```text
ssdiag-x86_64-windows-0.9.12.exe --ovr-race --sync-wpr --select 2783

RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
device PnP: live (status=0x0180200a problem=0); disabling via pnputil ... Device disabled successfully.
PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
[+778.099ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
[+868.101ms] PHASE 2 drop (T_gsp+90.002ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
[+892.099ms] WPR1 LOCK DETECTED (drop->lock margin 24.000ms)
[+893.101ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 OK
device PnP after trigger: status=0x0180200a problem=0
ovr-race: RESULT=RACE-OK
```

整个过程 disable→trigger→restore 在 ~1 s 内完成；显示设备由 trigger 自动重新启用，无需手工恢复。

### 系统内验证与性能

- CUDA device property：race 前 **56 SM / 7,168 cores** → race 后 **58 SM / 7,424 cores**。
- Device Manager OK / `CM_PROB_NONE`，无 Code 43；驱动接受回收后的配置。
- 稳定性：31 GB 级 MoE 模型（冷加载自磁盘）在 race 后数分钟内加载并返回正确 completion；时钟正常。
- cuBLAS FP16 sustained probe（n=8192，x7 iters，卡 idle，race 后）：中位 **128.3 TFLOPS** vs 同卡同解锁功耗态早前 **129.7 TFLOPS** — 持平/略降；报告者另观察到单轮在 ~128.4 / ~120.4 间交替（未追因）。结论：功耗受限的 GEMM 循环不因 +2 SM 得到可见收益；收益在容量/延迟型负载。
- 易失性：全文仅 BAR0 易失；完全断电回 stock 56 SM；每次冷启需 U 盘重放 + Windows race；报告者自建 logon 任务在已 58 SM/本 boot 来自 U 盘/GPU idle 时跳过，fault 时不自动重试。
- `#374` 提醒：**`tpc_unlock` 不能在 AD104 上开 OVR**；loader `TPC-EDIT` 不知 AD104（`die_id=0x000`），abort `ETpcEdit` + emergency FLR；正确路线如上。

## 判读与限制

1. **第三例 `2783` OVR 成功（独立平台/SUBSYS）**：与 #406（Gigabyte B650M/9700X/610.88）、#414（ASUS/B450/581.80）互证 28→29 TPC / 56→58 SM；本机 `SUBSYS 413A1458`、rc5 双门改名 payload、HVCI on、621.47。
2. **版本路径差异**：rc5 的 `FEAT-ONLY arm` + `v67-ad102-feat-reconf-open.bin` 改名路径被 rc6 默认六写取代（rc6 `v67-ad102-four-plm.bin` 开 FEAT+XVE+RECONFIG，不再需要 `tx-ada-feat-only.txt`，且无 `PROVENANCE MISMATCH`）；不能把本报告的 rc5 文件名/ marker 直接当 rc6 推荐配置。报告者的改名触发了 loader 的 provenance warning，但报告者已记录并只以读回为判据，且后续独立 rc6 现场（#406/#414）复现了同样拓扑结果。
3. **无受控性能 A/B**：GEMM 为 race 后单点 vs 早前同卡同功耗态（非严格同 boot/同时序），且报告者明确说功耗受限下持平；31 GB 模型只有“正确/可用”无吞吐数字；无 CUDA 数值校验、长稳、S3/S4。
4. **无原始附件**：完整 `loader.log`、race stdout、ssdiag dump 只有正文摘录；未做锁定态 ssdiag（前态来自 race scan）。
5. **`i_know_what_i_am_doing = 10`**：自动执行形态；报告者未说明按键/倒计时细节；按记录收录，非官方推荐；`tx-ada-feat-only.txt` 与 `i_know_what_i_am_doing = 10` 的组合在 rc5 时期工作，rc6 默认路径不要求。
6. **GPC0.TPC0 不可回收**：OPT/fuse 层（`OPT_DIS=1`）与 #414 的 0-DEF Form B 同型；`STATUS = OPT | ...`；OVR 只取消 GPC1 RECONF。

## 关联

- 同卡型 `2783`：[issue406-2783-gigabyte-moe-gguf-1230](../issue406-2783-gigabyte-moe-gguf-1230/README.md)、[issue414-2783-b450-ovr-opt-1230](../issue414-2783-b450-ovr-opt-1230/README.md)
- #374（AD104 `tpc_unlock` 被拒）、#396（2786 rc6 OVR）、#390/#394（2705 OVR）
- rc6 默认载荷与 `tx-ada-feat-only.txt` 退役：`loader/src/tx_booter.rs:1109-1125`、`docs/tx-ini.md`
