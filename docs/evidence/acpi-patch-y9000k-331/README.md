# Y9000K（#331）描述符生成与投递前验证（2026-12-13）

报告者 Luvric0574 的运行时 dump 到货后，生成两张表的 no-op 补丁描述符并完成
投递前验证。本目录只录描述符与判据，报告者实跑结果回填后归档其日志。

## 输入（报告者提供，`.y9000k-acpi/` 不入库）

- `dump.zip`（`Y9000K2022-RTX3080Ti-2460-runtime-acpi-dump-20261213.zip`），
  sha256 `0038267e9f153ff755866db7f9b5d52621c13afb9026555d52828e07739d25ff`：
  DSDT + 17 SSDT + index.txt + 全套 .dsl + loader 日志。
- **dump 取自独显直连轮**（报告者原话"从当前独显直连 Unlock 档重启跑了一轮
  loader"）——混合模式表集未验；若不同，钉拒收（REFUSED 零写入），安全侧失。

## 靶选择（运行时表 vs 镜像内表的裁决）

运行时 OEM Table ID 全部为 `LENOVO/CB-01`（无 `Adl` 前缀——固件把 15 张 SKU
变体合并成运行时 `ssdt-0a`，41430 B，含 6 个 `PXP_` 定义）。镜像内 `AdlP_2MR`
等单变体表与运行时表**不是同一张表**——描述符只能钉运行时表（先证后传的
"按目标机运行时 dump 钉偏移"纪律在此兑现）。

- **ssdt-0a**（sha256 `60dadda2…`）：`--list` 枚举 6 个 `PXP_._OFF` 候选；
  PEG1 实例 = pick 6（Scope `\_SB.PC00.PEG1`，`Name(SCLK,0x0A)`，dsl 3915 /
  4018–4077）。体 0x7739..0x790b 共 **466 B**，覆盖全部三条断轨径的汇聚点
  （`_PR3`/`_PS3`/GC6-in-`_OFF`）+ HPD 门 + PERST#/PWRG/EC0.VGC6 收尾。
- **ssdt-0c**（sha256 `fa1ebbca…`）：`GC6I` 定义 @0xdc2，体 0xdca..0xe53 共
  **137 B**——封掉驱动经 `NVJT` `_DSM` 直呼 GC6I 的旁路（`GC6O` 唤醒方向保持
  原样）。注：此 `GC6I` 为 ssdt-0c 顶层定义；ssdt-0a 的 `_OFF` 体内另有对
  `\_SB.PC00.GC6I`（ssdt-0a 自身 0x77dc 一带）的调用，已被 0a 的 no-op 覆盖。

## 生成与复核

```
tools/acpi_patch_gen.py --aml ssdt-0a.aml --noop-method _OFF --parent PXP_ --pick 6 --force
tools/acpi_patch_gen.py --aml ssdt-0c.aml --noop-method GC6I
```

- `--pick 6 --force` 的三个嵌套闸旗标逐一字节复核为数据非结构（`a1 48 14` =
  Else 2 字节 PkgLength 续长；`0b de 10` = WordOp 0x10DE 高位；`0a 14` =
  ByteOp 字面量，dsl 4036 `NVGE == 0x14`）。
- 旧字节与 DSL 逐段核对（ADBG 串/HPD 四查/Else 分支/GC6I×2/DL23/POFF/EC0.VGC6/
  PLIT/HTPL 尾），双表 iasl 往返（`-d` 反编译无错）均绿。
- 新字节 = `A4 00`（Return 0）+ `A3`×(len-2)，同长；表头校验和（+9）loader 侧
  重算；表长不变故 RSDP/XSDT/FACP 指针零改动。

## 引擎适配（本轮暴露的真需求）

`MAX_EDIT_BYTES` 64→1024（`acpi_patch_core.rs`）：466 B 方法体超旧上限，原构建
会直接拒收描述符。sim 9 例回归全绿（测试用例 均 <64 B，上限提高无行为变化）。

## 投递前验证（本机）

1. **OVMF 真二进制解析负控**（`serial-y9000k-parse.log` + `serial-final-asm.log`，
   后者为投递字节序列 v2.2.3-acpi.1）：
   `2 descriptor(s) parsed, 2 edit(s)` → `2× FAIL SSDT/CB-01 TableNotFound` →
   `FINAL 0/2`，链式交棒照常——OVMF 无这两张表，天然负控：长 edit 解析通过 +
   钉失配零写入双证。
2. 投递二进制：`cargo efi-tx`，banner `v2.2.3-acpi.1`，
   sha256 `de546516659727773b745c73da0d38660ea7c4ffb9ea640c6a37f42254b161a4`
   （报告者 v2.2.1 无 acpi_patch 臂，必须换新；版本串 bump 以便其日志可区分
   新旧构建）。
3. 顺带：QEMU vvfat 在 loader 新建 `\acpi\` 子目录时断言崩溃（`commit_direntries:
   assertion failed`）——**先建目录或去掉 dump 臂**即可绕开；与本仓代码无关，
   记录备查。

## 判据（报告者实跑后回填）

1. loader 日志：`ACPI-PATCH: PASS SSDT/CB-01 … verified by read-back` ×2 +
   `FINAL 2/2`；TX 各阶段照常绿。
2. 混合模式 Windows：ssdiag 序列 10s/70s/190s canary 保活（不再 <10s 清零）。
3. REFUSED 分支：若混合模式表集与独显直连不同 → `TableNotFound`，让报告者
   同轮留 `\tx-acpi-dump.txt` 导出混合模式表集发回重新钉。

## 第二轮（2026-12-14）：报告者混合模式实跑 1/2 → v2 描述符

**实跑结果**：ssdt-0a PASS（读回验证）；ssdt-0c `TableNotFound` 拒收；系统内
canary 仍 <10s 清零。报告者提供了混合模式 runtime dump
（`dump-hybrid.zip` sha256 `c66b14dd…d4e67`，`.y9000k-acpi-hybrid/` 不入库）。

**双轮表集逐 hash 对比**（19 vs 18 张）：**17 张逐位一致**（含 dsdt 与 ssdt-0a
——所以 0a 的钉在混合模式照常命中）；唯 ssdt-0c 按模式选表（混合 11704 B /
`11a1335e…`，直连 14273 B / `fa1ebbca…`）；"多出的第 19 张"= 305 B
`PEGP._ON/_OFF` 薄包装表（直连轮不加载；原 248 B 表仅顺位后移成 ssdt-11）。

**断轨路径复盘（混合模式）**——首轮 1/2 留了两条活路：

1. 305B 表 `PEGP._OFF` → `PEG1.POFF()`：ssdt-0a dsl 4286，**独立完整断轨序列**
   （`Divide(LNRD,0x3E8)` 延时 → `\PIN.ON(RSTG)` PERST# → SPCX/SCLK 参考时钟 →
   `\PIN.OFF(PWRG)` 电源使能 GPIO → WAKG 收尾），与 PXP._OFF 是两个方法；
2. DSDT `VDOF`（dsl 85534 `^^PEG1.POFF()`）——DSDT 级"关显示设备"派发器，
   `D3CV` 则只是 CondRefOf 探针；
3. ssdt-0c 混合变体 `NVJT` `_DSM` JT_FUNC_POWERCONTROL（GPPC==1/2）→
   `\_SB.PC00.GC6I()`（dsl 632/638）——即报告者观察到的主径。

`_PS3`（OMPR==3 门）→ `PXP._OFF` 已死；PXP._OFF 体内的 GC6I/POFF 调用亦死。

**v2 描述符（3 edit，`tx-acpi-patch-v2-round2.txt`）**：

- ssdt-0a（60dadda2…，两轮同表）双 edit：`PXP._OFF`@0x7739（466 B，沿首轮）+
  **`PEG1.POFF`@0x7c02（271 B，pick 6——六个 POFF 候选中 PEG1 为末位）**；
- ssdt-0c 混合变体（11a1335e…）单 edit：`GC6I`@0xe00（137 B，与直连变体同构
  仅位移 0xdca→0xe00）。

生成各段 iasl 往返绿；**双补丁 ssdt-0a 手工合成后整体 iasl 往返绿**（两方法体
均呈 `Return(Zero)+NoOp…`，patched sha256 `dd7b619a…`）。

**发布前抓到的真 bug（OVMF 阶梯兑现）**：v2 描述符 4136 B 超
`chainload.rs MARKER_READ_CAP=4096`——content 臂读取截断末行，fail-closed 解析
整臂拒收（`serial-v2-parse.log`：`Parse("new bytes are not valid hex…")`）。
修复 cap→65536 + bump `v2.2.3-acpi.2`（`39efcfe9…a4e98`）后
`serial-v2fix.log`：`2 descriptor(s) parsed, 3 edit(s)` + 2×REFUSED + FINAL 0/2
——若非冒烟拦截，报告者拿到 acpi.1 + v2 描述符只会得到一次无解释的拒收。

**投递**：release v2.2.2-diag.1 资产更新为 `BOOTX64.EFI.2.2.3-acpi.2` +
`tx-acpi-patch-Y9000K-331.txt`（=v2 内容，sha256 `f93a7fde…60e7`）；acpi.1
资产已撤；notes 已重写。

**判据（第三轮实跑）**：`FINAL 2/2`（ssdt-0a 行带 `2 edit(s)`）+ 混合模式
ssdiag 10s/70s/190s canary 保活。若 3/3 仍清零：下一个嫌疑是 EC 侧自主断轨
（GC6 的 EC 深层行为），需 Start=4 类证据再立题。

## 第三轮（2026-12-15）：成功闭环

**结果（`round3-success-20261215/` + `round3-ssdiag-20261215/`）**：

- loader：`2 descriptor(s) parsed, 3 edit(s)` → **`FINAL 2/2 table(s) patched and
  verified by read-back`**；HANDOFF-OUT 全绿（ss0/ss1/plm/canary）。
- 补丁后 hash 与本地预合成**逐位一致**（ssdt-0a→`dd7b619a…`、ssdt-0c→
  `9020feb6…`）——独立交叉验证。
- 混合模式 ssdiag 10s/70s/190s 三连：`UNLOCKED (override values live)` +
  `CANARY: intact`。
- **合盖睡眠/唤醒 ≥3 次**：唤醒后即时 ssdiag 仍 UNLOCKED + canary intact，
  loader.log 仍 FINAL 2/2——EC 不会在 AML 三径封死后自主断轨（第二轮残余
  开放问题就此关闭）。
- **干净回滚**：删 marker + BootOrder 还原 → `NOT_UNLOCKED` + canary cleared，
  无残留（每引导重放语义实证）。
- 证据包 `success.zip` sha256 `c91f191e…2ff0f`。

**档案结论**：ACPI patch 臂首次端到端实地成功；混合模式 D3 回锁（#331）关闭。
