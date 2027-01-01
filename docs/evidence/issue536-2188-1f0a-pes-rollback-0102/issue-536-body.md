### 工具版本 / Tool version

v2.3.0-rc7 (built Wed 2026-12-30 17:47:17 +08:00), release build, no local changes

### 问题组件 / Affected component

EFI 执行 / EFI execution

### 实际与预期行为 / Actual and expected behavior

实际 / Actual:
gpc_unlock wakes GPC1 and the TPC-EDIT stage verifies cleanly (active TPC 7->9, SM 14->18; GPC1's PES-status register reads 0x4, matching GPC0 and GPC2's untouched healthy value). The subsequent post-FLR topology check then reports "GPC-TPO MISMATCH reason=pes-status" even though every other field it prints (STAT_GPC, GR_TOPO_GPC, RING_ENUM_GPC, expected_gpcs) is already equal to the expected value. The fail-closed rollback that follows then itself fails to write ("PLM gates may be closed"), and the loader hands off to Windows anyway with the transaction marked failed. Windows then shows Code 12 ("cannot find enough free resources") on the GPU and the display is capped at 800x600. This happens on every gpc_unlock run regardless of which TPC(s) are selected in tpc_unlock (tested: TPC3 alone, and TPC2+TPC3 together).

预期 / Expected:
Since GR_TOPO_GPC, RING_ENUM_GPC and STAT_GPC already match expected_gpcs at the point of the pes-status check, the transaction should be accepted (or the pes-status check should re-derive its expected value correctly) and Windows should boot with the unlocked topology and a working display.

### 运行环境 / Environment

GPU model, PCI ID, VRAM, mods: GeForce GTX 1650 (Gigabyte), TU116 (die_id=0x168, PMC_BOOT_0=0x168000a1), PCI ID 10de:2188, 4 GB GDDR6, no hardware mods

VBIOS: 90.16.50.00.8F

CPU, board or system model, BIOS: American Megatrends International, LLC. 5.17, 9/13/2024

OS, driver version: Windows 25H2 (OS Build 26300.7674), NVIDIA driver version: 617.42

Display connections, hybrid graphics, multiple GPUs or eGPU: single GPU, N/A

Boot entry method, Secure Boot, CSM, ReBAR: CSM present (EFI_LEGACY_BIOS_PROTOCOL installed, per loader.log PREFLIGHT line); ReBAR capability present (cap @0x0bb0, 3 resizable BARs); Secure Boot Off

### 复现步骤 / Reproduction steps

Stock: 7/12 TPC active (14 SM). GPC0: TPC0 [OFF]. GPC1: TPC0/TPC1 [DEF], TPC2/TPC3 [OFF] (whole GPC disabled). GPC2: all 4 [ON].

1. tx.ini: tpc_unlock = all-off (no gpc_unlock). Result: GPC0.TPC0 unlocked, boots fine. No issue.
2. tx.ini: gpc_unlock = all-off + tpc_unlock = all-off. GPC1 wakes, all healthy OFF TPCs clear. Driver/resolution issue (Code 12, 800x600 cap).
3. tx.ini: gpc_unlock = GPC1, tpc_unlock = GPC0.TPC0,GPC1.TPC3 (TPC3 alone). TPC-EDIT stage OK (unlock=[0x1,0x8,...]). Post-FLR: GPC-TPO MISMATCH reason=pes-status. Rollback fails (writes=6 failures=5). Code 12.
4. tx.ini: gpc_unlock = all-off, tpc_unlock = GPC1.TPC2,GPC1.TPC3 (both TPCs of the healthy PES together). TPC-EDIT stage OK (unlock=[0x0,0xc,...], STATUS1 0x7->0x4). Post-FLR: same GPC-TPO MISMATCH reason=pes-status. Rollback fails (writes=5 failures=4). Code 12 persists, even though in-OS ssdiag afterward confirms the fuse-shadow state is actually the correct 9/12 UNLOCKED state.

最后完成的阶段 / Last completed phase: post-FLR topology verification (fails at the pes-status check; chainload to Windows still proceeds)

恢复后状态 / State after recovery: full cold power-off + boot without the USB stick restores stock 7/12 and a normal display, as expected.

### 原始日志与证据 / Raw logs and evidence

Two full loader.log files attached (run 3 and run 4).
[loader3.log](https://github.com/user-attachments/files/37066051/loader3.log)
[loader4.log](https://github.com/user-attachments/files/37066072/loader4.log)

Key lines, identical in both runs apart from the exact unlock mask:

Run 3 (GPC1.TPC3 alone):
TPC-EDIT: GPC-UNLOCK requested=[false,true,false,false,false,false,false] all_off=false resolved=[false,true,false,false,false,false,false]
TPC-EDIT: GPC-LEVEL DISABLE before=0x2 after=0x0 ...
TPC-EDIT: PES OPT before=0x18 after=0x0 CP before=0x8 after=0x0 STATUS0..6=[0x4,0x7,0x4,0x0,0x0,0x0,0x0]->[0x4,0x4,0x4,0x0,0x0,0x0,0x0] touched=true
TPC-EDIT: STATUS before=[0x31,0x3f,0x30,0x0,0x0,0x0,0x0] after=[0x30,0x37,0x30,0x0,0x0,0x0,0x0] active_tpcs=7->9 active_sms=14->18 STAT_GPC before=0x3a after=0x38
TPC-EDIT: RESULT OK - active TPC 7 -> 9, SM 14 -> 18
POST-FLR-TU11X: GPC-TPO MISMATCH reason=pes-status (STAT_GPC=0x38 GR_TOPO_GPC=3 RING_ENUM_GPC=3 expected_gpcs=3); GR_GPC_UNIT NOT read (PRI ring stall guard)
TU11X-GEN3: FAIL-CLOSED ROLLBACK begin pre_edit_active_gpcs=2
TU11X-GEN3: ROLLBACK shadow restore writes=6 failures=5 ok=false (PLM gates may be closed)
TX: transaction failed: ETpcEdit - NOT retrying this session

Run 4 (GPC1.TPC2+TPC3 together):
TPC-EDIT: GPC-UNLOCK requested=[false,false,false,false,false,false,false] all_off=true resolved=[false,true,false,false,false,false,false]
TPC-EDIT: PES OPT before=0x18 after=0x0 CP before=0x8 after=0x0 STATUS0..6=[0x4,0x7,0x4,0x0,0x0,0x0,0x0]->[0x4,0x4,0x4,0x0,0x0,0x0,0x0] touched=true
TPC-EDIT: RESULT OK - active TPC 7 -> 9, SM 14 -> 18
POST-FLR: TU11X-GEN3 SHADOWS ... gates=[0xffffffff,0xffffff8f,0xffffffff,0xffffffff] open=false
POST-FLR-TU11X: GPC-TPO MISMATCH reason=pes-status (STAT_GPC=0x38 GR_TOPO_GPC=3 RING_ENUM_GPC=3 expected_gpcs=3); GR_GPC_UNIT NOT read (PRI ring stall guard)
TU11X-GEN3: ROLLBACK shadow restore writes=5 failures=4 ok=false (PLM gates may be closed)
TX: transaction failed: ETpcEdit - NOT retrying this session



### 系统侧诊断 / In-OS diagnostics

ssdiag output after run 4 (Code 12 was present in Device Manager at the same time):

TPC die: TU116 (PMC_BOOT_0=0x168000a1 die=0x168; 3 GPC x 4 TPC x 2 SM = 12 TPC / 24 SM full die)
[PASS] TPC reverse shadow: active_tpcs=9 active_sms=18 (EN_SW_OVERRIDE=0x00000001; TU116 full-die baseline 24 SM)
  GPC      STATUS      OPT         CTRL        DEFECTIVE    DISABLE_CP
  GPC0     0x00000031  0x00000001  0x00000000  0x00000000   0x00000000
  GPC1     0x00000037  0x00000003  0x00000000  0x00000000   0x00000003
  GPC2     0x00000030  0x00000000  0x00000000  0x00000000   0x00000000
  STAT_GPC=0x00000038
  PTOP_FS_STATUS(0x022470)=0x0000003d
          TPC0  TPC1  TPC2  TPC3   active
  GPC0  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC1  [DEF] [DEF] [ ON] [ ON]   2 TPC / 4 SM
  GPC2  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  total: 9/12 TPC active = 18/24 SM
[FAIL] ReBAR: BAR1 base=0x00000000 aperture=256 MiB live_idx=8 (0xbc0=0x00000801 cap_idx=8/8)
VERDICT [tuning]: UNLOCKED (TU11x fuse-shadow state live; FEAT SS0/SS1 are not the carrier; effective SM rate needs a benchmark)
CANARY: cleared + TU11x fuse-shadow state live - a reset happened but the shadow overrides survived (FLR/SBR class, or arm-skipped run)

Device Manager (both run 3 and run 4): NVIDIA GeForce GTX 1650 - "This device cannot find enough free resources that it can use. (Code 12)"

### 已尝试措施与相关记录 / Attempts and related reports

No related open issue found referencing "pes-status" specifically; filing new.

Hypothesis, offered for triage: the pes-status check appears to re-read STATUS_OPT_PES_GPCx after the TU11x clean post-FLR reset has already re-closed the floorsweep PLM gate (confirmed: "gates=[...] open=false" is logged immediately before the mismatch in run 4), rather than trusting the value already verified during the TPC-EDIT stage (which matched the healthy baseline, 0x4, in both runs). The fail-closed rollback hits the identical closed-gate wall ("PLM gates may be closed"), so on this card gpc_unlock can never both detect success and recover from a false failure - it's stuck either reporting a spurious mismatch or (if it did somehow pass) silently relying on a check that can't be trusted either way. In-OS ssdiag shows the actual silicon state is correct in both run 3 and run 4 (9/12, UNLOCKED); the ReBAR BAR1 failure and the resulting Code 12 appear to be downstream of the broken failure/rollback handoff, not of the TPC unlock itself. Plain tpc_unlock = all-off (no gpc_unlock) has no issue on this card.
