# GA102 ES `2205`（3080 Ti 20GB）在 QEMU/OVMF + VFIO 整卡直通 VM 中的首个实机点

2026-11-29，单机单卡，**客户机 Windows 11 25H2（26200.7462）+ 官方 v2.1.11（`-Family ga102`）**。
目标卡是矩阵里列为取消 SKU 的 `10de:2205`（ES：3080 Ti 20GB，SUBSYS `151E10DE`，
VBIOS `94.02.5a.00.02`，BDF `01:00.0`，驱动 580.97 / `EnableGpuFirmware` 未设 = legacy）。

EFI 侧全链通过、系统内 `ssdiag` 判 `UNLOCKED`，并**熬过 4 次虚拟机停止/启动 + 客户机重启**
（每次 loader 报 `EALREADY`）。本报告**没有性能 A/B**（见「局限」），按「读回是唯一成功判据」收录。

## 结果

- 只读盘点：`ssdiag --inventory` 判 `ga102 (Ampere) - IN-SCOPE`，末尾 `ADVISORY: none of the known
  pre-flight cautions apply`，HVCI runtime clear、漏洞驱动阻止列表 ON 但未拦 `pmxdrv`。
- 事务：首次 `TX: BEGIN` 完整走完，随后每次冷启动/VM 重启均为
  `claim: EALREADY (FEAT PLM open at 0x00823804) - already unlocked, skip`。
- 交棒：`CHAIN-PRE: LoadImage '\EFI\Microsoft\Boot\bootmgfw.efi'` →
  `CHAIN-BOOT: firmware resolve: [1] Boot0004 short-form HD identity match ... chaining its choice`
  → Windows 正常引导（**未出现 Code 12 / 0xc000009a**）。
- 系统内读回（同引导，驱动已加载）：

```
GFW_PLM                = 0x00008b8f        (厂态，本卡族不读)
MMU_PLM                = 0x0045cb8f
  0x823xxx amp/ada/gb  PLM       = 0xffffffff (OPEN)
  0x823xxx amp/ada/gb  SS0       = 0x88888888
  0x823xxx amp/ada/gb  SS1       = 0x00000008
  0x823xxx amp/ada/gb  READOUT_1 = 0x00000000 [full speed]
CANARY_A/B (loader-written)  = 0x00000000/0x00000000 -> cleared
VERDICT [ampere]: UNLOCKED (override values live)
CANARY: cleared + SS live - a reset happened but the AON island survived it (FLR/SBR class, not a rail-off)
```

loader 侧对应行（`loader.log`）：

```
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff
             wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=cleared pmcsr=0x0008 dstate=D0
             | ga/ada: ss0_unlock=true ss1_unlock=true plm_open=true
```

## 环境

| 项目 | 内容 |
| --- | --- |
| 宿主 | Linux 6.18.60-lts，QEMU 11.1.3，OVMF `OVMF_CODE.4m.fd`（**非 secboot 版**）+ 独立 varstore |
| 直通形态 | `iommufd` + 两个 `vfio-pci`（GPU `04:00.0` + 音频 `04:00.1`），`pcie-root-port` 挂载；**整卡直通（PF），不是 vGPU/VF 窗** |
| 客户机 | `q35,accel=kvm`，16 vCPU（8c×2t），32 GiB，系统盘 `virtio-blk-pci`，`-vga std` |
| 客户机系统 | Windows 11 Pro for Workstations 25H2 26200.7462，VBS/HVCI 关，Secure Boot 不适用 |
| 工具/资产 | v2.1.11 发布包（`SHA256SUMS.txt` 逐文件校验通过）；资产由**宿主侧跨机生成**：`make-usbroot.sh --family ga102 --skip-gsp-check --utils-source arch` |
| 载具 | **512 MiB raw 镜像**：MBR + 一个 EFI System 分区 + FAT32，挂成 `bootindex=0` 的 `virtio-blk-pci`；loader 链回系统盘的 `\EFI\Microsoft\Boot\bootmgfw.efi` |
| 确认方式 | 无物理键盘 → QMP `input-send-event` 发 `spc`（见下「坑 2」） |

## VM 专属的三条坑（本次唯一新增的运维知识）

### 坑 1：绝不在引导过程中 kill QEMU —— WinRE 里**结构性地**修不了

本机在调试参数时曾对引导中的 QEMU 发过 `SIGKILL`，结果客户机下次启动直接进 WinRE，
`启动修复` 报「无法修复你的电脑」。原因不是系统坏了：

- WinRE 的 WinPE 镜像里**没有 virtio-blk 驱动**，`diskpart → list vol` **只枚举到一个 CD-ROM**；
- 于是 `自动修复` / `chkdsk /f` / `bootrec` / `bcdboot` **全部必然失败**（它们摸不到系统盘）。

**正确恢复动作**：摘掉解锁盘、用原配置正常启动即可——本机实测 **24–26 秒**进入 Windows，磁盘完好。
若将来确实需要在 WinRE 里修引导，必须**临时把系统盘以 IDE/SATA 形态挂载**（WinPE 自带 AHCI 驱动），
修完再换回 `virtio-blk`。

### 坑 2：确认闸门在无键盘 VM 里要用 QMP

本机 QEMU 以 `-nodefaults` + `usb-tablet` 组合启动时**没有键盘设备**，
QMP `sendkey` 直接回 `CommandNotFound`（`query-commands` 里也没有该命令）。可行的两种做法：

- 加 `-device usb-kbd`，然后 `input-send-event` 发 qcode：
  `{"execute":"input-send-event","arguments":{"events":[{"type":"key","data":{"down":true,"key":{"type":"qcode","data":"spc"}}},{"type":"key","data":{"down":false,"key":{"type":"qcode","data":"spc"}}}]}}`；
  连按多次是安全的（首个即放行，多余的在事务期被忽略）。
- 或者按 FAQ 的武装模式（armed marker）走 5 秒倒计时，完全不需要键盘。

另注：`screendump` 在 `-display gtk` 下可直接取到 OVMF/loader 的文本控制台，
不必等客户机起来才能确认闸门状态。

### 坑 3：D3 硬化要在启动 QEMU **之前**做

解锁是易失覆盖，D3cold 会抹掉它。本机在起 VM 前固定执行：

```bash
echo 1 | sudo tee /sys/module/vfio_pci/parameters/disable_idle_d3
for d in 0000:04:00.0 0000:04:00.1; do
  echo 0 | sudo tee /sys/bus/pci/devices/$d/d3cold_allowed
  echo on | sudo tee /sys/bus/pci/devices/$d/power/control
done
```

宿主侧的 `NVreg_DynamicPowerManagement` 对这张卡不适用（它自始至终绑在 `vfio-pci` 上）。

## 与既有记录的关系

- **`2205` 是矩阵里的取消 SKU（ES：3080 Ti 20GB）**，此前只有上游硅层级证据；本报告是它的首个实机点。
- 与 [#109](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/109)（GA102 **20 GB 魔改**卡在 Z390P 被
  GSP devinit 把 SS0/SS1 打回厂值）对照：本机同样 20 GB 形态，但 `nvidia-smi` 报
  `GSP Firmware Version: N/A`、`EnableGpuFirmware` 未设（legacy 模式），**未见 devinit 回锁**——
  与「30 系无需 Turing 的 GSP 注册表前置；开了也无害」的既有口径同向（[#224](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/224)）。
- 与 [#135](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/135)（Proxmox VE 9 / OVMF VFIO 的 `2216`）
  同为**整卡直通**形态；本次另一个差别是载具为 **VM 里的 raw 磁盘镜像**而非物理 U 盘。

## 局限（如实）

- **没有性能 A/B**：客户机内没有 Python/torch，本次只交 EFI 与系统内读回，不声称任何倍数。
- 单环境单卡、单次会话；显示输出走的是虚拟显示器（VDD）/`stdvga`，不是物理 DP——这只影响
  渲染路径，不影响事务与读回判定。
- 未做长时间满载拷机，未测 S3/S5，未测宿主冷断电后的重放（`EALREADY` 仅覆盖 VM 停止/启动与客户机重启）。

## 复现要点

1. 宿主侧：`make-usbroot.sh --family ga102 --skip-gsp-check --utils-source arch`（跨机生成时必须显式给家族）；
2. 把 `usbroot/` 内容放进一张 FAT32 分区（本机用 512 MiB raw 镜像，MBR + EFI 分区），
   根目录保留 `v67-ga102-four-plm.bin` 等 7 个资产与 `EFI/BOOT/BOOTX64.EFI`；
3. 该镜像以 `bootindex=0` 挂在系统盘之前，`-vga std` 下在 GTK 窗口看文本界面；
4. 有键盘设备就按空格/回车，没有就用 QMP `input-send-event` 发 `spc`；
5. 客户机起来后跑 `ssdiag` 读回，判 `VERDICT [ampere]: UNLOCKED`；
6. 后续冷启动重复第 3–4 步（loader 会报 `EALREADY`），并保持 D3 硬化。
