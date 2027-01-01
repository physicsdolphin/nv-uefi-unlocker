### 工具版本 / Tool version

physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc-ampere-diag,BOOTX64.EFI.2.3.0-rc-ampere-diag,v67-ga102-pivot-doors59.bin

### GPU 与平台 / GPU and platform


RTX 3090+SUS ROG MAXIMUS Z690 HERO

GPU: NVIDIA GeForce RTX 3090 (GA102, 10de:2204)

plantform: ASUS ROG MAXIMUS Z690 HERO (Z690)

with: Pure UEFI (CSM disabled)win11 2630

### 操作过程 / Procedure

tool: nv-uefi-unlocker v2.3.0-rc-ampere-diag

loader v67-ga102-pivot-doors59.bin (rename: v67-ga102-four-plm.bin)

### EFI 执行结果 / EFI execution result

EFI:SS0=0x88888888、SS1=0x8 回读成功，FEAT_PLM=0xffffffff，readout1=0x00000000；但 TPC-EDIT 因 SECURE_FUSE_RESENSE_DISABLE (0x821058)=0x00000001 返回 ResenseBlocked，活跃 TPC 仍为 41→41，SM 仍为 82→82；载荷哈希 0x16c1113d ≠ 固定映像 0x0fe485ba;

# \tx.ini - consolidated stick config (docs/tx-ini.md; marker files stay valid for arms not set here)
i_know_what_i_am_doing = 3
tpc_unlock = GPC0.TPC0
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
output = ultrafast


[loader.log](https://github.com/user-attachments/files/37027094/loader.log)
[ssdiag.txt](https://github.com/user-attachments/files/37027093/ssdiag.txt)


### 系统内验证 / In-OS verification

结果:未运行基准测试；EFI 阶段 selector 解锁是否转化为实际性能提升未验证；TPC 数量未增加

### 原始证据 / Raw evidence

[loader.log](https://github.com/user-attachments/files/37027176/loader.log)
[ssdiag.txt](https://github.com/user-attachments/files/37027177/ssdiag.txt)

### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

_No response_
