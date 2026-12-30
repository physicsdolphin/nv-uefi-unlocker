# TU106 H 盘 19 写 probe 载荷：booter mailbox0=0x15，登录界面硬挂死（2026-12-30）

## 结论先行

- 2026-12-30 诊断时 H 盘内容：loader `v2.3.0-rc5` build `2026-12-28 13:49:47`（`EFI/BOOT/bootx64.efi` SHA-256 `ceca11d6687b5147ef281197b007c104fb7032f368c6f4551ee83e1bb79b0bad`，19 写/宽范围 PLMCAND 扫描版）＋自定义 **19 写**载荷 `v67-tu10x-four-plm.bin`（SHA-256 `c1fe980d439c37d8cd78baca388bdb14e1b7a97dbdebca3ae845e92ebd7ef5e5`，FNV1a32 `0x62335b18`，18 写基础上追加 `0x210d0=0xffffffff`）＋`\tx-wdata-probe.txt` marker。
- **根因：19 写载荷里的 `0x210d0=0xffffffff` 触发 Turing booter abort。** 07:39 / 07:40 / 07:41 三次 boot 的 log 全部显示：
  - `BOOTER-DIRECT: halted, mailbox0=0x15 mailbox1=0x1 exci=0x00900100`
  - `POST-BOOT: SEC2 MAILBOX0=0x00000015 WPR2_HI=0x1ffee00`
  - `HANDOFF-OUT: ... wpr2_lo=0x01fec000 wpr2_hi=0x1ffee00 ...`
- 作为 A/B，07:38 的上一版 log（loader build `13:36:23` + 18 写载荷 FNV `0xa231ef61`，不含 `0x210d0`）为干净终态：
  - `BOOTER-DIRECT: halted, mailbox0=0x0 mailbox1=0x1 exci=0x00900100`
  - `POST-BOOT: SEC2 MAILBOX0=0x00000000 WPR2_HI=0x0`
  - `HANDOFF-OUT: ... wpr2_lo=0x1ffffe00 wpr2_hi=0x0 ...`
- `release/RELEASE-NOTES-2.3.0-rc-ampere-diag.md` 早已明确把 `0x210c0..0x210d0` 列入 **Deliberately excluded**：Turing 上该段 `badf5040`/无地址/已知 abort，写入会触发 **booter mailbox error 0x15**。本次实测与该预警逐字吻合：`0x210d0` 不是可读 PLM 门（probe 读回仍 `0xbadf5040`，`PLMCAND_TARGET` 无新信息），并留下非完整 booter 终态与异常 WPR2 读回；随后链入 Windows 后在登录界面硬挂死。
- 修复（2026-12-30，已执行）：备份当前 19 写载荷与 marker 到 `.usb-backup/`（见下），把 H 盘 `v67-tu10x-four-plm.bin` 恢复为钉死金标 all-gates 12 写（SHA-256 `91065d95…`），并移除 `\tx-wdata-probe.txt`；loader 保持 `ceca11d6…`，tx.ini 未动。下一次冷启动应回到 `mailbox0=0x0 / WPR2_HI=0x0`。
- 若恢复后仍在登录界面挂死，再检查 `tx.ini` 里被注释的 `# acpi_patch = all`（12-26 早期可用日志带该臂；12-28 之后日志已无 ACPI-AUTO 行）与 ReBAR 配置；但当前三次挂死日志首先命中的明确错误是 booter `0x15`。

## 关键 log 对照（原始文件见本目录）

| 文件 | build | 载荷 FNV / 写集 | BOOTER mailbox0 | POST-BOOT WPR2_HI | HANDOFF-OUT wpr2 | 判定 |
|---|---|---:|---:|---:|---|---|
| [`loader-20261230-0738.log`](loader-20261230-0738.log) | 2026-12-28 13:36:23 | `0xa231ef61` / 18 写（无 `0x210d0`） | `0x0` | `0x0` | `0x1ffffe00 / 0x0` | 干净参考 |
| [`loader-20261230-0739.log`](loader-20261230-0739.log) | 2026-12-28 13:49:47 | `0x62335b18` / 19 写（+`0x210d0`） | **`0x15`** | **`0x1ffee00`** | **`0x01fec000 / 0x1ffee00`** | 挂死 boot |
| [`loader-20261230-0740.log`](loader-20261230-0740.log) | 2026-12-28 13:49:47 | 同上 | **`0x15`** | **`0x1ffee00`** | **`0x01fec000 / 0x1ffee00`** | 挂死 boot |
| [`loader.log`](loader.log) | 2026-12-28 13:49:47 | 同上 | **`0x15`** | **`0x1ffee00`** | **`0x01fec000 / 0x1ffee00`** | 挂死 boot |

三次 19 写 boot 的 WDATA probe 自身均正常完成（`write0_accepted=true`、`0x2148c` 恢复 1、`SHADOWS restored=8 failed=0`、`PLMCAND_TARGET 0x210d0_after_payload=0xbadf5040`）；它没有造成 abort，abort 来自载荷里的 `0x210d0` 写。三次 boot 均已完成 `LoadImage`/`StartImage` 链载 bootmgfw（loader 侧无异常），挂死发生在后续 Windows 启动/登录阶段。

## 文件

| 文件 | 内容 | 尺寸/字节 | SHA-256 |
|---|---|---:|---|
| [`loader-20261230-0738.log`](loader-20261230-0738.log) | 18 写载荷（FNV `0xa231ef61`）干净 boot 日志 | 23902 | `cbd705ff049a4f485619445c0bceba963dc5bd5e36fa0be060657cfaea9676d5` |
| [`loader-20261230-0739.log`](loader-20261230-0739.log) | 19 写载荷（FNV `0x62335b18`）挂死 boot #1，mailbox0=0x15 | 24857 | `eed8235593f1b63633911ca5166648eaf0abee6b20289428a08c05eca1c9d6ae` |
| [`loader-20261230-0740.log`](loader-20261230-0740.log) | 19 写载荷挂死 boot #2，mailbox0=0x15 | 24857 | `4180af37acfffa02e850f07e7e68cabe1388676fba26c1a31b8e943acde7fff1` |
| [`loader.log`](loader.log) | 19 写载荷挂死 boot #3（最新），mailbox0=0x15 | 24907 | `92f2b4939be77a0fe1286965d39ab234ee4426e3ecb40b035ea1559b44396c6c` |

H 盘备份（2026-12-30）：`.usb-backup/H-v67-tu10x-four-plm.bin.20261230-hang19.bak`（19 写载荷 `c1fe980d…`）、`.usb-backup/H-tx-wdata-probe.txt.20261230.bak`（probe marker）。H 当前载荷已恢复为 `.usb-backup/H-v67-tu10x-four-plm.bin.20261228-133649.bak`（金标 `91065d95d3d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123`）。

## 关联

- 探针与 19 写载荷来源：[`docs/cmp-fuse-shadow.md`](../../cmp-fuse-shadow.md) §14.8
- Turing 写排除清单（`0x210c0..0x210d0` → risk booter mailbox error 0x15）：`release/RELEASE-NOTES-2.3.0-rc-ampere-diag.md`
