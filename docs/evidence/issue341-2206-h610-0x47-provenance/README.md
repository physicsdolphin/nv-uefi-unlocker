# Issue #341 — Maxsun H610 + RTX 3080 20GB 魔改（GA102 `2206`）：booter `MAILBOX0=0x47` 的根因是制盘载荷与官方产物不一致

来源：[issue #341](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/341)（2026-12-14 报；同日维护者定位载荷来源、报告者用官方产物重测解锁成功）
原始附件：[loader.log（轮 1）](https://github.com/user-attachments/files/36328606/loader.log) · [loader-run2.log（轮 2）](https://github.com/user-attachments/files/36328614/loader-run2.log)
归档日期：2026-12-15

## 结论先行

- **失败不是 H610 平台门控，也不是 GA102 新形态**：报告者盘上的 `v67-ga102-four-plm.bin` 与官方 v2.2.1 产物不一致（fnv1a32 `0x1e1ac00f`，官方实跑产物为 `0x0fe485ba` / SHA-256 `2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197`）。
- booter 将签名帧 DMA 进栈后，GA102 安全段 canary 校验失败，按设计写 `MAILBOX0=0x47` 后自旋（`CPUCTL=0x00000000`），loader 判 `ETimeout` 并干净回滚。
- 换成官方产物重制同盘后：`fnv1a32=0x0fe485ba`，`0x47` 消失，SELECTOR 写入、POST-GOP、HANDOFF-OUT 全对；进 Windows 后 ssdiag `VERDICT [ada]: UNLOCKED`。**provenance 假说实机闭环。**

## 平台与身份

| 项 | 值 |
| --- | --- |
| GPU | RTX 3080 20GB 魔改（GA102 `10de:2206`，BDF `01:00.0`，20480 MiB，VBIOS 未暴露；loader 读到 PROM 1 MiB、`signature=0xaa55`、crc32 `0x49b9848d`） |
| 主板 / CPU / RAM | Maxsun MS-TZZ H610ITX 2.5G（BIOS `5.24`，2022-08-15），i5-12400（6C/12T），32 GB（2×16 GB DDR4-3200） |
| OS / 驱动 | Windows 11 24H2 `26100.2033`；驱动 610.62（`32.0.16.1062`，2026-06-11） |
| 工具 | 官方 **v2.2.1**（built 2026-12-08），`make-usbroot.ps1 -Family localhost` → `ga102`，9 资产 SHA-256 过；`-NoInstallPrompt -NoMarkerPrompt -AutoRun off`，无 marker，U 盘 `H:` FAT32 7.4 GiB（`ESD-USB`） |
| 平台门控 | 纯 UEFI、CSM 关、Secure Boot 关、VT-d 关；独显直连、单卡；ReBAR 未注明 |

## 失败轮（2/2 确定性，附件两份 loader.log）

两轮日志逐位同形，仅 WprMeta DMA 地址不同：

```text
TX: V67 present - unlock mode (family-specific write chain), payload 64000 bytes fnv1a32=0x1e1ac00f
FWSEC: WPR2 verified
BOOTER fire: sec-imem 0x100+0x8900@dest0 dmem 0x8a00+0x6200 sig@0x10 meta=<LOW> cpuctl=0x50
BOOTER wait_plm: first-read FEAT_PLM=0xffffff8f ...
BOOTER forensic: CPUCTL=0x00000000 MAILBOX0=0x00000047 EXCI=0x00900100 TRANSCFG=0x00000114
TX: stock signature restored (booter-wait unwind)
TX: transaction failed: ETimeout { tolerated: false } - NOT retrying this session
HANDOFF-OUT: ... feat_plm=0xffffff8f ... canary=cleared(0x00000000/0x00000000) ... ga/ada:ss0_unlock=false ss1_unlock=false plm_open=false
```

- 轮 1 `meta=0x2e8ec000 [LOW]`，轮 2 `meta=0x31733000 [LOW]`；两轮均干净回滚后正常交棒进系统。
- `0x47` = GA102 载荷 `__stack_chk_fail` / canary 校验失败路径（`docs/booter-secure-re-keychain.md` §6、`docs/falcgen-manual.md`）；GA102 上此前无实机记录。
- loader 版本屏只担保 `BOOTX64.EFI` 本身，不担保盘上 assets 产物；`TX-ROOT-DIR` 清单显示盘上同时存在 `booter_load_ad102.bin`、`fwimage_ad102.bin`、`fwsignature_ad102.bin`、`v67-ga102-four-plm.bin` 等 9 资产。载荷由 assets 工具单独生成，与 GSP 来源（610.62 badge 路线）无关。

## 修复验证（2026-12-14 同日，报告者重测）

报告者把 `H:\v67-ga102-four-plm.bin` 换成官方 v2.2.1 产物（SHA-256 `2A0AA1F86D0B6AFFF5214D641D87D46DC98EF06ED908FF05D0DDBAD5FFB7E197`），冷启动重测，评论给出关键行：

```text
TX: V67 present - unlock mode (family-specific write chain), payload 64000 bytes fnv1a32=0x0fe485ba
BOOTER wait_plm: first-read FEAT_PLM=0xffffff8f ...
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0
```

进入 Windows 后 ssdiag 复查：`VERDICT UNLOCKED`（canary intact、SS0 `0x88888888`、SS1 `0x00000008`、READOUT_1 `0x00000000` full speed）。**失败与成功的唯一变量是盘上 payload 文件内容。**成功轮完整 `loader.log` 后于 2026-12-15 由报告者以 [gist](https://gist.github.com/biuobiu/4aa5e441a946d8a7ce2711edffdf5d52) 补交（59451 B，已镜像为 `loader-success.log`）：`fnv1a32=0x0fe485ba`、FWSEC WPR2 verified、`SELECTOR SS0=0x88888888 SS1=0x8`、原厂签名复原、PCIe FLR 后选择子存活（`POST-FLR: verified (selectors survive AON)`）、native-GOP verified 1920×1080、POST-GOP/HANDOFF-OUT 全对、`StartImage enter`。

## 官方载荷指纹对照（维护者回复给出）

| 产物 | SHA-256 | fnv1a32 |
| --- | --- | --- |
| 官方 v2.2.1 `assets generate` 的 `v67-ga102-four-plm.bin` | `2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197` | `0x0fe485ba` |
| #341 盘上的同名文件（两轮一致） | 未贴出 | `0x1e1ac00f` |

旁证：本仓 GA107 实机绿场（v2.2.0，同 ga102 家族资产链）日志 `fnv1a32=0x0fe485ba`；GA102 补丁表自引入未变，生成器内置钉版 SHA-256 硬校验，官方工具不可能产出 `0x1e1ac00f`。

## 为什么这能完整解释 0x47

逐位对照绿场（#323，GA102 `2216` / Z690，v2.2.0 全链绿）：scrubber 超时形态、FWSEC/WPR2、BOOTER fire 几何（`0x100+0x8900` / `0x8a00+0x6200`）、start-probe（`0x50→0x40→0x00`）全相同；唯一实质差异是终态 `MAILBOX0`（绿场为 meta 残留地址，本例 `0x47`）。booter 机制正常，但它 DMA 进栈的签名帧不是它认识的那套字节 → 全局 canary 均匀性不成立 → 按设计停机拒绝。报告者自己的排除逻辑反向成立：U 盘读损会让失败点漂移，而内容错误不漂移（两轮 `0x47` 同点）。

## 解锁 A/B（张量负载，报告者 2026-12-15 附）

跨 boot 对照（锁态 16:03 出厂态、解锁态 17:22 重放后），单位 TFLOP/s，N=4096 / 8192：

| 负载 | 锁定 | 解锁 | 比值（解/锁） |
| --- | --- | --- | --- |
| fp32_simt | 19.31 / 20.78 | 20.76 / 22.07 | 1.08 / 1.06 |
| tf32_f32acc | 28.14 / 30.48 | 52.70 / 54.39 | **1.87 / 1.78** |
| fp16_f32acc | 60.24 / 63.45 | 112.54 / 106.06 | **1.87 / 1.67** |
| fp16_f16acc | 111.57 / 110.87 | 113.65 / 109.50 | 1.02 / 0.99 |
| bf16_f32acc | 60.58 / 58.15 | 115.01 / 109.02 | **1.90 / 1.87** |
| int8_i32acc | 49.13 / 51.98 | 51.42 / 51.87 | 1.05 / 1.00 |

增益只落在张量核 FP16/BF16/TF32（~1.7–1.9×），SIMT/INT8 持平；两侧时钟都 ~1895 MHz（增益来自张量发射速率而非时钟）；canary intact、本轮无 TDR。这组数据把“门确实开了、且开的正是 FP32acc 张量路径”钉死在应用侧。

## 解锁成功后的大模型负载分析（strata + Qwen4-35B-A3B）

报告者测试环境：`Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS`，strata 引擎 0.1.77 / CUDA 13；`POST /v1/chat/completions`、stream、temperature=0；54.5K token prefill 期间 GPU 利用率 100%、功耗约 305–316 W（贴 320 W 墙）、SM 约 1900 MHz、显存约 17.1 GB。结果：

| 指标 | 锁定态（前一日） | 解锁态 |
| --- | --- | --- |
| decode | ~191 tok/s（130–150K 上下文，会话日志口径） | 215 tok/s（61-token 上下文）/ 189–210 tok/s（54K 上下文） |
| prefill | 2900–3300 tok/s（74K–120K 冷，同口径） | 2925 tok/s（87K 冷，同口径）；受控 54.5K 冷 = 4741 tok/s |

> 注意：prefill 的两侧不是同长度受控 A/B（54.5K vs 74K–120K），只能说明“没有可感知提升”，不能当作精确倍率。

### 实际执行的权重计算路径（strata CUDA）

| 阶段 | strata 路径 | 执行单元 / 指令 | 在解锁门内？ |
| --- | --- | --- | --- |
| decode（batch=1） | `iq_mmvq`：q8_1 激活 × IQ3_XXS 量化权重（Strata 自有 kernel） | `dp4a` int8 点积（CUDA core，IMLA0–3 路），且每 token 流式读权重 → 显存带宽受限 | **否**（dp4a 出厂全速） |
| prefill：MoE routed experts（主项） | llama.cpp MMQ（`moe_mmq.hpp`）或 Strata fused int8 kernel（`moe_fused_iq.cu`）：权重解码为 int8 tile，q8_1 激活 | `mma.sync.aligned.m16n8k32.row.col.s32.s8.s8.s32`（INT8 张量核，INT32 累加） | **否**（INT8 IMMA 出厂全速，1.00×） |
| prefill：dense 投影（attention/SSM/shared 等） | 权重反量化到 BF16/FP16 → cuBLAS `CUDA_R_16BF`/`CUDA_R_16F`，`CUBLAS_COMPUTE_32F`（FP32 累加） | HMMA BF16/FP16 · FP32acc | **是**，但在 35B-A3B 的 MoE 长 prompt 里占比小 |
| prefill 注意力/GDN/KV | FP16/BF16/FP32 混合 kernel | 大部分非被钳张量路径或份额小 | 少量 |

**结论**：解锁只还原 `FP16/BF16/TF32 × FP32 累加` 张量路径（FAQ #quant）；IQ3_XXS 的 decode 走 `dp4a`、prefill 的 routed experts 走 INT8 张量核（MMQ / fused int8），两条都在门外。MoE 的 routed experts 占 35B-A3B 权重与长 prompt 计算的大头，因此在门内的 dense 份额即使翻倍也会被 Amdahl 压得很小；再叠加 320 W 功耗墙，端到端看不到提升属预期，**不是解锁失败**。

### 报告者的 Strata 开关实测（2026-12-15）

- **`STRATA_PREFILL_MMQ=0`（强制 FP16 路径）**：manifest 确认 `every chunk runs 40 of 40 layers on the FP16 path`；同 boot、5.4 万 token 冷 prefill、cached=0，默认 MMQ vs FP16 路径两轮：**4511 → 2630 tok/s（1.71× 慢，TTFT 12.09→20.73 s）**、**4686 → 2871 tok/s（1.63× 慢，TTFT 11.64→18.99 s）**。GPU 指标：MMQ 100% util、313–317 W、~1890–1965 MHz；FP16 73–90% util、256–278 W、~1965 MHz。**路径确实切到了门内，但反量化开销 + 2 字节权重带宽压力导致净损失**，证实“FP16 路径未必比 MMQ 快”的预判。
- **`STRATA_PF_WMMA=1`**：源码层面不适用本模型（未实测）。`wmma_down_type` 白名单为 Q2_0/IQ4_NL 无条件，Q4_K/Q5_K/Q6_K/IQ3_S/IQ4_XS 需 `K%256==0`；本模型是混合量化，MoE 路由专家跨 IQ2_XXS/IQ2_XS/IQ2_S/IQ3_XXS/IQ1_M/Q8_0，全在白名单外，只有 66 个 IQ3_S down 够格——基本不生效。

### 想用上 30 系解锁后的张量核路径，可以怎么做

1. **让专家 GEMM 落到 FP16/BF16 × FP32acc**：
   - Strata：`STRATA_PREFILL_MMQ=0` 强制 prompt 专家走 FP16 路径（反量化到 FP16 + cuBLAS `CUBLAS_COMPUTE_32F`）——这条在门内，可做同长度受控 A/B；注意反量化开销 + FP16 峰值按 MAC 算只有 INT8 的一半，它更像“路径验证”，未必比 MMQ 快。
   - `STRATA_PF_WMMA=1`（FP16 张量核 tile、FP32 sum）在部分格式/版本可用；当前 `wmma_down_type` 白名单不含 IQ2_XXS/IQ2_XS/IQ2_S，而 Qwen4 GSQ-RCO IQ3_XXS 的 routed down 正含这些类型，需看所用版本是否覆盖。
   - 换引擎/格式：vLLM + AWQ/GPTQ 的 Marlin（W4A16，`mma.sync … f32.f16.f16.f32`）或 BF16/FP16 非量化模型/负载（ComfyUI、SDXL/Flux、FP16 LLM），这些才直接吃解锁增益。
2. **decode 单 token 不适合验证解锁**：显存带宽 + dp4a/kernel 延迟主导；要看收益用 prefill、长上下文、batch>1/投机解码等 compute-bound 形态。
3. **先做同 boot 门控对照**：cuBLAS FP16→FP32acc GEMM（预期 ~1.8–2×）与 INT8（~1.00×）并置，先证明门开了，再看 LLM 端哪条路径响应——把“解锁没生效”和“路径在门外”分开。

## 附件校验

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.log`（轮 1） | 56128 | `87cf187845f43a5c4acdf98fc83a0c0b675954d0f0bcaa5217eb64eaa888dc1e` |
| `loader-run2.log`（轮 2） | 56126 | `141ddaf3128139cb3027c2002673cf99608e25c9db292fa972590c4f2b1ac4d7` |
| `loader-success.log`（成功轮，gist） | 59451 | `7ffca9710e4c4c95bc595db7d6d1fa5f6e14bb9e08bdcfc748fc72f72d41abfb` |
