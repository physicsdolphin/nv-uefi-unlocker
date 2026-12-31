# Issue #503: [Report] Colorful RTX 4080 (2704): --ovr-race RACE-OK → 80/80 SM（trigger 子进程 enable 被拒，外部手工 enable 通过）

- Author: @MedicineKing
- Created: 2026-12-31T11:53:11Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/503
- State: OPEN
- Labels: —
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

- Loader: v2.3.0-rc7 官方 release zip（sha256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`），默认 ad102 六写 payload `v67-ad102-four-plm.bin`（fnv1a32 `0x88990799`）；`make-usbroot.ps1` 自动识别（ad102）生成 usbroot
- 安装：USB-free — 自建 1GB FAT32 分区 `V:`（NVBOOT，从 N: 缩 1GB）+ `bcdedit /copy {bootmgr}` 造项 → `bcdedit /set {fwbootmgr} displayorder {new} /addfirst`（固件 BootOrder 第一位，Boot0001）
- ssdiag: 0.9.14（官方）＋ 0.9.5（rc5 资产）——两者同结果
- OS 环境补充：曾因 ACE-BOOT（AntiCheatExpert 的 System-start 内核驱动）拦 ssdiag 的内核驱动（StartService win32 31），`sc stop ACE-BOOT` + `start= disabled` 后 ssdiag 才通（供参考，与本 bug 无关）

### 受影响组件 / Affected component

Windows `ssdiag --ovr-race` 的 trigger 环节（0.9.14 / 0.9.5）

### 实际表现与预期行为 / Actual and expected behavior

- GPU：Colorful (七彩虹) GeForce RTX 4080 16GB，AD103 `10de:2704`，SUBSYS `1500 7377`（GPU-Z: `10DE 2704 - 7377 1500`，Subvendor Colorful），BDF `01:00.0`，VBIOS `95.03.1e.00.84`，`PMC_BOOT_0=0x193000a1`
- 出厂 38/40 TPC = 76/80 SM；ssdiag 扫描：2 × plain RECONF（`GPC0.TPC0`、`GPC1.TPC0`），0 DEF，0 fuse/OFF（与 D#358 同款 2704 相同）
- rc7 loader 事务全绿（SS0=0x88888888 SS1=0x8、QUADRO=0x03900888、FLR 后 selectors 存活、canary intact）；进 Windows 后 ssdiag：`VERDICT [ada]: UNLOCKED`、`RECONFIG_PLM (0x008200d8)=0xffffffff (OPEN)`、canary intact
- **Bug**：`ssdiag --ovr-race --sync-wpr --select 2704` 跑不通：
  1) 卡 live 时 auto-disable 用 `pnputil /disable-device` → 本机被拒（Access is denied）→ REFUSED（零写入）
  2) 本机 `pnputil /disable-device` 和 `/enable-device` 在管理员 cmd、SYSTEM（schtasks）下都被拒（提示「设备实例仅限硬件使用」/ Access denied）；而 **PowerShell 的 `Disable-PnpDevice`/`Enable-PnpDevice` 在 OVR=0 时正常**
  3) 绕过 auto-disable：PowerShell `Disable-PnpDevice`（device problem=22）→ ssdiag 直接进 Phase 1（arm OVR=1，GPC0/GPC1 读回 OK）→ `--trigger-cmd` 指向 PowerShell `Enable-PnpDevice` 的包装批处理 → 触发进程 ~1.4 s 后报 **Access denied（CimException 0x80041001）**，**WPR 时间线完全不动**（sync 恒 `0x08000000`，从未见 `0x08000800`），15 s 超时 FAIL（0.9.14 的 trigger exit 输出/退出时间如 #484 所述有误导）
  - 与 #484 的症状一致（OVR=1 arm OK but enable never reaches T_gsp）
- **关键：能过的做法（experiment B）**：`--trigger-cmd` 指向 `sleep15.cmd`（只 `ping -n 16 127.0.0.1 >nul` 睡 15 s）；ssdiag 起跑后 **3 秒，从另一个提升权限的 PowerShell 手工 `Enable-PnpDevice -InstanceId '<inst>' -Confirm:$false`** → 成功：
  ```
  [+5056.679ms] PnP state: status=0x01802000 problem=0 -> status=0x0180200a problem=0
  [+5500.594ms] WPR sync reg(0x1fa818) 0x08000000 -> 0x08000800
  [+5500.594ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
  [+5590.600ms] PHASE 2 drop (T_gsp+90.006ms): GPC0 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK   (GPC1 same)
  [+5607.094ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 16.500ms)
  [+5608.099ms] PHASE 3 restore (WPR1-lock+1.005ms): GPC0/GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
  final: GPC0 OVR=0x00000001 STATUS=0x00000000 OK; GPC1 OVR=0x00000001 STATUS=0x00000000 OK; PnP problem=0
  ovr-race: RESULT=RACE-OK
  ```
- **后态验证（均为独立验证）**：
  - torch `multi_processor_count = 80`；`nvidia-smi` 正常（P0）
  - ssdiag：`[PASS] TPC scan: active=40/40 TPC = 80/80 SM (AD103)`、`OVR=[0x1,0x1,…]`、`VERDICT [ada]: UNLOCKED`、canary intact
  - 自写 `%smid` kernel（nvcc 12.8，sm_89，1280 blocks × 256 threads，每 block 读 `%smid` + 确定性 LCG 校验和）：**distinct SM ids = 80（0–79 全到）**、**checksum mismatches 0/1280**；连跑 5 回同；40 s GEMM 循环 6554 iters 与参考 0 diff；53.3°C / 280 W / 2790 MHz
  - FP16 8192³ (FP32 acc)：171.7 TFLOPS（解锁前 160.9）；BF16：190.2 TFLOPS（前 173.4）
- 结论：**不是时序问题**。是 ssdiag 拉起的 trigger 子进程在 OVR=1 窗口里 enable 失败（Access denied；context/权限因素），**外部提升 shell 的 Enable 在 OVR=1 窗口内完全正常**（WPR 0x08000000→0x08000800→0x08000880 全出现）。

### 运行环境 / Environment

- CPU: i9-14900K；主板 ASUS ROG STRIX B760-G GAMING WIFI D4（BIOS 1825）；RAM 64GB DDR4-3200
- Win10 22H2 19045.7807；NVIDIA 621.47（32.0.16.2147）LEGACY（EnableGpuFirmware unset）
- Secure Boot OFF；HVCI clear；VBS running（未查其影响）；ReBAR 16384 MiB `live_idx=14`；单 GPU 直连显示器

### 复现步骤 / Reproduction steps

1. rc7 loader 走内置 V: NVBOOT 分区（loader 后 `RECONFIG_PLM` OPEN，2 处 plain RECONF）
2. 提升 PowerShell：`Disable-PnpDevice -InstanceId 'PCI\VEN_10DE&DEV_2704&SUBSYS_15007377&REV_A1\4&256a0aa8&0&0008' -Confirm:$false`
3. `ssdiag.exe --ovr-race --sync-wpr --select 2704 --sync-timeout-ms 30000 --trigger-cmd E:\twoc\tasks\_nv_unlocker\sleep15.cmd`（`sleep15.cmd` = 仅 `ping -n 16 127.0.0.1 >nul`）
4. 约 3 秒后，另一个提升 PowerShell：`Enable-PnpDevice -InstanceId '<同一 instance>' -Confirm:$false`
5. 等 ssdiag 退出 → 应看到 `RESULT=RACE-OK`；torch 查 SM=80

### 原始日志与证据 / Raw logs and evidence

（关键行已内联上面；完整 race log / smcheck 输出可补）

相关：#484 同症状讨论（本 case 的回复也贴在 #484：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/484#issuecomment-8253150696）

### 系统内诊断 / In-OS diagnostics

- ssdiag inventory：GEFORCE RTX 4080 `10de:2704` SUBSYS `1500 7377`（GPU-Z: `10DE 2704 - 7377 1500`，Subvendor Colorful） BDF `01:00.0`；driver 621.47；VBIOS `95.03.1e.00.84`；Secure Boot OFF；HVCI clear
- 前态：38/40 TPC（2 RECONF：GPC0.TPC0/GPC1.TPC0），0 DEF
- 后态：40/40 TPC = 80/80 SM，OVR=[1,1]，VERDICT UNLOCKED，canary intact
- `%smid` kernel：80 distinct ids（0..79）；checksum 0/1280 bad
- GPU-Z 2.72.0 截图：Shaders **10240 Unified** / ROPs-TMUs **112 / 320**（stock 4080 = 9728/304）、BIOS 95.03.1E.00.84（UEFI）、ReBAR Enabled、Driver 621.47 WHQL（**贴图随 issue 附上**）

### 已尝试措施与相关记录 / Attempts and related reports

- 默认 trigger（`pnputil /enable-device`）：本机被拒（Access is denied / 设备实例仅限硬件使用），管理员和 SYSTEM 都拒 → 可能是本机环境问题
- `--trigger-cmd` → PowerShell Enable-PnpDevice（ssdiag 子进程内）：OVR=1 时 Access denied（0x80041001），WPR 不动
- ssdiag 0.9.5：同
- **sleep15.cmd + 外部手工 Enable-PnpDevice：RACE-OK，76→80 SM**
- 相关：#484（同症状）、#472、#426、D#358（同款 2704 → 80 SM 的场记录）
- 建议：trigger 输出/真实退出时间/exit code 判定值得完善（#484 也提到）；另外可把「sleep trigger + 外部手工 enable」记为 in-OS race 的一个官方 workaround 步骤

<img width="580" height="826" alt="4aa3e56d992a5c5c4c1804ec833048fd" src="https://github.com/user-attachments/assets/7a400a90-b6fd-474a-8a70-515b8ff913ce" />
