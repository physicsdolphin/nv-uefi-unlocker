# Discussion #386 — RTX 4090 24GB（AD102 `2684`）HP OMEN 45L：EFI + Windows 双读回与 LLM 工作负载（2026-12-29）

来源：[Discussion #386](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/386)（报告者 `ankokucao`，2026-12-29；归档日期 2026-12-30）

## 结论先行

- 在 **HP OMEN 45L GT22-1xxx（HP 8A96）+ i9-13900K + BIOS F.32** / Windows 10 21H2 `19044.7807` + 驱动 **616.92 Legacy RM** 上，RTX 4090 24GB（AD102 `10de:2684`，SUBSYS `103c:8b37`，BDF `01:00.0`，VBIOS `95.02.18.80.cd`）以 FAT32 U 盘一次性启动（纯 UEFI，Secure Boot OFF，30 s 确认门 Enter，无自动运行 marker）完成 EFI 事务。
- 报告者使用本地 `cargo efi-tx` 构建（`main 2843c1e01b8e543cfbbda6fb92b58335b57e7233`，banner `v2.3.0-rc-ampere-diag`，构建时间 2026-12-29 15:33:03 +08:00）；资产为 `ga102,ad102` 双家族 U 盘，固定 NVIDIA 610.43.03 源包 SHA-256 通过，GSP image 来自本机 DriverStore（badge route），本次正确路由到 `ad102`（64,000 B AD102 V67 payload）。
- **EFI 读回**：`FWSEC WPR2 verified`；`POST-BOOT FEAT_PLM=0xffffffff SS0=0x60440005 SS1=0x6`；`SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x59f2e00`；`WPRCFG=0xfffff0ff FBPA=0xffffff0f WPR=0xffffffff`；`SELECTOR RESULT SS0=0x88888888 SS1=0x8`；`POST-FLR: verified (selectors survive AON)`；`POST-GOP FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000`；`CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff`；`LoadImage ok` / `StartImage enter`。
- **Windows 同次启动读回**：`ssdiag 0.7.6 --select 2684`（只读，无 `--reapply`）读出 `PLM=0xffffffff (OPEN)`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT_1=0x00000000 [full speed]`、`CANARY_A/B=0x0164c0de/0x0165cafe -> intact`、`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`，随后临时驱动服务已移除。确认 616.92 Legacy RM 接管后没有回锁。
- 当前 BAR1 为 32 GiB；本次**没有**执行 64G BAR1 或 TPC override 写操作。`ssdiag` 报告 8 个 TPC override candidates，仅作原始观察，不表示 CUDA Core 已增加。
- **LLM 测试（Magpie / Qwen3.8 Flash Next，`strata/qwen3.8-flash-next-iq3_s`）**：4 次 6.5k prompt 预填充 + 800 token 生成，取中位数、避开 KV cache 命中。解锁前记录 prefill ~2900 tok/s、decode ~110 tok/s；解锁后实测 prefill ~3400 tok/s（峰值 3830，约 +17%）、decode ~138 tok/s（峰值 151，约 +25%）。

## 判读与限制

1. **完整 EFI + 同 boot Windows 双读回**，且 Windows 侧为 616.92 Legacy RM；该记录不改变既有 `2684` 支持结论，只是新增一个 OMEN 45L 平台点。
2. **本地源码构建，非官方 release 产物**：loader 为 `main 2843c1e` 本地 `cargo efi-tx`，banner `v2.3.0-rc-ampere-diag`；资产来源链按报告者说明为固定 610.43.03 源包 + 本机 DriverStore badge route。
3. **LLM 数字不是同场受控 A/B**：解锁前数值来自此前记录，解锁后为本轮实测；报告者明确没有声称同场严格逐轮 A/B，未用峰值算百分比，也未做锁定/解锁 GEMM 微基准、数值输出 hash 对照或长期稳定性测试。
4. **无原始附件**：报告者称完整 `loader.log` 与 `ssdiag` 原始输出仍在本机，可按需补充脱敏版本；本目录只有报告正文快照摘要。
5. `ssdiag 0.7.6` 较旧；后续若复测建议用当前 `0.9.13` 以获取完整 TPC 矩阵/OVR 解析（本记录不据旧版矩阵作 TPC 结论）。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD102 `2684` 节）
- 原始讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/386>
