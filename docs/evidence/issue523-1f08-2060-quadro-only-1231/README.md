# Issue #523 — RTX 2060（TU106 `10de:1f08`）+ MSI B360M：rc7 仅写 Quadro、FLR skipped，30 SM/1920 CUDA 不变（未配置 `tpc_unlock`）（2026-12-31）

来源：[Issue #523](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/523)（报告者 `Azerty02023`，2026-12-31T17:00:10Z 提交；labels `documentation`/`report`/`TU10X`/`desktop`；归档 2027-01-01，0 条评论）

## 结论先行

- **不是 TPC 解锁失败，而是未配置 `tpc_unlock`**：RTX 2060 6 GB（`10de:1f08`，SUBSYS `1F0810DE`，VBIOS `90.06.2e.40.a8`）在 i5-9600K / MSI B360M PRO-VDH（BIOS A.D0）/ Win11 25H2 `26200.9974` / NVIDIA 621.01（GSP enabled）/ 单卡 / UEFI USB chainload / SB off / CSM present / ReBAR off（`can_rebar=no`）上，用官方 **v2.3.0-rc7**（built 2026-12-30）+ `ssdiag 0.9.14` 跑默认流程。
- **EFI 读回**：TX 完成，写入 `QUADRO 0x409654=0x03900888`（was `0x80`）、`READOUT_0 0x409660: 0x2f3→0x3c0`、`SS0=0x88888888`、`SS1=0x8`、`FEAT_PLM` 开、FLR 按 Turing FEAT PLM note **skipped**、canary intact（`0x0164c0de/0x0165cafe`）、`HANDOFF-OUT tu10x:unlock=true`。
- **系统内**：正常进 Windows、无 Code 43/12、显示正常；GPU-Z / CUDA-Z 仍 **30 multiprocessors / 1920 CUDA**；`ssdiag` `STATUS_OPT_GPC active_mask=0x7 (3/3)`、每 slot `tpc=5`、对 `OPT_*_DISABLE` / `TPC_GPC*_DEFECTIVE` 报 `PRIV_VIOLATION (0xbadf5040)`、PCIe Gen2 x16；性能未验证。
- **判读**：`rc7` 默认只做 SS/Quadro，没有 `tpc_unlock = all-off` 就不会改 TPC 拓扑；本卡 30 SM 是预期的“仅张量+Quadro”结果。需要在 `tx.ini` 加 `tpc_unlock = all-off` 重跑，才能尝试回收 3 个健康 OFF；`PRIV_VIOLATION` 是只读门限读数，不代表 TPC 无法解锁。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Azerty02023` |
| Issue | [#523](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/523)（2026-12-31T17:00:10Z；labels `documentation`/`report`/`TU10X`/`desktop`；0 评论） |
| GPU | GeForce RTX 2060 6 GB，TU106 `10de:1f08`（SUBSYS `1F0810DE`，6144 MiB GDDR6，VBIOS `90.06.2e.40.a8`，DIY 水冷） |
| 平台/系统 | Intel i5-9600K / MSI B360M PRO-VDH（MS-7B24，BIOS A.D0）/ Win11 25H2 `26200.9974`；NVIDIA 621.01（`32.0.16.2101`，`EnableGpuFirmware=1`）；单 GPU（`01:00.0`），UEFI USB chainload → Windows Boot Manager，SB off、CSM present、ReBAR off（`can_rebar=no`） |
| 工具 | 官方 `v2.3.0-rc7`（built 2026-12-30），payload `v67-tu10x-four-plm.bin`（64,000 B，fnv `0xa3e49685`）；无 `tx.ini` 记录（从结果看未配置 `tpc_unlock`）；手动 Enter 确认；`ssdiag 0.9.14` |
| 结果 | EFI：QUADRO `0x03900888` / READOUT_0 `0x2f3→0x3c0`、SS0/SS1 写入、FLR skipped、canary intact；OS：30 SM / 1920 CUDA 不变，`STATUS_OPT_GPC=0x7`、tpc=5/slot、fuse/OPT 读 `PRIV_VIOLATION`，无性能数据 |

## 判读与限制

1. **主因是没有 `tpc_unlock` 配置**：报告者未列出 `tx.ini`；结果与“仅默认 SS/Quadro”完全一致。回复应给明确下一步：在 `tx.ini` 加 `tpc_unlock = all-off`（保留 GSP 模式）重跑，再在 Windows 用 `ssdiag 0.9.14` 看 18/18 TPC=36/36 SM（若 3 个 OFF 健康）；如仍有 `PRIV_VIOLATION` 只读行，按 ssdiag 版本/权限检查，不要据此断言硬件失败。
2. **无法分类 3 个缺口**：`ssdiag` 报 `OPT_*_DISABLE`/`TCP_GPC*_DEFECTIVE` 读 `0xbadf5040`，没有给出 3 个缺口的 OPT/DEF/CP 明细；不能确定是否全是健康 OFF，也不能给出预期回收上限（可能是 30→36，也可能有 DEF 保留）。
3. **平台细节**：CSM present 仍成功 UEFI chainload；PCIe 仅 Gen2 x16（可能是主板/转接/节能），与本问题无关但需注意；无 ReBAR（`can_rebar=no`）。
4. **无性能/附件**：没有解锁前后性能、长稳、S3/S4；`ssdiag.txt` 附件在 issue 中，本归档只保存正文快照。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-523-body.md`](issue-523-body.md) | Issue #523 正文快照（UTF-8，LF） | 4,597 | `ed39fdd2a4b109edb0e375c97face07fb84bbebd667e1a4d78741b8263c08d71` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/523>
