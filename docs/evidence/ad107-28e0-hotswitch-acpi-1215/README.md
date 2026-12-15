# G614JV（AD107 10de:28e0）完整 ACPI 表集：热切换 AML 链闭合（2026-12-15）

业主在 G614JV 上用 ACPICA `acpidump.exe -b`（iasl-win-20260408）导出
Windows 看到的完整运行时 ACPI 表集并打包为 `G614JV.zip`（399590 B，sha256
`257753c15854bab4c2f29e76974b532ee54fe37ed72f026824ee52c434770a79`，
Deflate64 zip，55 个文件）。本目录存档其中的 19 张 DSDT/SSDT 原始 AML、
ACPI 摘要与关键 ASL 摘录；这 19 张与扫描轮 19 表集一一对应。

**重要说明**：该 dump 取自已启用 `acpi_patch = auto` 的一次引导，因此
`ssdt6.dat`（RplSBTbt）与 `ssdt17.dat`（Opt2Tabl）是**补丁后的内存表**，
哈希与 auto 轮日志的 PASS 结果逐位一致；其余 17 张（含 DSDT）与扫描轮
原表哈希逐位一致。`msdm.dat`（Windows OEM 密钥）故意不纳入仓库；其余
非 AML 表（APIC/MCFG/等）未存入本目录，`acpi-summary.txt` 保留了摘要。

## 19 表与哈希对照

| acpidump 文件 | OEM Table ID | len | sha256 | 说明 |
|---|---|---|---|---|
| `raw/ssdt.dat` | DptfTabl | 11523 | `c5fa0b573fdb79e9…` | 与扫描轮一致 |
| `raw/ssdt1.dat` | DTbtSsdt | 11024 | `1f37e62994af3e7c…` | 一致 |
| `raw/ssdt2.dat` | Pmax_Dev | 908 | `7d9bf2acf8e4b1bd…` | 一致 |
| `raw/ssdt3.dat` | CpuSsdt | 23940 | `028df36c224cf67e…` | 一致 |
| `raw/ssdt4.dat` | SaSsdt | 10933 | `60b41ff99cc8be2e…` | 一致 |
| `raw/ssdt5.dat` | IgfxSsdt | 13516 | `1479a6afdecb3faa…` | 一致 |
| `raw/ssdt6.dat` | RplSBTbt | 42471 | `e850edbfb4bc6946…` | **auto 补丁后**；原表 `576abcdef2f8e9e5…` |
| `raw/ssdt7.dat` | Ther_Rvp | 7962 | `3e22bbf38e49e048…` | 一致 |
| `raw/ssdt8.dat` | PtidDevc | 10883 | `5847a48076d7f201…` | 一致 |
| `raw/ssdt9.dat` | TbtTypeC | 8459 | `92098c945f2f7952…` | 一致 |
| `raw/ssdt10.dat` | UsbCTabl | 4380 | `bfa926f901060c4b…` | 一致 |
| `raw/ssdt11.dat` | xh_rplsb | 4647 | `859aa63d77cbce0c…` | 一致 |
| `raw/ssdt12.dat` | SocGpe | 15082 | `a761335ea985397d…` | 一致 |
| `raw/ssdt13.dat` | SocCmn | 14810 | `f2028ce43dc53c1f…` | 一致 |
| `raw/ssdt14.dat` | HgPeg | 174 | `b4d3628acb618d03…` | 一致 |
| `raw/ssdt15.dat` | ADebTabl | 324 | `0aa76a47769ed2b5…` | 一致 |
| `raw/ssdt16.dat` | NvDDSN20 | 1843 | `017ef735c0570fcf…` | 一致 |
| `raw/ssdt17.dat` | Opt2Tabl | 31029 | `6c74278d11ecfcf7…` | **auto 补丁后**；原表 `5fa43c08782975c2…` |
| `raw/dsdt.dat` | Notebook | 636548 | `982109ddd362591d…` | 与扫描轮一致（未打补丁） |

## AML 级结论（证据摘录见 `key-asl-excerpts.txt`）

完整逆向与判读见
[asus-gpu-hotswitch-research.md](../../asus-gpu-hotswitch-research.md)。关键链：

```
GHelper -> \\.\ATKACPI IOCTL 0x22240C
  -> AsusWmiAcpi.sys -> IoWMIExecuteMethod("ACPI\pnp0c14\ATK_0", DEVS)
  -> DSDT \_SB.ATKD (PNP0C14, _UID "ATK") / Method WMNB
     Local0 == 0x53564544 (DEVS), IIA0 == 0x00090020
     |  IIA1 == 1 (Eco / 纯核显):
     |    LPCB.IVGA = 1; LPCB.CUMB = 0; RGPU(); LPCB.IECO = 0xEC
     |    RGPU (Opt2Tabl): WOSR=1; Notify(PEGP, 0x03 Eject Request)
     |      -> PEGP._EJ0 (Opt2Tabl): \_SB.PC00.PEG1.POFF(); CUMA=1; WOSR=0
     |         -> PEG1.POFF (RplSBTbt): PIN.ON(RSTG)=PERST#; SPCX(SCLK,0);
     |            GPPR()==1 -> PIN.OFF(PWRG); EHDW/CEMP 收尾
     |      -> PEGP._STA (Opt2Tabl) 返回 0（CUMA==1）=> 设备从 OS 消失
     |    HDRP != 0x33 -> SECC(0x40, 1)（EC 端口 0x68/0x6C）; ODV3=0
     |    Notify(IETM,0x88); 轮询 PEG1.D0ST==0 直到 25s
     |  IIA1 == 0 (Standard / 混合):
     |    CUMA=0; Notify(PEGP, Bus Check); WAT2() 等 PEGP.VEID==0x10DE;
     |    Sleep(10); Notify(PC00, Bus Check); IECO=0;
     |    SECC(0x40, 0) / ODV3=1; Notify(IETM,0x88)
```

### 与 auto patch 的正交性

- auto 补丁仅把 `RplSBTbt` 的 `PXP._OFF`（二进制偏移 `0x74fe..0x7663`）
  与 `Opt2Tabl` 的 `GC6I`（`0x5ce1..0x5d66`）改为 `Return(0)+Noop`；
  本 dump 中两张表反汇编后可见对应方法正是 `Return (Zero)` + Noop 填充，
  确认写入的就是运行时消费的内存表。
- 热切换调用的是 **`PEG1.POFF` 兄弟方法**（`_EJ0` 直接调用），不经过
  `PXP._OFF`；`GC6I` 只由 `Opt2Tabl` 的 `NVJT` DSM（`JT_FUNC_POWERCONTROL`）
  调用，也不在此路径上。
- 所以 auto patch 保留 GHelper 纯核显切换（真实断电：`PEGP._STA==0` +
  `PIN.OFF(PWRG)` + `SCLK` 关）和切回混合时的重新上电（`CUMA=0` +
  `PXP._ON` 未补丁）。

## 文件

- `acpi-summary.txt`（2905 B，sha256
  `3fe5b0fdc7184da5431326fb0c5324d220fdbf58b6e74ba5aa09118141b86ff1`）：
  Windows `acpidump -s` 摘要。
- `raw/`：19 张 DSDT/SSDT 原始 AML（无 `msdm.dat`）。
- `key-asl-excerpts.txt`：关键 ASL 摘录（带 DSL 行号；由 ACPICA iasl 20260408
  从 `G614JV.zip` 内的反编译结果截取）。
- 本地 scratch（不入库）：`.g614jv-acpi/extract/` 保存完整解包（含 `.dsl`、
  其他表和 `msdm.dat`）。
