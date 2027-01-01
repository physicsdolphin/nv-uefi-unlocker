# TU10x 取证诊断协议 v2（v2.1.8，2026-10-31 第二轮）

> **v2.1.8 变更**：① GSP-HALT 判据（精确 WPR2 lo+hi + GSP HALT 10s + mailbox 回读 + scratch0e FRTS 错误码门控）**转正为 tu10x 默认**——#62 R1 场证明（`WPR2 UP 3ms` vs `HALT 156ms`，34.9→69 TFLOPS），`\tx-no-gsp-halt-gate.txt` 为逃生开关（恢复旧行为，仅消融用）；② **FWSEC staging 默认改低位**——#74 第 15-28 轮单变量实锤 ≥4GiB 在 TB 平台全链不可达（`WPR2 never came up` 零残影），而 sub-4GB FWSEC 在 #16/#12/#14/#74 全绿零反例；meta/sig/radix 维持 >4GB 门控，`\tx-fwsec-high-staging.txt` 恢复旧高位（消融用）——**历史：该 marker 及 staging 三件套已于 2026-11-25 退役（零探测，盘上惰性），当前由自动 STAGING-FALLBACK / FWSEC-FALLBACK 接管**；③ `\tx-fwsec-gsp-halt.txt`/`\tx-fwsec-hold-dma.txt` 退役（已转正/页复用轴证伪）；④ `\tx-sec-base.txt` 的 `0x` 前缀解析修复（曾无声失效，坑了 #57 E 轮——`0x200` 与 `512` 现在等价；该 marker 本身已于 2026-11-25 退役）；⑤ 0x89 提示扩为三成因（桥 BME/地址带不可达/固件 IOMMU——#74 实证 BME 全开仍 0x89）。
>
> **现行 staging 行为（2026-12-17 注）**：手工 staging marker 三件套（`\tx-low-staging.txt`/`\tx-fwsec-high-staging.txt`/`\tx-fwsec-vram-staging.txt`）与 `\tx-sec-base.txt`/`\tx-bootvec-sec.txt` 全部退役、盘上惰性（tx-ini:35-48，faq:107）。默认：Turing 的 `high_staging` 按 `family_is_turing` 自动设定（tx.rs:1063-1066）；booter `0x89` 且宿主 meta magic 完好 → 自动单次 **STAGING-FALLBACK**（函数级 FLR + FWSEC 重点火 + LOW 带重暂存，v2.1.12-rc1）；FWSEC A 类指纹（WPR2-never + 空窗残影 `0x1ffffe00/0` + CPUCTL=0 + EXCI[15:0]=0x3ff）→ 自动单次 **FWSEC-FALLBACK**（函数级 FLR + BME 重臂 + VRAM staging 重点火，2026-11-22，tx.rs:1217-1246）。
>
> 配套：[tu10x-booter-0x91-matrix.md](../tu10x-booter-0x91-matrix.md)（成败矩阵+第一轮结果+指纹）、[tu10x-booter-nsstub-disasm.md](../research/tu10x-booter-nsstub-disasm.md)（mailbox/EXCI 字典）。

## 每次运行自动记录（回收清单不变，另加）

- `GSP-HALT gate: … halted=true after Nms` + `FWSEC result (kernel shape): … frts_err=…`——**默认开启**；Nms 是该机 FWSEC 尾巴时长的直接测量。
- `BOOTER-AUDIT: ns/dmem readback MATCH` 为有效判据；**sec 行在 Turing 上一律返回 scrub 毒值（成功机实证），无判别力**。
- `signature DMA never landed` verdict 仅 V67 模式有意义；replay/快速 sanitize 下是已知假阴性。

## 按残留类的第二轮消融（每轮一次冷启动、一个变量）

**A 类（FWSEC 死：`WPR2 never came up`）——#89 型**：
1. **v2.1.8 默认已修 TB 型**（FWSEC staging 低位化，#74 实证）——#89 已证明低位在该机**仍不够**（EXCI 0x009003ff）。
2. **（历史；已转正为自动回退）原 v2.1.9 手动载具 `\tx-fwsec-vram-staging.txt`**（#89 实证路径）：FWSEC 镜像经 BAR1 写入 FB 16MiB、GSP FBIF TRANSCFG4→LOCAL_FB（(t4&!7)|4）、BL DESC 指向 VRAM，WPR2 验证后恢复 sysmem 口径；**meta 留 sysmem**（RE+实测：VRAM meta→0x89）。该 marker 已于 2026-11-25 退役；同一载具现由 FWSEC-FALLBACK 自动触发（tx_fwsec.rs:1015-1047,1023-1029；tx.rs:1217-1246）。
3. 若 booter 阶段变 0x91/0x89（#16 型 sub-4GB meta 锁），回报即可（混合带机器的存在性本身是重要数据）。
4. **FWSEC-FALLBACK 已落 main（2026-11-22，#89/#275 双机指纹）**：主链 FWSEC 点火死于 A 类签名（WPR2-never + 空窗残影 `0x1ffffe00/0` + `CPUCTL=0` + EXCI[15:0]=`0x3ff`；EXCI 只比低 16 位——#89 高位带 `0xa`/低位带 `0x9` 子码随带漂移）时，免 marker 单次 `FLR(false)` + BME 重臂（#156 rc2 场教训）+ VRAM staging 重点火；重试再死 = EIO 终态，单发无循环。`\tx-fwsec-vram-staging.txt` 已于 2026-11-25 退役（零探测、盘上惰性）——现无手动先手档，全部由自动梯接管。健康台架无法真机复现 A 类——触发器的真机验证依赖两台无 marker 复测（sim t41–t43 覆盖门控逻辑：触发/负控/终态单发）。

**B 类（FWSEC 全绿但终值 0x0B/0x11）——#57、#82**（v3 语义：GA 明文 RE 定位为**签名/验证参数域**——meta/WPR2 校验已过、死在签名页 DMA→PSS 验签→期望值对账）：
1. ~~`\tx-low-staging.txt`~~（全局低位，meta/签名/radix/boot image 一起压低）——**已退役（2026-11-25，零探测、盘上惰性）**；该域失败类现由自动 STAGING-FALLBACK（booter `0x89` + 宿主 meta magic 完好 → 函数级 FLR + FWSEC 重点火 + LOW 带重暂存）覆盖。历史理由是该域的 DMA 地址带是头号变量（与 #74"签名/radix ≥4G→挂死"同域）。
2. ~~`\tx-bootvec-sec.txt`~~（跳 NS 桩直入安全段）——**已退役（2026-11-25）**；`\tx-sec-base.txt` 同期退役，nsstub 摆位季研究旋钮全部移除，header-derived 默认摆位是 shipped shape（tx_booter.rs:874-875）。
3. Windows 侧（#82）：升级 GSP≥620/驱动≥621 后复测（D 类预防——615.78/617.42 已实证 init 重编程 FEAT）。

**E 类（Windows 病态）——#90**：先跑 stock 基线三件套（不插 U 盘正常启动 + ssdiag 读数 + VRAM/内存测试排 WHEA）再谈软件。

**纪律**：彻底断电冷启动；同会话失败不重试；回收完整 loader.log。
