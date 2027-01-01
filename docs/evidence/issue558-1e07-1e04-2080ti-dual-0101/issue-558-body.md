## 硬件与双机复现摘要

在两台不同平台（MSI Z690 Windows 11 + MSI X299 Ubuntu 26.04）上，均在 **Secure Boot 全程开启** 下使用 **`v2.3.0-rc6`** 完成 RTX 2080 Ti 的 **Tensor 算力解锁 + `tpc_unlock = all-off` 开核 + 全自动免按键持久化**；并在 MSI X299 + RTX 2080 Ti 22GB 改装卡（`10de:1e04`）上，通过两段链载（`nv-uefi-unlocker` → `Scorpion's Rebar v1.9.6` → Ubuntu `pci=realloc`）绕过了 MSI 主板 UEFI SBR 挂死，成功达成 **70 SM + 96.25 TFLOPS FP16 + 32 GiB BAR1** 三合一满血。

---

### 机位 1：Windows 11 + RTX 2080 Ti 11GB (`10de:1e07`) — 72 SM 满血开核（Route A 自签 + 内置盘持久化）

- **平台**：i9-12900K / MSI MPG Z690 EDGE TI WIFI DDR4（BIOS `A.O0`）
- **显卡**：NVIDIA GeForce RTX 2080 Ti 11GB（`10de:1e07`，SUBSYS `37151462`，VBIOS `90.02.42.00.14`，330W）
- **系统 / 驱动**：Windows 11 26H2 (build 26300.10253)，驱动 `610.88`（**Legacy 模式** `GSP Firmware: N/A`，small-WPR 一次接受、无 TDR/Code 43）
- **Secure Boot**：**ON**（路线 A：`make-secureboot-cert.ps1 -Route A` 生成 RSA3072 证书追加进 MSI BIOS `db`，原厂密钥未动）
- **持久化方式**：Disk 0 末尾独立 200 MB FAT32 分区（不碰系统 ESP）+ `tx.ini`（`tpc_unlock = all-off` + `chain_target_disk` + `i_know_what_i_am_doing = 3`）+ 关闭自动 S3 睡眠
- **EFI 读回与实测结果**：
  - `TPC-EDIT: STATUS before=[0x1,0x1,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] active_tpcs=34->36 active_sms=68->72`（`GPC0.TPC0`、`GPC1.TPC0` 均为健康 `[OFF]`，`DEF=0`）
  - `HANDOFF-OUT: tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true | canary=intact`
  - 系统内 CUDA 实测：**`72 SM / 4608 CUDA cores`**，5 轮 SM 调度覆盖 `72/72`（`unwritten = 0`）全部 PASS。
- **ReBAR 现象记录**：在 MSI Z690 上尝试 `rebar = auto` + `rebar_realloc = best-effort` + `rebar_then_tx = true` 时，跑完后黑屏且风扇拉满（需 Reset 恢复）；去掉 `rebar` 臂后 100% 稳定。

---

### 机位 2：Ubuntu 26.04 + RTX 2080 Ti 22GB 改装卡 (`10de:1e04`) — 70 SM + 96.25 TFLOPS + 32 GiB BAR1（Route B MOK+shim + 链载 Scorpion's Rebar）

- **平台**：MSI X299 SLI PLUS (`MS-7A93`，BIOS `1.I0`)，纯 UEFI
- **显卡**：NVIDIA GeForce RTX 2080 Ti **22GB 改装卡**（`10de:1e04`，BDF `17:00.0`，VBIOS `90.02.30.40.50`，280W）
- **系统 / 驱动**：Ubuntu 26.04.1 LTS，内核 `7.0.0-56-generic`，`nvidia-driver-595-open`（`595.112.13`，**GSP 模式**），已配置 `/etc/modprobe.d/nvidia-runtimepm.conf`（`NVreg_DynamicPowerManagement=0x00`）防 RTD3 掉锁
- **Secure Boot**：**ON**（路线 B：`make-secureboot-cert.sh --route B` 生成本机 MOK + `.sbat` 补节 + `sbsign` + Ubuntu 微软签名 `shimx64.efi`，主板 `PK/KEK/db` 完全未动）
- **TPC 开核与 EFI 读回**：
  - 原始屏蔽位：`GPC0.TPC0` 为健康 `[OFF]`，`GPC4.TPC4` 带 `DEFECTIVE/DISABLE_CP` 标记（`STATUS before=[0x1,0x0,0x0,0x0,0x10,0x0,0x0]`）
  - `tpc_unlock = all-off` 精准打开 `GPC0.TPC0` 并安全保护跳过 `GPC4.TPC4`：`active TPC 34 -> 35, SM 68 -> 70`（`4480 CUDA cores`），5 轮 SM 调度覆盖 `70/70`（`unwritten = 0`）全部 PASS。
  - `HANDOFF-OUT: tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true | canary=intact`

#### MSI X299 ReBAR SBR 挂点与两段链载绕过实证
1. **原生 `rebar = read` 只读探针**：全绿通过（Config 与 XVE MMIO 侧 `0x88610/0x88bbc/0x88bc0` 全部存活，`LOCAL_MEMORY_RANGE` 准确读出 `22528 MiB`）。
2. **原生 `rebar = auto` 挂点**：`loader.log` 精确停在 **`GPU-SBR`** 阶段对根口 `0000:16:00.0` 发 Secondary Bus Reset 时硬死锁（与 MSI Z690 表现一致）：
   ```text
   GPU-SBR: parent port 0000:16:00.0 (sec=0x17 sub=0x17)
   GPU-SBR: pre-SBR port state - pmcsr=Some(8) lnkctl=Some(64) lnksta=Some(61697) (D0 ldis=false LA=true spd=x1 w=x16)
   ```
3. **无 SBR 两段链载方案（实测 100% 稳定、全程零接管）**：
   - U 盘 `/dev/sda1`（`NVUU-USB`）：`nv-uefi-unlocker v2.3.0-rc6`（`tpc_unlock = all-off`、`i_know_what_i_am_doing = 3`、`chain_target = \EFI\rebar\BOOTX64.EFI`） → 复用同一 MOK 签名的 [`Wallsy19/scorpions-rebar`](https://github.com/Wallsy19/scorpions-rebar) `v1.9.6`（走 PCIe Config `0x610`/`0xbc0` 零 SBR 开 32 GiB BAR1，详见 [scorpions-rebar#50](https://github.com/Wallsy19/scorpions-rebar/issues/50)） → Ubuntu `shimx64.efi`（内核参数加 `pci=realloc` 解决 X299 多根桥右边界 `0x387fffffffff` 导致的 BAR3 越界）。
   - **三合一实测验收**（同口径 4096³ cuBLAS GEMM，FP32 累加，16,777,216 元素全量校验 **0 错误**）：

| 指标 | 解锁前基线（68 SM / 256M BAR1） | 解锁 + 链载后（70 SM / 32G BAR1） | 提升 |
| :--- | :---: | :---: | :---: |
| **FP16 (FP32 acc)** | `55.71 ~ 57.45 TFLOPS` | **`94.91 ~ 96.25 TFLOPS`**（0 errors） | **+65% ~ +70%** |
| **FP32** | `14.19 TFLOPS` | **`15.07 ~ 15.43 TFLOPS`**（0 errors） | **+6.2% ~ +8.7%** |
| **Active SM / CUDA** | `68 SM / 4352` | **`70 SM / 4480`**（5 轮覆盖 70/70） | **+2 SM** |
| **BAR1 Memory Usage** | `256 MiB` | **`32768 MiB`**（21 GB 模型全量映射进 BAR1） | **128×** |

非常感谢作者与社区的硬核工程！两张 2080 Ti（含 22GB 改装卡）在 Secure Boot 全程开启下都非常稳定。
