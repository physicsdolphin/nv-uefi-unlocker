# Issue #465 — RTX 3080 20GB（GA102 `10de:2206`）/ HUANANZHI X11D-16D + Ubuntu 26.04：EARLY 456 PciIo reconnect 活锁绕过，解锁成功（2026-12-30）

来源：[Issue #465](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/465)（报告者 `KirbyScarlet`，2026-12-30T16:44:15Z 提交；归档日期 2026-12-31）

## 结论先行

- **新平台**：首个 HUANANZHI X11D-16D（AMI BIOS 5.14，2024-10-19；2× Xeon Platinum 8259CL 48C/96T；510 GiB RAM；ASPEED BMC；无 iGPU）报告。GPU1 RTX 3080 20GB（GA102 `10de:2206`，SUBSYS `146D10DE`，VBIOS `94.02.27.00.14`，BDF `0000:af:00.0`，68 SM，20,480 MiB，与 #235/#210/D#211/#109 同 ID/子系统/VBIOS 的改卡形态）；GPU2 RTX 5060 Ti 16GB `10de:2d04` 为 out-of-scope，按预期跳过。
- **Linux 环境**：Ubuntu 26.04.1，kernel `7.0.0-56-generic`，NVIDIA Open Kernel Module `620.70.10`，GSP active；Secure Boot OFF、CSM OFF、ReBAR 未改（BAR1 256 MiB）；console 在 ASPEED BMC，3080 无显示输出。
- **Run A（失败，无绕过 marker）**：loader 卡在 `EARLY: reconnect pass over 456 PciIo handles (NVIDIA display skipped)`，`loader.log` 仅 27 行，无 TX 段、无 GPU 写，随后断电重启。与 #277 的 `ConnectController` 活锁同类，但 456 个 handle 远多于已有的 32/36 记录。
- **Run B（成功）**：加空文件 `tx-no-early-reconnect.txt` + `tx.ini`：`chain_target=\EFI\ubuntu\shimx64.efi`、`output=ultrafast`、`i_know_what_i_am_doing=5`。日志：`EARLY: \tx-no-early-reconnect.txt present - reconnect pass SKIPPED this boot`；`CHAIN: reconnect pass skipped (ultrafast - nothing it binds was ever detached)`。
- **为何两者都要**：`tx-no-early-reconnect.txt` 只跳过 EARLY 一次调用（`loader/src/main.rs:197-201`）；CHAIN pass 仍调用 `chainload::reconnect_block_devices`（`loader/src/chainload.rs:227-241, 256-265`）。只加 early marker 会把挂死点移到 CHAIN（D#297）；`output=ultrafast` 让 CHAIN pass 跳过 reconnect（`loader/src/config.rs:245-246`、`loader/src/main.rs:118`），代价是减少诊断输出。
- **成功事务读回**：payload `v67-ga102-four-plm.bin` 64,000 B、fnv1a32 `0x0fe485ba` 匹配；`FWSEC: WPR2 verified`；`BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff after ~30300us`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x280) READOUT_0 0x823814=0x233->0x300`；`POST-FLR: verified (selectors survive AON)`；canary intact；`FINAL` DMA/BME clean；`HANDOFF-OUT` `ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；链回 `\EFI\ubuntu\shimx64.efi`。
- **系统内只读 FEAT 复读（2026-12-31 00:42 +08:00）**：`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0x00000000`、`QUADRO=0x03900888`、`READOUT_0=0x00000300`，与 loader `HANDOFF-OUT` 一致；driver init 未回锁。未跑完整 `diag-unlock.py` verdict。
- **性能（仅解锁态，无锁定基线）**：PyTorch 2.11.0+cu128 / CUDA 12.8，torch.matmul，5 warmup + 20 timed 中位：320 W / 240 W 下 FP64 0.46/0.46、FP32 (TF32 off) 21.72/18.71、TF32 54.41/46.50、FP16 105.58/91.07、BF16 109.41/92.06 TFLOP/s；240 W 限制使 FP32/TF32/FP16/BF16 下降约 14–16%，FP64 不变。
- **附带观察（独立于解锁）**：2026-12-30 20:52:10 +08:00 运行 repo main `tools/diag-unlock.py --bdf 0000:af:00.0` 全量只读扫描时，3080（ComfyUI 占 18,747 MiB VRAM）记录 Xid 62（GSP PMU halted）、Xid 154（PF FLR recovery）、Xid 45；扫描 3 s 后结束，随后 nvidia-smi 报 `ERR! / GPU requires reset`，普通重启恢复。代码审计默认扫描路径只读（本次未传 `--reapply/--fuserows/--ovr-race`），故仅记时间相关性、不证明因果；报告者建议另开 Bug report。
- **固件 NVRAM 备注**：固件自动创建 USB UEFI 启动项并放到 BootOrder 第一（BootCurrent=0002）；loader 未写 NVRAM。
- **secret gist 未归档**：正文链接为 secret gist `https://gist.github.com/KirbyScarlet/95a0a7d64bfe0dd7bc997ad3541d20aa`，未镜像；正文快照保留链接与关键日志行。归档仅含 `issue-465-body.md`。

## 限制

- 未做锁定基线；驱动 620.70.10 比 #235 的 595.99.02 新；S3/S4、20 min soak、Windows 未测；未跑完整 `diag-unlock.py` verdict；仅解锁态 FEAT 只读确认。
- `SCRUB: SEC2 fired but handoff stuck at 1` / `scrubber did not complete (ETimeout { tolerated: false }) - proceeding...` 是已知容忍形态，其后的 FWSEC/booter/selector/POST-FLR/HANDOFF 读回全部通过。
- 需要同时使用 `tx-no-early-reconnect.txt` 与 `output=ultrafast` 才能绕过；更干净的修法（给 CHAIN pass 单独 marker 或仅在 `reconnect_block_devices` 跳过 `ConnectController`）尚未实现。

## 文件

| 文件 | 说明 |
| --- | --- |
| `issue-465-body.md` | Issue 正文快照（含 gist 链接、关键日志、性能表、Xid 观察） |
| `SHA256SUMS.txt` | 归档文件 SHA-256 清单 |
