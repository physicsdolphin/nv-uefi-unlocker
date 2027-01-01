# TU106 A4G-off：Stage C 自动按显存需求扩窗 + ReBAR + 解锁 + S4 恢复（2027-01-01）

## 环境与产物

- 机器：Z170-A + RTX 2070 TU106（`10de:1f07` @ `0000:01:00.0`），BIOS **Above 4G Decoding 关闭**
- 二进制：`nv-uefi-unlocker v2.3.0-rc7`，built `Fri 2027-01-01 02:20:45 +08:00`
  （H 盘 `bootx64.efi` SHA-256 `b015183930ad15c12da05017a6f7940eb4ef34576ae522b22d7022ccd2dc43a3`）
- `H:\tx.ini`：`rebar = auto`、`rebar_route = cya_cfg`、`rebar_realloc = best-effort`、
  `acpi_widen = auto`、`output = ultrafast`、`preserve_log`
- 原始日志：[`loader.log`](loader.log)（SHA-256 `7d32cdbea158a24e2c97d308811a7f9a48f62eb1c26c11f74fbfa329e7b91234`）
- 旧版备份：`bootx64.efi.bak-20270101-pre-dynamic`（固定 64 GiB/GPU 自动窗构建
  `9a718e6b...`）、`bootx64.efi.bak-20270101-pre-auto`（polling-settle 构建
  `d28303c9...`）

## 结果：首次实机验证按实际 ReBAR 需求自动选窗

1. **Stage C auto 识别 8 GiB 显存并按需求打包窗口**
   - `AUTO target 0000:01:00.0 usable FB 8192 MiB (LOCAL_MEMORY_RANGE) ->
     ReBAR rung 13/7 demand 0x200000000 (8192 MiB)`。
   - 3 个兄弟 BAR 总长 `0x2050000` → `sibling headroom 0x41a0000`（2× + 1 MiB）。
   - `AUTO layout: 1 active ReBAR GPU(s), window len 0x204200000 (8258 MiB),
     base alignment 0x200000000, demand/headroom pairs [(8589934592, 68812800)]`。
   - `AUTO selected window [0x1200000000, +0x204200000)` —— 基址只按最大孔径
     8 GiB 对齐（floor `0x1080000000` → `0x1200000000`），不再是固定 64 GiB/GPU
     或按整窗长度对齐。
   - MTRR/DXE UC 在全部 16 CPU 复核通过；SSDT 安装、DSDT `_CRS -> WCRS` 改名、
     校验和与全表 SHA-256 读回全部 PASS。

2. **同 boot Stage B 消费新 `_CRS` 窗**
   - GCD free MMIO `[0x1200000000,0x14041fffff]`（`source evaluated _CRS`）。
   - 父口 PF 窗扩为 `[0x1200000000,0x14020fffff]`，BAR1 `0xc0000000 ->
     0x1200000000`，3 个 sibling BAR 重定位到 `0x1400000000` 附近；
     `contained=true`。
   - VRAM marker witness `verdict Pass`；XVE pair CFG/CTL 读回 OK。

3. **SBR settle + TX 解锁**
   - SBR 后 vendor 100 ms 恢复；settle poll 1（+200 ms）仍为中间态
     `WPR2 lo=0x1bf000 hi=0x1bfe00 GFW_BOOT=0x101`，poll 3（+400 ms）回到冷态
     `WPR2 hi=0x0 GFW_BOOT=0x3ff`，600 ms 放行。
   - 入口冷态 → FWSEC WPR2 verified → booter mailbox0=0x0 →
     `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 readout=0x0` → 原厂签名恢复
     → native GOP complete → `HANDOFF-OUT ... tu10x:unlock=true`，canary intact。
   - chain-load `LoadImage`/`StartImage` 进入 OS loader 成功。

4. **Windows / S4**
   - 业主实测：S4 休眠恢复成功，BAR1 保持
     `[0x1200000000, 0x1404200000)` 的 8 GiB ReBAR 布局。
   - 本轮启动过程未出现转圈动画（以往 BAR1 布局变化时常见，曾伴随挂死），
     但 Windows 恢复成功；loader 每次重放同一布局，无错误/STOP/重试。
   - S3 不覆盖（既有负结论：ReBAR 不兼容 S3）；仅 S4 恢复验证。
   - 未附 Windows 侧 `ssdiag` 原始输出；实机结论为业主现场确认 + EFI 日志读回。

## 结论

Stage C `acpi_widen = auto` 在单 NVIDIA GPU 上的“实际显存 → ReBAR rung → 需求 +
兄弟 BAR 余量打包 → 基址按最大孔径对齐”路径完成首次实机闭环；同 boot Stage B、
ReBAR、Turing 解锁与 S4 恢复全部通过。多 GPU 打包/按各卡需求选窗仍只有
host/sim 测试，尚未实机验证。
