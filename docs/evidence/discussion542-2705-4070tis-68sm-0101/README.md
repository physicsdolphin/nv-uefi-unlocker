# Discussion #542 — MSI RTX 4070 Ti SUPER（AD103 `10de:2705`）+ rc7 + ssdiag 0.9.14：Secure Boot 常开（MOK）66→68 SM（2027-01-01）

来源：[Discussion #542](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/542)（报告者 `R-Josef`，2027-01-01T01:00:21Z 提交；General；归档 2027-01-01，0 条评论）

## 结论先行

- **成功报告（EFI + in-OS 读回 + 应用测速）**：MSI RTX 4070 Ti SUPER 16 GB（AD103 `10de:2705`，SUBSYS `1462:513E`，VBIOS `95.03.45.40.80`，BDF `2d:00.0`），MSI MPG X570 GAMING PLUS（BIOS A.R1）+ Ryzen 9 5950X，Windows 11 26H2 `26300.10251`，驱动 621.47 Legacy；Secure Boot ON、HVCI ON、VBS 运行中、**SDEV ACPI 表不存在**；ReBAR BAR1 16 GiB / BAR0 16 MiB。
- **Secure Boot 全程 ON 的安装方式**：内置 512 MB ESP 根目录 `\EFI\NVUNLOCK\`，Debian 微软签名 shim 作 `BOOTX64.EFI`，官方 Route B 脚本（`make-secureboot-cert.ps1 -Route B`，补 `.sbat` + 本机 MOK 证书）签名 loader 为 `grubx64.efi`，附 `mmx64.efi`/`MOK.der`；`mokutil --import` 导入 MOK，固件 db/PK/KEK 未改；新建 `NVUnlock` 启动项，chain_target 指向 Debian `shimx64.efi` → GRUB → Windows Boot Manager；未覆盖原 Debian/Windows 文件。
- **EFI 读回**：`SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01100080) READOUT_0 0x823814=0x00000300`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x0 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact`；Ada gates `XVE_PLM/RECONFIG_PLM=0xffffffff`；`ss0_unlock/ss1_unlock/plm_open=true`；链回 Debian shim 成功。
- **系统内 ssdiag 0.9.14**：`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact + SS live`；原厂 TPC **33/40 TPC = 66/80 SM**，切口为 2 fuse/OFF（GPC0.TPC0、GPC1.TPC0）、1 plain RECONF（GPC2.TPC0）、4 DEF（GPC3 整组 4 TPC，`OPT_GPC_DISABLE/DEFECTIVE=0x8`、`DEF=CP=0xF`）。
- **OVR 回收 GPC2.TPC0**：`ssdiag 0.9.14 --ovr-race --sync-wpr --select 2705`（Windows LEGACY 默认时序）Phase 1 arm OVR=1/STATUS→0 OK；T_gsp+90 ms drop OVR=0/STATUS→1 OK；WPR1 lock 后 +1 ms restore OVR=1/STATUS→0 OK；drop→lock margin **23.000 ms**；`RESULT=RACE-OK`、`device PnP after trigger: status=0x0180200a problem=0`、trigger exit 0。复查 **34/40 TPC = 68/80 SM**（GPC2 6 TPC/12 SM），`VERDICT UNLOCKED`、`CANARY intact`。CUDA `MULTIPROCESSOR_COUNT=68`，`%smid` 探针实际观察到 68 个不同 SM ID（0–67）。
- **测速**：自写 FP32 PTX 自校验内核 45.5 s 满载（272 blocks×256 threads），60 轮逐位与首轮一致 0 mismatch，最高 62.3 °C、功耗峰值 263 W（墙 285 W）、SM 中位 2775 MHz / 峰值 2805 MHz，无降频/TDR/WHEA/nvlddmkm。cuBLAS 13.0.2 8192³：FP16→FP32 161.3、BF16→FP32 166.3、TF32 85.7、FP32 SIMT 33.0 TFLOPS（**无同机锁定态 A/B**，报告者对照仓库同型号基线 ~90/~90/~45 TFLOPS）。Strata（Qwen4-35B-A3B UD-Q4_K_XL，context 262144）bench 数字因 seed/context/输出长度不同不能直接比较，仅参考。
- **限制**：单机单卡单 boot；无 S3/S4、无长稳、无游戏、无同机锁定态张量 A/B；开核易失，重启需从 `NVUnlock` 启动；OVR 生效期间不要用设备管理器普通禁用/启用或重装/升级驱动（会 Code 43，FAQ #416）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `R-Josef` |
| 讨论 | [D#542](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/542)（General；2027-01-01T01:00:21Z；0 评论） |
| GPU | MSI RTX 4070 Ti SUPER 16 GB，AD103 `10de:2705`（SUBSYS `1462:513E`，VBIOS `95.03.45.40.80`，BDF `2d:00.0`） |
| 平台/系统 | AMD Ryzen 9 5950X / MSI MPG X570 GAMING PLUS（MS-7C37，BIOS A.R1）；Windows 11 26H2 `26300.10251`；NVIDIA 621.47 Legacy（`EnableGpuFirmware` 未设置）；Secure Boot ON、HVCI ON、VBS 运行中、SDEV absent；ReBAR 16 GiB（BAR1 16 GiB，BAR0 16 MiB） |
| 工具 | `nv-uefi-unlocker v2.3.0-rc7`（release，ad102 family 布局，maker 用本机 621.47 GSP 生成资产）；`ssdiag 0.9.14`（SHA-256 `28173cce…7c0c`）；内置 ESP + Debian shim + Route B `.sbat`/MOK；`chain_target = \EFI\debian\shimx64.efi` |
| 结果 | EFI 四写/SS/Quadro/PLM/canary 全绿；in-OS UNLOCKED + canary intact；OVR GPC2.TPC0 33→34 TPC / 66→68 SM（RACE-OK，margin 23.000 ms）；CUDA 68 SM / `%smid` 0–67；FP32 PTX 60 轮 0 错；cuBLAS FP16 161.3/BF16 166.3/TF32 85.7/FP32 33.0 TFLOPS |

## 判读与限制

1. **无同机锁定态 A/B**：cuBLAS 只测了解锁态 8192³ 一次（161.3/166.3/85.7/33.0 TFLOPS），对照的是仓库同型号基线而非本机锁定态；不能把绝对值得益归因于 +2 SM（报告者也指出 +2 SM 通常仅 +1–2%）。Strata 应用 benchmark 的 seed/context/输出长度不一致，报告者已明确标注不可直接对比。
2. **单机单卡单 boot**：无 S3/S4、无长时间稳定性、无游戏；FP32 PTX 45.5 s/60 轮是本次会话内的短-中稳测试，不是长稳；无锁定态/其他驱动版本对照。
3. **安装形态非 USB 一次性**：使用内置 512 MB ESP + 新建 `NVUnlock` 固件启动项 + Debian 签名 shim + MOK 签名 loader（`.sbat`）；固件 db/PK/KEK 未改、原 Debian/Windows 文件未覆盖，但存在常驻启动项与 MOK 信任链，和项目默认 U 盘一次性形态不同。报告者记录了 GRUB 链 Windows 需 `search --no-floppy --file --set=root /EFI/Microsoft/Boot/bootmgfw.efi`（否则 0xc000000b），以及主板自动生成第二个 `\EFI\DEBIAN\GRUBX64.EFI` 启动项（Debian bug #1102182，与本工具无关）。
4. **切口与机制**：GPC0/1.TPC0 为 fuse/OFF（不 OVR），GPC3 整组 DEF，唯一 plain RECONF 在 GPC2.TPC0；OVR race 成功回收该 1 个 TPC 使 33→34 TPC / 66→68 SM，全程读回/`%smid` 一致。OVR 生效期间不得用设备管理器普通禁用/启用或重装/升级驱动（会 Code 43，FAQ #416）；解锁易失，重启后需重新走 `NVUnlock`。
5. **报告者提示**：该讨论感谢 FAQ 中双 ESP、Code 43 与 Secure Boot MOK 路线的说明；本记录可作为 `2705` 在 Secure Boot ON + MOK + 内置 ESP 形态下的完整闭环样本。原讨论 0 评论，正文完整归档。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-542-body.md`](discussion-542-body.md) | Discussion #542 正文快照（UTF-8，LF） | 5,925 | `63be28738b3e2f2eacea8c687c21b63f0ba81fb383135df51144b6fd104b38e6` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/542>
