# Issue #349 — EVGA RTX 2060 XC ULTRA（TU106-200 `1f08`）+ ASUS PRIME Z390-A：v2.3.0-rc3 `rebar=auto` + 解锁（默认 log_commit 完整复测 + A/B）

来源：[issue #349](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/349)（2026-12-18 报；2026-12-19 报告者移除 `log_commit = lines` 后补交完整日志、锁/解锁 ssdiag 与性能 A/B）
归档日期：2026-12-19

## 结论先行

- 官方 **v2.3.0-rc3**（commit `4c6fea97518220c4a0189de56b2fed86c4bcf0a8`，build `Fri 2026-12-18 18:01:32 +08:00`）在 ASUS PRIME Z390-A + i9-9900K 上，对 EVGA RTX 2060 XC ULTRA（`10de:1f08`）完成 **ReBAR 8192 MiB + 张量解锁**；EFI 全链读回、锁/解锁系统内 ssdiag、bench_v2 与 clamp_eval 双基准 A/B 齐全。
- **`log_commit = lines` 复现与排除**：首帖 `loader.log` 仅 169 行（停在 `PREP: select begin` / `TX-ASSET-DIAG: \tx-select-bdf.txt absent`）；报告者移除 `log_commit = lines` 改用默认写路径后日志完整（753 行、`log-commit=0`），事务结果也完整复核。由此把截断定位到可选的 `log_commit = lines`（marker 行 close/reopen）路径，而非默认单句柄路径。
- 这是 `1f08` 的第 2 个成功记录（首个是 [#338](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/338) Acer B360，无 ReBAR），也是**首个带 ReBAR 的 `1f08` 点**；同主板（Z390-A / BIOS 2004）此前已有 [#335](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/335)（RTX 2070 `1f02`）验证 Stage B。

## 平台与身份

| 项 | 值 |
| --- | --- |
| GPU | EVGA RTX 2060 XC ULTRA GAMING (`06G-P4-2167`)，TU106-200 Rev. A1，`10de:1f08`，SUBSYS `21673842`，BDF `01:00.0`，VBIOS `90.06.2e.40.0d` [UEFI]，6009 MB GDDR6（Micron） |
| 主机 | Intel Core i9-9900K (Coffee Lake)，ASUS PRIME Z390-A，AMI BIOS `2004`（2021-11-02），32 GB RAM；UHD 630 与 dGPU 均在 PCI 枚举中 |
| OS / 驱动 | Windows 10 22H2 `19045.7943`（日语）；NVIDIA 621.47 DCH（`32.0.16.2147`），**GSP 模式**（`EnableGpuFirmware = 1`） |
| 平台设置 | UEFI Secure Boot off、CSM off、BIOS ReBAR enabled、Above 4G Decoding enabled |
| 工具 | 官方 **v2.3.0-rc3**（`4c6fea97…`）；`sudo ./make-usbroot.sh --family all --out /x/ --no-install-prompt` |
| 启动布局 | 在每块 Windows 启动盘末尾缩出 200 MB FAT32 分区；原 200 MB EFI ESP 不动。loader 从该内部 FAT32 分区启动并链回 Windows |

`tx.ini`（首帖；复测移除 `log_commit = lines`，实际日志自报 `log-commit=0`）：

```ini
i_know_what_i_am_doing = 5
output = normal
rebar = auto
rebar_realloc = best-effort
rebar_then_tx
reconnect = on
# log_commit = lines   # 仅在首帖；复测移除后日志完整
chain_target_disk = 00000000-0000-0000-0000-000000000000
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```

## EFI 全链读回（完整 `loader.log`，753 行，默认 log-commit=0）

- 入口：`CONFIRM: armed mode (i_know_what_i_am_doing, marker or tx.ini) - 5s countdown auto-runs, ANY key aborts`。
- ReBAR 规划：`REBAR-AUTO: usable FB 6144 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 13, advertise field 7 (aperture 8192 MiB, advertised top 8192 MiB; demand = max(select, advertise-top))`。
- 初始 BAR1 `0x6050000000` 256 MiB（idx 8）；Stage B `best-effort` **Expand**：`expanding parent pf [0x6050000000..0x60ffffffff] -> [0x6200000000,0x64020fffff], moving BAR1 0x6050000000 -> 0x6200000000`，迁移 3 个 sibling BAR（`0x6060000000→0x6400000000`、`0x6062000000→0x6402000000`、`0x6062040000→0x6402040000`），全部读回 OK；`placed base=0x6200000000 aperture=0x200000000 live window=... expanded=true contained=true`。
- XVE pair：`0x88610` `0x00000000→0x00000b80`（advertise field 7 / top idx 13）；`0x88bc0` `0x00000801→0x00000d01`（size_idx 13）读回 OK；`FINAL mask 0x0003fc00 -> 0x0003fc00`。
- TX：`V67 present ... payload 64000 bytes fnv1a32=0xeaaacf5a` 且与 pinned image 匹配；`v67-tu10x-four-plm.bin` 64000 B。
- FWSEC：`WPR2 UP lo=0x17fe000 hi=0x17fee00`；GSP-HALT gate 95 ms；`WPR2 verified`。
- BOOTER：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0`；shape B → `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`stock signature restored`；`FLR skipped (Turing FEAT PLM does not survive FLR...)`；`CANARY-SET 0x0164c0de/0x0165cafe`。
- 显示/交棒：`NATIVE-GOP: LoadImage ok`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x017ec000 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ... tu10x:unlock=true ga/ada:ss0_unlock=false ss1_unlock=false plm_open=false`；`CHAIN-PRE: no preload arm ... legacy chain path`；链回固件 Windows 目标 `Boot0000`，`CHAIN-BOUNDARY: LoadImage ok` → `StartImage enter`。

## 系统内读回（ssdiag 0.8.33）

| 项 | 锁定态（另一次 boot） | 解锁态（同次 boot） |
| --- | --- | --- |
| 判定 | `VERDICT [turing]: NOT_UNLOCKED` | `VERDICT [turing]: UNLOCKED (override values live)` |
| Canary | `0x00000000/0x00000000 -> cleared` | `0x0164c0de/0x0165cafe -> intact` |
| Turing FEAT | PLM `0xffffff8f` closed；SS0 `0x00000000`；SS1 `0`；READOUT `0x00400080` | PLM `0xffffffff` OPEN；SS0 `0x88888888`；SS1 `0x8`；READOUT `0x00000000` full speed |
| BAR1 | `256 MiB (size_idx 8)` base `0x6050000000`；stock cap top 256 MiB | `8192 MiB (size_idx 13)` base `0x6200000000`；bridge PF `0x6200000000-0x64ffffffff` |
| RTD3 | `EnableRuntimePowerManagement = 0 (suppressed)` | `EnableRuntimePowerManagement = 0 (suppressed)` |
| 平台 | `PLATFORM-REBAR ... usable FB 6144 MiB ... target pair 13/7 = 8192 MiB` | 同左；`PLATFORM-FIT base factor 0x200000000 -> ceiling 8192 MiB (size_idx 13), fits=true` |

## 性能 A/B（torch 2.16.0+cu135 / CUDA 13.5，跨 boot）

报告者同时提供 `bench_v2`（4096²，3 预热 + 400 次）和 `clamp_eval`（`nvuu-clamp-eval/1`，8192²，8 预热，min 30 iters）：

**bench_v2（4096²，中位）**

| 精度 | locked | unlocked | 变化 | SM clock med/peak (MHz) | power med/peak (W) |
| --- | ---: | ---: | ---: | ---: | ---: |
| FP16 | 4.88 ms / 28.17 TFLOPS | 3.02 ms / 45.44 TFLOPS | **+61.3% (1.613×)** | 1995/2025 → 1860/1995 | 211/217 → 213/218 |
| BF16 | 34.54 ms / 3.98 TFLOPS | 34.43 ms / 3.99 TFLOPS | ~1.00× | 1965/1995 → 1965/1995 | 215/225 → 215/222 |
| TF32 | 19.99 ms / 6.88 TFLOPS | 19.92 ms / 6.90 TFLOPS | ~1.00× | 1890/1980 → 1890/1980 | 214/218 → 214/221 |
| FP32 | 20.10 ms / 6.84 TFLOPS | 20.18 ms / 6.81 TFLOPS | ~1.00× | 1875/1980 → 1875/1950 | 213/220 → 213/219 |

**clamp_eval（8192²）**

| Case | locked TFLOPS | unlocked TFLOPS | 比值 | clock locked → unlocked (MHz) | ratio_of_full locked → unlocked |
| --- | ---: | ---: | ---: | ---: | ---: |
| fp16_fp16acc | 48.74 | 48.84 | 1.002× | 1837.5 → 1837.5 | 0.863 → 0.865 |
| fp16_fp32acc | 29.31 | 47.83 | **1.632×** | 1965 → 1800 | 0.971 → 1.730 |
| bf16_fp32acc | 3.97 | 3.99 | 1.006× | 1950 → 1965 | — |
| tf32_fp32acc | 6.35 | 6.36 | 1.002× | 1860 → 1860 | — |
| int8 | 22.07 | 22.03 | 0.998× | 1867.5 → 1867.5 | 0.192 → 0.192 |
| fp32_control | 6.34 | 6.35 | 1.002× | 1845 → 1860 | — |

**读法**：增益只落在 `fp16_fp32acc`（bench_v2 FP16 +61.3%，clamp_eval 1.63×），且锁定→解锁时钟反而从 1965 降到 1800 MHz——反向时钟证据；`fp16_fp16acc` 与 INT8 对照平，BF16/TF32 在 Turing 上本来走软件/FP32 路径也平；`power_limit` 216.60 W / max 217.00 W 未动，采样功耗几乎不变。跨 boot 锁态/解锁态各自 ssdiag 确认（非同一会话单变量）；数值误差检查全部 `ok=True`。

## 限制与未验证

- 锁定/解锁基准为跨 boot 对照（各自 ssdiag 确认），不是同会话单变量；无重复多轮统计。
- 未测 S3/S4、睡眠/休眠恢复、重启持久性和长时稳定性；报告者设置了 `EnableRuntimePowerManagement=0`（suppressed），但其自述不使用 S3。
- `chain_target_disk` 为全零 GUID（首帖 config）；完整日志确认链回固件首选 Windows 目标 `Boot0000`。
- `tx.ini` 首帖包含 `log_commit = lines` 且导致日志截断；复测移除后日志完整，实际日志 `log-commit=0`。详见下文“遗留问题”分析。

## 遗留问题：`log_commit = lines` 在部分固件上丢日志（2026-12-23 分析）

- **现象（原始事实）**：首帖 `tx.ini` 设置 `log_commit = lines`，日志自报 `diag7 log-commit=1`；`loader.log.log_commit-lines-incomplete` 只有 **169 行 / 14,814 B**，最后两行是：
  - `[   1648ms] ... PREP: select begin`
  - `[   1654ms] ... TX-ASSET-DIAG: \tx-select-bdf.txt absent`
  同机同卡移除 `log_commit = lines` 后（`log-commit=0`）得到 **753 行 / 82,520 B** 完整日志，事务/ssdiag/A-B 均正常。两文件均在本目录归档并带 SHA-256。
- **触发频率**：按 loader 的 `FLUSH_MARKERS` 表统计，169 行截断日志中已有 **33 行命中 marker**（约 1.6 s 内 33 次 close/reopen，约 20 Hz）；完整 753 行日志约 **313 行**命中 marker。`lines` 下每个 marker 行都执行 write → `Flush` → `Drop/Close` → `reopen_log()`（`get_image_file_system` → `open_volume` → `open(ReadWrite)` → `set_position(EOF)`），即每次触发 FAT 目录项/时间戳写回。
- **代码事实**：
  - `loader/src/logging.rs`：`durable = marker && log_commit() >= 1`；写入/Flush 成功后 `take()` 掉句柄（RAII Close）再 `reopen_log()`；**一旦 reopen 返回 None**，立即置 `file=None`、清除 quiet、打印 `LOG: file log lost during run ...` 到 console（不再写入文件，且 `no_console` 下不可见），本轮后续日志只留在 console。
  - `reopen_log()` 返回 `Option<RegularFile>`，用 `.ok()?` 丢掉了 `EFI_STATUS` 和具体失败步骤；因此 #349 无法证明失败发生在 `open_volume`、`open` 还是 `set_position`。
  - `uefi-rs 0.41` 的 `FileHandle::drop` 调用 Close 但只把错误交给 `log::error!`（低于 Info 过滤阈值，不会落盘）；EDK2 EnhancedFatDxe 的 `FatClose()` 固定返回 `EFI_SUCCESS` 并忽略内部 `FatCleanupVolume` / flush 错误。Close 阶段错误在现有路径中不可见。
- **可能原因（按当前证据，非定论）**：
  1. **高频 FAT 元数据 churn / 固件 FAT 驱动状态机缺陷**：1.6 s 内 33 次 open/seek/close 同一文件并反复写目录项，远超正常 UEFI 使用模式；某些固件（或内置 FAT32 分区所在的存储栈）可能在目录缓存、`FAT_OFILE`/`FAT_IFILE` 引用、目录项 LFN/8.3 更新或资源池上出错，之后 reopen 失败。33 次这个量级接近 32 的整数边界，但是否为固件句柄/池上限尚未证明。
  2. **瞬时介质/写回错误被无重试放大**：Close 内部的 dirty-cache/目录项写回若短暂 busy 或返回设备错误，被 `FatClose` 忽略；紧接着的 reopen 可能读到未一致的目录状态或直接返回错误；`reopen_log()` 无重试且失败即永久关闭文件日志，导致一次瞬时错误变成整轮丢日志。
  3. **重复 open_volume/root.open 的资源/句柄管理**：每次 reopen 都重新获取文件系统、打开根卷、打开 `\loader.log`、Seek EOF；若某固件在重复打开/关闭同一文件时泄漏 pool/句柄或没有正确更新目录项缓存，累计到一定次数后 reopen 失败。`uefi-rs` 侧 Drop 会关闭句柄，但固件内部实现不可见；`#198` 已记录同类 close/reopen 路径在 Y9000P 固件上从首次创建就失败，说明该机制在不同固件上确实不稳定。
  4. **EOF/大小缓存不一致**：reopen 后目录项大小若滞后，`set_position(END_OF_FILE)` 可能 Seek 到旧位置（理论上后续写入会覆盖旧内容）；但 #349 的截断文件逐行连贯、只是停止，没有重复/覆盖痕迹，更像 reopen 直接失败而非位置错误。
- **边界**：仅凭 #349 无法区分上述原因；不同固件/介质受影响程度不同（默认 `log_commit=off` 同机完整）。`log_commit = full`（level 2）包含同样的 marker close/reopen 路径并额外增加创建即 Close，在受影响固件上风险相同；`lines`/`full` 应仅用于挂死取证诊断，不是日常推荐配置。
- **处理与待办**：
  - 文档/FAQ 已记录：日志在 `log_commit = lines` 下截断时，不代表事务停在最后一行；删除该配置改默认 `off` 复测即可。console 的 `LOG: file log lost during run ...`（若可见）是文件丢失提示。
  - loader 待加固建议：`reopen_log()` 返回并记录具体失败步骤/`EFI_STATUS`；失败时重试一次或回退到单句柄/已有句柄继续写；降低 marker 触发 close/reopen 的频率（或只对关键事务边界 close）；在 `no_console` 下把丢失提示写入可持久化的其他位置/屏幕可见提示（需符合“零 GPU 写”）；在仿真中注入 reopen 失败场景回归。

## 附件校验

| 文件 | 字节 | SHA-256 | 说明 |
| --- | ---: | --- | --- |
| `loader.log` | 82520 | `a785351109dd094abed4b281420cbbd4f914b9a8af6692c2762fe711f3bf642c` | **复测完整日志**，753 行，补齐 EFI 全链 |
| `loader.log.log_commit-lines-incomplete` | 14814 | `83a553d28de69a58822e516d54f0dfb1102d09c0cf8abf0e03278534c603d4a5` | 首帖截断日志（169 行），`log_commit=lines` 证据 |
| `ssdiag-first-post.txt` | 46695 | `908282ff0ea58c4ff7394829ab84c4cddd0ddbe5c294eba8330959e6b6c6e226` | 首帖 ssdiag（RTD3 键尚未设置） |
| `locked-ssdiag.txt` | 45954 | `efb0ba383c7b3c9a1bf290b65a89ea02cd6850cb6a2bc3062672ff2f6a921e2d` | 锁态 ssdiag 0.8.33 |
| `unlocked-ssdiag.txt` | 45840 | `67edf0469a723bf64a0571e8e845e5ebdc0bf5ce86b6b237902caf3f11e4013a` | 解锁态 ssdiag 0.8.33 |
| `locked.txt` | 597 | `cad93a6f49646b823fe47285e8691d70ddaed597e72f81d2eccb55c89904820f` | bench_v2 锁态 |
| `unlocked.txt` | 601 | `9b8a2064aa29bdaa4903a397b4881ab64c10504d187c9309e41b1b358e7f2784` | bench_v2 解锁态 |
| `locked-eval.json` | 8856 | `04c3eec555ecb0bde7502f87eef9359dbd3023b5f855b6b9d5c9f40c8ee35e50` | clamp_eval 锁态 |
| `unlocked-eval.json` | 8816 | `723198fd85ec67746cf14c642cb7eaae4865cfd4f73262e1d66c17e661438bb0` | clamp_eval 解锁态 |
