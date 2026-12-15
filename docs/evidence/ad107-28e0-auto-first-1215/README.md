# G614JV（AD107 10de:28e0）auto 档单引导首测：一次成功（v2.2.3-acpi.6，2026-12-15）

G614JV（ASUS ROG Strix G614JV，i7-13650HX + UHD 770 + RTX 4060 Laptop
`01:00.0`/`10de:28e0`，AD107，混合模式）在**无描述符文件**的 auto 档下
同一次引导完成 scan→classify→no-op patch。业主判读：**"一次成功"**。

- 版本/构建：banner `nv-uefi-unlocker v2.2.3-acpi.6 (built Tue 2026-12-15
  15:03:28 +08:00)`（G614JV 侧构建）。
- 配置：`tx.ini acpi_patch = auto`（或 `\tx-acpi-patch.txt` 仅 `mode auto`），
  盘上无描述符表行——auto 档自扫自补。
- 同引导 AD107 解锁事务：`POST-BOOT FEAT_PLM=0xffffffff SS0=0x15102071
  SS1=0x5` → `SELECTOR RESULT: SS0=0x88888888 SS1=0x8` → FLR →
  `POST-FLR: verified (selectors survive AON)` → `HANDOFF-OUT ... canary=intact`。

## Auto 档关键日志（`loader.log` 第 296–400 行）

```
ACPI-AUTO: tier armed (tx.ini acpi_patch = auto or \tx-acpi-patch.txt mode auto): descriptor-free same-boot scan + classify + no-op patch (volatile, replay-per-boot)
ACPI-AUTO: 19 candidate DSDT/SSDT table(s) walked
ACPI-AUTO: 13/19 table(s) degraded - lenient tail resync used (conditional-body regions)
ACPI-AUTO: 2 target(s) proposed, 75 note(s)
ACPI-AUTO: CAND rule=a table 6 method _OFF parent PXP_ pick 8 body 0x74fe..0x7663 path \Scope:\_SB_.PC00.PEG1.PowerRes:PXP_ ev=GC6I,DL23,POFF
ACPI-AUTO: CAND rule=c table 17 method GC6I pick 1 body 0x5ce1..0x5d66 path \Scope:\_SB_.PC00.PEG1.PEGP ev=GC6I,DL23
ACPI-AUTO:   edit on SSDT/RplSBTbt @0x74fe: a0 09 93 50 53 54 41 00.. -> a4 00 a3 a3 a3 a3 a3 a3.. (357 bytes)
ACPI-AUTO:   edit on SSDT/Opt2Tabl @0x5ce1: 70 0d 3c 3c 3c 20 47 43.. -> a4 00 a3 a3 a3 a3 a3 a3.. (133 bytes)
ACPI-AUTO: PASS SSDT/RplSBTbt sha256 576abcdef2f8..->e850edbfb4bc.., 1 edit(s), verified by read-back
ACPI-AUTO: PASS SSDT/Opt2Tabl sha256 5fa43c087829..->6c74278d11ec.., 1 edit(s), verified by read-back
ACPI-AUTO: FINAL 2/2 table(s) patched and verified by read-back
```

随后 `PHASE: CHAIN` → `LoadImage` → `StartImage enter`（1635ms）交棒
bootmgfw 正常。

## 与 scan→patch 两步描述符轮的对照

- 同一 19 表集（全部 TABLE sha256 与 2026-12-15 14:22 scan 报告一致），
  同一 2 靶（`RplSBTbt` `PXP_._OFF` pick 8 + `Opt2Tabl` `GC6I` pick 1），
  同体窗（0x74fe..0x7663 / 0x5ce1..0x5d66）；
- 写后表哈希 `576abcdef2f8..->e850edbfb4bc..`、`5fa43c087829..->
  6c74278d11ec..` 与描述符 patch 轮（[ad107-28e0-hibernate-acpi-1215](../ad107-28e0-hibernate-acpi-1215/README.md)）
  **逐位一致**——auto 档免描述符的合成结果与钉死描述符路径等价；
- 该描述符同结果已在前一轮证明 S4 resume 后 patch+解锁系统内保留；本日志
  本身覆盖到 chain 交棒，不含 resume 段。

## 文件

- `loader.log`（51233 B，sha256 `ed30b80bcda6728be896dbba27172767ec81bb6d8d99181e5ea2d7b95f1c80bf`）：
  业主 15:06 粘贴的完整引导日志（CRLF 原样，423 行，144ms→1635ms）。
- `raw/pasted-text-20261215-150649-963550d8.txt`：同内容逐字节存档。

## 后续现场观测：热切换通道保留（2026-12-15，业主）

同一 auto patch 解锁模式下（混合模式），GHelper 经 ASUS System Control
Interface v3 热切换纯核显仍可用：进入纯核显后设备管理器独显正确消失
（真实断电）；切回混合模式读回 `not_unlocked`（完整掉电已发生）。
对照 2026-11-18/20 的 BIOS ACPI D3 关闭与 `EnableRuntimePowerManagement=0`
（两者都会让 GHelper 纯核显热切换失效），说明 ASUS WMI 热切换通道
（`\\.\ATKACPI` → `AsusWmiAcpi.sys` → WMI `DEVS(0x00090020)` → 固件
ACPI WMI handler）独立于被 no-op 的 `PXP_._OFF`/`GC6I`，在 auto patch
模式下被保留。逆向与边界见
[asus-gpu-hotswitch-research.md](../../asus-gpu-hotswitch-research.md)。
