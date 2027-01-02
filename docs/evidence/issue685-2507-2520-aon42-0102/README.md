# Issue #685 — 双 GA106（RTX 3050 8 GB eGPU `2507` + RTX 3060 Laptop `2520`）：v2.3.0-rc8 42 写 `aon-all` 金标实机验证（2027-01-02）

来源：[Issue #685](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/685)（报告者 `watkarullezzz`，2027-01-02T09:37:33Z 提交；1 条评论 2027-01-02T09:54:50Z 附脱敏 loader.log；原无 labels，归档时补 `documentation`, `report`, `ampere`, `desktop`, `mobile`；正文英文；归档 2027-01-02）。

## 结论先行

- **首个 GA106 的 42 写 `aon-all` 金标实机验证**：在两张 **GA106**（`PMC_BOOT_0=0xb76000a1`）上同时执行 `v2.3.0-rc8` 可选 `ga102` 42 写金标 `v67-ga102-aon42.bin`（SHA-256 `136f4a1d…e61ae`，`fnv1a32=0xeac06958`），双卡冷启动后均完成完整事务；这是该金标在 GA102（#660）之后首次落到 GA106，也是首次同机双 GA106（eGPU + 移动 dGPU）验证。
- **主机与双卡**：ASUS TUF Gaming A15 `FA506QM`（Ryzen 7 5800H，BIOS `FA506QM.314`，32 GiB，MUXless 混合输出）；GPU 1（eGPU，PCIe Gen3 x4，BDF `04:00.0`）：Gigabyte GeForce RTX 3050 8 GB（GA106 `10de:2507`，SUBSYS `1458:40AA`，VBIOS `94.06.37.40.40`，130 W / 164 W，ReBAR 8192 MiB）——归 `desktop`（eGPU 按桌面类）；GPU 2（内置，PCIe Gen3 x8，BDF `01:00.0`）：ASUS GeForce RTX 3060 Laptop 6 GB（GA106 `10de:2520`，SUBSYS `1043:16A2`，VBIOS `94.06.17.00.5f`，80 W / 95 W，ReBAR 8192 MiB）。Windows 11 Pro 26H2 `26300.10253` + NVIDIA 621.47（LEGACY），对两卡应用 `disable-rtd3.ps1`（`EnableRuntimePowerManagement=0`），Secure Boot OFF，BitLocker ON。
- **构建/配置**：官方 `v2.3.0-rc8`，`make-usbroot.ps1 -Family localhost -Ga102Payload aon-all -NoMarkerPrompt -InstallTo D:\`；无 `tx.ini`（默认 Tensor SS + Quadro ON，未启用 `ecc`/`sriov`/`msix` 臂）。
- **EFI 结果（评论附件 `loader-aon42-clean.log`，964 行，报告者仅脱敏 ESP 分区 GUID 与 USB MBR 签名）**：双目标 2 attempted / 0 skipped；两次均 `payload fnv1a32=0xeac06958 matches the pinned image`；`BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff`（2507 ~18.45 ms，2520 ~27.8 ms）；`POST-FLR: verified (selectors survive AON)`、`QUADRO 0x03900888` / `READOUT_0 0x300`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0 CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete`；`HANDOFF-OUT ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；链回 Windows。
- **系统内读回（ssdiag 0.9.16；报告表）**：两卡均为 `VERDICT [ampere]: UNLOCKED` + canary intact；与默认 1 写相比，**13 个额外 PLM 门**在 FLR + 621.47 驱动初始化后保持 OPEN：`XVE_B_PLM 0x88ab4`、`XVE_D0_PLM 0x88fe8`、`XVE_D4_PLM 0x88fec`、`XVE_D8_PLM 0x88ff0`、`AD1X_XVE_PLM 0x88ff4`、`XVE_C_PLM 0x88ff8`、`XP3G_PLM0 0x8e1b0`、`XP3G_PLM4 0x8e1b4`、`XP3G_PLM8 0x8e1b8`、`XP3G_PLMC 0x8e1bc`、`PTRIM_GPC_PLM 0x136ff0`、`FEAT_0_PLM 0x823800`、`FEAT_PLM 0x823804`（均为 `0xffffffff`），另 `0x823b00` 由 `0x00004b8f` → `0x00004bff`（`[7:4] 8→f`，非全 1）。`SEC_MON 0x825800=0`；`PMGR_I2C_PLM[2] 0xd7a8=0x8014ffcf` 不变；FUSE OPTB 不变；`DSOV=1`、`SECURE_FUSE_RESENSE_DISABLE=1`。
- **性能（4096³ cuBLAS GEMM，80 iters median；仅解锁态 sanity，stock 基线为报告给出的对照值）**：

  | GPU | FP16 (FP32acc) | BF16 (FP32acc) | TF32 | FP32 对照 | FP16 (FP16acc) |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | RTX 3050 8 GB (`2507`) | 34.77 TFLOPS | 37.69 | 18.71 | 6.32 | 36.33 |
  | RTX 3060 Laptop (`2520`) | 39.98 TFLOPS | 45.15 | 22.22 | 6.75 | 42.49 |

  报告给出 stock baseline：`2507` FP16 19.27 / BF16 19.15 / TF32 9.62；`2520` FP16 27.12 / BF16 26.63 / TF32 13.28 TFLOPS；所有运行 `C[0]=1.0000` 正确性核对通过，无 instability/TDR。
- **评论追加稳定性**：Ollama `llamacpp` CUDA 12，100% GPU 分层到 `2520`+`2507`，`num_ctx=4096`、约 2,400-token prompt、temperature 0、各 2 runs：`qwen2.5vl:7b`（5.5 GB；4.8 GB on 2520 + 3.0 GB on 2507）prefill 2400–2681 tok/s（~0.90 s/2405 tok）、decode 44.7 tok/s；`qwen3:14b`（9.6 GB；4.85 GB + 5.63 GB）prefill 1191–1306 tok/s（~1.84 s/2402 tok）、decode 23.3 tok/s；0 errors/TDR，两卡保持 `UNLOCKED`/canary intact。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-685-body.md` | Issue 正文快照（含读回表与 benchmark 表） |
| `comments.md` | 报告者追加评论（附 loader.log 链接及 LLM 稳定性数据） |
| `loader-aon42-clean.log` | 评论附件的双卡 EFI loader.log（964 行；报告者脱敏 ESP 分区 GUID 与 USB MBR 签名） |
| `ssdiag-0916-fuserows-2507-sanitized.log` | 同次解锁态 `ssdiag 0.9.16 --fuserows --fuse-window` 脱敏读回（`10de:2507`；脱敏 PDI/批次/晶圆/UID/常规与尾行，保留硬行 `0x018/0x019`、完整 FF 池 `0x0ef..0x21d` 与活体 `0x82xxxx` 影子窗口） |
| `ssdiag-0916-fuserows-2520-sanitized.log` | 同次解锁态 `ssdiag 0.9.16 --fuserows --fuse-window` 脱敏读回（`10de:2520`；同上脱敏规则） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 初始报告正文为读回表汇总，现已补入同次会话的双卡脱敏 `ssdiag 0.9.16 --fuserows --fuse-window` 原始输出（脱敏主机 GUID 与逐卡 PDI/批次/晶圆/UID/尾行）；无 PROM hash；`0x823b00` 只到 `0x00004bff`，未声称 `0x8e1dc` 等其他门。
- stock 基线数值的测量条件/时间未详述，非同次交替 A/B；性能为解锁态 sanity + 报告提供的 stock 对照。
- 单机双卡、单次 eGPU/内置组合；无 S3/S4、休眠、长稳、游戏/渲染或应用级正确性；BitLocker 开启、MUXless；未启用 `ecc`/`msix`/`sriov`。
- eGPU 为 PCIe Gen3 x4，不代表桌面直连性能；移动 3060 为 80 W 档；结果不外推到其他 GA106 SKU/平台。
- 42 写金标原为 GA102 资产家族可选文件；本报告是首次 GA106 实机，但 GA106 专属 pin/发布语义仍以项目发布说明为准。

## 关联

- 42 写 `aon-all` 金标前一实机点：#660（GA102 RTX 3070 Ti `2207`，含 `ecc=sram`/`msix=true`）。
- 文档：`docs/compatibility{,.en}.md` GA106 节、`docs/community-reports{,.en}.md`。
