# Issue #440 — RTX 4070（AD104 `10de:2786`）/ ASUS PRIME B550M-K / Win11 26H2：rc6 + ssdiag 0.9.13 OVR 46→48 SM，功耗墙下 FP16 +1~2%，附自动化提问（2026-12-30）

来源：[Issue #440](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/440)（报告者 `WanfuVictor`，2026-12-30T06:39:08Z 提交；归档日期 2026-12-30）
无原始附件（`loader.log`/`ssdiag`/截图未附）；本档保存 issue 正文与报告者 GPU-Z 评论快照。

## 结论先行

- **平台**：RTX 4070 12GB，AD104 `10DE:2786`，SUBSYS `1462:5137`（MSI），VBIOS `95.04.3e.80.66`，BDF `0b:00.0`；ASUS PRIME B550M-K（BIOS 4304，2026-08-19）+ Ryzen 7 3700X + 112 GB DDR4-3000（32+32+16+32 混插）；Windows 11 26H2 build `26300.10253` + NVIDIA `621.40`（LEGACY，`EnableGpuFirmware` unset）；ReBAR 平台侧不可用（NoAbove4G limit，未动）。
- **工具与前置状态**：v2.3.0-rc6，ESP 六写金标 `v67-ad102-four-plm.bin`（SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`），`make-usbroot.ps1 -Family 40` 本地再生；ssdiag 0.9.13；本机张量解锁自 v2.1.11 起 ESP 免按键稳定重放（#305 已录入）。
- **切口与 OVR**：GPC0 `OPT_DIS=0 RECONF=1 CTRL=0 OVR=0 STATUS=1`（唯一 plain `[REC]`，即 `GPC0.TPC0`）；GPC4 `OPT_DIS=0x3f` 整 GPC 禁用（OVR 不可恢复，本卡硬件上限 48 SM）。管理员执行 `ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select 2786`：
  - Phase1 arm `GPC0 OVR←0x1` 读回 OK；`T_gsp` 检测 `+460.7 ms`（sync `0x1fa818: 0x08000000→0x08000800`）；
  - Phase2 drop（`T_gsp+90.0 ms`，`OVR←0x0`，`STATUS=1`）；WPR1 lock 检测 `+572.7 ms`（drop→lock margin **22 ms**）；
  - Phase3 restore（`lock+1.0 ms`，`OVR←0x1`，`STATUS=0`）；final `OVR=0x1 STATUS=0`，`RESULT=RACE-OK`；
  - PnP disable/enable 全程正常（`0x0180200a→0x01802400→0x0180200a`，`problem=0`），驱动接受，无 Code 43、无 TDR、无冻结。
- **读回与 GPU-Z**：ssdiag 显示 `slot0(GPC0)` tpc 5→6（其余 GPC 保持 6），4 个活动 GPC × 6 TPC × 2 SM = **48 SM**；报告者评论给出 GPU-Z 2.72.0：Shaders **5,888→6,144（+128）**、ROPs **64→64（不变）**、TMUs **184→192（+8）**；并说明 TMU +8 与 2 个 SM × 4 TMU 相符，ROP 不变（被回收 TPC 不带额外 ROP slice）。
- **性能 A/B（fp16bench 8192³ FP16 FP32acc 中位）**：46 SM = **86.27 TFLOPS** → 48 SM = **87.16 / 87.95 TFLOPS**（两次独立运行），**+1~2%**，在运行方差（77–89 TFLOPS）内。报告者将解读限定为 200 W 功耗墙下 +2 SM 的理论 +4.3% 被频率回落吃掉，确认应以 SM 寄存器读回为准，而非用 TFLOPS 判断解锁；推论：功耗受限形态下 OVR 的 FP16 GEMM 实益趋近于零，收益需在非功耗墙场景体现。
- **易失性与自动化**：OVR 不跨重启/睡眠唤醒/驱动重置持久，每次 boot 重跑 race；payload 每 boot 自动重开 `RECONFIG_PLM` 门，GPC OVR 写入是 Windows 运行时步骤。报告者自建方案：登录计划任务（Highest、延迟 15 s）运行 `ensure-48sm.ps1` 幂等预检（`GPC0 tpc=6` 秒退；`tpc=5` 且 GPU 空闲才 race；忙等 30 s 后放弃）+ 引擎启动脚本预钩；询问项目是否推荐/官方收编。

## 判读与限制

1. **数据完整性**：无 `loader.log`、原始 `ssdiag`、`tx.ini`、GPU-Z 截图文件（评论称"user screenshot"，但 issue 未附可下载图片/链接）；本档仅保存正文与评论文字快照，关键寄存器/时序/GPU-Z 数字均为报告者内联自述。
2. **性能结论仅为单卡、非定频、单次 A/B**：报告者自己指出 +1~2% 在方差内；没有功耗/频率锁定、没有多次重复、没有控制组频率曲线；不能据此宣称 GEMM 收益。
3. **OVR 只回收 plain RECONF**：GPC4 整组 `OPT_DIS=0x3f` 不可通过 OVR 恢复；48 SM 是本卡上限；`tpc_unlock` 不是 Ada 路径（见 #374/#419）。
4. **自动化形态与项目边界**：登录计划任务/引擎预钩属于报告者本地方案；项目不提供常驻引导项与官方 installer，不背书此类常驻自动化；仅可记录为社区自动化示例，使用者自担每次 boot 重放、驱动重置后丢失、race 期间 GPU 空闲/失败不重试等风险。
5. **来源**：issue 正文为中文报告，评论为英文 GPU-Z 补充；报告者未附长稳/游戏/S3/S4 数据。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| [`issue-440-body.md`](issue-440-body.md) | issue 正文快照 | 4,789 | `43fc1179c8d2428a00c2a9fb2552a2687f001e0439e94031159ac6f49a7596d8` |
| [`comment-8212664756.md`](comment-8212664756.md) | 报告者 GPU-Z 2.72.0 补充评论快照 | 775 | `a6b77d95762d03b832a1d764cd5d223bdb82e5352445185c50fff402f3c4f8d6` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上快照 SHA-256 清单 | — | — |

## 关联

- 同卡型 `2786`：#305（首次成功）、#334、#339、[#396（X570-P/Win10 OVR 闭环）](../issue396-2786-win10-legacy-ovr-1229/README.md)、#237 Linux OVR
- 同族 OVR：[#419](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/419)、[#406](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/406)、[#414](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414)
- 性能/功耗边界：#433（4060 Ti 34→36 SM 175 W A/B）、#396
- 维护者回复：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/440#issuecomment-8215982713>（说明自动化不官方收编，只作非官方社区示例记录）
