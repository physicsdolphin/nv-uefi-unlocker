# GP102 `10de:1b06`（GTX 1080 Ti）`romoverride` 车道：SBR + 工具 PMU probe → final 片段链 → Windows 驱动加载读回（2027-01-02）

来源：8 卡 1080 Ti 服务器单卡（`--select 09`，`PCI\VEN_10DE&DEV_1B06&SUBSYS_376B1458&REV_A1\6&f0ce26e&0&00800018`，BAR0 `0xbe000000`，`PMC_BOOT_0=0x132000a1`，PROM sha256 `faee198014498928a5fde6b276628277fb8f074d31a8bea38048d6d29cee6c47`）。原始控制台输出见 `raw-console-transcript.txt`（用户粘贴原文，未改写）。

## 背景：为什么改走工具自己的 PMU probe

此前 `romoverride` auto-apply 依赖 Windows 驱动加载 probe 覆盖后拒启（code 43）并在 PMU DMEM 留下 H0/H1；实机在 SBR + 启用后确实得到 code 43，但随后读 PMU DMEM 找不到 `BRSS`。只读诊断 `--pascal-pmu-dmem-dump` / `--pascal-pmu-imem-dump` 实测：

- DMEM 全体 `0xDEAD5EC2`（Falcon reset scrub 填充）；
- IMEM 非安全与 secure(bit28) 两个 bank 全为 `0xF0A00040`（逐 dword 指针读与 `READ_AUTOINCR` 流式读一致）；
- `IMEMC=0x81000000`（bit31 secret scrubber active，bit24 AINCW）；
- `SCTL=0x3002`、`CPUCTL=0x20`、`EN_SW_OVERRIDE=0`、`PTOP_SCRATCH1=0`，即冷态。

结论：Windows 驱动失败启动清理会把 PMU 复位到冷态 scrub 状态，oracle 不残留。于是 `auto-apply` 改为：PnP 禁用 + SBR → **工具自己的 PMU probe**（patched + stock trailer，预期 mailbox `0x7000`）→ 捕获 H0/H1 → 重建并写入 final `romOverride` 片段链 → 再次 SBR + 启用 Windows 驱动加载 final 镜像 → 回读校验。

## 本次成功流程

1. **`--pascal-reset-default --select 09`**：清除旧 4 个 `romOverride` 片段（无 `vbios` 值）；PnP 禁用 problem=22 → 上游 `07:10.0` SBR → 恢复配置 → 启用 problem=0；读回 `EN_SW_OVERRIDE=0x0`、`OPT_TPC_DISABLE=0x2000001`、`GPC_FS=[262148, 262149, 262149, 262149, 262149, 262148]` → stock 28 TPC / 28 SM。
2. **`--pascal-phase arm --pascal-force-multi-tpc`**：未带 `--pascal-force-multi-tpc` 时拒绝（计划释放 2 TPC：`0x2000001`，`STATUS_OPT_TPC=[1,0,0,0,0,1]`）；带 force 后 preflight 遇到一次 `GPC0_FS unreadable`，自动 disable-enable 循环恢复（problem=0）后完成 arm：写入 **4 个 probe 片段**（132 B image diff），整链读回校验通过。镜像计划：trailer `0xcc25`，payload 123 B，patched 812 steps，PMU upload writes devinit 9279 / preos 4319。
3. **`--pascal-phase auto-apply --pascal-force-multi-tpc`**：
   - 禁用设备（problem=22），上游 `07:10.0` 无热插拔（`slot_cap=0x800c80`），`sbr[probe]`、`sbr[override-probe]`；
   - PMU probe 上传按预期被拒：`mailbox=0x00007000 CPUCTL=0x00000010`；
   - 捕获 `BRSS @PMU DMEM 0x48c (shift=0 aincr=0x0)`，`H0=d5b973499cc5e03e57d47a7103c01b9e`，`H1=3ca6f108a499339d9cae068d1f1b16a1`（相对 `+0x24/+0x44`）；
   - 重建 final 镜像并写入 `romOverride` 链：**5 个 final 片段**，checksums repaired=1，整链读回校验通过；
   - 再次 SBR（设备已 problem=22，跳过 disable）→ `pnputil /enable-device` 成功 → `romoverride auto-apply DONE: final image loaded and read-back verified`（工具内部回读判据通过）。

## 判据与限制

- 成功判据：`romoverride auto-apply DONE` 由 `override_final_readback_bad` 驱动；该函数在 final 驱动加载后轮询并运行 `readback_verify`，检查 `EN_SW_OVERRIDE=1`、`OPT_TPC_DISABLE=0`、`STATUS_OPT_TPC`、`GPC_FS`（期望各 `0x40005`/262149）、8 只 Row0/1 影子、`FUSECTRL` idle、`PTOP_SCRATCH1` DEVINIT_COMPLETED 等。原始 transcript 未打印逐项 readback 行，但以 DONE 表示通过。
- **本次 transcript 未附 GPU-Z/CUDA 系统外复核**（计划期望 30 TPC / 30 SM / 3840 cores；GPU-Z 3840 shaders 待复核）；未测性能、长稳、S3/S4。
- 这是单卡单次流程；`--pascal-force-multi-tpc` 为本次 2 TPC 释放的显式诊断/风险接受参数。
- final `romOverride` 片段链目前仍在注册表；确认 GPU-Z/CUDA 后应执行 `ssdiag --pascal-unlock-clear --select 09` 清除并读回确认（易失解锁态在下次驱动加载/重启前仍有效，但覆盖不应常驻）。
- IMEM/DMEM 原始 dump 未随本目录归档（此前已确认全部为 scrub 填充）；关键字段见上。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `raw-console-transcript.txt` | 用户粘贴的完整控制台 transcript（reset-default、arm、auto-apply；含中文 PnP 输出） |
| `README.md` | 本说明 |
| `SHA256SUMS.txt` | 本目录 SHA-256 清单 |
