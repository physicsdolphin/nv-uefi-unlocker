# Issue #620 — PNY RTX 2060 6GB（TU106-200A `10de:1f08`）：rc7 Legacy 模式 1920→2304 CUDA，Superposition +7.75%（2027-01-02）

来源：[Issue #620](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/620)（报告者 `tanelaland-ui`，2027-01-01T21:12:57Z 提交；原 labels `report`，归档时补 `documentation`, `TU10X`, `desktop`；0 条评论；正文英文）。**没有附件**：无完整 `loader.log`/解锁后 `ssdiag`/GPU-Z 截图，数值来自正文与内嵌表。

## 结论先行

- **卡与平台**：PNY NVIDIA GeForce RTX 2060 6 GB（TU106-200A），`10de:1f08`，SUBSYS `196E:1314`，BDF `01:00.0`，VBIOS `90.06.3C.00.29`；Intel Core i5-6600K + ASUS Z170I PRO GAMING（BIOS `3805`，2018-05-16）+ 16 GB（2×8 GB DDR4-3000）；Windows 10 22H2 `19045.7943` + NVIDIA **560.94**（`32.0.15.6094`，**Legacy**，`EnableGpuFirmware` 未设置）；单独显 + 核显，HDMI 输出；UEFI FAT32 U 盘；Secure Boot Disabled、CSM 未核实、ReBAR 平台不支持、HVCI runtime Clear。
- **过程与配置**：官方 **v2.3.0-rc7**（无源码/EFI 修改）+ `ssdiag v0.9.14 (fix492-522)`；先尝试 `EnableGpuFirmware=1` 开 GSP，登录后 Windows 崩溃，移除该键恢复；随后在 Legacy 模式、未改驱动下解锁。`make-usbroot.ps1` 自动识别 `tu10x`，默认 all-gates V67 载荷、本地 DriverStore BADGE 固件；`tx.ini` 手工配置：
  ```ini
  chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
  wpr = small
  tpc_unlock = all-off
  quadro = false
  output = normal
  ```
  保留人工确认（无 marker/auto），UEFI 启动后正常链回 Windows。未刷 VBIOS/主板固件。USB builder 曾打印 Legacy 警告 `WILL TDR on the unlocked card`，但按 rc7 README 的 small-WPR 路径实测可用。
- **EFI/系统内结果**：EFI 过程完成并成功交棒 Windows Boot Manager；GPU-Z 确认配置 **1920→2304 CUDA、120→144 TMU、48 ROP、192-bit、6 GB、15→18 TPC、30→36 SM**。报告明确承认：**未独立核对 `loader.log` 的 EFI 分阶段/PLM/fuse-shadow/canary，未做解锁后 `ssdiag`，无完整 loader.log**。
- **性能**：Unigine Superposition v1.1，1080p Extreme，同 GPU/主板/CPU/驱动，无额外手动超频：**4333 → 4669（+7.75%，+336 分）**；未独立核实 GPU 频率、温度、功耗或与寄存器读回的同 boot 关联；无 CUDA/Tensor/RT 专项测试。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-620-body.md` | 5,381 | Issue 正文全文（英文） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- 无原始附件与完整日志/读回：证据等级为“报告者自述 + GPU-Z 配置 + 一次基准分数”，不是完整 EFI/ssdiag 双证。
- GSP 开启尝试导致 Windows 崩溃，原因未定位；成功轮为 Legacy 模式（驱动 560.94、2018 BIOS、ReBAR 不支持），不外推到其他平台/驱动。
- 单机单次，无长稳、无 CUDA 正确性测试、无时钟/温度/功耗采样；`quadro=false`，未验证 Quadro/Tensor 应用级表现。

## 关联

- 同 `1f08`：#338（Acer Nitro N50-600，首个完整 `1f08` 点）、#349（EVGA + ReBAR 8 GiB）、#516（rc6 30→36 SM + 5 min GEMM 逐位校验）、#523（仅 Quadro/SS 无 `tpc_unlock`）、#460（AM3+ Sabertooth）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU106 节；社区报告：`docs/community-reports{,.en}.md`。
