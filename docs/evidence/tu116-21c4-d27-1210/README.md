# TU116 21c4：0.3.3 two-d27（a09fd699）EFI 全绿 + Windows 驱动拒绝（2026-12-09/10）

载具：nv-uefi-unlocker v2.2.1（built 2026-12-09 21:22）；GPU：GTX 1660 SUPER
（TU116 `10de:21c4`，BDF `82:00.0`，X99 台架）。结论先行：

- **TU11x EFI-green 金标确定为 `a09fd699…`**（fnv1a32 `0xde6410ef`，64000 B）：
  falcgen 0.3.3 `--gate four-d27` two-d27 = 场证 `$r3` 入口
  （`r3@0xF938=0x6140`、`V1@0xF940`、`A1@0xF944`、`pc@0xF94C`）+
  写集 `FEAT_PLM=0xffffffff`、`WPR2_HI=0` + **写型 0xD27 终端**
  （`0x8E18←0`、`0x8E08←0xC2` → `0xCBD` → `0x1CDD` → `exit @0x7EC6`）。
  再生：`falcgen synth --family tu11x --gate four-d27 --writes 0x409650=0xffffffff,0x1fa828=0 --out v67-tu11x-four-plm.bin`。
- **被替换的旧金标 `e33c2c23`（0x7E62 stock 完成段）在 TU11x 上结构性失效**：
  D66 第一笔读 `0x8E04` 被 pre-driver 读型 doorbell 饿死 → 5 s CPUCTL 超时 →
  loader `ETimeout` + 原厂回卷（C2 轮；与 TU117 `#286/#348` 双证）。原 park 尾
  `c79208ac` 更早被证伪（跳过 D27 释放，OS 全拒）。
- **EFI 全绿（D1/D2，D2 = a09fd699）**：booter `halted, mailbox0=0x0 mailbox1=0x1
  exci=0x00900100`（sample 0）；POST-BOOT `FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0`、
  `WPR2_HI=0x0`；loader 写 selectors 读回 `SS0=0x88888888 SS1=0x8`；
  `TX: stock signature restored`；`FLR skipped`；`CANARY-SET ... readback ok`；
  POST-GOP `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x0
  WPR2_LO=0x017ec000 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)`；
  `HANDOFF-OUT ... tu10x:unlock=true`。入口 4/4（C1/W2/D1/D2 均无 `mbox0=0x47`）。
- **Windows 仍拒绝**：D1/D2 legacy 驱动 init 内核死锁（Caps Lock 无响应）；
  D1×GSP `Code 43`。D1×GSP 系统内：`WPR2=0x017cd000/0x017cde00`（驱动 FWSEC
  重建）、`BSI_SCRATCH15=0x201001bf`（handoff=1，非 DONE）、`GSP_CPUCTL=0x10`、
  `GSP_EXCI=0`、`SEC2 0x10/0/1/EXCI 0x00900100`、`GFW_PLM=0xffffff8f`；健康对照
  `BSI=0x641001bf`（DONE）、`WPR2=0x0176c000/0x0179d000`（Δ`0x31000`）、
  `MMU_LOCK 0x1ffffff0/0`、`SEC2 0x20/0/0/EXCI 0x3711`。失败点在“驱动 FWSEC
  之后、驱动 booter 之前”。
- **TU117 0.3.3 对照（`#286` comment-14，jqh114）**：two-d27 派发开火、干净 halt、
  release 写已提交、解锁存活过驱动 init；驱动仍 `Code 43` 且拒绝点前移。EFI 侧
  与 TU116 一致，OS 接受仍未解。

## 轮次表

| 轮 | payload | sha256 前缀 | fnv1a32 | halted mbox0 | POST-BOOT PLM | SS0/SS1 | WPR2_HI | unlock | 驱动 |
|---|---|---|---|---|---|---|---|---|---|
| C1 | C1-four-park-2w | `e14f6b87` | `0x16f150ce` | `0x1` | `0xffffffff` | `0x2300002/0x7` | `0x0` | true | 未记录（预期 Code 43） |
| W2 | W2-four-release-stock | `6fb46146` | `0x7fdb37ce` | `0x15` | `0xffffffff` | `0x0/0x0` | `0x0` | true | legacy Code 43 |
| D1 | D1-two-d27-v1 | `9c7c8c64` | `0x99fb4818` | `0x0` | `0xffffffff` | `0x0/0x0` | `0x0` | true | legacy 内核死锁；GSP Code 43 |
| D2 | D2-two-d27-vc2 | `a09fd699` | `0xde6410ef` | `0x0` | `0xffffffff` | `0x0/0x0` | `0x0` | true | legacy 内核死锁（"GSP"轮未真启用，不算 GSP 点） |

其余轮次（C1×GSP、D1×GSP、C2 stock 完成段 5 s ETimeout、fwsec-only WPR2_HI 守卫
混淆、ssdiag `0x8e00-0x8e20` 全 `0xBADF1002`）见各轮 md。

## 文件

| 文件 | sha256 |
|---|---|
| `2026-12-09-C1-W2.md` | `d44e73528a8f00b517e82f2a727bfa431ca365ef29466cfbef5da03c9843bdba` |
| `2026-12-10-C1-W2-D1-D2.md` | `1f16bd7399fe7a714a72c23286f8d3d21f8cb82028462d92bdae20fb3f14fb7e` |
| `2026-12-10-C1-GSP.md` | `a32870fd07201326e4bf4eb80441ee8b7494f83364b5b4521c98d114b91070b9` |
| `loader-C1.log` | `5f6be9911d742b7572bbb386ceb12473f9d50a2c67fe276e35805b26bef92ab5` |
| `loader-W2.log` | `b2fc4ab03ea5a7a1374edc2e85b76a31523992768df520d3378e5023868975b7` |
| `loader-D1.log` | `1473bee0d5e446b20be4eab0a3a4bb8fd8975f3a185decb84e26cfa5003d0f2a` |
| `loader-D2.log` | `40376d3d22ef3dc0ebae79f96fe7cd8d7c2b913bce0671d9265f48848b21ff` |
| `ssdiag-0x8e00-0x8e1c0.txt` | `103449fc474a6fd50f5968b2aefe1d931ee3c324b8a70800b6acf8ac46dae9fc` |

载荷二进制不入库（资产纪律）；`PAYLOAD-MANIFEST.md` 记录 16/17 个 0.3.3 探针的
写集与 sha256 前缀，按 falcgen 0.3.3 命令本地再生并核对哈希。
