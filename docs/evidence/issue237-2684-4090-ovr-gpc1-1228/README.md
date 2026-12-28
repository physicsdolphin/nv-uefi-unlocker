# Issue #237 评论 8158901444 — ASUS AD102 RTX 4090（`2684`）Windows Legacy：OVR 回收 GPC1.TPC0，128→130 SM，Tensor 解锁保留

来源：[Issue #237 评论 8158901444](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-8158901444)（报告者 `voidsolana`，2026-12-28T17:41:37Z；无附件）
归档日期：2026-12-29

## 结论先行

- **ASUS GeForce RTX 4090（AD102 `10de:2684`，SUBSYS `1043:88f0`，VBIOS `95.02.3c.40.fd`）** 在 **Windows 11 26H2 + 驱动 621.47（Legacy）** 上，以 **v2.3.0-rc5** 双门载荷（`v67-ad102-feat-reconf-open.bin` + `tx-ada-feat-only.txt`）留开 `FEAT_PLM`/`RECONFIG_PLM`，运行 `ssdiag 0.9.5 --ovr-race --sync-wpr --gpc 1 --select 2684`，回收 **GPC1.TPC0** plain `[REC]` 切口：**128→130 SM（64→65 TPC，16,640 CUDA cores）**，同时 Tensor 解锁保持有效。
- 报告者称 **两次引导均 `RESULT=RACE-OK`**；race 内联日志显示 `RECONFIG_PLM (0x008200d8)=0xffffffff`、Phase 1 arm / Phase 2 drop / Phase 3 restore 全部读回匹配，WPR1 lock margin **22.500 ms**，最终 `PMC_BOOT_0=0x192000a1` 校验通过。
- 稳定性：解锁态 130 SM 上运行报告者自写 per-SM compute checker **10 分钟**，`2700 MHz / 975 mV` 下 **0 错误**。Tensor 解锁：`8192` matmul 实测 **219 TFLOPS FP16 / 178 BF16**（报告者说明是在 130 SM、较早的 `2610 MHz / 950 mV @ 450 W` 曲线测定，尚未在 `2700/975` 复测）。
- 厂态缺口：报告者描述 **GPC9 整 GPC 缺陷**、**GPC0.TPC0 为 OPT-disabled**、**GPC1.TPC0 为 plain RECONF cut**；前两者不属于 OVR 可取消目标，本次仅操作 GPC1.TPC0。故这是**本仓记录中首个 RTX 4090（`2684`）OVR 回收成功现场**，也补齐 `2684` 的平台/切口样本。
- **副作用**：driver restart 后 Windows **Start 与 Search 打开为空白框**；重启 `SearchHost.exe` 与 `StartMenuExperienceHost.exe` 后恢复。按记录归档，机制未深究。
- 证据强度：**内联完整 race 关键日志 + 两次引导成功声明 + 10 分钟全 130 SM 校验 + CUDA/Tensor 数值**；评论**无文件附件**（无完整 `ssdiag` 后读回、无 race 全日志文件、无截图）。尚缺 128 vs 130 SM 性能 A/B、长时游戏与后读回完整 dump。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `voidsolana` |
| GPU | ASUS GeForce RTX 4090 24 GB，AD102 `10de:2684`，SUBSYS `1043:88f0`，VBIOS `95.02.3c.40.fd`，`PMC_BOOT_0=0x192000a1` |
| 主机 | AMD Ryzen 9 7950X3D；ASUS ROG STRIX X670E-A |
| OS / 驱动 | Windows 11 26H2；NVIDIA 621.47（Legacy） |
| 工具 / 载荷 | nv-uefi-unlocker **v2.3.0-rc5**；`v67-ad102-feat-reconf-open.bin` + `tx-ada-feat-only.txt`；`ssdiag 0.9.5` |
| 范围 / 设置 | 仅 `--gpc 1 --select 2684`；GPC0.TPC0（OPT-disabled）与 GPC9（整 GPC 缺陷）未动；时钟/电压测试设置见下 |

## 厂态与 race

厂态（报告者文字）：

- **64/72 TPC**（128 SM）；
- **GPC9 整 GPC 缺陷**；
- **GPC0.TPC0** 为 **OPT-disabled**（OVR 不可取消）；
- **GPC1.TPC0** 为 plain **RECONF** cut（本次唯一 OVR 目标）。

命令：

```text
ssdiag 0.9.5 --ovr-race --sync-wpr --gpc 1 --select 2684
```

内联 race 日志（报告者原文）：

```text
RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
PHASE 2 drop (T_gsp+90.002ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 22.500ms)
PHASE 3 restore (WPR1-lock+1.002ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x192000a1 OK
ovr-race: RESULT=RACE-OK
```

- Windows Legacy 默认 `WPR_ALLOW_WRITE (0x1fa818)` anchor，`T_gsp+90.002 ms` drop、`WPR1-lock+1.002 ms` restore；
- drop→lock margin **22.500 ms**；
- 报告者称 **RACE-OK on both tries, across two boots**。

## 解锁后验证

| 项 | 结果 |
| --- | --- |
| CUDA SM 数 | **130 SM**（16,640 CUDA cores） |
| 报告者声明 | 两次引导均 `RACE-OK` |
| 稳定性 | 自写 per-SM compute checker，**10 min @ 2700 MHz / 975 mV**，**130/130 SM 0 错误** |
| Tensor 解锁（8192 matmul） | **219 TFLOPS FP16**、**178 TFLOPS BF16**（报告者说明：130 SM、较早 `2610 MHz / 950 mV @ 450 W` curve，未在 `2700/975` 复测） |
| 驱动重启副作用 | Start 与 Search 打开为空白框；重启 `SearchHost.exe` 与 `StartMenuExperienceHost.exe` 后恢复 |

## 判读与限制

1. **首个 `2684` 4090 OVR 现场成功**：在 AD102 4090 上以 `v2.3.0-rc5` 双门载荷 + `ssdiag 0.9.5 --ovr-race --sync-wpr --gpc 1 --select 2684` 回收 GPC1.TPC0，CUDA 读到 130 SM（128→130，+2 SM / +1.56%）。此前 [#367](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/367) 的三卡 4090 未做 OVR；本例填补了 4090 `2684` 的 OVR 成功样本。
2. **缺口边界**：报告者仅给出文字分类（GPC9 整 GPC 缺陷、GPC0.TPC0 OPT-disabled、GPC1.TPC0 plain RECONF），**未附前/后完整 TPC 矩阵或 `ssdiag` 后读回文本**；无法逐字核对 cut 类型与总数（64/72 TPC → 65/72 TPC 与之相符）。GPC0.TPC0 与 GPC9 不是 OVR 目标，不应外推为可回收。
3. **性能证据不足**：无 128 vs 130 SM 同条件 A/B、无时钟/功耗长稳曲线、无完整游戏或应用长测；Tensor 数值是解锁态单边测量且跨曲线（130 SM 下较早 2610/950 @ 450 W，不在 2700/975 复测），不能计算 UEFI/OVR 增益倍数，也不能单独区分 Tensor 解锁与 SM 增加的贡献。10 分钟 checker 仅覆盖计算正确性短稳，不覆盖游戏/长稳。
4. **副作用记录**：driver restart 后 Start/Search 空白框并需手动重启 `SearchHost.exe`/`StartMenuExperienceHost.exe`；这是 Windows 驱动重启/PnP 侧的桌面壳层副作用，非 OVR 寄存器值问题，但应列入后续 OVR/多卡批次的现场检查项（尤其 Windows 11 26H2）。
5. **归档边界**：评论无附件；本档全部内容取自内联文本/日志。无 `loader.log`、无完整 race 日志文件、无 `ssdiag` 后读回完整输出、无 GPU-Z 截图；两次引导成功与 Tensor 数值均为报告者自述。

## 关联

- 同 issue 的 AD102 高位 GPC OVR：[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)（2689 GPC8.TPC0，66→68 SM）
- 同 issue 的 Linux AD104 OVR：[issue237-2786-ad104-linux-ovr-1228](../issue237-2786-ad104-linux-ovr-1228/README.md)（2786 GPC0.TPC0，46→48 SM）
- AD103 OVR 现场：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)、[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)、[d358-2704-4080-ovr-2cut-1228](../d358-2704-4080-ovr-2cut-1228/README.md)
- 4090 多卡/性能前序：[issue367-3x4090-mma-cublas](../issue367-3x4090-mma-cublas/README.md)
- 机制与高 GPC 地址表：[cmp-fuse-shadow.md](../../cmp-fuse-shadow.md) §13
- 文档更新：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD102 节）、`docs/cmp-fuse-shadow.md` §13
