# Issue #339 — Dell OEM RTX 4070（AD104 `2786`）+ Alienware Aurora R16

来源：[issue #339](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/339)（2026-12-12 报）
原始附件：[loader.log](https://github.com/user-attachments/files/36267509/loader.log) · [ssdiag-0.8.24.txt](https://github.com/user-attachments/files/36267510/ssdiag-0.8.24.txt)
归档日期：2026-12-13

## 为什么单独立档

- **本项目记录中首个 Dell OEM `2786` / Alienware Aurora R16 样本**（SUBSYS `1028:513A`），也是 `2786` 的第三个成功点（前两点：#305 ASUS B550M-K headless、#334 Gigabyte B550M DS3H 有显示）。
- **Dell/Alienware 固件在 F12 一次性菜单里列出并启动了内部 FAT32 分区**（卷标 `UNLOCK`），不是所有固件都会这样做——这是内部分区免 U 盘形态的一个正面样本。
- 同 boot `ssdiag` 确认 `VERDICT [ada]: UNLOCKED`；性能用 llama.cpp prefill 做应用层 A/B，明确不是张量 GEMM 倍数。

## 平台与进入方式

| 项 | 值 |
| --- | --- |
| 机器 | Alienware Aurora R16（desktop），BIOS 2.26.0 |
| OS / 驱动 | Windows 11；NVIDIA 617.24（DriverStore `32.0.16.1724`，LEGACY 模式） |
| GPU | RTX 4070 12 GB，AD104 `10de:2786`（Dell OEM，SUBSYS `1028:513A`，board `2786-251-A1`，BDF `01:00.0`，VBIOS `95.04.3e.c0.7e`，未改） |
| 显示 | 4070 驱动唯一显示器；无 iGPU、无 eGPU |
| 固件 | UEFI；Secure Boot OFF；ReBAR 有（报告称 3 个 resizable BAR） |
| 构建 | `make-usbroot.ps1 -InstallTo U:\`；badge 模式；maker 识别 `10de:2786 -> ad102`；9 文件；分区上逐文件 SHA-256 回读；`v67-ad102-four-plm.bin` 在位 |
| 进入 | 内部 FAT32 分区（卷标 `UNLOCK`），F12 一次性菜单启动；loader 自身 `Boot1006`，链回 `Boot0005`（Windows Boot Manager） |

## 操作过程中的两个运维事实

- **BitLocker 自动加密了新 FAT32 分区**：需要先 `manage-bde -off U:` 关掉该分区加密，固件才能读；同时挂起 C: 的 BitLocker，并把恢复密钥先移出本机（关 Secure Boot 可能触发恢复提示）。
- **Run 1 无 marker**：到 CONFIRM 后放 30 s 超时 → ABORT 回 Windows，零 GPU 写（确认闸门按设计工作）。
- **Run 2 armed**：分区根放 `i_know_what_i_am_doing.txt`，5 s 倒计时自动执行。

## EFI 读回（loader.log）

- 版本：`nv-uefi-unlocker v2.2.1 (built Tue 2026-12-08 00:24:41 +08:00)`。
- identity：`SAMPLE PMC_BOOT_0 chip-id = 0x194000a1`；`WPR2_LO=0x1ffffe00`、`WPR2_HI=0`。
- FWSEC：`WPR2 low=0x2ff8000 high=0x2ff8e00 expected_page=0x2ff800` → `FWSEC: WPR2 verified`。
- booter：`POST-BOOT: SEC2 MAILBOX0=0x67b00001` → `TX: execution verified`。
- selectors：`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`POST-FLR: verified (selectors survive AON)`。
- 显示：`NATIVE-GOP: verified GOP child (2560x1440)`、`complete (display path verified)`。
- 交棒：`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`；`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；`FINAL: transaction complete`；`BRIDGE-BME restored 0x0007 -> 0x0003`。
- 链载：`CHAIN-BOOT: self=Boot1006` → `Boot0005`（Windows Boot Manager）；`CHAIN-BOUNDARY: StartImage enter`。
- 内存图：`CHAIN-MEMMAP: 103 descriptors ... largest block 1449 MiB`；`TX-ASSET-CACHE: cleared 11 entries, 27171812 bytes`。距 #146 的 1024 条失败线很远。

## 系统内读回（ssdiag 0.8.24）

- `PLM 0x00823804=0xffffffff (OPEN)`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT_1=0x00000000 [full speed]`。
- `CANARY_A/B = 0x0164c0de/0x0165cafe -> intact`。
- `VERDICT [ada]: UNLOCKED (override values live)`；`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`。
- 平台行：Secure Boot OFF、HVCI ON、vulnerable-driver blocklist ON；pmxdrv 加载后已移除（报告注明 blocklist 未拦）。

## 性能（llama.cpp prefill A/B，同 boot / 同会话）

运行条件（报告）：runtime b12977，CUDA 12.4，batch 256，固定 1517-token prompt，3 次重复，temperature 0。

| 模型（GGUF） | locked prefill t/s | unlocked prefill t/s | 变化 |
| --- | ---: | ---: | ---: |
| hauhau-qwen3.6-35B-A3B | 831 | 829 | ~0% |
| deepseek-r1-qwen-14B | 2005 | 2179 | +8.7% |
| gemma4-12B | 1813 | 1948 | +7.5% |
| qwen4-35B-A3B | 66 | 77 | +16.8% |

Token decode 吞吐不变。

**读法**：GGUF 推理的 prefill/decode 主要受显存带宽与 kernel 选择约束，不是 FP16/BF16 张量 GEMM 的发射率上限；解锁只解除 FEAT 速率钳制，所以这里出现“modest and uneven”的 +0%~+16.8% 是合理的。尤其 hauhau-qwen3.6-35B-A3B 这一档接近持平，不能反推解锁失败（具体差异取决于 kernel/批处理/模型图路径）；反过来，也不能把这组数字当成张量 GEMM 的倍数。报告者明确自注没有做 tensor-GEMM microbenchmark。

## 限制（报告自报 + 本记录）

- 无 tensor-GEMM 微基准；只有应用层 prefill A/B。
- 无带外恢复测试；单卡单屏桌面，挂起只能手动恢复。
- 解锁易失；单次 live session，S3/S4/长稳未测。
- 事务期间 Secure Boot OFF、C: BitLocker 挂起；新 FAT32 分区必须先关 BitLocker 才能被固件读取。
- 单机单卡；不构成 `2786` 全体的结论。

## 附件校验

原始文件未镜像入仓；下表便于重新抓取后逐字节核对。

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.log` | 60703 | `671b9b5f8d347e2e891af28c02a00c0164c9d775ed643031d8afbdd96e4fb2eb` |
| `ssdiag-0.8.24.txt` | 66798 | `172c49cee02674c76301dccfcb41f3900c7934a60b892159402b87ac904d39ff` |
