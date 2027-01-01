# TU106 A4G-off 正控：Stage C `_CRS` 扩窗 + ReBAR + 解锁 + S4 恢复（2027-01-01）

## 环境与产物

- 机器：Z170-A + RTX 2070 TU106（`10de:1f07` @ `0000:01:00.0`），BIOS **Above 4G Decoding 关闭**
- 二进制：`nv-uefi-unlocker v2.3.0-rc7`，built `Fri 2027-01-01 01:53:50 +08:00`
  （H 盘 `bootx64.efi` SHA-256 `d28303c9184aa34bd329c0c067d57a35c14f829169750a8550ac0232e41aa0d6`）
- `H:\tx.ini` SHA-256 `d1ffd76832dd0ff62412c7b0a5fcf8a0a3c521a21294006109361490a1c76244`：
  `rebar = auto`、`rebar_route = cya_cfg`、`rebar_realloc = best-effort`、
  `acpi_widen = 128GB/64GB`、`output = ultrafast`、`preserve_log`
- 原始日志：[`loader.log`](loader.log)（SHA-256 `355a947e596b6ec8ee0a130863b49c418aa9dc7c964c7f7a615a86ea4a12e13a`）

同时完成的反向对照（A4G 开启，另轮日志）：Stage C 检测到既有 `_CRS` >4 GiB 窗口
`[0x2000000000,0x2fffffffff]` 后拒绝并零写，Stage B / pair 仍正常完成；本轮 A4G
关闭时走正控扩窗路径。

## 结果：首次实机闭环 Stage C 运行时路径

1. **Stage C 扩窗（A4G-off 正控）**
   - 原 `_CRS` 求值：`17 mem / 0 qword`（无 >4 GiB 窗）。
   - `ACPI-WIDEN: plan window [0x2000000000,0x3000000000) len 0x1000000000
     floor 0x1080000000 ceiling 0x7fffffffff route IntelTouud mtrr DxeSetUncached`
   - 生成 SSDT len=469 sha256 `2a691d0cb92e0995`，`InstallAcpiTable status SUCCESS`，
     table-tree read-back PASS；DSDT `_CRS -> WCRS` @0x38bb，checksum `0x2d -> 0x35`，
     full-table sha256 `c97ce46a358550bf -> 6589409181829bb5` 读回验证。
   - `FINAL window [0x2000000000,0x3000000000) len 0x1000000000 advertised in _CRS
     via SSDT; ... all writes verified by read-back (volatile, replay-per-boot)`。
   - Windows ACPI 表数从 9 变 10，`checksum status: all_ok=true`。

2. **同 boot Stage B 消费扩出的窗口**
   - `REBAR-PLACE: GCD free MMIO [0x2000000000,0x2fffffffff] (confidence High,
     source evaluated _CRS)` —— 正是新 SSDT `_CRS` 广告的窗口。
   - 父口 PF 窗扩为 `[0x2000000000,0x22020fffff]`，BAR1 `0xc0000000 -> 0x2000000000`，
     3 个 sibling BAR 重定位，`contained=true`；VRAM marker witness `verdict Pass`。
   - XVE pair：CFG `0x88dcc=0x80000007` / CTL `0x88bc0=0x00000d01` 读回 OK。

3. **SBR settle 轮询 + 解锁事务**
   - pre-SBR 入口状态：`WPR2 lo=0x1ffffe00 hi=0x0 GFW_BOOT=0x3ff`（确为冷态）。
   - SBR de-assert 后 vendor 100 ms 恢复；settle poll 1（+200 ms）仍是中间态
     `WPR2 lo=0x1bf000 hi=0x1bfe00 GFW_BOOT=0x101`；poll 3（+400 ms）回到冷态
     `WPR2 hi=0x0 GFW_BOOT=0x3ff`；`cold-empty-window` 于 **600 ms** 放行（5 polls）。
   - TX 正常走 `entry WPR2 ... (cold)` → FWSEC `WPR2 UP lo=0x1ffe000 hi=0x1ffee00`
     → booter → `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0`。
   - 附加多门读回：`DEBUGCTRL_PLM/XVE_B_PLM/XP3G_PLM0/FLOORSWEEP_PLM/PMGR_* = 0xffffffff`；
     QUADRO `0x409654=0x03900888`；canary intact；native-GOP complete；HANDOFF-OUT
     `tu10x:unlock=true`。

4. **Windows / S4**
   - 业主实测：ReBAR 解锁成功，S4 休眠恢复后正常（Windows 接受运行期 SSDT `_CRS`
     与 Stage B 放置的 8 GiB/BAR 几何）。
   - S3 仍不在覆盖内（此前已确认 ReBAR 不兼容 S3 睡眠）；本证据只覆盖 S4 恢复。

## 结论

Stage C（Intel TOUUD + CR3 页表检查 + DXE MMIO 属性 + DSDT `_CRS` 改名 + SSDT
注入 `_CRS`）运行时路径完成首次真机读回验证，且同 boot Stage B 正确消费扩出的
`_CRS` 窗口；A4G-on 负控拒绝路径与 A4G-off 正控成功路径均已实测。
