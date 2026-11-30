# AD106 (10de:28e0) 台架 —— 首发判决（2026-11-30）

## 身份钉死（宪法 §5，首采记录）

- PCI `10de:28e0` @ `0000:01:00.0`（class 000300；fn 0.1 = 10de:22be audio）
- PMC_BOOT_0 chip-id `0x197000a1` → **AD106 die**（4060 Ti 级，非 AD102）
- NV_PROM 首 64KiB crc32 `0xd4a7daa2`（magic 0xeb7eaa55；全 ROM hash 待补，
  `\tx-prom-sha256.txt` 未布）
- 板载 ReBAR：BAR1 supported 8G/…/64M，current **8192 MiB**（size_idx 13）

## 首发：六写判别式载荷（firstshot-six-witness-SUCCESS.log）

点火内容 = AD102 族 six-witness 链（0x1480/0x1484/0x1488 ×
0xC0DE0100..105；装载文件名 four-plm.bin，为让 loader 选择器拾取而换名，
实际字节 = six-witness 链——witness 读回与 marker 双证）。

**三证全中：**

1. `SEC2 MAILBOX0=0x67b00001`（stock marker）= 走链跑完全部六写 +
   marker 发布 + 干净退出；
2. `POST-BOOT: WITNESS 0x1480=0xc0de0103 0x1484=0xc0de0104
   0x1488=0xc0de0105 (pre-FLR)` = 写 4-6 落地且 PL0 可读（写 1-3 同址被
   4-6 按序覆盖，走链顺序保证）；
3. loader 的 unlock=false 与 EIO 判决 = **预期非事件**（此载荷按设计
   不含 PLM flip，纯判别式；loader 按 unlock 链判）——failure-path
   unwind 干净：签名复原 → emergency FLR（wpr2_hi=0x0，gfw_boot=0x1）
   → 正常链入 bootmgfw。

## 判决含义

- **AD10x = family-portable 实证**：AD102 抽取资产（booter/FWSEC/WprMeta）
  + AD102 文法 synth 在 AD106 die 上全链绿（WPR2 verified → booter fired
  → 六写全落地 → marker）——宪法 §9.1 的"逐芯片几何"在 Ada 家族内以
  family 粒度成立，非逐 die。
- **六写车道 FIELD-PROVEN**（首例 Ada 硅证据；此前仅 GA102 六写有硅证）。
- witness 寄存器 0x1480 族在 AD106 PL0 可读 ✓（与 GA106 同，与 TU106 反）。
- 首发未用 dive 探针（用户直接上了判别式件）——dive40/457 仍开放。

## 冷基线（一次性数据，FLR 前采样）

FEAT_PLM 0x823804=0xffffff8f；FEAT sweep 13/13 全可读（PL0 全可读，同
GA106 反 TU106）；FBPA_PLM 0x9a0148=0xffffff0f（Ada 已知非致命值）；
CYA 0x88724=0x2d；CFG 0x88dcc=0x80000007；XVE_PLM 0x88ff4=0xffffff8f；
BAR1_CAP_MIRROR 0x88bbc=0x3fc00；FUSE_VER=0x1（sigs=2）；FEAT_READOUT_1
=0x00410080（非零 = 出厂限速在位，解锁目标成立）；FUSE_SS_PLM
0x8200fc=0xffffffff [NO_DECODE]；SEC2_CPUCTL 冷值 badf5620（heavy-secure
锁，正常）。

## 下一发

four-plm.bin 文件内容恢复为 golden（盘上有 -golden 副本）后打真解锁件；
dive40/457 可选补打（下界测定）。
