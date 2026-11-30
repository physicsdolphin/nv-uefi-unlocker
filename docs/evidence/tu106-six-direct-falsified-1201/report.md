# TU106 six-direct merged candidate 证伪 + 10w 对照全绿（2026-12-01）

> 三轮台架（TU106 2070 `1f07`，Z170，H 棒，`wpr=small`，armed=2s）。问题域：gpu-unlock 3.0.0-beta 考察衍生——两条公开 TU102 六写推导（their FF38 / our FF40+plain-ret）的合并候选能否硅片存活。结论：**不能；六写直接入口语法在 small-WPR 面上的 dispatch 契约仍未解**，pivot 语法（10w/328）重申为唯一在役 TU102 链。

## 三轮矩阵

| 轮 | loader | 载荷槽 | 结果 |
|---|---|---|---|
| #1 | ff1a5bf+DMACTL（**wrong-reg inert**：poll 误读 0x110=DMATRFBASE，瞬通） | merged six-direct（经改名入 four-plm 槽，sha `e517add6` 已验） | **FAIL**：`0x31`→sanitize@sample0→`dma_landed=false`→5s 永不 halt→失败 FLR（干净回卷） |
| #2 | 8eced5c（corrected poll `0x10c & 0x6`——**通过，无 tolerated 行**） | 同 merged | **FAIL 同形**（逐字节同 #1）→ scrub 窗口假设按预设判据排除 |
| #3 | 9be84dc（+sampler 不再于首个 sanitize 盲断） | **10w-noclose（`2036fd08`，11-30 绿色本体）** | **FULL GREEN**：halt@sample3、mbox0=0x0、POST-BOOT `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8` READOUT=0、`execution verified`、FLR skip、canary intact、POST-GOP intact、**`unlock=true`** |

## 判读

1. **loader 洗清**：10w + 当前 main（含 DMACTL 修复）全绿 → 2.2.0 收尾增量与 DMACTL poll 均无回归。DMACTL 修复保留（PR #294 硅片依据不变；round #2 通过性自证无害）。
2. **merged 证伪**：两轮零写证据（POST/HANDOFF PLM 恒 `0xffffff8f`/badf，selectors 未锁存）+ 永不 halt。sampler 盲断（首 sanitize 即 break）使"未落地"与"落地后链崩溃"不可分——但两种形态都致死。
3. **六写直接入口语法 dispatch 契约仍未解**：FF38-$r3（12-14 轮，台架日构建）= 链 engages 但 write-1 打进垃圾 fuse row + `0x6521` SE/CSB 自旋；FF40-$r2 + plain-ret hop（本轮）= 零写 + 永不 halt。**两个 base 都不对**（或 A/V 槽位在 small-WPR 位移下错位）。falcgen 描述中"the six-recipes-ctrl control-word experiment pending"即为此设：需要 marker 值写入探针看 A/V 实际落点。
4. **pivot 语法重申**：10w-noclose 在当前 main 上复绿（本轮）+ depth-328 已证（11-30）——能力严格优于六写（328 写 vs 6 上限），六写线无存续理由，除非 control-word 探针翻案。

## sampler 盲断教训（已修，9be84dc）

旧 sampler 在首个 `0xdead5ec2` 采样即 break——#1/#2 在 sample 0 后零观测。已改为持续监视至 halt/2s 窗口；round #3 证明 sanitize-先于-采样是常态形态（#14/#90 假阴性家族），新日志正确记为"continuing to watch"。

## 附带修复

- DMACTL scrub poll 首版轮询错寄存器（0x110=DMATRFBASE vs 0x10c=DMACTL，8eced5c 修正）——round #1 因此实跑修复前时序，意外拿到 scrub 竞态形状的现场复证（该形状 = #74 的 `0x8400100` 永不 halt）。
- 布台流程教训：`cargo efi`（readonly）与 `cargo efi-tx` 同产物路径最后者胜——round #2 差点布 readonly（boot 前抓到）；校验规则 `grep -a -c "TX BUILD"` 已入 memory 与 ROUND 文档。

## 现场

- round #3 全量日志：`round3-10w-control-GREEN.log`（本轮 Documents 副本）。
- round #1/#2 关键行已转录本报告；原始 log 未存档（就地轮转覆盖）。
- merged 候选归档：`.tu-bench/v67-tu102-six-direct.bin` + `...round2-staged.bin`（sha `e517add6`，未入库）。
- 棒上现行：four-plm 槽 = 10w-noclose（本轮绿色，留作 production）；merged 候选撤下。
