# Issue #682 — ASUS TUF A15 FA507NU · RTX 4050 Laptop（AD107 `10de:28e1`）：v2.2.1 三段式流程、全量原始日志与 8192² GEMM A/B（2027-01-02）

来源：[Issue #682](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/682)（报告者 `AlexPistolero`，2027-01-02T09:20:31Z 提交；0 条评论；原无 labels，归档时补 `documentation`, `report`, `ada`, `mobile`；正文英文；Gist 11 个文件已全部归档；归档 2027-01-02）。

## 结论先行

- **卡与平台**：ASUS TUF Gaming A15 **FA507NU**（Ryzen 7 7735HS，BIOS `FA507NU.318`），RTX 4050 Laptop GPU **`10de:28e1`**（AD107，SUBSYS `14C31043`，VBIOS `95.07.24.00.3f`，6 GB，192-bit），Windows 11 26H2 `26300.10251`，驱动 566.26（legacy RM，`EnableGpuFirmware` unset），Secure Boot OFF，HVCI ON，ReBAR 8192 MiB（size_idx 13），PCIe Gen4 x8；MUX 显式切到 **Ultimate / dGPU-direct**（`GPUMux=0`、`GPUEco=0`，通过 `\\.\ATKACPI` ioctl `0x0022240C`，重启后回读 `eco=0 mux=0`），混合/Optimus 模式未测试；仅 S0ix（固件不支持 S3/S4）。
- **工具与资产**：官方 **v2.2.1（stable）** 未修改（zip SHA-256 `581fb410…9584e`）；`BOOTX64.EFI.2.2.1` `3aa2b2c3…e976`、`BOOTX64.EFI.readonly.2.2.1` `f3d3c1d1…9573`、`v67-ad102-four-plm.bin` `44c36b2d…cb8`；ssdiag 0.9.16 `c1f74463…cb0e`。本机用 `make-usbroot.ps1 -NoMarkerPrompt -NoInstallPrompt` 生成 localhost `10de:28e1 -> ad102`，固件来自本地 DriverStore（badge 模式，`32.0.15.6626`）+ 钉版 `NVIDIA-kernel-module-source-610.43.03.tar.xz`；16 GB FAT32 U 盘，Restart → Esc 一次性启动，Stage 2 用 Space 确认。
- **三段式流程（全部通过）**：
  1. Stage 0 只读（readonly EFI，无 `tx.ini`，30 s 超时）：`SAMPLE FEAT sweep 0x823800–0x82382f+0x823b00: 13 ok / 0 badf / 0 all-ones / 0 read-errors`；`FEAT 0x823804=0xffffff8f`、`SS0=0x76017140`、`SS1=0x5`、`READOUT_1=0x00410080`；链回 Windows。
  2. Stage 1 agitate-only（TX EFI + `agitate_only=true`）：DisconnectController + 独占 claim + DMA/NATIVE-GOP 等全部执行，但 **ZERO BAR0 writes**；`HANDOFF-OUT` 与入口一致；链回 Windows。
  3. Stage 2 真 TX（`tx.ini` 仅 `chain_target`）：`loader.log`（639 行）确认 payload `fnv1a32=0xeee86a93`；`FWSEC: WPR2 verified`；`POST-BOOT: SEC2 MAILBOX0=0x67b00001`；SS0 `0x88888888` / SS1 `0x8`；原厂签名恢复、PCIe FLR、`POST-FLR: verified`、NATIVE-GOP、`POST-GOP` 全绿；`FINAL: transaction complete, all DMA released, bridge BME restored`、`HANDOFF-OUT` canary intact / D0、`CHAIN-BOUNDARY: StartImage enter`。
- **系统内验证（同 boot，`ssdiag-after-tx.utf8.txt`）**：`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0`；canary `0x0164c0de/0x0165cafe` intact；`VERDICT [ada]: UNLOCKED`。TPC 矩阵：**10/12 TPC = 20/24 SM**，`STATUS=[0x31,0x34,0x30]`、`OPT=[0,4,0]`、`DEFECTIVE=[0,4,0]`、`DISABLE_CP=[0,4,0]`、`RECONF=[1,0,0]`、`OVR=[0,0,0]`；GPC0 `[REC][ON][ON][ON]`，GPC1 `[ON][ON][DEF][ON]`，GPC2 `[ON][ON][ON][ON]`。即 **1 个 plain RECONF + 1 个 protected DEF**，OVR 上限 22 SM（未尝试 OVR；与 #369 / D#496 的 2 RECONF→24 SM 形态不同）。普通重启后 ssdiag `NOT_UNLOCKED`、canary cleared，符合易失模型。
- **跨 boot 性能 A/B（`bench_gemm.py`；PyTorch 2.11.0+cu128，N=8192，3 warmup + 5 timed，best of 5 CUDA events；80 W 上限；锁定侧 2 次普通启动，解锁侧 1 次 Stage 2 启动）**：

  | 精度 | 锁定态 TFLOPS | 解锁态 TFLOPS | 比值 |
  | --- | ---: | ---: | ---: |
  | FP16 (FP32acc) | 23.59 / 23.95 | 37.93 | **1.61×** |
  | BF16 (FP32acc) | 23.73 / 24.06 | 38.51 | **1.62×** |
  | TF32 | 11.83 / 11.75 | 20.20 | **1.71×** |
  | FP8 e4m3 | 47.38 / 47.48 | 80.08 | **1.69×** |
  | FP32 strict（对照） | 6.30 / 6.33（best 6.56） | 6.95 | 1.06–1.10× |

  FP32 对照小幅上移 +6–10%，报告未归因于解锁（tensor-path-only 预期）；解锁后功耗记录 88.6 W vs 锁定 72–76 W。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-682-body.md` | Issue 正文快照（归档副本额外将磁盘/分区 GUID、MBR-SIG 替换为 `<redacted>`） |
| `stage0-readonly-loader.log` / `stage1-agitate-loader.log` / `stage2-tx-loader.log` | 三段流程的完整 loader.log（267 / 479 / 640 行；归档副本脱敏磁盘/分区标识） |
| `ssdiag-baseline-ultimate.utf8.txt` / `ssdiag-after-tx.utf8.txt` / `ssdiag-locked-ab.utf8.txt` | 锁定基线、同 boot 解锁后、普通重启锁定侧三份 ssdiag 0.9.16 输出（归档副本脱敏 GUID/MBR-SIG） |
| `compat-profile.json` | `collect_compat.py` 输出（归档副本脱敏 GUID/MBR-SIG） |
| `bench_gemm.py` / `bench-locked.json` / `bench-locked2.json` / `bench-unlocked.json` | 基准脚本与 JSON 原始结果（仅存档，未执行脚本） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

原始 Gist：<https://gist.github.com/AlexPistolero/b91ee6a2a9a2890e552164123e0cf5a8>；本目录为 11 个文件的本地归档副本。

## 限制条件

- 单机、单次解锁 boot；A/B 为跨 boot（2 次锁定 + 1 次解锁），非同一 boot 交错；GEMM 微基准，未测应用、长稳、数值全矩阵校验或游戏。
- OVR 未尝试：本样本有 1 protected DEF，OVR 结构上限为 22 SM，不是 24；未强开 DEF。
- 混合/Optimus 模式、睡眠/休眠（S0ix 未测）、Secure Boot ON、更新驱动分支均未测试；dGPU-direct 形态不外推到所有 MUXless 机型。
- FP32 对照 +6–10% 的漂移未归因；单次短测；v2.2.1 为旧版稳定 release（非当前 rc8）。
- 归档副本对本地磁盘/分区 GUID 和 MBR-SIG 作了追加脱敏（原 Gist/正文保留原值）。

## 关联

- 同机/同 `28e1`：#369（rc5 双门 + ssdiag 0.9.12 OVR 20→24 SM）、D#496（v2.3.0-rc7 + OVR 20→24 SM，Keybench A/B）、#570（Lenovo LOQ 28e1，OVR 20→22 SM）；#567 / #555（28a1 Linux OVR）；#472 / #484（28a1 OVR-race 问题）；#1（28e1 早期 booter 0x89）。
- 文档：`docs/compatibility{,.en}.md` AD107 `28e1` 节、`docs/community-reports{,.en}.md`。
