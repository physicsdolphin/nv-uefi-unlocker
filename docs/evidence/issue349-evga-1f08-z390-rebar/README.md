# Issue #349 — EVGA RTX 2060 XC ULTRA（TU106-200 `1f08`）+ ASUS PRIME Z390-A：v2.3.0-rc3 `rebar=auto` + 解锁，系统内 ssdiag `UNLOCKED`

来源：[issue #349](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/349)（2026-12-18 报）
归档日期：2026-12-19

## 结论先行

- 官方 **v2.3.0-rc3**（commit `4c6fea97518220c4a0189de56b2fed86c4bcf0a8`，build `Fri 2026-12-18 18:01:32 +08:00`）在 ASUS PRIME Z390-A + i9-9900K 上，对 EVGA RTX 2060 XC ULTRA（`10de:1f08`）完成 **ReBAR 8 GiB + 张量解锁**，Windows 内 ssdiag 0.8.33 读回：`VERDICT [turing]: UNLOCKED (override values live)`、`CANARY: intact`、`BAR1 current 8192 MiB (size_idx 13)`。
- 这是 `1f08` 的第 2 个成功记录（首个是 [#338](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/338) Acer B360，无 ReBAR），也是**首个带 ReBAR 的 `1f08` 点**；同主板（Z390-A / BIOS 2004）此前已有 [#335](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/335)（RTX 2070 `1f02`）验证 Stage B，本次是不同卡、不同工具版本的再次复现。
- **`loader.log` 附件不完整**：仅 169 行 / 14814 B，停在 `1654ms` 的 `TX-ASSET-DIAG: \tx-select-bdf.txt absent`（PREP 的 sample/select 交界），没有后续 TX、ReBAR、booter、SELECTOR、POST-FLR、POST-GOP、HANDOFF-OUT、CHAIN 行。EFI 侧写入过程本身缺日志，待报告者补交完整 `\loader.log`。

## 平台与身份

| 项 | 值 |
| --- | --- |
| GPU | EVGA RTX 2060 XC ULTRA GAMING (`06G-P4-2167`)，TU106-200 Rev. A1，`10de:1f08`，SUBSYS `21673842`，BDF `01:00.0`，VBIOS `90.06.2e.40.0d` [UEFI]，6009 MB GDDR6（Micron） |
| 主机 | Intel Core i9-9900K (Coffee Lake)，ASUS PRIME Z390-A，AMI BIOS `2004`（2021-11-02），32 GB RAM；UHD 630 与 dGPU 均在 PCI 枚举中 |
| OS / 驱动 | Windows 10 22H2 `19045.7943`（日语）；NVIDIA 621.47 DCH（`32.0.16.2147`），**GSP 模式**（`EnableGpuFirmware = 1`） |
| 平台设置 | UEFI Secure Boot off、CSM off、BIOS ReBAR enabled、Above 4G Decoding enabled；HVCI/VBS 等未定（inventory 标注 unknown/absent） |
| 工具 | 官方 **v2.3.0-rc3**（`4c6fea97…`）；`sudo ./make-usbroot.sh --family all --out /x/ --no-install-prompt` |
| 启动布局 | 在每块 Windows 启动盘末尾缩出 200 MB FAT32 分区；原 200 MB EFI ESP 不动。loader 从该内部 FAT32 分区启动并链回 Windows |

`tx.ini`：

```ini
i_know_what_i_am_doing = 5
output = normal
rebar = auto
rebar_realloc = best-effort
rebar_then_tx
reconnect = on
log_commit = lines
chain_target_disk = 00000000-0000-0000-0000-000000000000
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```

## loader.log 完整性检查（附件不完整）

| 项 | 值 |
| --- | --- |
| 行数 / 字节 | 169 行 / 14814 B |
| 首行 | `106ms log file \loader.log opened on boot volume` |
| 末行 | `1654ms loader::tx: TX-ASSET-DIAG: \tx-select-bdf.txt absent` |
| 缺失段 | `PREP: assets begin` 及其后的资产装载、rebar 阶段、booter/FWSEC、SELECTOR、POST-FLR、POST-GOP、HANDOFF-OUT、CHAIN-BOOT/StartImage 全部缺失 |

日志有意义的仅前半：banner（TX build、armed 5 s）、EARLY reconnect（跳过 NVIDIA display）、ENUMERATE（23 PciIo；`0000:01:00.0 10de:1f08`；BAR0 `0x6f000000`；BAR1 `0x0000006050000000`；BAR3 `0x0000006060000000`；ReBAR cap BAR1 支持 256/128/64M，当前 256 MiB idx 8）、GOP-PROBE（1 handle，1024×768 Bgr）、SAMPLE（`PMC_BOOT_0=0x166000a1`、`WPR2_LO=0x1ffffe00`/HI=0、`FEAT_PLM 0x409650=0xffffff8f`、`FEAT_SS0=0x00000000`、`FEAT_READOUT=0x00400080`、NV_PROM crc32 `0xb50df54a` magic `0xeb75aa55`）。随后停在 PREP select。

由于 `tx.ini` 开了 `log_commit = lines`，最后提交的 marker 段停在 `PREP: select begin` 附近；附件无法证明本次 EFI 事务与 ReBAR 写入的逐阶段读回，需要完整日志补证。

## 系统内读回（ssdiag 0.8.33，Windows 10 22H2）

- `VERDICT [turing]: UNLOCKED (override values live)`；`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`。
- Turing FEAT：`PLM 0x00409650=0xffffffff (OPEN)`、`SS0 0x00409664=0x88888888`、`SS1 0x0040966c=0x00000008`、`READOUT 0x00409668=0x00000000 [full speed]`。
- BAR1：`supported [256M/128M/64M] current 8192 MiB (size_idx 13)`；base `0x6200000000`；`PLATFORM-WINDOW ... live aperture 8192 MiB; stock cap top 256 MiB (size_idx 8)`；`PLATFORM-FIT: base factor 0x200000000 -> ceiling 8192 MiB (size_idx 13), fits=true`；`PLATFORM-REBAR ... usable FB 6144 MiB ... target pair 13/7 = 8192 MiB`；根口 00:01.0 PMCSR D0，`PLATFORM-BRIDGE` PF 窗 `0x6200000000-0x64ffffffff`。
- 与冷态/enumeration 对照：BAR1 从 `0x6050000000` 256 MiB 变为 `0x6200000000` 8192 MiB，说明 loader/OS 完成了扩容/重定位；具体 Move/Expand 路径因 loader.log 截断无法从 EFI 日志核对。
- 保留值：`WPR2_LO=0x017ce000`、`WPR2_HI=0x017fee00`、`GSP_CPUCTL=0x10`、`SEC2_CPUCTL=0x20`、`SEC2_EXCI=0x3911`、`GSP` 模式 `EnableGpuFirmware=1`。
- 注意：`GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed)`，ssdiag 明确提示这是可导致 canary 被清/回锁的策略行；本次未测 S3/S4/RTD3，长期稳定性未测。

## 限制与未验证

- `loader.log` 不完整（见上），EFI 侧写入过程缺失；只有系统内 ssdiag 读回。
- 无锁定基线、无性能 A/B、无张量吞吐数据。
- 未测 S3/S4、睡眠/休眠恢复、重启持久性和长测；RTD3 键 absent。
- `chain_target_disk` 为全零 GUID（按文档不匹配任何 GPT 分区时回退全卷扫描；不影响本次系统内读回，但日志缺失无法核对 CHAIN 选择行）。

## 2026-12-19 跟进

- 报告者确认该分区上的 `loader.log` 确实只写到 169 行，并询问是否 `log_commit = lines` 引起（其配置沿用 #335 的写法）。
- `log_commit = lines` 是诊断持久化阶梯的 level 1：在每个 marker 行执行 close/reopen；默认 `off`（level 0）为单句柄 + 周期性 Flush。由于日志恰停在最后一个 marker 提交段后，已请报告者移除 `log_commit = lines`（或设 `log_commit = off`）用默认提交行为复测，并上传完整 `loader.log`；结果待回传。若默认路径完整，则把截断定位到 `log_commit = lines` 的 close/reopen 路径；若默认也在同点截断，则另查媒体/日志问题。

## 附件校验

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `loader.log`（不完整，169 行） | 14814 | `83a553d28de69a58822e516d54f0dfb1102d09c0cf8abf0e03278534c603d4a5` |
| `ssdiag.txt`（v0.8.33，611 行） | 46695 | `908282ff0ea58c4ff7394829ab84c4cddd0ddbe5c294eba8330959e6b6c6e226` |
