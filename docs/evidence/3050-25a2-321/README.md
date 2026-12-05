# RTX 3050 Laptop 4GB（`25a2`）/ ASUS TUF A15 FA506NCG：hybrid + RTD3 键保留（issue #321）

来源：[issue #321](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/321)，
2026-12-04，作者 JILM1（Javier Leonor）。官方 **v2.2.0**（未本地修改）+ ssdiag
**0.8.21**；UEFI U 盘手动确认。

## 原始文件

| 文件 | 行数 | SHA-256 |
|---|---:|---|
| [`loader-rtd3-20261204.log`](loader-rtd3-20261204.log) | 594 | `723f63b3604f18808072853bd655a259d4d12ad987215139f7ed4f43d83fe318` |
| [`ssdiag-despues-test-20261204.txt`](ssdiag-despues-test-20261204.txt) | 490 | `923ac9909772620cfd938403b66dd1d75dd8004569a1431fcd8fed03e1b535c2` |
| [`gpu4096-base-20261204-133445.json`](gpu4096-base-20261204-133445.json) | 279 | `f4ba67dc9e5e4144ce636a9d9fb42ac5853ccdf7f73b36c9103ae9af07df1a31` |
| [`gpu4096-despues-20261204-134250.json`](gpu4096-despues-20261204-134250.json) | 267 | `03e0fe1bd95abfef35ae0c5adece9a8e50f4603b25f9d5f51962323b39f6e0b8` |

四份均为 UTF-8；loader 日志为 CRLF。第一轮（**未设 RTD3 键**）的 ssdiag 报告者
未保存，失败签名仅为正文自述。

## 配置

| 项 | 值 |
|---|---|
| GPU | RTX 3050 Laptop GPU 4 GB，GA107 `10de:25a2`，SUBSYS `1043:1504`，BDF `01:00.0` |
| VBIOS / 驱动 | `94.07.a0.00.bc` / `32.0.16.1064`（610.64），LEGACY（`EnableGpuFirmware` 未设） |
| 笔记本 / BIOS | ASUS TUF Gaming A15 FA506NCG / `FA506NCG.304`（2026-03-11） |
| CPU / RAM | Ryzen 7 7445HS（6C/12T，Radeon 740M）/ 15,636 MiB |
| OS | Windows 11 25H2 `26200.9974`，Secure Boot 关 |
| 显示拓扑 | UEFI 日志自述 **hybrid**；物理走线 / MUX 模式未独立核验 |
| CSM / ReBAR | 未知 |

## EFI 链（第二轮，键=0）

- loader v2.2.0 TX 构建；`SAMPLE` 段 BAR0 全 `0xffffffff`——日志自证
  `SAMPLE: BAR0 not decoding at sample time (all-ones) - MEM enable happens in the
  claim`，故本轮**没有冷基线**；`IDENTITY` 也未做 PROM hash。
- FWSEC：PROM 1 MiB、signature `0xaa55`、fuse raw `0x3` version 2、
  `imem=0xe300 dmem=0x980 pkc=0x724 sigs=0xf ucode=9`；WPR2 验证通过。
- BOOTER：`sec-imem 0x100+0x8900`、`dmem 0x8a00+0x6200`、PLM 翻转
  `0xffffff8f → 0xffffffff`（~98.6 ms）。
- `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；POST-FLR WPR2
  `0x1ffffe00/0x0`、选择器穿 FLR；`CANARY-SET 0x0164c0de/0x0165cafe`；
  POST-GOP `FEAT_PLM=0xffffffff`/SS/`READOUT_1=0`/canary intact；
  HANDOFF-OUT `pmcsr=0x0008 dstate=D0`，三布尔全对；链到 Boot0000
  `\EFI\Microsoft\Boot\bootmgfw.efi`。

## 系统内（ssdiag 0.8.21，解锁后）

- `GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed)`。
- 卡 `PMCSR=D0 (0x0008)`；根口 `00:01.1` = `1022:14ee`，`PMCSR=D0` → rail intact。
- `CANARY_A/B = 0x0164c0de/0x0165cafe -> intact`；
  `PLM 0x00823804 = 0xffffffff (OPEN)`；`SS0=0x88888888`、`SS1=0x00000008`、
  `READOUT_1=0`；`VERDICT [ampere]: UNLOCKED`。
- `PMC_BOOT_0=0xb77000a1`（GA107）。

第一轮（键 absent）同链进系统 `NOT_UNLOCKED` + canary cleared（未存 ssdiag）。
两轮只差这一个键，构成跨引导的单变量对。

## 性能（报告口径）

PyTorch 2.11.0+cu128 / CUDA 12.8，`torch.mm` 4096²，每精度 5 次预热 + 2 轮 ×20 次
CUDA-event 计时；表值为两轮中位的均值；低精度归约关闭，TF32 仅用于 TF32 行。

| 精度 | 锁定 | 解锁 | 变化 |
|---|---:|---:|---:|
| FP16 | 13.305 | 23.302 | +75.1% |
| BF16 | 14.934 | 24.790 | +66.0% |
| TF32 | 7.461 | 12.376 | +65.9% |
| FP32 对照 | 4.003 | 4.075 | +1.8% |

## 逐轮回核（本档案的计算）

| 精度 | 锁定 R1 / R2 | 解锁 R1 / R2 | 合并 40 样本中位 | 合并倍率 |
|---|---:|---:|---:|---:|
| FP16 | 11.839 / 14.772 | 23.195 / 23.409 | 14.279 → 23.286 | **1.63×** |
| BF16 | 14.635 / 15.234 | 23.334 / 26.245 | 14.901 → 23.481 | **1.58×** |
| TF32 | 7.464 / 7.458 | 11.721 / 13.032 | 7.458 → 12.574 | **1.69×** |
| FP32 | 4.023 / 3.982 | 4.101 / 4.050 | 4.000 → 4.076 | **1.02×** |

- **锁定态 FP16 第一轮是时钟/功耗斜坡**：20 个样本里 17 个落在 11–12 区间、
  末尾才跳到 14–15；遥测从 `210 MHz / 5.30 W / 8%` 到 `1920 MHz / 14.54 W / 99%`。
  报告的“两轮中位均值”用 13.305 作除数，+75.1% 因此对统计口径敏感；合并中位
  给 1.63×。BF16/TF32/FP32 的锁定两轮稳定（≤4%），但解锁 BF16 第二轮比第一轮高
  12.5%，同样带来口径差异。
- 稳健结论：张量路径约 **1.6–1.7×**，FP32 对照 +2% 以内；逐精度头条数字随
  “如何丢弃斜坡轮”变化。跨引导 A/B（base 13:34 / 解锁 13:42），未定频。

## 意义

- 这是 `25a2` 的**第三形态**：小米独显直连（#236）、AMD Acer 纯 MUXless（#266）
  之外，**hybrid（按 UEFI 日志）+ 驱动级 RTD3 键**保留。与 #314（Legion 82RC
  hybrid + 同键仍丢，必须 BIOS 独显直连）构成对照：`hybrid + 键` 不是普适无效，
  平台/固件相关；与 #126（MUXless + 键）同向，但平台不同（ASUS / AMD 7445HS）。
- ssdiag 的 `RTD3` 现值行与 `POWER:` 行再次证明：键生效时卡/根口都在 D0，
  保留判据（canary intact + `UNLOCKED`）与 EFI 侧 HANDOFF 三布尔一致。

## 边界

- 显示拓扑仅 UEFI 日志自述 hybrid；MUX/走线未独立核验。
- 第一轮失败未存 ssdiag；失败签名（`NOT_UNLOCKED` + canary cleared）是报告者自述。
- 跨引导 A/B、时钟未固定；锁定态 FP16 第一轮有斜坡，见上。
- 单卡单系统；S3/休眠、长稳、驱动升级后键的存活性未测。
- CSM/ReBAR 未记录；本档案不做平台外推。
