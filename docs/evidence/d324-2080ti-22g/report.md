### 速览（TL;DR）
* **硬件 / 状态**：RTX 2080 Ti **22GB 魔改版 · TU102-300 非 A 核心**（`10de:1e04` / 22GB 魔改 VBIOS `90.02.33.00.3f` / **280 W 功耗墙上限**）；`v2.2.0` U 盘引导 + GSP 模式（`EnableGpuFirmware=1`）；PCIe `Gen3 x8`；Secure Boot OFF / HVCI OFF；`ssdiag` 读回 `UNLOCKED (override values live)` + `CANARY intact` + 双 `D0`；**含降压超频（已做严格同曲线 4 组 A/B）**。
* **理论算力（同曲线 A/B）**：`4096³` FP16→FP32 累加 **`54.65 → 90.56 TFLOPS`（`1.66×` / 峰值 `95.19`）**、`8192³` **`54.17 → 83.98`（`1.55×`） / `58.47 → 85.24`（`1.46×`）**；每 GHz 效率 **`1.75× ~ 1.92×`**；每瓦能效最高 **`0.369 TF/W`**；FP32 对照全平（`0.99× ~ 1.02×`）。
* **ComfyUI 端到端（同 `PyTorch 2.9.1+cu130` 严格单变量）**：
  * **FP16 模型（Anima 1.0 MP / 2.0 MP）**：净提速 **`+12.8% ~ +16.2%`**（`1.0 MP` 热机 `4.67s → 4.02s`，最快 **`3.93s`**；`2.0 MP` `10.91s → 9.58s`）。
  * **INT8 模型负对照（Krea2 `int8_convrot` 2.07 MP）**：**`41.28s → 40.67s`（`+1.5%` 基本持平）**，端到端印证 Turing 上 INT8 Tensor Core 未受限速。
* **稳定性与待机**：全程 0 TDR / 0 驱动重置；干净后台解锁态可正常进 **`P8`（~26 W / 37°C）**；S3/S4 睡眠未测。

---

### 1. 测试环境与四组 A/B 变量控制
* **工具与软件**：`nv-uefi-unlocker v2.2.0` / `ssdiag v0.8.21` / NVIDIA Driver `596.21`（GSP 开启）/ `PyTorch 2.9.1+cu130` / `CUDA 13.0` / ComfyUI `v0.46.0`
* **平台**：Intel i9-13900HK (ES) + Z790I DDR4 PLUS + 32GB DDR4-3200 + Windows 11 25H2 (26200.9974)
* **A/B 隔离**：未解锁态（组 1/2）经**彻底关机断电（rail-off）冷启动**从硬盘引导；解锁态（组 3/4）经重启从 U 盘引导解锁进入 Windows。
* **四组曲线设计**（均设非 A 上限 `280 W` 墙，显存 `6800 MHz` P2）：
  1. **组 1（低压未解锁）**：针对解锁后 280W 墙特调的 `700~800 mV` 低压斜坡曲线（`800 mV @ 1740 MHz` 封顶），未解锁基线。
  2. **组 2（最佳未解锁）**：日常生图最优的常规降压曲线（`875 mV @ 1875 MHz` 封顶），未解锁基线。
  3. **组 3（理论最佳解锁）**：同组 1 低压优化曲线，解锁态（280W 墙内 GEMM 烤机最强）。
  4. **组 4（实际最佳解锁）**：同组 2 常规高频曲线，解锁态（实际 ComfyUI 生图最快）。

---

### 2. 四组浮点算力、频率、电压与功耗对比（PyTorch cuBLAS GEMM）

| 测试项 | 组 1：低压未解锁<br>(`806mV@1740`) | 组 2：最佳未解锁<br>(`875mV@1875`) | 组 3：理论最佳解锁<br>(`800mV 低压优化`) | 组 4：实际最佳解锁<br>(`875mV@1875`) | 组 1→3 增幅 | 组 2→4 增幅 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **FP32 `4096³`**（对照） | `13.41` (`1725MHz/248W`) | `13.04` (`1740MHz/254W`) | `13.33` (`1740MHz/249W`) | `13.28` (`1650MHz/254W`) | `0.994×` | `1.018×` |
| **FP32 `8192³`**（对照） | `13.66` (`1725MHz/247W`) | `13.40` (`1725MHz/255W`) | `13.58` (`1725MHz/244W`) | `13.72` (`1665MHz/258W`) | `0.994×` | `1.024×` |
| **`4096³` FP16→FP32** | **`54.65`** (`1740MHz/806mV/202W`) | **`58.65`** (`1875MHz/875mV/247W`) | **`90.56`** (`1620MHz/793mV/245W`) | **`85.97`** (`1545MHz/800mV/245W`) | **`1.66×` (+65.7%)** | **`1.47×` (+46.6%)** |
| **`4096³` FP16→FP16** | `54.65` (`1740MHz/806mV/202W`) | `58.12` (`1875MHz/875mV/245W`) | **`90.06`** (`1605MHz/750mV/244W`) | `86.12` (`1530MHz/750mV/247W`) | **`1.65×` (+64.8%)** | **`1.48×` (+48.2%)** |
| **`8192³` FP16→FP32** | **`54.17`** (`1740MHz/806mV/226W`) | **`58.47`** (`1875MHz/875mV/277W`) | **`83.98`** (`1545MHz/737mV/251W`) | **`85.24`** (`1425MHz/737mV/250W`) | **`1.55×` (+55.0%)** | **`1.46×` (+45.8%)** |
| **`8192³` FP16→FP16** | `54.30` (`1725MHz/806mV/212W`) | `58.93` (`1875MHz/875mV/266W`) | `84.56` (`1530MHz/737mV/248W`) | **`86.00`** (`1440MHz/737mV/243W`) | **`1.56×` (+55.7%)** | **`1.46×` (+45.9%)** |
| **每 GHz（`4096³`/`8192³`）** | `31.41` / `31.13` | `31.28` / `31.18` | **`55.90`** / **`54.35`** | **`55.65`** / **`59.82`** | **`1.78×` / `1.75×`** | **`1.78×` / `1.92×`** |
| **每瓦能效（`4096³`/`8192³`）** | `0.271` / `0.240` | `0.238` / `0.211` | **`0.369`** / **`0.334`** | **`0.351`** / **`0.341`** | **`+36.2%` / `+39.2%`** | **`+47.5%` / `+61.6%`** |
| **满载温度（`4096³`/`8192³`）** | `50°C` / `53°C` | `50°C` / `55°C` | `49°C` / `52°C` | `51°C` / `55°C` | `-1°C` / `-1°C` | `+1°C` / 持平 |

> *单位：算力 `TFLOPS`，每 GHz `TFLOPS/GHz`，每瓦能效 `TF/W`。*

---

### 3. ComfyUI 端到端生图实测（全程 0.25s 实时功耗/电压/频率监控）

> 所有 4 组均在相同 `PyTorch 2.9.1+cu130` 环境下严格单变量对比。Anima 为 `anima-turbo-v1.1`（FP16 / 8 步 / CFG 1.0 / `euler_ancestral` / 6 LoRA，1.0MP 取冷启后 15 张热机均值，2.0MP 取第 2 张热机）；Krea2 为 `krea2_turbo_int8_convrot`（INT8 量化 / `1080×1920` / 10 步，取第 2 张热机）。

| 工作流 / 精度 | 组 1：低压未解锁 | 组 2：最佳未解锁 | 组 3：理论最佳解锁 | 组 4：实际最佳解锁 | 组 1→3 净提升 | 组 2→4 净提升 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Anima `1.0 MP`** (FP16) | `4.92 s`<br>`1725MHz/806mV/197W` | `4.67 s`<br>`1860MHz/875mV/239W` | **`4.36 s`**<br>`1725MHz/800mV/212W` | **`4.02 s`** (最快 **`3.93s`**)<br>`1875MHz/875mV/255W` | **`+12.8%`** (`-11.4%`) | **`+16.2%`** (`-13.9%`) |
| **Anima `2.0 MP`** (FP16) | `11.50 s`<br>`1725MHz/806mV/209W` | `10.91 s`<br>`1860MHz/875mV/246W` | **`10.13 s`**<br>`1725MHz/800mV/222W` | **`9.58 s`**<br>`1852MHz/868mV/250W` | **`+13.5%`** (`-11.9%`) | **`+13.9%`** (`-12.2%`) |
| **Krea2 `1080×1920`** (INT8 负对照) | `41.21 s`<br>`1725MHz/806mV/235W` | `41.28 s`<br>`1785MHz/868mV/255W` | `40.76 s`<br>`1725MHz/800mV/236W` | `40.67 s`<br>`1785MHz/868mV/258W` | `+1.1%`（持平） | `+1.5%`（持平） |

---

### 4. 核心观察与 300 非 A 核心特别说明
1. **TU102-300 非 A 核心（`10de:1e04`）功耗墙限制 vs 300A 潜力**：
   * 本卡为 **300 非 A 核心**，VBIOS 上限锁死 **`280 W`（112%）**。解锁后纯 GEMM 烤机很快触发核心分路功耗墙（`SW Power Cap` ~250 W），频率被压至 `1425 ~ 1620 MHz`，无法像未解锁时那样在烤机中跑到 `1875 MHz`。
   * 若为 **TU102-300A 核心（`10de:1e07`）+ 高功耗墙（320~380 W+）魔改 VBIOS**，按本机实测 `~55.5 TFLOPS/GHz` 推算，稳态维持 `1800~1850 MHz` 时算力有望直接突破 **`100+ TFLOPS`**。
2. **FP16 vs INT8 端到端精准印证**：同环境下 FP16 扩散模型（Anima）稳定获得 **`+12.8% ~ +16.2%`** 净提速（1MP 破 4 秒达 `3.93s`），而 INT8 量化模型（Krea2 `int8_convrot`）解锁前后几乎持平（`+1.1%~+1.5%`），完美符合 Turing 仅限制 FP16 累加、不限制 INT8 的硬件特征。
3. **调校取舍**：烤机受非 A 功耗墙限制工作在 `737~793 mV`（组 3 最强），而 ComfyUI 生图不撞 280W 墙工作在 `868~875 mV`（组 4 最快）；将低压优化斜坡与高频甜点拼接成一条曲线即可兼顾。

---

<details>
<summary>点击展开硬件清单（<code>ssdiag --inventory</code>，已脱敏磁盘卷标）</summary>

```text
===== ssdiag inventory v0.8.21 (read-only; no admin, no driver) =====
OS:      Windows 11 25H2 build 26200.9974
CPU:     Genuine Intel(R) 0000 (family 6 model 0xba stepping 2, 14 cores / 20 threads)
BOARD:   Intel i9-13900HK(ES) (board: Intel Z790I DDR4 PLUS)
BIOS:    By Leo-Final (11/23/2023)
RAM:     32504 MiB physical, 2x 16384 MiB @ 3200 MT/s
GPU 1:   NVIDIA GeForce RTX 2080 Ti (22GB modded, TU102-300 non-A)
GPU 1 PCI: 10de:1e04 SUBSYS 1E0410DE BDF 01:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.02.33.00.3f (nvapi)
GPU 1 driver: 32.0.15.9621 (596.21), dated 4-13-2026; EnableGpuFirmware = 1 (GSP firmware mode)
PLATFORM: vulnerable-driver blocklist = OFF | HVCI = OFF | Secure Boot = OFF
ADVISORY: none of the known pre-flight cautions apply
```

</details>

<details>
<summary>点击展开 <code>ssdiag v0.8.21</code> 管理员读回实证（<code>UNLOCKED / canary intact / full speed</code>）</summary>

```text
===== GPU 1/1: PCI\VEN_10DE&DEV_1E04&SUBSYS_1E0410DE&REV_A1 =====
config-space link caps (bus 1 dev 0 fn 0): LnkCap max Gen3 x16 | LnkSta Gen3 x8 (downgraded) | LnkCap2 [Gen1,Gen2,Gen3] | LnkCtl2 TLS Gen3
POWER: card PMCSR = D0 (0x0008)
POWER: root port 00:01.0 VEN_8086&DEV_A70D PMCSR = D0 (0x0000) -> rail intact
POWER: RTD3 policy = absent (driver default: runtime D3 allowed)
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
--- FEAT cluster (Turing 0x4096xx) ---
  turing 0x4096xx      PLM       0x00409650= 0xffffffff (OPEN)
  turing 0x4096xx      SS0       0x00409664= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  turing 0x4096xx      READOUT   0x00409668= 0x00000000 [full speed]
  turing 0x4096xx      SS1       0x0040966c= 0x00000008 [0*]
---
  GR_TOPO_409604 0x00409604 = 0x0b060006
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

</details>
