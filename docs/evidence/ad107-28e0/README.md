# AD107 10de:28e0 台架（G614JV + RTX 4060 Laptop）——六写首发判决（2026-11-30）

## 身份钉死（宪法 §5）

- 机器 = **G614JV 笔记本**（i7-13650HX + UHD 770 = 8086:a78b @ 00:02.0，
  RTX 4060 Laptop @ 01:00.0；MUX 独显直连——GOP 2560x1600 挂在 NVIDIA 上）
- PCI `10de:28e0`（fn 0.1 = 10de:22be audio；SUBSYS 20BD1043，见 round4 采样）
- PMC_BOOT_0 chip-id `0x197000a1` → **AD107 die**（0x197 = 407；
  2026-11-30 首次误读为 AD106，同日修正——die 码映射 192=AD102 … 197=AD107）
- NV_PROM 首 64KiB crc32 `0xd4a7daa2`（magic 0xeb7eaa55）
- BAR1：supported 8G/…/64M，current **8192 MiB（size_idx 13 = 固件已开到
  支持上限）**——bar1 车道在本机无增益
- 本机历史：M0/M1 实验机（m0-ad107-laptop、m1-ad107-laptop）+ 2026-11-15/20/23
  三轮 ssdiag 冷采样（本目录 v077/082-round4/fuserows-087）

## 首发：六写判别式载荷（firstshot-six-witness-SUCCESS.log）

点火内容 = AD102 族 six-witness 链（0x1480/0x1484/0x1488 ×
0xC0DE0100..105；装载文件名 four-plm.bin，为让 loader 选择器拾取而换名，
实际字节 = six-witness 链——witness 读回与 marker 双证）。

**三证全中：**

1. `SEC2 MAILBOX0=0x67b00001`（stock marker）= 走链跑完全部六写 +
   marker 发布 + 干净退出；
2. `POST-BOOT: WITNESS 0x1480=0xc0de0103 0x1484=0xc0de0104
   0x1488=0xc0de0105 (pre-FLR)` = 写 4-6 落地且 PL0 可读；
3. failure-path unwind 干净（签名复原 → emergency FLR → 正常链入
   bootmgfw）。loader 的 unlock=false/EIO = 预期非事件（判别式载荷
   不含 PLM flip，loader 按 unlock 链判）。

## 判决含义

- **六写车道 FIELD-PROVEN（AD107 die 域新增）**：真解锁（four-plm，
  plm_open=true / ss0=0x88888888 / ss1=0x8）此前已在 AD106 die 三台
  硅上成立（ad106-asus-z790 unlock1/2/3、ad106-4060ti-desktop
  loader-unlock-final-build、ad106-2805-nuc13）——本首发补的是
  AD107 die 域宽：**AD102 抽取资产 + AD102 文法 synth 全链绿于
  AD107**，Ada 家族内以 family 粒度可移植（宪法 §9.1 实证边界）。
- witness 块 0x1480 族 AD107 PL0 可读 ✓（同 GA106，反 TU106）。
- 走链健康类判决（-0x57 梯子语义、非对齐 pc 取指）仍归 dive 探针
  待补打——本首发未含 dive。

## 冷基线（一次性数据，FLR 前采样）

FEAT_PLM 0x823804=0xffffff8f；FEAT sweep 13/13 全可读（PL0 全可读）；
FBPA_PLM 0x9a0148=0xffffff0f（Ada 已知非致命值）；CYA 0x88724=0x2d；
CFG 0x88dcc=0x80000007；XVE_PLM 0x88ff4=0xffffff8f；BAR1_CAP_MIRROR
0x88bbc=0x3fc00；FUSE_VER=0x1（sigs=2）；FEAT_READOUT_1=0x00410080
（非零 = 出厂限速在位）；FUSE_SS_PLM 0x8200fc=0xffffffff [NO_DECODE]；
SEC2_CPUCTL 冷值 badf5620（heavy-secure 锁，正常）。

## 关联观测

内屏亮度调节失效（卡 100%）——见 [brightness-gop-skip-OBSERVATION.md]
（同机、同 boot 的 handoff 路径观测）。

## 关联观测（2026-12-15）

混合模式休眠恢复 + ACPI patch 首验（19 表 scan 2 靶 → patch `FINAL 2/2` →
S4 resume 后 patch + 解锁系统内保留）：[ad107-28e0-hibernate-acpi-1215](../ad107-28e0-hibernate-acpi-1215/README.md)。

auto 档单引导首测一次成功（v2.2.3-acpi.6，免描述符，19 表 2 靶 → 双 PASS →
`FINAL 2/2`，结果哈希与描述符轮逐位一致）：[ad107-28e0-auto-first-1215](../ad107-28e0-auto-first-1215/README.md)。
